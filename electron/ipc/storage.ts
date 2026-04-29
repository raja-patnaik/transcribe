import Database, { type Database as Db } from 'better-sqlite3';
import fs from 'node:fs';
import path from 'node:path';
import { dbPath } from '../paths.js';
import type { StreamKind } from '../dto.js';

const SCHEMA = `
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
`;

export interface SessionRow {
  id: string;
  title: string | null;
  started_at: number;
  ended_at: number | null;
  duration_ms: number | null;
  language: string;
  aec_enabled: number;
  stt_provider: string;
  created_at: number;
}

export interface TranscriptLineRow {
  id: string;
  session_id: string;
  offset_ms: number;
  stream: StreamKind;
  speaker: string;
  text: string;
  confidence: number | null;
  created_at: number;
}

export interface SessionSummaryRow extends SessionRow {
  line_count: number;
}

let db: Db | null = null;

export function openDb(): Db {
  if (db) return db;
  const file = dbPath();
  fs.mkdirSync(path.dirname(file), { recursive: true });
  db = new Database(file);
  db.pragma('journal_mode = WAL');
  db.pragma('foreign_keys = ON');
  db.exec(SCHEMA);
  return db;
}

export function closeDb(): void {
  if (db) {
    db.close();
    db = null;
  }
}

export function createSession(opts: {
  id: string;
  title: string | null;
  language: string;
  aec_enabled: boolean;
}): void {
  const now = Date.now();
  openDb()
    .prepare(
      `INSERT INTO sessions (id, title, started_at, language, aec_enabled, stt_provider, created_at)
       VALUES (?, ?, ?, ?, ?, 'azure', ?)`,
    )
    .run(opts.id, opts.title, now, opts.language, opts.aec_enabled ? 1 : 0, now);
}

export function finalizeSession(id: string, endedAt: number, durationMs: number): void {
  openDb()
    .prepare('UPDATE sessions SET ended_at = ?, duration_ms = ? WHERE id = ?')
    .run(endedAt, durationMs, id);
}

export function insertLine(line: Omit<TranscriptLineRow, 'created_at'>): void {
  openDb()
    .prepare(
      `INSERT INTO transcript_lines (id, session_id, offset_ms, stream, speaker, text, confidence, created_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
    )
    .run(
      line.id,
      line.session_id,
      line.offset_ms,
      line.stream,
      line.speaker,
      line.text,
      line.confidence,
      Date.now(),
    );
}

export function renameSpeaker(sessionId: string, from: string, to: string): number {
  const d = openDb();
  const tx = d.transaction(() => {
    d.prepare(
      `INSERT OR REPLACE INTO speaker_renames (session_id, original_label, renamed_label)
       VALUES (?, ?, ?)`,
    ).run(sessionId, from, to);
    const res = d
      .prepare('UPDATE transcript_lines SET speaker = ? WHERE session_id = ? AND speaker = ?')
      .run(to, sessionId, from);
    return res.changes;
  });
  return tx() as number;
}

export function listSessions(limit: number, offset: number): SessionSummaryRow[] {
  return openDb()
    .prepare(
      `SELECT s.*, COALESCE(COUNT(l.id), 0) AS line_count
       FROM sessions s
       LEFT JOIN transcript_lines l ON l.session_id = s.id
       GROUP BY s.id
       ORDER BY s.started_at DESC
       LIMIT ? OFFSET ?`,
    )
    .all(limit, offset) as SessionSummaryRow[];
}

export function getSession(id: string): SessionRow | undefined {
  return openDb()
    .prepare('SELECT * FROM sessions WHERE id = ?')
    .get(id) as SessionRow | undefined;
}

export function getTranscript(id: string): TranscriptLineRow[] {
  return openDb()
    .prepare(
      'SELECT * FROM transcript_lines WHERE session_id = ? ORDER BY offset_ms ASC',
    )
    .all(id) as TranscriptLineRow[];
}

export function deleteSession(id: string): void {
  openDb().prepare('DELETE FROM sessions WHERE id = ?').run(id);
}
