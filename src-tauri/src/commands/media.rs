use crate::errors::AppResult;
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::media::{
    probe_media, process_audio, process_video, AudioOptions, MediaInfo, VideoOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn media_probe(input: String, state: State<'_, AppState>) -> AppResult<MediaInfo> {
    let settings = state.current_settings();
    let valid = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    probe_media(&valid, &settings).await
}

#[tauri::command]
pub async fn audio_process(
    inputs: Vec<String>,
    output_path: String,
    options: AudioOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, settings.max_file_size_mb)?;
        PathValidator::check_extension(
            &p,
            &[
                "mp3", "wav", "flac", "aac", "ogg", "opus", "m4a", "mp4", "mkv", "mov", "webm",
                "avi",
            ],
        )?;
        validated.push(p);
    }
    let out = PathValidator::validate_output_path(&output_path)?;

    let (job, token) = state
        .jobs
        .register_job("media.audio", "Traitement Audio FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = process_audio(&validated, &out, &options, &settings, &token, |pct, msg| {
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
    .await;

    let out_str = out.to_string_lossy().to_string();
    match res {
        Ok(bytes) => {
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
            let name = out
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("audio")
                .to_string();
            let _ = state
                .db
                .record_recent_file(&name, &out_str, "media.audio", bytes);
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
    output_path: String,
    options: VideoOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &["mp4", "mkv", "mov", "webm", "avi", "m4v", "gif"],
    )?;

    let out = if options.operation == "frames" {
        PathValidator::validate_existing_dir(&output_path)?
    } else {
        PathValidator::validate_output_path(&output_path)?
    };

    let (job, token) = state
        .jobs
        .register_job("media.video", "Traitement Vidéo FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = process_video(&in_path, &out, &options, &settings, &token, |pct, msg| {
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
    .await;

    match res {
        Ok(files) => {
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
