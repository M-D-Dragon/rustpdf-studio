use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::security::PathValidator;
use crate::storage::clean_display_path;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use zip::ZipArchive;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipExtractOptions {
    #[serde(default = "default_true")]
    pub low_ssd_mode: bool,
    #[serde(default = "default_true")]
    pub delete_zip_after: bool,
    #[serde(default = "default_true")]
    pub create_subfolder: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipEntryPreview {
    pub name: String,
    pub compressed_bytes: u64,
    pub uncompressed_bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipArchiveSummary {
    pub file_name: String,
    pub zip_bytes: u64,
    pub entry_count: usize,
    pub file_count: usize,
    pub uncompressed_bytes: u64,
    pub estimated_peak_standard_bytes: u64,
    pub estimated_peak_low_ssd_bytes: u64,
    pub ssd_saved_bytes: u64,
    pub available_disk_bytes: u64,
    pub fits_standard: bool,
    pub fits_low_ssd: bool,
    pub top_entries: Vec<ZipEntryPreview>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipExtractReport {
    pub output_dir: String,
    pub files_extracted: usize,
    pub zip_bytes_initial: u64,
    pub uncompressed_bytes: u64,
    pub standard_peak_bytes: u64,
    pub observed_peak_bytes: u64,
    pub peak_ssd_saved_bytes: u64,
    pub zip_deleted: bool,
    pub low_ssd_used: bool,
}

fn disk_available_for(path: &Path) -> u64 {
    Disks::new_with_refreshed_list()
        .ok()
        .and_then(|disks| {
            disks
                .iter()
                .filter(|d| path.starts_with(d.mount_point()))
                .max_by_key(|d| d.mount_point().as_os_str().len())
                .or_else(|| disks.first())
                .map(|d| d.available_space())
        })
        .unwrap_or(0)
}

pub fn inspect_zip_archive(zip_path: &Path) -> AppResult<ZipArchiveSummary> {
    let zip_bytes = std::fs::metadata(zip_path)?.len();
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| AppError::UnsafeArchive(format!("ZIP invalide : {e}")))?;

    let entry_count = archive.len();
    let mut file_count = 0usize;
    let mut uncompressed_bytes = 0u64;
    let mut top_entries = Vec::new();

    for i in 0..entry_count {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| AppError::UnsafeArchive(format!("lecture entrée ZIP : {e}")))?;
        let name = entry
            .name()
            .map_err(|e| AppError::UnsafeArchive(e.to_string()))?
            .into_owned();
        let is_dir = entry.is_dir();
        if !is_dir {
            file_count += 1;
            uncompressed_bytes = uncompressed_bytes.saturating_add(entry.size());
        }
        if top_entries.len() < 15 {
            top_entries.push(ZipEntryPreview {
                name,
                compressed_bytes: entry.compressed_size(),
                uncompressed_bytes: entry.size(),
                is_dir,
            });
        }
    }

    let estimated_peak_standard_bytes = zip_bytes.saturating_add(uncompressed_bytes);
    let estimated_peak_low_ssd_bytes = uncompressed_bytes.max(zip_bytes);
    let ssd_saved_bytes =
        estimated_peak_standard_bytes.saturating_sub(estimated_peak_low_ssd_bytes);
    let available_disk_bytes = disk_available_for(zip_path);
    let fits_standard =
        available_disk_bytes == 0 || available_disk_bytes >= estimated_peak_standard_bytes;
    let fits_low_ssd =
        available_disk_bytes == 0 || available_disk_bytes >= estimated_peak_low_ssd_bytes;

    Ok(ZipArchiveSummary {
        file_name: zip_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive.zip")
            .to_string(),
        zip_bytes,
        entry_count,
        file_count,
        uncompressed_bytes,
        estimated_peak_standard_bytes,
        estimated_peak_low_ssd_bytes,
        ssd_saved_bytes,
        available_disk_bytes,
        fits_standard,
        fits_low_ssd,
        top_entries,
    })
}

#[derive(Debug, Clone)]
struct ZipItemMeta {
    index: usize,
    header_start: u64,
    is_dir: bool,
    rel_path: PathBuf,
}

/// Extracts a ZIP safely and, when `low_ssd_mode` is enabled, extracts entries from highest offset to
/// lowest offset while calling `File::set_len(header_start)` progressively to release SSD space on the fly!
pub fn extract_zip_smart<F>(
    zip_path: &Path,
    dest_root: &Path,
    opts: &ZipExtractOptions,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<ZipExtractReport>
where
    F: FnMut(u8, String),
{
    let zip_bytes_initial = std::fs::metadata(zip_path)?.len();
    std::fs::create_dir_all(dest_root)?;
    let target_dir = if opts.create_subfolder {
        let stem = zip_path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("archive_extraite");
        let sub = dest_root.join(stem);
        std::fs::create_dir_all(&sub)?;
        sub
    } else {
        dest_root.to_path_buf()
    };
    let canonical_dest = std::fs::canonicalize(&target_dir)?;

    on_progress(2, "Indexation de l'archive ZIP...".into());

    let (reader_file, truncator_file) = if opts.low_ssd_mode {
        let f = OpenOptions::new().read(true).write(true).open(zip_path)?;
        let clone = f.try_clone()?;
        (f, Some(clone))
    } else {
        let f = File::open(zip_path)?;
        (f, None)
    };

    let mut archive = ZipArchive::new(reader_file)
        .map_err(|e| AppError::UnsafeArchive(format!("archive ZIP invalide : {e}")))?;

    let total_entries = archive.len();
    let mut dirs_to_create = Vec::new();
    let mut file_items = Vec::with_capacity(total_entries);
    let mut expected_uncompressed = 0u64;

    for idx in 0..total_entries {
        let entry = archive
            .by_index_raw(idx)
            .map_err(|e| AppError::UnsafeArchive(format!("entrée ZIP illisible : {e}")))?;
        let raw_name = entry
            .name()
            .map_err(|e| AppError::UnsafeArchive(e.to_string()))?
            .into_owned();
        // Reject Unix symlinks inside ZIP archives to prevent symlink escape.
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(AppError::UnsafeArchive(format!(
                    "lien symbolique interdit dans le ZIP : {raw_name}"
                )));
            }
        }
        let rel = PathValidator::validate_archive_entry_name(&raw_name)?;
        if entry.is_dir() {
            dirs_to_create.push(rel);
        } else {
            expected_uncompressed = expected_uncompressed.saturating_add(entry.size());
            file_items.push(ZipItemMeta {
                index: idx,
                header_start: entry.header_start(),
                is_dir: false,
                rel_path: rel,
            });
        }
    }

    for rel in dirs_to_create {
        std::fs::create_dir_all(canonical_dest.join(rel))?;
    }

    if opts.low_ssd_mode {
        // Extract from highest offset back down to 0 so File::set_len releases trailing blocks safely.
        file_items.sort_by_key(|a| std::cmp::Reverse(a.header_start));
    }

    let total_files = file_items.len();
    let mut extracted_count = 0usize;
    let mut extracted_bytes_sum = 0u64;
    let mut current_zip_len = zip_bytes_initial;
    let mut observed_peak_bytes = zip_bytes_initial;
    let mut buf = vec![0u8; 128 * 1024];

    for (pos, item) in file_items.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        if item.is_dir {
            continue;
        }
        let target = canonical_dest.join(&item.rel_path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }

        {
            let mut entry = archive
                .by_index(item.index)
                .map_err(|e| AppError::UnsafeArchive(format!("erreur décompression : {e}")))?;
            let mut out = File::create(&target)?;
            loop {
                let n = entry.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                extracted_bytes_sum = extracted_bytes_sum.saturating_add(n as u64);
            }
            out.flush()?;
        }

        extracted_count += 1;

        if let Some(ref trunc) = truncator_file {
            if item.header_start < current_zip_len
                && (current_zip_len.saturating_sub(item.header_start) >= 2 * 1024 * 1024
                    || pos + 1 == total_files)
            {
                let _ = trunc.set_len(item.header_start);
                current_zip_len = item.header_start;
            }
        }

        let current_combined = extracted_bytes_sum.saturating_add(current_zip_len);
        if current_combined > observed_peak_bytes {
            observed_peak_bytes = current_combined;
        }

        if pos % 25 == 0 || pos + 1 == total_files {
            let pct = (((pos + 1) * 96) / total_files.max(1)).clamp(3, 98) as u8;
            let action_txt = if opts.low_ssd_mode {
                let freed_mb =
                    zip_bytes_initial.saturating_sub(current_zip_len) as f64 / (1024.0 * 1024.0);
                format!(
                    "Extraction économe SSD ({}/{}) · {:.1} Mo libérés sur le ZIP",
                    extracted_count, total_files, freed_mb
                )
            } else {
                format!("Extraction ({}/{})...", extracted_count, total_files)
            };
            on_progress(pct, action_txt);
        }
    }

    drop(archive);
    drop(truncator_file);

    let should_delete = opts.delete_zip_after || opts.low_ssd_mode;
    let mut zip_deleted = false;
    if should_delete {
        std::fs::remove_file(zip_path)?;
        zip_deleted = true;
    }

    let standard_peak_bytes = zip_bytes_initial.saturating_add(extracted_bytes_sum);
    let peak_ssd_saved_bytes = standard_peak_bytes.saturating_sub(observed_peak_bytes);
    on_progress(100, "Décompression terminée".into());

    Ok(ZipExtractReport {
        output_dir: clean_display_path(&canonical_dest),
        files_extracted: extracted_count,
        zip_bytes_initial,
        uncompressed_bytes: extracted_bytes_sum,
        standard_peak_bytes,
        observed_peak_bytes,
        peak_ssd_saved_bytes,
        zip_deleted,
        low_ssd_used: opts.low_ssd_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::TempWorkspace;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn low_ssd_extract_truncates_zip_progressively_and_saves_peak_space() {
        let base = std::env::temp_dir().join("rustpdf_zip_low_ssd_test");
        let ws = TempWorkspace::create(&base, "zip").unwrap();
        let zip_path = ws.child("project_1gb_sim.zip");

        let chunk_a = vec![b'A'; 1_200_000];
        let chunk_b = vec![b'B'; 1_400_000];
        let chunk_c = vec![b'C'; 1_100_000];

        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            zw.start_file("src/a.bin", opts).unwrap();
            zw.write_all(&chunk_a).unwrap();
            zw.start_file("assets/b.bin", opts).unwrap();
            zw.write_all(&chunk_b).unwrap();
            zw.start_file("dist/c.bin", opts).unwrap();
            zw.write_all(&chunk_c).unwrap();
            zw.finish().unwrap();
        }

        let summary = inspect_zip_archive(&zip_path).unwrap();
        assert_eq!(summary.file_count, 3);
        assert!(summary.ssd_saved_bytes >= summary.zip_bytes.min(summary.uncompressed_bytes));

        let dest = ws.child("unpacked");
        let cancel = CancelToken::default();
        let rep = extract_zip_smart(
            &zip_path,
            &dest,
            &ZipExtractOptions {
                low_ssd_mode: true,
                delete_zip_after: true,
                create_subfolder: true,
            },
            &cancel,
            |_, _| {},
        )
        .unwrap();

        assert_eq!(rep.files_extracted, 3);
        assert!(rep.zip_deleted);
        assert!(!zip_path.exists());
        assert!(rep.observed_peak_bytes < rep.standard_peak_bytes);
        assert!(rep.peak_ssd_saved_bytes > 2_000_000);

        let extracted_root = PathBuf::from(&rep.output_dir);
        assert_eq!(
            std::fs::read(extracted_root.join("src/a.bin")).unwrap(),
            chunk_a
        );
        assert_eq!(
            std::fs::read(extracted_root.join("assets/b.bin")).unwrap(),
            chunk_b
        );
        assert_eq!(
            std::fs::read(extracted_root.join("dist/c.bin")).unwrap(),
            chunk_c
        );
    }
}
