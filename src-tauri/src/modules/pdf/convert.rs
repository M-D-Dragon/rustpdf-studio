use super::{append_page_content, ensure_helvetica_font, parse_page_spec, save_pdf};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use image::{ImageFormat, RgbaImage};
use lopdf::{dictionary, Document, Object, Stream};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const B64_TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes raw bytes into standard unpadded/padded Base64 ASCII.
pub fn encode_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TBL[((n >> 18) & 63) as usize] as char);
        out.push(B64_TBL[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_TBL[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_TBL[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Renders selected PDF pages to PNG, JPEG, WebP, TIFF, BMP, or standalone SVG files using pure-Rust `hayro`.
pub fn pdf_to_images<F>(
    input: &Path,
    output_dir: &Path,
    format: &str,
    dpi: f32,
    page_spec: &str,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<Vec<String>>
where
    F: FnMut(u8, String),
{
    let bytes = std::fs::read(input)?;
    let pdf = Pdf::new(Arc::new(bytes))
        .map_err(|_| AppError::Processing("impossible de décoder le PDF pour le rendu".into()))?;
    let total_pages = pdf.pages().len() as u32;
    if total_pages == 0 {
        return Err(AppError::Processing("document PDF sans page".into()));
    }

    let selected = parse_page_spec(page_spec, total_pages)?;
    let scale = (dpi.clamp(36.0, 300.0)) / 72.0;
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("page");

    let norm_fmt = format.trim().to_ascii_lowercase();
    let is_svg = norm_fmt == "svg";
    let (ext, img_fmt) = match norm_fmt.as_str() {
        "jpg" | "jpeg" => ("jpg", ImageFormat::Jpeg),
        "webp" => ("webp", ImageFormat::WebP),
        "tiff" | "tif" => ("tiff", ImageFormat::Tiff),
        "bmp" => ("bmp", ImageFormat::Bmp),
        "svg" => ("svg", ImageFormat::Png),
        _ => ("png", ImageFormat::Png),
    };

    let cache = RenderCache::new();
    let interp_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pix_settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };

    let mut outputs = Vec::with_capacity(selected.len());
    for (idx, page_num) in selected.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let page = &pdf.pages()[(*page_num - 1) as usize];
        let pixmap = render(
            page,
            &cache,
            &interp_settings,
            &render_settings,
            &pix_settings,
        );
        let w = pixmap.width() as u32;
        let h = pixmap.height() as u32;

        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for px in pixmap.data() {
            rgba.push(px.r);
            rgba.push(px.g);
            rgba.push(px.b);
            rgba.push(px.a);
        }

        let img_buf = RgbaImage::from_raw(w, h, rgba)
            .ok_or_else(|| AppError::Processing("tampon image invalide".into()))?;
        let out_file = output_dir.join(format!("{stem}_p{page_num:03}.{ext}"));

        if is_svg {
            let mut png_bytes = Vec::new();
            image::DynamicImage::ImageRgba8(img_buf)
                .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
                .map_err(|e| AppError::Processing(e.to_string()))?;
            let b64 = encode_base64(&png_bytes);
            let svg = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n  <image width=\"{w}\" height=\"{h}\" href=\"data:image/png;base64,{b64}\"/>\n</svg>\n"
            );
            std::fs::write(&out_file, svg.as_bytes())?;
        } else if img_fmt == ImageFormat::Jpeg
            || img_fmt == ImageFormat::Bmp
            || img_fmt == ImageFormat::Tiff
        {
            image::DynamicImage::ImageRgba8(img_buf)
                .to_rgb8()
                .save_with_format(&out_file, img_fmt)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        } else {
            img_buf
                .save_with_format(&out_file, img_fmt)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        }

        outputs.push(out_file.to_string_lossy().to_string());
        let pct = (((idx + 1) * 100) / selected.len()) as u8;
        on_progress(
            pct,
            format!("Rendu page {page_num} ({}/{})", idx + 1, selected.len()),
        );
    }

    Ok(outputs)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagePageConfig {
    pub rotate_deg: Option<u16>,
    pub label: Option<String>,
}

/// Encodes an image (JPEG, PNG, WebP, TIFF, BMP) into a `lopdf` XObject, applying rotation when requested.
fn image_bytes_to_xobject(
    path: &Path,
    raw: Vec<u8>,
    rotate_deg: u16,
) -> AppResult<(Stream, f32, f32)> {
    let mut dyn_img = image::load_from_memory(&raw)
        .map_err(|e| AppError::Processing(format!("image illisible ({}) : {e}", path.display())))?;
    let norm_rot = rotate_deg % 360;
    if norm_rot != 0 {
        dyn_img = match norm_rot {
            90 => dyn_img.rotate90(),
            180 => dyn_img.rotate180(),
            270 => dyn_img.rotate270(),
            _ => dyn_img,
        };
    }
    let img_w = dyn_img.width() as f32;
    let img_h = dyn_img.height() as f32;

    if norm_rot == 0 {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
            if let Ok(stream) = lopdf::xobject::image_from(raw) {
                return Ok((stream, img_w, img_h));
            }
        }
    }

    let mut png_buf = Vec::new();
    dyn_img
        .write_to(&mut Cursor::new(&mut png_buf), ImageFormat::Png)
        .map_err(|e| AppError::Processing(format!("réencodage PNG image échoué : {e}")))?;
    let stream = lopdf::xobject::image_from(png_buf)
        .map_err(|e| AppError::Processing(format!("conversion XObject échouée : {e}")))?;
    Ok((stream, img_w, img_h))
}

fn winansi_pdf_literal(text: &str) -> String {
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

/// Builds a multi-page PDF from ordered images (`a4`, `letter`, or `fit`), supporting rotation and per-page titles.
pub fn images_to_pdf_configured<F>(
    inputs: &[PathBuf],
    configs: &[ImagePageConfig],
    output_path: &Path,
    page_mode: &str,
    margin_pt: f32,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<(u64, u32)>
where
    F: FnMut(u8, String),
{
    if inputs.is_empty() {
        return Err(AppError::Validation("aucune image sélectionnée".into()));
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::with_capacity(inputs.len());
    let margin = margin_pt.clamp(0.0, 100.0);

    for (idx, path) in inputs.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let cfg = configs.get(idx);
        let rotate_deg = cfg.and_then(|c| c.rotate_deg).unwrap_or(0);
        let label = cfg
            .and_then(|c| c.label.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let bytes = std::fs::read(path)?;
        let (img_stream, img_w, img_h) = image_bytes_to_xobject(path, bytes, rotate_deg)?;

        let title_reserve = if label.is_some() { 26.0f32 } else { 0.0f32 };
        let (page_w, page_h) = match page_mode {
            "a4" => (595.28f32, 841.89f32),
            "letter" => (612.0f32, 792.0f32),
            _ => (img_w + margin * 2.0, img_h + margin * 2.0 + title_reserve),
        };

        let avail_w = (page_w - margin * 2.0).max(20.0);
        let avail_h = (page_h - margin * 2.0 - title_reserve).max(20.0);
        let scale = (avail_w / img_w)
            .min(avail_h / img_h)
            .min(if page_mode == "fit" { 1.0 } else { f32::MAX });
        let draw_w = img_w * scale;
        let draw_h = img_h * scale;
        let draw_x = (page_w - draw_w) * 0.5;
        let draw_y = margin + (avail_h - draw_h) * 0.5;

        let content_id = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Contents" => content_id,
        });

        doc.insert_image(page_id, img_stream, (draw_x, draw_y), (draw_w, draw_h))
            .map_err(|e| AppError::Processing(format!("insertion image PDF échouée : {e}")))?;

        if let Some(title) = label {
            ensure_helvetica_font(&mut doc, page_id, b"F1")?;
            let safe = winansi_pdf_literal(title);
            let title_x = margin.max(18.0);
            let title_y = page_h - margin.max(16.0) - 12.0;
            let op = format!(
                "BT /F1 11.5 Tf 0.14 0.16 0.22 rg {title_x:.1} {title_y:.1} Td ({safe}) Tj ET\n"
            );
            append_page_content(&mut doc, page_id, op.into_bytes())?;
        }

        kids.push(Object::Reference(page_id));
        let pct = (((idx + 1) * 90) / inputs.len()) as u8;
        on_progress(pct, format!("Image {}/{} intégrée", idx + 1, inputs.len()));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    on_progress(95, "Écriture du PDF final...".into());
    let size = save_pdf(&mut doc, output_path)?;
    Ok((size, inputs.len() as u32))
}

/// Builds a multi-page PDF from a list of image files (`a4`, `letter`, or `fit`).
pub fn images_to_pdf<F>(
    inputs: &[PathBuf],
    output_path: &Path,
    page_mode: &str,
    margin_pt: f32,
    cancel: &CancelToken,
    on_progress: F,
) -> AppResult<(u64, u32)>
where
    F: FnMut(u8, String),
{
    images_to_pdf_configured(
        inputs,
        &[],
        output_path,
        page_mode,
        margin_pt,
        cancel,
        on_progress,
    )
}

/// Renders a single PDF page to a `data:image/png;base64,...` URI in memory using `hayro`.
pub fn render_page_preview_base64(
    input: &Path,
    page_num: u32,
    dpi: f32,
) -> AppResult<(u32, String)> {
    let bytes = std::fs::read(input)?;
    let pdf = Pdf::new(Arc::new(bytes))
        .map_err(|_| AppError::Processing("impossible de décoder le PDF".into()))?;
    let total = pdf.pages().len() as u32;
    if total == 0 || page_num == 0 || page_num > total {
        return Err(AppError::Validation(format!(
            "page {page_num} invalide (1..={total})"
        )));
    }
    let scale = dpi.clamp(48.0, 200.0) / 72.0;
    let cache = RenderCache::new();
    let pixmap = render(
        &pdf.pages()[(page_num - 1) as usize],
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let w = pixmap.width() as u32;
    let h = pixmap.height() as u32;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for px in pixmap.data() {
        rgba.extend_from_slice(&[px.r, px.g, px.b, px.a]);
    }
    let img_buf = RgbaImage::from_raw(w, h, rgba)
        .ok_or_else(|| AppError::Processing("tampon image invalide".into()))?;
    let mut png_bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img_buf)
        .write_to(&mut png_bytes, ImageFormat::Png)
        .map_err(|e| AppError::Processing(e.to_string()))?;

    let b64 = crate::storage::encode_base64(&png_bytes.into_inner());
    Ok((total, format!("data:image/png;base64,{b64}")))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfComparePageDiff {
    pub page_num: u32,
    pub visual_similarity_pct: f64,
    pub text_changed: bool,
    pub left_chars: usize,
    pub right_chars: usize,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfCompareReport {
    pub left_pages: u32,
    pub right_pages: u32,
    pub identical_pages: usize,
    pub changed_pages: usize,
    pub overall_similarity_pct: f64,
    pub summary: String,
    pub pages: Vec<PdfComparePageDiff>,
}

/// Compares two PDF documents purely in Rust using `lopdf` text inspection + `hayro` pixel comparison.
pub fn compare_pdfs(left_path: &Path, right_path: &Path) -> AppResult<PdfCompareReport> {
    let left_bytes = std::fs::read(left_path)?;
    let right_bytes = std::fs::read(right_path)?;
    let left_pdf = Pdf::new(Arc::new(left_bytes))
        .map_err(|_| AppError::Processing("PDF A illisible".into()))?;
    let right_pdf = Pdf::new(Arc::new(right_bytes))
        .map_err(|_| AppError::Processing("PDF B illisible".into()))?;

    let left_doc = super::load_pdf(left_path).ok();
    let right_doc = super::load_pdf(right_path).ok();

    let left_pages = left_pdf.pages().len() as u32;
    let right_pages = right_pdf.pages().len() as u32;
    let max_pages = left_pages.max(right_pages);

    let cache_l = RenderCache::new();
    let cache_r = RenderCache::new();
    let interp = InterpreterSettings::default();
    let render_set = RenderSettings::default();
    let pix_set = PixmapSettings {
        x_scale: 1.0,
        y_scale: 1.0,
        bg_color: WHITE,
    };

    let mut page_diffs = Vec::with_capacity(max_pages as usize);
    let mut identical_pages = 0usize;
    let mut sim_sum = 0.0f64;

    for p in 1..=max_pages {
        let idx = (p - 1) as usize;
        if p > left_pages || p > right_pages {
            page_diffs.push(PdfComparePageDiff {
                page_num: p,
                visual_similarity_pct: 0.0,
                text_changed: true,
                left_chars: 0,
                right_chars: 0,
                note: if p > left_pages {
                    "Page présente uniquement dans le PDF B".into()
                } else {
                    "Page présente uniquement dans le PDF A".into()
                },
            });
            continue;
        }

        let txt_l = left_doc
            .as_ref()
            .and_then(|d| d.extract_text(&[p]).ok())
            .unwrap_or_default();
        let txt_r = right_doc
            .as_ref()
            .and_then(|d| d.extract_text(&[p]).ok())
            .unwrap_or_default();
        let text_changed = txt_l.trim() != txt_r.trim();

        let pix_l = render(
            &left_pdf.pages()[idx],
            &cache_l,
            &interp,
            &render_set,
            &pix_set,
        );
        let pix_r = render(
            &right_pdf.pages()[idx],
            &cache_r,
            &interp,
            &render_set,
            &pix_set,
        );

        let visual_sim = if pix_l.width() != pix_r.width() || pix_l.height() != pix_r.height() {
            let area_a = (pix_l.width() as f64) * (pix_l.height() as f64);
            let area_b = (pix_r.width() as f64) * (pix_r.height() as f64);
            ((area_a.min(area_b) / area_a.max(area_b).max(1.0)) * 50.0).round()
        } else {
            let dl = pix_l.data();
            let dr = pix_r.data();
            let total_px = dl.len().min(dr.len()).max(1);
            let mut matching = 0usize;
            for (a, b) in dl.iter().zip(dr.iter()) {
                let diff = (a.r as i16 - b.r as i16).abs()
                    + (a.g as i16 - b.g as i16).abs()
                    + (a.b as i16 - b.b as i16).abs();
                if diff <= 18 {
                    matching += 1;
                }
            }
            ((matching as f64 / total_px as f64) * 100.0 * 10.0).round() / 10.0
        };

        let same = !text_changed && visual_sim >= 99.8;
        if same {
            identical_pages += 1;
        }
        sim_sum += visual_sim;

        let note = if same {
            "Identique".into()
        } else if text_changed && visual_sim < 99.8 {
            "Texte et rendu visuel modifiés".into()
        } else if text_changed {
            "Contenu texte modifié".into()
        } else {
            "Différence visuelle détectée".into()
        };

        page_diffs.push(PdfComparePageDiff {
            page_num: p,
            visual_similarity_pct: visual_sim,
            text_changed,
            left_chars: txt_l.chars().count(),
            right_chars: txt_r.chars().count(),
            note,
        });
    }

    let changed_pages = (max_pages as usize).saturating_sub(identical_pages);
    let overall_similarity_pct = if max_pages > 0 {
        ((sim_sum / max_pages as f64) * 10.0).round() / 10.0
    } else {
        100.0
    };
    let summary = if changed_pages == 0 && left_pages == right_pages {
        format!("Documents identiques sur les {max_pages} page(s) (100% natif Rust).")
    } else {
        format!("{changed_pages} page(s) différente(s) sur {max_pages} · similarité moyenne {overall_similarity_pct:.1}%")
    };

    Ok(PdfCompareReport {
        left_pages,
        right_pages,
        identical_pages,
        changed_pages,
        overall_similarity_pct,
        summary,
        pages: page_diffs,
    })
}
