//! The library's logic IC test result as a report per vector and per pin.
//!
//! The library applies every catalog vector twice, once with the pin
//! pull-ups and once with the pull-downs, and counts a pin as wrong where an
//! expected output level disagrees with either pass. This report keeps the
//! same rule and names, for each failing vector, the pins that differed.

use minipro_core::{device::Device, protocol::LogicTestResult};
use serde::{Deserialize, Serialize};

use crate::{model_profile::ModelProfile, support};

/// Pin states as the library encodes the catalog's `01LHCZXGV` tokens.
const STATE_SYMBOLS: &[u8; 9] = b"01LHCZXGV";
const LOW: u8 = 2;
const HIGH: u8 = 3;
const HIGH_Z: u8 = 5;

/// The output level a vector expects on a pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Expected {
    Low,
    High,
    HighZ,
}

/// What a pin read in the two passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Observed {
    /// Low in both passes.
    Low,
    /// High in both passes.
    High,
    /// High with the pull-ups and low with the pull-downs: nothing drives
    /// the pin.
    Floating,
    /// Low with the pull-ups and high with the pull-downs.
    Inverted,
}

impl Observed {
    fn from_passes(pull_up: u8, pull_down: u8) -> Self {
        match (pull_up != 0, pull_down != 0) {
            (false, false) => Self::Low,
            (true, true) => Self::High,
            (true, false) => Self::Floating,
            (false, true) => Self::Inverted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinMismatch {
    /// The chip pin, one-based.
    pub pin: u16,
    /// Its ZIF socket position, as the placement diagram shows it.
    pub socket_pin: Option<usize>,
    pub expected: Expected,
    pub observed: Observed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailingVector {
    /// The zero-based vector, in the catalog's order.
    pub vector: u16,
    /// The whole vector in the catalog's notation, pin 1 first.
    pub pattern: String,
    pub pins: Vec<PinMismatch>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicReport {
    pub passed: bool,
    pub pin_count: u16,
    pub vector_count: u16,
    /// Pin mismatches across all vectors, as the library counts them.
    pub mismatch_count: u32,
    pub failing_vectors: Vec<FailingVector>,
    /// Every pin that differed in some vector, ascending.
    pub failing_pins: Vec<u16>,
    /// The chip pins whose output any vector checks, ascending.
    pub checked_pins: Vec<u16>,
}

fn expected(state: u8) -> Option<Expected> {
    match state {
        LOW => Some(Expected::Low),
        HIGH => Some(Expected::High),
        HIGH_Z => Some(Expected::HighZ),
        _ => None,
    }
}

/// Whether the two passes disagree with the expected level, by the
/// library's rule in `build_logic_test_result`.
fn differs(expected: Expected, pull_up: u8, pull_down: u8) -> bool {
    match expected {
        Expected::Low => pull_up != 0 || pull_down != 0,
        Expected::High => pull_up == 0 || pull_down == 0,
        Expected::HighZ => pull_up == 0 || pull_down != 0,
    }
}

/// A vector in the catalog's notation, pin 1 first.
pub(super) fn pattern(states: &[u8]) -> String {
    states
        .iter()
        .map(|&state| {
            STATE_SYMBOLS
                .get(usize::from(state))
                .map_or('?', |&symbol| char::from(symbol))
                .to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Maps a library result to the report. Fails when the result's size or
/// mismatch count does not fit the rule above, rather than reporting pins
/// that were not measured.
pub fn map(
    result: &LogicTestResult,
    chip: &Device,
    profile: ModelProfile,
) -> Result<LogicReport, String> {
    let pins = usize::from(result.pin_count);
    let cells = pins * usize::from(result.vector_count);
    if pins == 0
        || result.vectors.len() != cells
        || result.step1.len() != cells
        || result.step2.len() != cells
    {
        return Err("The programmer returned a logic test result of an unexpected size.".into());
    }
    let mut failing_vectors = Vec::new();
    let mut failing_pins = Vec::new();
    let mut checked_pins = Vec::new();
    let mut mismatch_count = 0u32;
    for (vector, states) in result.vectors.chunks(pins).enumerate() {
        let offset = vector * pins;
        let mut mismatches = Vec::new();
        for (index, &state) in states.iter().enumerate() {
            let Some(expected) = expected(state) else {
                continue;
            };
            let pin = index as u16 + 1;
            checked_pins.push(pin);
            let (pull_up, pull_down) = (result.step1[offset + index], result.step2[offset + index]);
            if differs(expected, pull_up, pull_down) {
                mismatches.push(PinMismatch {
                    pin,
                    socket_pin: support::socket_position(chip, profile, usize::from(pin)),
                    expected,
                    observed: Observed::from_passes(pull_up, pull_down),
                });
                failing_pins.push(pin);
            }
        }
        if !mismatches.is_empty() {
            mismatch_count += mismatches.len() as u32;
            failing_vectors.push(FailingVector {
                vector: vector as u16,
                pattern: pattern(states),
                pins: mismatches,
            });
        }
    }
    if mismatch_count != result.errors || result.pass != (mismatch_count == 0) {
        return Err("The logic test result does not match its own mismatch count.".into());
    }
    for list in [&mut failing_pins, &mut checked_pins] {
        list.sort_unstable();
        list.dedup();
    }
    Ok(LogicReport {
        passed: result.pass,
        pin_count: result.pin_count,
        vector_count: result.vector_count,
        mismatch_count,
        failing_vectors,
        failing_pins,
        checked_pins,
    })
}
