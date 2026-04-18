use std::fs;

use chrono::Utc;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::data_dir;

pub type SessionId = String;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("pool error: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config error: {0}")]
    Config(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewSession {
    pub id: SessionId,
    pub title: Option<String>,
    pub language: String,
    pub aec_enabled: bool,
    pub stt_provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: SessionId,
    pub title: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<i64>,
    pub line_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptLine {
    pub id: String,
    pub session_id: SessionId,
    pub offset_ms: i64,
    pub stream: String,
    pub speaker: String,
    pub text: String,
    pub confidence: Option<f32>,
}

pub struct Storage {
    pool: Pool<SqliteConnectionManager>,
}

impl Storage {
    pub fn open() -> Result<Self, StorageError> {
        let dir = data_dir().map_err(|e| StorageError::Config(e.to_string()))?;
        fs::create_dir_all(&dir)?;
        let path = dir.join("data.sqlite");
        let manager = SqliteConnectionManager::file(&path).with_init(|c| {
            c.execute_batch(include_str!("schema.sql"))?;
            c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
            Ok(())
        });
        let pool = Pool::builder().max_size(4).build(manager)?;
        Ok(Self { pool })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let manager = SqliteConnectionManager::memory().with_init(|c| {
            c.execute_batch(include_str!("schema.sql"))?;
            c.execute_batch("PRAGMA foreign_keys=ON;")?;
            Ok(())
        });
        let pool = Pool::builder().max_size(1).build(manager)?;
        Ok(Self { pool })
    }

    pub fn create_session(&self, s: &NewSession) -> Result<SessionId, StorageError> {
        let now = Utc::now().timestamp_millis();
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT INTO sessions (id, title, started_at, language, aec_enabled, stt_provider, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                s.id,
                s.title,
                now,
                s.language,
                s.aec_enabled as i32,
                s.stt_provider,
                now,
            ],
        )?;
        Ok(s.id.clone())
    }

    pub fn finalize_session(
        &self,
        id: &SessionId,
        ended_at_ms: i64,
    ) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "UPDATE sessions
             SET ended_at = ?1,
                 duration_ms = ?1 - started_at
             WHERE id = ?2",
            rusqlite::params![ended_at_ms, id],
        )?;
        Ok(())
    }

    pub fn insert_line(&self, line: &TranscriptLine) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO transcript_lines (id, session_id, offset_ms, stream, speaker, text, confidence, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                line.id,
                line.session_id,
                line.offset_ms,
                line.stream,
                line.speaker,
                line.text,
                line.confidence,
                now,
            ],
        )?;
        Ok(())
    }

    pub fn rename_speaker(
        &self,
        session_id: &SessionId,
        from: &str,
        to: &str,
    ) -> Result<usize, StorageError> {
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT OR REPLACE INTO speaker_renames (session_id, original_label, renamed_label)
             VALUES (?1, ?2, ?3)",
            rusqlite::params![session_id, from, to],
        )?;
        let n = conn.execute(
            "UPDATE transcript_lines SET speaker = ?1 WHERE session_id = ?2 AND speaker = ?3",
            rusqlite::params![to, session_id, from],
        )?;
        Ok(n)
    }

    pub fn list_sessions(
        &self,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<SessionSummary>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.started_at, s.ended_at, s.duration_ms,
                    (SELECT COUNT(*) FROM transcript_lines l WHERE l.session_id = s.id) AS line_count
             FROM sessions s
             ORDER BY s.started_at DESC
             LIMIT ?1 OFFSET ?2",
        )?;
        let rows = stmt
            .query_map(rusqlite::params![limit, offset], |row| {
                Ok(SessionSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    started_at: row.get(2)?,
                    ended_at: row.get(3)?,
                    duration_ms: row.get(4)?,
                    line_count: row.get::<_, i64>(5)? as u32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_session(&self, id: &SessionId) -> Result<Option<SessionSummary>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.started_at, s.ended_at, s.duration_ms,
                    (SELECT COUNT(*) FROM transcript_lines l WHERE l.session_id = s.id) AS line_count
             FROM sessions s WHERE s.id = ?1",
        )?;
        let mut rows = stmt.query(rusqlite::params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(SessionSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                started_at: row.get(2)?,
                ended_at: row.get(3)?,
                duration_ms: row.get(4)?,
                line_count: row.get::<_, i64>(5)? as u32,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn get_transcript(
        &self,
        id: &SessionId,
    ) -> Result<Vec<TranscriptLine>, StorageError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, offset_ms, stream, speaker, text, confidence
             FROM transcript_lines
             WHERE session_id = ?1
             ORDER BY offset_ms ASC",
        )?;
        let rows = stmt
            .query_map(rusqlite::params![id], |row| {
                Ok(TranscriptLine {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    offset_ms: row.get(2)?,
                    stream: row.get(3)?,
                    speaker: row.get(4)?,
                    text: row.get(5)?,
                    confidence: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete_session(&self, id: &SessionId) -> Result<(), StorageError> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM sessions WHERE id = ?1", rusqlite::params![id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_session(id: &str) -> NewSession {
        NewSession {
            id: id.into(),
            title: Some("test".into()),
            language: "en-US".into(),
            aec_enabled: true,
            stt_provider: "azure".into(),
        }
    }

    #[test]
    fn create_and_list_session() {
        let s = Storage::open_in_memory().unwrap();
        s.create_session(&mk_session("sess-1")).unwrap();
        let list = s.list_sessions(10, 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "sess-1");
    }

    #[test]
    fn cascade_delete_removes_lines() {
        let s = Storage::open_in_memory().unwrap();
        s.create_session(&mk_session("sess-2")).unwrap();
        s.insert_line(&TranscriptLine {
            id: "l-1".into(),
            session_id: "sess-2".into(),
            offset_ms: 10,
            stream: "mic".into(),
            speaker: "You".into(),
            text: "hi".into(),
            confidence: Some(0.95),
        })
        .unwrap();
        assert_eq!(s.get_transcript(&"sess-2".into()).unwrap().len(), 1);
        s.delete_session(&"sess-2".into()).unwrap();
        assert_eq!(s.get_transcript(&"sess-2".into()).unwrap().len(), 0);
    }

    #[test]
    fn rename_speaker_updates_existing_lines() {
        let s = Storage::open_in_memory().unwrap();
        s.create_session(&mk_session("sess-3")).unwrap();
        s.insert_line(&TranscriptLine {
            id: "l-1".into(),
            session_id: "sess-3".into(),
            offset_ms: 10,
            stream: "ref".into(),
            speaker: "Guest-1".into(),
            text: "hello".into(),
            confidence: None,
        })
        .unwrap();
        let n = s.rename_speaker(&"sess-3".into(), "Guest-1", "Alice").unwrap();
        assert_eq!(n, 1);
        let lines = s.get_transcript(&"sess-3".into()).unwrap();
        assert_eq!(lines[0].speaker, "Alice");
    }
}
