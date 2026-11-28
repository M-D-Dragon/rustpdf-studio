use crate::database::ProjectSummary;
use crate::errors::AppResult;
use crate::modules::projects::ProjectDetail;
use crate::security::PathValidator;
use crate::services::AppState;
use tauri::State;

#[tauri::command]
pub fn project_list(
    search: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<Vec<ProjectSummary>> {
    state.db.list_projects(search.as_deref())
}

#[tauri::command]
pub fn project_get(id: String, state: State<'_, AppState>) -> AppResult<ProjectDetail> {
    state.db.get_project(&id)
}

#[tauri::command]
pub fn project_create(
    name: String,
    kind: String,
    content_text: String,
    metadata_json: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    state.db.create_project(
        &name,
        &kind,
        &content_text,
        metadata_json.as_deref().unwrap_or("{}"),
    )
}

#[tauri::command]
pub fn project_save(
    id: String,
    name: String,
    content_text: String,
    metadata_json: Option<String>,
    create_version: bool,
    note: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    state.db.save_project(
        &id,
        &name,
        &content_text,
        metadata_json.as_deref().unwrap_or("{}"),
        create_version,
        note.as_deref(),
    )
}

#[tauri::command]
pub fn project_rename(
    id: String,
    new_name: String,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    state.db.rename_project(&id, &new_name)
}

#[tauri::command]
pub fn project_restore_version(
    project_id: String,
    version_id: i64,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    state.db.restore_project_version(&project_id, version_id)
}

#[tauri::command]
pub fn project_delete(id: String, state: State<'_, AppState>) -> AppResult<bool> {
    state.db.delete_project(&id, &state.assets)
}

#[tauri::command]
pub fn project_add_asset(
    project_id: String,
    file_path: String,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    let settings = state.current_settings();
    let valid = PathValidator::validate_existing_file(&file_path, settings.max_file_size_mb)?;
    state
        .db
        .attach_project_asset(&project_id, &valid, &state.assets)
}

#[tauri::command]
pub fn project_remove_asset(
    project_id: String,
    filename: String,
    state: State<'_, AppState>,
) -> AppResult<ProjectDetail> {
    state
        .db
        .remove_project_asset(&project_id, &filename, &state.assets)
}

#[tauri::command]
pub fn project_export_asset(
    project_id: String,
    filename: String,
    output_path: String,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let hash = state
        .db
        .resolve_project_asset_hash(&project_id, &filename)?;
    let stored = state.assets.resolve_hash(&hash)?;
    let dest = PathValidator::validate_output_path(&output_path)?;
    std::fs::copy(&stored, &dest)?;
    Ok(dest.to_string_lossy().to_string())
}
