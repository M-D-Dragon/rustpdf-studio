use crate::errors::AppResult;
use crate::jobs::{JobStatus, JobUpdate};
use crate::modules::archive::{
    extract_zip_smart, inspect_zip_archive, ZipArchiveSummary, ZipExtractOptions, ZipExtractReport,
};
use crate::security::PathValidator;
use crate::services::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn zip_inspect(input: String) -> AppResult<ZipArchiveSummary> {
    let valid = PathValidator::validate_existing_file(&input, 0)?;
    PathValidator::check_extension(&valid, &["zip"])?;
    tokio::task::spawn_blocking(move || inspect_zip_archive(&valid))
        .await
        .map_err(|e| crate::errors::AppError::Processing(e.to_string()))?
}

#[tauri::command]
pub async fn zip_extract(
    input: String,
    output_dir: String,
    options: ZipExtractOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ZipExtractReport> {
    // Allow multi-GB ZIP archives cleanly (0 = unlimited).
    let in_path = PathValidator::validate_existing_file(&input, 0)?;
    PathValidator::check_extension(&in_path, &["zip"])?;
    let dest_dir = PathValidator::validate_existing_dir(&output_dir)?;

    let (job, token) = state
        .jobs
        .register_job("storage.zip_extract", "Décompression ZIP (Économie SSD)");
    let jobs = state.jobs.clone();
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 1,
            message: "Analyse du ZIP...".into(),
            output_path: None,
            error_message: None,
        },
    );

    let app_c = app.clone();
    let jid = job.id.clone();
    let jobs_r = jobs.clone();

    let res = tokio::task::spawn_blocking(move || {
        extract_zip_smart(&in_path, &dest_dir, &options, &token, |pct, msg| {
            jobs_r.update_progress(
                Some(&app_c),
                &jid,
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
        Ok(rep) => {
            jobs.update_progress(
                Some(&app),
                &job.id,
                JobUpdate {
                    status: JobStatus::Completed,
                    progress: 100,
                    message: format!("{} fichier(s) extrait(s)", rep.files_extracted),
                    output_path: Some(rep.output_dir.clone()),
                    error_message: None,
                },
            );
            let dir_name = PathBuf::from(&rep.output_dir)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("archive")
                .to_string();
            let _ = state.db.record_recent_file(
                &dir_name,
                &rep.output_dir,
                "storage.zip_extract",
                rep.uncompressed_bytes,
            );
            Ok(rep)
        }
        Err(err) => {
            let cancelled = matches!(err, crate::errors::AppError::Cancelled);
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
                        "Échec extraction ZIP".into()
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
