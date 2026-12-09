use super::{push_wrapped_lines, render_styled_lines_pdf, OfficeConversionResult};
use crate::config::AppSettings;
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::modules::pdf::convert::pdf_to_images;
use crate::modules::pdf::inspect::export_pdf_text;
use crate::modules::pdf::load_pdf;
use crate::storage::TempWorkspace;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn xml_escape_clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let valid_ctrl = matches!(ch, '\t' | '\n' | '\r');
        if (ch as u32) < 0x20 && !valid_ctrl {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn excel_col_name(mut idx: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (idx % 26) as u8) as char);
        if idx < 26 {
            break;
        }
        idx = idx / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn split_pdf_line_to_cells(line: &str) -> Vec<String> {
    if line.contains('\t') {
        return line.split('\t').map(|s| s.trim().to_string()).collect();
    }
    if line.contains(';') {
        return line.split(';').map(|s| s.trim().to_string()).collect();
    }
    // Split on 2+ consecutive whitespace characters to preserve aligned PDF table columns
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut spaces = 0usize;
    for ch in line.chars() {
        if ch == ' ' {
            spaces += 1;
        } else {
            if spaces >= 2 && !cur.is_empty() {
                cols.push(cur.trim().to_string());
                cur.clear();
            } else if spaces > 0 && !cur.is_empty() {
                cur.push(' ');
            }
            spaces = 0;
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        cols.push(cur.trim().to_string());
    }
    if cols.is_empty() {
        vec![line.trim().to_string()]
    } else {
        cols
    }
}

/// Converts a PDF natively in Rust to a valid OOXML `.xlsx` workbook (with column detection).
pub fn pdf_to_xlsx_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(AppError::Processing("document PDF sans page".into()));
    }

    let mut sheet_rows: Vec<Vec<String>> = vec![vec![
        "Page".into(),
        "Ligne".into(),
        "Colonne 1".into(),
        "Colonne 2".into(),
        "Colonne 3".into(),
    ]];

    for page_num in pages.keys() {
        let text = doc.extract_text(&[*page_num]).unwrap_or_default();
        for (line_idx, raw_line) in text.lines().enumerate() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut row = vec![page_num.to_string(), (line_idx + 1).to_string()];
            row.extend(split_pdf_line_to_cells(trimmed));
            sheet_rows.push(row);
        }
    }

    let mut rows_xml = String::new();
    for (r_idx, row) in sheet_rows.iter().enumerate() {
        let r_num = r_idx + 1;
        rows_xml.push_str(&format!("<row r=\"{r_num}\">"));
        for (c_idx, val) in row.iter().enumerate() {
            let cell_ref = format!("{}{r_num}", excel_col_name(c_idx));
            let clean = xml_escape_clean(val);
            rows_xml.push_str(&format!(
                "<c r=\"{cell_ref}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{clean}</t></is></c>"
            ));
        }
        rows_xml.push_str("</row>\n");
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
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#,
    )?;

    zw.start_file("_rels/.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#,
    )?;

    zw.start_file("xl/_rels/workbook.xml.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#,
    )?;

    zw.start_file("xl/workbook.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="PDF Export" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#,
    )?;

    zw.start_file("xl/styles.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts>
  <fills count="1"><fill><patternFill patternType="none"/></fill></fills>
  <borders count="1"><border/></borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>
</styleSheet>"#,
    )?;

    let sheet_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n<sheetData>\n{rows_xml}</sheetData>\n</worksheet>"
    );
    zw.start_file("xl/worksheets/sheet1.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(sheet_xml.as_bytes())?;
    zw.finish()
        .map_err(|e| AppError::Processing(e.to_string()))?;

    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (OOXML XLSX)".into(),
        notes: Some(format!(
            "{} ligne(s) exportées dans le classeur Excel avec découpage intelligent des colonnes.",
            sheet_rows.len().saturating_sub(1)
        )),
    })
}

