use crate::errors::{AppError, AppResult};
use crate::modules::office::{
    convert_via_libreoffice, csv_to_pdf_native, markdown_to_pdf_native, office_status,
    pdf_to_csv_native, pdf_to_docx_ocr, pdf_to_docx_text_native, pdf_to_docx_visual_native,
    pdf_to_pdfa_gs, OfficeConversionResult, OfficeEnginesStatus,
};
use crate::security::PathValidator;
use crate::services::AppState;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn office_get_status(state: State<'_, AppState>) -> OfficeEnginesStatus {
    office_status(&state.current_settings())
}

#[tauri::command]
pub async fn office_convert(
    input: String,
    output_path: String,
    conversion: String,
    engine: String, // "auto" | "native" | "libreoffice"
    state: State<'_, AppState>,
) -> AppResult<OfficeConversionResult> {
    let settings = state.current_settings();
    let in_path = PathValidator::validate_existing_file(&input, settings.max_file_size_mb)?;
    PathValidator::check_extension(
        &in_path,
        &[
            "pdf", "csv", "md", "txt", "docx", "doc", "odt", "xlsx", "xls", "ods", "pptx", "ppt",
            "odp",
        ],
    )?;
    let out = PathValidator::validate_output_path(&output_path)?;

    let res = tokio::task::spawn_blocking(move || match conversion.as_str() {
        "csv_to_pdf"
            if engine == "native"
                || (engine == "auto" && !office_status(&settings).libreoffice_available) =>
        {
            csv_to_pdf_native(&in_path, &out)
        }
        "csv_to_pdf" => convert_via_libreoffice(&in_path, &out, "pdf", &settings),
        "md_to_pdf" => markdown_to_pdf_native(&in_path, &out),
        "pdf_to_csv" => pdf_to_csv_native(&in_path, &out),
        "pdf_to_pdfa" => pdf_to_pdfa_gs(&in_path, &out),
        "word_to_pdf" | "excel_to_pdf" | "ppt_to_pdf" => {
            convert_via_libreoffice(&in_path, &out, "pdf", &settings)
        }
        "pdf_to_word" => match engine.as_str() {
            "native" => pdf_to_docx_text_native(&in_path, &out),
            "visual" => pdf_to_docx_visual_native(&in_path, &out, &settings),
            "ocr" => pdf_to_docx_ocr(&in_path, &out, &settings),
            "libreoffice" => convert_via_libreoffice(&in_path, &out, "docx", &settings),
            _ => {
                if office_status(&settings).libreoffice_available {
                    convert_via_libreoffice(&in_path, &out, "docx", &settings)
                } else {
                    pdf_to_docx_text_native(&in_path, &out)
                }
            }
        },
        "pdf_to_ppt" => convert_via_libreoffice(&in_path, &out, "pptx", &settings),
        "pdf_to_excel" => convert_via_libreoffice(&in_path, &out, "xlsx", &settings),
        other => Err(AppError::Validation(format!(
            "conversion inconnue : {other}"
        ))),
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))??;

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
