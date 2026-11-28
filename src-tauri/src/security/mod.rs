use crate::errors::{AppError, AppResult};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

/// Validates user-supplied file paths against traversal, null bytes, and size limits.
pub struct PathValidator;

impl PathValidator {
    /// Rejects relative traversal (`..`) and null bytes; verifies the file exists and fits `max_file_mb`.
    pub fn validate_existing_file(raw_path: &str, max_file_mb: u64) -> AppResult<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err(AppError::InvalidPath("chemin vide ou caractère nul".into()));
        }

        let candidate = Path::new(trimmed);
        Self::reject_parent_traversal(candidate)?;

        if !candidate.exists() {
            return Err(AppError::FileNotFound(trimmed.to_string()));
        }

        let canonical = std::fs::canonicalize(candidate)?;
        let metadata = std::fs::metadata(&canonical)?;
        if !metadata.is_file() {
            return Err(AppError::InvalidPath(
                "la cible n'est pas un fichier".into(),
            ));
        }

        let max_bytes = max_file_mb.saturating_mul(1024 * 1024);
        if max_bytes > 0 && metadata.len() > max_bytes {
            return Err(AppError::FileTooLarge {
                actual_mb: metadata.len() as f64 / (1024.0 * 1024.0),
                max_mb: max_file_mb,
            });
        }

        Ok(canonical)
    }

    /// Validates a user-chosen output path (parent must exist and no `..` traversal).
    pub fn validate_output_path(raw_path: &str) -> AppResult<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err(AppError::InvalidPath("chemin de sortie invalide".into()));
        }

        let candidate = Path::new(trimmed);
        Self::reject_parent_traversal(candidate)?;

        let parent = candidate
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| AppError::InvalidPath("dossier parent manquant".into()))?;

        if !parent.exists() {
            return Err(AppError::InvalidPath(format!(
                "dossier parent introuvable : {}",
                parent.display()
            )));
        }

        let canonical_parent = std::fs::canonicalize(parent)?;
        let file_name = candidate
            .file_name()
            .ok_or_else(|| AppError::InvalidPath("nom de fichier manquant".into()))?;

        Ok(canonical_parent.join(file_name))
    }

    /// Validates an existing directory path without `..` traversal.
    pub fn validate_existing_dir(raw_path: &str) -> AppResult<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err(AppError::InvalidPath("chemin de dossier invalide".into()));
        }
        let candidate = Path::new(trimmed);
        Self::reject_parent_traversal(candidate)?;
        if !candidate.is_dir() {
            return Err(AppError::InvalidPath(
                "le dossier spécifié n'existe pas".into(),
            ));
        }
        Ok(std::fs::canonicalize(candidate)?)
    }

    /// Ensures an archive entry name is strictly relative and free of traversal.
    pub fn validate_archive_entry_name(name: &str) -> AppResult<PathBuf> {
        if name.is_empty() || name.contains('\0') || name.starts_with('/') || name.starts_with('\\')
        {
            return Err(AppError::UnsafeArchive(format!(
                "chemin absolu interdit : {name}"
            )));
        }
        // Reject Windows drive prefixes like C:\foo
        let bytes = name.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' {
            return Err(AppError::UnsafeArchive(format!(
                "préfixe lecteur interdit : {name}"
            )));
        }

        let normalized = name.replace('\\', "/");
        let path = Path::new(&normalized);
        let mut clean = PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(AppError::UnsafeArchive(format!(
                        "traversée de répertoire interdite : {name}"
                    )));
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Err(AppError::UnsafeArchive("entrée d'archive vide".into()));
        }
        Ok(clean)
    }

    /// Sanitizes a bare filename (no separators, no traversal).
    pub fn sanitize_filename(name: &str) -> AppResult<String> {
        let trimmed = name.trim();
        if trimmed.is_empty()
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed.contains('\0')
            || trimmed == "."
            || trimmed == ".."
        {
            return Err(AppError::InvalidPath(format!(
                "nom de fichier non autorisé : {name}"
            )));
        }
        Ok(trimmed.to_string())
    }

    /// Checks a file extension against an explicit case-insensitive allowlist.
    pub fn check_extension(path: &Path, allowed: &[&str]) -> AppResult<String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        if allowed.iter().any(|a| a.eq_ignore_ascii_case(&ext)) {
            Ok(ext)
        } else {
            Err(AppError::Validation(format!(
                "extension '.{ext}' non supportée (attendu : {})",
                allowed.join(", ")
            )))
        }
    }

    fn reject_parent_traversal(path: &Path) -> AppResult<()> {
        for comp in path.components() {
            if matches!(comp, Component::ParentDir) {
                return Err(AppError::InvalidPath(
                    "séquence '..' interdite dans le chemin".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Safely extracts a ZIP archive into `dest_dir`, blocking ZIP-slip and zip bombs.
pub fn safe_extract_zip(
    zip_path: &Path,
    dest_dir: &Path,
    max_entries: usize,
    max_uncompressed_bytes: u64,
) -> AppResult<Vec<PathBuf>> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| AppError::UnsafeArchive(e.to_string()))?;

    if archive.len() > max_entries {
        return Err(AppError::UnsafeArchive(format!(
            "trop d'entrées dans l'archive ({} > {max_entries})",
            archive.len()
        )));
    }

    let canonical_dest = std::fs::canonicalize(dest_dir)?;
    let mut extracted = Vec::new();
    let mut total_written: u64 = 0;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::UnsafeArchive(e.to_string()))?;
        let entry_name = entry
            .name()
            .map_err(|e| AppError::UnsafeArchive(e.to_string()))?
            .into_owned();
        let rel = PathValidator::validate_archive_entry_name(&entry_name)?;
        let target = canonical_dest.join(&rel);

        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut out = File::create(&target)?;
        let mut buf = [0u8; 32 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total_written = total_written.saturating_add(n as u64);
            if total_written > max_uncompressed_bytes {
                return Err(AppError::UnsafeArchive(
                    "taille décompressée maximale dépassée".into(),
                ));
            }
            std::io::Write::write_all(&mut out, &buf[..n])?;
        }
        extracted.push(target);
    }

    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zip_slip_entries() {
        assert!(PathValidator::validate_archive_entry_name("../evil.txt").is_err());
        assert!(PathValidator::validate_archive_entry_name("/etc/passwd").is_err());
        assert!(PathValidator::validate_archive_entry_name("C:\\Windows\\system32").is_err());
        assert!(PathValidator::validate_archive_entry_name("a/../../b.txt").is_err());
        assert_eq!(
            PathValidator::validate_archive_entry_name("assets/logo.png").unwrap(),
            PathBuf::from("assets").join("logo.png")
        );
    }

    #[test]
    fn rejects_parent_traversal_in_output_path() {
        assert!(PathValidator::validate_output_path("../escape.pdf").is_err());
        assert!(PathValidator::validate_output_path("bad\0.pdf").is_err());
    }

    #[test]
    fn rejects_oversized_files_and_malicious_zip_archives() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let base = std::env::temp_dir().join("rustpdf_sec_tests");
        std::fs::create_dir_all(&base).unwrap();

        // 1. Oversized file limit check (max 0 -> unlimited, max 1 MB vs 2 MB file)
        let big = base.join("big.bin");
        std::fs::write(&big, vec![0u8; 2 * 1024 * 1024]).unwrap();
        let err = PathValidator::validate_existing_file(&big.to_string_lossy(), 1).unwrap_err();
        assert!(matches!(err, AppError::FileTooLarge { .. }));

        // 2. Malicious ZIP containing ../evil.txt
        let bad_zip = base.join("malicious.zip");
        {
            let f = File::create(&bad_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("../evil.txt", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"pwn").unwrap();
            zw.finish().unwrap();
        }
        let dest = base.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        let zip_err = safe_extract_zip(&bad_zip, &dest, 50, 1024 * 1024).unwrap_err();
        assert!(matches!(zip_err, AppError::UnsafeArchive(_)));

        let _ = std::fs::remove_dir_all(&base);
    }
}
