pub mod buffers;
mod chip_category;
mod chip_jobs;
mod jedec;
pub mod jobs;
mod pld;
mod program_log;
mod programmer;
mod qualified_profiles;
mod sram;
mod transaction;

use std::sync::Arc;
use tauri::{
    Emitter, Manager,
    menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu},
};

fn file_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    let open = MenuItem::with_id(app, "open-bin", "Open Image…", true, Some("CmdOrCtrl+O"))?;
    let save = MenuItem::with_id(app, "save-bin", "Save BIN As…", true, Some("CmdOrCtrl+S"))?;
    for item in menu.items()? {
        if let MenuItemKind::Submenu(submenu) = item
            && submenu.text()? == "File"
        {
            submenu.insert_items(&[&open, &save, &PredefinedMenuItem::separator(app)?], 0)?;
            return Ok(menu);
        }
    }
    menu.insert(&Submenu::with_items(app, "File", true, &[&open, &save])?, 0)?;
    Ok(menu)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .menu(file_menu)
        .on_menu_event(|app, event| {
            let action = event.id().as_ref();
            if matches!(action, "open-bin" | "save-bin")
                && let Some(window) = app.get_webview_window("main")
            {
                let _ = window.emit("file-action", action);
            }
        })
        .manage(Arc::new(buffers::BufferStore::default()))
        .manage(programmer::HardwareLock::default())
        .manage(Arc::new(chip_jobs::ChipJobs::default()))
        .invoke_handler(tauri::generate_handler![
            programmer::check_programmer,
            programmer::programmer_present,
            programmer::search_catalog,
            programmer::chip_detail,
            buffers::list_buffers,
            buffers::buffer_range,
            buffers::open_bin,
            buffers::save_bin,
            chip_jobs::start_job,
            chip_jobs::job_status,
            program_log::save_program_log,
            sram::test_sram
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
