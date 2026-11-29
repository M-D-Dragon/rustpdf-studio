pub mod image;
pub mod latex;
pub mod media;
pub mod office;
pub mod pdf;
pub mod projects;

use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleCategory {
    Pdf,
    Image,
    Media,
    Office,
    Latex,
    Batch,
    Projects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Ready,
    MissingDependency,
    Planned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolModuleDescriptor {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: ModuleCategory,
    pub icon: String,
    pub dependencies: Vec<String>,
    pub backend_commands: Vec<String>,
    pub availability: AvailabilityState,
    pub availability_note: Option<String>,
    pub loaded: bool,
    pub featured: bool,
}

/// Central lazy module registry: descriptors are lightweight metadata; engines are initialized only on open.
pub struct ModuleRegistry {
    descriptors: Vec<ToolModuleDescriptor>,
    loaded_modules: Mutex<HashMap<String, bool>>,
}

impl Default for ModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self {
            descriptors: catalog_descriptors(),
            loaded_modules: Mutex::new(HashMap::new()),
        }
    }

    /// Returns all tool descriptors with real-time availability checked lazily against settings.
    pub fn list(&self, settings: &AppSettings) -> Vec<ToolModuleDescriptor> {
        let has_ffmpeg = resolve_binary(settings.ffmpeg_path.as_deref(), &["ffmpeg"]).is_some();
        let has_soffice = resolve_binary(
            settings.libreoffice_path.as_deref(),
            &["soffice", "libreoffice"],
        )
        .is_some();
        let has_latex = resolve_binary(settings.tectonic_path.as_deref(), &["tectonic"]).is_some()
            || resolve_binary(None, &["pdflatex", "xelatex"]).is_some();
        let has_tesseract =
            resolve_binary(settings.tesseract_path.as_deref(), &["tesseract"]).is_some();

        let loaded = self
            .loaded_modules
            .lock()
            .expect("module registry poisoned");

        self.descriptors
            .iter()
            .map(|d| {
                let mut item = d.clone();
                item.loaded = loaded.get(&item.id).copied().unwrap_or(false);
                if item.availability != AvailabilityState::Planned {
                    match item.id.as_str() {
                        "image.ocr" => {
                            if !has_tesseract {
                                item.availability = AvailabilityState::MissingDependency;
                                item.availability_note = Some(
                                    "Tesseract OCR requis (non détecté sur ce système)".into(),
                                );
                            }
                        }
                        id if id.starts_with("media.") => {
                            if !has_ffmpeg {
                                item.availability = AvailabilityState::MissingDependency;
                                item.availability_note = Some(
                                    "FFmpeg requis (configurable dans Paramètres)".into(),
                                );
                            }
                        }
                        "office.convert" => {
                            if !has_soffice {
                                item.availability = AvailabilityState::MissingDependency;
                                item.availability_note = Some(
                                    "LibreOffice requis pour Word/Excel/PowerPoint ↔ PDF ; CSV/MD/TXT natifs actifs"
                                        .into(),
                                );
                            }
                        }
                        "latex.studio" if !has_latex => {
                            item.availability_note = Some(
                                "Éditeur & aperçu actifs ; installez Tectonic ou MiKTeX pour compiler en PDF"
                                    .into(),
                            );
                        }
                        _ => {}
                    }
                }
                item
            })
            .collect()
    }

    pub fn load_module(&self, id: &str, settings: &AppSettings) -> AppResult<ToolModuleDescriptor> {
        let all = self.list(settings);
        let mut target = all
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| AppError::ModuleNotFound(id.to_string()))?;

        self.loaded_modules
            .lock()
            .expect("module registry poisoned")
            .insert(id.to_string(), true);
        target.loaded = true;
        Ok(target)
    }

    pub fn unload_module(&self, id: &str) -> AppResult<()> {
        let exists = self.descriptors.iter().any(|d| d.id == id);
        if !exists {
            return Err(AppError::ModuleNotFound(id.to_string()));
        }
        self.loaded_modules
            .lock()
            .expect("module registry poisoned")
            .remove(id);
        Ok(())
    }
}

struct DescSpec<'a> {
    id: &'a str,
    name: &'a str,
    description: &'a str,
    category: ModuleCategory,
    icon: &'a str,
    dependencies: &'a [&'a str],
    backend_commands: &'a [&'a str],
    availability: AvailabilityState,
    availability_note: Option<&'a str>,
    featured: bool,
}

fn desc(s: DescSpec<'_>) -> ToolModuleDescriptor {
    ToolModuleDescriptor {
        id: s.id.to_string(),
        name: s.name.to_string(),
        description: s.description.to_string(),
        category: s.category,
        icon: s.icon.to_string(),
        dependencies: s.dependencies.iter().map(|d| (*d).to_string()).collect(),
        backend_commands: s
            .backend_commands
            .iter()
            .map(|c| (*c).to_string())
            .collect(),
        availability: s.availability,
        availability_note: s.availability_note.map(str::to_string),
        loaded: false,
        featured: s.featured,
    }
}

