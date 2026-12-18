//! Per-user SQLite storage for preferences, verified model inventory,
//! and optional redacted task history (off by default, 7-day retention).

use medha_core::{MedhaError, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CURRENT_SCHEMA_VERSION: i32 = 1;
pub const HISTORY_RETENTION_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRecord {
    pub id: String,
    pub revision: String,
    pub sha256: String,
    pub license_id: String,
    pub local_path: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskLogEntry {
    pub id: String,
    pub time: i64,
    pub intent_kind: String,
    pub duration_ms: i64,
    pub result_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactedDiagnostics {
    pub schema_version: i32,
    pub history_enabled: bool,
    pub task_log_count: usize,
    pub registered_models: Vec<RedactedModelInfo>,
    pub recent_outcomes: Vec<TaskLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactedModelInfo {
    pub id: String,
    pub revision: String,
    pub license_id: String,
    pub status: String,
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    /// Opens (or creates) the SQLite database at `path` and runs transactional migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| MedhaError::Storage(format!("Failed to create DB directory: {e}")))?;
        }
        let mut conn = Connection::open(path)
            .map_err(|e| MedhaError::Storage(format!("Failed to open SQLite database: {e}")))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| MedhaError::Storage(format!("Failed to enable WAL: {e}")))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| MedhaError::Storage(format!("Failed to enable foreign_keys: {e}")))?;

        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// Opens an in-memory SQLite database for deterministic tests.
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()
            .map_err(|e| MedhaError::Storage(format!("Failed to open in-memory DB: {e}")))?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn set_preference(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        let value_json = serde_json::to_string(value)
            .map_err(|e| MedhaError::Storage(format!("Invalid preference JSON: {e}")))?;
        self.conn
            .execute(
                "INSERT INTO preferences(key, value_json) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![key, value_json],
            )
            .map_err(|e| MedhaError::Storage(format!("Failed to save preference: {e}")))?;
        Ok(())
    }

    pub fn get_preference(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value_json FROM preferences WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| MedhaError::Storage(format!("Failed to query preference: {e}")))?;

        match raw {
            Some(s) => serde_json::from_str(&s)
                .map(Some)
                .map_err(|e| MedhaError::Storage(format!("Corrupt preference JSON: {e}"))),
            None => Ok(None),
        }
    }

    pub fn is_history_enabled(&self) -> Result<bool> {
        Ok(self
            .get_preference("history_enabled")?
            .and_then(|v| v.as_bool())
            .unwrap_or(false))
    }

    pub fn set_history_enabled(&self, enabled: bool) -> Result<()> {
        self.set_preference("history_enabled", &serde_json::Value::Bool(enabled))?;
        if !enabled {
            self.clear_history()?;
        }
        Ok(())
    }

    /// Records a redacted task outcome only if opt-in history is enabled.
    /// Never stores transcripts, audio, screenshots, document text, or full paths.
    pub fn record_task_if_opted_in(&self, entry: &TaskLogEntry) -> Result<bool> {
        if !self.is_history_enabled()? {
            return Ok(false);
        }
        self.prune_expired_history(entry.time)?;
        self.conn
            .execute(
                "INSERT INTO task_log(id, time, intent_kind, duration_ms, result_code)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    entry.id,
                    entry.time,
                    entry.intent_kind,
                    entry.duration_ms,
                    entry.result_code
                ],
            )
            .map_err(|e| MedhaError::Storage(format!("Failed to insert task_log: {e}")))?;
        Ok(true)
    }

    pub fn prune_expired_history(&self, now_unix_secs: i64) -> Result<usize> {
        let cutoff = now_unix_secs.saturating_sub(HISTORY_RETENTION_SECS);
        let deleted = self
            .conn
            .execute("DELETE FROM task_log WHERE time < ?1", params![cutoff])
            .map_err(|e| MedhaError::Storage(format!("Failed to prune history: {e}")))?;
        Ok(deleted)
    }

    pub fn clear_history(&self) -> Result<usize> {
        let deleted = self
            .conn
            .execute("DELETE FROM task_log", [])
            .map_err(|e| MedhaError::Storage(format!("Failed to clear task_log: {e}")))?;
        Ok(deleted)
    }

    pub fn list_task_log(&self) -> Result<Vec<TaskLogEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, time, intent_kind, duration_ms, result_code
                 FROM task_log ORDER BY time DESC LIMIT 100",
            )
            .map_err(|e| MedhaError::Storage(format!("Failed to prepare task_log query: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(TaskLogEntry {
                    id: row.get(0)?,
                    time: row.get(1)?,
                    intent_kind: row.get(2)?,
                    duration_ms: row.get(3)?,
                    result_code: row.get(4)?,
                })
            })
            .map_err(|e| MedhaError::Storage(format!("Failed to query task_log: {e}")))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(
                row.map_err(|e| MedhaError::Storage(format!("Failed to read task_log row: {e}")))?,
            );
        }
        Ok(items)
    }

    pub fn upsert_model(&self, model: &ModelRecord) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO model_inventory(id, revision, sha256, license_id, local_path, status)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   revision = excluded.revision,
                   sha256 = excluded.sha256,
                   license_id = excluded.license_id,
                   local_path = excluded.local_path,
                   status = excluded.status",
                params![
                    model.id,
                    model.revision,
                    model.sha256,
                    model.license_id,
                    model.local_path,
                    model.status
                ],
            )
            .map_err(|e| MedhaError::Storage(format!("Failed to upsert model_inventory: {e}")))?;
        Ok(())
    }

    pub fn list_models(&self) -> Result<Vec<ModelRecord>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, revision, sha256, license_id, local_path, status
                 FROM model_inventory ORDER BY id ASC",
            )
            .map_err(|e| MedhaError::Storage(format!("Failed to prepare model query: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(ModelRecord {
                    id: row.get(0)?,
                    revision: row.get(1)?,
                    sha256: row.get(2)?,
                    license_id: row.get(3)?,
                    local_path: row.get(4)?,
                    status: row.get(5)?,
                })
            })
            .map_err(|e| MedhaError::Storage(format!("Failed to query models: {e}")))?;

        let mut models = Vec::new();
        for row in rows {
            models.push(
                row.map_err(|e| MedhaError::Storage(format!("Failed to read model row: {e}")))?,
            );
        }
        Ok(models)
    }

    pub fn export_redacted_diagnostics(&self) -> Result<RedactedDiagnostics> {
        let history_enabled = self.is_history_enabled()?;
        let recent_outcomes = self.list_task_log()?;
        let registered_models = self
            .list_models()?
            .into_iter()
            .map(|m| RedactedModelInfo {
                id: m.id,
                revision: m.revision,
                license_id: m.license_id,
                status: m.status,
            })
            .collect();

        Ok(RedactedDiagnostics {
            schema_version: CURRENT_SCHEMA_VERSION,
            history_enabled,
            task_log_count: recent_outcomes.len(),
            registered_models,
            recent_outcomes,
        })
    }

    /// Resets preferences and clears redacted task history.
    pub fn reset_all(&self) -> Result<()> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| MedhaError::Storage(format!("Failed to begin reset transaction: {e}")))?;
        tx.execute("DELETE FROM preferences", [])
            .map_err(|e| MedhaError::Storage(format!("Failed to clear preferences: {e}")))?;
        tx.execute("DELETE FROM task_log", [])
            .map_err(|e| MedhaError::Storage(format!("Failed to clear task_log: {e}")))?;
        tx.commit()
            .map_err(|e| MedhaError::Storage(format!("Failed to commit reset: {e}")))?;
        Ok(())
    }
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| MedhaError::Storage(format!("Failed to read user_version: {e}")))?;

    if version < 1 {
        let tx = conn
            .transaction()
            .map_err(|e| MedhaError::Storage(format!("Failed to start migration tx: {e}")))?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS preferences (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS model_inventory (
                id TEXT PRIMARY KEY,
                revision TEXT NOT NULL,
                sha256 TEXT NOT NULL,
                license_id TEXT NOT NULL,
                local_path TEXT NOT NULL,
                status TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS task_log (
                id TEXT PRIMARY KEY,
                time INTEGER NOT NULL,
                intent_kind TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                result_code TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_task_log_time ON task_log(time);
             PRAGMA user_version = 1;",
        )
        .map_err(|e| MedhaError::Storage(format!("Migration v1 failed: {e}")))?;
        tx.commit()
            .map_err(|e| MedhaError::Storage(format!("Failed to commit migration v1: {e}")))?;
    }
    Ok(())
}
