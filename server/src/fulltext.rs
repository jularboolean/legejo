//! Search inside the books: the text of each EPUB and PDF in `book_text`,
//! indexed by the database (FTS5 or a GIN index on a tsvector), when the operator
//! has set LEGEJO_FULLTEXT=true. A worker reads the books in the
//! background; started without the variable, it drops the text again.

use crate::auth::AuthUser;
use crate::books::{book_path, Book, BOOK_COLUMNS_B};
use crate::booktext::{self, floor_boundary};
use crate::db::Backend;
use crate::formats::Format;
use crate::public::owned_expr;
use crate::search::PublicHit;
use crate::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

/// A section's text is stored in parts of at most this many bytes.
const PART_BYTES: usize = 16_000;
/// Parts looked at per search; the books are ranked by their share of them.
const HIT_LIMIT: i64 = 500;
const BOOK_LIMIT: usize = 50;
/// Passages shown per book.
const PASSAGES: usize = 3;
/// How long the worker sleeps when there is nothing to read.
const IDLE: Duration = Duration::from_secs(10);
/// How often texts no book points to are looked for.
const SWEEP: Duration = Duration::from_secs(300);
/// The books that have text to read. A PDF without any, a scan with no OCR
/// layer, is looked at once and has none.
const HAS_TEXT: &str = "format IN ('epub', 'pdf')";
/// The marks around a matched word in a passage (private use characters,
/// which the indexed text never holds).
const MARK_START: char = '\u{E000}';
const MARK_END: char = '\u{E001}';
/// Where the worker has looked for CJK text stored before it was indexed
/// one character at a time (SQLite; `fill_cjk`).
const CJK_CHECKED: &str = "fulltext_cjk_checked";

// ---------------------------------------------------------------------------
// Scripts written without spaces: Chinese characters and Japanese kana. The
// databases keep a run of them as one word, so only its start could be found;
// the index sees each character as a word of its own instead, and a search
// for several is a phrase of them in a row.

/// The CJK characters, as ranges. The Postgres migration that marks such text
/// for indexing again (0041_cjk_text.sql) lists the same ranges.
const CJK_RANGES: &[(char, char)] = &[
    ('\u{3040}', '\u{30FF}'),   // Hiragana, Katakana
    ('\u{31F0}', '\u{31FF}'),   // Katakana Phonetic Extensions
    ('\u{3400}', '\u{4DBF}'),   // CJK Extension A
    ('\u{4E00}', '\u{9FFF}'),   // CJK Unified Ideographs
    ('\u{F900}', '\u{FAFF}'),   // CJK Compatibility Ideographs
    ('\u{FF66}', '\u{FF9D}'),   // Halfwidth Katakana
    ('\u{20000}', '\u{2FA1F}'), // CJK Extensions B–F, Compatibility Supplement
    ('\u{30000}', '\u{323AF}'), // CJK Extensions G–H
];

pub(crate) fn is_cjk(c: char) -> bool {
    CJK_RANGES.iter().any(|&(lo, hi)| (lo..=hi).contains(&c))
}

/// The text as the index sees it: a space on each side of every CJK
/// character ("宝玉看见" → " 宝  玉  看  见 ").
pub(crate) fn spaced(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(is_cjk) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        if is_cjk(c) {
            out.push(' ');
            out.push(c);
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// CJK punctuation and full-width forms ("。", "，"), which stand next to
/// the characters without a space too.
fn is_cjk_mark(c: char) -> bool {
    ('\u{3000}'..='\u{303F}').contains(&c) || ('\u{FF00}'..='\u{FFEF}').contains(&c)
}

/// A passage as it was written again: no space between two CJK characters
/// or between one and CJK punctuation, with the marks around a match not
/// counted; marked characters that now touch are one mark ("黛" "玉" →
/// "黛玉", as Postgres marks each word of a phrase).
fn unspaced(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_mark = |c: char| c == MARK_START || c == MARK_END;
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let end = (i..chars.len()).find(|&j| !chars[j].is_whitespace()).unwrap_or(chars.len());
            let before = chars[..i].iter().rev().find(|&&c| !is_mark(c)).copied();
            let after = chars[end..].iter().find(|&&c| !is_mark(c)).copied();
            let cjk_or_mark = |c: Option<char>| c.is_some_and(|c| is_cjk(c) || is_cjk_mark(c));
            let joined = (before.is_some_and(is_cjk) && cjk_or_mark(after)) || (after.is_some_and(is_cjk) && cjk_or_mark(before));
            if !joined {
                out.extend(&chars[i..end]);
            }
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out.replace(&format!("{MARK_END}{MARK_START}"), "")
}

/// The CJK characters as a class in a Postgres regular expression.
fn pg_cjk_class() -> String {
    let escape = |c: char| if (c as u32) > 0xFFFF { format!("\\U{:08X}", c as u32) } else { format!("\\u{:04X}", c as u32) };
    let ranges: String = CJK_RANGES.iter().map(|&(lo, hi)| format!("{}-{}", escape(lo), escape(hi))).collect();
    format!("[{ranges}]")
}

/// A Postgres expression for `text` as the index sees it, as `spaced` does.
fn pg_spaced(text: &str) -> String {
    format!("regexp_replace({text}, '({})', ' \\1 ', 'g')", pg_cjk_class())
}

fn internal(e: impl std::fmt::Display) -> Response {
    tracing::error!("internal error: {e}");
    (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "internal error" }))).into_response()
}

