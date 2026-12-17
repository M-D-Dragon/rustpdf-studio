pub mod audit;
pub mod convert;
pub mod inspect;
pub mod ops;

use crate::errors::{AppError, AppResult};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::collections::BTreeSet;
use std::path::Path;

/// Parses human page ranges like `"1-3, 5, 8-10"` (1-based inclusive) into sorted/ordered page numbers.
pub fn parse_page_spec(spec: &str, total_pages: u32) -> AppResult<Vec<u32>> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok((1..=total_pages).collect());
    }
    let mut pages = Vec::new();
    for part in trimmed.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((a, b)) = token.split_once('-') {
            let start: u32 = a
                .trim()
                .parse()
                .map_err(|_| AppError::Validation(format!("numéro de page invalide : {a}")))?;
            let end: u32 = b
                .trim()
                .parse()
                .map_err(|_| AppError::Validation(format!("numéro de page invalide : {b}")))?;
            if start == 0 || end == 0 || start > end || end > total_pages {
                return Err(AppError::Validation(format!(
                    "plage hors limites ({start}-{end} sur {total_pages} pages)"
                )));
            }
            for p in start..=end {
                pages.push(p);
            }
        } else {
            let p: u32 = token
                .parse()
                .map_err(|_| AppError::Validation(format!("numéro de page invalide : {token}")))?;
            if p == 0 || p > total_pages {
                return Err(AppError::Validation(format!(
                    "page {p} hors limites (1..={total_pages})"
                )));
            }
            pages.push(p);
        }
    }
    if pages.is_empty() {
        return Err(AppError::Validation("aucune page sélectionnée".into()));
    }
    Ok(pages)
}

/// Parses a set of unique page numbers from a page spec.
pub fn parse_unique_pages(spec: &str, total_pages: u32) -> AppResult<BTreeSet<u32>> {
    Ok(parse_page_spec(spec, total_pages)?.into_iter().collect())
}

pub fn load_pdf(path: &Path) -> AppResult<Document> {
    Document::load(path).map_err(|e| AppError::Processing(format!("lecture PDF échouée : {e}")))
}

pub fn save_pdf(doc: &mut Document, path: &Path) -> AppResult<u64> {
    doc.save(path)
        .map_err(|e| AppError::Processing(format!("écriture PDF échouée : {e}")))?;
    Ok(std::fs::metadata(path)?.len())
}

/// Saves unencrypted PDF with PDF 1.5 compressed Object Streams (`/ObjStm`) + XRef streams (`save_modern`),
/// falling back cleanly to classic save when needed.
pub fn save_pdf_modern(doc: &mut Document, path: &Path) -> AppResult<u64> {
    if doc.is_encrypted() {
        return save_pdf(doc, path);
    }
    let ok = {
        let file = std::fs::File::create(path)?;
        let mut writer = std::io::BufWriter::new(file);
        doc.save_modern(&mut writer).is_ok()
    };
    if ok {
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.len() > 0 {
                return Ok(meta.len());
            }
        }
    }
    save_pdf(doc, path)
}

/// Reads the effective `[x0, y0, x1, y1]` box (CropBox fallback MediaBox) for a page.
pub fn get_page_box(doc: &Document, page_id: ObjectId) -> [f32; 4] {
    let mut current = Some(page_id);
    while let Some(id) = current {
        if let Ok(dict) = doc.get_dictionary(id) {
            for key in [b"CropBox".as_slice(), b"MediaBox".as_slice()] {
                if let Ok(Object::Array(arr)) = dict.get(key) {
                    if arr.len() == 4 {
                        let vals: Vec<f32> = arr
                            .iter()
                            .filter_map(|o| match o {
                                Object::Real(r) => Some(*r),
                                Object::Integer(i) => Some(*i as f32),
                                _ => None,
                            })
                            .collect();
                        if vals.len() == 4 {
                            return [vals[0], vals[1], vals[2], vals[3]];
                        }
                    }
                }
            }
            current = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
        } else {
            break;
        }
    }
    [0.0, 0.0, 595.0, 842.0] // A4 default
}

