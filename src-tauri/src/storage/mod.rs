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

/// Safely moves a verified temporary output into `final_target`, removing `original_input` if requested.
pub fn commit_output_replacing(
    temp_output: &Path,
    original_input: &Path,
    final_target: &Path,
    delete_original: bool,
) -> AppResult<u64> {
    let meta = fs::metadata(temp_output)?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(AppError::Processing(
            "le fichier généré est vide ou introuvable".into(),
        ));
    }

    if let Some(parent) = final_target.parent() {
        fs::create_dir_all(parent)?;
    }

    // Write via staging file in target dir first so cross-drive moves cannot leave a truncated target
    let staging = final_target.with_extension(format!(
        "{}.rps_tmp",
        final_target
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("out")
    ));
    fs::copy(temp_output, &staging)?;
    if final_target.exists() {
        fs::remove_file(final_target)?;
    }
    fs::rename(&staging, final_target)?;

    let out_bytes = fs::metadata(final_target)?.len();
    if delete_original && original_input.exists() && original_input != final_target {
        let _ = fs::remove_file(original_input);
    }
    Ok(out_bytes)
}

/// Same-directory RAII staging file for zero-copy atomic replacement of large files (e.g. multi-GB videos).
pub struct StagingFile {
    path: PathBuf,
    committed: bool,
}

impl StagingFile {
    pub fn for_target(final_target: &Path) -> AppResult<Self> {
        if let Some(parent) = final_target.parent() {
            fs::create_dir_all(parent)?;
        }
        let parent = final_target
            .parent()
            .ok_or_else(|| AppError::InvalidPath("dossier cible introuvable".into()))?;
        let stem = final_target
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let ext = final_target
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("tmp");
        let id = Uuid::new_v4().simple().to_string();
        let path = parent.join(format!(".{stem}.rps_{}.{ext}", &id[..10]));
        Ok(Self {
            path,
            committed: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Atomically moves the verified staging file onto `final_target`, removing `original_input` after success.
    pub fn commit_and_replace(
        mut self,
        original_input: &Path,
        final_target: &Path,
        delete_original: bool,
    ) -> AppResult<u64> {
        let meta = fs::metadata(&self.path)?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(AppError::Processing(
                "le fichier généré est vide ou introuvable".into(),
            ));
        }

        // If replacing the exact same path, move original to a backup first so rename is atomic and reversible on error.
        let mut backup_path: Option<PathBuf> = None;
        if original_input == final_target && final_target.exists() {
            let bak = final_target.with_extension(format!(
                "rps_bak_{}",
                &Uuid::new_v4().simple().to_string()[..8]
            ));
            fs::rename(final_target, &bak)?;
            backup_path = Some(bak);
        } else if final_target.exists() {
            fs::remove_file(final_target)?;
        }

        if let Err(err) = fs::rename(&self.path, final_target) {
            if let Some(bak) = backup_path {
                let _ = fs::rename(bak, final_target);
            }
            return Err(err.into());
        }
        self.committed = true;

        if let Some(bak) = backup_path {
            let _ = fs::remove_file(bak);
        } else if delete_original && original_input.exists() && original_input != final_target {
            let _ = fs::remove_file(original_input);
        }
        Ok(fs::metadata(final_target)?.len())
    }
}

impl Drop for StagingFile {
    fn drop(&mut self) {
        if !self.committed && self.path.exists() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Builds the output path when `replace_original` is active, preserving stem & folder with `new_ext`.
pub fn sibling_output_path(original_input: &Path, new_ext: &str) -> AppResult<PathBuf> {
    let parent = original_input
        .parent()
        .ok_or_else(|| AppError::InvalidPath("dossier parent introuvable".into()))?;
    let stem = original_input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::InvalidPath("nom de fichier invalide".into()))?;
    let clean_ext = new_ext.trim().trim_start_matches('.');
    Ok(parent.join(format!("{stem}.{clean_ext}")))
}

/// Strips Windows `\\?\` extended-length path prefix for clean user-facing display.
pub fn clean_display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Encodes raw bytes into standard base64 for inline UI preview data URLs.
pub fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[b2 & 0x3f] as char);
        } else {
            out.push('=');
        }
    }
    out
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

    #[test]
    fn staging_file_replaces_same_and_cross_ext_atomically() {
        let base = std::env::temp_dir().join("rustpdf_studio_test_staging");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let src_mkv = base.join("clip.mkv");
        fs::write(&src_mkv, b"old-mkv-bytes").unwrap();
        let target_mp4 = base.join("clip.mp4");
        let st = StagingFile::for_target(&target_mp4).unwrap();
        fs::write(st.path(), b"new-mp4-bytes").unwrap();
        let written = st.commit_and_replace(&src_mkv, &target_mp4, true).unwrap();
        assert_eq!(written, 13);
        assert!(!src_mkv.exists());
        assert_eq!(fs::read(&target_mp4).unwrap(), b"new-mp4-bytes");

        // Now overwrite exact same file path
        let st2 = StagingFile::for_target(&target_mp4).unwrap();
        fs::write(st2.path(), b"compressed-mp4").unwrap();
        let written2 = st2
            .commit_and_replace(&target_mp4, &target_mp4, true)
            .unwrap();
        assert_eq!(written2, 14);
        assert_eq!(fs::read(&target_mp4).unwrap(), b"compressed-mp4");

        let _ = fs::remove_dir_all(&base);
    }
}