/// Whether the operator has turned the search inside the books on.
/// LEGEJO_FULLTEXT when set, else the admin page's switch.
pub fn enabled(state: &AppState) -> bool {
    state.settings.fulltext.unwrap_or_else(|| state.live.fulltext())
}

/// How far the index has come, for the admin page.
#[derive(Serialize)]
pub struct Status {
    /// Books whose text is in the index, or found to have none.
    pub books: i64,
    /// Books not read yet.
    pub pending: i64,
    /// Distinct texts kept, and their size in bytes (without the index).
    pub texts: i64,
    pub bytes: i64,
}

pub async fn status(state: &AppState) -> anyhow::Result<Status> {
    let (books, pending): (i64, i64) = sqlx::query_as(&format!(
        // Postgres sums to NUMERIC, which the Any driver cannot read: cast.
        "SELECT
             CAST(COALESCE(SUM(CASE WHEN text_sha256 = COALESCE(file_sha256, '') THEN 1 ELSE 0 END), 0) AS BIGINT),
             CAST(COALESCE(SUM(CASE WHEN text_sha256 IS NULL OR text_sha256 != COALESCE(file_sha256, '') THEN 1 ELSE 0 END), 0) AS BIGINT)
         FROM books WHERE {HAS_TEXT}",
    ))
    .fetch_one(&state.db)
    .await?;
    let octets = match state.backend {
        Backend::Sqlite => "LENGTH(CAST(body AS BLOB))",
        Backend::Postgres => "OCTET_LENGTH(body)",
    };
    let (texts, bytes): (i64, i64) =
        sqlx::query_as(&format!("SELECT COUNT(DISTINCT text_hash), CAST(COALESCE(SUM({octets}), 0) AS BIGINT) FROM book_text"))
            .fetch_one(&state.db)
            .await?;
    Ok(Status { books, pending, texts, bytes })
}

// ---------------------------------------------------------------------------
// Indexing.

/// One stored part of a section.
#[derive(Debug, PartialEq)]
pub(crate) struct Part {
    pub section: usize,
    pub pos: usize,
    pub place: f64,
    pub title: Option<String>,
    pub body: String,
}

/// The parts of a book's sections: each cut where a line or a word ends,
/// before `PART_BYTES`. The marks are taken out of the text.
pub(crate) fn parts(sections: &[booktext::Section]) -> Vec<Part> {
    let mut out = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        let text = section.text.replace([MARK_START, MARK_END], "");
        let span = section.end - section.start;
        let mut pos = 0;
        while pos < text.len() {
            let mut end = floor_boundary(&text, pos + PART_BYTES);
            if end < text.len() {
                let window = &text[pos..end];
                if let Some(cut) = window.rfind('\n').or_else(|| window.rfind(char::is_whitespace)).filter(|&c| c > 0) {
                    end = pos + cut + 1;
                }
            }
            let body = text[pos..end].trim();
            if !body.is_empty() {
                out.push(Part {
                    section: index,
                    pos,
                    place: section.start + span * pos as f64 / text.len().max(1) as f64,
                    title: section.title.clone(),
                    body: body.to_string(),
                });
            }
            pos = end;
        }
    }
    out
}

/// The key a text is stored under: a hash of its parts.
pub(crate) fn text_hash(parts: &[Part]) -> String {
    let mut all = Vec::new();
    for part in parts {
        all.extend_from_slice(format!("{}\u{1}{}\u{1}{}\u{1}", part.section, part.pos, part.title.as_deref().unwrap_or("")).as_bytes());
        all.extend_from_slice(part.body.as_bytes());
        all.push(0);
    }
    crate::books::sha256_hex(&all)
}