/// Ensures a standard Helvetica Type1 font (`/F1`) exists on the given page resources.
pub fn ensure_helvetica_font(
    doc: &mut Document,
    page_id: ObjectId,
    font_key: &[u8],
) -> AppResult<()> {
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let res_id_opt = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Resources").ok())
        .and_then(|r| r.as_reference().ok());

    if let Some(res_id) = res_id_opt {
        let font_dict_ref = doc
            .get_dictionary(res_id)
            .ok()
            .and_then(|r| r.get(b"Font").ok())
            .and_then(|f| f.as_reference().ok());

        if let Some(fd_id) = font_dict_ref {
            if let Ok(fd) = doc.get_dictionary_mut(fd_id) {
                fd.set(font_key, Object::Reference(font_id));
                return Ok(());
            }
        }
        if let Ok(res_dict) = doc.get_dictionary_mut(res_id) {
            match res_dict.get_mut(b"Font") {
                Ok(Object::Dictionary(fd)) => {
                    fd.set(font_key, Object::Reference(font_id));
                }
                _ => {
                    res_dict.set(
                        "Font",
                        dictionary! {
                            String::from_utf8_lossy(font_key).to_string() => Object::Reference(font_id)
                        },
                    );
                }
            }
            return Ok(());
        }
    }

    if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
        match page_dict.get_mut(b"Resources") {
            Ok(Object::Dictionary(res_dict)) => match res_dict.get_mut(b"Font") {
                Ok(Object::Dictionary(fd)) => {
                    fd.set(font_key, Object::Reference(font_id));
                }
                _ => {
                    res_dict.set(
                        "Font",
                        dictionary! {
                            String::from_utf8_lossy(font_key).to_string() => Object::Reference(font_id)
                        },
                    );
                }
            },
            _ => {
                page_dict.set(
                    "Resources",
                    dictionary! {
                        "Font" => dictionary! {
                            String::from_utf8_lossy(font_key).to_string() => Object::Reference(font_id)
                        }
                    },
                );
            }
        }
    }
    Ok(())
}

/// Appends raw PDF drawing operations to a page's content stream.
pub fn append_page_content(
    doc: &mut Document,
    page_id: ObjectId,
    extra_ops: Vec<u8>,
) -> AppResult<()> {
    let stream_id = doc.add_object(Stream::new(dictionary! {}, extra_ops));
    let page = doc
        .get_dictionary_mut(page_id)
        .map_err(|e| AppError::Processing(e.to_string()))?;

    match page.get_mut(b"Contents") {
        Ok(Object::Array(arr)) => {
            arr.push(Object::Reference(stream_id));
        }
        Ok(Object::Reference(existing_id)) => {
            let first = *existing_id;
            page.set(
                "Contents",
                Object::Array(vec![Object::Reference(first), Object::Reference(stream_id)]),
            );
        }
        _ => {
            page.set("Contents", Object::Reference(stream_id));
        }
    }
    Ok(())
}

