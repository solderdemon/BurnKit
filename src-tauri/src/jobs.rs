//! Wire contracts for chip jobs.

use serde::{Deserialize, Serialize};

use crate::buffers::BufferMetadata;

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
}

impl JobOperation {
    pub fn uses_image(self) -> bool {
        matches!(self, Self::Program | Self::Verify)
    }

    pub fn is_destructive(self) -> bool {
        matches!(self, Self::Program | Self::Erase)
    }
}

/// The target and buffer revision are captured at submission and never follow UI selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRequest {
    pub operation: JobOperation,
    pub chip_name: String,
    pub connection: ConnectionMethod,
    pub region: String,
    pub image: Option<BufferReference>,
    #[serde(default)]
    pub confirmed: bool,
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
    PinContact {
        bad_pins: Vec<u16>,
    },
    Success {
        message: String,
    },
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
            region: "code".into(),
            image: Some(BufferReference {
                id: "image-1".into(),
                revision: 42,
            }),
            confirmed: true,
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
}
