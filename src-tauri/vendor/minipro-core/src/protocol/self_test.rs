//! Structured result of the programmer's hardware self-test (BurnKit).
//!
//! The upstream self-test (`minipro -t`) only prints its findings. The T48
//! implementation records the same findings here while printing them as
//! before, so a frontend can show which pin driver failed in which test.
//! Driver pins are numbered as the library's pin tables number them:
//! 1-40 are the ZIF socket pins and 41-56 the ICSP connector pins J1-J16.

/// One test group of the self-test, in the order the test runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfTestGroup {
    /// Each VPP-capable driver switched on alone, read against pull-downs.
    Vpp,
    /// Each VCC-capable driver switched on alone, read against pull-downs.
    Vcc,
    /// Each GND-capable driver switched on alone, read against pull-ups.
    Gnd,
    /// Each I/O driver driven low alone, read against pull-ups.
    Logic0,
    /// Each I/O driver driven high alone, read against pull-downs.
    Logic1,
}

impl SelfTestGroup {
    /// The name the library prints for this group.
    pub fn name(self) -> &'static str {
        match self {
            Self::Vpp => "VPP",
            Self::Vcc => "VCC",
            Self::Gnd => "GND",
            Self::Logic0 => "logic 0",
            Self::Logic1 => "logic 1",
        }
    }
}

/// One driver switched on within a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverCheck {
    /// The driver pin switched on (1-56).
    pub pin: u8,
    /// Whether the pin read back the expected level. `None` for a driver
    /// that has no read-back (the unconnected ICSP pins), which the
    /// library does not grade.
    pub state_ok: Option<bool>,
    /// Other drivers that read the tested level while only this one was
    /// switched on, which the library reports as a possible short.
    pub followers: Vec<u8>,
}

/// The drivers one group switched on, in the order it switched them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfTestGroupResult {
    pub group: SelfTestGroup,
    pub checks: Vec<DriverCheck>,
}

/// The overcurrent flag tripped while a group tested a driver. The library
/// stops the self-test there, resets the drivers, and ends the transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OvercurrentTrip {
    pub group: SelfTestGroup,
    pub pin: u8,
}

/// Everything the self-test found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HardwareCheckReport {
    /// The groups that ran, the last one possibly cut short by `overcurrent_trip`.
    pub groups: Vec<SelfTestGroupResult>,
    pub overcurrent_trip: Option<OvercurrentTrip>,
    /// Whether the overcurrent protection tripped when VPP driver 1 was
    /// switched on against GND driver 1. `None` when the test stopped
    /// before this check.
    pub vpp_protection_ok: Option<bool>,
    /// The same for VCC driver 1 against GND driver 1.
    pub vcc_protection_ok: Option<bool>,
    /// The error count the library prints at the end.
    pub errors: u32,
}

impl HardwareCheckReport {
    /// Every group ran, both protection checks tripped, and nothing failed.
    pub fn passed(&self) -> bool {
        self.overcurrent_trip.is_none()
            && self.errors == 0
            && self.vpp_protection_ok == Some(true)
            && self.vcc_protection_ok == Some(true)
    }
}
