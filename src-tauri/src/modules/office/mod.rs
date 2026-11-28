use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::modules::pdf::{load_pdf, save_pdf};
use crate::storage::TempWorkspace;
use lopdf::{dictionary, Document, Object, Stream};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficeConversionResult {
    pub output_path: String,
    pub output_bytes: u64,
    pub engine_used: String,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficeEnginesStatus {
    pub native_rust_ready: bool,
    pub libreoffice_available: bool,
    pub libreoffice_path: Option<String>,
}

pub fn office_status(settings: &AppSettings) -> OfficeEnginesStatus {
    let lo = resolve_binary(
        settings.libreoffice_path.as_deref(),
        &["soffice", "libreoffice"],
    );
    OfficeEnginesStatus {
        native_rust_ready: true,
        libreoffice_available: lo.is_some(),
        libreoffice_path: lo.map(|p| p.to_string_lossy().to_string()),
    }
}

/// Converts CSV directly to a clean paginated PDF table using native Rust `lopdf`.
pub fn csv_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let raw = std::fs::read_to_string(input)?;
    let rows: Vec<Vec<String>> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse_csv_line)
        .collect();

    if rows.is_empty() {
        return Err(AppError::Validation("le fichier CSV est vide".into()));
    }

    let col_count = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let page_w = 842.0f32; // Landscape A4 for tabular readability
    let page_h = 595.0f32;
    let margin = 36.0f32;
    let usable_w = page_w - margin * 2.0;
    let col_w = usable_w / col_count as f32;
    let row_h = 20.0f32;
    let rows_per_page = ((page_h - margin * 2.0) / row_h).floor().max(1.0) as usize;

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let res_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut kids = Vec::new();
    for chunk in rows.chunks(rows_per_page) {
        let mut ops = String::new();
        for (r_idx, row) in chunk.iter().enumerate() {
            let y_top = page_h - margin - (r_idx as f32 * row_h);
            let y_text = y_top - 14.0;
            ops.push_str(&format!(
                "0.85 0.87 0.90 RG 0.5 w {margin:.1} {:.1} m {:.1} {:.1} l S\n",
                y_top - row_h,
                page_w - margin,
                y_top - row_h
            ));
            for (c_idx, cell) in row.iter().take(col_count).enumerate() {
                let x = margin + c_idx as f32 * col_w + 4.0;
                let max_chars = ((col_w / 5.4) as usize).max(4);
                let clipped: String = cell.chars().take(max_chars).collect();
                let esc = clipped
                    .replace('\\', "\\\\")
                    .replace('(', "\\(")
                    .replace(')', "\\)");
                ops.push_str(&format!(
                    "BT /F1 9 Tf 0.1 0.1 0.12 rg {x:.1} {y_text:.1} Td ({esc}) Tj ET\n"
                ));
            }
        }
        let content_id = doc.add_object(Stream::new(dictionary! {}, ops.into_bytes()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => res_id,
            "Contents" => content_id,
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);

    let bytes = save_pdf(&mut doc, output_path)?;
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (lopdf)".into(),
        notes: Some("Tableau paginé A4 paysage généré localement sans dépendance externe.".into()),
    })
}

/// Extracts PDF text lines into a structured CSV file (native Rust).
pub fn pdf_to_csv_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    let mut csv = String::from("Page,Ligne,Contenu\n");
    for page_num in pages.keys() {
        let text = doc.extract_text(&[*page_num]).unwrap_or_default();
        for (line_idx, line) in text.lines().enumerate() {
            let clean = line.trim().replace('"', "\"\"");
            if !clean.is_empty() {
                csv.push_str(&format!("{page_num},{},\"{clean}\"\n", line_idx + 1));
            }
        }
    }
    std::fs::write(output_path, csv.as_bytes())?;
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: csv.len() as u64,
        engine_used: "Moteur natif Rust (lopdf)".into(),
        notes: Some("Extraction ligne par ligne ; les tableaux complexes peuvent nécessiter LibreOffice ou un réajustement.".into()),
    })
}

/// Converts Markdown or plain text directly to a paginated A4 PDF using native Rust `lopdf`.
pub fn markdown_to_pdf_native(
    input: &Path,
    output_path: &Path,
) -> AppResult<OfficeConversionResult> {
    let raw = std::fs::read_to_string(input)?;
    if raw.trim().is_empty() {
        return Err(AppError::Validation(
            "le document texte/Markdown est vide".into(),
        ));
    }

    let page_w = 595.28f32;
    let page_h = 841.89f32;
    let margin = 48.0f32;
    let max_chars = 82usize;

    let mut lines_styled: Vec<(f32, String)> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_end();
        if let Some(h1) = trimmed.strip_prefix("# ") {
            lines_styled.push((18.0, h1.to_string()));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            lines_styled.push((14.0, h2.to_string()));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            lines_styled.push((12.0, h3.to_string()));
        } else if trimmed.is_empty() {
            lines_styled.push((10.5, String::new()));
        } else {
            let mut cur = String::new();
            for word in trimmed.split_whitespace() {
                if cur.len() + word.len() + 1 > max_chars && !cur.is_empty() {
                    lines_styled.push((10.5, cur.clone()));
                    cur.clear();
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(word);
            }
            if !cur.is_empty() {
                lines_styled.push((10.5, cur));
            }
        }
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let res_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut kids = Vec::new();
    let mut ops = String::new();
    let mut y = page_h - margin;

    for (size, text) in &lines_styled {
        let step = size * 1.45;
        if y - step < margin {
            let content_id = doc.add_object(Stream::new(dictionary! {}, ops.into_bytes()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
                "Resources" => res_id,
                "Contents" => content_id,
            });
            kids.push(Object::Reference(page_id));
            ops = String::new();
            y = page_h - margin;
        }
        if !text.is_empty() {
            let esc = text
                .replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)");
            ops.push_str(&format!(
                "BT /F1 {size:.1} Tf 0.1 0.12 0.16 rg {margin:.1} {y:.1} Td ({esc}) Tj ET\n"
            ));
        }
        y -= step;
    }

    if !ops.is_empty() || kids.is_empty() {
        let content_id = doc.add_object(Stream::new(dictionary! {}, ops.into_bytes()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => res_id,
            "Contents" => content_id,
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);

    let bytes = save_pdf(&mut doc, output_path)?;
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (lopdf)".into(),
        notes: Some("Document Markdown/Texte paginé A4 généré localement.".into()),
    })
}

