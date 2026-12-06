use crate::database::Database;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Cancelled,
    Failed,
}

impl JobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "running" => Self::Running,
            "completed" => Self::Completed,
            "cancelled" => Self::Cancelled,
            "failed" => Self::Failed,
            _ => Self::Pending,
        }
    }
}

pub struct JobUpdate {
    pub status: JobStatus,
    pub progress: u8,
    pub message: String,
    pub output_path: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRecord {
    pub id: String,
    pub tool_id: String,
    pub operation_name: String,
    pub status: JobStatus,
    pub progress: u8,
    pub message: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub output_path: Option<String>,
}

/// Token checked cooperatively by long-running processing loops.
#[derive(Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// Bounded asynchronous job coordinator emitting real progress events to the UI.
pub struct JobManager {
    semaphore: Arc<Semaphore>,
    active_jobs: Mutex<HashMap<String, JobRecord>>,
    cancel_tokens: Mutex<HashMap<String, CancelToken>>,
    db: Arc<Database>,
}

impl JobManager {
    pub fn new(max_concurrent_jobs: usize, db: Arc<Database>) -> Self {
        let permits = max_concurrent_jobs.clamp(1, 8);
        Self {
            semaphore: Arc::new(Semaphore::new(permits)),
            active_jobs: Mutex::new(HashMap::new()),
            cancel_tokens: Mutex::new(HashMap::new()),
            db,
        }
    }

    pub fn register_job(&self, tool_id: &str, operation_name: &str) -> (JobRecord, CancelToken) {
        let id = Uuid::new_v4().to_string();
        let record = JobRecord {
            id: id.clone(),
            tool_id: tool_id.to_string(),
            operation_name: operation_name.to_string(),
            status: JobStatus::Pending,
            progress: 0,
            message: "En attente d'un créneau d'exécution".to_string(),
            error_message: None,
            started_at: Utc::now().to_rfc3339(),
            finished_at: None,
            output_path: None,
        };
        let token = CancelToken::default();
        self.active_jobs
            .lock()
            .expect("jobs mutex poisoned")
            .insert(id.clone(), record.clone());
        self.cancel_tokens
            .lock()
            .expect("cancel mutex poisoned")
            .insert(id, token.clone());
        let _ = self.db.upsert_job(&record);
        (record, token)
    }

    pub async fn acquire_slot(&self) -> tokio::sync::OwnedSemaphorePermit {
        self.semaphore
            .clone()
            .acquire_owned()
            .await
            .expect("semaphore closed")
    }

    pub fn update_progress(&self, app: Option<&AppHandle>, job_id: &str, update: JobUpdate) {
        let updated = {
            let mut map = self.active_jobs.lock().expect("jobs mutex poisoned");
            if let Some(job) = map.get_mut(job_id) {
                job.status = update.status;
                job.progress = update.progress.min(100);
                job.message = update.message;
                if update.output_path.is_some() {
                    job.output_path = update.output_path;
                }
                if update.error_message.is_some() {
                    job.error_message = update.error_message;
                }
                if matches!(
                    update.status,
                    JobStatus::Completed | JobStatus::Cancelled | JobStatus::Failed
                ) {
                    job.finished_at = Some(Utc::now().to_rfc3339());
                }
                Some(job.clone())
            } else {
                None
            }
        };

        if let Some(record) = updated {
            let _ = self.db.upsert_job(&record);
            if matches!(
                record.status,
                JobStatus::Completed | JobStatus::Cancelled | JobStatus::Failed
            ) {
                self.cancel_tokens
                    .lock()
                    .expect("cancel mutex poisoned")
                    .remove(job_id);
            }
            if let Some(handle) = app {
                let _ = handle.emit("job://update", &record);
            }
        }
    }

    pub fn cancel_job(&self, app: Option<&AppHandle>, job_id: &str) -> bool {
        let found = {
            let tokens = self.cancel_tokens.lock().expect("cancel mutex poisoned");
            if let Some(tok) = tokens.get(job_id) {
                tok.cancel();
                true
            } else {
                false
            }
        };
        if found {
            self.update_progress(
                app,
                job_id,
                JobUpdate {
                    status: JobStatus::Cancelled,
                    progress: 0,
                    message: "Annulation demandée...".into(),
                    output_path: None,
                    error_message: None,
                },
            );
        }
        found
    }

    pub fn list_active(&self) -> Vec<JobRecord> {
        self.active_jobs
            .lock()
            .expect("jobs mutex poisoned")
            .values()
            .cloned()
            .collect()
    }

    pub fn remove_jobs(&self, ids: &[String]) -> crate::errors::AppResult<usize> {
        {
            let mut map = self.active_jobs.lock().expect("jobs mutex poisoned");
            for id in ids {
                if let Some(j) = map.get(id) {
                    if !matches!(j.status, JobStatus::Running | JobStatus::Pending) {
                        map.remove(id);
                    }
                }
            }
        }
        self.db.delete_jobs(ids)
    }

    pub fn clear_jobs(&self, scope: &str) -> crate::errors::AppResult<usize> {
        {
            let mut map = self.active_jobs.lock().expect("jobs mutex poisoned");
            match scope {
                "failed" => map.retain(|_, j| j.status != JobStatus::Failed),
                _ => map.retain(|_, j| matches!(j.status, JobStatus::Running | JobStatus::Pending)),
            }
        }
        self.db.clear_jobs(scope)
    }
}
