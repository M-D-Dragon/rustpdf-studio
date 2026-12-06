#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Some(exit_code) = rustpdf_studio_lib::updater::try_run_update_helper(&args) {
        std::process::exit(exit_code);
    }
    rustpdf_studio_lib::run()
}
