use serde::Serialize;
use thiserror::Error;

/// Structured error payload returned across the Tauri IPC boundary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: &'static str,
    pub message: String,
    pub hint: Option<String>,
    pub recoverable: bool,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Chemin invalide ou non autorisé : {0}")]
    InvalidPath(String),

    #[error("Fichier introuvable : {0}")]
    FileNotFound(String),

    #[error("Fichier trop volumineux ({actual_mb:.1} Mo > limite {max_mb} Mo)")]
    FileTooLarge { actual_mb: f64, max_mb: u64 },

    #[error("Archive ZIP invalide ou dangereuse : {0}")]
    UnsafeArchive(String),

    #[error("Dépendance ou moteur manquant : {engine}")]
    MissingEngine {
        engine: String,
        install_hint: String,
    },

    #[error("Validation échouée : {0}")]
    Validation(String),

    #[error("Opération annulée par l'utilisateur")]
    Cancelled,

    #[error("Module introuvable : {0}")]
    ModuleNotFound(String),

    #[error("Traitement échoué : {0}")]
    Processing(String),

    #[error("Erreur base de données : {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
}

impl AppError {
    pub fn to_payload(&self) -> ErrorPayload {
        match self {
            Self::InvalidPath(msg) => ErrorPayload {
                code: "INVALID_PATH",
                message: self.to_string(),
                hint: Some(format!(
                    "Vérifiez que le chemin existe et ne contient pas de séquences interdites ({msg})."
                )),
                recoverable: true,
            },
            Self::FileNotFound(_) => ErrorPayload {
                code: "FILE_NOT_FOUND",
                message: self.to_string(),
                hint: Some("Sélectionnez à nouveau le fichier source depuis votre disque.".into()),
                recoverable: true,
            },
            Self::FileTooLarge { max_mb, .. } => ErrorPayload {
                code: "FILE_TOO_LARGE",
                message: self.to_string(),
                hint: Some(format!(
                    "Vous pouvez ajuster la limite maximale ({max_mb} Mo) dans Paramètres > Performance."
                )),
                recoverable: true,
            },
            Self::UnsafeArchive(_) => ErrorPayload {
                code: "UNSAFE_ARCHIVE",
                message: self.to_string(),
                hint: Some("L'archive contient un chemin absolu, une remontée '..' ou dépasse les quotas.".into()),
                recoverable: true,
            },
            Self::MissingEngine { install_hint, .. } => ErrorPayload {
                code: "MISSING_ENGINE",
                message: self.to_string(),
                hint: Some(install_hint.clone()),
                recoverable: true,
            },
            Self::Validation(_) => ErrorPayload {
                code: "VALIDATION_ERROR",
                message: self.to_string(),
                hint: None,
                recoverable: true,
            },
            Self::Cancelled => ErrorPayload {
                code: "CANCELLED",
                message: self.to_string(),
                hint: None,
                recoverable: true,
            },
            Self::ModuleNotFound(_) => ErrorPayload {
                code: "MODULE_NOT_FOUND",
                message: self.to_string(),
                hint: None,
                recoverable: false,
            },
            Self::Processing(_) => ErrorPayload {
                code: "PROCESSING_FAILED",
                message: self.to_string(),
                hint: None,
                recoverable: true,
            },
            Self::Database(_) => ErrorPayload {
                code: "DATABASE_ERROR",
                message: self.to_string(),
                hint: Some("Vérifiez l'accès en écriture au dossier de données de l'application.".into()),
                recoverable: false,
            },
            Self::Io(_) => ErrorPayload {
                code: "IO_ERROR",
                message: self.to_string(),
                hint: Some("Vérifiez les permissions et l'espace disque disponible.".into()),
                recoverable: true,
            },
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_payload().serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
