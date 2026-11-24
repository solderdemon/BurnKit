use minipro_core::MiniproHandle;

/// Opens and immediately closes the first supported programmer.
#[tauri::command]
pub async fn check_programmer() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        MiniproHandle::open()
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}
