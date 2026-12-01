use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::media::{
    merge_videos, preview_video_compress, probe_gpu_capabilities, probe_media, process_audio,
    process_video, AudioOptions, GpuMediaCapabilities, MediaInfo, VideoCompressSampleResult,
    VideoOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{clean_display_path, sibling_output_path, StagingFile};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

#[tauri::command]
pub async fn media_gpu_info(state: State<'_, AppState>) -> AppResult<GpuMediaCapabilities> {
    let settings = state.current_settings();
    Ok(probe_gpu_capabilities(&settings).await)
}

#[tauri::command]
pub async fn media_probe(input: String, state: State<'_, AppState>) -> AppResult<MediaInfo> {
    let settings = state.current_settings();
    // Media files are streamed by FFmpeg, so no artificial file-size limit applies.
    let valid = PathValidator::validate_existing_file(&input, 0)?;
    probe_media(&valid, &settings).await
}

#[tauri::command]
pub async fn video_preview_compress(
    input: String,
    options: VideoOptions,
    state: State<'_, AppState>,
) -> AppResult<VideoCompressSampleResult> {
    let settings = state.current_settings();
    let valid = PathValidator::validate_existing_file(&input, 0)?;
    PathValidator::check_extension(&valid, &["mp4", "mkv", "mov", "webm", "avi", "m4v", "gif"])?;
    preview_video_compress(&valid, &options, &settings).await
}

#[tauri::command]
pub async fn audio_process(
    inputs: Vec<String>,
    output_path: Option<String>,
    replace_original: Option<bool>,
    tool_id: Option<String>,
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

    // Write to same-directory staging file when replacing so final commit is an atomic rename.
    let staging = if replace {
        Some(StagingFile::for_target(&final_out)?)
    } else {
        None
    };
    let work_out = staging
        .as_ref()
        .map(|s| s.path().to_path_buf())
        .unwrap_or_else(|| final_out.clone());

    let tracked_tool = tool_id.unwrap_or_else(|| "media.audio".into());
    let (job, token) = state
        .jobs
        .register_job(&tracked_tool, "Traitement Audio FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 1,
            message: "Initialisation Audio FFmpeg...".into(),
            output_path: None,
            error_message: None,
        },
    );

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
            let final_bytes = if let Some(st) = staging {
                st.commit_and_replace(&validated[0], &final_out, true)?
            } else {
                bytes
            };
            let out_str = clean_display_path(&final_out);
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
                .record_recent_file(&name, &out_str, &tracked_tool, final_bytes);
            Ok(out_str)
        }
        Err(err) => {
            let cancelled = matches!(err, AppError::Cancelled);
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: if cancelled {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    },
                    progress: 0,
                    message: if cancelled {
                        "Annulé par l'utilisateur".into()
                    } else {
                        "Échec".into()
                    },
                    output_path: None,
                    error_message: if cancelled {
                        None
                    } else {
                        Some(err.to_string())
                    },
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
    tool_id: Option<String>,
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

    // Write FFmpeg directly to a sibling staging file when replacing to avoid double-copying multi-GB files.
    let staging = if replace {
        Some(StagingFile::for_target(&final_out)?)
    } else {
        None
    };
    let work_out = staging
        .as_ref()
        .map(|s| s.path().to_path_buf())
        .unwrap_or_else(|| final_out.clone());

    let tracked_tool = tool_id.unwrap_or_else(|| "media.video".into());
    let (job, token) = state
        .jobs
        .register_job(&tracked_tool, "Traitement Vidéo FFmpeg");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 1,
            message: "Démarrage FFmpeg...".into(),
            output_path: None,
            error_message: None,
        },
    );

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
            if let Some(st) = staging {
                if options.operation == "compress" && options.skip_if_larger.unwrap_or(true) {
                    let old_bytes = std::fs::metadata(&in_path).map(|m| m.len()).unwrap_or(0);
                    let new_bytes = std::fs::metadata(st.path()).map(|m| m.len()).unwrap_or(0);
                    if old_bytes > 0 && new_bytes >= old_bytes {
                        let old_mb = old_bytes as f64 / (1024.0 * 1024.0);
                        let new_mb = new_bytes as f64 / (1024.0 * 1024.0);
                        let msg = format!(
                            "Compression annulée : le fichier généré ({new_mb:.1} Mo) dépasse l'original ({old_mb:.1} Mo). L'original a été conservé intact — augmentez le CRF (28–34)."
                        );
                        drop(st);
                        jobs.update_progress(
                            Some(&app),
                            &job.id,
                            JobUpdate {
                                status: JobStatus::Failed,
                                progress: 100,
                                message: "Original conservé (sortie plus lourde)".into(),
                                output_path: None,
                                error_message: Some(msg.clone()),
                            },
                        );
                        return Err(AppError::Processing(msg));
                    }
                }
                let _ = st.commit_and_replace(&in_path, &final_out, true)?;
                files = vec![clean_display_path(&final_out)];
            } else {
                files = files
                    .into_iter()
                    .map(|p| clean_display_path(Path::new(&p)))
                    .collect();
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
                let _ = state.db.record_recent_file(&name, first, &tracked_tool, sz);
            }
            Ok(files)
        }
        Err(err) => {
            let cancelled = matches!(err, AppError::Cancelled);
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: if cancelled {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    },
                    progress: 0,
                    message: if cancelled {
                        "Annulé par l'utilisateur".into()
                    } else {
                        "Échec".into()
                    },
                    output_path: None,
                    error_message: if cancelled {
                        None
                    } else {
                        Some(err.to_string())
                    },
                },
            );
            Err(err)
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoBatchTask {
    pub input: String,
    pub replace_original: bool,
    pub options: VideoOptions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoBatchItemResult {
    pub input_path: String,
    pub output_paths: Vec<String>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoBatchReport {
    pub total_videos: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub total_input_bytes: u64,
    pub total_output_bytes: u64,
    pub items: Vec<VideoBatchItemResult>,
}

fn video_batch_target(dir: &Path, input: &Path, operation: &str, out_ext: &str) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    if operation == "frames" {
        return dir.join(format!("{stem}_frames"));
    }
    let clean_ext = out_ext.trim().trim_start_matches('.');
    let candidate = dir.join(format!("{stem}.{clean_ext}"));
    if candidate != input && !candidate.exists() {
        return candidate;
    }
    dir.join(format!("{stem}_{operation}.{clean_ext}"))
}

#[tauri::command]
pub async fn video_process_batch(
    tasks: Vec<VideoBatchTask>,
    output_dir: Option<String>,
    parallelism: Option<usize>,
    tool_id: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<VideoBatchReport> {
    if tasks.is_empty() {
        return Err(AppError::Validation(
            "sélectionnez au moins une vidéo à traiter".into(),
        ));
    }

    let settings = state.current_settings();
    let needs_dir = tasks
        .iter()
        .any(|t| !t.replace_original || t.options.operation == "frames");
    let target_dir = if needs_dir {
        let raw_dir = output_dir
            .as_deref()
            .ok_or_else(|| AppError::Validation("dossier de sortie manquant".into()))?;
        Some(PathValidator::validate_existing_dir(raw_dir)?)
    } else {
        None
    };

    struct PreparedTask {
        idx: usize,
        in_path: PathBuf,
        in_bytes: u64,
        replace: bool,
        final_out: PathBuf,
        options: VideoOptions,
    }

    let mut prepared = Vec::with_capacity(tasks.len());
    for (idx, t) in tasks.into_iter().enumerate() {
        let in_path = PathValidator::validate_existing_file(&t.input, 0)?;
        PathValidator::check_extension(
            &in_path,
            &["mp4", "mkv", "mov", "webm", "avi", "m4v", "gif"],
        )?;
        let in_bytes = std::fs::metadata(&in_path).map(|m| m.len()).unwrap_or(0);
        let replace = t.replace_original && t.options.operation != "frames";
        let out_ext = match t.options.operation.as_str() {
            "gif" => "gif".to_string(),
            "extract_audio" => "mp3".to_string(),
            "frames" => "png".to_string(),
            "subtitles" => {
                if t.options.output_format.eq_ignore_ascii_case("vtt") {
                    "vtt".to_string()
                } else {
                    "srt".to_string()
                }
            }
            "mute" => in_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("mp4")
                .to_string(),
            _ => t.options.output_format.clone(),
        };
        let final_out = if t.options.operation == "frames" {
            let dir = video_batch_target(
                target_dir.as_ref().expect("target_dir verified"),
                &in_path,
                "frames",
                "png",
            );
            std::fs::create_dir_all(&dir)?;
            dir
        } else if replace {
            sibling_output_path(&in_path, &out_ext)?
        } else {
            video_batch_target(
                target_dir.as_ref().expect("target_dir verified"),
                &in_path,
                &t.options.operation,
                &out_ext,
            )
        };
        prepared.push(PreparedTask {
            idx,
            in_path,
            in_bytes,
            replace,
            final_out,
            options: t.options,
        });
    }

    let total = prepared.len();
    let workers = parallelism.unwrap_or(2).clamp(1, 4).min(total);
    let tracked_tool = tool_id.unwrap_or_else(|| "media.video".into());
    let (job, token) = state.jobs.register_job(
        &tracked_tool,
        &format!("Studio Vidéo parallèle ({total} vidéo(s), {workers} simultanée(s))"),
    );
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 1,
            message: format!("Lancement de {workers} traitement(s) vidéo en parallèle..."),
            output_path: None,
            error_message: None,
        },
    );

    let progress_slots = Arc::new(Mutex::new(vec![0u8; total]));
    let active_names = Arc::new(Mutex::new(vec![String::new(); total]));
    let worker_sem = Arc::new(Semaphore::new(workers));
    let mut join_set = JoinSet::new();

    for task in prepared {
        let sem = worker_sem.clone();
        let settings_c = settings.clone();
        let tok = token.clone();
        let app_c = app.clone();
        let jobs_c = jobs.clone();
        let job_id = job.id.clone();
        let slots_c = progress_slots.clone();
        let names_c = active_names.clone();

        join_set.spawn(async move {
            let _worker_permit = sem.acquire_owned().await.expect("worker semaphore closed");
            if tok.is_cancelled() {
                return (
                    task.idx,
                    VideoBatchItemResult {
                        input_path: task.in_path.to_string_lossy().to_string(),
                        output_paths: vec![],
                        input_bytes: task.in_bytes,
                        output_bytes: 0,
                        success: false,
                        error: Some("Annulé".into()),
                    },
                );
            }

            let file_name = task
                .in_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
                .to_string();
            if let Ok(mut n) = names_c.lock() {
                n[task.idx] = file_name.clone();
            }

            let staging = if task.replace {
                match StagingFile::for_target(&task.final_out) {
                    Ok(st) => Some(st),
                    Err(e) => {
                        return (
                            task.idx,
                            VideoBatchItemResult {
                                input_path: task.in_path.to_string_lossy().to_string(),
                                output_paths: vec![],
                                input_bytes: task.in_bytes,
                                output_bytes: 0,
                                success: false,
                                error: Some(e.to_string()),
                            },
                        );
                    }
                }
            } else {
                None
            };

            let work_out = staging
                .as_ref()
                .map(|s| s.path().to_path_buf())
                .unwrap_or_else(|| task.final_out.clone());

            let res = process_video(
                &task.in_path,
                &work_out,
                &task.options,
                &settings_c,
                &tok,
                |pct, _msg| {
                    let (overall, active_summary) = {
                        let mut slots = slots_c.lock().expect("slots poisoned");
                        slots[task.idx] = pct.min(99);
                        let sum: usize = slots.iter().map(|&v| v as usize).sum();
                        let done_cnt = slots.iter().filter(|&&v| v == 100).count();
                        let overall = (sum / total).clamp(1, 99) as u8;
                        let names = names_c.lock().expect("names poisoned");
                        let running: Vec<String> = slots
                            .iter()
                            .enumerate()
                            .filter(|(_, &p)| p > 0 && p < 100)
                            .take(3)
                            .map(|(i, &p)| format!("{} ({p}%)", names[i]))
                            .collect();
                        let summary = if running.is_empty() {
                            format!("{done_cnt}/{total} terminée(s)")
                        } else {
                            format!("{done_cnt}/{total} terminée(s) · {}", running.join(" | "))
                        };
                        (overall, summary)
                    };
                    jobs_c.update_progress(
                        Some(&app_c),
                        &job_id,
                        JobUpdate {
                            status: JobStatus::Running,
                            progress: overall,
                            message: active_summary,
                            output_path: None,
                            error_message: None,
                        },
                    );
                },
            )
            .await;

            match res {
                Ok(mut out_files) => {
                    let out_bytes = if let Some(st) = staging {
                        if task.options.operation == "compress"
                            && task.options.skip_if_larger.unwrap_or(true)
                        {
                            let new_bytes =
                                std::fs::metadata(st.path()).map(|m| m.len()).unwrap_or(0);
                            if task.in_bytes > 0 && new_bytes >= task.in_bytes {
                                drop(st);
                                if let Ok(mut slots) = slots_c.lock() {
                                    slots[task.idx] = 100;
                                }
                                let old_mb = task.in_bytes as f64 / (1024.0 * 1024.0);
                                let new_mb = new_bytes as f64 / (1024.0 * 1024.0);
                                return (
                                    task.idx,
                                    VideoBatchItemResult {
                                        input_path: clean_display_path(&task.in_path),
                                        output_paths: vec![],
                                        input_bytes: task.in_bytes,
                                        output_bytes: 0,
                                        success: false,
                                        error: Some(format!(
                                            "Original conservé ({old_mb:.1} Mo) : la sortie aurait fait {new_mb:.1} Mo"
                                        )),
                                    },
                                );
                            }
                        }
                        match st.commit_and_replace(&task.in_path, &task.final_out, true) {
                            Ok(b) => {
                                out_files = vec![clean_display_path(&task.final_out)];
                                b
                            }
                            Err(e) => {
                                return (
                                    task.idx,
                                    VideoBatchItemResult {
                                        input_path: clean_display_path(&task.in_path),
                                        output_paths: vec![],
                                        input_bytes: task.in_bytes,
                                        output_bytes: 0,
                                        success: false,
                                        error: Some(e.to_string()),
                                    },
                                );
                            }
                        }
                    } else {
                        out_files = out_files
                            .into_iter()
                            .map(|p| clean_display_path(Path::new(&p)))
                            .collect();
                        out_files
                            .iter()
                            .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
                            .sum()
                    };

                    if let Ok(mut slots) = slots_c.lock() {
                        slots[task.idx] = 100;
                    }
                    (
                        task.idx,
                        VideoBatchItemResult {
                            input_path: clean_display_path(&task.in_path),
                            output_paths: out_files,
                            input_bytes: task.in_bytes,
                            output_bytes: out_bytes,
                            success: true,
                            error: None,
                        },
                    )
                }
                Err(e) => {
                    if let Ok(mut slots) = slots_c.lock() {
                        slots[task.idx] = 100;
                    }
                    (
                        task.idx,
                        VideoBatchItemResult {
                            input_path: task.in_path.to_string_lossy().to_string(),
                            output_paths: vec![],
                            input_bytes: task.in_bytes,
                            output_bytes: 0,
                            success: false,
                            error: Some(e.to_string()),
                        },
                    )
                }
            }
        });
    }

    let mut ordered: Vec<(usize, VideoBatchItemResult)> = Vec::with_capacity(total);
    while let Some(joined) = join_set.join_next().await {
        if let Ok(item) = joined {
            ordered.push(item);
        }
    }
    ordered.sort_by_key(|(idx, _)| *idx);

    let items: Vec<VideoBatchItemResult> = ordered.into_iter().map(|(_, r)| r).collect();
    let succeeded = items.iter().filter(|i| i.success).count();
    let failed = total - succeeded;
    let total_input_bytes: u64 = items.iter().map(|i| i.input_bytes).sum();
    let total_output_bytes: u64 = items
        .iter()
        .filter(|i| i.success)
        .map(|i| i.output_bytes)
        .sum();

    for it in items.iter().filter(|i| i.success) {
        if let Some(first) = it.output_paths.first() {
            let name = PathBuf::from(first)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
                .to_string();
            let _ = state
                .db
                .record_recent_file(&name, first, &tracked_tool, it.output_bytes);
        }
    }

    if token.is_cancelled() {
        jobs.update_progress(
            Some(&app),
            &job.id,
            JobUpdate {
                status: JobStatus::Cancelled,
                progress: 0,
                message: "Traitement parallèle annulé".into(),
                output_path: None,
                error_message: None,
            },
        );
        return Err(AppError::Cancelled);
    }

    let first_out = items.iter().find_map(|i| i.output_paths.first().cloned());
    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Completed,
            progress: 100,
            message: format!("{succeeded}/{total} vidéo(s) terminée(s)"),
            output_path: first_out,
            error_message: None,
        },
    );

    Ok(VideoBatchReport {
        total_videos: total,
        succeeded,
        failed,
        total_input_bytes,
        total_output_bytes,
        items,
    })
}

