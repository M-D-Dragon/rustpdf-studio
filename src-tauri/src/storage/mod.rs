use crate::errors::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Isolated per-job temporary directory that automatically deletes itself on drop.
pub struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    pub fn create(base_temp_dir: &Path, prefix: &str) -> AppResult<Self> {
        fs::create_dir_all(base_temp_dir)?;
        let id = Uuid::new_v4().simple().to_string();
        let dir_name = format!("rps_{prefix}_{}", &id[..12]);
        let root = base_temp_dir.join(dir_name);
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn child(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        if self.root.exists() {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

/// Removes leftover `rps_*` temporary directories from previous crashed runs.
pub fn cleanup_orphan_temp_dirs(base_temp_dir: &Path) -> AppResult<usize> {
    if !base_temp_dir.exists() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(base_temp_dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("rps_") {
            let path = entry.path();
            if path.is_dir() && fs::remove_dir_all(&path).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

/// Content-addressed disk storage for project attachments (prevents storing large BLOBs in SQLite).
#[derive(Clone)]
pub struct AssetStore {
    root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct StoredAsset {
    pub sha256: String,
    pub size_bytes: u64,
    pub stored_path: PathBuf,
}

impl AssetStore {
    pub fn new(app_data_dir: &Path) -> AppResult<Self> {
        let root = app_data_dir.join("assets");
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    /// Streams a source file into SHA-256 content-addressed storage without loading it wholly into RAM.
    pub fn store_file(&self, src_path: &Path) -> AppResult<StoredAsset> {
        let mut file = File::open(src_path)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            total = total.saturating_add(n as u64);
        }
        let digest = hex::encode(hasher.finalize());
        let bucket = self.root.join(&digest[..2]);
        fs::create_dir_all(&bucket)?;
        let dest = bucket.join(&digest);
        if !dest.exists() {
            fs::copy(src_path, &dest)?;
        }
        Ok(StoredAsset {
            sha256: digest,
            size_bytes: total,
            stored_path: dest,
        })
    }

    pub fn resolve_hash(&self, sha256: &str) -> AppResult<PathBuf> {
        if sha256.len() < 8 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AppError::InvalidPath("hash d'asset invalide".into()));
        }
        let path = self.root.join(&sha256[..2]).join(sha256);
        if !path.exists() {
            return Err(AppError::FileNotFound(path.to_string_lossy().to_string()));
        }
        Ok(path)
    }

    pub fn remove_if_exists(&self, sha256: &str) {
        if sha256.len() >= 8 && sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            let path = self.root.join(&sha256[..2]).join(sha256);
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_workspace_drops_cleanly() {
        let base = std::env::temp_dir().join("rustpdf_studio_test_base");
        let path_copy;
        {
            let ws = TempWorkspace::create(&base, "unit").unwrap();
            path_copy = ws.path().to_path_buf();
            fs::write(ws.child("sample.txt"), b"hello").unwrap();
            assert!(path_copy.exists());
        }
        assert!(!path_copy.exists());
        let _ = fs::remove_dir_all(&base);
    }
}