fn catalog_descriptors() -> Vec<ToolModuleDescriptor> {
    use AvailabilityState::*;
    use ModuleCategory::*;
    vec![
        desc(DescSpec {
            id: "pdf.merge",
            name: "Fusionner PDF",
            description: "Assemblez plusieurs PDF dans l'ordre exact de votre choix.",
            category: Pdf,
            icon: "Combine",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_merge"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.split",
            name: "Diviser & Extraire",
            description: "Extrayez des plages de pages ou découpez par lots.",
            category: Pdf,
            icon: "Scissors",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_split", "pdf_extract_pages"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.organize",
            name: "Réorganiser, Pivoter & Rogner",
            description: "Supprimez, réordonnez, pivotez et rognez les pages.",
            category: Pdf,
            icon: "Layers",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_organize", "pdf_rotate", "pdf_crop"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.compress",
            name: "Compresser PDF",
            description: "Optimisez les flux et objets internes sans perte structurelle.",
            category: Pdf,
            icon: "Minimize2",
            dependencies: &["lopdf (natif Rust)", "flate2"],
            backend_commands: &["pdf_compress"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.to_images",
            name: "PDF vers Images",
            description: "Rendez chaque page en PNG, JPEG ou WebP haute résolution.",
            category: Pdf,
            icon: "ImageDown",
            dependencies: &["hayro (natif Rust)", "image"],
            backend_commands: &["pdf_to_images"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.from_images",
            name: "Images vers PDF",
            description: "Composez un document PDF propre à partir d'une série d'images.",
            category: Pdf,
            icon: "FilePlus2",
            dependencies: &["lopdf (natif Rust)", "image"],
            backend_commands: &["images_to_pdf"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.metadata",
            name: "Métadonnées, Texte & Images",
            description:
                "Lisez, modifiez, purgez les métadonnées, extrayez texte, Markdown, HTML et images.",
            category: Pdf,
            icon: "FileText",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &[
                "pdf_inspect",
                "pdf_update_metadata",
                "pdf_export_text",
                "pdf_extract_images",
            ],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.watermark",
            name: "Filigrane, Numéros & Tampons",
            description: "Ajoutez numérotation de pages, filigranes texte ou tampons image.",
            category: Pdf,
            icon: "Stamp",
            dependencies: &["lopdf (natif Rust)", "image"],
            backend_commands: &["pdf_stamp"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.security",
            name: "Protéger & Déverrouiller",
            description: "Chiffrement AES-128 par mot de passe et déverrouillage de PDF protégés.",
            category: Pdf,
            icon: "Lock",
            dependencies: &["lopdf AES-128 (natif Rust)"],
            backend_commands: &["pdf_protect", "pdf_unlock"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.redact",
            name: "Censure & Assainissement",
            description:
                "Supprime physiquement les mots sensibles des flux PDF et purge les traces cachées.",
            category: Pdf,
            icon: "Eraser",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_redact"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.sign",
            name: "Signer un PDF (Manuscrite)",
            description: "Dessinez votre signature, ajoutez date et empreinte SHA-256 sur le PDF.",
            category: Pdf,
            icon: "PenTool",
            dependencies: &["lopdf (natif Rust)", "sha2"],
            backend_commands: &["pdf_sign"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.transform",
            name: "Traitement Images",
            description: "Compression, conversion PNG/JPEG/WebP/BMP, recadrage et filtres.",
            category: Image,
            icon: "SlidersHorizontal",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_process"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "image.collage",
            name: "Collage & Grille",
            description: "Assemblez plusieurs visuels en planche contact ou grille.",
            category: Image,
            icon: "LayoutGrid",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_collage"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.ocr",
            name: "OCR & Détourage",
            description: "Extraction de texte Tesseract et détourage d'arrière-plan.",
            category: Image,
            icon: "ScanText",
            dependencies: &["Détourage natif Rust", "tesseract (optionnel OCR)"],
            backend_commands: &["image_ocr", "image_remove_bg"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "media.audio",
            name: "Studio Audio",
            description: "Conversion, découpe, fusion, normalisation et bitrate.",
            category: Media,
            icon: "AudioLines",
            dependencies: &["ffmpeg (externe)"],
            backend_commands: &["audio_process", "media_probe"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "media.video",
            name: "Studio Vidéo",
            description: "Compression, découpe, GIF haute qualité, frames et extraction audio.",
            category: Media,
            icon: "Clapperboard",
            dependencies: &["ffmpeg (externe)"],
            backend_commands: &["video_process", "media_probe"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "office.convert",
            name: "Conversions Office",
            description: "CSV → PDF / PDF → CSV natif et Word/Excel/PPT via LibreOffice.",
            category: Office,
            icon: "FileSpreadsheet",
            dependencies: &["Moteur natif Rust", "LibreOffice (optionnel)"],
            backend_commands: &["office_convert", "office_get_status"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "latex.studio",
            name: "LaTeX Studio",
            description: "Éditeur syntaxique, 12 modèles, compilation isolée Tectonic/MiKTeX.",
            category: Latex,
            icon: "FileCode2",
            dependencies: &["tectonic / pdflatex (optionnel)"],
            backend_commands: &["latex_compile", "latex_status", "latex_templates"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "batch.queue",
            name: "Traitement par lots (Batch)",
            description:
                "Traitez plusieurs PDF, images, vidéos ou pistes audio en une seule passe.",
            category: Batch,
            icon: "Layers",
            dependencies: &["Natif Rust / FFmpeg (selon mode)"],
            backend_commands: &["batch_run"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "projects.workspace",
            name: "Mes Projets",
            description: "Projets sauvegardés, versions historiques et pièces jointes.",
            category: Projects,
            icon: "FolderKanban",
            dependencies: &["SQLite WAL (intégré)"],
            backend_commands: &["project_list", "project_save", "project_restore_version"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
    ]
}
