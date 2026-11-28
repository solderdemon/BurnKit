//! Logic IC tests: one catalog part against its test vectors, as a chip
//! job, and auto-find, which tries the catalog's parts with the chip's pin
//! count when the part is unmarked.

pub mod auto_find;
mod report;
#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod tests;

use minipro_core::{
    MiniproHandle,
    device::{Device, LOGIC_VCC_VOLTAGES},
    error::{MiniproError, Result},
    operations,
};
use serde::Serialize;

use super::updates::JobUpdates;
use crate::{
    jobs::{JobPhase, JobResult},
    model_profile::ModelProfile,
};

pub use auto_find::AutoFindReport;
pub use report::LogicReport;

/// Vector states that put the supply and ground on a pin (`V`, `G`).
const SUPPLY: u8 = 8;
const GROUND: u8 = 7;

/// What the inspector shows of a logic IC's test.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDetail {
    vector_count: usize,
    /// Each vector in the catalog's notation, pin 1 first.
    vectors: Vec<String>,
    /// The catalog supply voltage, in the library's notation (`5`, `3.3`).
    supply: Option<&'static str>,
    supply_pins: Vec<u16>,
    ground_pins: Vec<u16>,
}

/// The name of a logic supply code in the library's voltage table.
pub(crate) fn supply_name(code: u8) -> Option<&'static str> {
    LOGIC_VCC_VOLTAGES
        .iter()
        .find(|&&(_, value)| value == code)
        .map(|&(name, _)| name)
}

/// The pins that the vectors power and ground. The catalog marks them the
/// same way in every vector of a part, so the first vector is read.
fn power_pins(chip: &Device) -> (Vec<u16>, Vec<u16>) {
    let pins = usize::from(chip.package_details.pin_count);
    let first = chip
        .vectors
        .as_deref()
        .and_then(|vectors| vectors.get(..pins))
        .unwrap_or_default();
    let positions = |state| {
        first
            .iter()
            .enumerate()
            .filter(|&(_, &value)| value == state)
            .map(|(index, _)| index as u16 + 1)
            .collect()
    };
    (positions(SUPPLY), positions(GROUND))
}

fn vectors(chip: &Device) -> Vec<String> {
    let pins = usize::from(chip.package_details.pin_count).max(1);
    chip.vectors
        .as_deref()
        .unwrap_or_default()
        .chunks_exact(pins)
        .map(report::pattern)
        .collect()
}

pub fn detail(chip: &Device) -> Option<LogicDetail> {
    if !is_logic(chip) {
        return None;
    }
    let (supply_pins, ground_pins) = power_pins(chip);
    Some(LogicDetail {
        vector_count: chip.vector_count,
        vectors: vectors(chip),
        supply: supply_name(chip.voltages.vcc),
        supply_pins,
        ground_pins,
    })
}

pub(crate) fn is_logic(chip: &Device) -> bool {
    chip.chip_type == minipro_core::device::ChipType::Logic as u32
}

/// The Logic Test job inside the open transaction.
pub(super) fn test(
    handle: &mut MiniproHandle,
    chip: &Device,
    updates: &JobUpdates,
) -> Result<JobResult> {
    updates.progress(JobPhase::Transfer, None);
    let result = operations::logic_ic_test(handle)?;
    let profile = ModelProfile::new(handle.info.model);
    report::map(&result, chip, profile)
        .map(JobResult::LogicTest)
        .map_err(MiniproError::Protocol)
}
