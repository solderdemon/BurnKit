//! Bundled profiles and capabilities validated for chip jobs.

use crate::jobs::JobOperation;
use minipro_core::{
    database::{DatabasePaths, DbSource, find_device},
    device::{Device, ProgrammerModel},
    error::MiniproError,
    operations,
    zif::{device_to_zif, zif_spec},
};
use serde::Serialize;

pub const QUALIFIED_CHIP: &str = "SST39SF040";

pub fn is_candidate(name: &str) -> bool {
    name == QUALIFIED_CHIP || crate::pld::is_atf_profile(name)
}

pub fn find(name: &str) -> Result<Device, MiniproError> {
    find_device(&qualified_database(), name, ProgrammerModel::T48)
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
    let qualified_flash = chip.name == QUALIFIED_CHIP
        && chip.package_details.pin_count == 32
        && chip.package_details.adapter == 0
        && chip.flags.has_chip_id
        && chip.chip_id == 0xBFB7
        && chip.code_memory_bytes() == 524_288;
    if !qualified_flash && !crate::pld::supported(chip) {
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
    if crate::pld::supported(chip) {
        return matches!(
            operation,
            JobOperation::Read | JobOperation::Program | JobOperation::Verify | JobOperation::Erase
        );
    }
    placement(chip).is_some()
        && (!operation.is_destructive()
            || (chip.flags.can_erase
                && chip.blank_value == 0xff
                && operations::pin_check_gate_applies(ProgrammerModel::T48, false, chip)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    pub(crate) socket_pins: usize,
    pub(crate) chip_pin_to_socket: Vec<usize>,
}
