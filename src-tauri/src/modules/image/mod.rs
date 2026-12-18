use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::modules::pdf::convert::encode_base64;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageTransformOptions {
    pub output_format: String, // png, jpg, webp, bmp, tiff
    pub quality: Option<u8>,   // 10..100 for jpeg
    pub resize_width: Option<u32>,
    pub resize_height: Option<u32>,
    pub keep_aspect: bool,
    pub crop: Option<[u32; 4]>,  // [x, y, width, height]
    pub rotate_deg: Option<u16>, // 0, 90, 180, 270
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub filter: Option<String>, // none, grayscale, invert, sepia, blur
    pub brightness: i32,        // -100..100
    pub contrast: f32,          // -100..100
    pub saturation: f32,        // -100..100
    pub sharpen: f32,           // 0..10
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageOutputInfo {
    pub output_path: String,
    pub output_bytes: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageComparePreview {
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub saved_bytes: i64,
    pub width: u32,
    pub height: u32,
    pub before_data_url: String,
    pub after_data_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEstimate {
    pub input_bytes: u64,
    pub source_width: u32,
    pub source_height: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub estimated_min_bytes: u64,
    pub estimated_max_bytes: u64,
}

pub fn estimate_image(
    input: &Path,
    format: &str,
    quality: u8,
    resize_w: Option<u32>,
    resize_h: Option<u32>,
    keep_aspect: bool,
    rotate_deg: u16,
) -> AppResult<ImageEstimate> {
    let input_bytes = std::fs::metadata(input)?.len();
    let (sw, sh) = image::image_dimensions(input)
        .map_err(|e| AppError::Processing(format!("dimensions image illisibles : {e}")))?;

    let (mut tw, mut th) = match (resize_w, resize_h) {
        (Some(w), Some(h)) if !keep_aspect => (w.max(1), h.max(1)),
        (Some(w), Some(h)) => {
            let ratio = (w as f64 / sw.max(1) as f64).min(h as f64 / sh.max(1) as f64);
            (
                ((sw as f64 * ratio).round() as u32).max(1),
                ((sh as f64 * ratio).round() as u32).max(1),
            )
        }
        (Some(w), None) => (
            w.max(1),
            ((sh as f64 * w as f64 / sw.max(1) as f64).round() as u32).max(1),
        ),
        (None, Some(h)) => (
            ((sw as f64 * h as f64 / sh.max(1) as f64).round() as u32).max(1),
            h.max(1),
        ),
        (None, None) => (sw, sh),
    };
    if rotate_deg % 180 == 90 {
        std::mem::swap(&mut tw, &mut th);
    }

    let raw_rgb = (tw as u64) * (th as u64) * 3;
    let est = match format.to_ascii_lowercase().as_str() {
        "bmp" => raw_rgb + 54,
        "jpg" | "jpeg" => {
            let qf = (quality.clamp(10, 100) as f64) / 100.0;
            ((raw_rgb as f64) * (0.04 + 0.18 * qf * qf)) as u64
        }
        "webp" => {
            let qf = (quality.clamp(10, 100) as f64) / 100.0;
            ((raw_rgb as f64) * (0.03 + 0.13 * qf * qf)) as u64
        }
        _ => (raw_rgb / 3).max(8_192),
    };

    Ok(ImageEstimate {
        input_bytes,
        source_width: sw,
        source_height: sh,
        target_width: tw,
        target_height: th,
        estimated_min_bytes: (est as f64 * 0.65) as u64,
        estimated_max_bytes: (est as f64 * 1.45) as u64,
    })
}

pub fn process_image(
    input: &Path,
    output_path: &Path,
    opts: &ImageTransformOptions,
) -> AppResult<ImageOutputInfo> {
    let mut img = image::open(input)
        .map_err(|e| AppError::Processing(format!("lecture image échouée : {e}")))?;

    if let Some([x, y, w, h]) = opts.crop {
        if w > 0 && h > 0 && x < img.width() && y < img.height() {
            let cw = w.min(img.width() - x);
            let ch = h.min(img.height() - y);
            img = img.crop_imm(x, y, cw, ch);
        }
    }

    if opts.resize_width.is_some() || opts.resize_height.is_some() {
        let orig_w = img.width();
        let orig_h = img.height();
        let (nw, nh) = match (opts.resize_width, opts.resize_height) {
            (Some(w), Some(h)) if !opts.keep_aspect => (w.max(1), h.max(1)),
            (Some(w), Some(h)) => {
                img = img.resize(w.max(1), h.max(1), FilterType::Lanczos3);
                (img.width(), img.height())
            }
            (Some(w), None) => {
                let h = ((orig_h as f64 * w as f64) / orig_w.max(1) as f64).round() as u32;
                (w.max(1), h.max(1))
            }
            (None, Some(h)) => {
                let w = ((orig_w as f64 * h as f64) / orig_h.max(1) as f64).round() as u32;
                (w.max(1), h.max(1))
            }
            (None, None) => (orig_w, orig_h),
        };
        if !opts.keep_aspect || opts.resize_width.is_none() || opts.resize_height.is_none() {
            img = img.resize_exact(nw, nh, FilterType::Lanczos3);
        }
    }

    match opts.rotate_deg.unwrap_or(0) % 360 {
        90 => img = img.rotate90(),
        180 => img = img.rotate180(),
        270 => img = img.rotate270(),
        _ => {}
    }

    if opts.flip_horizontal {
        img = img.fliph();
    }
    if opts.flip_vertical {
        img = img.flipv();
    }

    if opts.brightness != 0 {
        img = img.brighten(opts.brightness.clamp(-100, 100));
    }
    if opts.contrast.abs() > 0.01 {
        img = img.adjust_contrast(opts.contrast.clamp(-100.0, 100.0));
    }
    if opts.saturation.abs() > 0.01 {
        img = adjust_saturation(&img, opts.saturation.clamp(-100.0, 100.0));
    }

    match opts.filter.as_deref() {
        Some("grayscale") => img = DynamicImage::ImageRgba8(img.grayscale().to_rgba8()),
        Some("invert") => {
            let mut rgba = img.to_rgba8();
            image::imageops::invert(&mut rgba);
            img = DynamicImage::ImageRgba8(rgba);
        }
        Some("sepia") => img = apply_sepia(&img),
        Some("blur") => img = img.blur(2.0),
        _ => {}
    }

    if opts.sharpen > 0.05 {
        let sigma = (opts.sharpen / 3.0).clamp(0.4, 3.0);
        let threshold = 5;
        img = img.unsharpen(sigma, threshold);
    }

    save_dynamic_image(
        &img,
        output_path,
        &opts.output_format,
        opts.quality.unwrap_or(85),
    )?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(ImageOutputInfo {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        width: img.width(),
        height: img.height(),
    })
}

fn adjust_saturation(img: &DynamicImage, delta: f32) -> DynamicImage {
    let factor = (1.0 + delta / 100.0).max(0.0);
    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        px[0] = (luma + (r - luma) * factor).clamp(0.0, 255.0) as u8;
        px[1] = (luma + (g - luma) * factor).clamp(0.0, 255.0) as u8;
        px[2] = (luma + (b - luma) * factor).clamp(0.0, 255.0) as u8;
    }
    DynamicImage::ImageRgba8(rgba)
}

fn apply_sepia(img: &DynamicImage) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        px[0] = (0.393 * r + 0.769 * g + 0.189 * b).min(255.0) as u8;
        px[1] = (0.349 * r + 0.686 * g + 0.168 * b).min(255.0) as u8;
        px[2] = (0.272 * r + 0.534 * g + 0.131 * b).min(255.0) as u8;
    }
    DynamicImage::ImageRgba8(rgba)
}

