//! Wire contracts for future chip jobs. No chip operations are enabled by these types.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionMethod {
    Zif,
    Icsp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobOperation {
    ReadId,
    Read,
    BlankCheck,
    Verify,
    Program,
    Erase,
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
