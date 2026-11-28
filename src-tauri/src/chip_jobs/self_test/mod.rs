//! The programmer self-test: the library's hardware check (`minipro -t`) as
//! a job, with its findings per test group and pin driver.
//!
//! The test switches every VPP, VCC, and GND driver on alone and drives
//! every I/O pin low and high, reading all pins back each time, then
//! switches VPP and VCC on against ground to see the overcurrent protection
//! trip. Anything in the socket or on the ICSP connector would take that
//! power and fail the test, so the request must carry the user's
//! confirmation that the socket is empty. Only the T48's self-test records
//! its findings, so other models are refused.

mod report;
#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use minipro_core::{MiniproHandle, device::ProgrammerModel, operations};
use serde::Deserialize;
use tauri::{State, ipc::Channel};

use super::{ChipJobs, launch, operation_error, updates::JobUpdates};
use crate::{
    jobs::{JobPhase, JobProgress, JobRejection, JobResult},
    model_profile::{ConnectedModel, ModelProfile},
    programmer::HardwareLock,
    trace::JobTraces,
};

pub use report::SelfTestReport;

pub const UNCONFIRMED: &str =
    "Confirm that the ZIF socket and the ICSP connector are empty before starting the self-test.";
pub const UNSUPPORTED_MODEL: &str = "The programmer self-test is available on the T48 only. BurnKit has not qualified it on this model.";

/// The model whose self-test BurnKit runs.
const SELF_TEST_MODEL: ProgrammerModel = ProgrammerModel::T48;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestRequest {
    /// The user confirmed that nothing is in the socket or on the ICSP
    /// connector.
    pub socket_empty_confirmed: bool,
}

pub(super) fn admit(request: &SelfTestRequest, profile: ModelProfile) -> Result<(), JobRejection> {
    if profile.model() != SELF_TEST_MODEL {
        return Err(JobRejection::Unavailable {
            message: UNSUPPORTED_MODEL.into(),
        });
    }
    if !request.socket_empty_confirmed {
        return Err(JobRejection::InvalidRequest {
            message: UNCONFIRMED.into(),
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn start_self_test(
    request: SelfTestRequest,
    on_progress: Channel<JobProgress>,
    hardware: State<'_, HardwareLock>,
    jobs: State<'_, Arc<ChipJobs>>,
    connected: State<'_, ConnectedModel>,
    traces: State<'_, Arc<JobTraces>>,
) -> Result<String, JobRejection> {
    admit(&request, connected.profile())?;
    let reservation = hardware.reserve()?;
    launch(
        &jobs,
        reservation,
        on_progress,
        |id| traces.begin_self_test(id),
        move |updates, _| run(updates),
    )
}

fn run(updates: &JobUpdates) -> JobResult {
    match updates.trace.open() {
        Ok(mut handle) => execute(&mut handle, updates),
        Err(error) => operation_error(error.to_string(), true, false, false),
    }
}

/// Runs the self-test on an opened programmer. After any error the pin
/// driver state is unknown, so the programmer must be reconnected.
pub(super) fn execute(handle: &mut MiniproHandle, updates: &JobUpdates) -> JobResult {
    if handle.info.model != SELF_TEST_MODEL {
        return operation_error(
            format!("Expected a {SELF_TEST_MODEL}. Found {}.", handle.info.model),
            true,
            false,
            false,
        );
    }
    updates.progress(JobPhase::Transfer, None);
    match operations::hardware_check_report(handle) {
        Ok(result) => {
            updates.progress(JobPhase::Cleanup, None);
            JobResult::SelfTest(report::map(&result))
        }
        Err(error) => operation_error(error.to_string(), true, false, false),
    }
}