pub fn save_dynamic_image(
    img: &DynamicImage,
    output_path: &Path,
    format: &str,
    quality: u8,
) -> AppResult<()> {
    let q = quality.clamp(10, 100);
    match format.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => {
            let file = File::create(output_path)?;
            let writer = BufWriter::new(file);
            let rgb = img.to_rgb8();
            let mut enc = JpegEncoder::new_with_quality(writer, q);
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| AppError::Processing(e.to_string()))?;
        }
        "webp" => {
            img.save_with_format(output_path, ImageFormat::WebP)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        }
        "bmp" => {
            img.to_rgb8()
                .save_with_format(output_path, ImageFormat::Bmp)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        }
        "tif" | "tiff" => {
            img.save_with_format(output_path, ImageFormat::Tiff)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        }
        _ => {
            img.save_with_format(output_path, ImageFormat::Png)
                .map_err(|e| AppError::Processing(e.to_string()))?;
        }
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageThumbnailInfo {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

/// Generates fast base64 PNG thumbnails + dimensions for visual multi-image ordering & previews.
pub fn generate_image_thumbnails(
    inputs: &[PathBuf],
    max_px: u32,
) -> AppResult<Vec<ImageThumbnailInfo>> {
    let side = max_px.clamp(64, 600);
    let mut out = Vec::with_capacity(inputs.len());
    for p in inputs {
        let Ok(img) = image::open(p) else {
            continue;
        };
        let orig_w = img.width();
        let orig_h = img.height();
        let thumb = img.thumbnail(side, side);
        let mut buf = Vec::new();
        let has_alpha = thumb.color().has_alpha();
        let mime = if has_alpha {
            if thumb
                .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
                .is_err()
            {
                continue;
            }
            "image/png"
        } else {
            let rgb = thumb.to_rgb8();
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 80);
            if enc.encode_image(&rgb).is_err() {
                continue;
            }
            "image/jpeg"
        };
        let data_url = format!("data:{mime};base64,{}", encode_base64(&buf));
        out.push(ImageThumbnailInfo {
            path: crate::storage::clean_display_path(p),
            width: orig_w,
            height: orig_h,
            data_url,
        });
    }
    Ok(out)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollageOptions {
    pub columns: u32,
    pub cell_width: u32,
    pub spacing_px: u32,
    pub bg_rgb: [u8; 3],
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default)]
    pub rotations: Vec<u16>,
}

