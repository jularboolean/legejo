//! The library folder: books read where they lie, in LEGEJO_LIBRARY_DIR.
//!
//! Every LEGEJO_LIBRARY_INTERVAL seconds the folder and its subfolders are
//! looked through, and each EPUB, PDF and CBZ file there is a book of
//! LEGEJO_LIBRARY_USER (default: the oldest admin). Nothing in the folder is
//! written to, moved or deleted; it may be mounted read-only.
//!
//! A book of the folder has a symbolic link where its file would be in the
//! data directory, so everything that reads a book reads it as any other.
//! What replaces or removes a book's file does so by name in the data
//! directory (books::write_atomic, books::remove_book), and thereby reaches
//! the link, never the file it points to.
//!
//! A file is known by its content: one that was moved or renamed is the same
//! book, with its reading position and notes. A file that is gone leaves its
//! book behind, marked as missing, until it is back. One whose content has
//! changed is a new book, and the old one is missing.

use crate::books::{book_path, internal, not_found, tend_file, Book, BOOK_COLUMNS};
use crate::db::now_ts;
use crate::formats::Format;
use crate::settings::ImportDir;
use crate::AppState;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// books.folder
pub(crate) const HERE: &str = "here";
pub(crate) const MISSING: &str = "missing";
/// A new file must have been left alone this long before it is read.
const SETTLE: Duration = Duration::from_secs(30);
/// Hours after which a file claimed by a process that died is free again.
const STALE_HOURS: i64 = 1;

pub async fn worker(state: AppState) {
    let Some(config) = state.settings.library.clone() else {
        return;
    };
    tracing::info!("library folder: reading {} every {} s", config.dir.display(), config.interval_secs);
    let mut warned = false;
    let mut first = true;
    let mut skipped = HashSet::new();
    loop {
        match scan(&state, &config, SETTLE, first).await {
            Ok(done) => {
                warned = false;
                first = false;
                if let Some(warning) = skipped_warning(&skipped, &done.skipped) {
                    tracing::warn!("library folder: {warning}");
                }
                skipped = done.skipped;
                if done.added + done.moved + done.back + done.missing > 0 {
                    tracing::info!(
                        "library folder: {} added, {} moved, {} back, {} missing",
                        done.added,
                        done.moved,
                        done.back,
                        done.missing
                    );
                }
            }
            Err(e) if !warned => {
                tracing::warn!("library folder {}: {e:#}", config.dir.display());
                warned = true;
            }
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_secs(config.interval_secs)).await;
    }
}

/// What one pass over the folder changed.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Scan {
    pub added: usize,
    pub moved: usize,
    pub back: usize,
    pub missing: usize,
    /// Files and folders that could not be looked at, by their path inside
    /// the folder.
    pub skipped: HashSet<String>,
}

/// What to say of the files and folders passed over, when some of them were
/// not at the last pass.
pub(crate) fn skipped_warning(before: &HashSet<String>, now: &HashSet<String>) -> Option<String> {
    let example = now.difference(before).min()?;
    Some(format!(
        "passed over {} of the files and folders, such as {example:?}: the name is not UTF-8, or it cannot be read. \
         An SMB share may have to be mounted with iocharset=utf8",
        now.len()
    ))
}

#[derive(Clone, Copy, PartialEq)]
struct Stamp {
    size: i64,
    /// Milliseconds since 1970.
    mtime: i64,
}

#[derive(Clone, sqlx::FromRow)]
struct Row {
    id: i64,
    path: String,
    size: i64,
    mtime: i64,
    sha256: String,
    book_id: Option<i64>,
    error: Option<String>,
    missing_at: Option<String>,
}

/// The book files of the folder by their path inside it, and what was passed
/// over because it has a name that is not UTF-8 or cannot be read. An error
/// when the folder itself cannot be read.
fn walk(root: &Path) -> std::io::Result<(HashMap<String, Stamp>, HashSet<String>)> {
    let mut found = HashMap::new();
    let mut skipped = HashSet::new();
    let inside = |path: &Path| path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
    let mut dirs = vec![root.to_path_buf()];
    std::fs::read_dir(root)?;
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            skipped.insert(inside(&dir));
            continue;
        };
        let mut empty = true;
        for entry in entries.flatten() {
            empty = false;
            let path = entry.path();
            // Links are not followed: they could lead out of the folder, or
            // round in it.
            let Ok(kind) = entry.file_type() else {
                skipped.insert(inside(&path));
                continue;
            };
            if kind.is_dir() {
                // Hidden folders, and those a NAS keeps for itself
                // (@eaDir, #recycle).
                if !entry.file_name().to_string_lossy().starts_with(['.', '@', '#']) {
                    if path.to_str().is_some() {
                        dirs.push(path);
                    } else {
                        skipped.insert(inside(&path));
                    }
                }
            } else if kind.is_file() && crate::importdir::is_book(&path) {
                let (Ok(meta), Some(rel)) = (entry.metadata(), path.strip_prefix(root).ok().and_then(|p| p.to_str())) else {
                    skipped.insert(inside(&path));
                    continue;
                };
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
                found.insert(rel.to_string(), Stamp { size: meta.len() as i64, mtime });
            }
        }
        // An SMB share mounted with the wrong character set shows the letters
        // it lacks as question marks, and such a folder as an empty one.
        if empty && dir.file_name().is_some_and(|n| n.to_string_lossy().contains('?')) {
            skipped.insert(inside(&dir));
        }
    }
    Ok((found, skipped))
}

