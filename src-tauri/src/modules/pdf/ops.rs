use super::{
    append_page_content, ensure_helvetica_font, get_page_box, load_pdf, parse_page_spec,
    parse_unique_pages, save_pdf, save_pdf_modern,
};
use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::storage::TempWorkspace;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::imageops::FilterType;
use image::{DynamicImage, GrayImage, ImageFormat, RgbImage};
use lopdf::content::Content;
use lopdf::encryption::crypt_filters::Aes128CryptFilter;
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
use lopdf::{dictionary, Document, Object, ObjectId, StringFormat};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressReport {
    pub output_path: String,
    pub original_bytes: u64,
    pub compressed_bytes: u64,
    pub saved_percent: f64,
    pub pruned_objects: usize,
    pub optimized_images: usize,
    pub deduped_objects: usize,
    pub monochrome_converted: usize,
    pub engine_used: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StampOptions {
    pub page_numbers: bool,
    pub number_position: Option<String>,
    pub watermark_text: Option<String>,
    pub watermark_size: Option<f32>,
    pub custom_text: Option<String>,
    pub custom_x: Option<f32>,
    pub custom_y: Option<f32>,
    pub image_path: Option<PathBuf>,
    pub image_x: Option<f32>,
    pub image_y: Option<f32>,
    pub image_width: Option<f32>,
    pub image_height: Option<f32>,
}

/// Merges multiple PDF files into `output_path` in the exact input order.
pub fn merge_pdfs<F>(
    inputs: &[PathBuf],
    output_path: &Path,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<(u64, u32)>
where
    F: FnMut(u8, String),
{
    if inputs.len() < 2 {
        return Err(AppError::Validation(
            "sélectionnez au moins 2 fichiers PDF à fusionner".into(),
        ));
    }

    let mut documents = Vec::with_capacity(inputs.len());
    for (idx, path) in inputs.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        on_progress(
            ((idx * 40) / inputs.len()) as u8,
            format!("Lecture du fichier {}/{}", idx + 1, inputs.len()),
        );
        documents.push(load_pdf(path)?);
    }

    let mut max_id = 1u32;
    let mut merged_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut merged_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let total_docs = documents.len();

    for (idx, mut doc) in documents.into_iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        for page_id in page_ids {
            if let Ok(obj) = doc.get_object(page_id).cloned() {
                merged_pages.insert(page_id, obj);
            }
        }
        for (id, obj) in doc.objects {
            merged_objects.entry(id).or_insert(obj);
        }

        let pct = 40 + (((idx + 1) * 45) / total_docs) as u8;
        on_progress(
            pct,
            format!("Assemblage du document {}/{}", idx + 1, total_docs),
        );
    }

    let mut out = Document::with_version("1.5");
    out.objects = merged_objects;
    out.max_id = max_id;

    let pages_id = out.new_object_id();
    let mut kids = Vec::with_capacity(merged_pages.len());

    for (page_id, mut page_obj) in merged_pages {
        if let Ok(dict) = page_obj.as_dict_mut() {
            dict.set("Parent", pages_id);
        }
        out.objects.insert(page_id, page_obj);
        kids.push(Object::Reference(page_id));
    }

    let total_pages = kids.len() as u32;
    out.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );

    let catalog_id = out.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    out.trailer.set("Root", catalog_id);
    out.renumber_objects();

    on_progress(92, "Écriture du PDF fusionné...".into());
    let size = save_pdf(&mut out, output_path)?;
    Ok((size, total_pages))
}

/// Splits a PDF into per-page files or extracts a page specification into one PDF.
pub fn split_pdf<F>(
    input: &Path,
    output_dir: &Path,
    mode: &str,
    page_spec: &str,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<Vec<String>>
where
    F: FnMut(u8, String),
{
    let doc = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err(AppError::Processing(
            "le document PDF ne contient aucune page".into(),
        ));
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");

    if mode == "extract_single" {
        let keep = parse_unique_pages(page_spec, total)?;
        let delete_list: Vec<u32> = (1..=total).filter(|p| !keep.contains(p)).collect();
        let mut copy = doc;
        if !delete_list.is_empty() {
            copy.delete_pages(&delete_list);
            copy.prune_objects();
        }
        let out_file = output_dir.join(format!("{stem}_extrait.pdf"));
        on_progress(85, "Écriture du PDF extrait...".into());
        save_pdf(&mut copy, &out_file)?;
        return Ok(vec![out_file.to_string_lossy().to_string()]);
    }

    // Default: split each selected page into its own PDF file
    let selected = parse_page_spec(page_spec, total)?;
    let mut outputs = Vec::with_capacity(selected.len());
    for (idx, page_num) in selected.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let delete_list: Vec<u32> = (1..=total).filter(|p| p != page_num).collect();
        let mut copy = doc.clone();
        if !delete_list.is_empty() {
            copy.delete_pages(&delete_list);
            copy.prune_objects();
        }
        let out_file = output_dir.join(format!("{stem}_page_{page_num:03}.pdf"));
        save_pdf(&mut copy, &out_file)?;
        outputs.push(out_file.to_string_lossy().to_string());
        let pct = (((idx + 1) * 100) / selected.len()) as u8;
        on_progress(
            pct,
            format!("Page {page_num} exportée ({}/{})", idx + 1, selected.len()),
        );
    }
    Ok(outputs)
}

