CREATE TABLE IF NOT EXISTS sessions (
    id              TEXT PRIMARY KEY,
    title           TEXT,
    started_at      INTEGER NOT NULL,
    ended_at        INTEGER,
    duration_ms     INTEGER,
    language        TEXT NOT NULL DEFAULT 'en-US',
    aec_enabled     INTEGER NOT NULL DEFAULT 1,
    stt_provider    TEXT NOT NULL DEFAULT 'azure',
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS transcript_lines (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    offset_ms       INTEGER NOT NULL,
    stream          TEXT NOT NULL,
    speaker         TEXT NOT NULL,
    text            TEXT NOT NULL,
    confidence      REAL,
    created_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_lines_session ON transcript_lines(session_id, offset_ms);

CREATE TABLE IF NOT EXISTS speaker_renames (
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    original_label  TEXT NOT NULL,
    renamed_label   TEXT NOT NULL,
    PRIMARY KEY (session_id, original_label)
);

CREATE TABLE IF NOT EXISTS settings (
    key             TEXT PRIMARY KEY,
    value           TEXT NOT NULL
);
