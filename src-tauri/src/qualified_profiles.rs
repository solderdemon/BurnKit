//! Bundled profiles and capabilities validated for chip jobs. They were
//! validated on one programmer model only and stay unavailable on others.

use crate::{jobs::JobOperation, model_profile::ModelProfile};
use minipro_core::{
    database::{DatabasePaths, DbSource, find_device},
    device::Device,
    error::MiniproError,
    zif::device_to_zif,
};
use serde::Serialize;

pub const QUALIFIED_CHIP: &str = "SST39SF040";

pub fn is_candidate(name: &str) -> bool {
    name == QUALIFIED_CHIP || crate::pld::is_atf_profile(name)
}

pub fn find(name: &str) -> Result<Device, MiniproError> {
    find_device(
        &qualified_database(),
        name,
        ModelProfile::qualified().model(),
    )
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

pub fn placement(chip: &Device, profile: ModelProfile) -> Option<ZifPlacement> {
    if !profile.runs_qualified_profiles() {
        return None;
    }
    let qualified_flash = chip.name == QUALIFIED_CHIP
        && chip.package_details.pin_count == 32
        && chip.package_details.adapter == 0
        && chip.flags.has_chip_id
        && chip.chip_id == 0xBFB7
        && chip.code_memory_bytes() == 524_288;
    if !qualified_flash && !crate::pld::supported(chip) {
        return None;
    }
    let spec = profile.zif();
    let pin_count = usize::from(chip.package_details.pin_count);
    Some(ZifPlacement {
        socket_pins: spec.pins,
        chip_pin_to_socket: (1..=pin_count)
            .filter_map(|pin| device_to_zif(&spec, pin, pin_count))
            .collect(),
    })
}

pub fn supports_operation(chip: &Device, operation: JobOperation, profile: ModelProfile) -> bool {
    if !profile.runs_qualified_profiles() {
        return false;
    }
    if crate::pld::supported(chip) {
        return matches!(
            operation,
            JobOperation::Read | JobOperation::Program | JobOperation::Verify | JobOperation::Erase
        );
    }
    placement(chip, profile).is_some()
        && (!operation.is_destructive()
            || (chip.flags.can_erase
                && chip.blank_value == 0xff
                && profile.pin_check_gate_applies(chip)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    pub(crate) socket_pins: usize,
    pub(crate) chip_pin_to_socket: Vec<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use minipro_core::device::ProgrammerModel;

    const OPERATIONS: [JobOperation; 6] = [
        JobOperation::Read,
        JobOperation::ReadId,
        JobOperation::BlankCheck,
        JobOperation::Program,
        JobOperation::Erase,
        JobOperation::Verify,
    ];

    #[test]
    fn qualified_profiles_run_only_on_the_qualified_model() {
        let t48 = ModelProfile::new(ProgrammerModel::T48);
        let flash = find(QUALIFIED_CHIP).unwrap();
        let pld = find("ATF22V10C").unwrap();
        assert!(placement(&flash, t48).is_some());
        assert!(placement(&pld, t48).is_some());
        assert!(supports_operation(&flash, JobOperation::Erase, t48));
        assert!(supports_operation(&pld, JobOperation::Program, t48));
        for model in [
            ProgrammerModel::Tl866a,
            ProgrammerModel::Tl866cs,
            ProgrammerModel::Tl866iiPlus,
            ProgrammerModel::T56,
            ProgrammerModel::T76,
        ] {
            let profile = ModelProfile::new(model);
            assert!(placement(&flash, profile).is_none(), "{model}");
            assert!(placement(&pld, profile).is_none(), "{model}");
            for operation in OPERATIONS {
                assert!(!supports_operation(&flash, operation, profile), "{model}");
                assert!(!supports_operation(&pld, operation, profile), "{model}");
            }
        }
    }
}