/// Point a book at a stored text, provided the text is (still) there.
/// Returns whether it was.
async fn link(state: &AppState, id: i64, hash: &str, sha: &str) -> anyhow::Result<bool> {
    let done = sqlx::query(
        "UPDATE books SET text_hash = $1, text_sha256 = $2
         WHERE id = $3 AND EXISTS (SELECT 1 FROM book_text WHERE text_hash = $1)",
    )
    .bind(hash)
    .bind(sha)
    .bind(id)
    .execute(&state.db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// How a book came to have its text.
#[derive(Debug, PartialEq)]
pub(crate) enum Indexed {
    /// Another book has the same file: its text, without reading.
    SameFile,
    /// The file was read, and its text was stored already.
    SameText,
    /// The file was read and its text stored.
    Stored,
    /// The file could not be read, or holds no text.
    Empty,
}

/// Give one book its text. Each text is stored once: a book whose file
/// another book has (an imported copy) gets that book's text without the
/// file being read, and a file read again (its metadata rewritten) whose
/// text is unchanged writes nothing.
async fn index_book(state: &AppState, id: i64, uuid: &str, format: Format, sha: &str) -> anyhow::Result<Indexed> {
    if !sha.is_empty() {
        let known: Option<String> = sqlx::query_scalar(
            "SELECT text_hash FROM books
             WHERE file_sha256 = $1 AND text_sha256 = $1 AND text_hash IS NOT NULL AND id != $2 LIMIT 1",
        )
        .bind(sha)
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
        if let Some(hash) = known {
            if link(state, id, &hash, sha).await? {
                return Ok(Indexed::SameFile);
            }
        }
    }

    let path = book_path(state, uuid, format);
    state.storage.fetch(&path).await;
    let found =
        tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<Part>> { Ok(parts(&booktext::read_sections(format, &path)?)) }).await;
    // A file that cannot be read is marked as looked at all the same, with
    // no text, so that it is not tried again until the file changes. That
    // goes for one that takes the reader down, too.
    let found = found.map_err(anyhow::Error::from).and_then(|read| read).unwrap_or_else(|e| {
        tracing::warn!("full-text index: book {id} could not be read: {e:#}");
        Vec::new()
    });
    if found.is_empty() {
        sqlx::query("UPDATE books SET text_hash = NULL, text_sha256 = $1 WHERE id = $2").bind(sha).bind(id).execute(&state.db).await?;
        return Ok(Indexed::Empty);
    }
    let hash = text_hash(&found);
    if link(state, id, &hash, sha).await? {
        return Ok(Indexed::SameText);
    }
    // In one transaction, so that two processes storing the same text
    // cannot leave it half done: the second to commit fails on the unique
    // key, and the next round links the book to what the first stored.
    let insert = match state.backend {
        Backend::Sqlite => {
            "INSERT INTO book_text (text_hash, section, pos, place, title, body) VALUES ($1, $2, $3, $4, $5, $6)".to_string()
        }
        Backend::Postgres => format!(
            "INSERT INTO book_text (text_hash, section, pos, place, title, body, tsv)
             VALUES ($1, $2, $3, $4, $5, $6, to_tsvector('simple', {}))",
            pg_spaced("$6")
        ),
    };
    let cjk = found.iter().any(|part| part.body.chars().any(is_cjk));
    let mut tx = state.db.begin().await?;
    for part in found {
        sqlx::query(&insert)
            .bind(&hash)
            .bind(part.section as i64)
            .bind(part.pos as i64)
            .bind(part.place)
            .bind(part.title)
            .bind(part.body)
            .execute(&mut *tx)
            .await?;
    }
    if cjk && state.backend == Backend::Sqlite {
        let rows: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, body FROM book_text WHERE text_hash = $1").bind(&hash).fetch_all(&mut *tx).await?;
        for (part, body) in rows {
            store_cjk(&mut tx, part, &body).await?;
        }
    }
    sqlx::query("UPDATE books SET text_hash = $1, text_sha256 = $2 WHERE id = $3").bind(&hash).bind(sha).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Indexed::Stored)
}

/// Give the books whose text is missing or older than their file theirs,
/// one at a time. Returns how each went, by book id.
pub(crate) async fn index_pending(state: &AppState, limit: i64) -> anyhow::Result<Vec<(i64, Indexed)>> {
    let rows: Vec<(i64, String, String, String)> = sqlx::query_as(&format!(
        "SELECT id, uuid, format, COALESCE(file_sha256, '') FROM books
         WHERE {HAS_TEXT} AND (text_sha256 IS NULL OR text_sha256 != COALESCE(file_sha256, ''))
         ORDER BY id LIMIT $1",
    ))
    .bind(limit)
    .fetch_all(&state.db)
    .await?;
    let mut done = Vec::new();
    for (id, uuid, format, sha) in rows {
        match index_book(state, id, &uuid, Format::parse(&format), &sha).await {
            Ok(how) => done.push((id, how)),
            Err(e) => tracing::debug!("full-text index: book {id} skipped: {e:#}"),
        }
    }
    Ok(done)
}

/// Work out the words of parts stored without them (by a version before
/// they were kept, or one still running while an update rolls out), a few
/// at a time. Returns how many were done. Only Postgres keeps them.
pub(crate) async fn fill_words(state: &AppState) -> anyhow::Result<u64> {
    if state.backend != Backend::Postgres {
        return Ok(0);
    }
    let done = sqlx::query(&format!(
        "UPDATE book_text SET tsv = to_tsvector('simple', {})
         WHERE id IN (SELECT id FROM book_text WHERE tsv IS NULL LIMIT 50)",
        pg_spaced("body")
    ))
    .execute(&state.db)
    .await?;
    Ok(done.rows_affected())
}

