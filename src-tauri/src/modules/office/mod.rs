pub mod formats;
pub use formats::*;

use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::modules::image::run_ocr;
use crate::modules::pdf::convert::pdf_to_images;
use crate::modules::pdf::{load_pdf, save_pdf};
use crate::storage::TempWorkspace;
use lopdf::{dictionary, Document, Object, Stream};
use serde::Serialize;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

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
    let _ = (page_w, page_h, margin);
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
            push_wrapped_lines(&mut lines_styled, trimmed, 82, 10.5);
        }
    }

    render_styled_lines_pdf(
        &lines_styled,
        output_path,
        "Moteur natif Rust (lopdf)",
        "Document Markdown/Texte paginé A4 généré localement.",
    )
}

pub(crate) fn push_wrapped_lines(
    out: &mut Vec<(f32, String)>,
    text: &str,
    max_chars: usize,
    size: f32,
) {
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.chars().count() + word.chars().count() + 1 > max_chars && !cur.is_empty() {
            out.push((size, cur.clone()));
            cur.clear();
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push((size, cur));
    }
}

/// Converts UTF-8 text to a WinAnsi-escaped PDF literal payload (`é` -> `\351`, `€` -> `\200`, etc.).
fn encode_winansi_pdf_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for ch in text.chars() {
        let code: u8 = match ch {
            '€' => 0x80,
            '’' | '‘' => b'\'',
            '“' | '”' => b'"',
            '–' | '—' => b'-',
            '•' => 0x95,
            '\u{00A0}' => b' ',
            c if (c as u32) <= 0xFF => c as u8,
            _ => b'?',
        };
        match code {
            b'\\' => out.push_str("\\\\"),
            b'(' => out.push_str("\\("),
            b')' => out.push_str("\\)"),
            0x20..=0x7E => out.push(code as char),
            b => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out
}

pub(crate) fn render_styled_lines_pdf(
    lines_styled: &[(f32, String)],
    output_path: &Path,
    engine_used: &str,
    notes: &str,
) -> AppResult<OfficeConversionResult> {
    let page_w = 595.28f32;
    let page_h = 841.89f32;
    let margin = 48.0f32;
    let _ = (page_w, page_h, margin);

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

    for (size, text) in lines_styled {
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
            let esc = encode_winansi_pdf_literal(text);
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
        engine_used: engine_used.to_string(),
        notes: Some(notes.to_string()),
    })
}

/// Converts a `.docx` Word archive to PDF natively in Rust by extracting paragraphs from `word/document.xml`
/// when LibreOffice is absent or unnecessary.
pub fn docx_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let file = File::open(input)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| AppError::Processing(format!("archive DOCX illisible : {e}")))?;
    let mut xml = String::new();
    {
        use std::io::Read;
        let mut doc_entry = zip.by_name("word/document.xml").map_err(|_| {
            AppError::Processing("word/document.xml introuvable dans le DOCX".into())
        })?;
        doc_entry.read_to_string(&mut xml)?;
    }

    let paragraphs = extract_docx_paragraphs(&xml);
    if paragraphs.is_empty() {
        return Err(AppError::Validation(
            "aucun texte lisible trouvé dans ce DOCX (utilisez LibreOffice pour les documents uniquement graphiques)".into(),
        ));
    }

    let mut lines_styled: Vec<(f32, String)> = Vec::new();
    for para in paragraphs {
        let trimmed = para.trim();
        if trimmed.is_empty() {
            lines_styled.push((10.5, String::new()));
        } else {
            push_wrapped_lines(&mut lines_styled, trimmed, 82, 10.5);
            lines_styled.push((6.0, String::new()));
        }
    }

    render_styled_lines_pdf(
        &lines_styled,
        output_path,
        "Moteur natif Rust (OOXML → lopdf)",
        "Conversion Word DOCX → PDF sans LibreOffice (extraction texte structurée).",
    )
}

fn extract_docx_paragraphs(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in xml.split("<w:p") {
        let Some(body_start) = part.find('>') else {
            continue;
        };
        let chunk = &part[body_start + 1..];
        let end = chunk.find("</w:p>").unwrap_or(chunk.len());
        let p_xml = &chunk[..end];

        let mut text = String::new();
        let mut rest = p_xml;
        while let Some(t_idx) = rest.find("<w:t") {
            let after_t = &rest[t_idx + 4..];
            if let Some(gt) = after_t.find('>') {
                let inner = &after_t[gt + 1..];
                if let Some(close) = inner.find("</w:t>") {
                    let raw = &inner[..close];
                    text.push_str(
                        &raw.replace("&amp;", "&")
                            .replace("&lt;", "<")
                            .replace("&gt;", ">")
                            .replace("&quot;", "\"")
                            .replace("&apos;", "'"),
                    );
                    rest = &inner[close + 6..];
                    continue;
                }
            }
            break;
        }
        let cleaned = text.trim();
        if !cleaned.is_empty() {
            out.push(cleaned.to_string());
        }
    }
    out
}

