-- The library folder (LEGEJO_LIBRARY_DIR): files read where they lie.
-- One row for each file seen there. A row without a book is a file that is
-- known but not shown: a duplicate, a book its owner deleted from Legejo or
-- copied into the library, or one that could not be read (error).
CREATE TABLE library_files (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    owner_id   BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    path       TEXT NOT NULL,
    size       BIGINT NOT NULL,
    mtime      BIGINT NOT NULL,
    sha256     TEXT NOT NULL,
    book_id    BIGINT REFERENCES books(id) ON DELETE SET NULL,
    error      TEXT,
    -- Set while a process is adding the file.
    claimed_at TEXT,
    missing_at TEXT
);
CREATE UNIQUE INDEX idx_library_files_path ON library_files (owner_id, path) WHERE missing_at IS NULL;
CREATE INDEX idx_library_files_book ON library_files (book_id);
CREATE INDEX idx_library_files_sha ON library_files (owner_id, sha256);

-- NULL: the file is Legejo's own. 'here': it lies in the library folder.
-- 'missing': it did, and is not there now.
ALTER TABLE books ADD COLUMN folder TEXT;
