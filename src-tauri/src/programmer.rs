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
        catalog_matches(&paths, &query)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn catalog_matches(paths: &DatabasePaths, query: &str) -> Result<Vec<CatalogEntry>, String> {
    let query = query.trim().to_ascii_lowercase();
    let mut entries = list_devices_for_model(paths, None, ProgrammerModel::T48)
        .map_err(|error| error.to_string())?;
    if !query.is_empty() {
        entries.retain(|entry| {
            entry.name.to_ascii_lowercase().contains(&query)
                || entry.manufacturer.to_ascii_lowercase().contains(&query)
        });
    }
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(entries
        .into_iter()
        .take(100)
        .map(|entry| CatalogEntry {
            name: entry.name,
            manufacturer: entry.manufacturer,
        })
        .collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    use minipro_core::database::DbSource;

    #[test]
    fn catalog_search_accepts_part_numbers_and_manufacturers() {
        let paths = DatabasePaths {
            infoic: DbSource::Embedded(include_bytes!(
                "../vendor/minipro-core/embedded/infoic.xml.gz"
            )),
            logicic: DbSource::Embedded(include_bytes!(
                "../vendor/minipro-core/embedded/logicic.xml.gz"
            )),
            algorithms: None,
        };
        let entries = catalog_matches(&paths, " sst39sf040 ").unwrap();
        let entry = entries
            .iter()
            .find(|entry| entry.name == "SST39SF040")
            .unwrap();
        let chip = find_device(&paths, &entry.name, ProgrammerModel::T48).unwrap();
        assert_eq!(chip.code_memory_bytes(), 524_288);

        let entries = catalog_matches(&paths, " winbond ").unwrap();
        assert!(!entries.is_empty());
        assert!(
            entries
                .iter()
                .any(|entry| !entry.name.to_ascii_lowercase().contains("winbond"))
        );
        assert!(
            entries
                .iter()
                .all(|entry| entry.manufacturer.eq_ignore_ascii_case("winbond")
                    || entry.name.to_ascii_lowercase().contains("winbond"))
        );
    }
}
