use crate::database::{Database, ProjectSummary};
use crate::errors::{AppError, AppResult};
use crate::security::PathValidator;
use crate::storage::AssetStore;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectVersion {
    pub id: i64,
    pub project_id: String,
    pub version_number: i64,
    pub note: String,
    pub content_text: String,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAsset {
    pub id: i64,
    pub project_id: String,
    pub filename: String,
    pub mime_type: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub content_text: String,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
    pub versions: Vec<ProjectVersion>,
    pub assets: Vec<ProjectAsset>,
}

impl Database {
    pub fn list_projects(&self, search: Option<&str>) -> AppResult<Vec<ProjectSummary>> {
        let all = self.list_recent_projects(200)?;
        let q = search.map(str::trim).unwrap_or("").to_lowercase();
        if q.is_empty() {
            return Ok(all);
        }
        Ok(all
            .into_iter()
            .filter(|p| p.name.to_lowercase().contains(&q) || p.kind.to_lowercase().contains(&q))
            .collect())
    }

    pub fn create_project(
        &self,
        name: &str,
        kind: &str,
        content_text: &str,
        metadata_json: &str,
    ) -> AppResult<ProjectDetail> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err(AppError::Validation("nom de projet vide".into()));
        }
        let id = Uuid::new_v4().simple().to_string();
        let now = Utc::now().to_rfc3339();
        let clean_kind = if kind.trim().is_empty() {
            "general"
        } else {
            kind.trim()
        };

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO projects (id, name, kind, content_text, metadata_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![id, clean_name, clean_kind, content_text, metadata_json, now],
            )?;
            conn.execute(
                "INSERT INTO project_versions (project_id, version_number, note, content_text, metadata_json, created_at)
                 VALUES (?1, 1, 'Version initiale', ?2, ?3, ?4)",
                params![id, content_text, metadata_json, now],
            )?;
            Ok(())
        })?;
        self.get_project(&id)
    }

    pub fn get_project(&self, id: &str) -> AppResult<ProjectDetail> {
        self.with_conn(|conn| Self::fetch_project_detail(conn, id))
    }

    pub fn save_project(
        &self,
        id: &str,
        name: &str,
        content_text: &str,
        metadata_json: &str,
        create_version: bool,
        note: Option<&str>,
    ) -> AppResult<ProjectDetail> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err(AppError::Validation("nom de projet vide".into()));
        }
        let now = Utc::now().to_rfc3339();

        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE projects SET name = ?1, content_text = ?2, metadata_json = ?3, updated_at = ?4 WHERE id = ?5",
                params![clean_name, content_text, metadata_json, now, id],
            )?;
            if changed == 0 {
                return Err(AppError::FileNotFound(format!("projet {id}")));
            }
            if create_version {
                let next_ver: i64 = conn.query_row(
                    "SELECT COALESCE(MAX(version_number), 0) + 1 FROM project_versions WHERE project_id = ?1",
                    params![id],
                    |r| r.get(0),
                )?;
                let ver_note = note.unwrap_or("Instantane manuel");
                conn.execute(
                    "INSERT INTO project_versions (project_id, version_number, note, content_text, metadata_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![id, next_ver, ver_note, content_text, metadata_json, now],
                )?;
            }
            Self::fetch_project_detail(conn, id)
        })
    }

    pub fn rename_project(&self, id: &str, new_name: &str) -> AppResult<ProjectDetail> {
        let clean = new_name.trim();
        if clean.is_empty() {
            return Err(AppError::Validation("nom de projet vide".into()));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE projects SET name = ?1, updated_at = ?2 WHERE id = ?3",
                params![clean, now, id],
            )?;
            if changed == 0 {
                return Err(AppError::FileNotFound(format!("projet {id}")));
            }
            Self::fetch_project_detail(conn, id)
        })
    }

    pub fn restore_project_version(
        &self,
        project_id: &str,
        version_id: i64,
    ) -> AppResult<ProjectDetail> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let (ver_num, content_text, metadata_json): (i64, String, String) = conn
                .query_row(
                    "SELECT version_number, content_text, metadata_json FROM project_versions WHERE id = ?1 AND project_id = ?2",
                    params![version_id, project_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?
                .ok_or_else(|| AppError::FileNotFound("version introuvable".into()))?;

            conn.execute(
                "UPDATE projects SET content_text = ?1, metadata_json = ?2, updated_at = ?3 WHERE id = ?4",
                params![content_text, metadata_json, now, project_id],
            )?;

            let next_ver: i64 = conn.query_row(
                "SELECT COALESCE(MAX(version_number), 0) + 1 FROM project_versions WHERE project_id = ?1",
                params![project_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO project_versions (project_id, version_number, note, content_text, metadata_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    project_id,
                    next_ver,
                    format!("Restauration depuis v{ver_num}"),
                    content_text,
                    metadata_json,
                    now
                ],
            )?;
            Self::fetch_project_detail(conn, project_id)
        })
    }

    pub fn delete_project(&self, id: &str, assets: &AssetStore) -> AppResult<bool> {
        let hashes: Vec<String> = self.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT sha256 FROM project_assets WHERE project_id = ?1")?;
            let rows = stmt.query_map(params![id], |r| r.get::<_, String>(0))?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            let deleted = conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
            if deleted == 0 {
                return Ok(Vec::new());
            }
            let mut unreferenced = Vec::new();
            for h in list {
                let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM project_assets WHERE sha256 = ?1",
                    params![h],
                    |r| r.get(0),
                )?;
                if count == 0 {
                    unreferenced.push(h);
                }
            }
            Ok(unreferenced)
        })?;
        for h in hashes {
            assets.remove_if_exists(&h);
        }
        Ok(true)
    }

    pub fn attach_project_asset(
        &self,
        project_id: &str,
        src_path: &Path,
        assets: &AssetStore,
    ) -> AppResult<ProjectDetail> {
        let raw_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| AppError::InvalidPath("nom de pièce jointe invalide".into()))?;
        let filename = PathValidator::sanitize_filename(raw_name)?;
        let stored = assets.store_file(src_path)?;
        let mime = guess_mime(src_path);
        let now = Utc::now().to_rfc3339();

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO project_assets (project_id, filename, mime_type, sha256, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(project_id, filename) DO UPDATE SET
                   mime_type = excluded.mime_type,
                   sha256 = excluded.sha256,
                   size_bytes = excluded.size_bytes",
                params![project_id, filename, mime, stored.sha256, stored.size_bytes as i64, now],
            )?;
            conn.execute(
                "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
                params![now, project_id],
            )?;
            Self::fetch_project_detail(conn, project_id)
        })
    }

    pub fn remove_project_asset(
        &self,
        project_id: &str,
        filename: &str,
        assets: &AssetStore,
    ) -> AppResult<ProjectDetail> {
        let clean = PathValidator::sanitize_filename(filename)?;
        let (detail, orphan_hash) = self.with_conn(|conn| {
            let hash: Option<String> = conn
                .query_row(
                    "SELECT sha256 FROM project_assets WHERE project_id = ?1 AND filename = ?2",
                    params![project_id, clean],
                    |r| r.get(0),
                )
                .optional()?;
            conn.execute(
                "DELETE FROM project_assets WHERE project_id = ?1 AND filename = ?2",
                params![project_id, clean],
            )?;
            let orphan = if let Some(h) = hash {
                let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM project_assets WHERE sha256 = ?1",
                    params![h],
                    |r| r.get(0),
                )?;
                if count == 0 {
                    Some(h)
                } else {
                    None
                }
            } else {
                None
            };
            let detail = Self::fetch_project_detail(conn, project_id)?;
            Ok((detail, orphan))
        })?;
        if let Some(h) = orphan_hash {
            assets.remove_if_exists(&h);
        }
        Ok(detail)
    }

    pub fn resolve_project_asset_hash(
        &self,
        project_id: &str,
        filename: &str,
    ) -> AppResult<String> {
        let clean = PathValidator::sanitize_filename(filename)?;
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT sha256 FROM project_assets WHERE project_id = ?1 AND filename = ?2",
                params![project_id, clean],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::FileNotFound(clean))
        })
    }

    fn fetch_project_detail(conn: &Connection, id: &str) -> AppResult<ProjectDetail> {
        let (name, kind, content_text, metadata_json, created_at, updated_at): (
            String,
            String,
            String,
            String,
            String,
            String,
        ) = conn
            .query_row(
                "SELECT name, kind, content_text, metadata_json, created_at, updated_at FROM projects WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::FileNotFound(format!("projet {id}")))?;

        let mut v_stmt = conn.prepare(
            "SELECT id, project_id, version_number, note, content_text, metadata_json, created_at
             FROM project_versions WHERE project_id = ?1 ORDER BY version_number DESC",
        )?;
        let v_rows = v_stmt.query_map(params![id], |r| {
            Ok(ProjectVersion {
                id: r.get(0)?,
                project_id: r.get(1)?,
                version_number: r.get(2)?,
                note: r.get(3)?,
                content_text: r.get(4)?,
                metadata_json: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        let mut versions = Vec::new();
        for v in v_rows {
            versions.push(v?);
        }

        let mut a_stmt = conn.prepare(
            "SELECT id, project_id, filename, mime_type, sha256, size_bytes, created_at
             FROM project_assets WHERE project_id = ?1 ORDER BY filename ASC",
        )?;
        let a_rows = a_stmt.query_map(params![id], |r| {
            Ok(ProjectAsset {
                id: r.get(0)?,
                project_id: r.get(1)?,
                filename: r.get(2)?,
                mime_type: r.get(3)?,
                sha256: r.get(4)?,
                size_bytes: r.get::<_, i64>(5)? as u64,
                created_at: r.get(6)?,
            })
        })?;
        let mut assets = Vec::new();
        for a in a_rows {
            assets.push(a?);
        }

        Ok(ProjectDetail {
            id: id.to_string(),
            name,
            kind,
            content_text,
            metadata_json,
            created_at,
            updated_at,
            versions,
            assets,
        })
    }
}

fn guess_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("pdf") => "application/pdf",
        Some("tex") => "application/x-tex",
        Some("csv") => "text/csv",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::TempWorkspace;

    #[test]
    fn project_lifecycle_versions_and_dedup_assets() {
        let base = std::env::temp_dir().join("rustpdf_proj_tests");
        let ws = TempWorkspace::create(&base, "proj").unwrap();
        let store = AssetStore::new(ws.path()).unwrap();
        let db = Database::open_in_memory().unwrap();

        let p = db
            .create_project("Article Rust", "latex", "\\section{Intro}", "{}")
            .unwrap();
        assert_eq!(p.versions.len(), 1);

        let updated = db
            .save_project(
                &p.id,
                "Article Rust v2",
                "\\section{Corps}",
                "{}",
                true,
                Some("Chapitre 1"),
            )
            .unwrap();
        assert_eq!(updated.versions.len(), 2);

        let v1_id = updated.versions.last().unwrap().id;
        let restored = db.restore_project_version(&p.id, v1_id).unwrap();
        assert_eq!(restored.content_text, "\\section{Intro}");
        assert_eq!(restored.versions.len(), 3);

        let asset_file = ws.child("fig.png");
        std::fs::write(&asset_file, b"fake-png-bytes").unwrap();
        let with_asset = db.attach_project_asset(&p.id, &asset_file, &store).unwrap();
        assert_eq!(with_asset.assets.len(), 1);
        let hash = with_asset.assets[0].sha256.clone();
        assert!(store.resolve_hash(&hash).is_ok());

        db.delete_project(&p.id, &store).unwrap();
        assert!(store.resolve_hash(&hash).is_err());
    }
}
