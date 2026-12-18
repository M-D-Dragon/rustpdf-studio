pub mod commands;
pub mod config;
pub mod database;
pub mod errors;
pub mod jobs;
pub mod modules;
pub mod security;
pub mod services;
pub mod storage;
pub mod system;
pub mod updater;

use database::Database;
use services::AppState;
use std::path::PathBuf;
use std::sync::Arc;
use storage::{cleanup_orphan_temp_dirs, AssetStore};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("rustpdf-studio"));
            std::fs::create_dir_all(&data_dir)?;

            let db = Arc::new(Database::open(&data_dir.join("rustpdf_studio.db"))?);
            let settings = db.load_settings(&data_dir)?;
            let tmp_dir = PathBuf::from(&settings.temp_dir);
            let _ = std::fs::create_dir_all(&tmp_dir);
            let _ = cleanup_orphan_temp_dirs(&tmp_dir);

            let assets = AssetStore::new(&data_dir)?;
            let state = AppState::new(data_dir, db, settings, assets);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_modules,
            commands::load_module,
            commands::unload_module,
            commands::get_dashboard_summary,
            commands::get_settings,
            commands::save_settings,
            commands::get_diagnostics,
            commands::get_diagnostics_with_updates,
            commands::auto_detect_engines,
            commands::install_external_engine,
            commands::check_app_update,
            commands::install_app_update,
            commands::get_app_install_info,
            commands::uninstall_app,
            commands::get_hardware_info,
            commands::list_jobs,
            commands::delete_history_jobs,
            commands::clear_history_jobs,
            commands::delete_recent_file,
            commands::clear_recent_files,
            commands::cancel_job,
            commands::clean_temp_dir,
            commands::reveal_in_explorer,
            commands::pdf::pdf_merge,
            commands::pdf::pdf_split,
            commands::pdf::pdf_organize,
            commands::pdf::pdf_compress,
            commands::pdf::pdf_stamp,
            commands::pdf::pdf_inspect,
            commands::pdf::pdf_update_metadata,
            commands::pdf::pdf_export_text,
            commands::pdf::pdf_extract_images,
            commands::pdf::pdf_to_images,
            commands::pdf::pdf_preview_page,
            commands::pdf::images_to_pdf,
            commands::pdf::pdf_estimate,
            commands::pdf::pdf_compare,
            commands::pdf::pdf_audit_space,
            commands::pdf::pdf_audit_redactions,
            commands::pdf::pdf_protect,
            commands::pdf::pdf_unlock,
            commands::pdf::pdf_redact,
            commands::pdf::pdf_sign,
            commands::image::image_estimate,
            commands::image::image_preview_compare,
            commands::image::image_thumbnails,
            commands::image::image_process,
            commands::image::image_collage,
            commands::image::image_remove_bg,
            commands::image::image_ocr,
            commands::projects::project_list,
            commands::projects::project_get,
            commands::projects::project_create,
            commands::projects::project_save,
            commands::projects::project_rename,
            commands::projects::project_restore_version,
            commands::projects::project_delete,
            commands::projects::project_add_asset,
            commands::projects::project_remove_asset,
            commands::projects::project_export_asset,
            commands::media::media_gpu_info,
            commands::media::media_probe,
            commands::media::video_preview_compress,
            commands::media::audio_process,
            commands::media::video_process,
            commands::media::video_process_batch,
            commands::media::video_merge,
            commands::archive::zip_inspect,
            commands::archive::zip_extract,
            commands::office::office_get_status,
            commands::office::office_estimate,
            commands::office::office_convert,
            commands::batch::batch_run,
            commands::latex::latex_status,
            commands::latex::latex_templates,
            commands::latex::latex_compile,
            commands::latex::latex_package_library,
            commands::latex::latex_install_package,
            commands::latex::latex_uninstall_package,
            commands::latex::latex_project_images,
            commands::latex::latex_export_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RustPDF Studio");
}
