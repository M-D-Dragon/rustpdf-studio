use crate::errors::{AppError, AppResult};
use crate::modules::latex::packages::{
    build_latex_library_report, manage_latex_package, LatexLibraryReport,
};
use crate::modules::latex::templates::{builtin_templates, LatexTemplate};
use crate::modules::latex::{
    compile_latex, detect_latex_status, export_latex_project_folder, list_project_image_previews,
    LatexCompileResult, LatexEngineStatus, LatexProjectImageItem,
};
use crate::security::PathValidator;
use crate::services::AppState;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn latex_status(state: State<'_, AppState>) -> LatexEngineStatus {
    detect_latex_status(&state.current_settings())
}

#[tauri::command]
pub fn latex_templates() -> Vec<LatexTemplate> {
    builtin_templates()
}

#[tauri::command]
pub async fn latex_package_library(state: State<'_, AppState>) -> AppResult<LatexLibraryReport> {
    let settings = state.current_settings();
    tokio::task::spawn_blocking(move || build_latex_library_report(&settings))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))
}

#[tauri::command]
pub async fn latex_install_package(name: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || manage_latex_package(&name, true))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn latex_uninstall_package(name: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || manage_latex_package(&name, false))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn latex_project_images(
    project_id: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<LatexProjectImageItem>> {
    let db = state.db.clone();
    let assets = state.assets.clone();
    tokio::task::spawn_blocking(move || list_project_image_previews(&project_id, &db, &assets))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn latex_export_folder(
    project_id: String,
    target_dir: String,
    source: String,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let dir = PathBuf::from(target_dir);
    let db = state.db.clone();
    let assets = state.assets.clone();
    tokio::task::spawn_blocking(move || {
        export_latex_project_folder(&project_id, &dir, &source, &db, &assets)
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn latex_compile(
    source: String,
    output_pdf_path: String,
    engine: String,
    project_id: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<LatexCompileResult> {
    let settings = state.current_settings();
    let out = PathValidator::validate_output_path(&output_pdf_path)?;
    let db = state.db.clone();
    let assets = state.assets.clone();

    let res = tokio::task::spawn_blocking(move || {
        compile_latex(
            &source,
            &out,
            &engine,
            project_id.as_deref(),
            &settings,
            &db,
            &assets,
        )
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;

    if let Some(ref p) = res.output_pdf_path {
        let name = PathBuf::from(p)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("latex.pdf")
            .to_string();
        let _ = state
            .db
            .record_recent_file(&name, p, "latex.studio", res.output_bytes);
    }

    Ok(res)
}