/// Converts a PDF to PDF/A-2b via Ghostscript when available.
pub fn pdf_to_pdfa_gs(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let gs = resolve_binary(None, &["gswin64c", "gswin32c", "gs"]).ok_or_else(|| {
        AppError::MissingEngine {
            engine: "Ghostscript".into(),
            install_hint: "winget install ArtifexSoftware.Ghostscript  |  brew install ghostscript"
                .into(),
        }
    })?;

    let out = Command::new(gs)
        .args([
            "-dPDFA=2",
            "-dBATCH",
            "-dNOPAUSE",
            "-sColorConversionStrategy=UseDeviceIndependentColor",
            "-sDEVICE=pdfwrite",
            "-dPDFACompatibilityPolicy=1",
        ])
        .arg(format!("-sOutputFile={}", output_path.to_string_lossy()))
        .arg(input)
        .output()
        .map_err(|e| AppError::Processing(format!("lancement Ghostscript échoué : {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::Processing(format!(
            "Ghostscript PDF/A échoué : {err}"
        )));
    }

    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Ghostscript (PDF/A-2b)".into(),
        notes: None,
    })
}

/// Converts Office documents or PDFs via LibreOffice (`soffice --headless`) in an isolated profile dir.
pub fn convert_via_libreoffice(
    input: &Path,
    output_path: &Path,
    target_format: &str,
    settings: &AppSettings,
) -> AppResult<OfficeConversionResult> {
    let soffice = resolve_binary(
        settings.libreoffice_path.as_deref(),
        &["soffice", "libreoffice"],
    )
    .ok_or_else(|| AppError::MissingEngine {
        engine: "LibreOffice (soffice)".into(),
        install_hint:
            "winget install TheDocumentFoundation.LibreOffice  |  brew install --cask libreoffice"
                .into(),
    })?;

    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "lo")?;
    let profile_dir = ws.child("profile");
    let out_dir = ws.child("out");
    std::fs::create_dir_all(&profile_dir)?;
    std::fs::create_dir_all(&out_dir)?;

    let profile_url = format!(
        "file:///{}",
        profile_dir.to_string_lossy().replace('\\', "/")
    );
    let mut cmd = Command::new(soffice);
    cmd.arg(format!("-env:UserInstallation={profile_url}"))
        .arg("--headless")
        .arg("--norestore");

    let input_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if input_ext == "pdf" && target_format == "docx" {
        cmd.arg("--infilter=writer_pdf_import");
    }

    cmd.arg("--convert-to")
        .arg(target_format)
        .arg("--outdir")
        .arg(&out_dir)
        .arg(input);

    let output = cmd
        .output()
        .map_err(|e| AppError::Processing(format!("lancement LibreOffice échoué : {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Processing(format!(
            "LibreOffice a échoué : {stderr}"
        )));
    }

    let produced = std::fs::read_dir(&out_dir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            AppError::Processing(format!(
                "LibreOffice n'a généré aucun fichier .{target_format}"
            ))
        })?;

    std::fs::copy(&produced, output_path)?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "LibreOffice Headless (soffice)".into(),
        notes: None,
    })
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let sep = if line.contains(';') && !line.contains(',') {
        ';'
    } else {
        ','
    };
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c == sep && !in_quotes => {
                cells.push(current.trim().to_string());
                current.clear();
            }
            c => current.push(c),
        }
    }
    cells.push(current.trim().to_string());
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::pdf::inspect::inspect_pdf;
    use crate::storage::TempWorkspace;

    #[test]
    fn native_csv_to_pdf_and_pdf_to_csv() {
        let base = std::env::temp_dir().join("rustpdf_office_tests");
        let ws = TempWorkspace::create(&base, "office").unwrap();
        let csv_in = ws.child("data.csv");
        std::fs::write(&csv_in, "Nom,Role,Score\nAlice,Rust,99\nBob,Tauri,95\n").unwrap();

        let pdf_out = ws.child("table.pdf");
        let res = csv_to_pdf_native(&csv_in, &pdf_out).unwrap();
        assert!(res.output_bytes > 0);
        assert_eq!(inspect_pdf(&pdf_out).unwrap().page_count, 1);

        let csv_out = ws.child("roundtrip.csv");
        let back = pdf_to_csv_native(&pdf_out, &csv_out).unwrap();
        assert!(back.output_bytes > 10);

        let md_in = ws.child("note.md");
        std::fs::write(&md_in, "# Titre\n\nParagraphe de test RustPDF Studio.\n").unwrap();
        let md_pdf = ws.child("note.pdf");
        let md_res = markdown_to_pdf_native(&md_in, &md_pdf).unwrap();
        assert!(md_res.output_bytes > 0);
        assert_eq!(inspect_pdf(&md_pdf).unwrap().page_count, 1);
    }
}