/// Converts a PDF natively in Rust to a valid PowerPoint `.pptx` presentation (1 slide per rendered page).
pub fn pdf_to_pptx_native(
    input: &Path,
    output_path: &Path,
    settings: &AppSettings,
) -> AppResult<OfficeConversionResult> {
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "pptx_vis")?;
    let cancel = CancelToken::default();
    let img_paths = pdf_to_images(input, ws.path(), "png", 144.0, "all", &cancel, |_, _| {})?;
    if img_paths.is_empty() {
        return Err(AppError::Processing(
            "aucune page rendue pour PowerPoint".into(),
        ));
    }

    let slide_w: u64 = 12_192_000; // 16:9 widescreen (13.33 in)
    let slide_h: u64 = 6_858_000; // 7.5 in

    let file = File::create(output_path)?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default();

    let mut ct_overrides = String::from(
        "  <Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/>\n  <Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/>\n  <Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/>\n  <Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>\n",
    );
    let mut pres_rels = String::from(
        "  <Relationship Id=\"rIdM1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>\n",
    );
    let mut sld_id_lst = String::new();

    for (idx, img_path) in img_paths.iter().enumerate() {
        let num = idx + 1;
        let slide_id_num = 256 + idx;
        ct_overrides.push_str(&format!(
            "  <Override PartName=\"/ppt/slides/slide{num}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>\n"
        ));
        pres_rels.push_str(&format!(
            "  <Relationship Id=\"rIdS{num}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{num}.xml\"/>\n"
        ));
        sld_id_lst.push_str(&format!(
            "    <p:sldId id=\"{slide_id_num}\" r:id=\"rIdS{num}\"/>\n"
        ));

        let img_bytes = std::fs::read(img_path)?;
        let (px_w, px_h) = image::image_dimensions(img_path).unwrap_or((1240, 1754));
        let ratio = (slide_w as f64 / px_w.max(1) as f64).min(slide_h as f64 / px_h.max(1) as f64);
        let cx = ((px_w as f64) * ratio).round() as u64;
        let cy = ((px_h as f64) * ratio).round() as u64;
        let off_x = (slide_w.saturating_sub(cx)) / 2;
        let off_y = (slide_h.saturating_sub(cy)) / 2;

        zw.start_file(format!("ppt/media/slide_{num}.png"), opts)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        zw.write_all(&img_bytes)?;

        let slide_rels = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n  <Relationship Id=\"rIdLayout\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\n  <Relationship Id=\"rIdImg\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/slide_{num}.png\"/>\n</Relationships>"
        );
        zw.start_file(format!("ppt/slides/_rels/slide{num}.xml.rels"), opts)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        zw.write_all(slide_rels.as_bytes())?;

        let slide_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\n  <p:cSld>\n    <p:spTree>\n      <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\n      <p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>\n      <p:pic>\n        <p:nvPicPr><p:cNvPr id=\"2\" name=\"Page {num}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\n        <p:blipFill><a:blip r:embed=\"rIdImg\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>\n        <p:spPr><a:xfrm><a:off x=\"{off_x}\" y=\"{off_y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\n      </p:pic>\n    </p:spTree>\n  </p:cSld>\n</p:sld>"
        );
        zw.start_file(format!("ppt/slides/slide{num}.xml"), opts)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        zw.write_all(slide_xml.as_bytes())?;
    }

    let content_types = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n  <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n  <Default Extension=\"xml\" ContentType=\"application/xml\"/>\n  <Default Extension=\"png\" ContentType=\"image/png\"/>\n{ct_overrides}</Types>"
    );
    zw.start_file("[Content_Types].xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(content_types.as_bytes())?;

    zw.start_file("_rels/.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#,
    )?;

    let pres_rels_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n{pres_rels}</Relationships>"
    );
    zw.start_file("ppt/_rels/presentation.xml.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(pres_rels_xml.as_bytes())?;

    let pres_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\n  <p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rIdM1\"/></p:sldMasterIdLst>\n  <p:sldIdLst>\n{sld_id_lst}  </p:sldIdLst>\n  <p:sldSz cx=\"{slide_w}\" cy=\"{slide_h}\"/>\n  <p:notesSz cx=\"6858000\" cy=\"9144000\"/>\n</p:presentation>"
    );
    zw.start_file("ppt/presentation.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(pres_xml.as_bytes())?;

    zw.start_file("ppt/slideMasters/_rels/slideMaster1.xml.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#,
    )?;

    zw.start_file("ppt/slideMasters/slideMaster1.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>"#,
    )?;

    zw.start_file("ppt/slideLayouts/_rels/slideLayout1.xml.rels", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#,
    )?;

    zw.start_file("ppt/slideLayouts/slideLayout1.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank">
  <p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
</p:sldLayout>"#,
    )?;

    zw.start_file("ppt/theme/theme1.xml", opts)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="RustPDF">
  <a:themeElements>
    <a:clrScheme name="RustPDF">
      <a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="1F2937"/></a:dk2><a:lt2><a:srgbClr val="F3F4F6"/></a:lt2>
      <a:accent1><a:srgbClr val="EA580C"/></a:accent1><a:accent2><a:srgbClr val="0EA5E9"/></a:accent2>
      <a:accent3><a:srgbClr val="10B981"/></a:accent3><a:accent4><a:srgbClr val="F59E0B"/></a:accent4>
      <a:accent5><a:srgbClr val="6366F1"/></a:accent5><a:accent6><a:srgbClr val="EC4899"/></a:accent6>
      <a:hlink><a:srgbClr val="2563EB"/></a:hlink><a:folHlink><a:srgbClr val="7C3AED"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="RustPDF"><a:majorFont><a:latin typeface="Calibri"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme>
    <a:fmtScheme name="RustPDF"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"/></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme>
  </a:themeElements>
</a:theme>"#,
    )?;

    zw.finish()
        .map_err(|e| AppError::Processing(e.to_string()))?;
    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (hayro → PPTX)".into(),
        notes: Some(format!(
            "{} diapositive(s) 16:9 haute fidélité générée(s) localement sans PowerPoint.",
            img_paths.len()
        )),
    })
}

