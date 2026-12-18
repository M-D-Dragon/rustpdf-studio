use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::image::{process_image, remove_background_chroma, ImageTransformOptions};
use crate::modules::media::{process_audio, process_video, AudioOptions, VideoOptions};
use crate::modules::office::{
    convert_via_libreoffice, csv_to_pdf_native, docx_to_pdf_native, markdown_to_pdf_native,
    office_status,
};
use crate::modules::pdf::inspect::export_pdf_text;
use crate::modules::pdf::ops::{
    compress_pdf, protect_pdf_with_permissions, stamp_pdf, StampOptions,
};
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
    #[serde(default)]
    pub rotate_deg: Option<u16>,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub tolerance: Option<f32>,
    #[serde(default)]
    pub watermark_text: Option<String>,
    #[serde(default)]
    pub page_numbers: Option<bool>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub normalize: Option<bool>,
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
        "video_compress"
        | "video_mute"
        | "video_enhance"
        | "video_extract_audio"
        | "audio_convert" => 0,
        _ => settings.max_file_size_mb,
    };

    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, max_mb)?;
        match mode.as_str() {
            "pdf_compress" | "pdf_watermark" | "pdf_protect" | "pdf_export_text" => {
                PathValidator::check_extension(&p, &["pdf"])?;
            }
            "image_convert" | "image_resize" | "image_filters" | "image_remove_bg" => {
                PathValidator::check_extension(
                    &p,
                    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
                )?;
            }
            "video_compress" | "video_mute" | "video_enhance" | "video_extract_audio" => {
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
            "office_to_pdf" => {
                PathValidator::check_extension(
                    &p,
                    &[
                        "md", "txt", "csv", "docx", "doc", "odt", "xlsx", "xls", "ods", "pptx",
                        "ppt", "odp",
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

    if mode == "pdf_protect"
        && options
            .password
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(AppError::Validation(
            "saisissez un mot de passe pour protéger les PDF en lot".into(),
        ));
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
        "pdf_compress" | "pdf_watermark" | "pdf_protect" | "office_to_pdf" => "pdf".to_string(),
        "pdf_export_text" => options
            .format
            .clone()
            .unwrap_or_else(|| "txt".into())
            .to_lowercase(),
        "image_convert" | "image_resize" | "image_filters" => options
            .format
            .clone()
            .unwrap_or_else(|| "webp".into())
            .to_lowercase(),
        "image_remove_bg" => "png".to_string(),
        "video_compress" | "video_mute" | "video_enhance" => options
            .format
            .clone()
            .unwrap_or_else(|| "mp4".into())
            .to_lowercase(),
        "video_extract_audio" | "audio_convert" => options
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
            "pdf_watermark" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let stamp_opts = StampOptions {
                    page_numbers: options.page_numbers.unwrap_or(true),
                    number_position: Some("bottom_center".into()),
                    watermark_text: options
                        .watermark_text
                        .clone()
                        .filter(|s| !s.trim().is_empty()),
                    watermark_size: Some(40.0),
                    custom_text: None,
                    custom_x: None,
                    custom_y: None,
                    image_path: None,
                    image_x: None,
                    image_y: None,
                    image_width: None,
                    image_height: None,
                };
                let tok = token.clone();
                tokio::task::spawn_blocking(move || {
                    stamp_pdf(&in_c, &out_c, &stamp_opts, &tok, |_, _| {})
                })
                .await
                .map_err(|e| AppError::Processing(e.to_string()))?
            }
            "pdf_protect" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let pwd = options.password.clone().unwrap_or_default();
                tokio::task::spawn_blocking(move || {
                    protect_pdf_with_permissions(&in_c, &out_c, &pwd, &pwd, true, true)
                })
                .await
                .map_err(|e| AppError::Processing(e.to_string()))?
            }
            "pdf_export_text" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let fmt = out_ext.clone();
                let (bytes, _) = tokio::task::spawn_blocking(move || {
                    export_pdf_text(&in_c, &out_c, &fmt, "all")
                })
                .await
                .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(bytes)
            }
            "image_convert" | "image_resize" | "image_filters" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let is_filter = mode == "image_filters";
                let img_opts = ImageTransformOptions {
                    output_format: out_ext.clone(),
                    quality: options.quality,
                    resize_width: if mode == "image_filters" {
                        None
                    } else {
                        options.max_width
                    },
                    resize_height: None,
                    keep_aspect: true,
                    crop: None,
                    rotate_deg: options.rotate_deg,
                    flip_horizontal: false,
                    flip_vertical: false,
                    filter: if is_filter {
                        options.filter.clone().or_else(|| Some("grayscale".into()))
                    } else {
                        None
                    },
                    brightness: 0,
                    contrast: if is_filter && options.filter.as_deref() == Some("contrast") {
                        18.0
                    } else {
                        0.0
                    },
                    saturation: 0.0,
                    sharpen: if is_filter && options.filter.as_deref() == Some("sharpen") {
                        1.5
                    } else {
                        0.0
                    },
                };
                let info =
                    tokio::task::spawn_blocking(move || process_image(&in_c, &out_c, &img_opts))
                        .await
                        .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(info.output_bytes)
            }
            "image_remove_bg" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let tol = options.tolerance.unwrap_or(28.0);
                let info = tokio::task::spawn_blocking(move || {
                    remove_background_chroma(&in_c, &out_c, tol)
                })
                .await
                .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(info.output_bytes)
            }
            "office_to_pdf" => {
                let in_c = in_path.clone();
                let out_c = work_out.clone();
                let sets = settings.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let ext = in_c
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    match ext.as_str() {
                        "csv" => csv_to_pdf_native(&in_c, &out_c),
                        "md" | "txt" => markdown_to_pdf_native(&in_c, &out_c),
                        "docx" if !office_status(&sets).libreoffice_available => {
                            docx_to_pdf_native(&in_c, &out_c)
                        }
                        _ => convert_via_libreoffice(&in_c, &out_c, "pdf", &sets),
                    }
                })
                .await
                .map_err(|e| AppError::Processing(e.to_string()))??;
                Ok(res.output_bytes)
            }
            "video_compress" | "video_mute" | "video_enhance" | "video_extract_audio" => {
                let vid_op = match mode.as_str() {
                    "video_mute" => "mute",
                    "video_enhance" => "enhance",
                    "video_extract_audio" => "extract_audio",
                    _ => "compress",
                };
                let vid_opts = VideoOptions {
                    operation: vid_op.into(),
                    output_format: out_ext.clone(),
                    crf: options.crf,
                    codec: options.codec.clone(),
                    hw_mode: options.hw_mode.clone(),
                    speed_preset: options.speed_preset.clone(),
                    target_height: options.target_height,
                    skip_if_larger: Some(true),
                    ..Default::default()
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
                    operation: if options.normalize.unwrap_or(false) {
                        "normalize".into()
                    } else {
                        "convert".into()
                    },
                    output_format: out_ext.clone(),
                    bitrate_kbps: options.bitrate_kbps,
                    start_sec: None,
                    duration_sec: None,
                    volume_factor: None,
                    speed_factor: None,
                    reverse: None,
                    normalize: options.normalize,
                    fade_in_sec: None,
                    fade_out_sec: None,
                    noise_reduce: None,
                    voice_clarity: None,
                    bass_boost: None,
                    trim_silence: None,
                    channels: None,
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
