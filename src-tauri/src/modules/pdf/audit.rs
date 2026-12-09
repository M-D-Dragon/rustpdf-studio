use super::load_pdf;
use crate::errors::AppResult;
use lopdf::content::Content;
use lopdf::{Document, Object, ObjectId};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSpaceCategory {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSpaceAuditReport {
    pub total_bytes: u64,
    pub page_count: u32,
    pub categories: Vec<PdfSpaceCategory>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FauxRedactionFinding {
    pub page: u32,
    pub kind: String,
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FauxRedactionReport {
    pub pages_checked: u32,
    pub total_findings: usize,
    pub is_clean: bool,
    pub summary: String,
    pub findings: Vec<FauxRedactionFinding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Bucket {
    Images,
    ContentStreams,
    Fonts,
    XObjectForms,
    StructureMeta,
    AnnotsBookmarks,
    Overhead,
}

impl Bucket {
    fn id(self) -> &'static str {
        match self {
            Bucket::Images => "images",
            Bucket::ContentStreams => "content",
            Bucket::Fonts => "fonts",
            Bucket::XObjectForms => "forms",
            Bucket::StructureMeta => "metadata",
            Bucket::AnnotsBookmarks => "annots",
            Bucket::Overhead => "overhead",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Bucket::Images => "Images & Scans",
            Bucket::Fonts => "Polices (Fonts)",
            Bucket::ContentStreams => "Contenu des pages",
            Bucket::XObjectForms => "Formulaires XObject",
            Bucket::StructureMeta => "Métadonnées & Structure",
            Bucket::AnnotsBookmarks => "Annotations, Signets & Miniatures",
            Bucket::Overhead => "Structure PDF & Index",
        }
    }
}

fn approx_object_bytes(obj: &Object) -> u64 {
    match obj {
        Object::Stream(s) => {
            (s.content.len() as u64).saturating_add((s.dict.len() as u64) * 28 + 48)
        }
        Object::Dictionary(d) => (d.len() as u64) * 24 + 20,
        Object::Array(a) => (a.len() as u64) * 12 + 12,
        Object::String(b, _) => (b.len() as u64) + 8,
        _ => 16,
    }
}

fn claim_subtree(
    doc: &Document,
    obj: &Object,
    bucket: Bucket,
    owner: &mut HashMap<ObjectId, Bucket>,
) {
    let mut stack = vec![obj.clone()];
    let mut visited = HashSet::new();
    while let Some(cur) = stack.pop() {
        match cur {
            Object::Reference(id) => {
                if !visited.insert(id) || owner.contains_key(&id) {
                    continue;
                }
                let Ok(target) = doc.get_object(id) else {
                    continue;
                };
                if target
                    .as_dict()
                    .ok()
                    .and_then(|d| d.get(b"Type").ok())
                    .and_then(|o| o.as_name().ok())
                    .is_some_and(|n| n == b"Page" || n == b"Pages")
                {
                    continue;
                }
                owner.insert(id, bucket);
                stack.push(target.clone());
            }
            Object::Array(arr) => stack.extend(arr),
            Object::Dictionary(d) => {
                for (k, v) in d.iter() {
                    if k != b"Parent" && k != b"P" {
                        stack.push(v.clone());
                    }
                }
            }
            Object::Stream(s) => {
                for (k, v) in s.dict.iter() {
                    if k != b"Parent" && k != b"P" {
                        stack.push(v.clone());
                    }
                }
            }
            _ => {}
        }
    }
}

/// Audits PDF byte distribution across images, fonts, content streams, metadata, and overhead (inspired by PdfCraft `audit_space`).
pub fn audit_pdf_space(input: &Path) -> AppResult<PdfSpaceAuditReport> {
    let file_bytes = std::fs::metadata(input)?.len();
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    let page_count = pages.len() as u32;

    let mut owner: HashMap<ObjectId, Bucket> = HashMap::new();

    // Direct stream classification + resource traversal per page
    for &page_id in pages.values() {
        if let Ok(page_dict) = doc.get_dictionary(page_id) {
            if let Ok(contents) = page_dict.get(b"Contents") {
                claim_subtree(&doc, contents, Bucket::ContentStreams, &mut owner);
            }
            if let Ok(thumb) = page_dict.get(b"Thumb") {
                claim_subtree(&doc, thumb, Bucket::AnnotsBookmarks, &mut owner);
            }
            if let Ok(annots) = page_dict.get(b"Annots") {
                claim_subtree(&doc, annots, Bucket::AnnotsBookmarks, &mut owner);
            }
            if let Ok(meta) = page_dict.get(b"Metadata") {
                claim_subtree(&doc, meta, Bucket::StructureMeta, &mut owner);
            }
            if let Ok(pi) = page_dict.get(b"PieceInfo") {
                claim_subtree(&doc, pi, Bucket::StructureMeta, &mut owner);
            }
            if let Ok(res_obj) = page_dict.get(b"Resources") {
                let res_dict = match res_obj {
                    Object::Reference(rid) => doc.get_dictionary(*rid).ok(),
                    Object::Dictionary(d) => Some(d),
                    _ => None,
                };
                if let Some(res) = res_dict {
                    if let Ok(fonts) = res.get(b"Font") {
                        claim_subtree(&doc, fonts, Bucket::Fonts, &mut owner);
                    }
                    if let Ok(xobj_raw) = res.get(b"XObject") {
                        let xdict = match xobj_raw {
                            Object::Reference(xid) => doc.get_dictionary(*xid).ok(),
                            Object::Dictionary(d) => Some(d),
                            _ => None,
                        };
                        if let Some(xd) = xdict {
                            for (_, v) in xd.iter() {
                                if let Ok(id) = v.as_reference() {
                                    if let Ok(Object::Stream(st)) = doc.get_object(id) {
                                        let sub = st
                                            .dict
                                            .get(b"Subtype")
                                            .ok()
                                            .and_then(|o| o.as_name().ok());
                                        let bucket = match sub {
                                            Some(b"Image") => Bucket::Images,
                                            Some(b"Form") => Bucket::XObjectForms,
                                            _ => Bucket::Overhead,
                                        };
                                        claim_subtree(
                                            &doc,
                                            &Object::Reference(id),
                                            bucket,
                                            &mut owner,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        if let Ok(cat) = doc.get_dictionary(cat_id) {
            for key in [
                b"Metadata".as_slice(),
                b"StructTreeRoot".as_slice(),
                b"PieceInfo".as_slice(),
            ] {
                if let Ok(o) = cat.get(key) {
                    claim_subtree(&doc, o, Bucket::StructureMeta, &mut owner);
                }
            }
            if let Ok(o) = cat.get(b"Outlines") {
                claim_subtree(&doc, o, Bucket::AnnotsBookmarks, &mut owner);
            }
        }
    }

    let mut totals: BTreeMap<Bucket, u64> = BTreeMap::new();
    for (&id, obj) in &doc.objects {
        let bucket = owner.get(&id).copied().unwrap_or_else(|| match obj {
            Object::Stream(st) => {
                match st.dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) {
                    Some(b"Image") => Bucket::Images,
                    Some(b"Form") => Bucket::XObjectForms,
                    Some(b"Type1C" | b"CIDFontType0C" | b"OpenType") => Bucket::Fonts,
                    Some(b"XML") => Bucket::StructureMeta,
                    _ if st.dict.has(b"Length1") => Bucket::Fonts,
                    _ => Bucket::Overhead,
                }
            }
            _ => Bucket::Overhead,
        });
        *totals.entry(bucket).or_insert(0) += approx_object_bytes(obj);
    }

    let raw_sum: u64 = totals.values().sum::<u64>().max(1);
    let total_bytes = file_bytes.max(1);
    let mut categories: Vec<PdfSpaceCategory> = totals
        .into_iter()
        .filter(|(_, b)| *b > 0)
        .map(|(bucket, raw_b)| {
            let scaled = ((raw_b as f64 / raw_sum as f64) * total_bytes as f64).round() as u64;
            let pct = ((scaled as f64 / total_bytes as f64) * 1000.0).round() / 10.0;
            PdfSpaceCategory {
                id: bucket.id().to_string(),
                label: bucket.label().to_string(),
                bytes: scaled,
                percent: pct,
            }
        })
        .collect();
    categories.sort_by_key(|a| std::cmp::Reverse(a.bytes));

    Ok(PdfSpaceAuditReport {
        total_bytes,
        page_count,
        categories,
    })
}

/// Audits a PDF for faux redactions: opaque black/white cover boxes or unapplied `/Redact` marks over extractable text (inspired by PdfCraft `audit`).
pub fn audit_faux_redactions(input: &Path) -> AppResult<FauxRedactionReport> {
    let doc = load_pdf(input)?;
    let pages = doc.get_pages();
    let mut findings = Vec::new();

    for (&page_num, &page_id) in &pages {
        let extracted = doc.extract_text(&[page_num]).unwrap_or_default();
        let has_extractable_text = !extracted.trim().is_empty();

        // 1. Check annotations (/Redact, opaque /Highlight, opaque filled /Square)
        if let Ok(page_dict) = doc.get_dictionary(page_id) {
            if let Ok(ann_raw) = page_dict.get(b"Annots") {
                let ann_arr = match ann_raw {
                    Object::Reference(id) => {
                        doc.get_object(*id).ok().and_then(|o| o.as_array().ok())
                    }
                    Object::Array(a) => Some(a),
                    _ => None,
                };
                if let Some(arr) = ann_arr {
                    for item in arr {
                        let Ok(id) = item.as_reference() else {
                            continue;
                        };
                        let Ok(adict) = doc.get_dictionary(id) else {
                            continue;
                        };
                        let subtype = adict
                            .get(b"Subtype")
                            .ok()
                            .and_then(|o| o.as_name().ok())
                            .unwrap_or_default();
                        if subtype == b"Redact" {
                            findings.push(FauxRedactionFinding {
                                page: page_num,
                                kind: "unapplied-mark".into(),
                                label: "Marque /Redact non appliquée".into(),
                                detail: format!(
                                    "Une annotation de biffure /Redact est présente en page {page_num} sans avoir été définitivement gravée."
                                ),
                            });
                        } else if (subtype == b"Square" || subtype == b"Highlight")
                            && has_extractable_text
                        {
                            findings.push(FauxRedactionFinding {
                                page: page_num,
                                kind: "annot-cover".into(),
                                label: "Annotation opaque sur texte extractible".into(),
                                detail: format!(
                                    "Page {page_num} contient une annotation graphique (Square/Highlight) alors que du texte reste copiable."
                                ),
                            });
                        }
                    }
                }
            }
        }

        // 2. Check content stream for opaque dark or white rectangles (`re` + fill) on pages with extractable text
        if has_extractable_text {
            let raw_content = doc.get_page_content(page_id);
            if !raw_content.is_empty() {
                if let Ok(content) = Content::decode(&raw_content) {
                    let mut dark_fill = false;
                    let mut white_fill = false;
                    let mut pending_rect = false;
                    let mut dark_boxes = 0usize;
                    let mut white_boxes = 0usize;

                    for op in &content.operations {
                        match op.operator.as_str() {
                            "rg" if op.operands.len() == 3 => {
                                let vals: Vec<f32> = op
                                    .operands
                                    .iter()
                                    .filter_map(|o| match o {
                                        Object::Real(r) => Some(*r),
                                        Object::Integer(i) => Some(*i as f32),
                                        _ => None,
                                    })
                                    .collect();
                                if vals.len() == 3 {
                                    dark_fill = vals.iter().all(|&v| v <= 0.15);
                                    white_fill = vals.iter().all(|&v| v >= 0.94);
                                }
                            }
                            "g" if op.operands.len() == 1 => {
                                if let Some(v) = match op.operands[0] {
                                    Object::Real(r) => Some(r),
                                    Object::Integer(i) => Some(i as f32),
                                    _ => None,
                                } {
                                    dark_fill = v <= 0.15;
                                    white_fill = v >= 0.94;
                                }
                            }
                            "re" if op.operands.len() == 4 => {
                                let w = match op.operands[2] {
                                    Object::Real(r) => r.abs(),
                                    Object::Integer(i) => i.abs() as f32,
                                    _ => 0.0,
                                };
                                let h = match op.operands[3] {
                                    Object::Real(r) => r.abs(),
                                    Object::Integer(i) => i.abs() as f32,
                                    _ => 0.0,
                                };
                                pending_rect = w >= 12.0 && h >= 6.0;
                            }
                            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                                if pending_rect {
                                    if dark_fill {
                                        dark_boxes += 1;
                                    } else if white_fill {
                                        white_boxes += 1;
                                    }
                                    pending_rect = false;
                                }
                            }
                            "S" | "s" | "n" | "W" | "W*" => {
                                pending_rect = false;
                            }
                            _ => {}
                        }
                    }

                    if dark_boxes > 0 {
                        findings.push(FauxRedactionFinding {
                            page: page_num,
                            kind: "covered-text".into(),
                            label: "Censure visuelle potentiellement factice".into(),
                            detail: format!(
                                "Page {page_num} contient {dark_boxes} rectangle(s) sombre(s) rempli(s) alors que le texte reste extractible."
                            ),
                        });
                    }
                    if white_boxes > 2 {
                        findings.push(FauxRedactionFinding {
                            page: page_num,
                            kind: "hidden-under-white".into(),
                            label: "Masquage blanc sur texte existant".into(),
                            detail: format!(
                                "Page {page_num} contient {white_boxes} bloc(s) blanc(s) opaques pouvant dissimuler du texte extractible."
                            ),
                        });
                    }
                }
            }
        }
    }

    let pages_checked = pages.len() as u32;
    let total_findings = findings.len();
    let is_clean = total_findings == 0;
    let summary = if is_clean {
        format!(
            "Audit propre sur {pages_checked} page(s) : aucune censure factice ou marque non appliquée détectée."
        )
    } else {
        format!(
            "{total_findings} alerte(s) sur {pages_checked} page(s) : des zones graphiques ou marques /Redact coexistent avec du texte extractible."
        )
    };

    Ok(FauxRedactionReport {
        pages_checked,
        total_findings,
        is_clean,
        summary,
        findings,
    })
}
