pub mod buffers;
mod catalog;
mod chip_category;
mod chip_detail;
mod chip_jobs;
mod history;
mod image_format;
mod jedec;
pub mod jobs;
mod logic_catalog;
mod mcu_config;
mod memory_region;
mod model_profile;
mod pld;
mod program_log;
mod programmer;
mod sram;
mod stats;
mod support;
mod trace;
mod transaction;

use std::sync::Arc;
use tauri::{
    DragDropEvent, Emitter, Manager, WindowEvent,
    menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu},
};

fn file_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    let open = MenuItem::with_id(app, "open-image", "Open Image…", true, Some("CmdOrCtrl+O"))?;
    let save = MenuItem::with_id(app, "save-image", "Save As…", true, Some("CmdOrCtrl+S"))?;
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

#[tauri::command]
fn localize_file_menu(
    app: tauri::AppHandle,
    file: String,
    open: String,
    save: String,
) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    for item in menu.items().map_err(|error| error.to_string())? {
        if let MenuItemKind::Submenu(submenu) = item
            && let Some(MenuItemKind::MenuItem(open_item)) = submenu.get("open-image")
        {
            open_item
                .set_text(&open)
                .map_err(|error| error.to_string())?;
            if let Some(MenuItemKind::MenuItem(save_item)) = submenu.get("save-image") {
                save_item
                    .set_text(&save)
                    .map_err(|error| error.to_string())?;
            }
            submenu.set_text(&file).map_err(|error| error.to_string())?;
            break;
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    catalog::preload();
    let stats = Arc::new(stats::StatsStore::default());
    let history = Arc::new(history::HistoryStore::default());
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .menu(file_menu)
        .on_menu_event(|app, event| {
            let action = event.id().as_ref();
            if matches!(action, "open-image" | "save-image")
                && let Some(window) = app.get_webview_window("main")
            {
                let _ = window.emit("file-action", action);
            }
        })
        .on_window_event(|window, event| {
            // The interface hears only how many files came; the path stays here.
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                let count = window
                    .state::<Arc<buffers::BufferStore>>()
                    .drop_files(paths);
                let _ = window.emit("image-dropped", count);
            }
        })
        .manage(Arc::new(buffers::BufferStore::default()))
        .manage(programmer::HardwareLock::default())
        .manage(model_profile::ConnectedModel::default())
        .manage(Arc::new(chip_jobs::ChipJobs::new(
            Arc::clone(&stats),
            Arc::clone(&history),
        )))
        .manage(Arc::new(trace::JobTraces::default()))
        .manage(stats)
        .manage(history)
        .setup(|app| {
            if let Ok(folder) = app.path().app_data_dir() {
                app.state::<Arc<stats::StatsStore>>()
                    .load(folder.join("stats.json"));
                app.state::<Arc<history::HistoryStore>>()
                    .load(folder.join("history.jsonl"));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            localize_file_menu,
            programmer::check_programmer,
            programmer::programmer_present,
            catalog::search_catalog,
            chip_detail::chip_detail,
            buffers::commands::list_buffers,
            buffers::commands::buffer_range,
            buffers::commands::open_image,
            buffers::commands::open_dropped_image,
            buffers::commands::confirm_import,
            buffers::commands::cancel_import,
            buffers::commands::save_image,
            buffers::commands::compare_buffers,
            buffers::commands::jump_to_difference,
            buffers::commands::comparison_window,
            chip_jobs::start_job,
            chip_jobs::job_status,
            chip_jobs::cancel_job,
            chip_jobs::logic::auto_find::start_logic_auto_find,
            chip_jobs::logic::auto_find::logic_auto_find_options,
            chip_jobs::self_test::start_self_test,
            chip_jobs::spi_detect::start_spi_detect,
            chip_jobs::spi_detect::spi_detect_options,
            program_log::save_program_log,
            trace::save::save_job_trace,
            sram::test_sram,
            stats::usage_stats,
            history::operation_history,
            history::export::save_operation_history
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
