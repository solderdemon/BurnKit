use crate::jobs::{JobOperation, JobRejection};
use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, DbSource, find_device, list_devices_for_model},
    device::{Device, ProgrammerModel},
    operations,
    zif::{device_to_zif, zif_spec},
};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub const QUALIFIED_CHIP: &str = "SST39SF040";

#[derive(Clone, Default)]
pub struct HardwareLock {
    claimed: Arc<AtomicBool>,
    pub invalid: Arc<AtomicBool>,
}

pub struct HardwareReservation(Arc<AtomicBool>);

impl Drop for HardwareReservation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl HardwareLock {
    pub fn reserve(&self) -> Result<HardwareReservation, JobRejection> {
        self.claim(true)
    }

    /// Connection checks must still run after a cleanup failure so that a
    /// reconnected programmer can revalidate the session.
    pub fn reserve_for_check(&self) -> Result<HardwareReservation, JobRejection> {
        self.claim(false)
    }

    fn claim(&self, require_valid: bool) -> Result<HardwareReservation, JobRejection> {
        self.claimed
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| JobRejection::Busy)?;
        let reservation = HardwareReservation(self.claimed.clone());
        if require_valid && self.invalid.load(Ordering::Acquire) {
            return Err(JobRejection::Unavailable {
                message: "The programmer session is invalid. Disconnect and reconnect the programmer, then check the connection before retrying.".into(),
            });
        }
        Ok(reservation)
    }

    /// Call only after a fresh handle has been opened and interrogated.
    pub fn revalidate(&self) {
        self.invalid.store(false, Ordering::Release);
    }
}

pub fn qualified_database() -> DatabasePaths {
    DatabasePaths {
        infoic: DbSource::Embedded(include_bytes!(
            "../vendor/minipro-core/embedded/infoic.xml.gz"
        )),
        logicic: DbSource::Embedded(include_bytes!(
            "../vendor/minipro-core/embedded/logicic.xml.gz"
        )),
        algorithms: None,
    }
}

pub fn placement(chip: &Device) -> Option<ZifPlacement> {
    if chip.name != QUALIFIED_CHIP
        || chip.package_details.pin_count != 32
        || chip.package_details.adapter != 0
        || !chip.flags.has_chip_id
        || chip.chip_id != 0xBFB7
        || chip.code_memory_bytes() != 524_288
    {
        return None;
    }
    let spec = zif_spec(ProgrammerModel::T48);
    let pin_count = usize::from(chip.package_details.pin_count);
    Some(ZifPlacement {
        socket_pins: spec.pins,
        chip_pin_to_socket: (1..=pin_count)
            .filter_map(|pin| device_to_zif(&spec, pin, pin_count))
            .collect(),
    })
}

pub fn supports_operation(chip: &Device, operation: JobOperation) -> bool {
    placement(chip).is_some()
        && (!operation.is_destructive()
            || (chip.flags.can_erase
                && chip.blank_value == 0xff
                && operations::pin_check_gate_applies(ProgrammerModel::T48, false, chip)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    socket_pins: usize,
    chip_pin_to_socket: Vec<usize>,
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
    placement: Option<ZifPlacement>,
    capabilities: ChipCapabilities,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipCapabilities {
    read: ActionAvailability,
    read_id: ActionAvailability,
    blank_check: ActionAvailability,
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
/// A successful interrogation of a freshly opened handle revalidates a session
/// that a failed cleanup had invalidated.
#[tauri::command]
pub async fn check_programmer(
    lock: tauri::State<'_, HardwareLock>,
) -> Result<ProgrammerStatus, String> {
    let reservation = lock
        .reserve_for_check()
        .map_err(|reason| reason.to_string())?;
    let hardware = lock.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reservation = reservation;
        let handle = MiniproHandle::open().map_err(|error| error.to_string())?;
        hardware.revalidate();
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
        let paths = if name == QUALIFIED_CHIP {
            qualified_database()
        } else {
            DatabasePaths::resolve(None, None, None).map_err(|error| error.to_string())?
        };
        let chip =
            find_device(&paths, &name, ProgrammerModel::T48).map_err(|error| error.to_string())?;
        let placement = if name == QUALIFIED_CHIP {
            placement(&chip)
        } else {
            None
        };
        let action = |operation| {
            if supports_operation(&chip, operation) {
                ActionAvailability {
                    available: true,
                    reason: "",
                }
            } else {
                unvalidated()
            }
        };
        let capabilities = ChipCapabilities {
            read: action(JobOperation::Read),
            read_id: if chip.flags.has_chip_id {
                action(JobOperation::ReadId)
            } else {
                ActionAvailability {
                    available: false,
                    reason: "This chip has no electronic ID.",
                }
            },
            blank_check: action(JobOperation::BlankCheck),
            program: action(JobOperation::Program),
            erase: action(JobOperation::Erase),
            verify: action(JobOperation::Verify),
        };
        Ok(ChipDetail {
            code_memory_bytes: chip.code_memory_bytes(),
            pin_count: chip.package_details.pin_count,
            adapter_code: chip.package_details.adapter,
            expected_id: (chip.chip_id_bytes_count > 0).then_some(chip.chip_id),
            name: chip.name,
            manufacturer: chip.manufacturer,
            placement,
            capabilities,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_reservation_serializes_consumers_and_rejects_invalid_sessions() {
        let hardware = HardwareLock::default();
        let worker = hardware.clone();
        let reservation = hardware.reserve().unwrap();
        assert!(matches!(worker.reserve(), Err(JobRejection::Busy)));
        drop(reservation);
        let reservation = worker.reserve().unwrap();
        worker.invalid.store(true, Ordering::Release);
        drop(reservation);
        assert!(matches!(
            hardware.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));
        assert!(matches!(
            worker.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));
    }

    #[test]
    fn connection_check_revalidates_an_invalid_session() {
        let hardware = HardwareLock::default();
        hardware.invalid.store(true, Ordering::Release);
        assert!(matches!(
            hardware.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));

        let reservation = hardware.reserve_for_check().unwrap();
        assert!(matches!(hardware.reserve(), Err(JobRejection::Busy)));
        hardware.revalidate();
        assert!(matches!(hardware.reserve(), Err(JobRejection::Busy)));
        drop(reservation);
        assert!(hardware.reserve().is_ok());
    }

    #[test]
    fn supported_profile_maps_the_dip_to_the_usb_end() {
        let paths = qualified_database();
        let chip = find_device(&paths, QUALIFIED_CHIP, ProgrammerModel::T48).unwrap();
        assert!(supports_operation(&chip, JobOperation::Program));
        assert!(supports_operation(&chip, JobOperation::Erase));
        assert!(supports_operation(&chip, JobOperation::Verify));
        let placement = placement(&chip).unwrap();
        assert_eq!(placement.socket_pins, 40);
        assert_eq!(
            &placement.chip_pin_to_socket[..16],
            &(1..=16).collect::<Vec<_>>()
        );
        assert_eq!(
            &placement.chip_pin_to_socket[16..],
            &(25..=40).collect::<Vec<_>>()
        );

        let map = minipro_core::database::get_pin_map(&paths.infoic, chip.pin_map & 0xFF)
            .unwrap()
            .unwrap();
        assert!(!map.mask.is_empty());
        assert!(
            map.mask
                .iter()
                .all(|pin| placement.chip_pin_to_socket.contains(&usize::from(*pin)))
        );
    }

    #[test]
    fn catalog_search_accepts_part_numbers_and_manufacturers() {
        let paths = qualified_database();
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
