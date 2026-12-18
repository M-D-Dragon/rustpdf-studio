pub mod packages;
pub mod templates;

use crate::config::{resolve_binary, AppSettings};
use crate::database::Database;
use crate::errors::{AppError, AppResult};
use crate::security::PathValidator;
use crate::storage::{AssetStore, TempWorkspace};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexEngineStatus {
    pub available: bool,
    pub preferred: Option<String>,
    pub tectonic_path: Option<String>,
    pub pdflatex_path: Option<String>,
    pub xelatex_path: Option<String>,
    pub install_hint: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexDiagnosticLine {
    pub line: Option<u32>,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexCompileResult {
    pub success: bool,
    pub engine_used: String,
    pub output_pdf_path: Option<String>,
    pub output_bytes: u64,
    pub log: String,
    pub diagnostics: Vec<LatexDiagnosticLine>,
}

pub fn detect_latex_status(settings: &AppSettings) -> LatexEngineStatus {
    let tectonic = resolve_binary(settings.tectonic_path.as_deref(), &["tectonic"]);
    let pdflatex = resolve_binary(None, &["pdflatex"]);
    let xelatex = resolve_binary(None, &["xelatex"]);

    let preferred = if tectonic.is_some() {
        Some("tectonic".to_string())
    } else if pdflatex.is_some() {
        Some("pdflatex".to_string())
    } else if xelatex.is_some() {
        Some("xelatex".to_string())
    } else {
        None
    };

    LatexEngineStatus {
        available: preferred.is_some(),
        preferred,
        tectonic_path: tectonic.map(|p| p.to_string_lossy().to_string()),
        pdflatex_path: pdflatex.map(|p| p.to_string_lossy().to_string()),
        xelatex_path: xelatex.map(|p| p.to_string_lossy().to_string()),
        install_hint: if cfg!(windows) {
            "winget install MiKTeX.MiKTeX  ou  cargo install tectonic".into()
        } else if cfg!(target_os = "macos") {
            "brew install tectonic".into()
        } else {
            "sudo apt install texlive-latex-recommended texlive-lang-french".into()
        },
    }
}

/// Compiles a LaTeX source inside an isolated temporary directory with shell-escape disabled.
pub fn compile_latex(
    source: &str,
    output_pdf_path: &Path,
    engine_choice: &str,
    project_id: Option<&str>,
    settings: &AppSettings,
    db: &Database,
    assets: &AssetStore,
) -> AppResult<LatexCompileResult> {
    if source.trim().is_empty() {
        return Err(AppError::Validation("le source LaTeX est vide".into()));
    }

    let status = detect_latex_status(settings);
    let chosen = match engine_choice {
        "tectonic" => status
            .tectonic_path
            .as_deref()
            .map(|p| ("tectonic", PathBuf::from(p))),
        "pdflatex" => status
            .pdflatex_path
            .as_deref()
            .map(|p| ("pdflatex", PathBuf::from(p))),
        "xelatex" => status
            .xelatex_path
            .as_deref()
            .map(|p| ("xelatex", PathBuf::from(p))),
        _ => {
            if let Some(ref p) = status.tectonic_path {
                Some(("tectonic", PathBuf::from(p)))
            } else if let Some(ref p) = status.pdflatex_path {
                Some(("pdflatex", PathBuf::from(p)))
            } else {
                status
                    .xelatex_path
                    .as_deref()
                    .map(|p| ("xelatex", PathBuf::from(p)))
            }
        }
    };

    let (engine_name, engine_bin) = chosen.ok_or_else(|| AppError::MissingEngine {
        engine: "Moteur LaTeX (Tectonic / MiKTeX / TeX Live)".into(),
        install_hint: status.install_hint.clone(),
    })?;

    // Isolated RAII work directory
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "latex")?;
    let tex_file = ws.child("document.tex");
    std::fs::write(&tex_file, source.as_bytes())?;

    // Copy validated project assets safely into the isolated compile directory
    // (both root and `images/` subfolder so `\includegraphics{images/fig.png}` works like Overleaf).
    if let Some(pid) = project_id {
        if let Ok(detail) = db.get_project(pid) {
            let images_dir = ws.child("images");
            for asset in detail.assets {
                if let Ok(safe_name) = PathValidator::sanitize_filename(&asset.filename) {
                    if let Ok(stored) = assets.resolve_hash(&asset.sha256) {
                        let _ = std::fs::copy(&stored, ws.child(&safe_name));
                        if is_image_filename(&safe_name) {
                            let _ = std::fs::create_dir_all(&images_dir);
                            let _ = std::fs::copy(&stored, images_dir.join(&safe_name));
                        }
                    }
                }
            }
        }
    }

    let mut combined_log = String::new();
    let compiled_pdf = ws.child("document.pdf");

    if engine_name == "tectonic" {
        let out = Command::new(&engine_bin)
            .current_dir(ws.path())
            .env("openin_any", "p")
            .arg("-X")
            .arg("compile")
            .arg("document.tex")
            .arg("--outdir")
            .arg(ws.path())
            .output()
            .map_err(|e| AppError::Processing(format!("lancement Tectonic échoué : {e}")))?;

        combined_log.push_str(&String::from_utf8_lossy(&out.stdout));
        combined_log.push_str(&String::from_utf8_lossy(&out.stderr));
    } else {
        // pdflatex / xelatex: 2 passes for TOC/references, strictly -no-shell-escape and openin_any=p
        for pass in 1..=2 {
            let out = Command::new(&engine_bin)
                .current_dir(ws.path())
                .env("openin_any", "p")
                .args([
                    "-interaction=nonstopmode",
                    "-halt-on-error",
                    "-file-line-error",
                    "-no-shell-escape",
                    "document.tex",
                ])
                .output()
                .map_err(|e| {
                    AppError::Processing(format!("lancement {engine_name} échoué : {e}"))
                })?;

            combined_log.push_str(&format!("=== Passe {pass} ===\n"));
            combined_log.push_str(&String::from_utf8_lossy(&out.stdout));
            combined_log.push_str(&String::from_utf8_lossy(&out.stderr));
            if !out.status.success() {
                break;
            }
        }
    }

    let diagnostics = parse_latex_log(&combined_log);
    if compiled_pdf.exists() {
        std::fs::copy(&compiled_pdf, output_pdf_path)?;
        let bytes = std::fs::metadata(output_pdf_path)?.len();
        Ok(LatexCompileResult {
            success: true,
            engine_used: engine_name.to_string(),
            output_pdf_path: Some(output_pdf_path.to_string_lossy().to_string()),
            output_bytes: bytes,
            log: combined_log,
            diagnostics,
        })
    } else {
        Ok(LatexCompileResult {
            success: false,
            engine_used: engine_name.to_string(),
            output_pdf_path: None,
            output_bytes: 0,
            log: combined_log,
            diagnostics,
        })
    }
}

pub fn parse_latex_log(log: &str) -> Vec<LatexDiagnosticLine> {
    let mut out = Vec::new();
    for line in log.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('!') {
            out.push(LatexDiagnosticLine {
                line: None,
                severity: "error".into(),
                message: trimmed.trim_start_matches('!').trim().to_string(),
            });
        } else if let Some(rest) = trimmed.strip_prefix("./document.tex:") {
            if let Some((num_str, msg)) = rest.split_once(':') {
                if let Ok(num) = num_str.trim().parse::<u32>() {
                    out.push(LatexDiagnosticLine {
                        line: Some(num),
                        severity: "error".into(),
                        message: msg.trim().to_string(),
                    });
                }
            }
        } else if trimmed.starts_with("LaTeX Warning:") {
            out.push(LatexDiagnosticLine {
                line: None,
                severity: "warning".into(),
                message: trimmed.to_string(),
            });
        }
    }
    out
}