/// Builds a grid, vertical, or horizontal fusion/collage image from multiple input images.
pub fn build_collage<F>(
    inputs: &[PathBuf],
    output_path: &Path,
    opts: &CollageOptions,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<ImageOutputInfo>
where
    F: FnMut(u8, String),
{
    if inputs.is_empty() {
        return Err(AppError::Validation("sélectionnez au moins 1 image".into()));
    }
    let cols = match opts.layout.as_deref() {
        Some("vertical") => 1,
        Some("horizontal") => (inputs.len() as u32).clamp(1, 24),
        _ => opts.columns.clamp(1, 10),
    };
    let cell_w = opts.cell_width.clamp(80, 1600);
    let gap = opts.spacing_px.min(120);
    let bg_rgb = opts.bg_rgb;

    let mut loaded = Vec::with_capacity(inputs.len());
    let mut max_cell_h = 80u32;
    for (idx, p) in inputs.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let mut img = image::open(p)
            .map_err(|e| AppError::Processing(format!("lecture image échouée : {e}")))?;
        let rot = opts.rotations.get(idx).copied().unwrap_or(0) % 360;
        img = match rot {
            90 => img.rotate90(),
            180 => img.rotate180(),
            270 => img.rotate270(),
            _ => img,
        };
        let scaled_h = ((img.height() as f64 * cell_w as f64) / img.width().max(1) as f64)
            .round()
            .max(1.0) as u32;
        max_cell_h = max_cell_h.max(scaled_h);
        loaded.push(img.resize_exact(cell_w, scaled_h, FilterType::Lanczos3));
        on_progress(
            (((idx + 1) * 45) / inputs.len()) as u8,
            format!("Chargement {}/{}", idx + 1, inputs.len()),
        );
    }

    let rows = (loaded.len() as u32).div_ceil(cols);
    let canvas_w = cols * cell_w + (cols + 1) * gap;
    let canvas_h = rows * max_cell_h + (rows + 1) * gap;

    let mut canvas = RgbaImage::from_pixel(
        canvas_w,
        canvas_h,
        Rgba([bg_rgb[0], bg_rgb[1], bg_rgb[2], 255]),
    );
    for (idx, tile) in loaded.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let x = gap + col * (cell_w + gap);
        let y = gap + row * (max_cell_h + gap) + (max_cell_h - tile.height()) / 2;
        image::imageops::overlay(&mut canvas, &tile.to_rgba8(), x as i64, y as i64);
        on_progress(
            45 + (((idx + 1) * 45) / loaded.len()) as u8,
            format!("Placement {}/{}", idx + 1, loaded.len()),
        );
    }

    let dyn_out = DynamicImage::ImageRgba8(canvas);
    let ext = output_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
    save_dynamic_image(&dyn_out, output_path, ext, 90)?;
    let bytes = std::fs::metadata(output_path)?.len();
    on_progress(100, "Collage terminé".into());
    Ok(ImageOutputInfo {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        width: dyn_out.width(),
        height: dyn_out.height(),
    })
}

