use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::image::{
    build_collage, estimate_image, generate_image_thumbnails, preview_image_compare, process_image,
    remove_background_chroma, run_ocr, CollageOptions, ImageComparePreview, ImageEstimate,
    ImageOutputInfo, ImageThumbnailInfo, ImageTransformOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{commit_output_replacing, sibling_output_path, TempWorkspace};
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
#[allow(clippy::too_many_arguments)]
pub async fn image_estimate(
    input: String,
    format: String,
    quality: u8,
    resize_width: Option<u32>,
    resize_height: Option<u32>,
    keep_aspect: bool,
    rotate_deg: u16,
    state: State<'_, AppState>,
) -> AppResult<ImageEstimate> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"],
    )?;
    tokio::task::spawn_blocking(move || {
        estimate_image(
            &in_path,
            &format,
            quality,
            resize_width,
            resize_height,
            keep_aspect,
            rotate_deg,
        )
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn image_process(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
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

    let replace = replace_original.unwrap_or(false);
    let final_out = if replace {
        sibling_output_path(&in_path, &options.output_format)?
    } else {
        let raw = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        PathValidator::validate_output_path(raw)?
    };
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "img_rep")?;
    let work_out = if replace {
        ws.child(&format!(
            "output.{}",
            options.output_format.trim_start_matches('.')
        ))
    } else {
        final_out.clone()
    };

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

    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let res = tokio::task::spawn_blocking(move || process_image(&in_clone, &work_clone, &options))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?;

    match res {
        Ok(mut info) => {
            if replace {
                let final_bytes = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
                info.output_bytes = final_bytes;
                info.output_path = final_out.to_string_lossy().to_string();
            }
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
    output_path: Option<String>,
    replace_original: Option<bool>,
    tolerance: f32,
    state: State<'_, AppState>,
) -> AppResult<ImageOutputInfo> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["png", "jpg", "jpeg", "webp", "bmp"])?;

    let replace = replace_original.unwrap_or(false);
    let final_out = if replace {
        sibling_output_path(&in_path, "png")?
    } else {
        let raw = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        PathValidator::validate_output_path(raw)?
    };
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "bg_rep")?;
    let work_out = if replace {
        ws.child("output.png")
    } else {
        final_out.clone()
    };

    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let mut info = tokio::task::spawn_blocking(move || {
        remove_background_chroma(&in_clone, &work_clone, tolerance)
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;

    if replace {
        let final_bytes = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
        info.output_bytes = final_bytes;
        info.output_path = final_out.to_string_lossy().to_string();
    }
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

#[tauri::command]
pub async fn image_preview_compare(
    input: String,
    options: ImageTransformOptions,
    state: State<'_, AppState>,
) -> AppResult<ImageComparePreview> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"],
    )?;
    let tmp = PathBuf::from(&settings.temp_dir);
    tokio::task::spawn_blocking(move || preview_image_compare(&in_path, &options, &tmp))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn image_thumbnails(
    inputs: Vec<String>,
    max_px: Option<u32>,
    state: State<'_, AppState>,
) -> AppResult<Vec<ImageThumbnailInfo>> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        if let Ok(p) = PathValidator::validate_existing_file(raw, settings.max_file_size_mb) {
            if PathValidator::check_extension(
                &p,
                &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"],
            )
            .is_ok()
            {
                validated.push(p);
            }
        }
    }
    let side = max_px.unwrap_or(240);
    tokio::task::spawn_blocking(move || generate_image_thumbnails(&validated, side))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}
