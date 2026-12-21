-- Chinese and Japanese are written without spaces, and FTS5 keeps a run of
-- such characters as one word, so a search could only find its start. A
-- part with CJK text is also kept here with a space around each such
-- character (fulltext.rs: `spaced`), so that each is a word of its own; a
-- search looks in both tables. The worker fills it for the text already
-- stored (`fill_cjk`), and new text is added as it is indexed.
CREATE VIRTUAL TABLE book_text_cjk_fts USING fts5(
    body,
    tokenize='unicode61 remove_diacritics 0'
);

CREATE TRIGGER book_text_cjk_fts_delete AFTER DELETE ON book_text BEGIN
    DELETE FROM book_text_cjk_fts WHERE rowid = old.id;
END;
