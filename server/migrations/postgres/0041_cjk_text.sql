-- Chinese and Japanese are written without spaces, and to_tsvector('simple')
-- keeps a run of such characters as one word, so a search could only find
-- its start. The words of a part are now worked out with a space around each
-- such character (fulltext.rs: `pg_spaced`); the parts already stored with
-- CJK text have theirs worked out again by the worker (`fill_words`), and a
-- search meanwhile reads their text. The class below lists the same ranges
-- as CJK_RANGES in fulltext.rs.
UPDATE book_text SET tsv = NULL
WHERE tsv IS NOT NULL AND body ~ '[\u3040-\u30FF\u31F0-\u31FF\u3400-\u4DBF\u4E00-\u9FFF\uF900-\uFAFF\uFF66-\uFF9D\U00020000-\U0002FA1F\U00030000-\U000323AF]';
