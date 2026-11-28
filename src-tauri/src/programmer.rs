use crate::chip_category::ChipCategory;
use crate::jobs::{JobOperation, JobRejection};
use crate::model_profile::{ConnectedModel, ModelProfile};
use crate::qualified_profiles::{self, ZifPlacement, placement, supports_operation};
use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, DbSource, find_device, list_devices_for_model},
    device::{ChipConfig, Device, ProgrammerModel},
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{
    Arc, LazyLock, Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgrammerStatus {
    model: String,
    firmware: String,
    supported: bool,
    socket_pins: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    name: String,
    manufacturer: String,
    category: ChipCategory,
}

struct IndexedChip {
    entry: CatalogEntry,
    name: String,
    manufacturer: String,
}

const CATALOG_LIMIT: usize = 100;
type CatalogIndex = Arc<Result<Vec<IndexedChip>, String>>;
static BUNDLED_CATALOGS: LazyLock<Mutex<HashMap<ProgrammerModel, CatalogIndex>>> =
    LazyLock::new(Default::default);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipDetail {
    programmer_model: String,
    name: String,
    manufacturer: String,
    code_memory_bytes: usize,
    fuse_count: Option<usize>,
    standard_fuse_count: Option<usize>,
    omitted_signature: Option<OmittedSignature>,
    additional_regions: Vec<AdditionalRegion>,
    pin_count: u8,
    adapter_code: u8,
    expected_id: Option<u32>,
    placement: Option<ZifPlacement>,
    capabilities: ChipCapabilities,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OmittedSignature {
    full_fuse_count: usize,
    profile: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum AdditionalRegion {
    DataMemory,
    DataMemory2,
    Configuration,
    LockBits,
}

fn additional_regions(chip: &Device) -> Vec<AdditionalRegion> {
    let mut regions = Vec::new();
    if chip.data_memory_size > 0 {
        regions.push(AdditionalRegion::DataMemory);
    }
    if chip.data_memory2_size > 0 {
        regions.push(AdditionalRegion::DataMemory2);
    }
    match &chip.config {
        Some(ChipConfig::Mcu(config)) => {
            if !config.fuses.is_empty() {
                regions.push(AdditionalRegion::Configuration);
            }
            if !config.locks.is_empty() {
                regions.push(AdditionalRegion::LockBits);
            }
        }
        Some(ChipConfig::Pld(_)) if !crate::pld::supported(chip) => {
            regions.push(AdditionalRegion::Configuration)
        }
        Some(ChipConfig::Pld(_)) => {}
        None => {}
    }
    regions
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

pub const UNQUALIFIED_MODEL: &str =
    "Chip operations have not been validated on this programmer model.";

fn unvalidated(profile: ModelProfile) -> ActionAvailability {
    ActionAvailability {
        available: false,
        reason: if profile.runs_qualified_profiles() {
            "This chip and operation have not been validated on a T48."
        } else {
            UNQUALIFIED_MODEL
        },
    }
}

/// Detect programmer USB devices without opening or claiming their interfaces.
/// A missing programmer returns the catalog to the default model profile.
#[tauri::command]
pub async fn programmer_present(
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<bool, String> {
    let present = tauri::async_runtime::spawn_blocking(|| {
        nusb::list_devices()
            .map(|devices| {
                devices
                    .into_iter()
                    .any(|device| is_programmer_usb_id(device.vendor_id(), device.product_id()))
            })
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    if !present {
        connected.set(None);
    }
    Ok(present)
}

fn is_programmer_usb_id(vendor: u16, product: u16) -> bool {
    matches!(
        (vendor, product),
        (0x04d8, 0xe11c) | (0xa466, 0x0a53) | (0xa466, 0x1a86)
    )
}

/// Opens the first supported programmer and reports its actual model and firmware.
/// The reported model selects the model profile for the catalog and chip details.
/// A successful interrogation of a freshly opened handle revalidates a session
/// that a failed cleanup had invalidated.
#[tauri::command]
pub async fn check_programmer(
    lock: tauri::State<'_, HardwareLock>,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<ProgrammerStatus, String> {
    let reservation = lock
        .reserve_for_check()
        .map_err(|reason| reason.to_string())?;
    let hardware = lock.inner().clone();
    let connected = connected.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reservation = reservation;
        let handle = MiniproHandle::open().map_err(|error| {
            connected.set(None);
            error.to_string()
        })?;
        hardware.revalidate();
        connected.set(Some(handle.info.model));
        let profile = ModelProfile::new(handle.info.model);
        Ok(ProgrammerStatus {
            model: handle.info.model.to_string(),
            firmware: handle.info.firmware_str.clone(),
            supported: profile.runs_qualified_profiles(),
            socket_pins: profile.socket_pins(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn search_catalog(
    query: String,
    category: Option<ChipCategory>,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<Vec<CatalogEntry>, String> {
    let model = connected.profile().model();
    tauri::async_runtime::spawn_blocking(move || {
        let paths = DatabasePaths::resolve(None, None, None).map_err(|error| error.to_string())?;
        if matches!(paths.infoic, DbSource::Embedded(_))
            && matches!(paths.logicic, DbSource::Embedded(_))
        {
            let index = bundled_catalog(&paths, model);
            return Ok(catalog_matches(
                index.as_ref().as_ref().map_err(Clone::clone)?,
                &query,
                category,
            ));
        }
        Ok(catalog_matches(
            &load_catalog(&paths, model)?,
            &query,
            category,
        ))
    })
    .await
    .map_err(|error| error.to_string())?
}

fn bundled_catalog(paths: &DatabasePaths, model: ProgrammerModel) -> CatalogIndex {
    let mut catalogs = BUNDLED_CATALOGS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Arc::clone(
        catalogs
            .entry(model)
            .or_insert_with(|| Arc::new(load_catalog(paths, model))),
    )
}

fn load_catalog(paths: &DatabasePaths, model: ProgrammerModel) -> Result<Vec<IndexedChip>, String> {
    let mut entries =
        list_devices_for_model(paths, None, model).map_err(|error| error.to_string())?;
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(entries
        .into_iter()
        .map(|entry| IndexedChip {
            name: entry.name.to_ascii_lowercase(),
            manufacturer: entry.manufacturer.to_ascii_lowercase(),
            entry: CatalogEntry {
                category: ChipCategory::classify(entry.chip_type, entry.protocol_id),
                name: entry.name,
                manufacturer: entry.manufacturer,
            },
        })
        .collect())
}

fn catalog_matches(
    index: &[IndexedChip],
    query: &str,
    category: Option<ChipCategory>,
) -> Vec<CatalogEntry> {
    let query = query.trim().to_ascii_lowercase();
    let in_category = |chip: &&IndexedChip| category.is_none_or(|c| chip.entry.category == c);
    if query.is_empty() {
        return index
            .iter()
            .filter(in_category)
            .take(CATALOG_LIMIT)
            .map(|chip| chip.entry.clone())
            .collect();
    }

    let mut groups: [Vec<&IndexedChip>; 4] = Default::default();
    for chip in index.iter().filter(in_category) {
        if !query
            .split_whitespace()
            .all(|term| chip.name.contains(term) || chip.manufacturer.contains(term))
        {
            continue;
        }
        let rank = if chip.name == query {
            0
        } else if chip.name.starts_with(&query) {
            1
        } else if query
            .split_whitespace()
            .any(|term| chip.name.contains(term))
        {
            2
        } else {
            3
        };
        if groups[rank].len() < CATALOG_LIMIT {
            groups[rank].push(chip);
        }
    }
    groups
        .into_iter()
        .flatten()
        .take(CATALOG_LIMIT)
        .map(|chip| chip.entry.clone())
        .collect()
}

#[tauri::command]
pub async fn chip_detail(
    name: String,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<ChipDetail, String> {
    let profile = connected.profile();
    tauri::async_runtime::spawn_blocking(move || {
        let model = profile.model();
        let bundled = profile.runs_qualified_profiles() && qualified_profiles::is_candidate(&name);
        let (chip, allow_jobs) = if bundled {
            match qualified_profiles::find(&name) {
                Ok(chip) => (chip, true),
                Err(minipro_core::error::MiniproError::DeviceNotFound(_)) => {
                    let paths = DatabasePaths::resolve(None, None, None)
                        .map_err(|error| error.to_string())?;
                    (
                        find_device(&paths, &name, model).map_err(|error| error.to_string())?,
                        false,
                    )
                }
                Err(error) => return Err(error.to_string()),
            }
        } else {
            let paths =
                DatabasePaths::resolve(None, None, None).map_err(|error| error.to_string())?;
            (
                find_device(&paths, &name, model).map_err(|error| error.to_string())?,
                false,
            )
        };
        let placement = allow_jobs.then(|| placement(&chip, profile)).flatten();
        let action = |operation| {
            if allow_jobs && supports_operation(&chip, operation, profile) {
                ActionAvailability {
                    available: true,
                    reason: "",
                }
            } else {
                unvalidated(profile)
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
            programmer_model: model.to_string(),
            code_memory_bytes: chip.code_memory_bytes(),
            fuse_count: crate::pld::fuse_count(&chip),
            standard_fuse_count: crate::pld::standard_fuse_count(&chip),
            omitted_signature: crate::pld::omitted_signature(&chip).map(
                |(full_fuse_count, profile)| OmittedSignature {
                    full_fuse_count,
                    profile,
                },
            ),
            additional_regions: additional_regions(&chip),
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
    #[test]
    fn detects_known_programmer_usb_ids() {
        assert!(super::is_programmer_usb_id(0xa466, 0x0a53));
        assert!(super::is_programmer_usb_id(0xa466, 0x1a86));
        assert!(super::is_programmer_usb_id(0x04d8, 0xe11c));
        assert!(!super::is_programmer_usb_id(0xa466, 0xffff));
    }

    use super::*;
    use crate::qualified_profiles::{QUALIFIED_CHIP, qualified_database};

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
        let profile = ModelProfile::new(ProgrammerModel::T48);
        let chip = find_device(&paths, QUALIFIED_CHIP, profile.model()).unwrap();
        assert!(supports_operation(&chip, JobOperation::Program, profile));
        assert!(supports_operation(&chip, JobOperation::Erase, profile));
        assert!(supports_operation(&chip, JobOperation::Verify, profile));
        let placement = placement(&chip, profile).unwrap();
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
        let index = load_catalog(&paths, ProgrammerModel::T48).unwrap();
        let entries = catalog_matches(&index, " sst39sf040 ", None);
        let entry = &entries[0];
        assert_eq!(entry.name, "SST39SF040");
        let chip = find_device(&paths, &entry.name, ProgrammerModel::T48).unwrap();
        assert_eq!(chip.code_memory_bytes(), 524_288);

        let entries = catalog_matches(&index, " winbond ", None);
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

        let entry = entries
            .iter()
            .find(|entry| entry.manufacturer.eq_ignore_ascii_case("winbond"))
            .unwrap();
        let mixed = catalog_matches(&index, &format!("{}  WINBOND", entry.name), None);
        assert!(mixed.iter().any(|chip| chip.name == entry.name));
        assert_eq!(catalog_matches(&index, "", None).len(), CATALOG_LIMIT);

        assert_eq!(
            entries_category(&index, "SST39SF040"),
            ChipCategory::NorFlash
        );
        assert_eq!(entries_category(&index, "ATF22V10C"), ChipCategory::Pld);
        let nand = catalog_matches(&index, "", Some(ChipCategory::Nand));
        assert_eq!(nand.len(), CATALOG_LIMIT);
        assert!(
            nand.iter()
                .all(|entry| entry.category == ChipCategory::Nand)
        );
        assert!(catalog_matches(&index, "sst39sf040", Some(ChipCategory::Mcu)).is_empty());
    }

    #[test]
    fn catalog_and_unvalidated_reason_follow_the_model() {
        let paths = qualified_database();
        let t48 = load_catalog(&paths, ProgrammerModel::T48).unwrap();
        let t56 = load_catalog(&paths, ProgrammerModel::T56).unwrap();
        assert!(!t56.is_empty());
        assert_ne!(t48.len(), t56.len());
        assert_eq!(
            unvalidated(ModelProfile::new(ProgrammerModel::T48)).reason,
            "This chip and operation have not been validated on a T48."
        );
        assert_eq!(
            unvalidated(ModelProfile::new(ProgrammerModel::T56)).reason,
            UNQUALIFIED_MODEL
        );
    }

    fn entries_category(index: &[IndexedChip], name: &str) -> ChipCategory {
        catalog_matches(index, name, None)[0].category
    }
}