/// Converts a PDF natively in Rust to a valid `.epub` ebook.
pub fn pdf_to_epub_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(AppError::Processing("document PDF sans page".into()));
    }
    let title = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document PDF");

    let file = File::create(output_path)?;
    let mut zw = ZipWriter::new(file);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default();

    zw.start_file("mimetype", stored)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(b"application/epub+zip")?;

    zw.start_file("META-INF/container.xml", deflated)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
    )?;

    let mut manifest = String::new();
    let mut spine = String::new();
    let mut page_count = 0usize;

    for (idx, page_num) in pages.keys().enumerate() {
        let num = idx + 1;
        page_count += 1;
        let text = doc.extract_text(&[*page_num]).unwrap_or_default();
        let mut paras = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                paras.push_str(&format!("<p>{}</p>\n", xml_escape_clean(trimmed)));
            }
        }
        if paras.is_empty() {
            paras.push_str("<p>(Page sans texte extractible)</p>");
        }
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"fr\">\n<head><title>Page {num}</title></head>\n<body>\n<h2>Page {num}</h2>\n{paras}</body>\n</html>"
        );
        zw.start_file(format!("OEBPS/page_{num}.xhtml"), deflated)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        zw.write_all(xhtml.as_bytes())?;

        manifest.push_str(&format!(
            "    <item id=\"p{num}\" href=\"page_{num}.xhtml\" media-type=\"application/xhtml+xml\"/>\n"
        ));
        spine.push_str(&format!("    <itemref idref=\"p{num}\"/>\n"));
    }

    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"2.0\" unique-identifier=\"BookId\">\n  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n    <dc:title>{}</dc:title>\n    <dc:language>fr</dc:language>\n    <dc:identifier id=\"BookId\">urn:uuid:rustpdf-epub-export</dc:identifier>\n  </metadata>\n  <manifest>\n{manifest}  </manifest>\n  <spine>\n{spine}  </spine>\n</package>",
        xml_escape_clean(title)
    );
    zw.start_file("OEBPS/content.opf", deflated)
        .map_err(|e| AppError::Processing(e.to_string()))?;
    zw.write_all(opf.as_bytes())?;
    zw.finish()
        .map_err(|e| AppError::Processing(e.to_string()))?;

    let bytes = std::fs::metadata(output_path)?.len();
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: "Moteur natif Rust (EPUB ZIP)".into(),
        notes: Some(format!(
            "{page_count} chapitre(s) XHTML intégrés dans le livre EPUB."
        )),
    })
}