#[tauri::command]
pub async fn video_merge(
    inputs: Vec<String>,
    output_path: String,
    tool_id: Option<String>,
    options: VideoOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    if inputs.len() < 2 {
        return Err(AppError::Validation(
            "sélectionnez au moins 2 vidéos à fusionner".into(),
        ));
    }
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, 0)?;
        PathValidator::check_extension(&p, &["mp4", "mkv", "mov", "webm", "avi", "m4v"])?;
        validated.push(p);
    }
    let final_out = PathValidator::validate_output_path(&output_path)?;
    let tracked_tool = tool_id.unwrap_or_else(|| "video.merge".into());
    let (job, token) = state.jobs.register_job(
        &tracked_tool,
        &format!("Fusion Vidéo ({} clips)", validated.len()),
    );
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 1,
            message: "Préparation de la fusion vidéo...".into(),
            output_path: None,
            error_message: None,
        },
    );

    let app_c = app.clone();
    let job_id = job.id.clone();
    let jobs_c = jobs.clone();
    match merge_videos(
        &validated,
        &final_out,
        &options,
        &settings,
        &token,
        |pct, msg| {
            jobs_c.update_progress(
                Some(&app_c),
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
    .await
    {
        Ok(bytes) => {
            let out_str = clean_display_path(&final_out);
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: "Vidéos fusionnées".into(),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            let name = final_out
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
                .to_string();
            let _ = state
                .db
                .record_recent_file(&name, &out_str, &tracked_tool, bytes);
            Ok(out_str)
        }
        Err(err) => {
            let cancelled = matches!(err, AppError::Cancelled);
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: if cancelled {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    },
                    progress: 0,
                    message: if cancelled {
                        "Annulé par l'utilisateur".into()
                    } else {
                        "Échec".into()
                    },
                    output_path: None,
                    error_message: if cancelled {
                        None
                    } else {
                        Some(err.to_string())
                    },
                },
            );
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_batch_target_handles_frames_folders_and_collisions() {
        let dir = Path::new("exports");
        let frames_dir = video_batch_target(dir, Path::new("clip.mp4"), "frames", "png");
        assert!(frames_dir.ends_with("clip_frames"));

        let out_mp4 = video_batch_target(dir, Path::new("sub/movie.mkv"), "compress", "mp4");
        assert!(out_mp4.ends_with("movie.mp4"));
    }
}