fn is_image_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".bmp")
        || lower.ends_with(".tif")
        || lower.ends_with(".tiff")
        || lower.ends_with(".gif")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexProjectImageItem {
    pub filename: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
    pub include_path: String,
    pub snippet: String,
}

pub fn list_project_image_previews(
    project_id: &str,
    db: &Database,
    assets: &AssetStore,
) -> AppResult<Vec<LatexProjectImageItem>> {
    let detail = db.get_project(project_id)?;
    let mut out = Vec::new();
    for asset in detail.assets {
        if !is_image_filename(&asset.filename) {
            continue;
        }
        let Ok(stored) = assets.resolve_hash(&asset.sha256) else {
            continue;
        };
        let Ok(thumbs) =
            crate::modules::image::generate_image_thumbnails(std::slice::from_ref(&stored), 240)
        else {
            continue;
        };
        if let Some(t) = thumbs.into_iter().next() {
            let safe =
                PathValidator::sanitize_filename(&asset.filename).unwrap_or(asset.filename.clone());
            let include_path = format!("images/{safe}");
            let snippet = format!("\\includegraphics[width=0.8\\linewidth]{{{include_path}}}");
            out.push(LatexProjectImageItem {
                filename: safe,
                bytes: asset.size_bytes,
                width: t.width,
                height: t.height,
                data_url: t.data_url,
                include_path,
                snippet,
            });
        }
    }
    Ok(out)
}

pub fn export_latex_project_folder(
    project_id: &str,
    target_dir: &Path,
    source: &str,
    db: &Database,
    assets: &AssetStore,
) -> AppResult<String> {
    let detail = db.get_project(project_id)?;
    let slug: String = detail
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let folder = target_dir.join(if slug.trim_matches('_').is_empty() {
        "latex_project"
    } else {
        slug.trim_matches('_')
    });
    let images_dir = folder.join("images");
    std::fs::create_dir_all(&images_dir)?;
    std::fs::write(folder.join("main.tex"), source.as_bytes())?;
    for asset in detail.assets {
        if let Ok(safe_name) = PathValidator::sanitize_filename(&asset.filename) {
            if let Ok(stored) = assets.resolve_hash(&asset.sha256) {
                if is_image_filename(&safe_name) {
                    let _ = std::fs::copy(&stored, images_dir.join(&safe_name));
                } else {
                    let _ = std::fs::copy(&stored, folder.join(&safe_name));
                }
            }
        }
    }
    Ok(crate::storage::clean_display_path(&folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_have_all_twelve_presets_and_log_parser_extracts_errors() {
        let list = templates::builtin_templates();
        assert_eq!(list.len(), 12);

        let sample_log = "./document.tex:14: Undefined control sequence.\n! Emergency stop.\nLaTeX Warning: Reference `fig:1' undefined.\n";
        let diags = parse_latex_log(sample_log);
        assert_eq!(diags.len(), 3);
        assert_eq!(diags[0].line, Some(14));
        assert_eq!(diags[0].severity, "error");
        assert_eq!(diags[2].severity, "warning");
    }
}
