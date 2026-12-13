//! Wire contracts for chip jobs.

use serde::{Deserialize, Serialize};

use crate::buffers::{BufferMetadata, compare::Run};
use crate::chip_jobs::logic::{AutoFindReport, LogicReport};
use crate::chip_jobs::self_test::SelfTestReport;
pub use crate::chip_jobs::serial::SerialPatch;
use crate::chip_jobs::spi_detect::SpiDetectReport;
use crate::mcu_config::{ConfigValue, ConfigWrite};
pub use crate::memory_region::MemoryRegion;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionMethod {
    Zif,
    Icsp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobOperation {
    ReadId,
    Read,
    BlankCheck,
    Verify,
    Program,
    Erase,
    /// Only the pin contact check: it writes nothing to the chip.
    CheckContacts,
    /// A logic IC against its catalog test vectors.
    LogicTest,
    /// The fuse words, user IDs, and lock bits of an MCU.
    ReadConfig,
    WriteConfig,
}

impl JobOperation {
    pub fn uses_image(self) -> bool {
        matches!(self, Self::Program | Self::Verify)
    }

    pub fn is_destructive(self) -> bool {
        matches!(self, Self::Program | Self::Erase | Self::WriteConfig)
    }
}

/// The target and buffer revision are captured at submission and never follow UI selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRequest {
    pub operation: JobOperation,
    pub chip_name: String,
    pub connection: ConnectionMethod,
    /// Over ICSP, power the target from the programmer's VCC.
    #[serde(default)]
    pub icsp_power: bool,
    pub region: MemoryRegion,
    pub image: Option<BufferReference>,
    #[serde(default)]
    pub confirmed: bool,
    /// Set for a stable read: Read the region this many times and accept
    /// it only when every pass agrees. `None` is a single read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u8>,
    /// The steps of a Program job. `None` runs all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<ProgramOptions>,
    /// The values of a Write Config job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<ConfigWrite>,
    /// The serial number a Program job writes into its image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<SerialPatch>,
}

/// The steps around the write of a Program job, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramOptions {
    pub check_contacts: bool,
    pub check_id: bool,
    pub erase: bool,
    pub blank_check: bool,
    /// Do not write blocks that only hold the blank value.
    pub skip_blank: bool,
    pub verify: bool,
}