/// SQLite keeps a part with CJK text a second time, one character to a
/// word, in book_text_cjk_fts; the main index reads book_text as it is.
async fn store_cjk(tx: &mut sqlx::Transaction<'_, sqlx::Any>, part: i64, body: &str) -> anyhow::Result<()> {
    if !body.chars().any(is_cjk) {
        return Ok(());
    }
    sqlx::query("DELETE FROM book_text_cjk_fts WHERE rowid = $1").bind(part).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO book_text_cjk_fts (rowid, body) VALUES ($1, $2)")
        .bind(part)
        .bind(spaced(body).as_ref())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Index the CJK text of parts stored before it was indexed one character at
/// a time, or by a version still running while an update rolls out, a few
/// at a time (SQLite; Postgres does it in `fill_words`). Returns how many
/// parts were looked at.
pub(crate) async fn fill_cjk(state: &AppState) -> anyhow::Result<u64> {
    if state.backend != Backend::Sqlite {
        return Ok(0);
    }
    let checked: i64 = sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = $1")
        .bind(CJK_CHECKED)
        .fetch_optional(&state.db)
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, body FROM book_text WHERE id > $1 ORDER BY id LIMIT 200").bind(checked).fetch_all(&state.db).await?;
    let Some(&(last, _)) = rows.last() else { return Ok(0) };
    let mut tx = state.db.begin().await?;
    for (part, body) in &rows {
        store_cjk(&mut tx, *part, body).await?;
    }
    sqlx::query("INSERT INTO settings (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = excluded.value")
        .bind(CJK_CHECKED)
        .bind(last.to_string())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(rows.len() as u64)
}

/// Drop the texts no book points to any more (their books deleted, or
/// their files changed). Returns how many parts went.
pub(crate) async fn drop_orphans(state: &AppState) -> anyhow::Result<u64> {
    let gone = sqlx::query("DELETE FROM book_text WHERE NOT EXISTS (SELECT 1 FROM books b WHERE b.text_hash = book_text.text_hash)")
        .execute(&state.db)
        .await?;
    Ok(gone.rows_affected())
}

/// Drop all the text, for when the search is turned off.
pub(crate) async fn clear(state: &AppState) -> anyhow::Result<()> {
    let any: Option<i64> = sqlx::query_scalar("SELECT id FROM book_text LIMIT 1").fetch_optional(&state.db).await?;
    let marked: Option<i64> =
        sqlx::query_scalar("SELECT id FROM books WHERE text_sha256 IS NOT NULL LIMIT 1").fetch_optional(&state.db).await?;
    if any.is_none() && marked.is_none() {
        return Ok(());
    }
    sqlx::query("UPDATE books SET text_hash = NULL, text_sha256 = NULL WHERE text_sha256 IS NOT NULL").execute(&state.db).await?;
    sqlx::query("DELETE FROM book_text").execute(&state.db).await?;
    sqlx::query("DELETE FROM settings WHERE key = $1").bind(CJK_CHECKED).execute(&state.db).await?;
    if state.backend == Backend::Sqlite {
        // Gives the index's pages back.
        let _ = sqlx::query("INSERT INTO book_text_fts (book_text_fts) VALUES ('optimize')").execute(&state.db).await;
    }
    tracing::info!("full-text index: turned off, text dropped");
    Ok(())
}

pub async fn worker(state: AppState) {
    let mut last_sweep: Option<std::time::Instant> = None;
    loop {
        let busy = if enabled(&state) {
            let indexed = match index_pending(&state, 20).await {
                Ok(done) => !done.is_empty(),
                Err(e) => {
                    tracing::warn!("full-text index: {e:#}");
                    false
                }
            };
            let filled = match fill_words(&state).await {
                Ok(n) => n > 0,
                Err(e) => {
                    tracing::warn!("full-text index: {e:#}");
                    false
                }
            };
            let cjk = match fill_cjk(&state).await {
                Ok(n) => n > 0,
                Err(e) => {
                    tracing::warn!("full-text index: {e:#}");
                    false
                }
            };
            indexed || filled || cjk
        } else {
            if let Err(e) = clear(&state).await {
                tracing::warn!("full-text index: {e:#}");
            }
            false
        };
        if !busy {
            if last_sweep.is_none_or(|at| at.elapsed() >= SWEEP) {
                last_sweep = Some(std::time::Instant::now());
                match drop_orphans(&state).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!("full-text index: {n} parts of texts no book has any more dropped"),
                    Err(e) => tracing::warn!("full-text index: {e:#}"),
                }
            }
            tokio::time::sleep(IDLE).await;
        }
    }
}

// ---------------------------------------------------------------------------
// Searching.

/// One thing to look for: a word (matched as a prefix) or a phrase (its
/// words in a row, matched whole).
#[derive(Debug, PartialEq)]
pub(crate) enum Term {
    Word(String),
    Phrase(Vec<String>),
}

