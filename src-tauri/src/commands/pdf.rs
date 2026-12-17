use crate::errors::{AppError, AppResult};
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::pdf::audit::{
    audit_faux_redactions, audit_pdf_space, FauxRedactionReport, PdfSpaceAuditReport,
};
use crate::modules::pdf::convert;
use crate::modules::pdf::inspect::{
    export_pdf_text, extract_pdf_images, inspect_pdf, update_metadata, PdfInspection, PdfMetadata,
};
use crate::modules::pdf::ops::{
    compress_pdf_smart, estimate_pdf, merge_pdfs, organize_pdf, protect_pdf_with_permissions,
    redact_pdf, sign_pdf, split_pdf, stamp_pdf, unlock_pdf, CompressReport, PdfEstimate,
    RedactReport, SignOptions, StampOptions,
};
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{commit_output_replacing, TempWorkspace};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

fn resolve_pdf_target(
    in_path: &Path,
    output_path: Option<String>,
    replace_original: Option<bool>,
    temp_dir: &str,
) -> AppResult<(bool, Option<TempWorkspace>, PathBuf, PathBuf)> {
    let replace = replace_original.unwrap_or(false);
    if replace {
        let ws = TempWorkspace::create(&PathBuf::from(temp_dir), "pdf_rep")?;
        let work = ws.child("output.pdf");
        Ok((true, Some(ws), work, in_path.to_path_buf()))
    } else {
        let raw = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        let out = PathValidator::validate_output_path(raw)?;
        Ok((false, None, out.clone(), out))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfFileResult {
    pub output_path: String,
    pub output_bytes: u64,
    pub page_count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfTextExportResult {
    pub output_path: String,
    pub output_bytes: u64,
    pub preview: String,
}

fn record_output(state: &AppState, tool_id: &str, path: &str, bytes: u64) {
    let name = PathBuf::from(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("resultat")
        .to_string();
    let _ = state.db.record_recent_file(&name, path, tool_id, bytes);
}

#[tauri::command]
pub async fn pdf_merge(
    inputs: Vec<String>,
    output_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let mut validated_inputs = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, settings.max_file_size_mb)?;
        PathValidator::check_extension(&p, &["pdf"])?;
        validated_inputs.push(p);
    }
    let out = PathValidator::validate_output_path(&output_path)?;

    let (job, token) = state.jobs.register_job("pdf.merge", "Fusion PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let out_clone = out.clone();

    let res = tokio::task::spawn_blocking(move || {
        merge_pdfs(&validated_inputs, &out_clone, &token, |pct, msg| {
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
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?;

    let out_str = out.to_string_lossy().to_string();
    match res {
        Ok((bytes, page_count)) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{page_count} pages fusionnÃ©es"),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.merge", &out_str, bytes);
            Ok(PdfFileResult {
                output_path: out_str,
                output_bytes: bytes,
                page_count,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_split(
    input: String,
    output_dir: String,
    mode: String,
    page_spec: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let out_dir = PathValidator::validate_existing_dir(&output_dir)?;

    let (job, token) = state
        .jobs
        .register_job("pdf.split", "Division / Extraction PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = tokio::task::spawn_blocking(move || {
        split_pdf(&in_path, &out_dir, &mode, &page_spec, &token, |pct, msg| {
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
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?;

    match res {
        Ok(files) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{} fichier(s) gÃ©nÃ©rÃ©(s)", files.len()),
                    output_path: files.first().cloned(),
                    error_message: None,
                },
            );
            if let Some(first) = files.first() {
                let sz = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0);
                record_output(&state, "pdf.split", first, sz);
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
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pdf_organize(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    page_order: Option<Vec<u32>>,
    rotations: BTreeMap<u32, i64>,
    crop_margins_pt: Option<[f32; 4]>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;

    let (job, token) = state
        .jobs
        .register_job("pdf.organize", "Organisation / Rotation / Rognage");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let page_count_hint = page_order.as_ref().map(|v| v.len() as u32).unwrap_or(0);

    let res = tokio::task::spawn_blocking(move || {
        organize_pdf(
            &in_clone,
            &work_clone,
            page_order,
            rotations,
            crop_margins_pt,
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
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    let out_str = final_out.to_string_lossy().to_string();
    match res {
        Ok(bytes) => {
            let final_bytes = if replace {
                commit_output_replacing(&work_out, &in_path, &final_out, true)?
            } else {
                bytes
            };
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: "PDF mis Ã  jour".into(),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.organize", &out_str, final_bytes);
            Ok(PdfFileResult {
                output_path: out_str,
                output_bytes: final_bytes,
                page_count: page_count_hint,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_compress(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    level: Option<String>,
    engine: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<CompressReport> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;

    let (job, _token) = state.jobs.register_job("pdf.compress", "Compression PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let level_clean = level.unwrap_or_else(|| "recommended".into());
    let engine_clean = engine.unwrap_or_else(|| "auto".into());
    let settings_clone = settings.clone();

    let res = tokio::task::spawn_blocking(move || {
        compress_pdf_smart(
            &in_clone,
            &work_clone,
            &level_clean,
            &engine_clean,
            &settings_clone,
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
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    match res {
        Ok(mut report) => {
            if replace {
                let final_bytes = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
                report.compressed_bytes = final_bytes;
                report.output_path = final_out.to_string_lossy().to_string();
            }
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("Gain : {}%", report.saved_percent),
                    output_path: Some(report.output_path.clone()),
                    error_message: None,
                },
            );
            record_output(
                &state,
                "pdf.compress",
                &report.output_path,
                report.compressed_bytes,
            );
            Ok(report)
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_stamp(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    mut options: StampOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;

    if let Some(ref img_p) = options.image_path {
        let valid_img = PathValidator::validate_existing_file(
            &img_p.to_string_lossy(),
            settings.max_file_size_mb,
        )?;
        PathValidator::check_extension(&valid_img, &["png", "jpg", "jpeg", "webp", "bmp"])?;
        options.image_path = Some(valid_img);
    }

    let (job, token) = state
        .jobs
        .register_job("pdf.watermark", "Filigrane & NumÃ©ros de page");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();

    let res = tokio::task::spawn_blocking(move || {
        stamp_pdf(&in_clone, &work_clone, &options, &token, |pct, msg| {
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

    let out_str = final_out.to_string_lossy().to_string();
    match res {
        Ok(bytes) => {
            let final_bytes = if replace {
                commit_output_replacing(&work_out, &in_path, &final_out, true)?
            } else {
                bytes
            };
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: "Annotations appliquÃ©es".into(),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.watermark", &out_str, final_bytes);
            Ok(PdfFileResult {
                output_path: out_str,
                output_bytes: final_bytes,
                page_count: 0,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_inspect(input: String, state: State<'_, AppState>) -> AppResult<PdfInspection> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    tokio::task::spawn_blocking(move || inspect_pdf(&in_path))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn pdf_update_metadata(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    metadata: PdfMetadata,
    strip_all: bool,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let bytes = tokio::task::spawn_blocking(move || {
        update_metadata(&in_clone, &work_clone, &metadata, strip_all)
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;
    let final_bytes = if replace {
        commit_output_replacing(&work_out, &in_path, &final_out, true)?
    } else {
        bytes
    };
    let out_str = final_out.to_string_lossy().to_string();
    record_output(&state, "pdf.metadata", &out_str, final_bytes);
    Ok(PdfFileResult {
        output_path: out_str,
        output_bytes: final_bytes,
        page_count: 0,
    })
}

#[tauri::command]
pub async fn pdf_estimate(
    inputs: Vec<String>,
    tool_id: String,
    dpi: Option<f32>,
    format: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<PdfEstimate> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        validated.push(PathValidator::validate_existing_file(
            raw,
            settings.max_file_size_mb,
        )?);
    }
    tokio::task::spawn_blocking(move || {
        estimate_pdf(
            &validated,
            &tool_id,
            dpi.unwrap_or(150.0),
            format.as_deref().unwrap_or("png"),
        )
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pdf_protect(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    user_password: String,
    owner_password: String,
    allow_print: Option<bool>,
    allow_copy: Option<bool>,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let can_print = allow_print.unwrap_or(true);
    let can_copy = allow_copy.unwrap_or(true);
    let bytes = tokio::task::spawn_blocking(move || {
        protect_pdf_with_permissions(
            &in_clone,
            &work_clone,
            &user_password,
            &owner_password,
            can_print,
            can_copy,
        )
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;
    let final_bytes = if replace {
        commit_output_replacing(&work_out, &in_path, &final_out, true)?
    } else {
        bytes
    };
    let out_str = final_out.to_string_lossy().to_string();
    record_output(&state, "pdf.security", &out_str, final_bytes);
    Ok(PdfFileResult {
        output_path: out_str,
        output_bytes: final_bytes,
        page_count: 0,
    })
}

#[tauri::command]
pub async fn pdf_unlock(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    password: String,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let bytes = tokio::task::spawn_blocking(move || unlock_pdf(&in_clone, &work_clone, &password))
        .await
        .map_err(|e| AppError::Processing(e.to_string()))??;
    let final_bytes = if replace {
        commit_output_replacing(&work_out, &in_path, &final_out, true)?
    } else {
        bytes
    };
    let out_str = final_out.to_string_lossy().to_string();
    record_output(&state, "pdf.security", &out_str, final_bytes);
    Ok(PdfFileResult {
        output_path: out_str,
        output_bytes: final_bytes,
        page_count: 0,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pdf_redact(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    terms: Vec<String>,
    replacement_label: String,
    scrub_hidden: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<RedactReport> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;

    let (job, token) = state
        .jobs
        .register_job("pdf.redact", "Censure & Assainissement PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();

    let res = tokio::task::spawn_blocking(move || {
        redact_pdf(
            &in_clone,
            &work_clone,
            &terms,
            &replacement_label,
            scrub_hidden,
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
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    match res {
        Ok(mut report) => {
            if replace {
                let bytes = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
                report.output_bytes = bytes;
            }
            let out_str = final_out.to_string_lossy().to_string();
            report.output_path = out_str.clone();
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!(
                        "{} terme(s) censurÃ©(s), {} objet(s) cachÃ©s purgÃ©s",
                        report.terms_redacted, report.hidden_items_removed
                    ),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.redact", &out_str, report.output_bytes);
            Ok(report)
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_sign(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    options: SignOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (replace, _ws, work_out, final_out) =
        resolve_pdf_target(&in_path, output_path, replace_original, &settings.temp_dir)?;

    let (job, token) = state
        .jobs
        .register_job("pdf.sign", "Signature visuelle PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let in_clone = in_path.clone();
    let work_clone = work_out.clone();

    let res = tokio::task::spawn_blocking(move || {
        sign_pdf(&in_clone, &work_clone, &options, &token, |pct, msg| {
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
        Ok(bytes) => {
            let final_bytes = if replace {
                commit_output_replacing(&work_out, &in_path, &final_out, true)?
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
                    message: "PDF signÃ© avec empreinte SHA-256".into(),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.sign", &out_str, final_bytes);
            Ok(PdfFileResult {
                output_path: out_str,
                output_bytes: final_bytes,
                page_count: 0,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_export_text(
    input: String,
    output_path: String,
    format: String,
    page_spec: String,
    state: State<'_, AppState>,
) -> AppResult<PdfTextExportResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let out = PathValidator::validate_output_path(&output_path)?;
    let out_clone = out.clone();
    let (bytes, preview) = tokio::task::spawn_blocking(move || {
        export_pdf_text(&in_path, &out_clone, &format, &page_spec)
    })
    .await
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))??;
    let out_str = out.to_string_lossy().to_string();
    record_output(&state, "pdf.metadata", &out_str, bytes);
    Ok(PdfTextExportResult {
        output_path: out_str,
        output_bytes: bytes,
        preview,
    })
}

#[tauri::command]
pub async fn pdf_extract_images(
    input: String,
    output_dir: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let out_dir = PathValidator::validate_existing_dir(&output_dir)?;
    let files = tokio::task::spawn_blocking(move || extract_pdf_images(&in_path, &out_dir))
        .await
        .map_err(|e| crate::errors::AppError::Processing(e.to_string()))??;
    if let Some(first) = files.first() {
        let sz = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0);
        record_output(&state, "pdf.metadata", first, sz);
    }
    Ok(files)
}

#[tauri::command]
pub async fn pdf_to_images(
    input: String,
    output_dir: String,
    format: String,
    dpi: f32,
    page_spec: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<String>> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let out_dir = PathValidator::validate_existing_dir(&output_dir)?;

    let (job, token) = state
        .jobs
        .register_job("pdf.to_images", "Rendu PDF â†’ Images");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();

    let res = tokio::task::spawn_blocking(move || {
        convert::pdf_to_images(
            &in_path,
            &out_dir,
            &format,
            dpi,
            &page_spec,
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
    })
    .await
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?;

    match res {
        Ok(files) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{} image(s) rendue(s)", files.len()),
                    output_path: files.first().cloned(),
                    error_message: None,
                },
            );
            if let Some(first) = files.first() {
                let sz = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0);
                record_output(&state, "pdf.to_images", first, sz);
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
                    message: "Ã‰chec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPreviewPage {
    pub total_pages: u32,
    pub data_url: String,
}

#[tauri::command]
pub async fn pdf_preview_page(
    input: String,
    page_num: u32,
    dpi: Option<f32>,
    state: State<'_, AppState>,
) -> AppResult<PdfPreviewPage> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    let (total_pages, data_url) = tokio::task::spawn_blocking(move || {
        convert::render_page_preview_base64(&in_path, page_num, dpi.unwrap_or(110.0))
    })
    .await
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))??;
    Ok(PdfPreviewPage {
        total_pages,
        data_url,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn images_to_pdf(
    inputs: Vec<String>,
    output_path: Option<String>,
    replace_original: Option<bool>,
    page_mode: String,
    margin_pt: f32,
    item_configs: Option<Vec<convert::ImagePageConfig>>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PdfFileResult> {
    let settings = state.current_settings();
    let mut validated = Vec::with_capacity(inputs.len());
    for raw in &inputs {
        let p = PathValidator::validate_existing_file(raw, settings.max_file_size_mb)?;
        PathValidator::check_extension(&p, &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"])?;
        validated.push(p);
    }
    if validated.is_empty() {
        return Err(crate::errors::AppError::Validation(
            "aucune image sélectionnée".into(),
        ));
    }

    let replace = replace_original.unwrap_or(false) && validated.len() == 1;
    let first_in = validated[0].clone();
    let final_out = if replace {
        crate::storage::sibling_output_path(&first_in, "pdf")?
    } else {
        let raw = output_path.as_deref().ok_or_else(|| {
            crate::errors::AppError::Validation("chemin de sortie manquant".into())
        })?;
        PathValidator::validate_output_path(raw)?
    };
    let ws = crate::storage::TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "img2pdf")?;
    let work_out = if replace {
        ws.child("output.pdf")
    } else {
        final_out.clone()
    };

    let (job, token) = state.jobs.register_job("pdf.from_images", "Images -> PDF");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    let app_clone = app.clone();
    let job_id = job.id.clone();
    let jobs_ref = jobs.clone();
    let out_clone = work_out.clone();
    let cfgs = item_configs.unwrap_or_default();

    let res = tokio::task::spawn_blocking(move || {
        convert::images_to_pdf_configured(
            &validated,
            &cfgs,
            &out_clone,
            &page_mode,
            margin_pt,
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
    })
    .await
    .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?;

    let out_str = crate::storage::clean_display_path(&final_out);
    match res {
        Ok((bytes, page_count)) => {
            let final_bytes = if replace {
                commit_output_replacing(&work_out, &first_in, &final_out, true)?
            } else {
                bytes
            };
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{page_count} page(s) creee(s)"),
                    output_path: Some(out_str.clone()),
                    error_message: None,
                },
            );
            record_output(&state, "pdf.from_images", &out_str, final_bytes);
            Ok(PdfFileResult {
                output_path: out_str,
                output_bytes: final_bytes,
                page_count,
            })
        }
        Err(err) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Failed,
                    progress: 0,
                    message: "Echec".into(),
                    output_path: None,
                    error_message: Some(err.to_string()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn pdf_compare(
    left_input: String,
    right_input: String,
    state: State<'_, AppState>,
) -> AppResult<convert::PdfCompareReport> {
    let settings = state.current_settings();
    let left = PathValidator::validate_existing_file(&left_input, settings.max_file_size_mb)?;
    let right = PathValidator::validate_existing_file(&right_input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&left, &["pdf"])?;
    PathValidator::check_extension(&right, &["pdf"])?;

    tokio::task::spawn_blocking(move || convert::compare_pdfs(&left, &right))
        .await
        .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn pdf_audit_space(
    input: String,
    state: State<'_, AppState>,
) -> AppResult<PdfSpaceAuditReport> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    tokio::task::spawn_blocking(move || audit_pdf_space(&in_path))
        .await
        .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn pdf_audit_redactions(
    input: String,
    state: State<'_, AppState>,
) -> AppResult<FauxRedactionReport> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(&in_path, &["pdf"])?;
    tokio::task::spawn_blocking(move || audit_faux_redactions(&in_path))
        .await
        .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?
}
