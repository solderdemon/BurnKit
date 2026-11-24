mod programmer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![programmer::check_programmer])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