/// Converts a PDF natively in Rust to `.json`, `.rtf`, `.html`, `.md`, or `.txt`.
pub fn pdf_to_structured_text_native(
    input: &Path,
    output_path: &Path,
    format: &str,
) -> AppResult<OfficeConversionResult> {
    let (bytes, _) = export_pdf_text(input, output_path, format, "all")?;
    Ok(OfficeConversionResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: bytes,
        engine_used: format!("Moteur natif Rust (PDF → {})", format.to_ascii_uppercase()),
        notes: Some("Export natif structuré sans dépendance externe.".into()),
    })
}

/// Converts HTML (`.html`/`.htm`) to a clean paginated A4 PDF natively in Rust.
pub fn html_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let raw = std::fs::read_to_string(input)?;
    let lines = html_to_styled_lines(&raw);
    if lines.is_empty() {
        return Err(AppError::Validation(
            "aucun contenu textuel exploitable trouvé dans le HTML".into(),
        ));
    }
    render_styled_lines_pdf(
        &lines,
        output_path,
        "Moteur natif Rust (HTML → lopdf)",
        "Conversion HTML vers PDF paginé A4 sans navigateur ni dépendance externe.",
    )
}

/// Converts JSON / XML / Log plain files to formatted paginated A4 PDF natively in Rust.
pub fn json_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let raw = std::fs::read_to_string(input)?;
    if raw.trim().is_empty() {
        return Err(AppError::Validation("le fichier source est vide".into()));
    }
    let formatted = match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(val) => serde_json::to_string_pretty(&val).unwrap_or(raw.clone()),
        Err(_) => raw,
    };
    let title = input
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Document");
    let mut lines: Vec<(f32, String)> =
        vec![(15.0, format!("Document : {title}")), (10.0, String::new())];
    for line in formatted.lines() {
        if line.trim().is_empty() {
            lines.push((9.5, String::new()));
        } else {
            push_wrapped_lines(&mut lines, line, 90, 9.5);
        }
    }
    render_styled_lines_pdf(
        &lines,
        output_path,
        "Moteur natif Rust (JSON/Texte → lopdf)",
        "Mise en page structurée A4 générée localement.",
    )
}

/// Converts an `.rtf` file natively in Rust to a paginated A4 PDF.
pub fn rtf_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let raw = std::fs::read_to_string(input)?;
    let plain = strip_rtf_to_text(&raw);
    if plain.trim().is_empty() {
        return Err(AppError::Validation(
            "aucun texte extractible dans le document RTF".into(),
        ));
    }
    let mut lines: Vec<(f32, String)> = Vec::new();
    for line in plain.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            lines.push((10.5, String::new()));
        } else {
            push_wrapped_lines(&mut lines, trimmed, 84, 10.5);
        }
    }
    render_styled_lines_pdf(
        &lines,
        output_path,
        "Moteur natif Rust (RTF → lopdf)",
        "Conversion RTF → PDF locale sans suite bureautique externe.",
    )
}

