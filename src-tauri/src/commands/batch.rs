use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::image::{process_image, ImageTransformOptions};
use crate::modules::media::{process_audio, process_video, AudioOptions, VideoOptions};
use crate::modules::pdf::ops::compress_pdf;
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{clean_display_path, sibling_output_path, StagingFile};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchOptions {
    pub format: Option<String>,
    pub quality: Option<u8>,
    pub max_width: Option<u32>,
    pub crf: Option<u8>,
    pub codec: Option<String>,
    pub hw_mode: Option<String>,
    pub speed_preset: Option<String>,
    pub target_height: Option<u32>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItemResult {
    pub input_path: String,
    pub output_path: Option<String>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchReport {
    pub total_files: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub total_input_bytes: u64,
    pub total_output_bytes: u64,
    pub items: Vec<BatchItemResult>,
}

fn batch_target_in_dir(dir: &Path, input: &Path, ext: &str) -> AppResult<PathBuf> {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fichier");
    let clean_ext = ext.trim().trim_start_matches('.');
    let candidate = dir.join(format!("{stem}.{clean_ext}"));
    if candidate != input && !candidate.exists() {
        return Ok(candidate);
    }
    Ok(dir.join(format!("{stem}_traite.{clean_ext}")))
}

#[tauri::command]
pub async fn batch_run(
    mode: String,
    inputs: Vec<String>,
    output_dir: Option<String>,
    replace_original: bool,
    options: BatchOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<BatchReport> {
    if inputs.is_empty() {
        return Err(AppError::Validation(
            "sélectionnez au moins un fichier pour le lot".into(),
        ));
    }

    let settings = state.current_settings();
    let max_mb = match mode.as_str() {
        "video_compress" | "audio_convert" => 0,
        _ => settings.max_file_size_mb,
    };

    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, max_mb)?;
        match mode.as_str() {
            "pdf_compress" => {
                PathValidator::check_extension(&p, &["pdf"])?;
            }
            "image_convert" => {
                PathValidator::check_extension(
                    &p,
                    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
                )?;
            }
            "video_compress" => {
                PathValidator::check_extension(&p, &["mp4", "mkv", "mov", "webm", "avi", "m4v"])?;
            }
            "audio_convert" => {
                PathValidator::check_extension(
                    &p,
                    &[
                        "mp3", "wav", "flac", "aac", "ogg", "opus", "m4a", "mp4", "mkv",
                    ],
                )?;
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "mode de traitement par lot inconnu : {mode}"
                )))
            }
        }
        validated.push(p);
    }

    let target_dir = if replace_original {
        None
    } else {
        let raw_dir = output_dir
            .as_deref()
            .ok_or_else(|| AppError::Validation("dossier de sortie manquant".into()))?;
        Some(PathValidator::validate_existing_dir(raw_dir)?)
    };

    let (job, token) = state
        .jobs
        .register_job("batch.queue", "Traitement par lots");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let total = validated.len();
    let mut items = Vec::with_capacity(total);
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut total_in = 0u64;
    let mut total_out = 0u64;

    let out_ext = match mode.as_str() {
        "pdf_compress" => "pdf".to_string(),
        "image_convert" => options
            .format
            .clone()
            .unwrap_or_else(|| "webp".into())
            .to_lowercase(),
        "video_compress" => options
            .format
            .clone()
            .unwrap_or_else(|| "mp4".into())
            .to_lowercase(),
        "audio_convert" => options
            .format
            .clone()
            .unwrap_or_else(|| "mp3".into())
            .to_lowercase(),
        _ => "out".into(),
    };

    for (idx, in_path) in validated.iter().enumerate() {
        if token.is_cancelled() {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Cancelled,
                    progress: ((idx * 100) / total) as u8,
                    message: "Lot annulé par l'utilisateur".into(),
                    output_path: None,
                    error_message: None,
                },
            );
            return Err(AppError::Cancelled);
        }

        let file_name = in_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("fichier")
            .to_string();
        let in_bytes = std::fs::metadata(in_path).map(|m| m.len()).unwrap_or(0);
        total_in = total_in.saturating_add(in_bytes);

        let base_pct = ((idx * 100) / total).max(1) as u8;
        jobs.update_progress(
            Some(&app),
            &job.id,
            JobUpdate {
                status: JobStatus::Running,
                progress: base_pct,
                message: format!("Fichier {}/{} : {file_name}", idx + 1, total),
                output_path: None,
                error_message: None,
            },
        );

        let final_out = if replace_original {
            sibling_output_path(in_path, &out_ext)?
        } else {
            batch_target_in_dir(
                target_dir.as_ref().expect("target_dir verified"),
                in_path,
                &out_ext,
            )?
        };

        let staging = if replace_original {
            Some(StagingFile::for_target(&final_out)?)
        } else {
            None
        };
        let work_out = staging
            .as_ref()
            .map(|s| s.path().to_path_buf())
            .unwrap_or_else(|| final_out.clone());

        let item_res: AppResult<u64> = match mode.as_str() {
            "pdf_compress" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let rep =
                    tokio::task::spawn_blocking(move || compress_pdf(&in_c, &out_c, |_, _| {}))
                        .await
                        .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(rep.compressed_bytes)
            }
            "image_convert" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let img_opts = ImageTransformOptions {
                    output_format: out_ext.clone(),
                    quality: options.quality,
                    resize_width: options.max_width,
                    resize_height: None,
                    keep_aspect: true,
                    crop: None,
                    rotate_deg: None,
                    flip_horizontal: false,
                    flip_vertical: false,
                    filter: None,
                    brightness: 0,
                    contrast: 0.0,
                    saturation: 0.0,
                    sharpen: 0.0,
                };
                let info =
                    tokio::task::spawn_blocking(move || process_image(&in_c, &out_c, &img_opts))
                        .await
                        .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(info.output_bytes)
            }
            "video_compress" => {
                let vid_opts = VideoOptions {
                    operation: "compress".into(),
                    output_format: out_ext.clone(),
                    crf: options.crf,
                    codec: options.codec.clone(),
                    hw_mode: options.hw_mode.clone(),
                    speed_preset: options.speed_preset.clone(),
                    fast_trim: None,
                    start_sec: None,
                    duration_sec: None,
                    target_height: options.target_height,
                    fps: None,
                    skip_if_larger: Some(true),
                };
                let app_c = app.clone();
                let jid = job.id.clone();
                let jobs_r = jobs.clone();
                let fname_c = file_name.clone();
                let slice = 100.0 / total as f32;
                let base_f = idx as f32 * slice;
                process_video(
                    in_path,
                    &work_out,
                    &vid_opts,
                    &settings,
                    &token,
                    |p, msg| {
                        let overall = (base_f + (p as f32 / 100.0) * slice).clamp(1.0, 99.0) as u8;
                        jobs_r.update_progress(
                            Some(&app_c),
                            &jid,
                            JobUpdate {
                                status: JobStatus::Running,
                                progress: overall,
                                message: format!("[{}/{total}] {fname_c} — {msg}", idx + 1),
                                output_path: None,
                                error_message: None,
                            },
                        );
                    },
                )
                .await?;
                Ok(std::fs::metadata(&work_out).map(|m| m.len()).unwrap_or(0))
            }
            "audio_convert" => {
                let aud_opts = AudioOptions {
                    operation: "convert".into(),
                    output_format: out_ext.clone(),
                    bitrate_kbps: options.bitrate_kbps,
                    start_sec: None,
                    duration_sec: None,
                    volume_factor: None,
                    speed_factor: None,
                    reverse: None,
                };
                process_audio(
                    std::slice::from_ref(in_path),
                    &work_out,
                    &aud_opts,
                    &settings,
                    &token,
                    |_, _| {},
                )
                .await
            }
            _ => unreachable!(),
        };

        match item_res {
            Ok(bytes) => {
                if replace_original && mode == "video_compress" && in_bytes > 0 && bytes >= in_bytes
                {
                    drop(staging);
                    failed += 1;
                    let old_mb = in_bytes as f64 / (1024.0 * 1024.0);
                    let new_mb = bytes as f64 / (1024.0 * 1024.0);
                    items.push(BatchItemResult {
                        input_path: clean_display_path(in_path),
                        output_path: None,
                        input_bytes: in_bytes,
                        output_bytes: 0,
                        success: false,
                        error: Some(format!(
                            "Original conservé ({old_mb:.1} Mo) : la sortie aurait fait {new_mb:.1} Mo"
                        )),
                    });
                    continue;
                }
                let final_bytes = if let Some(st) = staging {
                    st.commit_and_replace(in_path, &final_out, true)?
                } else {
                    bytes
                };
                succeeded += 1;
                total_out = total_out.saturating_add(final_bytes);
                let out_str = clean_display_path(&final_out);
                let out_name = final_out
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&file_name)
                    .to_string();
                let _ =
                    state
                        .db
                        .record_recent_file(&out_name, &out_str, "batch.queue", final_bytes);
                items.push(BatchItemResult {
                    input_path: clean_display_path(in_path),
                    output_path: Some(out_str),
                    input_bytes: in_bytes,
                    output_bytes: final_bytes,
                    success: true,
                    error: None,
                });
            }
            Err(err) => {
                if matches!(err, AppError::Cancelled) {
                    return Err(err);
                }
                failed += 1;
                items.push(BatchItemResult {
                    input_path: clean_display_path(in_path),
                    output_path: None,
                    input_bytes: in_bytes,
                    output_bytes: 0,
                    success: false,
                    error: Some(err.to_string()),
                });
            }
        }
    }

    let first_out = items.iter().find_map(|i| i.output_path.clone());
    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Completed,
            progress: 100,
            message: format!("Lot terminé : {succeeded}/{total} réussi(s)"),
            output_path: first_out,
            error_message: None,
        },
    );

    Ok(BatchReport {
        total_files: total,
        succeeded,
        failed,
        total_input_bytes: total_in,
        total_output_bytes: total_out,
        items,
    })
}
