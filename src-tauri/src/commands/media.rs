use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::media::{
    probe_media, process_audio, process_video, AudioOptions, MediaInfo, VideoOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{commit_output_replacing, sibling_output_path, TempWorkspace};
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn media_probe(input: String, state: State<'_, AppState>) -> AppResult<MediaInfo> {
    let settings = state.current_settings();
    // Media files are streamed by FFmpeg, so no artificial file-size limit applies.
    let valid = PathValidator::validate_existing_file(&input, 0)?;
    probe_media(&valid, &settings).await
}

#[tauri::command]
pub async fn audio_process(
    inputs: Vec<String>,
    output_path: Option<String>,
    replace_original: Option<bool>,
    options: AudioOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, 0)?;
        PathValidator::check_extension(
            &p,
            &[
                "mp3", "wav", "flac", "aac", "ogg", "opus", "m4a", "mp4", "mkv", "mov", "webm",
                "avi",
            ],
        )?;
        validated.push(p);
    }
    if validated.is_empty() {
        return Err(AppError::Validation("aucun fichier sélectionné".into()));
    }

    let replace = replace_original.unwrap_or(false) && options.operation != "merge";
    let final_out = if replace {
        sibling_output_path(&validated[0], &options.output_format)?
    } else {
        let raw_out = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        PathValidator::validate_output_path(raw_out)?
    };

    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "media_audio")?;
    let work_out = if replace {
        ws.child(&format!(
            "output.{}",
            options.output_format.trim_start_matches('.')
        ))
    } else {
        final_out.clone()
    };

    let (job, token) = state
        .jobs
        .register_job("media.audio", "Traitement Audio FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = process_audio(
        &validated,
        &work_out,
        &options,
        &settings,
        &token,
        |pct, msg| {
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
        },
    )
    .await;

    match res {
        Ok(bytes) => {
            let final_bytes = if replace {
                commit_output_replacing(&work_out, &validated[0], &final_out, true)?
            } else {
                bytes
            };
            let out_str = final_out.to_string_lossy().to_string();
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: "Piste audio exportée".into(),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            let name = final_out
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("audio")
                .to_string();
            let _ = state
                .db
                .record_recent_file(&name, &out_str, "media.audio", final_bytes);
            Ok(out_str)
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
pub async fn video_process(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    options: VideoOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    let settings = state.current_settings();
    // No size cap on video files: FFmpeg streams directly from disk.
    let in_path = PathValidator::validate_existing_file(&input, 0)?;
    PathValidator::check_extension(
        &in_path,
        &["mp4", "mkv", "mov", "webm", "avi", "m4v", "gif"],
    )?;

    let replace = replace_original.unwrap_or(false) && options.operation != "frames";
    let final_out = if options.operation == "frames" {
        let raw_dir = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("dossier de sortie manquant".into()))?;
        PathValidator::validate_existing_dir(raw_dir)?
    } else if replace {
        sibling_output_path(&in_path, &options.output_format)?
    } else {
        let raw_out = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        PathValidator::validate_output_path(raw_out)?
    };

    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "media_video")?;
    let work_out = if replace {
        ws.child(&format!(
            "output.{}",
            options.output_format.trim_start_matches('.')
        ))
    } else {
        final_out.clone()
    };

    let (job, token) = state
        .jobs
        .register_job("media.video", "Traitement Vidéo FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = process_video(
        &in_path,
        &work_out,
        &options,
        &settings,
        &token,
        |pct, msg| {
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
        },
    )
    .await;

    match res {
        Ok(mut files) => {
            if replace {
                let _ = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
                files = vec![final_out.to_string_lossy().to_string()];
            }
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{} fichier(s) produit(s)", files.len()),
                    output_path: files.first().cloned(),
                    error_message: None,
                },
            );
            if let Some(first) = files.first() {
                let sz = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0);
                let name = PathBuf::from(first)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("video")
                    .to_string();
                let _ = state.db.record_recent_file(&name, first, "media.video", sz);
            }
            Ok(files)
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
