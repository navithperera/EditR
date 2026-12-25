-- Rebuildable database in Application Support/VaultData/<vault-id>/.
BEGIN IMMEDIATE;

CREATE TABLE IF NOT EXISTS file_state (
    path TEXT PRIMARY KEY,
    mtime_secs INTEGER NOT NULL,
    mtime_nanos INTEGER NOT NULL CHECK (mtime_nanos BETWEEN 0 AND 999999999),
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS pending_history (path TEXT PRIMARY KEY) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    note_type TEXT NOT NULL,
    updated TEXT NOT NULL,
    summary TEXT NOT NULL,
    tags TEXT NOT NULL,
    body TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS note_search USING fts5(
    title, tags, body,
    content='notes', content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN
    INSERT INTO note_search(rowid, title, tags, body)
    VALUES (new.id, new.title, new.tags, new.body);
END;
CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN
    INSERT INTO note_search(note_search, rowid, title, tags, body)
    VALUES ('delete', old.id, old.title, old.tags, old.body);
END;
CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE ON notes BEGIN
    INSERT INTO note_search(note_search, rowid, title, tags, body)
    VALUES ('delete', old.id, old.title, old.tags, old.body);
    INSERT INTO note_search(rowid, title, tags, body)
    VALUES (new.id, new.title, new.tags, new.body);
END;

CREATE TABLE IF NOT EXISTS note_links (
    target TEXT NOT NULL,
    source TEXT NOT NULL,
    PRIMARY KEY (target, source)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS links_by_source ON note_links(source);

-- Older indexes have no wikilinks. Revisit their Markdown on the next sync.
INSERT OR IGNORE INTO pending_history
    SELECT path FROM notes WHERE (SELECT user_version FROM pragma_user_version) = 0;
DELETE FROM file_state WHERE path IN (
    SELECT path FROM notes WHERE (SELECT user_version FROM pragma_user_version) = 0
);
DELETE FROM notes WHERE (SELECT user_version FROM pragma_user_version) = 0;
-- Topic sections inside each note, for the Memory Atlas and INDEX.md.
CREATE TABLE IF NOT EXISTS note_sections (
    path TEXT NOT NULL,
    ord INTEGER NOT NULL,
    heading TEXT NOT NULL,
    statements INTEGER NOT NULL CHECK (statements >= 0),
    PRIMARY KEY (path, ord)
) WITHOUT ROWID;
-- Sub-branches (### headings) inside sections, and each note's place in the memory map.
CREATE TABLE IF NOT EXISTS note_subsections (
    path TEXT NOT NULL,
    section TEXT NOT NULL,
    ord INTEGER NOT NULL,
    heading TEXT NOT NULL,
    statements INTEGER NOT NULL CHECK (statements >= 0),
    PRIMARY KEY (path, section, ord)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS note_branch (
    path TEXT PRIMARY KEY,
    branch TEXT NOT NULL
) WITHOUT ROWID;
-- Short readable titles for history entries and proposals, written by Apple Intelligence.
-- They describe changes and live here in Application Support, never in the vault.
CREATE TABLE IF NOT EXISTS titles (
    key TEXT PRIMARY KEY,
    title TEXT NOT NULL
) WITHOUT ROWID;
-- One row per current statement, so search returns the matching bullet with its section.
-- level is the statement's sensitivity, or its note's when higher: 0 normal, 1 personal,
-- 2 private. key identifies the statement's words for provenance and vectors.
CREATE TABLE IF NOT EXISTS statements (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL,
    line INTEGER NOT NULL,
    title TEXT NOT NULL,
    heading TEXT NOT NULL,
    sub TEXT,
    text TEXT NOT NULL,
    key TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 0 CHECK (level BETWEEN 0 AND 2)
);
CREATE INDEX IF NOT EXISTS statements_by_path ON statements(path);
CREATE VIRTUAL TABLE IF NOT EXISTS statement_search USING fts5(
    text, heading, title,
    content='statements', content_rowid='id',
    tokenize='porter unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS statements_ai AFTER INSERT ON statements BEGIN
    INSERT INTO statement_search(rowid, text, heading, title)
    VALUES (new.id, new.text, new.heading, new.title);
END;
CREATE TRIGGER IF NOT EXISTS statements_ad AFTER DELETE ON statements BEGIN
    INSERT INTO statement_search(statement_search, rowid, text, heading, title)
    VALUES ('delete', old.id, old.text, old.heading, old.title);
END;
CREATE TRIGGER IF NOT EXISTS statements_au AFTER UPDATE ON statements BEGIN
    INSERT INTO statement_search(statement_search, rowid, text, heading, title)
    VALUES ('delete', old.id, old.text, old.heading, old.title);
    INSERT INTO statement_search(rowid, text, heading, title)
    VALUES (new.id, new.text, new.heading, new.title);
END;
-- Meaning vectors for semantic search, by statement key, when the owner turns it on.
CREATE TABLE IF NOT EXISTS statement_vectors (
    key TEXT PRIMARY KEY,
    vector BLOB NOT NULL
) WITHOUT ROWID;
-- Version 1 reclassifies notes by folder; later versions index sections, branches and
-- statements. Upgrades from any of them revisit every note.
UPDATE file_state SET mtime_secs = -1, sha256 = printf('%064d', 0)
WHERE path IN (SELECT path FROM notes)
  AND (SELECT user_version FROM pragma_user_version) IN (1, 2, 3, 4, 5, 6);
-- Version 6 indexes statements. Version 7 reads levels past a byte-order mark and treats an
-- unknown note sensitivity as private.
PRAGMA user_version = 7;
COMMIT;
