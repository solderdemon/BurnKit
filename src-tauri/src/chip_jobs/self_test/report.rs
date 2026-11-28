//! The library's self-test findings as a report per test group and pin.
//!
//! The library numbers its 56 pin drivers 1-56: 1-40 are the ZIF socket
//! pins, numbered as the socket placement diagram numbers them, and 41-56
//! are the ICSP connector pins J1-J16. A driver fails a test when it does
//! not read back the level it was switched to; another driver that reads
//! that level while only the tested one is on is a possible short, and the
//! report names it as the failing pin, since a pin stuck at a level follows
//! every driver of a group that sets the same level.

use minipro_core::{HardwareCheckReport, SelfTestGroup};
use serde::{Deserialize, Serialize};

const ZIF_DRIVERS: u8 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Vpp,
    Vcc,
    Gnd,
    Logic0,
    Logic1,
}

impl From<SelfTestGroup> for Group {
    fn from(group: SelfTestGroup) -> Self {
        match group {
            SelfTestGroup::Vpp => Self::Vpp,
            SelfTestGroup::Vcc => Self::Vcc,
            SelfTestGroup::Gnd => Self::Gnd,
            SelfTestGroup::Logic0 => Self::Logic0,
            SelfTestGroup::Logic1 => Self::Logic1,
        }
    }
}

/// A pin driver and where it comes out: a ZIF socket pin or an ICSP pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverPin {
    /// The library's driver number, 1-56.
    pub driver: u8,
    /// The ZIF socket pin, 1-40.
    pub zif: Option<u8>,
    /// The ICSP connector pin, J1-J16.
    pub icsp: Option<u8>,
}

impl DriverPin {
    pub fn new(driver: u8) -> Self {
        let on_zif = (1..=ZIF_DRIVERS).contains(&driver);
        Self {
            driver,
            zif: on_zif.then_some(driver),
            icsp: (driver > ZIF_DRIVERS).then(|| driver - ZIF_DRIVERS),
        }
    }
}

/// A driver whose test found a fault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverFailure {
    /// The driver switched on.
    pub pin: DriverPin,
    /// It did not read back the level it was switched to.
    pub wrong_level: bool,
    /// Other drivers that read that level too: possible shorts.
    pub followers: Vec<DriverPin>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupReport {
    pub group: Group,
    /// The drivers this group switched on.
    pub tested: usize,
    pub failures: Vec<DriverFailure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    pub group: Group,
    pub pin: DriverPin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestReport {
    pub passed: bool,
    /// Every group and both protection checks ran.
    pub completed: bool,
    pub groups: Vec<GroupReport>,
    /// The overcurrent flag that stopped the test inside a group.
    pub overcurrent_trip: Option<Trip>,
    /// Whether the overcurrent protection tripped on VPP and on VCC
    /// against ground; `None` when the test stopped before the check.
    pub vpp_protection: Option<bool>,
    pub vcc_protection: Option<bool>,
    /// The error count the library reports.
    pub error_count: u32,
    /// The ZIF pins with a fault, ascending, for the socket diagram.
    pub failing_zif_pins: Vec<u8>,
    /// The ICSP pins (J numbers) with a fault, ascending.
    pub failing_icsp_pins: Vec<u8>,
}

pub fn map(result: &HardwareCheckReport) -> SelfTestReport {
    let mut faulty: Vec<u8> = Vec::new();
    let groups = result
        .groups
        .iter()
        .map(|group| GroupReport {
            group: group.group.into(),
            tested: group.checks.len(),
            failures: group
                .checks
                .iter()
                .filter(|check| check.state_ok == Some(false) || !check.followers.is_empty())
                .map(|check| {
                    let wrong_level = check.state_ok == Some(false);
                    if wrong_level {
                        faulty.push(check.pin);
                    }
                    faulty.extend(&check.followers);
                    DriverFailure {
                        pin: DriverPin::new(check.pin),
                        wrong_level,
                        followers: check
                            .followers
                            .iter()
                            .copied()
                            .map(DriverPin::new)
                            .collect(),
                    }
                })
                .collect(),
        })
        .collect();
    let overcurrent_trip = result.overcurrent_trip.map(|trip| {
        faulty.push(trip.pin);
        Trip {
            group: trip.group.into(),
            pin: DriverPin::new(trip.pin),
        }
    });
    faulty.sort_unstable();
    faulty.dedup();
    let (zif, icsp): (Vec<u8>, Vec<u8>) = faulty.into_iter().partition(|&pin| pin <= ZIF_DRIVERS);
    SelfTestReport {
        passed: result.passed(),
        completed: result.overcurrent_trip.is_none()
            && result.vpp_protection_ok.is_some()
            && result.vcc_protection_ok.is_some(),
        groups,
        overcurrent_trip,
        vpp_protection: result.vpp_protection_ok,
        vcc_protection: result.vcc_protection_ok,
        error_count: result.errors,
        failing_zif_pins: zif,
        failing_icsp_pins: icsp.into_iter().map(|pin| pin - ZIF_DRIVERS).collect(),
    }
}