/// Converts a PDF to PDF/A-2b via Ghostscript when available.
pub fn pdf_to_pdfa_gs(
    input: &Path,
    output_path: &Path,
    settings: &AppSettings,
) -> AppResult<OfficeConversionResult> {
    let gs = resolve_binary(
        settings.ghostscript_path.as_deref(),
        &["gswin64c", "gswin32c", "gs"],
    )
    .ok_or_else(|| AppError::MissingEngine {
        engine: "Ghostscript".into(),
        install_hint: "winget install ArtifexSoftware.Ghostscript  |  brew install ghostscript"
            .into(),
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

/// Converts a PDF to an editable `.docx` natively in Rust by extracting page text into OOXML.
pub fn pdf_to_docx_text_native(
    input: &Path,
    output_path: &Path,
) -> AppResult<OfficeConversionResult> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(AppError::Processing("document PDF sans page".into()));
    }

    let mut page_texts = Vec::with_capacity(pages.len());
    for page_num in pages.keys() {
        let text = doc.extract_text(&[*page_num]).unwrap_or_default();
        page_texts.push(text);
    }

    write_text_docx(output_path, &page_texts)?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (OOXML texte)".into(),
        notes: Some(
            "Extraction texte structurée par page. Pour préserver la mise en page complexe, utilisez LibreOffice ou le mode fidélité visuelle."
                .into(),
        ),
    })
}

/// Converts a PDF to a visual-fidelity `.docx` by embedding rasterized `hayro` PNG pages in OOXML.
pub fn pdf_to_docx_visual_native(
    input: &Path,
    output_path: &Path,
    settings: &AppSettings,
) -> AppResult<OfficeConversionResult> {
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "docx_vis")?;
    let cancel = CancelToken::default();
    let img_paths = pdf_to_images(input, ws.path(), "png", 144.0, "all", &cancel, |_, _| {})?;
    if img_paths.is_empty() {
        return Err(AppError::Processing("aucune page rendue".into()));
    }

    let file = File::create(output_path)?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default();

    zw.start_file("[Content_Types].xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
    )?;

    zw.start_file("_rels/.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
    )?;

    let mut rels_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
    );
    let mut body_xml = String::new();

    for (idx, img_path) in img_paths.iter().enumerate() {
        let num = idx + 1;
        let rid = format!("rIdImg{num}");
        let media_name = format!("media/page_{num}.png");
        let bytes = std::fs::read(img_path)?;
        let (px_w, px_h) = image::image_dimensions(img_path).unwrap_or((1240, 1754));
        // Fit within A4 width (~6.5 inches = 5943600 EMU) keeping aspect ratio
        let cx: u64 = 5_943_600;
        let cy: u64 = ((cx as f64) * (px_h as f64 / px_w.max(1) as f64)).round() as u64;

        zw.start_file(format!("word/{media_name}"), opts)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        zw.write_all(&bytes)?;

        rels_xml.push_str(&format!(
            "  <Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{media_name}\"/>\n"
        ));

        if idx > 0 {
            body_xml.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>\n");
        }
        body_xml.push_str(&format!(
            "<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{num}\" name=\"Page {num}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{num}\" name=\"page_{num}.png\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>\n"
        ));
    }

    rels_xml.push_str("</Relationships>");
    zw.start_file("word/_rels/document.xml.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(rels_xml.as_bytes())?;

    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\n<w:body>\n{body_xml}<w:sectPr/>\n</w:body>\n</w:document>"
    );
    zw.start_file("word/document.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(doc_xml.as_bytes())?;
    zw.finish()
        .map_err(|e| AppError::Processing(e.to_string()))?;

    let out_bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: out_bytes,
        engine_used: "Moteur natif Rust (hayro → DOCX fidélité visuelle)".into(),
        notes: Some(
            "Chaque page est rendue en image haute résolution et intégrée dans le document Word (texte non éditable)."
                .into(),
        ),
    })
}

