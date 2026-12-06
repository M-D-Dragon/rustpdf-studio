use crate::errors::{AppError, AppResult};
use crate::jobs::{JobManager, JobStatus, JobUpdate};
use crate::storage::clean_display_path;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::Disks;
use tauri::AppHandle;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn default_update_channel() -> String {
    "stable".to_string()
}

fn default_update_repo() -> String {
    "MohamedDaboub/rustpdf-studio".to_string()
}

fn default_true() -> bool {
    true
}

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
    #[serde(default)]
    pub ghostscript_path: Option<String>,
    #[serde(default = "default_update_channel")]
    pub update_channel: String,
    #[serde(default = "default_update_repo")]
    pub update_repo: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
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
            ghostscript_path: None,
            update_channel: default_update_channel(),
            update_repo: default_update_repo(),
            auto_check_updates: true,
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
    pub update_available: Option<String>,
    pub install_method: String,
    pub is_optional: bool,
    pub required_for: String,
    pub install_hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineDetectItem {
    pub id: String,
    pub name: String,
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineAutoDetectReport {
    pub settings: AppSettings,
    pub items: Vec<EngineDetectItem>,
    pub found_count: usize,
    pub missing_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInstallResult {
    pub engine_id: String,
    pub action: String,
    pub success: bool,
    pub method_used: String,
    pub message: String,
    pub detected_path: Option<String>,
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
    // Fallback: search common package manager & Windows/Unix standard installation roots
    if let Some(found) = search_standard_locations(candidates) {
        return Some(found);
    }
    None
}

fn search_standard_locations(candidates: &[&str]) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let h = PathBuf::from(home);
        dirs.push(h.join("scoop").join("shims"));
        dirs.push(h.join(".cargo").join("bin"));
        dirs.push(
            h.join("AppData")
                .join("Local")
                .join("Microsoft")
                .join("WinGet")
                .join("Links"),
        );
        dirs.push(
            h.join("AppData")
                .join("Local")
                .join("Programs")
                .join("MiKTeX")
                .join("miktex")
                .join("bin")
                .join("x64"),
        );
    }
    #[cfg(windows)]
    {
        dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
        dirs.push(PathBuf::from(r"C:\Program Files\LibreOffice\program"));
        dirs.push(PathBuf::from(r"C:\Program Files (x86)\LibreOffice\program"));
        dirs.push(PathBuf::from(r"C:\Program Files\Tesseract-OCR"));
        dirs.push(PathBuf::from(r"C:\Program Files\ffmpeg\bin"));
        dirs.push(PathBuf::from(r"C:\Program Files\MiKTeX\miktex\bin\x64"));
        if let Ok(rd) = std::fs::read_dir(r"C:\Program Files\gs") {
            for entry in rd.flatten() {
                dirs.push(entry.path().join("bin"));
            }
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/usr/bin"));
    }

    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        for name in candidates {
            #[cfg(windows)]
            {
                for ext in [".exe", ".cmd", ""] {
                    let p = dir.join(format!("{name}{ext}"));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_via_terminal_command(candidates: &[&str]) -> Option<PathBuf> {
    #[cfg(windows)]
    let finder = "where.exe";
    #[cfg(not(windows))]
    let finder = "which";

    for name in candidates {
        let mut cmd = Command::new(finder);
        apply_no_window(&mut cmd);
        cmd.arg(name);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                for line in txt.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let p = PathBuf::from(trimmed);
                        if p.is_file() {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

fn read_binary_version(bin: &Path, engine_id: &str) -> Option<String> {
    let flag = match engine_id {
        "ffmpeg" => "-version",
        "ghostscript" => "--version",
        _ => "--version",
    };
    let mut cmd = Command::new(bin);
    apply_no_window(&mut cmd);
    cmd.arg(flag);
    let out = cmd.output().ok()?;
    let combined = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).to_string()
    } else {
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    combined
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().chars().take(72).collect())
}

struct EngineSpec {
    id: &'static str,
    name: &'static str,
    candidates: &'static [&'static str],
    required_for: &'static str,
    install_hint: &'static str,
    winget_id: Option<&'static str>,
    scoop_pkg: Option<&'static str>,
    cargo_pkg: Option<&'static str>,
    is_optional: bool,
}

const ENGINE_SPECS: &[EngineSpec] = &[
    EngineSpec {
        id: "ffmpeg",
        name: "FFmpeg / FFprobe",
        candidates: &["ffmpeg"],
        required_for: "Audio & Vidéo (compression GPU, découpe, GIF, fusion) — optionnel pour PDF/Images/Office",
        install_hint: "winget install Gyan.FFmpeg  |  scoop install ffmpeg",
        winget_id: Some("Gyan.FFmpeg"),
        scoop_pkg: Some("ffmpeg"),
        cargo_pkg: None,
        is_optional: false,
    },
    EngineSpec {
        id: "libreoffice",
        name: "LibreOffice (soffice)",
        candidates: &["soffice", "libreoffice"],
        required_for: "Conversions Office complexes (.doc/.xlsx/.pptx) — Rust natif utilisé en priorité pour CSV, MD, DOCX",
        install_hint: "winget install TheDocumentFoundation.LibreOffice  |  scoop install libreoffice",
        winget_id: Some("TheDocumentFoundation.LibreOffice"),
        scoop_pkg: Some("libreoffice"),
        cargo_pkg: None,
        is_optional: true,
    },
    EngineSpec {
        id: "tectonic",
        name: "Tectonic",
        candidates: &["tectonic"],
        required_for: "Compilation PDF LaTeX Studio (aperçu en direct actif en natif sans moteur externe)",
        install_hint: "cargo install tectonic  |  scoop install tectonic",
        winget_id: Some("Tectonic.Tectonic"),
        scoop_pkg: Some("tectonic"),
        cargo_pkg: Some("tectonic"),
        is_optional: true,
    },
    EngineSpec {
        id: "pdflatex",
        name: "MiKTeX / TeX Live (pdflatex)",
        candidates: &["pdflatex", "xelatex"],
        required_for: "Moteur LaTeX alternatif si Tectonic absent",
        install_hint: "winget install MiKTeX.MiKTeX  |  apt install texlive-latex-recommended",
        winget_id: Some("MiKTeX.MiKTeX"),
        scoop_pkg: None,
        cargo_pkg: None,
        is_optional: true,
    },
    EngineSpec {
        id: "tesseract",
        name: "Tesseract OCR",
        candidates: &["tesseract"],
        required_for: "OCR sur images & scans uniquement",
        install_hint: "winget install UB-Mannheim.TesseractOCR  |  scoop install tesseract",
        winget_id: Some("UB-Mannheim.TesseractOCR"),
        scoop_pkg: Some("tesseract"),
        cargo_pkg: None,
        is_optional: true,
    },
    EngineSpec {
        id: "ghostscript",
        name: "Ghostscript",
        candidates: &["gswin64c", "gswin32c", "gs"],
        required_for: "Conformité archivistique PDF/A-2b uniquement",
        install_hint: "winget install ArtifexSoftware.Ghostscript  |  scoop install ghostscript",
        winget_id: Some("ArtifexSoftware.Ghostscript"),
        scoop_pkg: Some("ghostscript"),
        cargo_pkg: None,
        is_optional: true,
    },
];

pub fn probe_engines(settings: &AppSettings) -> Vec<EngineProbe> {
    ENGINE_SPECS
        .iter()
        .map(|spec| {
            let custom = match spec.id {
                "ffmpeg" => settings.ffmpeg_path.as_deref(),
                "libreoffice" => settings.libreoffice_path.as_deref(),
                "tectonic" => settings.tectonic_path.as_deref(),
                "tesseract" => settings.tesseract_path.as_deref(),
                "ghostscript" => settings.ghostscript_path.as_deref(),
                _ => None,
            };
            probe_one(spec, custom, None)
        })
        .collect()
}

pub fn probe_engines_with_updates(
    settings: &AppSettings,
    upgrades: &HashMap<String, String>,
) -> Vec<EngineProbe> {
    ENGINE_SPECS
        .iter()
        .map(|spec| {
            let custom = match spec.id {
                "ffmpeg" => settings.ffmpeg_path.as_deref(),
                "libreoffice" => settings.libreoffice_path.as_deref(),
                "tectonic" => settings.tectonic_path.as_deref(),
                "tesseract" => settings.tesseract_path.as_deref(),
                "ghostscript" => settings.ghostscript_path.as_deref(),
                _ => None,
            };
            let upd = spec
                .winget_id
                .and_then(|wid| upgrades.get(&wid.to_ascii_lowercase()).cloned());
            probe_one(spec, custom, upd)
        })
        .collect()
}

fn probe_one(
    spec: &EngineSpec,
    custom: Option<&str>,
    update_available: Option<String>,
) -> EngineProbe {
    let found = resolve_binary(custom, spec.candidates);
    let version = found
        .as_deref()
        .and_then(|p| read_binary_version(p, spec.id));
    let install_method = if spec.winget_id.is_some() || spec.scoop_pkg.is_some() {
        "auto".to_string()
    } else if spec.cargo_pkg.is_some() {
        "cargo".to_string()
    } else {
        "manual".to_string()
    };
    EngineProbe {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        available: found.is_some(),
        path: found.map(|p| clean_display_path(&p)),
        version,
        update_available,
        install_method,
        is_optional: spec.is_optional,
        required_for: spec.required_for.to_string(),
        install_hint: spec.install_hint.to_string(),
    }
}

/// Scans engines explicitly using OS terminal lookup (`where.exe` / `which`) and standard folders.
/// Leaves `None` (absent) if nothing is found on the terminal or system.
pub fn auto_detect_engines_via_terminal(mut settings: AppSettings) -> EngineAutoDetectReport {
    let mut items = Vec::new();
    let mut found_count = 0usize;

    for spec in ENGINE_SPECS {
        let mut source = "Absent — non trouvé dans le terminal ni sur le système".to_string();
        let detected = if let Some(term_path) = find_via_terminal_command(spec.candidates) {
            source = "Terminal (where / which)".to_string();
            Some(term_path)
        } else if let Some(std_path) = search_standard_locations(spec.candidates) {
            source = "Dossier système standard".to_string();
            Some(std_path)
        } else {
            None
        };

        let path_str = detected.as_deref().map(clean_display_path);
        let version = detected
            .as_deref()
            .and_then(|p| read_binary_version(p, spec.id));

        if path_str.is_some() {
            found_count += 1;
        }

        match spec.id {
            "ffmpeg" => settings.ffmpeg_path = path_str.clone(),
            "libreoffice" => settings.libreoffice_path = path_str.clone(),
            "tectonic" => settings.tectonic_path = path_str.clone(),
            "tesseract" => settings.tesseract_path = path_str.clone(),
            "ghostscript" => settings.ghostscript_path = path_str.clone(),
            _ => {}
        }

        items.push(EngineDetectItem {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            found: path_str.is_some(),
            path: path_str,
            version,
            source,
        });
    }

    let missing_count = items.len().saturating_sub(found_count);
    EngineAutoDetectReport {
        settings,
        items,
        found_count,
        missing_count,
    }
}

/// Queries Winget once (`winget list --upgrade-available`) to map package IDs to available version upgrades.
pub fn scan_engine_updates() -> HashMap<String, String> {
    let mut map = HashMap::new();
    #[cfg(windows)]
    {
        if which::which("winget").is_err() {
            return map;
        }
        let mut cmd = Command::new("winget");
        apply_no_window(&mut cmd);
        cmd.args([
            "list",
            "--upgrade-available",
            "--accept-source-agreements",
            "--disable-interactivity",
        ]);
        if let Ok(out) = cmd.output() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                let lower = line.to_ascii_lowercase();
                for spec in ENGINE_SPECS {
                    if let Some(wid) = spec.winget_id {
                        if lower.contains(&wid.to_ascii_lowercase()) {
                            let tokens: Vec<&str> = line.split_whitespace().collect();
                            if let Some(avail) =
                                tokens.iter().rev().nth(1).or_else(|| tokens.last())
                            {
                                map.insert(wid.to_ascii_lowercase(), (*avail).to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    map
}

#[cfg(windows)]
fn refresh_process_path_from_registry() {
    let ps = r#"
$m = [Environment]::GetEnvironmentVariable('Path', 'Machine')
$u = [Environment]::GetEnvironmentVariable('Path', 'User')
$parts = @($u, $m) | Where-Object { $_ } | ForEach-Object { $_ -split ';' } | Where-Object { $_.Trim() -ne '' } | Select-Object -Unique
$parts -join ';'
"#;
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            let merged = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !merged.is_empty() {
                std::env::set_var("PATH", merged);
            }
        }
    }
}

/// Installs or updates a whitelisted external engine on the actual OS (`winget` / `scoop` / `cargo`),
/// refreshes process PATH from system registry, and re-probes the newly active system version.
pub async fn install_or_update_engine(
    engine_id: &str,
    upgrade: bool,
    settings: AppSettings,
    app: AppHandle,
    jobs: std::sync::Arc<JobManager>,
) -> AppResult<EngineInstallResult> {
    let spec = ENGINE_SPECS
        .iter()
        .find(|s| s.id == engine_id)
        .ok_or_else(|| AppError::Validation(format!("moteur inconnu : {engine_id}")))?;

    let action = if upgrade { "update" } else { "install" }.to_string();
    let op_label = if upgrade {
        format!("Mise à jour système : {}", spec.name)
    } else {
        format!("Installation système : {}", spec.name)
    };

    let (job, token) = jobs.register_job("settings.engines", &op_label);
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 12,
            message: format!("Préparation de l'opération système pour {}...", spec.name),
            output_path: None,
            error_message: None,
        },
    );

    let spec_id = spec.id.to_string();
    let spec_name = spec.name.to_string();
    let winget_id = spec.winget_id.map(str::to_string);
    let scoop_pkg = spec.scoop_pkg.map(str::to_string);
    let cargo_pkg = spec.cargo_pkg.map(str::to_string);
    let action_c = action.clone();
    let existing_path_hint = match engine_id {
        "ffmpeg" => settings.ffmpeg_path.clone(),
        "libreoffice" => settings.libreoffice_path.clone(),
        "tectonic" => settings.tectonic_path.clone(),
        "tesseract" => settings.tesseract_path.clone(),
        "ghostscript" => settings.ghostscript_path.clone(),
        _ => None,
    };

    let exec_res = tokio::task::spawn_blocking(move || -> AppResult<(String, String)> {
        if token.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let prefer_scoop = existing_path_hint
            .as_deref()
            .map(|p| p.to_ascii_lowercase().contains("scoop"))
            .unwrap_or(false);

        if prefer_scoop {
            if let Some(ref sp) = scoop_pkg {
                if let Ok(scoop_bin) = which::which("scoop") {
                    let mut cmd = Command::new(scoop_bin);
                    apply_no_window(&mut cmd);
                    cmd.args([if upgrade { "update" } else { "install" }, sp]);
                    let out = cmd.output()?;
                    if out.status.success() {
                        #[cfg(windows)]
                        refresh_process_path_from_registry();
                        return Ok((
                            "scoop".into(),
                            format!("{spec_name} mis à jour/installé sur le système via Scoop."),
                        ));
                    }
                }
            }
        }

        #[cfg(windows)]
        if let Some(wid) = winget_id {
            if which::which("winget").is_ok() {
                let first_sub = if upgrade { "upgrade" } else { "install" };
                let mut cmd = Command::new("winget");
                apply_no_window(&mut cmd);
                cmd.args([
                    first_sub,
                    "--id",
                    &wid,
                    "-e",
                    "--force",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ]);
                let out = cmd.output()?;
                if out.status.success() {
                    refresh_process_path_from_registry();
                    return Ok((
                        "winget".into(),
                        format!("{spec_name} installé/remplacé sur le système via Winget."),
                    ));
                }

                // If `upgrade` failed (package not yet tracked by Winget) or `install` found existing pkg, run fallback verb
                let fallback_sub = if upgrade { "install" } else { "upgrade" };
                let mut cmd2 = Command::new("winget");
                apply_no_window(&mut cmd2);
                cmd2.args([
                    fallback_sub,
                    "--id",
                    &wid,
                    "-e",
                    "--force",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ]);
                let out2 = cmd2.output()?;
                if out2.status.success() {
                    refresh_process_path_from_registry();
                    return Ok((
                        "winget".into(),
                        format!("{spec_name} installé/mis à jour sur le système via Winget."),
                    ));
                }
            }
        }

        if let Some(sp) = scoop_pkg {
            if let Ok(scoop_bin) = which::which("scoop") {
                let mut cmd = Command::new(scoop_bin);
                apply_no_window(&mut cmd);
                cmd.args([if upgrade { "update" } else { "install" }, &sp]);
                let out = cmd.output()?;
                if out.status.success() {
                    #[cfg(windows)]
                    refresh_process_path_from_registry();
                    return Ok((
                        "scoop".into(),
                        format!("{spec_name} installé/mis à jour sur le système via Scoop."),
                    ));
                }
            }
        }

        if let Some(cp) = cargo_pkg {
            if let Ok(cargo_bin) = which::which("cargo") {
                let mut cmd = Command::new(cargo_bin);
                apply_no_window(&mut cmd);
                cmd.args(["install", &cp, "--force"]);
                let out = cmd.output()?;
                if out.status.success() {
                    #[cfg(windows)]
                    refresh_process_path_from_registry();
                    return Ok(("cargo".into(), format!("{spec_name} compilé et installé via Cargo.")));
                }
            }
        }

        Err(AppError::Processing(format!(
            "Impossible de lancer l'action '{action_c}' automatiquement pour {spec_name} ({spec_id}). Commande manuelle : {}",
            spec.install_hint
        )))
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    match exec_res {
        Ok((method_used, mut message)) => {
            // Prioritize Winget Links or Terminal PATH if Winget performed the install/upgrade so newer binary wins over old paths!
            let detected_pb = if method_used == "winget" {
                let winget_link = std::env::var_os("USERPROFILE").and_then(|h| {
                    let base = PathBuf::from(h)
                        .join("AppData")
                        .join("Local")
                        .join("Microsoft")
                        .join("WinGet")
                        .join("Links");
                    spec.candidates
                        .iter()
                        .map(|c| base.join(format!("{c}.exe")))
                        .find(|p| p.is_file())
                });
                winget_link
                    .or_else(|| find_via_terminal_command(spec.candidates))
                    .or_else(|| search_standard_locations(spec.candidates))
            } else {
                find_via_terminal_command(spec.candidates)
                    .or_else(|| search_standard_locations(spec.candidates))
                    .or_else(|| resolve_binary(None, spec.candidates))
            };

            let version = detected_pb
                .as_deref()
                .and_then(|p| read_binary_version(p, spec.id));
            let detected = detected_pb.map(|p| clean_display_path(&p));
            if let Some(ref v) = version {
                message = format!("{message} ({v})");
            }

            if engine_id == "ffmpeg" {
                crate::modules::media::invalidate_gpu_cache().await;
            }

            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: message.clone(),
                    output_path: detected.clone(),
                    error_message: None,
                },
            );

            Ok(EngineInstallResult {
                engine_id: engine_id.to_string(),
                action,
                success: true,
                method_used,
                message,
                detected_path: detected,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: format!("Échec {} {}", action, spec.name),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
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
        app_version: crate::updater::APP_DISPLAY_VERSION.to_string(),
        os_name: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        rust_edition: "2021 (Tauri 2 + Tokio)".to_string(),
        sqlite_ok,
        sqlite_version,
        data_dir: clean_display_path(data_dir),
        temp_dir: clean_display_path(&temp_dir),
        temp_dir_ok,
        temp_files_count,
        disk_available_gb: avail_gb,
        disk_total_gb: total_gb,
        engines,
        builtin_libraries: vec![
            "lopdf + hayro + flate2 + sha2 (100% Rust natif — 0 moteur externe requis pour PDF)"
                .into(),
            "image Crate (conversion, redimensionnement Lanczos3, filtres, collage, détourage BFS)"
                .into(),
            "Rust Office Natif (CSV ↔ PDF, Markdown → PDF, PDF → DOCX texte & visuel, DOCX → PDF)"
                .into(),
            "SQLite 3 WAL + Tokio Job Scheduler + ZIP Safe Extractor".into(),
        ],
        missing_dependencies,
    }
}
