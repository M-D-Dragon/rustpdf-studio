use rustpdf_studio_lib::config::AppSettings;
use rustpdf_studio_lib::database::Database;
use rustpdf_studio_lib::jobs::{JobManager, JobStatus, JobUpdate};
use rustpdf_studio_lib::modules::ModuleRegistry;
use rustpdf_studio_lib::storage::TempWorkspace;
use std::sync::Arc;

#[test]
fn module_registry_loads_and_unloads_lazily() {
    let base = std::env::temp_dir().join("rustpdf_int_registry");
    let ws = TempWorkspace::create(&base, "reg").unwrap();
    let settings = AppSettings::default_with_dirs(ws.path());
    let registry = ModuleRegistry::new();

    let list = registry.list(&settings);
    assert!(list.len() >= 15);
    assert!(list.iter().all(|m| !m.loaded));

    let loaded = registry.load_module("pdf.merge", &settings).unwrap();
    assert!(loaded.loaded);

    let after = registry.list(&settings);
    assert!(after.iter().find(|m| m.id == "pdf.merge").unwrap().loaded);

    registry.unload_module("pdf.merge").unwrap();
    let after_unload = registry.list(&settings);
    assert!(
        !after_unload
            .iter()
            .find(|m| m.id == "pdf.merge")
            .unwrap()
            .loaded
    );
}

#[tokio::test]
async fn job_manager_enforces_bounded_slots_and_cancellation() {
    let db = Arc::new(Database::open_in_memory().unwrap());
    let manager = JobManager::new(1, db.clone());

    let (job, token) = manager.register_job("pdf.merge", "Fusion test");
    assert_eq!(job.status, JobStatus::Pending);

    let permit = manager.acquire_slot().await;
    manager.update_progress(
        None,
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 50,
            message: "En cours".into(),
            output_path: None,
            error_message: None,
        },
    );

    assert!(manager.cancel_job(None, &job.id));
    assert!(token.is_cancelled());
    drop(permit);

    let stored = db.list_jobs(10).unwrap();
    assert_eq!(stored[0].status, JobStatus::Cancelled);
}
