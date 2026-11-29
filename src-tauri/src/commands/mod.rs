pub mod batch;
pub mod image;
pub mod latex;
pub mod media;
pub mod office;
pub mod pdf;
pub mod projects;

use crate::config::{collect_diagnostics, AppSettings, SystemDiagnostics};
use crate::database::{ProjectSummary, RecentFile, ToolUsageStat};
use crate::errors::{AppError, AppResult};
use crate::jobs::JobRecord;
use crate::modules::ToolModuleDescriptor;
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::cleanup_orphan_temp_dirs;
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
pub fn save_settings(
    mut new_settings: AppSettings,
    state: State<'_, AppState>,
) -> AppResult<AppSettings> {
    if new_settings.max_file_size_mb > 0 {
        new_settings.max_file_size_mb = new_settings.max_file_size_mb.clamp(16, 16384);
    }
    new_settings.max_concurrent_jobs = new_settings.max_concurrent_jobs.clamp(1, 8);
    new_settings.auto_save_interval_sec = new_settings.auto_save_interval_sec.clamp(5, 300);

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

    state.db.save_settings(&new_settings)?;
    *state.settings.write().expect("settings lock poisoned") = new_settings.clone();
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
