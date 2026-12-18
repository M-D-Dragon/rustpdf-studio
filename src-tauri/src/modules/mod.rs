pub mod archive;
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
    Video,
    Audio,
    Image,
    Office,
    Latex,
    Batch,
    Archive,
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
        let has_gs = resolve_binary(
            settings.ghostscript_path.as_deref(),
            &["gs", "gswin64c", "gswin32c"],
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
                        "image.ocr" if !has_tesseract => {
                            item.availability = AvailabilityState::MissingDependency;
                            item.availability_note = Some(
                                "Tesseract OCR requis (non détecté sur ce système)".into(),
                            );
                        }
                        id if id.starts_with("video.")
                            || id.starts_with("audio.")
                            || id.starts_with("media.") =>
                        {
                            if !has_ffmpeg {
                                item.availability = AvailabilityState::MissingDependency;
                                item.availability_note = Some(
                                    "FFmpeg requis (configurable dans Paramètres)".into(),
                                );
                            }
                        }
                        "office.suite" if !has_soffice => {
                            item.availability_note = Some(
                                "Mode modifiable & fidélité visuelle actifs en Rust ; LibreOffice recommandé pour DOC/XLSX/PPTX → PDF"
                                    .into(),
                            );
                        }
                        "office.pdfa" if !has_gs => {
                            item.availability = AvailabilityState::MissingDependency;
                            item.availability_note = Some(
                                "Ghostscript requis pour la normalisation PDF/A-2b".into(),
                            );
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
        // ---- VIDÉO (cartes séparées, toutes multi-vidéos parallèle + GPU) ----
        desc(DescSpec {
            id: "video.compress",
            name: "Compresser Vidéo (GPU)",
            description:
                "Réduisez le poids en H.264 ou HEVC avec carte graphique (NVENC/AMF) et 720p/1080p.",
            category: Video,
            icon: "Minimize2",
            dependencies: &["FFmpeg + GPU (NVENC/AMF/QSV)"],
            backend_commands: &["video_process", "video_process_batch", "media_gpu_info"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "video.convert",
            name: "Convertir Vidéo",
            description: "MP4, MKV, WebM, MOV — sur une ou plusieurs vidéos en parallèle.",
            category: Video,
            icon: "Clapperboard",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.trim",
            name: "Découper Vidéo",
            description: "Extrayez un extrait précis (coupe instantanée sans perte ou précise).",
            category: Video,
            icon: "Scissors",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.resize",
            name: "Redimensionner Vidéo",
            description: "Passez en 1080p, 720p, 480p ou 360p avec accélération GPU.",
            category: Video,
            icon: "Scaling",
            dependencies: &["FFmpeg + GPU"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.gif",
            name: "Vidéo vers GIF",
            description: "Créez des GIF animés nets grâce à la palette 2 passes haute qualité.",
            category: Video,
            icon: "Film",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.frames",
            name: "Extraire Frames (PNG)",
            description: "Exportez les images clés d'une ou plusieurs vidéos selon le FPS choisi.",
            category: Video,
            icon: "ImageDown",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.extract_audio",
            name: "Extraire Audio d'une Vidéo",
            description: "Récupérez proprement la bande son en MP3 depuis vos vidéos.",
            category: Video,
            icon: "AudioLines",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.edit",
            name: "Recadrer, Pivoter & Vitesse Vidéo",
            description: "Crop 9:16 / 16:9 / 1:1 / 4:3, rotation 90°/180°/270°, miroir et vitesse 0.5×–2×.",
            category: Video,
            icon: "SlidersHorizontal",
            dependencies: &["FFmpeg + GPU"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.merge",
            name: "Fusionner Vidéos",
            description: "Assemblez plusieurs vidéos en une seule (flux direct sans perte ou GPU unifié).",
            category: Video,
            icon: "Combine",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_merge"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.mute",
            name: "Supprimer Audio d'une Vidéo",
            description: "Retirez instantanément la piste audio sans ré-encoder la vidéo (-c:v copy -an).",
            category: Video,
            icon: "VolumeX",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.enhance",
            name: "Améliorer & Stabiliser Vidéo",
            description: "Désentrelacement yadif, débruitage léger et normalisation audio EBU R128.",
            category: Video,
            icon: "Sparkles",
            dependencies: &["FFmpeg + GPU"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "video.subtitles",
            name: "Extraire Sous-titres",
            description: "Extrayez les pistes de sous-titres embarquées au format SRT ou WebVTT.",
            category: Video,
            icon: "FileText",
            dependencies: &["FFmpeg"],
            backend_commands: &["video_process", "video_process_batch"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        // ---- AUDIO (cartes séparées comme Studio Audio) ----
        desc(DescSpec {
            id: "audio.convert",
            name: "Convertir Audio",
            description: "MP3, WAV, OGG, FLAC, M4A, AAC, Opus.",
            category: Audio,
            icon: "AudioLines",
            dependencies: &["FFmpeg"],
            backend_commands: &["audio_process", "media_probe"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "audio.trim",
            name: "Découper Audio",
            description: "Découpez un extrait précis (Début → Durée).",
            category: Audio,
            icon: "Scissors",
            dependencies: &["FFmpeg"],
            backend_commands: &["audio_process", "media_probe"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "audio.effects",
            name: "Effets Audio",
            description: "Volume, vitesse, réduction de bruit, clarté voix, boost basses, silences, Mono/Stéréo et inversion.",
            category: Audio,
            icon: "SlidersHorizontal",
            dependencies: &["FFmpeg"],
            backend_commands: &["audio_process", "media_probe"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "audio.merge",
            name: "Fusionner Audio",
            description: "Assemblez plusieurs fichiers audio en un seul.",
            category: Audio,
            icon: "Combine",
            dependencies: &["FFmpeg"],
            backend_commands: &["audio_process"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        // ---- PDF (cartes dédiées) ----
        desc(DescSpec {
            id: "merge.studio",
            name: "Fusion & Assemblage (1→10 + Aperçu)",
            description:
                "Organisez 1 à 10+ images, PDF, vidéos ou pistes audio par glisser-déposer (tri 1→10, rotation, noms par page, aperçu Page 1) puis fusionnez ou exportez en PDF.",
            category: Pdf,
            icon: "Combine",
            dependencies: &["lopdf + image + hayro + FFmpeg"],
            backend_commands: &["images_to_pdf", "pdf_merge", "image_collage", "video_merge", "audio_process"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.convert",
            name: "Convertisseur Universel PDF (Tout ↔ PDF)",
            description:
                "Toutes les conversions : PDF ↔ JPEG, PNG, WebP, TIFF, BMP, SVG, Word (DOCX), Excel (XLSX), PowerPoint (PPTX), HTML, EPUB, RTF, JSON, Markdown, CSV et PDF/A.",
            category: Pdf,
            icon: "ArrowLeftRight",
            dependencies: &["hayro + lopdf + OOXML (100% natif Rust)"],
            backend_commands: &[
                "pdf_to_images",
                "images_to_pdf",
                "pdf_export_text",
                "office_convert",
            ],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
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
            description: "Extrayez des plages de pages ou découpez 1 PDF par page.",
            category: Pdf,
            icon: "Scissors",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_split"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.organize",
            name: "Réorganiser, Pivoter & Rogner",
            description: "Supprimez, réordonnez, pivotez et rognez les pages sur vignettes.",
            category: Pdf,
            icon: "Layers",
            dependencies: &["lopdf (natif Rust)", "hayro"],
            backend_commands: &["pdf_organize"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.compress",
            name: "Compresser PDF",
            description: "Optimisation PdfCraft : Catmull-Rom DPI, N&B 1-bit, déduplication SHA-256, audit d'espace & purge.",
            category: Pdf,
            icon: "Minimize2",
            dependencies: &["lopdf (natif Rust)", "flate2", "image"],
            backend_commands: &["pdf_compress", "pdf_audit_space"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "pdf.to_images",
            name: "PDF vers Images & SVG",
            description: "Rendez chaque page en PNG, JPEG, WebP, TIFF, BMP ou SVG haute résolution.",
            category: Pdf,
            icon: "ImageDown",
            dependencies: &["hayro (natif Rust)", "image"],
            backend_commands: &["pdf_to_images"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.from_images",
            name: "JPEG / PNG / WebP / TIFF → PDF",
            description: "Composez un document PDF propre à partir d'images JPEG, PNG, WebP, TIFF ou BMP.",
            category: Pdf,
            icon: "FilePlus2",
            dependencies: &["lopdf (natif Rust)", "image"],
            backend_commands: &["images_to_pdf"],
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
            description: "Chiffrement AES-128 par mot de passe, permissions et déverrouillage.",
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
            name: "Censure, Audit & Assainissement",
            description: "Supprime physiquement les mots sensibles, audite les censures factices et purge les traces cachées.",
            category: Pdf,
            icon: "Eraser",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_redact", "pdf_audit_redactions"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.sign",
            name: "Signer un PDF (Manuscrite)",
            description: "Dessinez votre signature, ajoutez date et empreinte SHA-256.",
            category: Pdf,
            icon: "PenTool",
            dependencies: &["lopdf (natif Rust)", "sha2"],
            backend_commands: &["pdf_sign"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.metadata",
            name: "Métadonnées PDF",
            description: "Lisez, modifiez ou purgez définitivement Titre, Auteur, Sujet et XMP.",
            category: Pdf,
            icon: "FileText",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_inspect", "pdf_update_metadata"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.export_text",
            name: "PDF vers Texte / MD / HTML / JSON / RTF",
            description: "Extrayez le texte d'un PDF en TXT, Markdown, HTML, JSON, RTF ou CSV.",
            category: Pdf,
            icon: "FileCode2",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_export_text"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.extract_images",
            name: "Extraire Images d'un PDF",
            description: "Récupérez toutes les images embarquées dans vos pages PDF.",
            category: Pdf,
            icon: "ImageDown",
            dependencies: &["lopdf (natif Rust)"],
            backend_commands: &["pdf_extract_images"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "pdf.compare",
            name: "Comparer deux PDF",
            description: "Différences texte & visuel page par page 100% natif Rust (0 moteur externe).",
            category: Pdf,
            icon: "GitCompare",
            dependencies: &["lopdf + hayro (natif Rust)"],
            backend_commands: &["pdf_compare"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        // ---- IMAGES (cartes séparées par action) ----
        desc(DescSpec {
            id: "image.convert",
            name: "Convertir & Compresser Image",
            description: "WebP, PNG, JPEG, BMP, TIFF avec réglage fin de qualité.",
            category: Image,
            icon: "Minimize2",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_process", "image_estimate"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        desc(DescSpec {
            id: "image.resize",
            name: "Redimensionner & Pivoter Image",
            description:
                "Ajustez largeur/hauteur (Lanczos3), pivotez à 90° ou appliquez un miroir.",
            category: Image,
            icon: "Scaling",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_process"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.filters",
            name: "Filtres & Retouches Photo",
            description: "Luminosité, contraste, saturation, netteté, sépia, niveaux de gris.",
            category: Image,
            icon: "SlidersHorizontal",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_process"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.collage",
            name: "Fusion & Collage d'Images",
            description: "Assemblez vos images en grille, colonne verticale ou ligne horizontale avec tri 1→10 et aperçu.",
            category: Image,
            icon: "LayoutGrid",
            dependencies: &["image (natif Rust)"],
            backend_commands: &["image_collage", "image_thumbnails"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.remove_bg",
            name: "Détourer le fond (PNG)",
            description: "Détourage connecté BFS avec transparence douce autour du sujet.",
            category: Image,
            icon: "Eraser",
            dependencies: &["image BFS (natif Rust)"],
            backend_commands: &["image_remove_bg"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "image.ocr",
            name: "OCR Image (Tesseract)",
            description: "Extrayez automatiquement le texte contenu dans vos captures et scans.",
            category: Image,
            icon: "ScanText",
            dependencies: &["tesseract (optionnel OCR)"],
            backend_commands: &["image_ocr"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        // ---- TRAITEMENT PAR LOTS ----
        desc(DescSpec {
            id: "batch.queue",
            name: "Traitement par lots (Batch)",
            description:
                "Suite de lots complète : Vidéo (GPU/Mute/Fusion), Audio (Normalize), PDF (Compresser/Filigrane/AES/Texte), Images (WebP/Redim/Filtres/Détourage) et Office.",
            category: Batch,
            icon: "Layers",
            dependencies: &["Natif Rust prioritaire / FFmpeg GPU"],
            backend_commands: &["batch_run"],
            availability: Ready,
            availability_note: None,
            featured: true,
        }),
        // ---- OFFICE (cartes séparées) ----
        desc(DescSpec {
            id: "office.csv",
            name: "CSV ↔ PDF",
            description: "Convertissez vos tableaux CSV en PDF propre ou extrayez un PDF en CSV.",
            category: Office,
            icon: "FileSpreadsheet",
            dependencies: &["Moteur natif Rust"],
            backend_commands: &["office_convert"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "office.markdown",
            name: "Markdown / HTML / EPUB / RTF / JSON → PDF",
            description: "Transformez notes Markdown, pages HTML, livres EPUB, RTF ou JSON en PDF paginé A4.",
            category: Office,
            icon: "FileText",
            dependencies: &["Moteur natif Rust"],
            backend_commands: &["office_convert"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "office.suite",
            name: "Word, Excel, PPTX, EPUB & HTML ↔ PDF",
            description:
                "Conversion bidirectionnelle Word/Excel/PPTX/EPUB/HTML/RTF/JSON ↔ PDF en 100% natif Rust ou LibreOffice.",
            category: Office,
            icon: "FileSpreadsheet",
            dependencies: &["Natif Rust / LibreOffice optionnel"],
            backend_commands: &["office_convert", "office_get_status"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        desc(DescSpec {
            id: "office.pdfa",
            name: "PDF → PDF/A-2b (Archivage)",
            description: "Normalisez vos PDF au format d'archivage long terme PDF/A-2b.",
            category: Office,
            icon: "ShieldCheck",
            dependencies: &["Ghostscript"],
            backend_commands: &["office_convert", "office_get_status"],
            availability: Ready,
            availability_note: None,
            featured: false,
        }),
        // ---- LATEX & PROJETS ----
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
            id: "storage.zip_extract",
            name: "Décompresser ZIP (Économie SSD)",
            description:
                "Extraction progressive d’archives ZIP volumineuses avec troncature disque continue et suppression automatique finale afin de réduire l’empreinte SSD.",
            category: Archive,
            icon: "FolderArchive",
            dependencies: &["zip natif Rust (0 moteur externe)"],
            backend_commands: &["zip_inspect", "zip_extract"],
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