/// Converts a scanned PDF to an editable `.docx` via `hayro` rasterization + Tesseract OCR.
pub fn pdf_to_docx_ocr(
    input: &Path,
    output_path: &Path,
    settings: &AppSettings,
) -> AppResult<OfficeConversionResult> {
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "docx_ocr")?;
    let cancel = CancelToken::default();
    let img_paths = pdf_to_images(input, ws.path(), "png", 200.0, "all", &cancel, |_, _| {})?;
    let mut page_texts = Vec::with_capacity(img_paths.len());
    for img in &img_paths {
        let text = run_ocr(Path::new(img), "fra+eng", settings)?;
        page_texts.push(text);
    }
    write_text_docx(output_path, &page_texts)?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "hayro + Tesseract OCR → DOCX".into(),
        notes: Some("Texte reconnu par OCR page par page.".into()),
    })
}

fn write_text_docx(output_path: &Path, page_texts: &[String]) -> AppResult<()> {
    let file = File::create(output_path)?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default();

    zw.start_file("[Content_Types].xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
    )?;

    zw.start_file("_rels/.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
    )?;

    let mut body = String::new();
    for (idx, page) in page_texts.iter().enumerate() {
        if idx > 0 {
            body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>\n");
        }
        for line in page.lines() {
            let esc = line
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            body.push_str(&format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{esc}</w:t></w:r></w:p>\n"
            ));
        }
    }
    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\n<w:body>\n{body}<w:sectPr/>\n</w:body>\n</w:document>"
    );
    zw.start_file("word/document.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(doc_xml.as_bytes())?;
    zw.finish()
        .map_err(|e| AppError::Processing(e.to_string()))?;
    Ok(())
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

        let docx_txt = ws.child("out_text.docx");
        let dt_res = pdf_to_docx_text_native(&md_pdf, &docx_txt).unwrap();
        assert!(dt_res.output_bytes > 100);
        let z1 = zip::ZipArchive::new(File::open(&docx_txt).unwrap()).unwrap();
        assert!(z1
            .file_names()
            .any(|n| matches!(n, Ok(ref s) if s == "word/document.xml")));

        let mut vis_settings = AppSettings::default_with_dirs(ws.path());
        vis_settings.temp_dir = ws.path().to_string_lossy().to_string();
        let docx_vis = ws.child("out_vis.docx");
        let dv_res = pdf_to_docx_visual_native(&md_pdf, &docx_vis, &vis_settings).unwrap();
        assert!(dv_res.output_bytes > 200);
        let z2 = zip::ZipArchive::new(File::open(&docx_vis).unwrap()).unwrap();
        assert!(z2
            .file_names()
            .any(|n| matches!(n, Ok(ref s) if s == "word/media/page_1.png")));

        // Roundtrip universal native conversions: XLSX, PPTX, EPUB, RTF, HTML, JSON
        let xlsx_out = ws.child("out.xlsx");
        let xr = pdf_to_xlsx_native(&md_pdf, &xlsx_out).unwrap();
        assert!(xr.output_bytes > 200);
        let x2p = ws.child("from_xlsx.pdf");
        assert!(
            spreadsheet_to_pdf_native(&xlsx_out, &x2p)
                .unwrap()
                .output_bytes
                > 0
        );

        let pptx_out = ws.child("out.pptx");
        let pr = pdf_to_pptx_native(&md_pdf, &pptx_out, &vis_settings).unwrap();
        assert!(pr.output_bytes > 500);
        let p2p = ws.child("from_pptx.pdf");
        assert!(
            presentation_to_pdf_native(&pptx_out, &p2p)
                .unwrap()
                .output_bytes
                > 0
        );

        let epub_out = ws.child("out.epub");
        assert!(pdf_to_epub_native(&md_pdf, &epub_out).unwrap().output_bytes > 200);
        let e2p = ws.child("from_epub.pdf");
        assert!(epub_to_pdf_native(&epub_out, &e2p).unwrap().output_bytes > 0);

        let rtf_out = ws.child("out.rtf");
        assert!(
            pdf_to_structured_text_native(&md_pdf, &rtf_out, "rtf")
                .unwrap()
                .output_bytes
                > 20
        );
        let r2p = ws.child("from_rtf.pdf");
        assert!(rtf_to_pdf_native(&rtf_out, &r2p).unwrap().output_bytes > 0);

        let html_in = ws.child("page.html");
        std::fs::write(
            &html_in,
            "<html><body><h1>Titre HTML</h1><p>Contenu accentué &amp; test.</p></body></html>",
        )
        .unwrap();
        let h2p = ws.child("from_html.pdf");
        assert!(html_to_pdf_native(&html_in, &h2p).unwrap().output_bytes > 0);

        let json_out = ws.child("out.json");
        assert!(
            pdf_to_structured_text_native(&md_pdf, &json_out, "json")
                .unwrap()
                .output_bytes
                > 20
        );
        let j2p = ws.child("from_json.pdf");
        assert!(json_to_pdf_native(&json_out, &j2p).unwrap().output_bytes > 0);
    }
}