/// Removes uniform border background using corner-sampled color distance + soft feathering (pure Rust).
pub fn remove_background_chroma(
    input: &Path,
    output_path: &Path,
    tolerance: f32,
) -> AppResult<ImageOutputInfo> {
    let img = image::open(input)
        .map_err(|e| AppError::Processing(format!("lecture image échouée : {e}")))?;
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return Err(AppError::Processing("image vide".into()));
    }

    // Sample the 4 corners to estimate the background color
    let corners = [
        rgba.get_pixel(0, 0).0,
        rgba.get_pixel(w - 1, 0).0,
        rgba.get_pixel(0, h - 1).0,
        rgba.get_pixel(w - 1, h - 1).0,
    ];
    let bg = [
        corners.iter().map(|c| c[0] as f32).sum::<f32>() / 4.0,
        corners.iter().map(|c| c[1] as f32).sum::<f32>() / 4.0,
        corners.iter().map(|c| c[2] as f32).sum::<f32>() / 4.0,
    ];

    let tol = tolerance.clamp(5.0, 200.0);
    let feather = (tol * 0.35).max(4.0);
    let max_dist = tol + feather;

    // Exterior BFS flood-fill from image borders preserves light interior highlights inside the subject.
    let len = (w as usize) * (h as usize);
    let mut visited = vec![false; len];
    let mut queue = VecDeque::with_capacity((w as usize + h as usize) * 2);

    let push_seed = |x: u32, y: u32, vis: &mut Vec<bool>, q: &mut VecDeque<(u32, u32)>| {
        let idx = (y as usize) * (w as usize) + (x as usize);
        if !vis[idx] {
            vis[idx] = true;
            q.push_back((x, y));
        }
    };

    for x in 0..w {
        push_seed(x, 0, &mut visited, &mut queue);
        push_seed(x, h - 1, &mut visited, &mut queue);
    }
    for y in 0..h {
        push_seed(0, y, &mut visited, &mut queue);
        push_seed(w - 1, y, &mut visited, &mut queue);
    }

    while let Some((x, y)) = queue.pop_front() {
        let px = rgba.get_pixel_mut(x, y);
        let dr = px[0] as f32 - bg[0];
        let dg = px[1] as f32 - bg[1];
        let db = px[2] as f32 - bg[2];
        let dist = (dr * dr + dg * dg + db * db).sqrt();
        if dist > max_dist {
            continue;
        }
        if dist <= tol {
            px[3] = 0;
        } else {
            let alpha = ((dist - tol) / feather * 255.0).clamp(0.0, 255.0) as u8;
            px[3] = px[3].min(alpha);
        }

        if x > 0 {
            push_seed(x - 1, y, &mut visited, &mut queue);
        }
        if x + 1 < w {
            push_seed(x + 1, y, &mut visited, &mut queue);
        }
        if y > 0 {
            push_seed(x, y - 1, &mut visited, &mut queue);
        }
        if y + 1 < h {
            push_seed(x, y + 1, &mut visited, &mut queue);
        }
    }

    let dyn_out = DynamicImage::ImageRgba8(rgba);
    save_dynamic_image(&dyn_out, output_path, "png", 100)?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(ImageOutputInfo {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        width: w,
        height: h,
    })
}