impl Default for ProgramOptions {
    fn default() -> Self {
        Self {
            check_contacts: true,
            check_id: true,
            erase: true,
            blank_check: true,
            skip_blank: true,
            verify: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferReference {
    pub id: String,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobPhase {
    Preflight,
    /// The pin contact and chip ID checks of a Program job.
    Contacts,
    ChipId,
    Erase,
    Transfer,
    Verification,
    Cleanup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub job_id: String,
    pub phase: JobPhase,
    pub bytes_done: Option<u64>,
    pub bytes_total: Option<u64>,
    /// The one-based pass of a stable read in progress, and the pass count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_count: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobResult {
    ReadComplete {
        buffer: BufferMetadata,
    },
    ChipId {
        expected: u32,
        observed: u32,
        matches: bool,
    },
    BlankCheck {
        blank_value: u8,
        first_non_blank_address: Option<u32>,
    },
    /// The pin contact check, standalone or before a job's read or write
    /// phase. Inside a job it is reported only when it stops the job.
    PinContact(ContactReport),
    Success {
        message: String,
    },
    /// A stable read whose passes disagreed. Nothing was published.
    UnstableRead(UnstableReport),
    /// A logic IC test, passed or failed, per vector and pin.
    LogicTest(LogicReport),
    /// The logic parts whose test vectors an unmarked chip passed.
    LogicAutoFind(AutoFindReport),
    /// The JEDEC ID of an SPI flash and the catalog parts that carry it.
    SpiDetect(SpiDetectReport),
    /// The programmer self-test, per test group and pin driver.
    SelfTest(SelfTestReport),
    /// The configuration of an MCU, as read or as read back after a write.
    Configuration(ConfigReport),
    VerificationMismatch {
        address: Option<u64>,
        expected: Option<u8>,
        actual: Option<u8>,
    },
    OperationError {
        message: String,
        target_may_have_changed: bool,
        requires_reconnect: bool,
        check_placement: bool,
    },
}

/// The configuration words the chip returned. After a write, `written`
/// names the words written and `unset` those that read back otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigReport {
    pub values: Vec<ConfigValue>,
    pub written: Vec<String>,
    pub unset: Vec<UnsetWord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsetWord {
    pub name: String,
    pub expected: u16,
    pub actual: u16,
}

/// What a pin contact check measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContactOutcome {
    /// Every tested pin makes contact.
    Contact,
    /// Some tested pins make no contact.
    NoContact,
    /// No tested pin makes contact: most likely an empty socket or an open
    /// lever rather than that many bad contacts.
    EmptySocket,
    /// The check did not measure anything for this chip. Not a pass.
    NotAvailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactReport {
    pub outcome: ContactOutcome,
    /// The chip pins without contact, in ascending order.
    pub bad_pins: Vec<u16>,
    /// The ZIF socket positions of `bad_pins`, in the same order, from the
    /// mapping the socket placement uses.
    pub bad_socket_pins: Vec<usize>,
    /// The chip pins the check measured.
    pub tested_pins: Vec<u16>,
}

/// Where the passes of a stable read disagreed. Every later pass is
/// compared with pass 1; an address differs when any pass disagrees there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnstableReport {
    pub passes: u8,
    /// The one-based passes whose bytes differ from pass 1.
    pub differing_passes: Vec<u8>,
    pub differing_bytes: u64,
    pub run_count: u64,
    /// The first runs of differing addresses, bounded; `run_count` covers all.
    pub runs: Vec<Run>,
    pub last_address: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum JobStatus {
    Running { progress: JobProgress },
    Finished { result: JobResult },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "camelCase")]
pub enum JobRejection {
    Busy,
    InvalidRequest { message: String },
    Unavailable { message: String },
}

impl std::fmt::Display for JobRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Busy => f.write_str("The programmer is busy."),
            Self::InvalidRequest { message } | Self::Unavailable { message } => {
                f.write_str(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_request_round_trips_with_captured_revision() {
        let request = JobRequest {
            operation: JobOperation::Program,
            chip_name: "example (DIP8)".into(),
            connection: ConnectionMethod::Zif,
            icsp_power: false,
            region: MemoryRegion::Code,
            image: Some(BufferReference {
                id: "image-1".into(),
                revision: 42,
            }),
            confirmed: true,
            passes: None,
            program: None,
            config: None,
            serial: None,
        };
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(json["chipName"], "example (DIP8)");
        assert_eq!(json["image"]["revision"], 42);
        assert_eq!(serde_json::from_value::<JobRequest>(json).unwrap(), request);
    }

    #[test]
    fn terminal_results_are_distinct_and_use_camel_case() {
        let result = JobResult::OperationError {
            message: "USB disconnected".into(),
            target_may_have_changed: true,
            requires_reconnect: true,
            check_placement: false,
        };
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["kind"], "operationError");
        assert_eq!(json["targetMayHaveChanged"], true);
        assert_eq!(serde_json::from_value::<JobResult>(json).unwrap(), result);
        assert_eq!(
            serde_json::to_value(JobRejection::Busy).unwrap()["reason"],
            "busy"
        );
    }

    #[test]
    fn contact_reports_carry_chip_pins_and_socket_positions() {
        let result = JobResult::PinContact(ContactReport {
            outcome: ContactOutcome::NoContact,
            bad_pins: vec![3, 28],
            bad_socket_pins: vec![3, 36],
            tested_pins: vec![1, 2, 3, 28],
        });
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["kind"], "pinContact");
        assert_eq!(json["outcome"], "noContact");
        assert_eq!(json["badSocketPins"][1], 36);
        assert_eq!(serde_json::from_value::<JobResult>(json).unwrap(), result);
    }
}
