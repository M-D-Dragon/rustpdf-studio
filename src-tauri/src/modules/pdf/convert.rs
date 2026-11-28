use super::{parse_page_spec, save_pdf};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use image::{ImageFormat, RgbaImage};
use lopdf::{dictionary, Document, Object, Stream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Renders selected PDF pages to PNG, JPEG, or WebP files using pure-Rust `hayro`.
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

    let (ext, img_fmt) = match format.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => ("jpg", ImageFormat::Jpeg),
        "webp" => ("webp", ImageFormat::WebP),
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

        // Unpremultiply RGBA bytes (with WHITE background, alpha is 255)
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

        if img_fmt == ImageFormat::Jpeg {
            image::DynamicImage::ImageRgba8(img_buf)
                .to_rgb8()
                .save_with_format(&out_file, ImageFormat::Jpeg)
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

/// Builds a multi-page PDF from a list of image files (`a4`, `letter`, or `fit`).
pub fn images_to_pdf<F>(
    inputs: &[PathBuf],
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

        let bytes = std::fs::read(path)?;
        let dyn_img = image::load_from_memory(&bytes).map_err(|e| {
            AppError::Processing(format!("image illisible ({}) : {e}", path.display()))
        })?;
        let img_w = dyn_img.width() as f32;
        let img_h = dyn_img.height() as f32;

        // Re-encode non-JPEG formats cleanly via image_from (supports PNG/WebP/BMP/JPEG)
        let img_stream = lopdf::xobject::image_from(bytes)
            .map_err(|e| AppError::Processing(format!("conversion XObject échouée : {e}")))?;

        let (page_w, page_h) = match page_mode {
            "a4" => (595.28f32, 841.89f32),
            "letter" => (612.0f32, 792.0f32),
            _ => (img_w + margin * 2.0, img_h + margin * 2.0),
        };

        let avail_w = (page_w - margin * 2.0).max(20.0);
        let avail_h = (page_h - margin * 2.0).max(20.0);
        let scale = (avail_w / img_w)
            .min(avail_h / img_h)
            .min(if page_mode == "fit" { 1.0 } else { f32::MAX });
        let draw_w = img_w * scale;
        let draw_h = img_h * scale;
        let draw_x = (page_w - draw_w) * 0.5;
        let draw_y = (page_h - draw_h) * 0.5;

        let content_id = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Contents" => content_id,
        });

        doc.insert_image(page_id, img_stream, (draw_x, draw_y), (draw_w, draw_h))
            .map_err(|e| AppError::Processing(format!("insertion image PDF échouée : {e}")))?;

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

    let b64 = encode_base64(&png_bytes.into_inner());
    Ok((total, format!("data:image/png;base64,{b64}")))
}

fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[b2 & 0x3f] as char);
        } else {
            out.push('=');
        }
    }
    out
}