/// The folder must be apart from the folders Legejo writes in.
fn check_apart(state: &AppState, root: &Path) -> anyhow::Result<()> {
    let Ok(root) = root.canonicalize() else { return Ok(()) };
    let own = [
        ("the data directory", Some(state.data_dir.clone())),
        ("LEGEJO_IMPORT_DIR", state.settings.import.as_ref().map(|c| c.dir.clone())),
        ("LEGEJO_AUDIOBOOK_IMPORT_DIR", state.settings.audio_import.as_ref().map(|c| c.dir.clone())),
    ];
    for (name, dir) in own {
        let Some(dir) = dir.and_then(|d| d.canonicalize().ok()) else { continue };
        anyhow::ensure!(!dir.starts_with(&root) && !root.starts_with(&dir), "the folder and {name} must not be inside one another");
    }
    Ok(())
}

/// One pass over the folder. With `retry`, files that could not be read
/// before are tried again.
pub(crate) async fn scan(state: &AppState, config: &ImportDir, settle: Duration, retry: bool) -> anyhow::Result<Scan> {
    let root = std::path::absolute(&config.dir)?;
    check_apart(state, &root)?;
    let (owner_id, owner_name) = crate::importdir::owner(state, config, "LEGEJO_LIBRARY_USER").await?;
    let mut done = Scan::default();

    // What a process that died was adding is new again.
    sqlx::query("DELETE FROM library_files WHERE owner_id = $1 AND claimed_at IS NOT NULL AND claimed_at < $2")
        .bind(owner_id)
        .bind(crate::db::ts_in_hours(-STALE_HOURS))
        .execute(&state.db)
        .await?;
    let mut rows: Vec<Row> = sqlx::query_as(
        "SELECT id, path, size, mtime, sha256, book_id, error, missing_at FROM library_files
         WHERE owner_id = $1 AND claimed_at IS NULL ORDER BY id",
    )
    .bind(owner_id)
    .fetch_all(&state.db)
    .await?;

    let dir = root.clone();
    let files = match tokio::task::spawn_blocking(move || walk(&dir)).await? {
        Ok((files, skipped)) => {
            done.skipped = skipped;
            files
        }
        Err(e) => {
            // Not mounted: every book is missing, and none is removed.
            for row in rows.iter().filter(|r| r.missing_at.is_none()) {
                set_missing(state, row).await?;
            }
            return Err(e.into());
        }
    };

    let mut failed_before = HashSet::new();
    if retry {
        for row in rows.iter().filter(|r| r.error.is_some()) {
            sqlx::query("DELETE FROM library_files WHERE id = $1").bind(row.id).execute(&state.db).await?;
            failed_before.insert(row.path.clone());
        }
        rows.retain(|r| r.error.is_none());
    }

    // The files that are where they were, and those that are not.
    let mut held: HashSet<String> = HashSet::new();
    let mut gone: Vec<Row> = Vec::new();
    for row in rows.iter().filter(|r| r.missing_at.is_none()) {
        let stamp = Stamp { size: row.size, mtime: row.mtime };
        let same = match files.get(&row.path) {
            Some(now) if *now == stamp => true,
            // Touched, or written anew: the content tells which.
            Some(now) => match hash(&root.join(&row.path)).await {
                Ok(sha) if sha == row.sha256 => {
                    sqlx::query("UPDATE library_files SET size = $1, mtime = $2 WHERE id = $3")
                        .bind(now.size)
                        .bind(now.mtime)
                        .bind(row.id)
                        .execute(&state.db)
                        .await?;
                    true
                }
                Ok(_) => false,
                // Being written, or out of reach for now: the next pass tells.
                Err(_) => true,
            },
            None => false,
        };
        if same {
            held.insert(row.path.clone());
            point_link(state, &root, row.book_id, &row.path).await;
        } else {
            set_missing(state, row).await?;
            gone.push(row.clone());
        }
    }
    // Back where they were, after the folder was away.
    let mut away: Vec<Row> = rows.iter().filter(|r| r.missing_at.is_some()).cloned().collect();
    let mut still_away = Vec::new();
    for row in away.drain(..) {
        let stamp = Stamp { size: row.size, mtime: row.mtime };
        if files.get(&row.path) == Some(&stamp) && !held.contains(&row.path) && set_here(state, &root, &row, &row.path, stamp).await? {
            held.insert(row.path.clone());
            done.back += usize::from(row.book_id.is_some());
        } else {
            still_away.push(row);
        }
    }
    let newly_gone: HashSet<i64> = gone.iter().map(|r| r.id).collect();
    // One with a book first, then the one that went last.
    gone.reverse();
    still_away.reverse();
    let mut lost: Vec<Row> = gone.into_iter().chain(still_away).collect();
    lost.sort_by_key(|r| r.book_id.is_none());

    // The files not known at their path: moved here, or new.
    let mut fresh: Vec<(String, Stamp)> = files.into_iter().filter(|(path, stamp)| !held.contains(path) && stamp.size > 0).collect();
    fresh.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, stamp) in fresh {
        let file = root.join(&path);
        let settled = || {
            let modified = UNIX_EPOCH + Duration::from_millis(stamp.mtime.max(0) as u64);
            // A time in the future is a clock that is wrong, not a file
            // being written.
            SystemTime::now().duration_since(modified).map_or(true, |age| age >= settle)
        };
        if !settled() {
            continue;
        }
        let sha = match hash(&file).await {
            Ok(sha) => sha,
            Err(e) => {
                tracing::debug!("library folder: {path} could not be read: {e}");
                done.skipped.insert(path);
                continue;
            }
        };
        if let Some(i) = lost.iter().position(|r| r.sha256 == sha) {
            if set_here(state, &root, &lost[i], &path, stamp).await? {
                let row = lost.remove(i);
                if row.book_id.is_some() {
                    done.moved += 1;
                }
            }
            continue;
        }
        if add(state, (owner_id, &owner_name), &root, &path, stamp, &sha, failed_before.contains(&path)).await? {
            done.added += 1;
        }
    }

    // A book whose file is gone, while a copy of it lies elsewhere in the
    // folder: the copy, known as a duplicate until now, is its file.
    for row in lost {
        let Some(book_id) = row.book_id else { continue };
        let copy: Option<(i64, String)> = sqlx::query_as(
            "SELECT id, path FROM library_files
             WHERE owner_id = $1 AND sha256 = $2 AND book_id IS NULL AND missing_at IS NULL AND claimed_at IS NULL AND error IS NULL
             ORDER BY id LIMIT 1",
        )
        .bind(owner_id)
        .bind(&row.sha256)
        .fetch_optional(&state.db)
        .await?;
        if let Some((copy, path)) = copy {
            sqlx::query("DELETE FROM library_files WHERE id = $1").bind(row.id).execute(&state.db).await?;
            attach(state, &root, copy, book_id, &path).await?;
            done.moved += 1;
        } else if newly_gone.contains(&row.id) {
            done.missing += 1;
        }
    }
    Ok(done)
}