/// Converts an `.epub` archive natively in Rust to a paginated A4 PDF.
pub fn epub_to_pdf_native(input: &Path, output_path: &Path) -> AppResult<OfficeConversionResult> {
    let file = File::open(input)?;
    let mut zip = ZipArchive::new(file)
        .map_err(|e| AppError::Processing(format!("archive EPUB illisible : {e}")))?;

    let mut chapter_names: Vec<String> = Vec::new();
    for i in 0..zip.len() {
        if let Ok(entry) = zip.by_index(i) {
            let Ok(cow_name) = entry.name() else {
                continue;
            };
            let name = cow_name.into_owned();
            let low = name.to_ascii_lowercase();
            if (low.ends_with(".xhtml") || low.ends_with(".html") || low.ends_with(".htm"))
                && !low.contains("nav.xhtml")
                && !low.contains("toc.")
            {
                chapter_names.push(name);
            }
        }
    }
    chapter_names.sort();
    if chapter_names.is_empty() {
        return Err(AppError::Validation(
            "aucun chapitre XHTML trouvé dans l'archive EPUB".into(),
        ));
    }

    let mut all_lines: Vec<(f32, String)> = Vec::new();
    for name in chapter_names {
        let mut html = String::new();
        if let Ok(mut entry) = zip.by_name(&name) {
            let _ = entry.read_to_string(&mut html);
        }
        let chapter_lines = html_to_styled_lines(&html);
        if !chapter_lines.is_empty() {
            all_lines.extend(chapter_lines);
            all_lines.push((14.0, String::new()));
        }
    }

    if all_lines.is_empty() {
        return Err(AppError::Validation(
            "l'EPUB ne contient aucun texte lisible".into(),
        ));
    }

    render_styled_lines_pdf(
        &all_lines,
        output_path,
        "Moteur natif Rust (EPUB → lopdf)",
        "Conversion EPUB → PDF paginé A4 effectuée localement.",
    )
}

/// Converts `.xlsx` or `.ods` spreadsheets to PDF natively in Rust when LibreOffice is absent.
pub fn spreadsheet_to_pdf_native(
    input: &Path,
    output_path: &Path,
) -> AppResult<OfficeConversionResult> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut lines: Vec<(f32, String)> = Vec::new();
    let file = File::open(input)?;
    let mut zip = ZipArchive::new(file).map_err(|_| {
        AppError::Validation(
            "le format binaire hérité (.xls) nécessite LibreOffice ; utilisez .xlsx ou .ods pour le mode 100% natif Rust"
                .into(),
        )
    })?;

    if ext == "ods" {
        let mut content = String::new();
        let mut entry = zip
            .by_name("content.xml")
            .map_err(|_| AppError::Processing("content.xml introuvable dans l'ODS".into()))?;
        entry.read_to_string(&mut content)?;
        for row_chunk in content.split("<table:table-row").skip(1) {
            let end = row_chunk
                .find("</table:table-row>")
                .unwrap_or(row_chunk.len());
            let row_xml = &row_chunk[..end];
            let cells = extract_xml_tag_texts(row_xml, "text:p");
            let joined = cells.join("  |  ");
            if !joined.trim().is_empty() {
                push_wrapped_lines(&mut lines, joined.trim(), 92, 9.5);
            }
        }
    } else {
        let shared = read_xlsx_shared_strings(&mut zip);
        let mut sheets: Vec<String> = (0..zip.len())
            .filter_map(|i| {
                zip.by_index(i)
                    .ok()
                    .and_then(|e| e.name().ok().map(|s| s.into_owned()))
            })
            .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
            .collect();
        sheets.sort();
        if sheets.is_empty() {
            return Err(AppError::Validation(
                "aucune feuille de calcul trouvée dans le fichier XLSX".into(),
            ));
        }
        for (idx, sheet_name) in sheets.iter().enumerate() {
            lines.push((14.0, format!("Feuille {}", idx + 1)));
            let mut xml = String::new();
            if let Ok(mut entry) = zip.by_name(sheet_name) {
                let _ = entry.read_to_string(&mut xml);
            }
            for row_chunk in xml.split("<row ").skip(1) {
                let end = row_chunk.find("</row>").unwrap_or(row_chunk.len());
                let row_xml = &row_chunk[..end];
                let row_vals = extract_xlsx_row_cells(row_xml, &shared);
                let joined = row_vals.join("  |  ");
                if !joined.trim().is_empty() {
                    push_wrapped_lines(&mut lines, joined.trim(), 92, 9.5);
                }
            }
            lines.push((10.0, String::new()));
        }
    }

    if lines.is_empty() {
        return Err(AppError::Validation(
            "aucune cellule lisible trouvée dans le classeur".into(),
        ));
    }

    render_styled_lines_pdf(
        &lines,
        output_path,
        "Moteur natif Rust (XLSX/ODS → lopdf)",
        "Conversion tableur vers PDF sans LibreOffice (extraction des feuilles et cellules).",
    )
}

