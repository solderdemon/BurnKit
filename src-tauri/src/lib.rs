pub mod jobs;
mod programmer;
mod sram;
mod transaction;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(programmer::HardwareLock::default())
        .invoke_handler(tauri::generate_handler![
            programmer::check_programmer,
            programmer::search_catalog,
            programmer::chip_detail,
            sram::test_sram
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