async fn hash(path: &Path) -> std::io::Result<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || crate::books::sha256_file(&path)).await.map_err(std::io::Error::other)?
}

async fn set_missing(state: &AppState, row: &Row) -> anyhow::Result<()> {
    sqlx::query("UPDATE library_files SET missing_at = $1 WHERE id = $2 AND missing_at IS NULL")
        .bind(now_ts())
        .bind(row.id)
        .execute(&state.db)
        .await?;
    if let Some(book) = row.book_id {
        sqlx::query("UPDATE books SET folder = $1 WHERE id = $2 AND folder IS NOT NULL")
            .bind(MISSING)
            .bind(book)
            .execute(&state.db)
            .await?;
    }
    Ok(())
}

/// A file that was missing is at `path`. False when another process was
/// first to say so.
async fn set_here(state: &AppState, root: &Path, row: &Row, path: &str, stamp: Stamp) -> anyhow::Result<bool> {
    let taken: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_files o JOIN library_files r ON r.id = $1
         WHERE o.owner_id = r.owner_id AND o.path = $2 AND o.missing_at IS NULL",
    )
    .bind(row.id)
    .bind(path)
    .fetch_one(&state.db)
    .await?;
    if taken > 0 {
        return Ok(false);
    }
    let n = sqlx::query(
        "UPDATE library_files SET path = $1, size = $2, mtime = $3, missing_at = NULL WHERE id = $4 AND missing_at IS NOT NULL",
    )
    .bind(path)
    .bind(stamp.size)
    .bind(stamp.mtime)
    .bind(row.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    if let Some(book) = row.book_id {
        attach(state, root, row.id, book, path).await?;
    }
    Ok(true)
}