/// Helper for tests and blank page synthesis.
pub fn create_sample_pdf(page_texts: &[&str]) -> Document {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut kids = Vec::new();
    for text in page_texts {
        let escaped = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        let content = format!("BT /F1 18 Tf 72 720 Td ({escaped}) Tj ET");
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        kids.push(page_id.into());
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
    doc
}

#[cfg(test)]
mod tests {
    use super::convert::{images_to_pdf, pdf_to_images};
    use super::inspect::{export_pdf_text, inspect_pdf, update_metadata, PdfMetadata};
    use super::ops::{
        compress_pdf, estimate_pdf, merge_pdfs, organize_pdf, protect_pdf, split_pdf, stamp_pdf,
        unlock_pdf, StampOptions,
    };
    use super::*;
    use crate::jobs::CancelToken;
    use crate::storage::TempWorkspace;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    #[test]
    fn pdf_pipeline_end_to_end() {
        let base = std::env::temp_dir().join("rustpdf_pdf_tests");
        let ws = TempWorkspace::create(&base, "pdf").unwrap();

        let p1 = ws.child("a.pdf");
        let p2 = ws.child("b.pdf");
        let mut d1 = create_sample_pdf(&["Page Un", "Page Deux"]);
        let mut d2 = create_sample_pdf(&["Page Trois"]);
        save_pdf(&mut d1, &p1).unwrap();
        save_pdf(&mut d2, &p2).unwrap();

        let cancel = CancelToken::default();

        // 1. Merge
        let merged = ws.child("merged.pdf");
        let (_, count) =
            merge_pdfs(&[p1.clone(), p2.clone()], &merged, &cancel, |_, _| {}).unwrap();
        assert_eq!(count, 3);

        // 2. Split extract
        let split_dir = ws.child("split");
        std::fs::create_dir_all(&split_dir).unwrap();
        let extracted = split_pdf(
            &merged,
            &split_dir,
            "extract_single",
            "2-3",
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(extracted.len(), 1);
        let insp = inspect_pdf(Path::new(&extracted[0])).unwrap();
        assert_eq!(insp.page_count, 2);

        // 3. Organize (reverse + rotate + crop)
        let organized = ws.child("organized.pdf");
        let mut rots = BTreeMap::new();
        rots.insert(1, 90);
        organize_pdf(
            &merged,
            &organized,
            Some(vec![3, 1]),
            rots,
            Some([10.0, 10.0, 10.0, 10.0]),
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(inspect_pdf(&organized).unwrap().page_count, 2);

        // 4. Stamp + Compress
        let stamped = ws.child("stamped.pdf");
        stamp_pdf(
            &organized,
            &stamped,
            &StampOptions {
                page_numbers: true,
                number_position: Some("center".into()),
                watermark_text: Some("CONFIDENTIEL".into()),
                watermark_size: Some(36.0),
                custom_text: Some("RustPDF".into()),
                custom_x: None,
                custom_y: None,
                image_path: None,
                image_x: None,
                image_y: None,
                image_width: None,
                image_height: None,
            },
            &cancel,
            |_, _| {},
        )
        .unwrap();

        let compressed = ws.child("compressed.pdf");
        let rep = compress_pdf(&stamped, &compressed, |_, _| {}).unwrap();
        assert!(rep.compressed_bytes > 0);

        // 4b. Image-heavy PDF compression significantly reduces embedded raw image streams
        let heavy_img_path = ws.child("heavy.png");
        let mut raw_img = image::RgbImage::new(640, 480);
        for (x, y, px) in raw_img.enumerate_pixels_mut() {
            *px = image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]);
        }
        raw_img.save(&heavy_img_path).unwrap();
        let heavy_pdf = ws.child("heavy.pdf");
        images_to_pdf(&[heavy_img_path], &heavy_pdf, "a4", 5.0, &cancel, |_, _| {}).unwrap();
        let heavy_in_bytes = std::fs::metadata(&heavy_pdf).unwrap().len();
        let heavy_comp_pdf = ws.child("heavy_comp.pdf");
        let rep_heavy =
            super::ops::compress_pdf_with_level(&heavy_pdf, &heavy_comp_pdf, "strong", |_, _| {})
                .unwrap();
        assert!(rep_heavy.compressed_bytes < heavy_in_bytes);

        // 4c. PdfCraft-style Space Audit, Monochrome 1-bit Flate, & Faux-Redaction Audit
        let space = super::audit::audit_pdf_space(&heavy_pdf).unwrap();
        assert!(space.total_bytes > 0);
        assert!(space.categories.iter().any(|c| c.id == "images"));

        let bw_img_path = ws.child("bw_scan.png");
        let mut bw_img = image::GrayImage::new(600, 600);
        for (x, y, px) in bw_img.enumerate_pixels_mut() {
            *px = image::Luma([if (x + y) % 16 < 8 { 0 } else { 255 }]);
        }
        bw_img.save(&bw_img_path).unwrap();
        let dup_bw_pdf = ws.child("dup_bw.pdf");
        images_to_pdf(
            &[bw_img_path.clone(), bw_img_path],
            &dup_bw_pdf,
            "a4",
            5.0,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        let dup_comp_pdf = ws.child("dup_bw_opt.pdf");
        let rep_bw =
            super::ops::compress_pdf_with_level(&dup_bw_pdf, &dup_comp_pdf, "ultra", |_, _| {})
                .unwrap();
        assert!(rep_bw.deduped_objects >= 1 || rep_bw.monochrome_converted >= 1);
        assert!(rep_bw.compressed_bytes < std::fs::metadata(&dup_bw_pdf).unwrap().len());

        // 4d. Smart iLovePDF-style compression (recommended & extreme + ObjStm PDF 1.5)
        let smart_rec = ws.child("smart_recommended.pdf");
        let default_settings = crate::config::AppSettings::default_with_dirs(ws.path());
        let rep_rec = super::ops::compress_pdf_smart(
            &heavy_pdf,
            &smart_rec,
            "recommended",
            "native",
            &default_settings,
            |_, _| {},
        )
        .unwrap();
        assert!(rep_rec.compressed_bytes < heavy_in_bytes);
        assert!(!rep_rec.engine_used.is_empty());

        let smart_ext = ws.child("smart_extreme.pdf");
        let rep_ext = super::ops::compress_pdf_smart(
            &heavy_pdf,
            &smart_ext,
            "extreme",
            "auto",
            &default_settings,
            |_, _| {},
        )
        .unwrap();
        assert!(rep_ext.compressed_bytes < heavy_in_bytes);
        assert!(!load_pdf(&smart_ext).unwrap().get_pages().is_empty());

        // Faux redaction detection: draw black box over existing page text without removing text
        let faux_pdf = ws.child("faux_redact.pdf");
        let mut fdoc = create_sample_pdf(&["SecretConfidentiel123"]);
        let fid = *fdoc.get_pages().values().next().unwrap();
        append_page_content(
            &mut fdoc,
            fid,
            b"q 0 0 0 rg 70 715 180 24 re f Q\n".to_vec(),
        )
        .unwrap();
        save_pdf(&mut fdoc, &faux_pdf).unwrap();
        let faux_rep = super::audit::audit_faux_redactions(&faux_pdf).unwrap();
        assert!(!faux_rep.is_clean);
        assert!(faux_rep.findings.iter().any(|f| f.kind == "covered-text"));

        // 5. Metadata & text export
        let meta_out = ws.child("meta.pdf");
        update_metadata(
            &compressed,
            &meta_out,
            &PdfMetadata {
                title: "Rapport Studio".into(),
                author: "Antigravity".into(),
                subject: "".into(),
                keywords: "rust,pdf".into(),
                creator: "RustPDF Studio".into(),
                producer: "RustPDF Studio".into(),
            },
            false,
        )
        .unwrap();
        assert_eq!(
            inspect_pdf(&meta_out).unwrap().metadata.title,
            "Rapport Studio"
        );

        let md_out = ws.child("out.md");
        let (_, preview) = export_pdf_text(&merged, &md_out, "md", "all").unwrap();
        assert!(preview.contains("Page 1"));

        // 6. PDF -> Images (hayro) -> PDF
        let img_dir = ws.child("imgs");
        std::fs::create_dir_all(&img_dir).unwrap();
        let imgs = pdf_to_images(&merged, &img_dir, "png", 72.0, "1", &cancel, |_, _| {}).unwrap();
        assert_eq!(imgs.len(), 1);
        assert!(Path::new(&imgs[0]).exists());

        // 6b. Expanded image & vector formats (JPEG, WebP, TIFF, BMP, SVG) + JSON/RTF exports
        for fmt in ["jpg", "webp", "tiff", "bmp", "svg"] {
            let exported =
                pdf_to_images(&merged, &img_dir, fmt, 72.0, "1", &cancel, |_, _| {}).unwrap();
            assert_eq!(exported.len(), 1);
            assert!(Path::new(&exported[0]).exists());
        }
        let svg_content = std::fs::read_to_string(img_dir.join("merged_p001.svg")).unwrap();
        assert!(svg_content.contains("<svg") && svg_content.contains("data:image/png;base64,"));

        let webp_pdf = ws.child("from_multi_fmt.pdf");
        let (_, multi_pages) = images_to_pdf(
            &[
                img_dir.join("merged_p001.jpg"),
                img_dir.join("merged_p001.webp"),
                img_dir.join("merged_p001.tiff"),
                img_dir.join("merged_p001.bmp"),
            ],
            &webp_pdf,
            "a4",
            12.0,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(multi_pages, 4);

        let labeled_pdf = ws.child("labeled_rot.pdf");
        let cfgs = vec![convert::ImagePageConfig {
            rotate_deg: Some(90),
            label: Some("Page 1 — Photo éditée".into()),
        }];
        let (_, lbl_pages) = convert::images_to_pdf_configured(
            &[img_dir.join("merged_p001.png")],
            &cfgs,
            &labeled_pdf,
            "a4",
            20.0,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(lbl_pages, 1);
        assert!(load_pdf(&labeled_pdf)
            .unwrap()
            .extract_text(&[1])
            .unwrap_or_default()
            .contains("Page 1"));

        let json_out = ws.child("out.json");
        let (_, json_pv) = export_pdf_text(&merged, &json_out, "json", "all").unwrap();
        assert!(json_pv.contains("\"pages\""));
        let rtf_out = ws.child("out.rtf");
        let (_, rtf_pv) = export_pdf_text(&merged, &rtf_out, "rtf", "all").unwrap();
        assert!(rtf_pv.starts_with("{\\rtf1"));

        let from_img_pdf = ws.child("from_img.pdf");
        let (_, img_pages) = images_to_pdf(
            &[PathBuf::from(&imgs[0])],
            &from_img_pdf,
            "a4",
            20.0,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(img_pages, 1);
        assert_eq!(inspect_pdf(&from_img_pdf).unwrap().page_count, 1);

        // 7. Estimate + AES-128 Protect & Unlock + Safe In-Place Replace
        let est =
            estimate_pdf(std::slice::from_ref(&merged), "pdf.compress", 150.0, "png").unwrap();
        assert_eq!(est.total_pages, 3);

        let protected = ws.child("protected.pdf");
        protect_pdf(&from_img_pdf, &protected, "secret123", "owner123").unwrap();
        let locked_doc = load_pdf(&protected).unwrap();
        assert!(locked_doc.is_encrypted());

        let unlocked = ws.child("unlocked.pdf");
        unlock_pdf(&protected, &unlocked, "secret123").unwrap();
        let unlocked_doc = load_pdf(&unlocked).unwrap();
        assert!(!unlocked_doc.is_encrypted());

        let target_in = ws.child("replace_target.pdf");
        std::fs::copy(&from_img_pdf, &target_in).unwrap();
        let bytes =
            crate::storage::commit_output_replacing(&unlocked, &target_in, &target_in, true)
                .unwrap();
        assert!(bytes > 0);
        assert!(target_in.exists());

        // 8. Physical Redaction + Handwritten Signature PNG
        let secret_pdf = ws.child("secret.pdf");
        let mut sdoc = create_sample_pdf(&["Contrat secret IBAN FR76123456 avec Jean Dupont"]);
        sdoc.trailer.set(
            "Info",
            dictionary! { "Author" => Object::string_literal("LeakAuthor") },
        );
        save_pdf(&mut sdoc, &secret_pdf).unwrap();

        let redacted = ws.child("redacted.pdf");
        let rep = ops::redact_pdf(
            &secret_pdf,
            &redacted,
            &["FR76123456".into(), "Jean Dupont".into()],
            "[CENSURE]",
            true,
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(rep.terms_redacted, 2);
        assert!(rep.hidden_items_removed >= 1);

        let txt_out = ws.child("redacted.txt");
        let (_, clean_txt) = export_pdf_text(&redacted, &txt_out, "txt", "all").unwrap();
        assert!(!clean_txt.contains("FR76123456"));
        assert!(!clean_txt.contains("Jean Dupont"));
        assert!(clean_txt.contains("[CENSURE]"));

        // Sign PDF with real in-memory generated PNG signature
        let sig_buf = image::RgbaImage::from_pixel(40, 20, image::Rgba([20, 40, 140, 255]));
        let sig_png = ws.child("sig.png");
        sig_buf.save(&sig_png).unwrap();
        let png_bytes = std::fs::read(&sig_png).unwrap();
        let b64 = encode_test_b64(&png_bytes);
        let signed = ws.child("signed.pdf");
        let signed_bytes = ops::sign_pdf(
            &redacted,
            &signed,
            &ops::SignOptions {
                signer_name: "Alice Martin".into(),
                reason: Some("Validation".into()),
                location: Some("Paris".into()),
                page_scope: "last".into(),
                position: "bottom_right".into(),
                signature_png_base64: format!("data:image/png;base64,{b64}"),
            },
            &cancel,
            |_, _| {},
        )
        .unwrap();
        assert!(signed_bytes > rep.output_bytes);
    }

    fn encode_test_b64(bytes: &[u8]) -> String {
        const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
            let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TBL[((n >> 18) & 63) as usize] as char);
            out.push(TBL[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 {
                TBL[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TBL[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    }
}
