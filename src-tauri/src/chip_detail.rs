//! Chip details for the inspector: memory, package, placement, support tier,
//! and why each operation is enabled or disabled.

use crate::chip_jobs::logic::{self, LogicDetail};
use crate::jobs::{JobOperation, MemoryRegion};
use crate::mcu_config::{self, ConfigField};
use crate::model_profile::{ConnectedModel, ModelProfile};
use crate::support::{
    self, ChipSupport, SupportSummary, ZifPlacement,
    adapter::{self, AdapterGuide},
    icsp::{self, IcspGuide},
};
use minipro_core::{
    database::find_device,
    device::{ChipConfig, ChipType, Device},
    error::MiniproError,
};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChipDetail {
    programmer_model: String,
    name: String,
    manufacturer: String,
    code_memory_bytes: usize,
    /// The EEPROM of an MCU that can be read, for Read, Verify, and Program.
    data_memory_bytes: Option<usize>,
    /// The value of an erased byte, as Blank Check expects it.
    blank_value: u8,
    fuse_count: Option<usize>,
    standard_fuse_count: Option<usize>,
    omitted_signature: Option<OmittedSignature>,
    additional_regions: Vec<AdditionalRegion>,
    pin_count: u8,
    adapter_code: u8,
    /// The package as the catalog names it, when the chip needs an adapter
    /// and so has no direct placement.
    adapter_package: Option<String>,
    /// The package and adapter guidance of a chip that needs an adapter.
    adapter: Option<AdapterGuide>,
    expected_id: Option<u32>,
    /// Program and Erase clear the chip's write protection first.
    clears_write_protection: bool,
    /// Erase clears the whole MCU: code, EEPROM, and lock bits, and on some
    /// parts the configuration.
    erases_whole_chip: bool,
    placement: Option<ZifPlacement>,
    /// The ICSP wiring on this model, where the catalog allows in-circuit
    /// programming and the library has a table for the chip's class.
    icsp: Option<IcspGuide>,
    support: SupportSummary,
    /// In the socket, or over ICSP for an in-circuit-only entry.
    capabilities: ChipCapabilities,
    /// Over ICSP, where the chip has ICSP wiring on this model.
    icsp_capabilities: Option<ChipCapabilities>,
    /// The test vectors and power pins of a logic IC.
    logic: Option<LogicDetail>,
    /// The configuration words of an MCU that Read Config can read.
    configuration: Option<Vec<ConfigField>>,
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
struct ChipCapabilities {
    read: ActionAvailability,
    read_id: ActionAvailability,
    blank_check: ActionAvailability,
    program: ActionAvailability,
    erase: ActionAvailability,
    verify: ActionAvailability,
    check_contacts: ActionAvailability,
    logic_test: ActionAvailability,
    read_config: ActionAvailability,
    write_config: ActionAvailability,
}

#[derive(Serialize)]
struct ActionAvailability {
    available: bool,
    reason: &'static str,
}

/// Chips that a support rule may cover come from the bundled catalog the
/// rules were written against; others from the resolved catalog.
pub(crate) fn resolve_chip(
    name: &str,
    profile: ModelProfile,
) -> Result<(Device, ChipSupport), String> {
    let model = profile.model();
    if support::may_support(model, name) {
        match support::find(name, model) {
            Ok(chip) => {
                let support = ChipSupport::resolve_default(&chip, profile);
                return Ok((chip, support));
            }
            Err(MiniproError::DeviceNotFound(_)) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    let paths = crate::logic_catalog::resolve_paths().map_err(|error| error.to_string())?;
    let chip = find_device(&paths, name, model).map_err(|error| error.to_string())?;
    Ok((chip, ChipSupport::unmatched(profile)))
}

fn capabilities(chip: &Device, support: &ChipSupport) -> ChipCapabilities {
    let action = |operation| {
        let reason = support.reason(chip, operation);
        ActionAvailability {
            available: reason.is_empty(),
            reason,
        }
    };
    ChipCapabilities {
        read: action(JobOperation::Read),
        read_id: action(JobOperation::ReadId),
        blank_check: action(JobOperation::BlankCheck),
        program: action(JobOperation::Program),
        erase: action(JobOperation::Erase),
        verify: action(JobOperation::Verify),
        check_contacts: action(JobOperation::CheckContacts),
        logic_test: action(JobOperation::LogicTest),
        read_config: action(JobOperation::ReadConfig),
        write_config: action(JobOperation::WriteConfig),
    }
}

fn detail(chip: Device, support: &ChipSupport, profile: ModelProfile) -> ChipDetail {
    let icsp = icsp::guide(&chip, profile.model());
    let icsp_capabilities = icsp
        .as_ref()
        .map(|_| capabilities(&chip, &ChipSupport::resolve_icsp(&chip, profile)));
    ChipDetail {
        programmer_model: profile.model().to_string(),
        code_memory_bytes: chip.code_memory_bytes(),
        data_memory_bytes: MemoryRegion::Data
            .bytes(&chip)
            .filter(|_| support.allows(JobOperation::Read)),
        blank_value: chip.blank_value as u8,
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
        adapter_package: support::adapter_package(&chip, profile),
        adapter: adapter_guide(&chip, support, profile),
        expected_id: (chip.chip_id_bytes_count > 0).then_some(chip.chip_id),
        clears_write_protection: support.allows(JobOperation::Program)
            && support::clears_write_protection(&chip),
        erases_whole_chip: chip.chip_type == ChipType::Mcu as u32
            && chip.flags.can_erase
            && (support.allows(JobOperation::Erase) || support.allows(JobOperation::Program)),
        placement: support.placement(&chip, profile),
        icsp,
        support: support.summary(),
        capabilities: capabilities(&chip, support),
        icsp_capabilities,
        logic: logic::detail(&chip),
        configuration: mcu_config::layout(&chip)
            .filter(|_| support.allows(JobOperation::ReadConfig)),
        name: chip.name,
        manufacturer: chip.manufacturer,
    }
}

/// The adapter guidance. Like a direct placement, the adapter's placement
/// is shown only where the chip has an enabled operation on this model.
fn adapter_guide(
    chip: &Device,
    support: &ChipSupport,
    profile: ModelProfile,
) -> Option<AdapterGuide> {
    let mut guide = adapter::guide(chip, profile)?;
    if !support.shows_placement()
        && let Some(dip) = &mut guide.dip_equivalent
    {
        dip.placement = None;
    }
    Some(guide)
}

#[tauri::command]
pub async fn chip_detail(
    name: String,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<ChipDetail, String> {
    let profile = connected.profile();
    tauri::async_runtime::spawn_blocking(move || {
        let (chip, support) = resolve_chip(&name, profile)?;
        Ok(detail(chip, &support, profile))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{SupportTier, UNQUALIFIED_MODEL, bundled_database};
    use minipro_core::device::ProgrammerModel;

    #[test]
    fn supported_profile_maps_the_dip_to_the_usb_end() {
        let paths = bundled_database();
        let profile = ModelProfile::new(ProgrammerModel::T48);
        let (chip, support) = resolve_chip("SST39SF040", profile).unwrap();
        assert!(support.allows(JobOperation::Program));
        assert!(support.allows(JobOperation::Erase));
        assert!(support.allows(JobOperation::Verify));
        let placement = support.placement(&chip, profile).unwrap();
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
    fn detail_carries_the_tier_and_the_disabled_reason() {
        let t48 = ModelProfile::new(ProgrammerModel::T48);
        let (chip, support) = resolve_chip("SST39SF040", t48).unwrap();
        let flash = detail(chip, &support, t48);
        assert_eq!(flash.support.tier(), SupportTier::Verified);
        assert!(flash.capabilities.erase.available);
        assert!(flash.placement.is_some());
        assert!(flash.capabilities.check_contacts.available);

        let tl866 = ModelProfile::new(ProgrammerModel::Tl866iiPlus);
        let (chip, support) = resolve_chip("SST39SF040", tl866).unwrap();
        let unqualified = detail(chip, &support, tl866);
        assert_eq!(unqualified.support.tier(), SupportTier::Unavailable);
        assert_eq!(unqualified.capabilities.read.reason, UNQUALIFIED_MODEL);
        assert!(unqualified.placement.is_none());
        assert_eq!(
            unqualified.capabilities.check_contacts.reason,
            UNQUALIFIED_MODEL
        );

        let (chip, support) = resolve_chip("ATMEGA328P@DIP28", t48).unwrap();
        let mcu = detail(chip, &support, t48);
        assert!(mcu.capabilities.read.available);
        assert!(mcu.capabilities.program.available);
        assert!(mcu.erases_whole_chip);
        assert_eq!(mcu.data_memory_bytes, Some(1024));
        assert_eq!(mcu.support.tier(), SupportTier::Experimental);
        assert_eq!(flash_data_memory(), None);

        // An in-circuit-only entry runs over ICSP, behind the ID check and
        // without a contact check or a placement.
        let (chip, support) = resolve_chip("PIC18F24J10(ISP)", t48).unwrap();
        let in_circuit = detail(chip, &support, t48);
        assert_eq!(in_circuit.support.tier(), SupportTier::Experimental);
        assert!(in_circuit.capabilities.read.available);
        assert!(in_circuit.capabilities.program.available);
        assert!(!in_circuit.capabilities.check_contacts.available);
        assert!(in_circuit.placement.is_none());
        assert!(in_circuit.icsp.as_ref().unwrap().in_circuit_only);
        let icsp = in_circuit.icsp_capabilities.unwrap();
        assert!(icsp.program.available && icsp.write_config.available);

        // A socket MCU has both: the socket's contact check, and ICSP.
        let (chip, support) = resolve_chip("ATMEGA328P@DIP28", t48).unwrap();
        let both = detail(chip, &support, t48);
        assert!(both.capabilities.check_contacts.available);
        let icsp = both.icsp_capabilities.unwrap();
        assert!(icsp.program.available);
        assert!(!icsp.check_contacts.available);

        // Over ICSP a chip without an ID is read-only.
        let (chip, support) = resolve_chip("AT24C256", t48).unwrap();
        let eeprom = detail(chip, &support, t48);
        assert!(eeprom.capabilities.program.available);
        let icsp = eeprom.icsp_capabilities.unwrap();
        assert!(icsp.read.available);
        assert_eq!(icsp.program.reason, crate::support::NO_ID_OVER_ICSP);
        assert!(!icsp.erase.available);
    }

    fn flash_data_memory() -> Option<usize> {
        let t48 = ModelProfile::new(ProgrammerModel::T48);
        let (chip, support) = resolve_chip("SST39SF040", t48).unwrap();
        detail(chip, &support, t48).data_memory_bytes
    }

    #[test]
    fn adapter_packages_name_the_adapter_instead_of_a_placement() {
        let t48 = ModelProfile::new(ProgrammerModel::T48);
        let (chip, support) = resolve_chip("W25Q64FV@SOIC8", t48).unwrap();
        let spi = detail(chip, &support, t48);
        assert_eq!(spi.support.tier(), SupportTier::Experimental);
        assert!(spi.capabilities.read.available);
        assert!(spi.capabilities.erase.available);
        assert!(spi.clears_write_protection);
        assert!(spi.placement.is_none());
        assert_eq!(spi.adapter_package.as_deref(), Some("SOIC8"));
        let guide = spi.adapter.unwrap();
        let dip = guide.dip_equivalent.unwrap();
        assert_eq!(dip.name, "W25Q64FV");
        assert_eq!(dip.placement.unwrap().socket_pins, 40);

        // On a model BurnKit has not qualified, the DIP version is named
        // but no placement is drawn.
        let tl866 = ModelProfile::new(ProgrammerModel::Tl866iiPlus);
        let (chip, support) = resolve_chip("W25Q64FV@SOIC8", tl866).unwrap();
        let unqualified = detail(chip, &support, tl866);
        if let Some(dip) = unqualified.adapter.and_then(|guide| guide.dip_equivalent) {
            assert_eq!(dip.placement, None);
        }

        let (chip, support) = resolve_chip("SST39SF040", t48).unwrap();
        let direct = detail(chip, &support, t48);
        assert!(direct.placement.is_some());
        assert_eq!(direct.adapter_package, None);
        assert_eq!(direct.adapter, None);
    }
}
