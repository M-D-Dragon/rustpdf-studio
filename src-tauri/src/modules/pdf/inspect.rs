use super::{get_page_box, load_pdf, parse_page_spec, save_pdf};
use crate::errors::{AppError, AppResult};
use image::{ImageBuffer, Luma, Rgb};
use lopdf::{Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfMetadata {
    pub title: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub creator: String,
    pub producer: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfInspection {
    pub file_name: String,
    pub file_size: u64,
    pub pdf_version: String,
    pub page_count: u32,
    pub page_sizes_pt: Vec<[f32; 2]>,
    pub metadata: PdfMetadata,
}

pub fn inspect_pdf(input: &Path) -> AppResult<PdfInspection> {
    let file_size = std::fs::metadata(input)?.len();
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();

    let mut page_sizes_pt = Vec::with_capacity(pages.len());
    for page_id in pages.values() {
        let b = get_page_box(&doc, *page_id);
        page_sizes_pt.push([(b[2] - b[0]).abs(), (b[3] - b[1]).abs()]);
    }

    let info_dict = doc.trailer.get(b"Info").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    });

    let read_field = |key: &[u8]| -> String {
        info_dict
            .and_then(|d| d.get(key).ok())
            .and_then(|o| o.as_str().ok())
            .map(|b| String::from_utf8_lossy(b).to_string())
            .unwrap_or_default()
    };

    Ok(PdfInspection {
        file_name: input
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("document.pdf")
            .to_string(),
        file_size,
        pdf_version: doc.version.clone(),
        page_count: pages.len() as u32,
        page_sizes_pt,
        metadata: PdfMetadata {
            title: read_field(b"Title"),
            author: read_field(b"Author"),
            subject: read_field(b"Subject"),
            keywords: read_field(b"Keywords"),
            creator: read_field(b"Creator"),
            producer: read_field(b"Producer"),
        },
    })
}

pub fn update_metadata(
    input: &Path,
    output_path: &Path,
    meta: &PdfMetadata,
    strip_all: bool,
) -> AppResult<u64> {
    let mut doc = load_pdf(input)?;
    if strip_all {
        doc.trailer.remove(b"Info");
        if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
            if let Ok(cat) = doc.get_dictionary_mut(cat_id) {
                cat.remove(b"Metadata");
            }
        }
        doc.prune_objects();
        return save_pdf(&mut doc, output_path);
    }

    let mut dict = lopdf::Dictionary::new();
    for (key, val) in [
        ("Title", &meta.title),
        ("Author", &meta.author),
        ("Subject", &meta.subject),
        ("Keywords", &meta.keywords),
        ("Creator", &meta.creator),
        ("Producer", &meta.producer),
    ] {
        if !val.trim().is_empty() {
            dict.set(key, Object::string_literal(val.trim()));
        }
    }
    let info_id = doc.add_object(dict);
    doc.trailer.set("Info", Object::Reference(info_id));
    save_pdf(&mut doc, output_path)
}

