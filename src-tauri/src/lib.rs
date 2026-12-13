mod algorithms;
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
mod project;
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
    let item = |id: &str, text: &str, accelerator: &str| {
        MenuItem::with_id(app, id, text, true, Some(accelerator))
    };
    let open = item("open-image", "Open Image…", "CmdOrCtrl+O")?;
    let save = item("save-image", "Save As…", "CmdOrCtrl+S")?;
    let open_project = item("open-project", "Open Project…", "CmdOrCtrl+Shift+O")?;
    let save_project = item("save-project", "Save Project…", "CmdOrCtrl+Shift+S")?;
    let separator = PredefinedMenuItem::separator(app)?;
    let items: [&dyn tauri::menu::IsMenuItem<tauri::Wry>; 5] =
        [&open, &save, &separator, &open_project, &save_project];
    for entry in menu.items()? {
        if let MenuItemKind::Submenu(submenu) = entry
            && submenu.text()? == "File"
        {
            submenu.insert_items(&items, 0)?;
            submenu.insert(&PredefinedMenuItem::separator(app)?, items.len())?;
            return Ok(menu);
        }
    }
    menu.insert(&Submenu::with_items(app, "File", true, &items)?, 0)?;
    Ok(menu)
}

/// The File menu's own items, by ID, and their localized text.
#[derive(serde::Deserialize)]
struct FileMenuText {
    file: String,
    items: Vec<(String, String)>,
}

#[tauri::command]
fn localize_file_menu(app: tauri::AppHandle, text: FileMenuText) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    for entry in menu.items().map_err(|error| error.to_string())? {
        if let MenuItemKind::Submenu(submenu) = entry
            && submenu.get("open-image").is_some()
        {
            for (id, label) in &text.items {
                if let Some(MenuItemKind::MenuItem(item)) = submenu.get(id) {
                    item.set_text(label).map_err(|error| error.to_string())?;
                }
            }
            submenu
                .set_text(&text.file)
                .map_err(|error| error.to_string())?;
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .menu(file_menu)
        .on_menu_event(|app, event| {
            let action = event.id().as_ref();
            if matches!(
                action,
                "open-image" | "save-image" | "open-project" | "save-project"
            ) && let Some(window) = app.get_webview_window("main")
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
            buffers::commands::show_region_image,
            project::save_project,
            project::open_project,
            buffers::commands::confirm_import,
            buffers::commands::cancel_import,
            buffers::commands::save_image,
            buffers::commands::compare_buffers,
            buffers::commands::jump_to_difference,
            buffers::commands::comparison_window,
            chip_jobs::start_job,
            chip_jobs::job_status,
            chip_jobs::cancel_job,
            algorithms::algorithm_status,
            algorithms::install_algorithms,
            chip_jobs::contacts::probe::probe_socket,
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