/// The file of `row`, at `path`, is the book's.
async fn attach(state: &AppState, root: &Path, row: i64, book: i64, path: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE library_files SET book_id = $1, claimed_at = NULL WHERE id = $2").bind(book).bind(row).execute(&state.db).await?;
    // Text that could not be read while the file was away is read again.
    sqlx::query(
        "UPDATE books SET folder = $1,
            text_sha256 = CASE WHEN text_hash IS NULL THEN NULL ELSE text_sha256 END,
            text_chars_sha256 = CASE WHEN text_chars = 0 THEN NULL ELSE text_chars_sha256 END
         WHERE id = $2",
    )
    .bind(HERE)
    .bind(book)
    .execute(&state.db)
    .await?;
    point_link(state, root, Some(book), path).await;
    Ok(())
}

/// Make sure the book's link in the data directory leads to `path` in the
/// folder: it may have moved, or the data directory be a cache that was
/// emptied.
async fn point_link(state: &AppState, root: &Path, book: Option<i64>, path: &str) {
    let Some(book) = book else { return };
    let found: Result<Option<(String, String)>, _> =
        sqlx::query_as("SELECT uuid, format FROM books WHERE id = $1").bind(book).fetch_optional(&state.db).await;
    let Ok(Some((uuid, format))) = found else { return };
    if let Err(e) = link(&root.join(path), &book_path(state, &uuid, Format::parse(&format))) {
        tracing::warn!("library folder: {path} could not be linked from the data directory: {e}");
    }
}

