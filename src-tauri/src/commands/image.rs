use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::image::{
    build_collage, process_image, remove_background_chroma, run_ocr, CollageOptions,
    ImageOutputInfo, ImageTransformOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, State};

fn record_img_recent(state: &AppState, tool_id: &str, path: &str, bytes: u64) {
    let name = PathBuf::from(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image")
        .to_string();
    let _ = state.db.record_recent_file(&name, path, tool_id, bytes);
}

#[tauri::command]
pub async fn image_process(
    input: String,
    output_path: String,
    options: ImageTransformOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ImageOutputInfo> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"],
    )?;
    let out = PathValidator::validate_output_path(&output_path)?;

    let (job, _token) = state
        .jobs
        .register_job("image.transform", "Traitement image");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 25,
            message: "Application des transformations...".into(),
            output_path: None,
            error_message: None,
        },
    );

    let res = tokio::task::spawn_blocking(move || process_image(&in_path, &out, &options))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?;

    match res {
        Ok(info) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{}x{} px", info.width, info.height),
                    output_path: Some(info.output_path.clone()),
                    error_message: None,
                },
            );
            record_img_recent(
                &state,
                "image.transform",
                &info.output_path,
                info.output_bytes,
            );
            Ok(info)
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Échec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn image_collage(
    inputs: Vec<String>,
    output_path: String,
    options: CollageOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ImageOutputInfo> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, settings.max_file_size_mb)?;
        PathValidator::check_extension(&p, &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"])?;
        validated.push(p);
    }
    let out = PathValidator::validate_output_path(&output_path)?;

    let (job, token) = state.jobs.register_job("image.collage", "Création collage");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = tokio::task::spawn_blocking(move || {
        build_collage(&validated, &out, &options, &token, |pct, msg| {
            jobs_ref.update_progress(
                Some(&app_clone),
                &job_id,
                JobUpdate {
                    status: JobStatus::Running,
                    progress: pct,
                    message: msg,
                    output_path: None,
                    error_message: None,
                },
            );
        })
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    match res {
        Ok(info) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("Grille {}x{} px", info.width, info.height),
                    output_path: Some(info.output_path.clone()),
                    error_message: None,
                },
            );
            record_img_recent(
                &state,
                "image.collage",
                &info.output_path,
                info.output_bytes,
            );
            Ok(info)
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Échec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn image_remove_bg(
    input: String,
    output_path: String,
    tolerance: f32,
    state: State<'_, AppState>,
) -> AppResult<ImageOutputInfo> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["png", "jpg", "jpeg", "webp", "bmp"])?;
    let out = PathValidator::validate_output_path(&output_path)?;

    let info =
        tokio::task::spawn_blocking(move || remove_background_chroma(&in_path, &out, tolerance))
            .await
            .map_err(|e| AppError::Processing(e.to_string()))??;
    record_img_recent(&state, "image.ocr", &info.output_path, info.output_bytes);
    Ok(info)
}

#[tauri::command]
pub async fn image_ocr(
    input: String,
    lang: String,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
    )?;
    tokio::task::spawn_blocking(move || run_ocr(&in_path, &lang, &settings))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}