/// Converts `.pptx` or `.odp` presentations to PDF natively in Rust when LibreOffice is absent.
pub fn presentation_to_pdf_native(
    input: &Path,
    output_path: &Path,
) -> AppResult<OfficeConversionResult> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let file = File::open(input)?;
    let mut zip = ZipArchive::new(file).map_err(|_| {
        AppError::Validation(
            "le format binaire hérité (.ppt) nécessite LibreOffice ; utilisez .pptx ou .odp pour le mode 100% natif Rust"
                .into(),
        )
    })?;

    let mut lines: Vec<(f32, String)> = Vec::new();
    if ext == "odp" {
        let mut content = String::new();
        let mut entry = zip
            .by_name("content.xml")
            .map_err(|_| AppError::Processing("content.xml introuvable dans l'ODP".into()))?;
        entry.read_to_string(&mut content)?;
        for (idx, slide_chunk) in content.split("<draw:page ").skip(1).enumerate() {
            let end = slide_chunk
                .find("</draw:page>")
                .unwrap_or(slide_chunk.len());
            let texts = extract_xml_tag_texts(&slide_chunk[..end], "text:p");
            lines.push((14.0, format!("Diapositive {}", idx + 1)));
            for t in texts {
                if !t.trim().is_empty() {
                    push_wrapped_lines(&mut lines, t.trim(), 82, 10.5);
                }
            }
            lines.push((10.0, String::new()));
        }
    } else {
        let mut slides: Vec<(u32, String)> = (0..zip.len())
            .filter_map(|i| {
                zip.by_index(i)
                    .ok()
                    .and_then(|e| e.name().ok().map(|s| s.into_owned()))
            })
            .filter_map(|name| {
                if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
                    let num = name
                        .trim_start_matches("ppt/slides/slide")
                        .trim_end_matches(".xml")
                        .parse::<u32>()
                        .ok()?;
                    Some((num, name))
                } else {
                    None
                }
            })
            .collect();
        slides.sort_by_key(|(n, _)| *n);

        if slides.is_empty() {
            return Err(AppError::Validation(
                "aucune diapositive trouvée dans ce PPTX".into(),
            ));
        }

        for (num, slide_name) in slides {
            let mut xml = String::new();
            if let Ok(mut entry) = zip.by_name(&slide_name) {
                let _ = entry.read_to_string(&mut xml);
            }
            lines.push((14.0, format!("Diapositive {num}")));
            let mut found_text = false;
            for para in xml.split("<a:p").skip(1) {
                let end = para.find("</a:p>").unwrap_or(para.len());
                let runs = extract_xml_tag_texts(&para[..end], "a:t");
                let line = runs.join("");
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    found_text = true;
                    push_wrapped_lines(&mut lines, trimmed, 82, 10.5);
                }
            }
            if !found_text {
                lines.push((
                    10.0,
                    "(Diapositive graphique sans texte extractible)".into(),
                ));
            }
            lines.push((10.0, String::new()));
        }
    }

    render_styled_lines_pdf(
        &lines,
        output_path,
        "Moteur natif Rust (PPTX/ODP → lopdf)",
        "Conversion présentation vers PDF locale (extraction texte diapositive par diapositive).",
    )
}

fn read_xlsx_shared_strings(zip: &mut ZipArchive<File>) -> Vec<String> {
    let mut xml = String::new();
    let Ok(mut entry) = zip.by_name("xl/sharedStrings.xml") else {
        return Vec::new();
    };
    if entry.read_to_string(&mut xml).is_err() {
        return Vec::new();
    }
    let mut strings = Vec::new();
    for si in xml.split("<si").skip(1) {
        let end = si.find("</si>").unwrap_or(si.len());
        let texts = extract_xml_tag_texts(&si[..end], "t");
        strings.push(texts.join(""));
    }
    strings
}