/// Is this one of the links to a file in the library folder?
pub(crate) fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Point `at`, a book's place in the data directory, to `file`. A file of
/// Legejo's own that is there is left alone.
pub(crate) fn link(file: &Path, at: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(at) {
        Ok(m) if !m.file_type().is_symlink() => return Err(std::io::Error::other("the book has a file of its own")),
        Ok(_) if std::fs::read_link(at).is_ok_and(|to| to == file) => return Ok(()),
        _ => {}
    }
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = at.with_extension(format!("{}.tmp", crate::books::new_uuid()));
    std::os::unix::fs::symlink(file, &tmp)?;
    std::fs::rename(&tmp, at).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// A file not seen before: note it, and make it a book unless the owner has
/// it already. True when a book was added.
async fn add(
    state: &AppState,
    (owner_id, owner_name): (i64, &str),
    root: &Path,
    path: &str,
    stamp: Stamp,
    sha: &str,
    failed_before: bool,
) -> anyhow::Result<bool> {
    // The row is the claim: only one process gets to write it.
    let row: Option<i64> = sqlx::query_scalar(
        "INSERT INTO library_files (owner_id, path, size, mtime, sha256, claimed_at) VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(owner_id)
    .bind(path)
    .bind(stamp.size)
    .bind(stamp.mtime)
    .bind(sha)
    .bind(now_ts())
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else { return Ok(false) };

    let same: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT id, uuid, format FROM books WHERE owner_id = $1 AND (file_sha256 = $2 OR upload_sha256 = $2) ORDER BY id LIMIT 1",
    )
    .bind(owner_id)
    .bind(sha)
    .fetch_optional(&state.db)
    .await?;
    if let Some((book, uuid, format)) = same {
        // A link no row speaks for was left by a process that died between
        // the book and the row.
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_files WHERE book_id = $1").bind(book).fetch_one(&state.db).await?;
        if rows == 0 && is_link(&book_path(state, &uuid, Format::parse(&format))) {
            attach(state, root, row, book, path).await?;
            return Ok(true);
        }
        tracing::info!("library folder: {path} is already in {owner_name}'s library");
        settle_row(state, row, None).await?;
        return Ok(false);
    }

    let file = root.join(path);
    let added = if stamp.size as u64 > state.settings.max_upload_bytes as u64 {
        Err(format!("larger than LEGEJO_MAX_UPLOAD_MB ({} MB)", state.settings.max_upload_bytes / (1024 * 1024)))
    } else {
        match tokio::fs::read(&file).await {
            Err(e) => Err(format!("cannot read the file: {e}")),
            Ok(bytes) => match crate::books::store_linked(state, owner_id, &bytes, &file).await {
                Ok(added) => added,
                Err(_) => Err("internal error while adding the book".to_string()),
            },
        }
    };
    match added {
        Ok(book) => {
            attach(state, root, row, book.id, path).await?;
            let details = json!({ "book_id": book.id, "title": book.title, "owner": owner_name, "file": path });
            crate::audit::log(state, None, "book.library_added", details).await;
            Ok(true)
        }
        Err(why) => {
            if !failed_before {
                tracing::warn!("library folder: {path}: {why}");
                crate::audit::log(state, None, "book.library_failed", json!({ "file": path, "error": why })).await;
            }
            settle_row(state, row, Some(&why)).await?;
            Ok(false)
        }
    }
}

/// The file is known, and no book comes of it.
async fn settle_row(state: &AppState, row: i64, error: Option<&str>) -> anyhow::Result<()> {
    match error {
        Some(e) => sqlx::query("UPDATE library_files SET claimed_at = NULL, error = $1 WHERE id = $2").bind(e).bind(row),
        None => sqlx::query("UPDATE library_files SET claimed_at = NULL WHERE id = $1").bind(row),
    }
    .execute(&state.db)
    .await?;
    Ok(())
}

/// Where in the folder a book lies, or lay.
pub(crate) async fn path_of(state: &AppState, book_id: i64) -> Option<String> {
    sqlx::query_scalar("SELECT path FROM library_files WHERE book_id = $1 ORDER BY id LIMIT 1")
        .bind(book_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
}

/// Does the book's file lie in the library folder, where it is not written to?
pub(crate) async fn in_folder(state: &AppState, book_id: i64) -> anyhow::Result<bool> {
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM books WHERE id = $1 AND folder IS NOT NULL").bind(book_id).fetch_one(&state.db).await?;
    Ok(n > 0)
}

/// POST /api/books/{id}/copy: give a book of the library folder a file of
/// its own in the data directory, which can be repaired and carries the
/// catalog's metadata. The file in the folder stays, and is not added again.
pub async fn copy_into_library(
    State(state): State<AppState>,
    user: crate::auth::AuthUser,
    UrlPath(id): UrlPath<i64>,
) -> Result<StatusCode, Response> {
    let book: Option<Book> = sqlx::query_as(&format!("SELECT {BOOK_COLUMNS} FROM books WHERE id = $1 AND owner_id = $2"))
        .bind(id)
        .bind(user.0.id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| internal(e.into()))?;
    let mut book = book.ok_or_else(not_found)?;
    if book.folder.is_none() {
        return Err((StatusCode::CONFLICT, Json(json!({ "error": "the book is not in the library folder" }))).into_response());
    }
    let path = book_path(&state, &book.uuid, Format::parse(&book.format));
    copy_file(&path).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            (StatusCode::CONFLICT, Json(json!({ "error": "the file is not in the library folder now" }))).into_response()
        }
        _ => internal(e.into()),
    })?;
    state.storage.persist(&path).await.map_err(internal)?;
    let mut tx = state.db.begin().await.map_err(|e| internal(e.into()))?;
    for sql in ["UPDATE library_files SET book_id = NULL WHERE book_id = $1", "UPDATE books SET folder = NULL WHERE id = $1"] {
        sqlx::query(sql).bind(id).execute(&mut *tx).await.map_err(|e| internal(e.into()))?;
    }
    tx.commit().await.map_err(|e| internal(e.into()))?;
    book.folder = None;
    // Edits made while the file could not be written to go into the copy.
    if let Err(e) = tend_file(&state, &book, false).await {
        tracing::warn!("could not write metadata into {}: {e:#}", book.uuid);
    }
    let details = json!({ "book_id": book.id, "title": book.title });
    crate::audit::log(&state, crate::audit::by(&user.0), "book.copied_into_library", details).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Replace a link by a copy of what it points to.
async fn copy_file(link: &Path) -> std::io::Result<()> {
    let tmp: PathBuf = link.with_extension(format!("{}.tmp", crate::books::new_uuid()));
    let copied = match copy_content(link, &tmp).await {
        Ok(()) => tokio::fs::rename(&tmp, link).await,
        Err(e) => Err(e),
    };
    if copied.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    copied
}

/// Copy a file without its permissions: a file of the library folder may be
/// read-only, and the copy is Legejo's own.
pub(crate) async fn copy_content(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut from = tokio::fs::File::open(from).await?;
    let mut to = tokio::fs::File::create(to).await?;
    tokio::io::copy(&mut from, &mut to).await?;
    to.sync_all().await
}
