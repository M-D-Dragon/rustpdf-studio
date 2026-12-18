pub mod archive;
pub mod batch;
pub mod image;
pub mod latex;
pub mod media;
pub mod office;
pub mod pdf;
pub mod projects;

use crate::config::{
    auto_detect_engines_via_terminal, collect_diagnostics, install_or_update_engine,
    probe_engines_with_updates, scan_engine_updates, AppSettings, EngineAutoDetectReport,
    EngineInstallResult, SystemDiagnostics,
};
use crate::database::{ProjectSummary, RecentFile, ToolUsageStat};
use crate::errors::{AppError, AppResult};
use crate::jobs::JobRecord;
use crate::modules::ToolModuleDescriptor;
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::cleanup_orphan_temp_dirs;
use crate::system::{collect_hardware_info, SystemHardwareInfo};
use crate::updater::{
    check_github_update, detect_app_installation, download_and_launch_installer,
    launch_app_uninstall, validate_repo_slug, AppInstallInfo, AppUpdateInfo,
};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub modules: Vec<ToolModuleDescriptor>,
    pub top_tools: Vec<ToolUsageStat>,
    pub recent_files: Vec<RecentFile>,
    pub recent_projects: Vec<ProjectSummary>,
    pub active_jobs: Vec<JobRecord>,
}

#[tauri::command]
pub fn get_modules(state: State<'_, AppState>) -> Vec<ToolModuleDescriptor> {
    let settings = state.current_settings();
    state.registry.list(&settings)
}

#[tauri::command]
pub fn load_module(id: String, state: State<'_, AppState>) -> AppResult<ToolModuleDescriptor> {
    let settings = state.current_settings();
    state.registry.load_module(&id, &settings)
}

#[tauri::command]
pub fn unload_module(id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.registry.unload_module(&id)
}

#[tauri::command]
pub fn get_dashboard_summary(state: State<'_, AppState>) -> AppResult<DashboardSummary> {
    let settings = state.current_settings();
    Ok(DashboardSummary {
        modules: state.registry.list(&settings),
        top_tools: state.db.list_top_tools(6)?,
        recent_files: state.db.list_recent_files(8)?,
        recent_projects: state.db.list_recent_projects(6)?,
        active_jobs: state.jobs.list_active(),
    })
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.current_settings()
}

#[tauri::command]
pub async fn save_settings(
    mut new_settings: AppSettings,
    state: State<'_, AppState>,
) -> AppResult<AppSettings> {
    let prev_ffmpeg = state.current_settings().ffmpeg_path;
    if new_settings.max_file_size_mb > 0 {
        new_settings.max_file_size_mb = new_settings.max_file_size_mb.clamp(16, 16384);
    }
    new_settings.max_concurrent_jobs = new_settings.max_concurrent_jobs.clamp(1, 8);
    new_settings.auto_save_interval_sec = new_settings.auto_save_interval_sec.clamp(5, 300);
    new_settings.update_channel = if new_settings.update_channel.eq_ignore_ascii_case("nightly") {
        "nightly".to_string()
    } else {
        "stable".to_string()
    };
    if !new_settings.update_repo.trim().is_empty() {
        new_settings.update_repo = validate_repo_slug(&new_settings.update_repo)?;
    } else {
        new_settings.update_repo = "MohamedDaboub/rustpdf-studio".to_string();
    }

    if !new_settings.output_dir.trim().is_empty() {
        let out_path = PathBuf::from(&new_settings.output_dir);
        std::fs::create_dir_all(&out_path)?;
        let _ = PathValidator::validate_existing_dir(&out_path.to_string_lossy())?;
    }
    if !new_settings.temp_dir.trim().is_empty() {
        let tmp_path = PathBuf::from(&new_settings.temp_dir);
        std::fs::create_dir_all(&tmp_path)?;
        let _ = PathValidator::validate_existing_dir(&tmp_path.to_string_lossy())?;
    }

    let ffmpeg_changed = prev_ffmpeg != new_settings.ffmpeg_path;
    state.db.save_settings(&new_settings)?;
    *state.settings.write().expect("settings lock poisoned") = new_settings.clone();
    if ffmpeg_changed {
        crate::modules::media::invalidate_gpu_cache().await;
    }
    Ok(new_settings)
}

#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> SystemDiagnostics {
    let settings = state.current_settings();
    let (sqlite_ok, sqlite_version) = match state.db.sqlite_version() {
        Ok(ver) => (true, ver),
        Err(e) => (false, format!("Erreur: {e}")),
    };
    collect_diagnostics(&settings, &state.data_dir, sqlite_ok, sqlite_version)
}

#[tauri::command]
pub fn list_jobs(limit: Option<usize>, state: State<'_, AppState>) -> AppResult<Vec<JobRecord>> {
    state.db.list_jobs(limit.unwrap_or(50).min(200))
}

#[tauri::command]
pub fn delete_history_jobs(ids: Vec<String>, state: State<'_, AppState>) -> AppResult<usize> {
    state.jobs.remove_jobs(&ids)
}

#[tauri::command]
pub fn clear_history_jobs(scope: String, state: State<'_, AppState>) -> AppResult<usize> {
    state.jobs.clear_jobs(&scope)
}

#[tauri::command]
pub fn delete_recent_file(id: i64, state: State<'_, AppState>) -> AppResult<bool> {
    state.db.delete_recent_file(id)
}

#[tauri::command]
pub fn clear_recent_files(state: State<'_, AppState>) -> AppResult<usize> {
    state.db.clear_recent_files()
}

