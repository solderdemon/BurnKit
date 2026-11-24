use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, find_device, list_devices_for_model},
    device::ProgrammerModel,
};
use serde::Serialize;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct HardwareLock {
    pub lock: Arc<Mutex<()>>,
    pub invalid: Arc<AtomicBool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgrammerStatus {
    model: String,
    firmware: String,
    supported: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    name: String,
    manufacturer: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipDetail {
    name: String,
    manufacturer: String,
    code_memory_bytes: usize,
    pin_count: u8,
    adapter_code: u8,
    expected_id: Option<u32>,
    capabilities: ChipCapabilities,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipCapabilities {
    read: ActionAvailability,
    program: ActionAvailability,
    erase: ActionAvailability,
    verify: ActionAvailability,
}

#[derive(Serialize)]
struct ActionAvailability {
    available: bool,
    reason: &'static str,
}

fn unvalidated() -> ActionAvailability {
    ActionAvailability {
        available: false,
        reason: "This chip and operation have not been validated on a T48.",
    }
}

/// Opens the first supported programmer and reports its actual model and firmware.
#[tauri::command]
pub async fn check_programmer(
    lock: tauri::State<'_, HardwareLock>,
) -> Result<ProgrammerStatus, String> {
    let invalid = lock.invalid.clone();
    let lock = lock.lock.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock
            .try_lock()
            .map_err(|_| "Programmer is busy or unavailable".to_string())?;
        if invalid.load(Ordering::SeqCst) {
            return Err("The programmer session is invalid. Disconnect the programmer and restart BurnKit before retrying.".into());
        }
        let handle = MiniproHandle::open().map_err(|error| error.to_string())?;
        Ok(ProgrammerStatus {
            model: handle.info.model.to_string(),
            firmware: handle.info.firmware_str.clone(),
            supported: handle.info.model == ProgrammerModel::T48,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn search_catalog(query: String) -> Result<Vec<CatalogEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = DatabasePaths::resolve(None, None, None).map_err(|error| error.to_string())?;
        let mut entries = list_devices_for_model(&paths, Some(query.trim()), ProgrammerModel::T48)
            .map_err(|error| error.to_string())?;
        entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        Ok(entries
            .into_iter()
            .take(100)
            .map(|entry| CatalogEntry {
                name: entry.name,
                manufacturer: entry.manufacturer,
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn chip_detail(name: String) -> Result<ChipDetail, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = DatabasePaths::resolve(None, None, None).map_err(|error| error.to_string())?;
        let chip =
            find_device(&paths, &name, ProgrammerModel::T48).map_err(|error| error.to_string())?;
        Ok(ChipDetail {
            code_memory_bytes: chip.code_memory_bytes(),
            pin_count: chip.package_details.pin_count,
            adapter_code: chip.package_details.adapter,
            expected_id: (chip.chip_id_bytes_count > 0).then_some(chip.chip_id),
            name: chip.name,
            manufacturer: chip.manufacturer,
            capabilities: ChipCapabilities {
                read: unvalidated(),
                program: unvalidated(),
                erase: unvalidated(),
                verify: unvalidated(),
            },
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