fn extract_xlsx_row_cells(row_xml: &str, shared: &[String]) -> Vec<String> {
    let mut map: BTreeMap<usize, String> = BTreeMap::new();
    for (col_fallback, cell_chunk) in row_xml.split("<c ").skip(1).enumerate() {
        let end = cell_chunk.find("</c>").unwrap_or(cell_chunk.len());
        let c_xml = &cell_chunk[..end];
        let header = c_xml.split('>').next().unwrap_or("");
        let is_shared = header.contains("t=\"s\"");
        let is_inline = header.contains("t=\"inlineStr\"");

        let val = if is_inline {
            extract_xml_tag_texts(c_xml, "t").join("")
        } else {
            let v = extract_xml_tag_texts(c_xml, "v").join("");
            if is_shared {
                v.trim()
                    .parse::<usize>()
                    .ok()
                    .and_then(|idx| shared.get(idx).cloned())
                    .unwrap_or(v)
            } else {
                v
            }
        };
        if !val.trim().is_empty() {
            map.insert(col_fallback, val.trim().to_string());
        }
    }
    map.into_values().collect()
}

fn extract_xml_tag_texts(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(idx) = rest.find(&open) {
        let after = &rest[idx + open.len()..];
        let Some(next_ch) = after.chars().next() else {
            break;
        };
        if next_ch != '>' && next_ch != ' ' && next_ch != '\t' && next_ch != '\n' {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else {
            break;
        };
        if gt > 0 && after.as_bytes()[gt - 1] == b'/' {
            rest = &after[gt + 1..];
            continue;
        }
        let inner = &after[gt + 1..];
        if let Some(end) = inner.find(&close) {
            out.push(decode_xml_entities(&inner[..end]));
            rest = &inner[end + close.len()..];
        } else {
            break;
        }
    }
    out
}

fn decode_xml_entities(input: &str) -> String {
    let s = input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&eacute;", "é")
        .replace("&egrave;", "è")
        .replace("&ecirc;", "ê")
        .replace("&agrave;", "à")
        .replace("&acirc;", "â")
        .replace("&ccedil;", "ç")
        .replace("&ocirc;", "ô")
        .replace("&ugrave;", "ù")
        .replace("&ucirc;", "û")
        .replace("&euro;", "€");

    // Numeric entities &#123; and &#x1F;
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(start) = rest.find("&#") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(semi) = after.find(';') {
            if semi > 0 && semi <= 8 {
                let code_str = &after[..semi];
                let parsed = if let Some(hex) = code_str
                    .strip_prefix('x')
                    .or_else(|| code_str.strip_prefix('X'))
                {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    code_str.parse::<u32>().ok()
                };
                if let Some(ch) = parsed.and_then(char::from_u32) {
                    out.push(ch);
                    rest = &after[semi + 1..];
                    continue;
                }
            }
        }
        out.push_str("&#");
        rest = after;
    }
    out.push_str(rest);
    out
}