/// The words of `text` as the index sees them: runs of letters and digits,
/// and each CJK character on its own.
fn words(text: &str) -> Vec<String> {
    spaced(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// What the user typed, as terms: text in double quotes is a phrase (an
/// unclosed quote runs to the end), other words stand alone. A word the
/// index splits, such as "to-night", is a phrase of its parts.
pub(crate) fn terms(input: &str) -> Vec<Term> {
    let mut out = Vec::new();
    for (i, chunk) in input.split('"').enumerate() {
        if i % 2 == 1 {
            let parts = words(chunk);
            if !parts.is_empty() {
                out.push(Term::Phrase(parts));
            }
            continue;
        }
        for token in chunk.split_whitespace() {
            let mut parts = words(token);
            match parts.len() {
                0 => {}
                1 => out.push(Term::Word(parts.remove(0))),
                _ => out.push(Term::Phrase(parts)),
            }
        }
    }
    out
}

/// The term with Esperanto's x-system written out, when it has any.
fn esperanto_term(term: &Term) -> Option<Term> {
    match term {
        Term::Word(w) => crate::esperanto::supersigned(w).map(Term::Word),
        Term::Phrase(p) => {
            let alt: Vec<String> = p.iter().map(|w| crate::esperanto::supersigned(w).unwrap_or_else(|| w.clone())).collect();
            (alt != *p).then_some(Term::Phrase(alt))
        }
    }
}

/// The terms as the backend's full-text query; every term must match.
#[cfg(test)]
pub(crate) fn text_expr(backend: Backend, input: &str) -> Option<String> {
    text_expr_in(backend, input, &[])
}

/// The stems of a word in these languages, where they differ from the word
/// and are long enough to search by ("hundarna" in Swedish: "hund").
fn stems_of(word: &str, languages: &[String]) -> Vec<String> {
    let lower = word.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for language in languages {
        let Some(stemmer) = crate::vocabulary::Stemmer::for_language(language) else { continue };
        let stem = stemmer.stem(&lower);
        if stem != lower && stem.chars().count() >= 3 && lower.starts_with(&stem) && !out.contains(&stem) {
            out.push(stem);
        }
    }
    out
}

/// As `text_expr`, a word also found in its other forms: by its stem in
/// each of these languages, as a prefix.
pub(crate) fn text_expr_in(backend: Backend, input: &str, languages: &[String]) -> Option<String> {
    let terms = terms(input);
    if terms.is_empty() {
        return None;
    }
    let parts: Vec<String> = terms
        .into_iter()
        .map(|term| {
            let one = |term: &Term| match (backend, term) {
                (Backend::Sqlite, Term::Word(w)) => format!("\"{w}\"*"),
                (Backend::Sqlite, Term::Phrase(p)) => format!("\"{}\"", p.join(" ")),
                (Backend::Postgres, Term::Word(w)) => format!("{w}:*"),
                (Backend::Postgres, Term::Phrase(p)) => format!("({})", p.join(" <-> ")),
            };
            // Typed in Esperanto's x-system ("cxambro"), the term also
            // finds the words as printed ("ĉambro"); a word also finds its
            // other forms by its stem.
            let mut alts: Vec<String> = vec![one(&term)];
            let written = esperanto_term(&term);
            if let Some(alt) = &written {
                alts.push(one(alt));
            }
            for word in [Some(&term), written.as_ref()].into_iter().flatten() {
                if let Term::Word(w) = word {
                    for stem in stems_of(w, languages) {
                        let alt = one(&Term::Word(stem));
                        if !alts.contains(&alt) {
                            alts.push(alt);
                        }
                    }
                }
            }
            if alts.len() == 1 {
                alts.remove(0)
            } else {
                match backend {
                    Backend::Sqlite => format!("({})", alts.join(" OR ")),
                    Backend::Postgres => format!("({})", alts.join(" | ")),
                }
            }
        })
        .collect();
    Some(parts.join(match backend {
        Backend::Sqlite => " AND ",
        Backend::Postgres => " & ",
    }))
}

#[derive(Deserialize)]
pub struct Params {
    q: Option<String>,
}

impl Params {
    pub fn new(q: &str) -> Self {
        Params { q: Some(q.to_string()) }
    }
}

#[derive(Serialize, Clone)]
pub struct Passage {
    pub section: i64,
    pub title: Option<String>,
    /// Where in the book, 0–100.
    pub percent: f64,
    /// A stretch of text around the match, the matched words between
    /// U+E000 and U+E001.
    pub text: String,
}

#[derive(Serialize)]
pub struct Hits<B> {
    pub book: B,
    /// Parts of the book that match (within the parts looked at).
    pub hits: usize,
    pub passages: Vec<Passage>,
}

#[derive(Serialize)]
pub struct TextResult {
    /// The caller's own books.
    pub books: Vec<Hits<Book>>,
    /// Books on shelves other users share with the caller, which the
    /// caller has no copy of.
    pub shared: Vec<Hits<PublicHit>>,
    /// The caller's books still being read into the index; their text is
    /// not searched yet.
    pub pending: i64,
    /// More parts matched than were looked at.
    pub truncated: bool,
}

/// Which books a search looks in.
#[derive(Clone, Copy)]
enum Scope {
    Own,
    Shared,
}

/// SQL condition on the book `b` for the scope; $1 is the caller.
fn scope_condition(scope: Scope) -> String {
    match scope {
        Scope::Own => "b.owner_id = $1".to_string(),
        Scope::Shared => format!(
            "b.owner_id != $1 AND {owned} = 0 AND EXISTS (
                 SELECT 1 FROM shelf_books sb JOIN shelves s ON s.id = sb.shelf_id
                 WHERE sb.book_id = b.id AND {visible})",
            owned = owned_expr("$1"),
            visible = crate::shelves::visible_to("$1"),
        ),
    }
}

/// The books in scope whose text matches, most matches first, each with
/// the matching parts in reading order; and whether more parts matched
/// than were looked at.
async fn matching(state: &AppState, user: i64, expr: &str, scope: Scope) -> Result<(Vec<(i64, Vec<i64>)>, bool), Response> {
    let sql = match state.backend {
        Backend::Sqlite => format!(
            "SELECT t.id, b.id FROM book_text t
             JOIN books b ON b.text_hash = t.text_hash
             WHERE t.id IN (SELECT rowid FROM book_text_fts WHERE book_text_fts MATCH $2
                            UNION SELECT rowid FROM book_text_cjk_fts WHERE book_text_cjk_fts MATCH $2)
               AND {condition}
             ORDER BY b.id, t.section, t.pos LIMIT $3",
            condition = scope_condition(scope),
        ),
        Backend::Postgres => format!(
            "SELECT t.id, b.id FROM book_text t
             JOIN books b ON b.text_hash = t.text_hash
             WHERE (t.tsv @@ to_tsquery('simple', $2)
                    OR (t.tsv IS NULL AND to_tsvector('simple', {body}) @@ to_tsquery('simple', $2)))
               AND {condition}
             ORDER BY b.id, t.section, t.pos LIMIT $3",
            condition = scope_condition(scope),
            body = pg_spaced("t.body"),
        ),
    };
    let rows: Vec<(i64, i64)> =
        sqlx::query_as(&sql).bind(user).bind(expr).bind(HIT_LIMIT + 1).fetch_all(&state.db).await.map_err(internal)?;
    let truncated = rows.len() as i64 > HIT_LIMIT;
    let mut by_book: Vec<(i64, Vec<i64>)> = Vec::new();
    for (part, book) in rows.into_iter().take(HIT_LIMIT as usize) {
        match by_book.iter_mut().find(|(b, _)| *b == book) {
            Some((_, parts)) => parts.push(part),
            None => by_book.push((book, vec![part])),
        }
    }
    // Most matches first; a stable sort keeps the book order otherwise.
    by_book.sort_by_key(|(_, parts)| std::cmp::Reverse(parts.len()));
    by_book.truncate(BOOK_LIMIT);
    Ok((by_book, truncated))
}

/// The first few matching parts of each book as passages, by part id.
async fn passages(state: &AppState, expr: &str, by_book: &[(i64, Vec<i64>)]) -> Result<HashMap<i64, Passage>, Response> {
    let shown: Vec<String> = by_book.iter().flat_map(|(_, parts)| parts.iter().take(PASSAGES).map(i64::to_string)).collect();
    if shown.is_empty() {
        return Ok(HashMap::new());
    }
    let list = shown.join(",");
    let sql = match state.backend {
        // A part with CJK text is shown from book_text_cjk_fts, where its
        // characters are words that a match can be marked in.
        Backend::Sqlite => format!(
            "SELECT t.id, t.section, t.title, t.place,
                    snippet(book_text_cjk_fts, 0, char(57344), char(57345), '…', 24) AS text
             FROM book_text_cjk_fts f JOIN book_text t ON t.id = f.rowid
             WHERE book_text_cjk_fts MATCH $1 AND t.id IN ({list})
             UNION ALL
             SELECT t.id, t.section, t.title, t.place,
                    snippet(book_text_fts, 0, char(57344), char(57345), '…', 24) AS text
             FROM book_text_fts f JOIN book_text t ON t.id = f.rowid
             WHERE book_text_fts MATCH $1 AND t.id IN ({list})
               AND t.id NOT IN (SELECT rowid FROM book_text_cjk_fts)"
        ),
        Backend::Postgres => format!(
            "SELECT t.id, t.section, t.title, t.place,
                    ts_headline('simple', {body}, to_tsquery('simple', $1),
                        'StartSel=' || chr(57344) || ', StopSel=' || chr(57345) ||
                        ', MaxWords=30, MinWords=15, MaxFragments=1, FragmentDelimiter=\" … \", ShortWord=0') AS text
             FROM book_text t WHERE t.id IN ({list})",
            body = pg_spaced("t.body"),
        ),
    };
    let rows: Vec<(i64, i64, Option<String>, f64, String)> =
        sqlx::query_as(&sql).bind(expr).fetch_all(&state.db).await.map_err(internal)?;
    Ok(rows
        .into_iter()
        .map(|(part, section, title, place, text)| {
            let text = unspaced(&text.split_whitespace().collect::<Vec<_>>().join(" "));
            (part, Passage { section, title, percent: (place * 1000.0).round() / 10.0, text })
        })
        .collect())
}

/// The books in the order of `by_book`, with their passages.
fn assemble<B>(by_book: Vec<(i64, Vec<i64>)>, mut books: HashMap<i64, B>, passages: &HashMap<i64, Passage>) -> Vec<Hits<B>> {
    by_book
        .into_iter()
        .filter_map(|(book_id, parts)| {
            let book = books.remove(&book_id)?;
            // Books with the same text share parts, so passages are copied.
            let shown = parts.iter().take(PASSAGES).filter_map(|p| passages.get(p).cloned()).collect();
            Some(Hits { book, hits: parts.len(), passages: shown })
        })
        .collect()
}

fn id_list(by_book: &[(i64, Vec<i64>)]) -> String {
    by_book.iter().map(|(b, _)| b.to_string()).collect::<Vec<_>>().join(",")
}

/// GET /api/search/text?q= — the books whose text matches: the caller's
/// own, and those on shelves shared with the caller.
pub async fn search(State(state): State<AppState>, user: AuthUser, Query(params): Query<Params>) -> Result<Json<TextResult>, Response> {
    if !enabled(&state) {
        return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "not found" }))).into_response());
    }
    let id = user.0.id;
    // The caller's books whose file another book has had read (a copy just
    // imported) get that text now rather than when the worker comes by.
    sqlx::query(&format!(
        "UPDATE books SET
             text_hash = (SELECT o.text_hash FROM books o
                          WHERE o.file_sha256 = books.file_sha256 AND o.text_sha256 = o.file_sha256
                            AND o.text_hash IS NOT NULL LIMIT 1),
             text_sha256 = file_sha256
         WHERE owner_id = $1 AND {HAS_TEXT} AND file_sha256 IS NOT NULL
           AND (text_sha256 IS NULL OR text_sha256 != file_sha256)
           AND EXISTS (SELECT 1 FROM books o
                       WHERE o.file_sha256 = books.file_sha256 AND o.text_sha256 = o.file_sha256
                         AND o.text_hash IS NOT NULL)",
    ))
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(internal)?;
    let pending: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM books WHERE owner_id = $1 AND {HAS_TEXT}
         AND (text_sha256 IS NULL OR text_sha256 != COALESCE(file_sha256, ''))",
    ))
    .bind(id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    let raw = params.q.as_deref().unwrap_or("").trim();
    // The languages of the caller's books, the commonest first: a word is
    // also looked for in its other forms in them.
    let languages: Vec<(String, i64)> = sqlx::query_as(
        "SELECT language, COUNT(*) FROM books WHERE owner_id = $1 AND language IS NOT NULL
         GROUP BY language ORDER BY COUNT(*) DESC LIMIT 4",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    let languages: Vec<String> = languages.into_iter().map(|(l, _)| l).collect();
    let Some(expr) = text_expr_in(state.backend, raw, &languages) else {
        return Ok(Json(TextResult { books: Vec::new(), shared: Vec::new(), pending, truncated: false }));
    };

    let (own, own_truncated) = matching(&state, id, &expr, Scope::Own).await?;
    let (shared, shared_truncated) = matching(&state, id, &expr, Scope::Shared).await?;
    let mut found = passages(&state, &expr, &own).await?;
    found.extend(passages(&state, &expr, &shared).await?);

    let own_books: Vec<Book> = if own.is_empty() {
        Vec::new()
    } else {
        // With the reading progress, as the library lists them.
        sqlx::query_as(&format!(
            "SELECT {BOOK_COLUMNS_B}, {percent} AS progress_percent FROM books b {joins}
             WHERE b.owner_id = $1 AND b.id IN ({ids})",
            percent = crate::progress::progress_percent(state.backend),
            joins = crate::progress::PROGRESS_JOINS,
            ids = id_list(&own),
        ))
        .bind(id)
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
    };
    // Each shared book with one of the shelves it is shared on, for the link.
    let shared_books: Vec<PublicHit> = if shared.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as(&format!(
            "SELECT {BOOK_COLUMNS_B}, u.username AS owner, ps.name AS shelf_name, {owned} AS owned
             FROM books b
             JOIN (
                 SELECT sb.book_id, MIN(s.id) AS shelf_id
                 FROM shelf_books sb
                 JOIN shelves s ON s.id = sb.shelf_id
                 WHERE {visible} AND s.owner_id != $1
                 GROUP BY sb.book_id
             ) pick ON pick.book_id = b.id
             JOIN shelves ps ON ps.id = pick.shelf_id
             JOIN users u ON u.id = ps.owner_id
             WHERE b.id IN ({ids})",
            owned = owned_expr("$1"),
            visible = crate::shelves::visible_to("$1"),
            ids = id_list(&shared),
        ))
        .bind(id)
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
    };

    let books = assemble(own, own_books.into_iter().map(|b| (b.id, b)).collect(), &found);
    let shared = assemble(shared, shared_books.into_iter().map(|h| (h.book.id, h)).collect(), &found);
    Ok(Json(TextResult { books, shared, pending, truncated: own_truncated || shared_truncated }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(text: &str, start: f64, end: f64) -> booktext::Section {
        booktext::Section { title: Some("Ett".into()), text: text.into(), start, end }
    }

    #[test]
    fn a_short_section_is_one_part() {
        let p = parts(&[section("Det var en gång.", 0.0, 0.5), section("Slut.", 0.5, 1.0)]);
        assert_eq!(p.len(), 2);
        assert_eq!((p[1].section, p[1].pos, p[1].place), (1, 0, 0.5));
    }

    #[test]
    fn a_long_section_is_cut_between_words() {
        let text = "ordet ".repeat(PART_BYTES / 3);
        let p = parts(&[section(&text, 0.0, 1.0)]);
        assert!(p.len() > 1);
        assert!(p.iter().all(|part| part.body.len() <= PART_BYTES && part.body.split(' ').all(|w| w == "ordet")));
        assert!(p[1].place > 0.0 && p[1].place < 1.0);
    }

    #[test]
    fn multibyte_text_is_cut_on_char_boundaries() {
        let text = "åäö".repeat(PART_BYTES);
        let p = parts(&[section(&text, 0.0, 1.0)]);
        assert_eq!(p.iter().map(|part| part.body.chars().count()).sum::<usize>(), 3 * PART_BYTES);
    }

    #[test]
    fn quotes_make_a_phrase_and_so_does_a_split_word() {
        use Term::*;
        let w = |s: &str| s.to_string();
        assert_eq!(
            terms("röda \"lilla stugan\" to-night"),
            vec![Word(w("röda")), Phrase(vec![w("lilla"), w("stugan")]), Phrase(vec![w("to"), w("night")]),]
        );
        assert_eq!(terms("\"open ended"), vec![Phrase(vec![w("open"), w("ended")])]);
        assert_eq!(terms("\" \" * ( )"), vec![]);
        assert_eq!(text_expr(Backend::Sqlite, "röd \"lilla stugan\"").unwrap(), "\"röd\"* AND \"lilla stugan\"");
        assert_eq!(text_expr(Backend::Postgres, "röd \"lilla stugan\"").unwrap(), "röd:* & (lilla <-> stugan)");
        assert!(text_expr(Backend::Sqlite, "\"\"").is_none());
        // In a Swedish library a word also finds its other forms; a phrase stays as it is.
        let sv = vec!["sv".to_string()];
        assert_eq!(
            text_expr_in(Backend::Sqlite, "hundarna \"lilla stugan\"", &sv).unwrap(),
            "(\"hundarna\"* OR \"hund\"*) AND \"lilla stugan\""
        );
        assert_eq!(text_expr_in(Backend::Postgres, "hundarna", &sv).unwrap(), "(hundarna:* | hund:*)");
        assert_eq!(text_expr_in(Backend::Sqlite, "hund", &sv).unwrap(), "\"hund\"*");
        let eo = vec!["eo".to_string()];
        assert_eq!(text_expr_in(Backend::Sqlite, "domojn", &eo).unwrap(), "(\"domojn\"* OR \"dom\"*)");
    }

    #[test]
    fn cjk_characters_are_words_of_their_own() {
        assert_eq!(spaced("宝玉看见"), " 宝  玉  看  见 ");
        assert_eq!(spaced("no change"), "no change");
        assert_eq!(words("林黛玉走了。Hamlet"), ["林", "黛", "玉", "走", "了", "Hamlet"]);
        assert_eq!(terms("林黛玉"), [Term::Phrase(vec!["林".into(), "黛".into(), "玉".into()])]);
        assert_eq!(terms("林"), [Term::Word("林".into())]);
        // Kana and the rarer ideographs too; Hangul is written with spaces.
        assert!(is_cjk('か') && is_cjk('カ') && is_cjk('\u{20000}') && !is_cjk('한') && !is_cjk('a'));
        assert_eq!(text_expr(Backend::Sqlite, "黛玉").unwrap(), "\"黛 玉\"");
        assert_eq!(text_expr(Backend::Postgres, "黛玉").unwrap(), "(黛 <-> 玉)");
    }

    #[test]
    fn a_passage_loses_the_spaces_between_cjk_characters() {
        let marked = format!(" 宝  玉  看  见  林  {MARK_START}黛  玉{MARK_END}  走  了 。 Hamlet 也 .");
        assert_eq!(unspaced(&marked), format!(" 宝玉看见林{MARK_START}黛玉{MARK_END}走了。 Hamlet 也 ."));
        let each = format!("林 {MARK_START}黛{MARK_END} {MARK_START}玉{MARK_END} 走");
        assert_eq!(unspaced(&each), format!("林{MARK_START}黛玉{MARK_END}走"));
    }

    #[test]
    fn the_postgres_migration_lists_the_same_characters() {
        let migration = include_str!("../migrations/postgres/0041_cjk_text.sql");
        assert!(migration.contains(&pg_cjk_class()), "{}", pg_cjk_class());
    }

    #[test]
    fn the_marks_are_taken_out() {
        let p = parts(&[section("a\u{E000}b\u{E001}c", 0.0, 1.0)]);
        assert_eq!(p[0].body, "abc");
    }
}
