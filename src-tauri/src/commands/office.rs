use crate::errors::{AppError, AppResult};
use crate::modules::office::{
    convert_via_libreoffice, csv_to_pdf_native, docx_to_pdf_native, epub_to_pdf_native,
    html_to_pdf_native, json_to_pdf_native, markdown_to_pdf_native, office_status,
    pdf_to_csv_native, pdf_to_docx_ocr, pdf_to_docx_text_native, pdf_to_docx_visual_native,
    pdf_to_epub_native, pdf_to_pdfa_gs, pdf_to_pptx_native, pdf_to_structured_text_native,
    pdf_to_xlsx_native, presentation_to_pdf_native, rtf_to_pdf_native, spreadsheet_to_pdf_native,
    OfficeConversionResult, OfficeEnginesStatus,
};
use crate::security::PathValidator;
use crate::services::AppState;
use crate::storage::{
    clean_display_path, commit_output_replacing, sibling_output_path, TempWorkspace,
};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficeEstimate {
    pub input_bytes: u64,
    pub detail: String,
}

#[tauri::command]
pub fn office_get_status(state: State<'_, AppState>) -> OfficeEnginesStatus {
    office_status(&state.current_settings())
}

#[tauri::command]
pub async fn office_estimate(
    input: String,
    conversion: String,
    state: State<'_, AppState>,
) -> AppResult<OfficeEstimate> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    let input_bytes = std::fs::metadata(&in_path)?.len();
    let detail = tokio::task::spawn_blocking(move || match conversion.as_str() {
        "csv_to_pdf" | "md_to_pdf" | "html_to_pdf" | "rtf_to_pdf" | "json_to_pdf" => {
            let lines = std::fs::read_to_string(&in_path)
                .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
                .unwrap_or(0);
            format!("{lines} ligne(s) détectée(s)")
        }
        "pdf_to_csv" | "pdf_to_word" | "pdf_to_excel" | "pdf_to_xlsx" | "pdf_to_ppt"
        | "pdf_to_pptx" | "pdf_to_epub" | "pdf_to_rtf" | "pdf_to_json" | "pdf_to_html"
        | "pdf_to_md" | "pdf_to_txt" | "pdf_to_pdfa" => {
            let pages = crate::modules::pdf::load_pdf(&in_path)
                .map(|d| d.get_pages().len())
                .unwrap_or(0);
            format!("{pages} page(s) PDF")
        }
        _ => format!("{:.1} Ko source", input_bytes as f64 / 1024.0),
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    Ok(OfficeEstimate {
        input_bytes,
        detail,
    })
}

#[tauri::command]
pub async fn office_convert(
    input: String,
    output_path: Option<String>,
    replace_original: Option<bool>,
    conversion: String,
    engine: String,
    state: State<'_, AppState>,
) -> AppResult<OfficeConversionResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &[
            "pdf", "csv", "md", "txt", "docx", "doc", "odt", "xlsx", "xls", "ods", "pptx", "ppt",
            "odp", "html", "htm", "rtf", "epub", "json", "xml", "log",
        ],
    )?;

    let out_ext = match conversion.as_str() {
        "pdf_to_csv" => "csv",
        "pdf_to_word" => "docx",
        "pdf_to_excel" | "pdf_to_xlsx" => "xlsx",
        "pdf_to_ppt" | "pdf_to_pptx" => "pptx",
        "pdf_to_epub" => "epub",
        "pdf_to_rtf" => "rtf",
        "pdf_to_json" => "json",
        "pdf_to_html" => "html",
        "pdf_to_md" => "md",
        "pdf_to_txt" => "txt",
        _ => "pdf",
    };

    let replace = replace_original.unwrap_or(false);
    let final_out = if replace {
        sibling_output_path(&in_path, out_ext)?
    } else {
        let raw = output_path
            .as_deref()
            .ok_or_else(|| AppError::Validation("chemin de sortie manquant".into()))?;
        PathValidator::validate_output_path(raw)?
    };
    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "office_rep")?;
    let work_out = if replace {
        ws.child(&format!("output.{out_ext}"))
    } else {
        final_out.clone()
    };

    let in_clone = in_path.clone();
    let work_clone = work_out.clone();
    let mut res = tokio::task::spawn_blocking(move || match conversion.as_str() {
        "csv_to_pdf" if engine != "libreoffice" => csv_to_pdf_native(&in_clone, &work_clone),
        "csv_to_pdf" => convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings),
        "md_to_pdf" => markdown_to_pdf_native(&in_clone, &work_clone),
        "html_to_pdf" if engine != "libreoffice" => html_to_pdf_native(&in_clone, &work_clone),
        "html_to_pdf" => convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings),
        "rtf_to_pdf" if engine != "libreoffice" => rtf_to_pdf_native(&in_clone, &work_clone),
        "rtf_to_pdf" => convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings),
        "epub_to_pdf" => epub_to_pdf_native(&in_clone, &work_clone),
        "json_to_pdf" => json_to_pdf_native(&in_clone, &work_clone),
        "pdf_to_csv" => pdf_to_csv_native(&in_clone, &work_clone),
        "pdf_to_epub" => pdf_to_epub_native(&in_clone, &work_clone),
        "pdf_to_rtf" => pdf_to_structured_text_native(&in_clone, &work_clone, "rtf"),
        "pdf_to_json" => pdf_to_structured_text_native(&in_clone, &work_clone, "json"),
        "pdf_to_html" => pdf_to_structured_text_native(&in_clone, &work_clone, "html"),
        "pdf_to_md" => pdf_to_structured_text_native(&in_clone, &work_clone, "md"),
        "pdf_to_txt" => pdf_to_structured_text_native(&in_clone, &work_clone, "txt"),
        "pdf_to_pdfa" => pdf_to_pdfa_gs(&in_clone, &work_clone, &settings),
        "word_to_pdf" => {
            let is_docx = in_clone
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("docx"))
                .unwrap_or(false);
            if engine == "native"
                || (engine == "auto" && is_docx && !office_status(&settings).libreoffice_available)
            {
                docx_to_pdf_native(&in_clone, &work_clone)
            } else {
                convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings)
            }
        }
        "excel_to_pdf" => {
            let is_modern = in_clone
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("xlsx") || e.eq_ignore_ascii_case("ods"))
                .unwrap_or(false);
            if engine == "native"
                || (engine == "auto"
                    && is_modern
                    && !office_status(&settings).libreoffice_available)
            {
                spreadsheet_to_pdf_native(&in_clone, &work_clone)
            } else {
                convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings)
            }
        }
        "ppt_to_pdf" => {
            let is_modern = in_clone
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("pptx") || e.eq_ignore_ascii_case("odp"))
                .unwrap_or(false);
            if engine == "native"
                || (engine == "auto"
                    && is_modern
                    && !office_status(&settings).libreoffice_available)
            {
                presentation_to_pdf_native(&in_clone, &work_clone)
            } else {
                convert_via_libreoffice(&in_clone, &work_clone, "pdf", &settings)
            }
        }
        "pdf_to_word" => match engine.as_str() {
            "native" => pdf_to_docx_text_native(&in_clone, &work_clone),
            "visual" => pdf_to_docx_visual_native(&in_clone, &work_clone, &settings),
            "ocr" => pdf_to_docx_ocr(&in_clone, &work_clone, &settings),
            "libreoffice" => convert_via_libreoffice(&in_clone, &work_clone, "docx", &settings),
            _ => pdf_to_docx_text_native(&in_clone, &work_clone),
        },
        "pdf_to_ppt" | "pdf_to_pptx" => match engine.as_str() {
            "libreoffice" => convert_via_libreoffice(&in_clone, &work_clone, "pptx", &settings),
            _ => pdf_to_pptx_native(&in_clone, &work_clone, &settings),
        },
        "pdf_to_excel" | "pdf_to_xlsx" => match engine.as_str() {
            "libreoffice" => convert_via_libreoffice(&in_clone, &work_clone, "xlsx", &settings),
            _ => pdf_to_xlsx_native(&in_clone, &work_clone),
        },
        other => Err(AppError::Validation(format!(
            "conversion inconnue : {other}"
        ))),
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;

    if replace {
        let final_bytes = commit_output_replacing(&work_out, &in_path, &final_out, true)?;
        res.output_bytes = final_bytes;
    }
    res.output_path = clean_display_path(&final_out);

    let name = PathBuf::from(&res.output_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("office")
        .to_string();
    let _ =
        state
            .db
            .record_recent_file(&name, &res.output_path, "office.convert", res.output_bytes);
    Ok(res)
}
