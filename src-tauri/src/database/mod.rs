use crate::config::AppSettings;
use crate::errors::AppResult;
use crate::jobs::JobRecord;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub tool_id: String,
    pub file_size: u64,
    pub processed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolUsageStat {
    pub tool_id: String,
    pub count: u64,
    pub last_used_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub updated_at: String,
    pub created_at: String,
    pub version_count: u64,
    pub asset_count: u64,
}

impl Database {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> AppResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT 'general',
                content_text TEXT NOT NULL DEFAULT '',
                metadata_json TEXT NOT NULL DEFAULT '{}',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS project_versions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT NOT NULL,
                version_number INTEGER NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                content_text TEXT NOT NULL,
                metadata_json TEXT NOT NULL DEFAULT '{}',
                created_at TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS project_assets (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT NOT NULL,
                filename TEXT NOT NULL,
                mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
                sha256 TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                UNIQUE(project_id, filename),
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS jobs (
                id TEXT PRIMARY KEY,
                tool_id TEXT NOT NULL,
                operation_name TEXT NOT NULL,
                status TEXT NOT NULL,
                progress INTEGER NOT NULL DEFAULT 0,
                message TEXT NOT NULL DEFAULT '',
                error_message TEXT,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                output_path TEXT
            );

            CREATE TABLE IF NOT EXISTS recent_files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                file_name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                tool_id TEXT NOT NULL,
                file_size INTEGER NOT NULL DEFAULT 0,
                processed_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tool_usage (
                tool_id TEXT PRIMARY KEY,
                use_count INTEGER NOT NULL DEFAULT 0,
                last_used_at TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let conn = self.conn.lock().expect("db mutex poisoned");
        f(&conn)
    }

    pub fn sqlite_version(&self) -> AppResult<String> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let ver: String = conn.query_row("SELECT sqlite_version()", [], |r| r.get(0))?;
        Ok(ver)
    }

    pub fn load_settings(&self, app_data_dir: &Path) -> AppResult<AppSettings> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(json) = raw {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&json) {
                return Ok(parsed);
            }
        }
        Ok(AppSettings::default_with_dirs(app_data_dir))
    }

    pub fn save_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let json = serde_json::to_string(settings)
            .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn upsert_job(&self, job: &JobRecord) -> AppResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO jobs (id, tool_id, operation_name, status, progress, message, error_message, started_at, finished_at, output_path)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               progress = excluded.progress,
               message = excluded.message,
               error_message = excluded.error_message,
               finished_at = excluded.finished_at,
               output_path = excluded.output_path",
            params![
                job.id,
                job.tool_id,
                job.operation_name,
                job.status.as_str(),
                job.progress as i64,
                job.message,
                job.error_message,
                job.started_at,
                job.finished_at,
                job.output_path,
            ],
        )?;
        Ok(())
    }

    pub fn list_jobs(&self, limit: usize) -> AppResult<Vec<JobRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, tool_id, operation_name, status, progress, message, error_message, started_at, finished_at, output_path
             FROM jobs ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let status_str: String = r.get(3)?;
            Ok(JobRecord {
                id: r.get(0)?,
                tool_id: r.get(1)?,
                operation_name: r.get(2)?,
                status: crate::jobs::JobStatus::parse(&status_str),
                progress: r.get::<_, i64>(4)? as u8,
                message: r.get(5)?,
                error_message: r.get(6)?,
                started_at: r.get(7)?,
                finished_at: r.get(8)?,
                output_path: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn record_recent_file(
        &self,
        file_name: &str,
        file_path: &str,
        tool_id: &str,
        file_size: u64,
    ) -> AppResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO recent_files (file_name, file_path, tool_id, file_size, processed_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![file_name, file_path, tool_id, file_size as i64, now],
        )?;
        conn.execute(
            "INSERT INTO tool_usage (tool_id, use_count, last_used_at)
             VALUES (?1, 1, ?2)
             ON CONFLICT(tool_id) DO UPDATE SET
               use_count = use_count + 1,
               last_used_at = excluded.last_used_at",
            params![tool_id, now],
        )?;
        Ok(())
    }

    pub fn list_recent_files(&self, limit: usize) -> AppResult<Vec<RecentFile>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, file_name, file_path, tool_id, file_size, processed_at
             FROM recent_files ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(RecentFile {
                id: r.get(0)?,
                file_name: r.get(1)?,
                file_path: r.get(2)?,
                tool_id: r.get(3)?,
                file_size: r.get::<_, i64>(4)? as u64,
                processed_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_top_tools(&self, limit: usize) -> AppResult<Vec<ToolUsageStat>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT tool_id, use_count, last_used_at FROM tool_usage ORDER BY use_count DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(ToolUsageStat {
                tool_id: r.get(0)?,
                count: r.get::<_, i64>(1)? as u64,
                last_used_at: r.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_recent_projects(&self, limit: usize) -> AppResult<Vec<ProjectSummary>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT p.id, p.name, p.kind, p.updated_at, p.created_at,
                    (SELECT COUNT(*) FROM project_versions v WHERE v.project_id = p.id),
                    (SELECT COUNT(*) FROM project_assets a WHERE a.project_id = p.id)
             FROM projects p
             ORDER BY p.updated_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(ProjectSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                updated_at: r.get(3)?,
                created_at: r.get(4)?,
                version_count: r.get::<_, i64>(5)? as u64,
                asset_count: r.get::<_, i64>(6)? as u64,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_jobs(&self, ids: &[String]) -> AppResult<usize> {
        if ids.is_empty() {
            return Ok(0);
        }
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut deleted = 0usize;
        for id in ids {
            deleted += conn.execute(
                "DELETE FROM jobs WHERE id = ?1 AND status != 'running' AND status != 'pending'",
                params![id],
            )?;
        }
        Ok(deleted)
    }

    pub fn clear_jobs(&self, scope: &str) -> AppResult<usize> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let deleted = match scope {
            "failed" => conn.execute("DELETE FROM jobs WHERE status = 'failed'", [])?,
            "finished" => conn.execute(
                "DELETE FROM jobs WHERE status IN ('completed', 'failed', 'cancelled')",
                [],
            )?,
            _ => conn.execute(
                "DELETE FROM jobs WHERE status != 'running' AND status != 'pending'",
                [],
            )?,
        };
        Ok(deleted)
    }

    pub fn delete_recent_file(&self, id: i64) -> AppResult<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute("DELETE FROM recent_files WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    pub fn clear_recent_files(&self) -> AppResult<usize> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let deleted = conn.execute("DELETE FROM recent_files", [])?;
        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_sqlite_and_records_recent_file() {
        let db = Database::open_in_memory().unwrap();
        assert!(!db.sqlite_version().unwrap().is_empty());
        db.record_recent_file("rapport.pdf", "C:/tmp/rapport.pdf", "pdf.merge", 1024)
            .unwrap();
        let recents = db.list_recent_files(10).unwrap();
        assert_eq!(recents.len(), 1);
        assert_eq!(recents[0].file_name, "rapport.pdf");
        let top = db.list_top_tools(5).unwrap();
        assert_eq!(top[0].tool_id, "pdf.merge");
        assert_eq!(top[0].count, 1);
    }
}
