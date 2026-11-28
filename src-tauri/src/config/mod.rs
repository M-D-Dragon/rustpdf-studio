use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use sysinfo::Disks;

/// Persisted user preferences for RustPDF Studio.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub language: String,
    pub output_dir: String,
    pub temp_dir: String,
    pub max_file_size_mb: u64,
    pub max_concurrent_jobs: usize,
    pub auto_save_projects: bool,
    pub auto_save_interval_sec: u64,
    pub clean_temp_on_exit: bool,
    pub ffmpeg_path: Option<String>,
    pub libreoffice_path: Option<String>,
    pub tectonic_path: Option<String>,
    pub tesseract_path: Option<String>,
}

impl AppSettings {
    pub fn default_with_dirs(app_data_dir: &Path) -> Self {
        let default_out = dirs_default_output(app_data_dir);
        let default_tmp = app_data_dir.join("tmp");
        Self {
            theme: "dark".to_string(),
            language: "fr".to_string(),
            output_dir: default_out.to_string_lossy().to_string(),
            temp_dir: default_tmp.to_string_lossy().to_string(),
            max_file_size_mb: 256,
            max_concurrent_jobs: 2,
            auto_save_projects: true,
            auto_save_interval_sec: 15,
            clean_temp_on_exit: true,
            ffmpeg_path: None,
            libreoffice_path: None,
            tectonic_path: None,
            tesseract_path: None,
        }
    }
}

fn dirs_default_output(app_data_dir: &Path) -> PathBuf {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let docs = PathBuf::from(home).join("Documents").join("RustPDF Studio");
        return docs;
    }
    app_data_dir.join("exports")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineProbe {
    pub id: String,
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub required_for: String,
    pub install_hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDiagnostics {
    pub app_version: String,
    pub os_name: String,
    pub arch: String,
    pub rust_edition: String,
    pub sqlite_ok: bool,
    pub sqlite_version: String,
    pub data_dir: String,
    pub temp_dir: String,
    pub temp_dir_ok: bool,
    pub temp_files_count: usize,
    pub disk_available_gb: f64,
    pub disk_total_gb: f64,
    pub engines: Vec<EngineProbe>,
    pub builtin_libraries: Vec<String>,
    pub missing_dependencies: Vec<String>,
}

/// Probes an external binary lazily without running heavy workloads.
pub fn resolve_binary(custom: Option<&str>, candidates: &[&str]) -> Option<PathBuf> {
    if let Some(path_str) = custom.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(path_str);
        if p.is_file() {
            return Some(p);
        }
    }
    for name in candidates {
        if let Ok(found) = which::which(name) {
            return Some(found);
        }
    }
    None
}

pub fn probe_engines(settings: &AppSettings) -> Vec<EngineProbe> {
    vec![
        probe_one(
            "ffmpeg",
            "FFmpeg / FFprobe",
            settings.ffmpeg_path.as_deref(),
            &["ffmpeg"],
            "Audio & Vidéo (conversion, découpe, GIF, compression)",
            "winget install Gyan.FFmpeg  |  brew install ffmpeg  |  apt install ffmpeg",
        ),
        probe_one(
            "libreoffice",
            "LibreOffice (soffice)",
            settings.libreoffice_path.as_deref(),
            &["soffice", "libreoffice"],
            "Conversions Office haute fidélité (Word / Excel / PowerPoint ↔ PDF)",
            "winget install TheDocumentFoundation.LibreOffice  |  brew install --cask libreoffice",
        ),
        probe_one(
            "tectonic",
            "Tectonic",
            settings.tectonic_path.as_deref(),
            &["tectonic"],
            "Compilation LaTeX Studio (moteur prioritaire auto-contenu)",
            "cargo install tectonic  |  brew install tectonic",
        ),
        probe_one(
            "pdflatex",
            "MiKTeX / TeX Live (pdflatex)",
            None,
            &["pdflatex", "xelatex"],
            "Moteur LaTeX alternatif",
            "winget install MiKTeX.MiKTeX  |  apt install texlive-latex-recommended",
        ),
        probe_one(
            "tesseract",
            "Tesseract OCR",
            settings.tesseract_path.as_deref(),
            &["tesseract"],
            "Reconnaissance optique de caractères (OCR images & scans)",
            "winget install UB-Mannheim.TesseractOCR  |  brew install tesseract",
        ),
        probe_one(
            "ghostscript",
            "Ghostscript",
            None,
            &["gswin64c", "gswin32c", "gs"],
            "Conversion archivistique PDF/A",
            "winget install ArtifexSoftware.Ghostscript  |  brew install ghostscript",
        ),
    ]
}

fn probe_one(
    id: &str,
    name: &str,
    custom: Option<&str>,
    candidates: &[&str],
    required_for: &str,
    install_hint: &str,
) -> EngineProbe {
    let found = resolve_binary(custom, candidates);
    EngineProbe {
        id: id.to_string(),
        name: name.to_string(),
        available: found.is_some(),
        path: found.map(|p| p.to_string_lossy().to_string()),
        version: None,
        required_for: required_for.to_string(),
        install_hint: install_hint.to_string(),
    }
}

pub fn collect_diagnostics(
    settings: &AppSettings,
    data_dir: &Path,
    sqlite_ok: bool,
    sqlite_version: String,
) -> SystemDiagnostics {
    let temp_dir = PathBuf::from(&settings.temp_dir);
    let temp_dir_ok = temp_dir.exists() || std::fs::create_dir_all(&temp_dir).is_ok();
    let temp_files_count = std::fs::read_dir(&temp_dir)
        .map(|rd| rd.count())
        .unwrap_or(0);

    let (avail_gb, total_gb) = Disks::new_with_refreshed_list()
        .ok()
        .and_then(|disks| {
            disks
                .iter()
                .find(|d| data_dir.starts_with(d.mount_point()))
                .or_else(|| disks.first())
                .map(|d| {
                    let gb = 1024.0 * 1024.0 * 1024.0;
                    (
                        (d.available_space() as f64 / gb * 10.0).round() / 10.0,
                        (d.total_space() as f64 / gb * 10.0).round() / 10.0,
                    )
                })
        })
        .unwrap_or((0.0, 0.0));

    let engines = probe_engines(settings);
    let missing_dependencies = engines
        .iter()
        .filter(|e| !e.available)
        .map(|e| format!("{} — {}", e.name, e.required_for))
        .collect();

    SystemDiagnostics {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os_name: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        rust_edition: "2021 (Tauri 2 + Tokio)".to_string(),
        sqlite_ok,
        sqlite_version,
        data_dir: data_dir.to_string_lossy().to_string(),
        temp_dir: temp_dir.to_string_lossy().to_string(),
        temp_dir_ok,
        temp_files_count,
        disk_available_gb: avail_gb,
        disk_total_gb: total_gb,
        engines,
        builtin_libraries: vec![
            "SQLite 3 (rusqlite bundled, WAL)".into(),
            "Tokio Async Runtime & Bounded Job Scheduler".into(),
            "ZIP Safe Extractor (anti ZIP-Slip)".into(),
        ],
        missing_dependencies,
    }
}