/// Runs Tesseract OCR lazily on an image when installed.
pub fn run_ocr(input: &Path, lang: &str, settings: &AppSettings) -> AppResult<String> {
    let bin =
        resolve_binary(settings.tesseract_path.as_deref(), &["tesseract"]).ok_or_else(|| {
            AppError::MissingEngine {
                engine: "Tesseract OCR".into(),
                install_hint: "winget install UB-Mannheim.TesseractOCR  |  brew install tesseract"
                    .into(),
            }
        })?;

    let safe_lang: String = lang
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '_')
        .collect();
    let lang_arg = if safe_lang.is_empty() {
        "fra+eng".to_string()
    } else {
        safe_lang
    };

    let output = Command::new(bin)
        .arg(input)
        .arg("stdout")
        .arg("-l")
        .arg(&lang_arg)
        .output()
        .map_err(|e| AppError::Processing(format!("lancement Tesseract échoué : {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Processing(format!("OCR échoué : {err}")));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Applies all requested image transforms to a temp output to report exact bytes + Before/After Data URLs.
pub fn preview_image_compare(
    input: &Path,
    opts: &ImageTransformOptions,
    temp_dir: &Path,
) -> AppResult<ImageComparePreview> {
    let before_bytes = std::fs::metadata(input)?.len();
    let orig_img = image::open(input)
        .map_err(|e| AppError::Processing(format!("lecture image échouée : {e}")))?;

    let ws = crate::storage::TempWorkspace::create(temp_dir, "imgprev")?;
    let clean_ext = opts
        .output_format
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let ext = if clean_ext.is_empty() {
        "webp".to_string()
    } else {
        clean_ext
    };
    let out_file = ws.child(&format!("after.{ext}"));
    let info = process_image(input, &out_file, opts)?;

    let before_thumb = orig_img.resize(760, 760, FilterType::Triangle);
    let after_img = image::open(&out_file).unwrap_or_else(|_| orig_img.clone());
    let after_thumb = after_img.resize(760, 760, FilterType::Triangle);

    let to_jpeg_url = |dimg: &DynamicImage| -> AppResult<String> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        dimg.to_rgb8()
            .write_to(&mut cursor, ImageFormat::Jpeg)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        Ok(format!(
            "data:image/jpeg;base64,{}",
            crate::storage::encode_base64(&cursor.into_inner())
        ))
    };

    let before_data_url = to_jpeg_url(&before_thumb)?;
    let after_data_url = to_jpeg_url(&after_thumb)?;

    Ok(ImageComparePreview {
        before_bytes,
        after_bytes: info.output_bytes,
        saved_bytes: (before_bytes as i64) - (info.output_bytes as i64),
        width: info.width,
        height: info.height,
        before_data_url,
        after_data_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::TempWorkspace;
    use image::RgbImage;

    #[test]
    fn image_transform_collage_and_bg_removal() {
        let base = std::env::temp_dir().join("rustpdf_img_tests");
        let ws = TempWorkspace::create(&base, "img").unwrap();

        // Create a test PNG with white border and red center
        let mut src_buf = RgbImage::from_pixel(40, 40, image::Rgb([255, 255, 255]));
        for y in 12..28 {
            for x in 12..28 {
                src_buf.put_pixel(x, y, image::Rgb([220, 40, 40]));
            }
        }
        let src_path = ws.child("sample.png");
        src_buf.save(&src_path).unwrap();

        let out_jpg = ws.child("out.jpg");
        let info = process_image(
            &src_path,
            &out_jpg,
            &ImageTransformOptions {
                output_format: "jpg".into(),
                quality: Some(85),
                resize_width: Some(20),
                resize_height: None,
                keep_aspect: true,
                crop: None,
                rotate_deg: Some(90),
                flip_horizontal: false,
                flip_vertical: false,
                filter: Some("sepia".into()),
                brightness: 5,
                contrast: 10.0,
                saturation: 0.0,
                sharpen: 1.5,
            },
        )
        .unwrap();
        assert_eq!(info.width, 20);
        assert_eq!(info.height, 20);

        let bg_out = ws.child("nobg.png");
        let bg_info = remove_background_chroma(&src_path, &bg_out, 30.0).unwrap();
        assert_eq!(bg_info.width, 40);
        let decoded = image::open(&bg_out).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0).0[3], 0);
        assert_eq!(decoded.get_pixel(20, 20).0[3], 255);

        let collage_out = ws.child("collage.png");
        let col = build_collage(
            &[src_path.clone(), out_jpg.clone()],
            &collage_out,
            &CollageOptions {
                columns: 2,
                cell_width: 60,
                spacing_px: 8,
                bg_rgb: [20, 20, 20],
                layout: None,
                rotations: vec![90, 0],
            },
            &CancelToken::default(),
            |_, _| {},
        )
        .unwrap();
        assert!(col.width > 120);

        let thumbs = generate_image_thumbnails(&[src_path, out_jpg], 120).unwrap();
        assert_eq!(thumbs.len(), 2);
        assert!(
            thumbs[0].data_url.starts_with("data:image/jpeg;base64,")
                || thumbs[0].data_url.starts_with("data:image/png;base64,")
        );
    }
}