/// Reorders/deletes pages, rotates pages, and crops page boxes.
pub fn organize_pdf<F>(
    input: &Path,
    output_path: &Path,
    page_order: Option<Vec<u32>>,
    rotations: BTreeMap<u32, i64>,
    crop_margins_pt: Option<[f32; 4]>, // [top, right, bottom, left]
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<u64>
where
    F: FnMut(u8, String),
{
    let mut doc = load_pdf(input)?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    if total == 0 {
        return Err(AppError::Processing("PDF vide".into()));
    }

    let order = page_order.unwrap_or_else(|| (1..=total).collect());
    if order.is_empty() {
        return Err(AppError::Validation(
            "aucune page restante après suppression".into(),
        ));
    }
    for &p in &order {
        if p == 0 || p > total {
            return Err(AppError::Validation(format!(
                "page {p} invalide (1..={total})"
            )));
        }
    }

    // Apply rotations & crop on the target pages before rebuilding Kids order
    for (idx, &p) in order.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        if let Some(&page_id) = pages.get(&p) {
            if let Some(&delta) = rotations.get(&p) {
                let current_rot = doc
                    .get_dictionary(page_id)
                    .ok()
                    .and_then(|d| d.get(b"Rotate").ok())
                    .and_then(|r| r.as_i64().ok())
                    .unwrap_or(0);
                let next_rot = (current_rot + delta).rem_euclid(360);
                if let Ok(dict) = doc.get_dictionary_mut(page_id) {
                    dict.set("Rotate", next_rot);
                }
            }

            if let Some([top, right, bottom, left]) = crop_margins_pt {
                if top > 0.0 || right > 0.0 || bottom > 0.0 || left > 0.0 {
                    let b = get_page_box(&doc, page_id);
                    let nx0 = b[0] + left;
                    let ny0 = b[1] + bottom;
                    let nx1 = (b[2] - right).max(nx0 + 20.0);
                    let ny1 = (b[3] - top).max(ny0 + 20.0);
                    if let Ok(dict) = doc.get_dictionary_mut(page_id) {
                        let rect = vec![
                            Object::Real(nx0),
                            Object::Real(ny0),
                            Object::Real(nx1),
                            Object::Real(ny1),
                        ];
                        dict.set("CropBox", rect.clone());
                        dict.set("MediaBox", rect);
                    }
                }
            }
        }
        on_progress(
            (((idx + 1) * 70) / order.len()) as u8,
            format!("Mise à jour page {p}"),
        );
    }

    // Rebuild page tree in exact requested order (supports reordering and deletion)
    let catalog_id = doc
        .trailer
        .get(b"Root")
        .and_then(|o| o.as_reference())
        .map_err(|e| AppError::Processing(format!("catalogue PDF introuvable : {e}")))?;
    let pages_root_id = doc
        .get_dictionary(catalog_id)
        .and_then(|c| c.get(b"Pages"))
        .and_then(|o| o.as_reference())
        .map_err(|e| AppError::Processing(format!("arbre Pages introuvable : {e}")))?;

    let mut kids = Vec::with_capacity(order.len());
    for p in &order {
        let orig_id = *pages
            .get(p)
            .ok_or_else(|| AppError::Processing(format!("page {p} manquante")))?;
        // Clone page dictionary if referenced multiple times
        let cloned_obj = doc
            .get_object(orig_id)
            .map_err(|e| AppError::Processing(e.to_string()))?
            .clone();
        let new_page_id = doc.add_object(cloned_obj);
        if let Ok(dict) = doc.get_dictionary_mut(new_page_id) {
            dict.set("Parent", pages_root_id);
        }
        kids.push(Object::Reference(new_page_id));
    }

    if let Ok(root_pages) = doc.get_dictionary_mut(pages_root_id) {
        root_pages.set("Kids", kids);
        root_pages.set("Count", order.len() as i64);
    }

    doc.prune_objects();
    doc.renumber_objects();
    on_progress(92, "Enregistrement du PDF réorganisé...".into());
    save_pdf(&mut doc, output_path)
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn unfilter_png_predictor(
    raw: &[u8],
    width: usize,
    height: usize,
    channels: usize,
) -> Option<Vec<u8>> {
    let stride = width.checked_mul(channels)?;
    let row_len = stride.checked_add(1)?;
    if raw.len() != height.checked_mul(row_len)? {
        return None;
    }
    let mut out = vec![0u8; height * stride];
    for y in 0..height {
        let row = &raw[y * row_len..(y + 1) * row_len];
        let f = row[0];
        let src = &row[1..];
        let dst_start = y * stride;
        for x in 0..stride {
            let left = if x >= channels {
                out[dst_start + x - channels]
            } else {
                0
            };
            let up = if y > 0 { out[(y - 1) * stride + x] } else { 0 };
            let up_left = if y > 0 && x >= channels {
                out[(y - 1) * stride + x - channels]
            } else {
                0
            };
            let val = match f {
                0 => src[x],
                1 => src[x].wrapping_add(left),
                2 => src[x].wrapping_add(up),
                3 => src[x].wrapping_add((((left as u16) + (up as u16)) / 2) as u8),
                4 => src[x].wrapping_add(paeth_predictor(left, up, up_left)),
                _ => return None,
            };
            out[dst_start + x] = val;
        }
    }
    Some(out)
}

fn resolve_single_filter(dict: &lopdf::Dictionary) -> Option<&'static str> {
    match dict.get(b"Filter") {
        Err(_) => Some("none"),
        Ok(Object::Name(n)) => match n.as_slice() {
            b"DCTDecode" => Some("dct"),
            b"FlateDecode" => Some("flate"),
            _ => None,
        },
        Ok(Object::Array(arr)) if arr.len() == 1 => match &arr[0] {
            Object::Name(n) => match n.as_slice() {
                b"DCTDecode" => Some("dct"),
                b"FlateDecode" => Some("flate"),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

fn resolve_predictor(doc: &Document, dict: &lopdf::Dictionary) -> Option<i64> {
    let dp_obj = match dict.get(b"DecodeParms") {
        Ok(o) => o,
        Err(_) => return Some(1),
    };
    let resolved = match dp_obj {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        Object::Array(arr) => {
            if let Some(first) = arr.first() {
                match first {
                    Object::Reference(id) => doc.get_object(*id).ok()?,
                    other => other,
                }
            } else {
                return Some(1);
            }
        }
        other => other,
    };
    let dp = resolved.as_dict().ok()?;
    Some(dp.get(b"Predictor").and_then(|o| o.as_i64()).unwrap_or(1))
}

fn resolve_image_channels(
    dict: &lopdf::Dictionary,
    icc_channels: &HashMap<ObjectId, i64>,
) -> Option<u32> {
    match dict.get(b"ColorSpace").ok()? {
        Object::Name(n) if n.as_slice() == b"DeviceRGB" || n.as_slice() == b"CalRGB" => Some(3),
        Object::Name(n) if n.as_slice() == b"DeviceGray" || n.as_slice() == b"CalGray" => Some(1),
        Object::Name(n) if n.as_slice() == b"DeviceCMYK" => Some(4),
        Object::Array(arr) if !arr.is_empty() => {
            if let Ok(kind) = arr[0].as_name() {
                if kind == b"ICCBased" {
                    if let Some(Object::Reference(icc_id)) = arr.get(1) {
                        return match icc_channels.get(icc_id).copied() {
                            Some(3) => Some(3),
                            Some(1) => Some(1),
                            Some(4) => Some(4),
                            _ => None,
                        };
                    }
                } else if kind == b"CalRGB" {
                    return Some(3);
                } else if kind == b"CalGray" {
                    return Some(1);
                }
            }
            None
        }
        _ => None,
    }
}

fn cmyk_raw_to_rgb(cmyk: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((cmyk.len() / 4) * 3);
    for px in cmyk.as_chunks::<4>().0 {
        let c = px[0] as f32 / 255.0;
        let m = px[1] as f32 / 255.0;
        let y = px[2] as f32 / 255.0;
        let k = px[3] as f32 / 255.0;
        let r = ((1.0 - c) * (1.0 - k) * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = ((1.0 - m) * (1.0 - k) * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = ((1.0 - y) * (1.0 - k) * 255.0).round().clamp(0.0, 255.0) as u8;
        rgb.push(r);
        rgb.push(g);
        rgb.push(b);
    }
    rgb
}

fn obj_as_f32(o: &Object) -> Option<f32> {
    match o {
        Object::Real(r) => Some(*r),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

/// Estimates the drawn box size in PDF points `[width_pt, height_pt]` per `/Image` ObjectId across all pages.
fn measure_drawn_image_pts(doc: &Document) -> HashMap<ObjectId, (f32, f32)> {
    let mut drawn: HashMap<ObjectId, (f32, f32)> = HashMap::new();
    for &page_id in doc.get_pages().values() {
        let Ok(page_dict) = doc.get_dictionary(page_id) else {
            continue;
        };
        let mut name_to_id: HashMap<Vec<u8>, ObjectId> = HashMap::new();
        if let Ok(res_obj) = page_dict.get(b"Resources") {
            let res_dict = match res_obj {
                Object::Reference(rid) => doc.get_dictionary(*rid).ok(),
                Object::Dictionary(d) => Some(d),
                _ => None,
            };
            if let Some(res) = res_dict {
                if let Ok(xraw) = res.get(b"XObject") {
                    let xdict = match xraw {
                        Object::Reference(xid) => doc.get_dictionary(*xid).ok(),
                        Object::Dictionary(d) => Some(d),
                        _ => None,
                    };
                    if let Some(xd) = xdict {
                        for (k, v) in xd.iter() {
                            if let Ok(id) = v.as_reference() {
                                name_to_id.insert(k.clone(), id);
                            }
                        }
                    }
                }
            }
        }
        if name_to_id.is_empty() {
            continue;
        }
        let raw = doc.get_page_content(page_id);
        let Ok(content) = Content::decode(&raw) else {
            continue;
        };

        let mut stack: Vec<[f32; 4]> = vec![[1.0, 0.0, 0.0, 1.0]];
        for op in &content.operations {
            match op.operator.as_str() {
                "q" => {
                    let top = *stack.last().unwrap_or(&[1.0, 0.0, 0.0, 1.0]);
                    if stack.len() < 64 {
                        stack.push(top);
                    }
                }
                "Q" => {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                }
                "cm" if op.operands.len() >= 4 => {
                    if let (Some(a), Some(b), Some(c), Some(d)) = (
                        obj_as_f32(&op.operands[0]),
                        obj_as_f32(&op.operands[1]),
                        obj_as_f32(&op.operands[2]),
                        obj_as_f32(&op.operands[3]),
                    ) {
                        if let Some(cur) = stack.last_mut() {
                            let [ca, cb, cc, cd] = *cur;
                            *cur = [
                                a * ca + b * cc,
                                a * cb + b * cd,
                                c * ca + d * cc,
                                c * cb + d * cd,
                            ];
                        }
                    }
                }
                "Do" => {
                    if let Some(Ok(name)) = op.operands.first().map(|o| o.as_name()) {
                        if let Some(&id) = name_to_id.get(name) {
                            let [a, b, c, d] = *stack.last().unwrap_or(&[595.0, 0.0, 0.0, 842.0]);
                            let w_pt = (a * a + b * b).sqrt().max(12.0);
                            let h_pt = (c * c + d * d).sqrt().max(12.0);
                            drawn
                                .entry(id)
                                .and_modify(|e| {
                                    e.0 = e.0.max(w_pt);
                                    e.1 = e.1.max(h_pt);
                                })
                                .or_insert((w_pt, h_pt));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    drawn
}

/// Checks if every RGB pixel is actually neutral gray (`|R-G|<=3 && |G-B|<=3`).
fn is_effectively_grayscale(img: &DynamicImage) -> bool {
    let rgb = img.to_rgb8();
    rgb.pixels()
        .all(|p| (p[0] as i16 - p[1] as i16).abs() <= 3 && (p[1] as i16 - p[2] as i16).abs() <= 3)
}

/// Checks if a grayscale image contains only near-black/near-white pixels and packs it as 1-bit FlateDecode if compact.
fn try_encode_monochrome_1bit(img: &DynamicImage) -> Option<Vec<u8>> {
    let gray = img.to_luma8();
    let w = gray.width() as usize;
    let h = gray.height() as usize;
    if w == 0 || h == 0 {
        return None;
    }
    if !gray.as_raw().iter().all(|&v| v <= 26 || v >= 229) {
        return None;
    }

    let stride = w.div_ceil(8);
    let mut packed = vec![0u8; stride * h];
    let raw = gray.as_raw();
    for y in 0..h {
        let row_in = &raw[y * w..(y + 1) * w];
        let row_out = &mut packed[y * stride..(y + 1) * stride];
        for (x, &px) in row_in.iter().enumerate() {
            if px >= 128 {
                row_out[x >> 3] |= 0x80 >> (x & 7);
            }
        }
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&packed).ok()?;
    enc.finish().ok()
}

/// Deduplicates identical `/Image` and embedded font streams using SHA-256 (inspired by PdfCraft's object merging).
fn deduplicate_identical_streams(doc: &mut Document) -> usize {
    let mut seen: HashMap<String, ObjectId> = HashMap::new();
    let mut remap: HashMap<ObjectId, ObjectId> = HashMap::new();

    let mut ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    ids.sort();

    for id in ids {
        let Some(Object::Stream(st)) = doc.objects.get(&id) else {
            continue;
        };
        let is_image = st
            .dict
            .get(b"Subtype")
            .ok()
            .and_then(|o| o.as_name().ok())
            .is_some_and(|n| n == b"Image");
        let is_font = st.dict.has(b"Length1")
            || st
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok())
                .is_some_and(|n| matches!(n, b"Type1C" | b"CIDFontType0C" | b"OpenType"));
        if (!is_image && !is_font) || st.content.len() < 128 {
            continue;
        }
        let mut h = Sha256::new();
        h.update(if is_image { b"IMG" } else { b"FNT" });
        h.update(
            st.dict
                .get(b"Width")
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        h.update(
            st.dict
                .get(b"Height")
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        h.update(
            st.dict
                .get(b"BitsPerComponent")
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        if let Ok(cs) = st.dict.get(b"ColorSpace").and_then(|o| o.as_name()) {
            h.update(cs);
        }
        if let Ok(flt) = st.dict.get(b"Filter").and_then(|o| o.as_name()) {
            h.update(flt);
        }
        h.update(&st.content);
        let key = hex::encode(h.finalize());
        if let Some(&canon) = seen.get(&key) {
            if canon != id {
                remap.insert(id, canon);
            }
        } else {
            seen.insert(key, id);
        }
    }

    if remap.is_empty() {
        return 0;
    }

    fn rewrite_obj(obj: &mut Object, remap: &HashMap<ObjectId, ObjectId>) {
        match obj {
            Object::Reference(id) => {
                if let Some(&canon) = remap.get(id) {
                    *id = canon;
                }
            }
            Object::Array(arr) => {
                for item in arr {
                    rewrite_obj(item, remap);
                }
            }
            Object::Dictionary(d) => {
                for (_, val) in d.iter_mut() {
                    rewrite_obj(val, remap);
                }
            }
            Object::Stream(s) => {
                for (_, val) in s.dict.iter_mut() {
                    rewrite_obj(val, remap);
                }
            }
            _ => {}
        }
    }

    for obj in doc.objects.values_mut() {
        rewrite_obj(obj, &remap);
    }
    remap.len()
}

/// Drops page `/XObject` resource entries never referenced in the page's content stream (PdfCraft `unused.rs`).
fn remove_unused_page_xobjects(doc: &mut Document) -> usize {
    let mut removed = 0usize;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();

    // Count references to XObject dictionaries to avoid editing shared resource dicts
    let mut ref_counts: HashMap<ObjectId, usize> = HashMap::new();
    for obj in doc.objects.values() {
        if let Object::Dictionary(d) = obj {
            for (_, v) in d.iter() {
                if let Ok(id) = v.as_reference() {
                    *ref_counts.entry(id).or_insert(0) += 1;
                }
            }
        }
    }

    for pid in page_ids {
        let content_bytes = doc.get_page_content(pid);
        if content_bytes.is_empty() {
            continue;
        }
        let Ok(pdict) = doc.get_dictionary(pid) else {
            continue;
        };
        let xobj_ref = match pdict.get(b"Resources") {
            Ok(Object::Reference(rid)) if ref_counts.get(rid).copied().unwrap_or(0) == 1 => doc
                .get_dictionary(*rid)
                .ok()
                .and_then(|rd| rd.get(b"XObject").ok())
                .and_then(|o| o.as_reference().ok())
                .filter(|xid| ref_counts.get(xid).copied().unwrap_or(0) == 1),
            _ => None,
        };
        let Some(xid) = xobj_ref else {
            continue;
        };
        let dead_keys: Vec<Vec<u8>> = if let Ok(xd) = doc.get_dictionary(xid) {
            xd.iter()
                .filter_map(|(k, v)| {
                    // Keep Forms conservatively unless clearly unreferenced; check name bytes in stream
                    let _ = v;
                    let mut needle = Vec::with_capacity(k.len() + 1);
                    needle.push(b'/');
                    needle.extend_from_slice(k);
                    let used = content_bytes
                        .windows(needle.len())
                        .any(|w| w == needle.as_slice());
                    (!used).then(|| k.clone())
                })
                .collect()
        } else {
            Vec::new()
        };
        if !dead_keys.is_empty() {
            if let Ok(xd) = doc.get_dictionary_mut(xid) {
                for k in &dead_keys {
                    xd.remove(k);
                    removed += 1;
                }
            }
        }
    }
    removed
}

fn optimize_pdf_images(doc: &mut Document, level: &str) -> (usize, usize) {
    // Profiles aligned with iLovePDF (low/recommended/extreme) & PdfCraft (light/balanced/strong/ultra)
    let (target_ppi, threshold_ppi, max_dim, jpeg_quality, try_mono): (f32, f32, u32, u8, bool) =
        match level.to_ascii_lowercase().as_str() {
            "light" | "low" => (210.0, 270.0, 2200, 82, false),
            "strong" => (96.0, 136.0, 1050, 46, true),
            "ultra" | "extreme" => (78.0, 105.0, 820, 35, true),
            _ => (150.0, 200.0, 1450, 64, true),
        };

    let drawn_pts = measure_drawn_image_pts(doc);

    let mut icc_channels: HashMap<ObjectId, i64> = HashMap::new();
    for (&id, obj) in &doc.objects {
        if let Object::Stream(ref st) = obj {
            if let Ok(n) = st.dict.get(b"N").and_then(|o| o.as_i64()) {
                icc_channels.insert(id, n);
            }
        }
    }

    let candidate_ids: Vec<ObjectId> = doc
        .objects
        .iter()
        .filter_map(|(&id, obj)| match obj {
            Object::Stream(st)
                if st
                    .dict
                    .get(b"Subtype")
                    .and_then(|o| o.as_name())
                    .map(|n| n == b"Image")
                    .unwrap_or(false) =>
            {
                Some(id)
            }
            _ => None,
        })
        .collect();

    let mut optimized_count = 0usize;
    let mut monochrome_count = 0usize;

    for id in candidate_ids {
        let Some(Object::Stream(st)) = doc.objects.get(&id) else {
            continue;
        };
        if st
            .dict
            .get(b"ImageMask")
            .and_then(|o| o.as_bool())
            .unwrap_or(false)
            || st.dict.has(b"Mask")
        {
            continue;
        }
        let Some(filter) = resolve_single_filter(&st.dict) else {
            continue;
        };
        let bpc = st
            .dict
            .get(b"BitsPerComponent")
            .and_then(|o| o.as_i64())
            .unwrap_or(8);
        if bpc != 8 {
            continue;
        }
        let Ok(w) = st.dict.get(b"Width").and_then(|o| o.as_i64()) else {
            continue;
        };
        let Ok(h) = st.dict.get(b"Height").and_then(|o| o.as_i64()) else {
            continue;
        };
        if w <= 0 || h <= 0 || (w < 64 && h < 64) {
            continue;
        }
        let w = w as u32;
        let h = h as u32;
        let Some(channels) = resolve_image_channels(&st.dict, &icc_channels) else {
            continue;
        };
        let has_smask = st.dict.has(b"SMask");
        let predictor = if filter == "flate" {
            match resolve_predictor(doc, &st.dict) {
                Some(p) if p == 1 || (10..=15).contains(&p) => p,
                _ => continue,
            }
        } else {
            1
        };

        let dyn_img: Option<DynamicImage> = match filter {
            "dct" => image::load_from_memory_with_format(&st.content, ImageFormat::Jpeg).ok(),
            "flate" => {
                let mut dec = ZlibDecoder::new(&st.content[..]);
                let expected = (w as usize)
                    .saturating_mul(h as usize)
                    .saturating_mul(channels as usize);
                if expected > 128 * 1024 * 1024 {
                    continue;
                }
                let mut inflated = Vec::with_capacity(expected.min(16 * 1024 * 1024));
                if dec.read_to_end(&mut inflated).is_err() {
                    continue;
                }
                let pixels = if (10..=15).contains(&predictor) {
                    match unfilter_png_predictor(
                        &inflated,
                        w as usize,
                        h as usize,
                        channels as usize,
                    ) {
                        Some(p) => p,
                        None => continue,
                    }
                } else if inflated.len() == expected {
                    inflated
                } else {
                    continue;
                };
                if channels == 4 {
                    RgbImage::from_raw(w, h, cmyk_raw_to_rgb(&pixels)).map(DynamicImage::ImageRgb8)
                } else if channels == 3 {
                    RgbImage::from_raw(w, h, pixels).map(DynamicImage::ImageRgb8)
                } else {
                    GrayImage::from_raw(w, h, pixels).map(DynamicImage::ImageLuma8)
                }
            }
            "none" => {
                let expected = (w as usize) * (h as usize) * (channels as usize);
                if st.content.len() != expected {
                    continue;
                }
                let pixels = st.content.clone();
                if channels == 4 {
                    RgbImage::from_raw(w, h, cmyk_raw_to_rgb(&pixels)).map(DynamicImage::ImageRgb8)
                } else if channels == 3 {
                    RgbImage::from_raw(w, h, pixels).map(DynamicImage::ImageRgb8)
                } else {
                    GrayImage::from_raw(w, h, pixels).map(DynamicImage::ImageLuma8)
                }
            }
            _ => None,
        };

        let Some(img) = dyn_img else {
            continue;
        };

        let orig_len = st.content.len();

        // Determine smart target dimensions using PdfCraft's drawn-PPI metric when known, plus max_dim cap
        let mut target_w = img.width();
        let mut target_h = img.height();
        if !has_smask {
            if let Some(&(draw_w_pt, draw_h_pt)) = drawn_pts.get(&id) {
                let eff_x = (img.width() as f32) / (draw_w_pt / 72.0).max(0.25);
                let eff_y = (img.height() as f32) / (draw_h_pt / 72.0).max(0.25);
                let eff_ppi = eff_x.min(eff_y);
                if eff_ppi > threshold_ppi {
                    let ratio = target_ppi / eff_ppi;
                    target_w = ((img.width() as f32) * ratio).round().max(64.0) as u32;
                    target_h = ((img.height() as f32) * ratio).round().max(64.0) as u32;
                }
            }
            if target_w > max_dim || target_h > max_dim {
                let s = (max_dim as f32 / target_w.max(1) as f32)
                    .min(max_dim as f32 / target_h.max(1) as f32);
                target_w = ((target_w as f32) * s).round().max(32.0) as u32;
                target_h = ((target_h as f32) * s).round().max(32.0) as u32;
            }
        }

        // Bicubic Catmull-Rom downsampling matching PdfCraft's crisp text/scan quality
        let target_img = if target_w < img.width() || target_h < img.height() {
            img.resize_exact(target_w, target_h, FilterType::CatmullRom)
        } else {
            img
        };
        let new_w = target_img.width();
        let new_h = target_img.height();

        let effective_channels = if channels == 3 && is_effectively_grayscale(&target_img) {
            1
        } else {
            channels
        };

        // Try 1-bit Flate packing on genuine black-and-white scans/signatures first
        if try_mono && !has_smask && effective_channels == 1 {
            if let Some(mono_flate) = try_encode_monochrome_1bit(&target_img) {
                if mono_flate.len() + 32 < orig_len {
                    if let Some(Object::Stream(mut_st)) = doc.objects.get_mut(&id) {
                        mut_st
                            .dict
                            .set("Filter", Object::Name(b"FlateDecode".to_vec()));
                        mut_st.dict.set("Width", new_w as i64);
                        mut_st.dict.set("Height", new_h as i64);
                        mut_st.dict.set("BitsPerComponent", 1_i64);
                        mut_st
                            .dict
                            .set("ColorSpace", Object::Name(b"DeviceGray".to_vec()));
                        mut_st.dict.remove(b"DecodeParms");
                        mut_st.dict.set("Length", mono_flate.len() as i64);
                        mut_st.set_content(mono_flate);
                        optimized_count += 1;
                        monochrome_count += 1;
                        continue;
                    }
                }
            }
        }

        let mut jpeg_buf = Vec::new();
        let encoded_ok = {
            let mut enc =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, jpeg_quality);
            if effective_channels == 1 {
                let gray = target_img.to_luma8();
                enc.encode_image(&DynamicImage::ImageLuma8(gray)).is_ok()
            } else {
                let rgb = target_img.to_rgb8();
                enc.encode_image(&DynamicImage::ImageRgb8(rgb)).is_ok()
            }
        };
        if !encoded_ok || jpeg_buf.len() + 48 >= orig_len {
            continue;
        }

        if let Some(Object::Stream(mut_st)) = doc.objects.get_mut(&id) {
            mut_st
                .dict
                .set("Filter", Object::Name(b"DCTDecode".to_vec()));
            mut_st.dict.set("Width", new_w as i64);
            mut_st.dict.set("Height", new_h as i64);
            mut_st.dict.set("BitsPerComponent", 8_i64);
            mut_st.dict.set(
                "ColorSpace",
                Object::Name(if effective_channels == 1 {
                    b"DeviceGray".to_vec()
                } else {
                    b"DeviceRGB".to_vec()
                }),
            );
            mut_st.dict.remove(b"DecodeParms");
            mut_st.dict.set("Length", jpeg_buf.len() as i64);
            mut_st.set_content(jpeg_buf);
            optimized_count += 1;
        }
    }
    (optimized_count, monochrome_count)
}

/// Compresses PDF streams and prunes unreferenced objects (balanced preset).
pub fn compress_pdf<F>(
    input: &Path,
    output_path: &Path,
    on_progress: F,
) -> AppResult<CompressReport>
where
    F: FnMut(u8, String),
{
    compress_pdf_with_level(input, output_path, "balanced", on_progress)
}

/// Compresses PDF with configurable preset (`"light"|"low"`, `"balanced"|"recommended"`, `"strong"`, `"ultra"|"extreme"`),
/// integrating PdfCraft-inspired optimization + PDF 1.5 compressed Object Streams (`/ObjStm`).
pub fn compress_pdf_with_level<F>(
    input: &Path,
    output_path: &Path,
    level: &str,
    mut on_progress: F,
) -> AppResult<CompressReport>
where
    F: FnMut(u8, String),
{
    let original_bytes = std::fs::metadata(input)?.len();
    on_progress(10, "Chargement et analyse de la structure PDF...".into());
    let mut doc = load_pdf(input)?;

    let low = level.to_ascii_lowercase();
    let is_light = matches!(low.as_str(), "light" | "low");
    let strip_meta = matches!(low.as_str(), "strong" | "ultra" | "extreme");
    if strip_meta || !is_light {
        on_progress(
            20,
            "Nettoyage des vignettes et données auxiliaires...".into(),
        );
        if strip_meta {
            if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
                if let Ok(cat) = doc.get_dictionary_mut(cat_id) {
                    cat.remove(b"Metadata");
                    cat.remove(b"PieceInfo");
                    cat.remove(b"StructTreeRoot");
                    if low == "ultra" || low == "extreme" {
                        cat.remove(b"ViewerPreferences");
                    }
                }
            }
        }
        let page_ids: Vec<_> = doc.get_pages().values().copied().collect();
        for pid in page_ids {
            if let Ok(pd) = doc.get_dictionary_mut(pid) {
                pd.remove(b"Thumb");
                pd.remove(b"PieceInfo");
                if strip_meta {
                    pd.remove(b"Metadata");
                }
            }
        }
    }

    on_progress(
        38,
        "Optimisation images (Catmull-Rom DPI, N&B 1-bit & JPEG)...".into(),
    );
    let (optimized_images, monochrome_converted) = optimize_pdf_images(&mut doc, &low);

    on_progress(58, "Fusion des ressources identiques (SHA-256)...".into());
    let deduped_objects = if !is_light {
        deduplicate_identical_streams(&mut doc)
    } else {
        0
    };

    if strip_meta {
        let _ = remove_unused_page_xobjects(&mut doc);
    }

    on_progress(72, "Suppression des objets orphelins...".into());
    let pruned = doc.prune_objects().len();
    doc.delete_zero_length_streams();

    on_progress(
        84,
        "Compression FlateDecode + flux d'objets PDF 1.5 (/ObjStm)...".into(),
    );
    doc.compress();
    doc.renumber_objects();

    on_progress(94, "Écriture du PDF optimisé...".into());
    let mut compressed_bytes = save_pdf_modern(&mut doc, output_path)?;

    // Strict no-bloat guarantee: if structural recompression grew an already tiny/hyper-optimized PDF, keep original verbatim.
    let mut saved_percent = 0.0;
    if compressed_bytes >= original_bytes && original_bytes > 0 {
        std::fs::copy(input, output_path)?;
        compressed_bytes = original_bytes;
    } else if original_bytes > 0 {
        saved_percent =
            ((original_bytes - compressed_bytes) as f64 / original_bytes as f64) * 100.0;
    }

    Ok(CompressReport {
        output_path: output_path.to_string_lossy().to_string(),
        original_bytes,
        compressed_bytes,
        saved_percent: (saved_percent * 10.0).round() / 10.0,
        pruned_objects: pruned,
        optimized_images,
        deduped_objects,
        monochrome_converted,
        engine_used: "Natif Rust (PdfCraft + ObjStm)".into(),
    })
}

/// Hybrid iLovePDF-grade compressor: runs the pure Rust PdfCraft+ObjStm optimizer AND, when Ghostscript is
/// available (`engine != "native"`), benchmarks `-dPDFSETTINGS=/screen | /ebook | /printer` with font subsetting
/// and selects whichever valid PDF achieves the highest space savings without bloat.
pub fn compress_pdf_smart<F>(
    input: &Path,
    output_path: &Path,
    level: &str,
    engine: &str,
    settings: &AppSettings,
    mut on_progress: F,
) -> AppResult<CompressReport>
where
    F: FnMut(u8, String),
{
    let gs_bin = if engine != "native" {
        resolve_binary(
            settings.ghostscript_path.as_deref(),
            &["gswin64c", "gswin32c", "gs"],
        )
    } else {
        None
    };

    if gs_bin.is_none() || engine == "native" {
        return compress_pdf_with_level(input, output_path, level, on_progress);
    }

    let original_bytes = std::fs::metadata(input)?.len();
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "pdf_cmp_gs")?;
    let rust_out = ws.child("rust.pdf");
    let gs_out = ws.child("gs.pdf");

    let mut rust_report = if engine != "ghostscript" {
        Some(compress_pdf_with_level(input, &rust_out, level, |p, m| {
            on_progress((p as f32 * 0.55) as u8, m);
        })?)
    } else {
        None
    };

    let low = level.to_ascii_lowercase();
    let (preset_arg, dpi_c, dpi_m, jpeg_q, color_strat) = match low.as_str() {
        "extreme" | "ultra" | "strong" => ("/screen", "72", "150", "38", "/sRGB"),
        "low" | "light" => ("/printer", "200", "300", "80", "/LeaveColorUnchanged"),
        _ => ("/ebook", "120", "200", "55", "/LeaveColorUnchanged"),
    };

    on_progress(
        68,
        format!("Optimisation polices & images Ghostscript ({preset_arg})..."),
    );

    // Strip Windows `\\?\` verbatim prefix — Ghostscript fails with /undefinedfilename on verbatim paths!
    let gs_in_str = crate::storage::clean_display_path(input);
    let gs_out_str = crate::storage::clean_display_path(&gs_out);

    let mut gs_valid_bytes: Option<u64> = None;
    let mut gs_err_note: Option<String> = None;
    if let Some(gs) = gs_bin {
        let args_clean: Vec<std::ffi::OsString> = vec![
            "-sDEVICE=pdfwrite".into(),
            "-dCompatibilityLevel=1.5".into(),
            format!("-dPDFSETTINGS={preset_arg}").into(),
            "-dNOPAUSE".into(),
            "-dQUIET".into(),
            "-dBATCH".into(),
            "-dSAFER".into(),
            "-dDetectDuplicateImages=true".into(),
            "-dCompressFonts=true".into(),
            "-dSubsetFonts=true".into(),
            "-dPassThroughJPEGImages=false".into(),
            "-dAutoFilterColorImages=false".into(),
            "-dColorImageFilter=/DCTEncode".into(),
            "-dAutoFilterGrayImages=false".into(),
            "-dGrayImageFilter=/DCTEncode".into(),
            format!("-dColorConversionStrategy={color_strat}").into(),
            "-dDownsampleColorImages=true".into(),
            "-dColorImageDownsampleType=/Bicubic".into(),
            "-dColorImageDownsampleThreshold=1.0".into(),
            format!("-dColorImageResolution={dpi_c}").into(),
            "-dDownsampleGrayImages=true".into(),
            "-dGrayImageDownsampleType=/Bicubic".into(),
            "-dGrayImageDownsampleThreshold=1.0".into(),
            format!("-dGrayImageResolution={dpi_c}").into(),
            "-dDownsampleMonoImages=true".into(),
            "-dMonoImageDownsampleThreshold=1.0".into(),
            format!("-dMonoImageResolution={dpi_m}").into(),
            format!("-dJPEGQ={jpeg_q}").into(),
            format!("-sOutputFile={gs_out_str}").into(),
            gs_in_str.into(),
        ];
        let mut gs_cmd = Command::new(gs);
        #[cfg(windows)]
        {
            gs_cmd.creation_flags(0x08000000);
        }
        gs_cmd.args(&args_clean);

        match gs_cmd.output() {
            Ok(out) if out.status.success() => {
                if let Ok(meta) = std::fs::metadata(&gs_out) {
                    if meta.len() > 256
                        && load_pdf(&gs_out)
                            .map(|d| !d.get_pages().is_empty())
                            .unwrap_or(false)
                    {
                        gs_valid_bytes = Some(meta.len());
                    }
                }
            }
            Ok(out) => {
                let err_txt = String::from_utf8_lossy(&out.stderr);
                if !err_txt.trim().is_empty() {
                    gs_err_note = Some(err_txt.trim().lines().next().unwrap_or("").to_string());
                }
            }
            Err(e) => {
                gs_err_note = Some(e.to_string());
            }
        }
    }
    let _ = gs_err_note;

    let rust_bytes = rust_report
        .as_ref()
        .map(|r| r.compressed_bytes)
        .unwrap_or(u64::MAX);
    let use_gs = matches!(gs_valid_bytes, Some(gb) if gb < rust_bytes && gb < original_bytes);

    on_progress(
        95,
        "Sélection du meilleur résultat sans perte inutile...".into(),
    );

    if use_gs {
        let gb = gs_valid_bytes.unwrap_or(original_bytes);
        std::fs::copy(&gs_out, output_path)?;
        let saved_pct = if original_bytes > 0 && gb < original_bytes {
            ((original_bytes - gb) as f64 / original_bytes as f64) * 100.0
        } else {
            0.0
        };
        return Ok(CompressReport {
            output_path: output_path.to_string_lossy().to_string(),
            original_bytes,
            compressed_bytes: gb,
            saved_percent: (saved_pct * 10.0).round() / 10.0,
            pruned_objects: rust_report.as_ref().map(|r| r.pruned_objects).unwrap_or(0),
            optimized_images: rust_report
                .as_ref()
                .map(|r| r.optimized_images)
                .unwrap_or(0),
            deduped_objects: rust_report.as_ref().map(|r| r.deduped_objects).unwrap_or(0),
            monochrome_converted: rust_report
                .as_ref()
                .map(|r| r.monochrome_converted)
                .unwrap_or(0),
            engine_used: format!("Mode iLovePDF (Ghostscript {preset_arg})"),
        });
    }

    if let Some(mut rep) = rust_report.take() {
        std::fs::copy(&rust_out, output_path)?;
        rep.output_path = output_path.to_string_lossy().to_string();
        return Ok(rep);
    }

    // Only Ghostscript was requested and it grew/failed
    std::fs::copy(input, output_path)?;
    Ok(CompressReport {
        output_path: output_path.to_string_lossy().to_string(),
        original_bytes,
        compressed_bytes: original_bytes,
        saved_percent: 0.0,
        pruned_objects: 0,
        optimized_images: 0,
        deduped_objects: 0,
        monochrome_converted: 0,
        engine_used: "Original conservé (aucun gain supplémentaire possible)".into(),
    })
}

/// Adds page numbers, diagonal watermark text, custom text, and/or an embedded image stamp.
pub fn stamp_pdf<F>(
    input: &Path,
    output_path: &Path,
    opts: &StampOptions,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<u64>
where
    F: FnMut(u8, String),
{
    let mut doc = load_pdf(input)?;
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    let total = pages.len();
    if total == 0 {
        return Err(AppError::Processing("document PDF vide".into()));
    }

    let stamp_img_bytes = match &opts.image_path {
        Some(p) => Some(std::fs::read(p)?),
        None => None,
    };

    for (idx, (page_num, page_id)) in pages.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let box_rect = get_page_box(&doc, *page_id);
        let width = box_rect[2] - box_rect[0];
        let height = box_rect[3] - box_rect[1];

        ensure_helvetica_font(&mut doc, *page_id, b"FRps")?;

        let mut ops = String::new();
        if opts.page_numbers {
            let label = format!("Page {page_num} / {total}");
            let esc = escape_pdf_str(&label);
            let x = match opts.number_position.as_deref() {
                Some("left") => box_rect[0] + 36.0,
                Some("right") => box_rect[2] - 96.0,
                _ => box_rect[0] + width * 0.5 - 28.0,
            };
            let y = box_rect[1] + 22.0;
            ops.push_str(&format!(
                "q 0.35 0.35 0.38 rg BT /FRps 10 Tf {x:.2} {y:.2} Td ({esc}) Tj ET Q\n"
            ));
        }

        if let Some(wm) = opts
            .watermark_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let esc = escape_pdf_str(wm);
            let font_size = opts.watermark_size.unwrap_or(42.0).clamp(12.0, 140.0);
            let cx = box_rect[0] + width * 0.25;
            let cy = box_rect[1] + height * 0.42;
            // 45° rotated semi-muted watermark
            ops.push_str(&format!(
                "q 0.72 0.72 0.76 rg BT /FRps {font_size:.1} Tf 0.7071 0.7071 -0.7071 0.7071 {cx:.2} {cy:.2} Tm ({esc}) Tj ET Q\n"
            ));
        }

        if let Some(txt) = opts
            .custom_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let esc = escape_pdf_str(txt);
            let x = box_rect[0] + opts.custom_x.unwrap_or(48.0);
            let y = box_rect[1] + opts.custom_y.unwrap_or(height - 48.0);
            ops.push_str(&format!(
                "q 0.12 0.12 0.14 rg BT /FRps 12 Tf {x:.2} {y:.2} Td ({esc}) Tj ET Q\n"
            ));
        }

        if !ops.is_empty() {
            append_page_content(&mut doc, *page_id, ops.into_bytes())?;
        }

        if let Some(ref img_bytes) = stamp_img_bytes {
            let img_stream = lopdf::xobject::image_from(img_bytes.clone())
                .map_err(|e| AppError::Processing(format!("image tampon invalide : {e}")))?;
            let x = box_rect[0] + opts.image_x.unwrap_or(40.0);
            let y = box_rect[1] + opts.image_y.unwrap_or(40.0);
            let w = opts.image_width.unwrap_or(120.0).max(8.0);
            let h = opts.image_height.unwrap_or(60.0).max(8.0);
            doc.insert_image(*page_id, img_stream, (x, y), (w, h))
                .map_err(|e| AppError::Processing(format!("insertion image échouée : {e}")))?;
        }

        let pct = (((idx + 1) * 90) / total) as u8;
        on_progress(pct, format!("Annotation page {page_num}/{total}"));
    }

    on_progress(95, "Enregistrement du PDF annoté...".into());
    save_pdf(&mut doc, output_path)
}

fn escape_pdf_str(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfEstimate {
    pub input_bytes: u64,
    pub total_pages: u32,
    pub estimated_min_bytes: u64,
    pub estimated_max_bytes: u64,
    pub summary: String,
}

/// Estimates output metrics (pages, resolution, size range) before the user runs an operation.
pub fn estimate_pdf(
    inputs: &[PathBuf],
    tool_id: &str,
    dpi: f32,
    format: &str,
) -> AppResult<PdfEstimate> {
    let mut input_bytes: u64 = 0;
    let mut total_pages: u32 = 0;
    let mut uncompressed_streams: u64 = 0;
    let mut first_box = [0.0f32, 0.0, 595.0, 842.0];

    for (idx, p) in inputs.iter().enumerate() {
        input_bytes = input_bytes.saturating_add(std::fs::metadata(p)?.len());
        if tool_id == "pdf.from_images" {
            total_pages += 1;
            continue;
        }
        if let Ok(doc) = load_pdf(p) {
            let pages = doc.get_pages();
            total_pages += pages.len() as u32;
            if idx == 0 {
                if let Some(&first_id) = pages.values().next() {
                    first_box = get_page_box(&doc, first_id);
                }
            }
            if tool_id == "pdf.compress" {
                for obj in doc.objects.values() {
                    if let Object::Stream(s) = obj {
                        if s.dict.get(b"Filter").is_err() {
                            uncompressed_streams =
                                uncompressed_streams.saturating_add(s.content.len() as u64);
                        }
                    }
                }
            }
        }
    }

    let (min_b, max_b, summary) = match tool_id {
        "pdf.compress" => {
            let saved_est = (uncompressed_streams as f64 * 0.55) as u64;
            let min_est = input_bytes.saturating_sub(saved_est).max(input_bytes / 3);
            let max_est = input_bytes.saturating_sub(saved_est / 2).max(min_est);
            (
                min_est,
                max_est,
                format!(
                    "{total_pages} page(s) · {} Ko de flux non compressés détectés",
                    uncompressed_streams / 1024
                ),
            )
        }
        "pdf.to_images" => {
            let w_px = ((first_box[2] - first_box[0]).abs() * dpi / 72.0).round() as u32;
            let h_px = ((first_box[3] - first_box[1]).abs() * dpi / 72.0).round() as u32;
            let raw_px = (w_px as u64) * (h_px as u64) * 3;
            let per_page = match format {
                "jpg" | "jpeg" => (raw_px / 14).max(35_000),
                "webp" => (raw_px / 18).max(25_000),
                "bmp" => raw_px.max(100_000),
                "tiff" | "tif" => (raw_px / 2).max(80_000),
                "svg" => (raw_px / 3).max(80_000),
                _ => (raw_px / 4).max(70_000),
            };
            let est = per_page.saturating_mul(total_pages.max(1) as u64);
            (
                (est as f64 * 0.65) as u64,
                (est as f64 * 1.45) as u64,
                format!("{total_pages} image(s) {format} ~{w_px}×{h_px} px à {dpi:.0} DPI"),
            )
        }
        "pdf.merge" => (
            (input_bytes as f64 * 0.92) as u64,
            (input_bytes as f64 * 1.04) as u64,
            format!("{} fichiers → {total_pages} pages au total", inputs.len()),
        ),
        "pdf.from_images" => (
            (input_bytes as f64 * 0.85) as u64,
            (input_bytes as f64 * 1.15) as u64,
            format!("{total_pages} page(s) générées depuis vos images"),
        ),
        "pdf.redact" => (
            (input_bytes as f64 * 0.72) as u64,
            (input_bytes as f64 * 1.02) as u64,
            format!("{total_pages} page(s) à scanner et assainir physiquement"),
        ),
        "pdf.sign" => (
            input_bytes.saturating_add(4_096),
            input_bytes.saturating_add(45_000),
            format!("{total_pages} page(s) · incrustation signature + empreinte SHA-256"),
        ),
        _ => (
            (input_bytes as f64 * 0.90) as u64,
            (input_bytes as f64 * 1.08) as u64,
            format!("{total_pages} page(s) analysée(s)"),
        ),
    };

    Ok(PdfEstimate {
        input_bytes,
        total_pages,
        estimated_min_bytes: min_b,
        estimated_max_bytes: max_b,
        summary,
    })
}

/// Encrypts a PDF with AES-128 using user/owner passwords and configurable permissions.
pub fn protect_pdf(
    input: &Path,
    output_path: &Path,
    user_password: &str,
    owner_password: &str,
) -> AppResult<u64> {
    protect_pdf_with_permissions(
        input,
        output_path,
        user_password,
        owner_password,
        true,
        true,
    )
}

pub fn protect_pdf_with_permissions(
    input: &Path,
    output_path: &Path,
    user_password: &str,
    owner_password: &str,
    allow_print: bool,
    allow_copy: bool,
) -> AppResult<u64> {
    if user_password.trim().is_empty() && owner_password.trim().is_empty() {
        return Err(AppError::Validation(
            "saisissez au moins un mot de passe".into(),
        ));
    }
    let owner = if owner_password.trim().is_empty() {
        user_password
    } else {
        owner_password
    };
    let mut perms = Permissions::empty();
    if allow_print {
        perms |= Permissions::PRINTABLE;
    }
    if allow_copy {
        perms |= Permissions::COPYABLE;
    }
    let mut doc = load_pdf(input)?;
    if doc.trailer.get(b"ID").is_err() {
        // PDF R3/R4 key derivation mixes the trailer /ID entry; generate one if missing.
        let id_bytes = uuid::Uuid::new_v4().as_bytes().to_vec();
        doc.trailer.set(
            "ID",
            Object::Array(vec![
                Object::string_literal(id_bytes.clone()),
                Object::string_literal(id_bytes),
            ]),
        );
    }
    let crypt_filters = BTreeMap::from([(
        b"StdCF".to_vec(),
        Arc::new(Aes128CryptFilter) as Arc<dyn lopdf::encryption::crypt_filters::CryptFilter>,
    )]);
    let state = EncryptionState::try_from(EncryptionVersion::V4 {
        document: &doc,
        encrypt_metadata: true,
        crypt_filters,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: owner,
        user_password,
        permissions: perms,
    })
    .map_err(|e| AppError::Processing(format!("initialisation chiffrement échouée : {e}")))?;

    doc.encrypt(&state)
        .map_err(|e| AppError::Processing(format!("chiffrement PDF échoué : {e}")))?;
    save_pdf(&mut doc, output_path)
}

/// Decrypts an encrypted PDF using the provided password.
pub fn unlock_pdf(input: &Path, output_path: &Path, password: &str) -> AppResult<u64> {
    let mut doc = load_pdf(input)?;
    if doc.is_encrypted() {
        doc.decrypt(password)
            .map_err(|e| AppError::Processing(format!("déverrouillage échoué : {e}")))?;
    }
    save_pdf(&mut doc, output_path)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedactReport {
    pub output_path: String,
    pub output_bytes: u64,
    pub terms_redacted: usize,
    pub hidden_items_removed: usize,
}

fn replace_term_case_insensitive(haystack: &str, needle: &str, mask: &str) -> (String, usize) {
    if needle.is_empty() {
        return (haystack.to_string(), 0);
    }
    let lower_hay = haystack.to_lowercase();
    let lower_needle = needle.to_lowercase();
    if !lower_hay.contains(&lower_needle) {
        return (haystack.to_string(), 0);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut count = 0usize;
    let mut idx = 0usize;
    while let Some(pos) = lower_hay[idx..].find(&lower_needle) {
        let abs = idx + pos;
        if haystack.is_char_boundary(idx) && haystack.is_char_boundary(abs) {
            out.push_str(&haystack[idx..abs]);
            out.push_str(mask);
            count += 1;
            let next = abs + lower_needle.len();
            idx = if haystack.is_char_boundary(next) {
                next
            } else {
                haystack.len()
            };
        } else {
            break;
        }
    }
    if idx < haystack.len() && haystack.is_char_boundary(idx) {
        out.push_str(&haystack[idx..]);
    }
    (out, count)
}

/// Physically removes/replaces matching sensitive strings inside PDF content streams and scrubs hidden data.
pub fn redact_pdf<F>(
    input: &Path,
    output_path: &Path,
    terms: &[String],
    replacement_label: &str,
    scrub_hidden: bool,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<RedactReport>
where
    F: FnMut(u8, String),
{
    let cleaned_terms: Vec<String> = terms
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if cleaned_terms.is_empty() && !scrub_hidden {
        return Err(AppError::Validation(
            "saisissez au moins un mot/motif à censurer ou activez l’assainissement des données cachées"
                .into(),
        ));
    }

    let mask = if replacement_label.trim().is_empty() {
        "[CENSURE]"
    } else {
        replacement_label.trim()
    };

    on_progress(10, "Analyse des flux PDF...".into());
    let mut doc = load_pdf(input)?;
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    let total = pages.len().max(1);
    let mut terms_redacted = 0usize;

    for (idx, (page_num, page_id)) in pages.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        if !cleaned_terms.is_empty() {
            let raw = doc.get_page_content(*page_id);
            if !raw.is_empty() {
                if let Ok(mut content) = Content::decode(&raw) {
                    let mut modified = false;
                    for op in &mut content.operations {
                        if op.operator == "Tj" || op.operator == "'" || op.operator == "\"" {
                            if let Some(Object::String(bytes, _)) = op.operands.last_mut() {
                                let text = String::from_utf8_lossy(bytes).to_string();
                                let mut updated = text;
                                let mut hits = 0usize;
                                for term in &cleaned_terms {
                                    let (next, c) =
                                        replace_term_case_insensitive(&updated, term, mask);
                                    updated = next;
                                    hits += c;
                                }
                                if hits > 0 {
                                    *bytes = updated.into_bytes();
                                    terms_redacted += hits;
                                    modified = true;
                                }
                            }
                        } else if op.operator == "TJ" {
                            if let Some(Object::Array(arr)) = op.operands.first_mut() {
                                let mut combined = String::new();
                                for item in arr.iter() {
                                    if let Object::String(b, _) = item {
                                        combined.push_str(&String::from_utf8_lossy(b));
                                    }
                                }
                                let mut updated = combined;
                                let mut hits = 0usize;
                                for term in &cleaned_terms {
                                    let (next, c) =
                                        replace_term_case_insensitive(&updated, term, mask);
                                    updated = next;
                                    hits += c;
                                }
                                if hits > 0 {
                                    *arr = vec![Object::String(
                                        updated.into_bytes(),
                                        StringFormat::Literal,
                                    )];
                                    terms_redacted += hits;
                                    modified = true;
                                }
                            }
                        }
                    }
                    if modified {
                        if let Ok(encoded) = content.encode() {
                            let _ = doc.change_page_content(*page_id, encoded);
                        }
                    }
                }
            }
        }
        let pct = (((idx + 1) * 75) / total + 10) as u8;
        on_progress(pct, format!("Censure page {page_num}/{}", pages.len()));
    }

    let mut hidden_items_removed = 0usize;
    if scrub_hidden {
        on_progress(
            88,
            "Purge des métadonnées, annotations et scripts...".into(),
        );
        for (_, page_id) in &pages {
            if let Ok(dict) = doc.get_dictionary_mut(*page_id) {
                for key in [b"Annots".as_slice(), b"AA".as_slice()] {
                    if dict.remove(key).is_some() {
                        hidden_items_removed += 1;
                    }
                }
            }
        }
        if doc.trailer.remove(b"Info").is_some() {
            hidden_items_removed += 1;
        }
        if let Ok(cat) = doc.catalog_mut() {
            for key in [
                b"Metadata".as_slice(),
                b"OpenAction".as_slice(),
                b"AA".as_slice(),
                b"AcroForm".as_slice(),
                b"JavaScript".as_slice(),
                b"JS".as_slice(),
                b"Names".as_slice(),
            ] {
                if cat.remove(key).is_some() {
                    hidden_items_removed += 1;
                }
            }
        }
        hidden_items_removed += doc.prune_objects().len();
    }

    on_progress(96, "Enregistrement du PDF censuré...".into());
    let out_bytes = save_pdf(&mut doc, output_path)?;
    Ok(RedactReport {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: out_bytes,
        terms_redacted,
        hidden_items_removed,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignOptions {
    pub signer_name: String,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub page_scope: String, // last | all
    pub position: String,   // bottom_right | bottom_left
    pub signature_png_base64: String,
}

fn decode_base64_str(input: &str) -> AppResult<Vec<u8>> {
    let payload = input
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(input)
        .trim();
    if payload.is_empty() {
        return Err(AppError::Validation(
            "dessinez votre signature avant de valider".into(),
        ));
    }
    let mut out = Vec::with_capacity((payload.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for byte in payload.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            break;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => {
                return Err(AppError::Validation(
                    "données image signature base64 invalides".into(),
                ))
            }
        };
        buf = (buf << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Stamps a handwritten signature PNG cartridge and SHA-256 verification footer onto a PDF.
pub fn sign_pdf<F>(
    input: &Path,
    output_path: &Path,
    opts: &SignOptions,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<u64>
where
    F: FnMut(u8, String),
{
    let signer = opts.signer_name.trim();
    if signer.is_empty() {
        return Err(AppError::Validation(
            "saisissez le nom du signataire".into(),
        ));
    }

    on_progress(15, "Validation de la signature & calcul SHA-256...".into());
    let png_bytes = decode_base64_str(&opts.signature_png_base64)?;
    let _img_check = image::load_from_memory(&png_bytes)
        .map_err(|e| AppError::Validation(format!("image signature PNG invalide : {e}")))?;

    let raw_pdf = std::fs::read(input)?;
    let digest_hex = hex::encode(Sha256::digest(&raw_pdf));
    let short_hash = &digest_hex[..16];
    let stamp_date = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();

    let mut doc = load_pdf(input)?;
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    if pages.is_empty() {
        return Err(AppError::Processing("document PDF vide".into()));
    }

    let targets: Vec<(u32, ObjectId)> = if opts.page_scope == "all" {
        pages
    } else {
        vec![*pages.last().expect("non-empty pages")]
    };
    let total = targets.len();

    for (idx, (page_num, page_id)) in targets.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let box_rect = get_page_box(&doc, *page_id);
        let box_w = 195.0f32;
        let box_h = 84.0f32;
        let x0 = if opts.position == "bottom_left" {
            box_rect[0] + 32.0
        } else {
            (box_rect[2] - box_w - 32.0).max(box_rect[0] + 20.0)
        };
        let y0 = box_rect[1] + 28.0;

        ensure_helvetica_font(&mut doc, *page_id, b"FSig")?;

        let line1 = escape_pdf_str(&format!("Signe par {signer}"));
        let mut sub_parts = vec![stamp_date.clone()];
        if let Some(r) = opts
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            sub_parts.push(r.to_string());
        }
        if let Some(l) = opts
            .location
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            sub_parts.push(l.to_string());
        }
        let line2 = escape_pdf_str(&sub_parts.join(" · "));
        let line3 = escape_pdf_str(&format!("SHA-256: {short_hash}..."));

        let ops = format!(
            "q 0.96 0.97 0.99 rg 0.72 0.75 0.82 RG 0.8 w {x0:.2} {y0:.2} {box_w:.2} {box_h:.2} re B \
             0.10 0.12 0.16 rg BT /FSig 8.5 Tf {tx:.2} {ty1:.2} Td ({line1}) Tj ET \
             0.35 0.38 0.44 rg BT /FSig 7 Tf {tx:.2} {ty2:.2} Td ({line2}) Tj ET \
             0.45 0.48 0.54 rg BT /FSig 6.5 Tf {tx:.2} {ty3:.2} Td ({line3}) Tj ET Q\n",
            tx = x0 + 8.0,
            ty1 = y0 + 24.0,
            ty2 = y0 + 14.0,
            ty3 = y0 + 5.5,
        );
        append_page_content(&mut doc, *page_id, ops.into_bytes())?;

        let img_stream = lopdf::xobject::image_from(png_bytes.clone()).map_err(|e| {
            AppError::Processing(format!("insertion image signature échouée : {e}"))
        })?;
        doc.insert_image(
            *page_id,
            img_stream,
            (x0 + 8.0, y0 + 34.0),
            (box_w - 16.0, 44.0),
        )
        .map_err(|e| AppError::Processing(format!("incrustation signature échouée : {e}")))?;

        let pct = (30 + ((idx + 1) * 60) / total.max(1)) as u8;
        on_progress(pct, format!("Signature page {page_num}"));
    }

    on_progress(95, "Enregistrement du PDF signé...".into());
    save_pdf(&mut doc, output_path)
}
