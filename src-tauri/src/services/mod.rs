use crate::config::AppSettings;
use crate::database::Database;
use crate::jobs::JobManager;
use crate::modules::ModuleRegistry;
use crate::storage::AssetStore;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

pub struct AppState {
    pub data_dir: PathBuf,
    pub db: Arc<Database>,
    pub settings: RwLock<AppSettings>,
    pub jobs: Arc<JobManager>,
    pub registry: ModuleRegistry,
    pub assets: AssetStore,
}

impl AppState {
    pub fn new(
        data_dir: PathBuf,
        db: Arc<Database>,
        settings: AppSettings,
        assets: AssetStore,
    ) -> Self {
        let max_jobs = settings.max_concurrent_jobs;
        Self {
            data_dir,
            db: db.clone(),
            settings: RwLock::new(settings),
            jobs: Arc::new(JobManager::new(max_jobs, db)),
            registry: ModuleRegistry::new(),
            assets,
        }
    }

    pub fn current_settings(&self) -> AppSettings {
        self.settings
            .read()
            .expect("settings lock poisoned")
            .clone()
    }
}