fn html_to_styled_lines(html: &str) -> Vec<(f32, String)> {
    // Strip <head>, <style>, <script> sections first
    let mut cleaned = strip_tag_block(html, "style");
    cleaned = strip_tag_block(&cleaned, "script");
    cleaned = strip_tag_block(&cleaned, "head");

    let mut result: Vec<(f32, String)> = Vec::new();
    let mut cur_buf = String::new();
    let mut cur_size: f32 = 10.5;
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in cleaned.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
            continue;
        }
        if ch == '>' && in_tag {
            in_tag = false;
            let tag = tag_buf.trim().to_ascii_lowercase();
            let tag_name = tag.split_whitespace().next().unwrap_or("");
            let flush = matches!(
                tag_name,
                "h1" | "/h1"
                    | "h2"
                    | "/h2"
                    | "h3"
                    | "/h3"
                    | "p"
                    | "/p"
                    | "div"
                    | "/div"
                    | "li"
                    | "/li"
                    | "tr"
                    | "/tr"
                    | "section"
                    | "/section"
                    | "br"
                    | "br/"
                    | "hr"
                    | "hr/"
            );
            if flush && !cur_buf.trim().is_empty() {
                let decoded = decode_xml_entities(cur_buf.trim());
                let max_c = if cur_size >= 16.0 {
                    52
                } else if cur_size >= 13.0 {
                    68
                } else {
                    84
                };
                push_wrapped_lines(&mut result, &decoded, max_c, cur_size);
                if tag_name.starts_with('/') && tag_name != "/br" {
                    result.push((6.0, String::new()));
                }
                cur_buf.clear();
            }
            if tag_name == "h1" {
                cur_size = 18.0;
            } else if tag_name == "h2" {
                cur_size = 14.0;
            } else if tag_name == "h3" {
                cur_size = 12.0;
            } else if tag_name.starts_with('/') {
                cur_size = 10.5;
            } else if tag_name == "li" {
                cur_buf.push_str("• ");
            }
            continue;
        }
        if in_tag {
            tag_buf.push(ch);
        } else if ch == '\n' || ch == '\r' || ch == '\t' {
            if !cur_buf.ends_with(' ') {
                cur_buf.push(' ');
            }
        } else {
            cur_buf.push(ch);
        }
    }

    if !cur_buf.trim().is_empty() {
        let decoded = decode_xml_entities(cur_buf.trim());
        push_wrapped_lines(&mut result, &decoded, 84, cur_size);
    }
    result
}

fn strip_tag_block(input: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let low = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(rel_start) = low[cursor..].find(&open) {
        let start = cursor + rel_start;
        out.push_str(&input[cursor..start]);
        if let Some(rel_end) = low[start..].find(&close) {
            cursor = start + rel_end + close.len();
        } else {
            cursor = input.len();
            break;
        }
    }
    if cursor < input.len() {
        out.push_str(&input[cursor..]);
    }
    out
}

fn strip_rtf_to_text(rtf: &str) -> String {
    let bytes = rtf.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut skip_depth: Option<i32> = None;

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth -= 1;
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                let next = bytes[i];
                if next == b'\\' || next == b'{' || next == b'}' {
                    if skip_depth.is_none() {
                        out.push(next as char);
                    }
                    i += 1;
                } else if next == b'*' {
                    skip_depth.get_or_insert(depth);
                    i += 1;
                } else if next == b'\'' && i + 2 < bytes.len() {
                    let hex_str = &rtf[i + 1..i + 3];
                    if skip_depth.is_none() {
                        if let Ok(code) = u8::from_str_radix(hex_str, 16) {
                            out.push(code as char);
                        }
                    }
                    i += 3;
                } else {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = &rtf[start..i];
                    let mut num_str = String::new();
                    if i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                        num_str.push(bytes[i] as char);
                        i += 1;
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            num_str.push(bytes[i] as char);
                            i += 1;
                        }
                    }
                    if i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    if matches!(
                        word,
                        "fonttbl"
                            | "colortbl"
                            | "stylesheet"
                            | "info"
                            | "pict"
                            | "header"
                            | "footer"
                    ) {
                        skip_depth.get_or_insert(depth);
                    } else if skip_depth.is_none() {
                        match word {
                            "par" | "line" | "page" => out.push('\n'),
                            "tab" => out.push('\t'),
                            "u" => {
                                if let Ok(code) = num_str.parse::<i32>() {
                                    let cp = if code < 0 {
                                        (code + 65536) as u32
                                    } else {
                                        code as u32
                                    };
                                    if let Some(ch) = char::from_u32(cp) {
                                        out.push(ch);
                                    }
                                    // Skip trailing replacement character (e.g. '?')
                                    if i < bytes.len()
                                        && bytes[i] != b'\\'
                                        && bytes[i] != b'{'
                                        && bytes[i] != b'}'
                                    {
                                        i += 1;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            b'\r' | b'\n' => {
                i += 1;
            }
            _ => {
                // Consume full UTF-8 char safely
                if let Some(ch) = rtf[i..].chars().next() {
                    if skip_depth.is_none() {
                        out.push(ch);
                    }
                    i += ch.len_utf8();
                } else {
                    i += 1;
                }
            }
        }
    }
    out
}