/// Extracts text from PDF pages into `.txt`, `.md`, `.html`, `.json`, `.rtf`, or `.csv`.
pub fn export_pdf_text(
    input: &Path,
    output_path: &Path,
    format: &str,
    page_spec: &str,
) -> AppResult<(u64, String)> {
    let doc = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    let selected = parse_page_spec(page_spec, total)?;

    let mut page_texts = Vec::with_capacity(selected.len());
    for p in &selected {
        let txt = doc.extract_text(&[*p]).unwrap_or_default();
        page_texts.push((*p, txt.trim().to_string()));
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document");

    let rendered = match format.to_ascii_lowercase().as_str() {
        "md" | "markdown" => {
            let mut buf = format!("# {stem}\n\n");
            for (p, txt) in &page_texts {
                buf.push_str(&format!("## Page {p}\n\n{txt}\n\n"));
            }
            buf
        }
        "html" => {
            let mut buf = format!(
                "<!doctype html>\n<html lang=\"fr\">\n<head><meta charset=\"utf-8\"><title>{}</title>\n<style>body{{font-family:system-ui,sans-serif;max-width:820px;margin:40px auto;padding:0 20px;line-height:1.6}}section{{margin-bottom:32px;padding-bottom:20px;border-bottom:1px solid #e5e7eb}}pre{{white-space:pre-wrap;font-family:inherit}}</style></head>\n<body>\n<h1>{}</h1>\n",
                html_escape(stem),
                html_escape(stem)
            );
            for (p, txt) in &page_texts {
                buf.push_str(&format!(
                    "<section><h2>Page {p}</h2><pre>{}</pre></section>\n",
                    html_escape(txt)
                ));
            }
            buf.push_str("</body>\n</html>\n");
            buf
        }
        "json" => {
            let pages_json: Vec<serde_json::Value> = page_texts
                .iter()
                .map(|(p, txt)| {
                    let lines: Vec<&str> = txt
                        .lines()
                        .map(|l| l.trim())
                        .filter(|l| !l.is_empty())
                        .collect();
                    serde_json::json!({
                        "page": p,
                        "text": txt,
                        "lines": lines,
                    })
                })
                .collect();
            let payload = serde_json::json!({
                "document": stem,
                "totalPages": total,
                "exportedPages": page_texts.len(),
                "pages": pages_json,
            });
            serde_json::to_string_pretty(&payload)
                .map_err(|e| AppError::Processing(e.to_string()))?
        }
        "rtf" => {
            let mut buf = String::from("{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Arial;}}\\fs22\n");
            for (idx, (p, txt)) in page_texts.iter().enumerate() {
                if idx > 0 {
                    buf.push_str("\\page\n");
                }
                buf.push_str(&format!("{{\\b Page {p}}}\\par\n"));
                for line in txt.lines() {
                    buf.push_str(&rtf_escape(line));
                    buf.push_str("\\par\n");
                }
            }
            buf.push('}');
            buf
        }
        "csv" => {
            let mut buf = String::from("Page,Ligne,Contenu\n");
            for (p, txt) in &page_texts {
                for (i, line) in txt.lines().enumerate() {
                    let clean = line.trim().replace('"', "\"\"");
                    if !clean.is_empty() {
                        buf.push_str(&format!("{p},{},\"{clean}\"\n", i + 1));
                    }
                }
            }
            buf
        }
        _ => {
            let mut buf = String::new();
            for (p, txt) in &page_texts {
                buf.push_str(&format!("=== Page {p} ===\n{txt}\n\n"));
            }
            buf
        }
    };

    std::fs::write(output_path, rendered.as_bytes())?;
    let preview: String = rendered.chars().take(1200).collect();
    Ok((rendered.len() as u64, preview))
}

/// Extracts embedded raster XObject images (JPEG and raw Flate/RGB/Gray streams) into `output_dir`.
pub fn extract_pdf_images(input: &Path, output_dir: &Path) -> AppResult<Vec<String>> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("pdf");

    let mut seen_ids = BTreeMap::<ObjectId, ()>::new();
    let mut saved_files = Vec::new();
    let mut counter = 0usize;

    for page_id in pages.values() {
        let Ok(images) = doc.get_page_images(*page_id) else {
            continue;
        };
        for img in images {
            if seen_ids.contains_key(&img.id) {
                continue;
            }
            seen_ids.insert(img.id, ());
            counter += 1;

            let is_jpeg = img
                .filters
                .as_ref()
                .map(|f| f.iter().any(|x| x == "DCTDecode"))
                .unwrap_or(false);

            if is_jpeg {
                let out = output_dir.join(format!("{stem}_img_{counter:03}.jpg"));
                std::fs::write(&out, img.content)?;
                saved_files.push(out.to_string_lossy().to_string());
                continue;
            }

            // Try decompressing raw pixel stream to PNG
            if let Ok(Object::Stream(stream)) = doc.get_object(img.id) {
                let cloned = stream.clone();
                let raw = match cloned.decompressed_content() {
                    Ok(bytes) => bytes,
                    Err(_) => stream.content.clone(),
                };
                let w = img.width as u32;
                let h = img.height as u32;
                if w == 0 || h == 0 {
                    continue;
                }
                let cs = img.color_space.as_deref().unwrap_or("");
                let out = output_dir.join(format!("{stem}_img_{counter:03}.png"));
                if cs.contains("RGB") && raw.len() >= (w * h * 3) as usize {
                    if let Some(buf) = ImageBuffer::<Rgb<u8>, _>::from_raw(w, h, raw) {
                        buf.save(&out)
                            .map_err(|e| AppError::Processing(e.to_string()))?;
                        saved_files.push(out.to_string_lossy().to_string());
                    }
                } else if cs.contains("Gray") && raw.len() >= (w * h) as usize {
                    if let Some(buf) = ImageBuffer::<Luma<u8>, _>::from_raw(w, h, raw) {
                        buf.save(&out)
                            .map_err(|e| AppError::Processing(e.to_string()))?;
                        saved_files.push(out.to_string_lossy().to_string());
                    }
                }
            }
        }
    }

    Ok(saved_files)
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn rtf_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\t' => out.push_str("\\tab "),
            c if c.is_ascii() => out.push(c),
            c => {
                let code = c as u32;
                if let Ok(i) = i16::try_from(code) {
                    out.push_str(&format!("\\u{i}?"));
                } else {
                    out.push('?');
                }
            }
        }
    }
    out
}