#[tauri::command]
pub fn cancel_job(job_id: String, app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    if job_id.trim().is_empty() {
        return Err(AppError::Validation("Identifiant de tâche vide".into()));
    }
    Ok(state.jobs.cancel_job(Some(&app), &job_id))
}

#[tauri::command]
pub fn clean_temp_dir(state: State<'_, AppState>) -> AppResult<usize> {
    let settings = state.current_settings();
    let tmp = PathBuf::from(&settings.temp_dir);
    cleanup_orphan_temp_dirs(&tmp)
}

#[tauri::command]
pub fn reveal_in_explorer(path: String, state: State<'_, AppState>) -> AppResult<()> {
    let settings = state.current_settings();
    let canonical = if std::path::Path::new(&path).is_dir() {
        PathValidator::validate_existing_dir(&path)?
    } else {
        PathValidator::validate_existing_file(&path, settings.max_file_size_mb.max(4096))?
    };

    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if canonical.is_file() {
            cmd.arg(format!("/select,{}", canonical.to_string_lossy()));
        } else {
            cmd.arg(&canonical);
        }
        cmd.spawn()?;
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if canonical.is_file() {
            cmd.arg("-R");
        }
        cmd.arg(&canonical).spawn()?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if canonical.is_file() {
            canonical.parent().unwrap_or(&canonical)
        } else {
            &canonical
        };
        std::process::Command::new("xdg-open").arg(target).spawn()?;
    }

    Ok(())
}

#[tauri::command]
pub async fn auto_detect_engines(
    apply_to_settings: Option<bool>,
    state: State<'_, AppState>,
) -> AppResult<EngineAutoDetectReport> {
    let settings = state.current_settings();
    let report = tokio::task::spawn_blocking(move || auto_detect_engines_via_terminal(settings))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?;

    if apply_to_settings.unwrap_or(true) {
        state.db.save_settings(&report.settings)?;
        *state.settings.write().expect("settings lock poisoned") = report.settings.clone();
    }
    Ok(report)
}

#[tauri::command]
pub async fn get_diagnostics_with_updates(
    state: State<'_, AppState>,
) -> AppResult<SystemDiagnostics> {
    let settings = state.current_settings();
    let (sqlite_ok, sqlite_version) = match state.db.sqlite_version() {
        Ok(ver) => (true, ver),
        Err(e) => (false, format!("Erreur: {e}")),
    };
    let data_dir = state.data_dir.clone();
    let mut diag = tokio::task::spawn_blocking(move || {
        let mut d = collect_diagnostics(&settings, &data_dir, sqlite_ok, sqlite_version);
        let upgrades = scan_engine_updates();
        if !upgrades.is_empty() {
            d.engines = probe_engines_with_updates(&settings, &upgrades);
        }
        d
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    diag.missing_dependencies = diag
        .engines
        .iter()
        .filter(|e| !e.available)
        .map(|e| format!("{} — {}", e.name, e.required_for))
        .collect();
    Ok(diag)
}

#[tauri::command]
pub async fn install_external_engine(
    engine_id: String,
    upgrade: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<EngineInstallResult> {
    let settings = state.current_settings();
    let jobs = state.jobs.clone();
    let res =
        install_or_update_engine(&engine_id, upgrade.unwrap_or(false), settings, app, jobs).await?;

    if let Some(ref found_path) = res.detected_path {
        let mut updated = state.current_settings();
        match engine_id.as_str() {
            "ffmpeg" => updated.ffmpeg_path = Some(found_path.clone()),
            "libreoffice" => updated.libreoffice_path = Some(found_path.clone()),
            "tectonic" => updated.tectonic_path = Some(found_path.clone()),
            "tesseract" => updated.tesseract_path = Some(found_path.clone()),
            "ghostscript" => updated.ghostscript_path = Some(found_path.clone()),
            _ => {}
        }
        let _ = state.db.save_settings(&updated);
        *state.settings.write().expect("settings lock poisoned") = updated;
    }

    Ok(res)
}

#[tauri::command]
pub async fn check_app_update(
    channel_override: Option<String>,
    repo_override: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<AppUpdateInfo> {
    let settings = state.current_settings();
    let ch = channel_override.unwrap_or(settings.update_channel);
    let repo = repo_override
        .filter(|r| !r.trim().is_empty())
        .unwrap_or(settings.update_repo);
    Ok(check_github_update(crate::updater::APP_DISPLAY_VERSION, &ch, &repo).await)
}

#[tauri::command]
pub async fn install_app_update(
    asset_url: String,
    asset_name: String,
    expected_sha256: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let settings = state.current_settings();
    let tmp = PathBuf::from(&settings.temp_dir);
    download_and_launch_installer(
        asset_url,
        asset_name,
        expected_sha256,
        &tmp,
        app,
        state.jobs.clone(),
    )
    .await
}

#[tauri::command]
pub async fn get_app_install_info() -> AppInstallInfo {
    tokio::task::spawn_blocking(detect_app_installation)
        .await
        .unwrap_or_else(|_| detect_app_installation())
}

#[tauri::command]
pub async fn uninstall_app() -> AppResult<String> {
    tokio::task::spawn_blocking(launch_app_uninstall)
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn get_hardware_info(state: State<'_, AppState>) -> AppResult<SystemHardwareInfo> {
    let settings = state.current_settings();
    Ok(collect_hardware_info(&settings).await)
}
