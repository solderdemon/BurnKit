use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, atomic::Ordering},
};

use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, find_device},
    device::{Device, ProgrammerModel},
    error::MiniproError,
    operations,
};
use tauri::{State, ipc::Channel};

use crate::{
    buffers::BufferStore,
    jobs::{
        ConnectionMethod, JobOperation, JobPhase, JobProgress, JobRejection, JobRequest, JobResult,
        JobStatus,
    },
    programmer::{HardwareLock, QUALIFIED_CHIP, placement, qualified_database},
    transaction::{self, TransactionError},
};

const HISTORY_LIMIT: usize = 16;

#[derive(Default)]
pub struct ReadJobs {
    history: Mutex<JobHistory>,
}

#[derive(Default)]
struct JobHistory {
    last_id: u64,
    statuses: VecDeque<(String, JobStatus)>,
}

impl JobHistory {
    fn start(&mut self) -> JobProgress {
        self.last_id += 1;
        let progress = JobProgress {
            job_id: self.last_id.to_string(),
            phase: JobPhase::Preflight,
            bytes_done: None,
            bytes_total: None,
        };
        self.statuses.push_back((
            progress.job_id.clone(),
            JobStatus::Running {
                progress: progress.clone(),
            },
        ));
        if self.statuses.len() > HISTORY_LIMIT {
            self.statuses.pop_front();
        }
        progress
    }
}

struct JobUpdates {
    jobs: Arc<ReadJobs>,
    id: String,
    events: Channel<JobProgress>,
}

impl JobUpdates {
    fn progress(&self, phase: JobPhase, bytes: Option<(usize, usize)>) {
        let progress = JobProgress {
            job_id: self.id.clone(),
            phase,
            bytes_done: bytes.map(|(done, _)| done as u64),
            bytes_total: bytes.map(|(_, total)| total as u64),
        };
        if let Ok(mut history) = self.jobs.history.lock()
            && let Some((id, status)) = history.statuses.back_mut()
            && *id == self.id
        {
            *status = JobStatus::Running {
                progress: progress.clone(),
            };
        }
        let _ = self.events.send(progress);
    }
}

fn validate_request(request: &JobRequest) -> Result<(), JobRejection> {
    if request.connection != ConnectionMethod::Zif
        || request.region != "code"
        || request.image.is_some()
    {
        return Err(JobRejection::InvalidRequest {
            message: "Read-only chip jobs use ZIF and the code region without an image.".into(),
        });
    }
    if !matches!(
        request.operation,
        JobOperation::Read | JobOperation::ReadId | JobOperation::BlankCheck
    ) || request.chip_name != QUALIFIED_CHIP
    {
        return Err(JobRejection::Unavailable {
            message: "This chip and operation are unavailable on the T48.".into(),
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn start_job(
    request: JobRequest,
    on_progress: Channel<JobProgress>,
    hardware: State<'_, HardwareLock>,
    jobs: State<'_, Arc<ReadJobs>>,
    buffers: State<'_, Arc<BufferStore>>,
) -> Result<String, JobRejection> {
    validate_request(&request)?;
    let reservation = hardware.reserve()?;
    let progress = jobs
        .history
        .lock()
        .map_err(|_| JobRejection::Unavailable {
            message: "The job history is unavailable.".into(),
        })?
        .start();
    let id = progress.job_id.clone();
    let _ = on_progress.send(progress);
    let updates = JobUpdates {
        jobs: Arc::clone(&jobs),
        id: id.clone(),
        events: on_progress,
    };
    let hardware = hardware.inner().clone();
    let buffers = Arc::clone(&buffers);
    tauri::async_runtime::spawn_blocking(move || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            run(&request, &updates, &hardware, &buffers)
        }))
        .unwrap_or_else(|_| operation_error("The chip job stopped unexpectedly.", false, false));
        if let Ok(mut history) = updates.jobs.history.lock()
            && let Some((job_id, status)) = history.statuses.back_mut()
            && *job_id == updates.id
        {
            *status = JobStatus::Finished { result };
            drop(reservation);
        }
    });
    Ok(id)
}

#[tauri::command]
pub async fn job_status(id: String, jobs: State<'_, Arc<ReadJobs>>) -> Result<JobStatus, String> {
    jobs.history
        .lock()
        .map_err(|_| "The job history is unavailable.")?
        .statuses
        .iter()
        .find(|(job_id, _)| *job_id == id)
        .map(|(_, status)| status.clone())
        .ok_or_else(|| "This chip job is no longer in the history.".into())
}

enum ReadOutcome {
    Dump(Vec<u8>),
    Report(JobResult),
}

fn run(
    request: &JobRequest,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    buffers: &BufferStore,
) -> JobResult {
    let paths = qualified_database();
    let chip = match find_device(&paths, &request.chip_name, ProgrammerModel::T48) {
        Ok(chip) if placement(&chip).is_some() => Arc::new(chip),
        Ok(_) => {
            return operation_error(
                "The bundled chip profile does not match the supported ZIF configuration.",
                false,
                false,
            );
        }
        Err(error) => return operation_error(error.to_string(), false, false),
    };
    let mut handle = match MiniproHandle::open() {
        Ok(handle) => handle,
        Err(error) => return operation_error(error.to_string(), true, false),
    };
    if handle.info.model != ProgrammerModel::T48 {
        return operation_error(
            format!("Expected a T48. Found {}.", handle.info.model),
            true,
            false,
        );
    }

    let outcome = transaction::run(
        &mut handle,
        |handle| {
            handle.begin_transaction(Arc::clone(&chip))?;
            transfer(handle, &chip, &paths, request.operation, updates)
        },
        |handle| {
            updates.progress(JobPhase::Cleanup, None);
            handle.end_transaction()
        },
    );

    match outcome {
        Ok(ReadOutcome::Dump(bytes)) => match buffers.publish_dump(&chip, bytes) {
            Ok(buffer) => JobResult::ReadComplete { buffer },
            Err(reason) => operation_error(reason, false, false),
        },
        Ok(ReadOutcome::Report(result)) => result,
        Err(TransactionError::Operation(error)) => operation_error(
            error.to_string(),
            error.is_usb_communication_error(),
            matches!(error, MiniproError::Overcurrent { .. }),
        ),
        Err(TransactionError::OperationPanicked) => operation_error(
            "The chip operation stopped unexpectedly. The transaction ended.",
            false,
            false,
        ),
        Err(cleanup_error) => {
            hardware.invalid.store(true, Ordering::Release);
            let message = match cleanup_error {
                TransactionError::Cleanup(error) => {
                    format!("Could not end the programmer transaction. {error}")
                }
                _ => "Programmer cleanup stopped unexpectedly.".into(),
            };
            operation_error(
                format!("{message} Disconnect the programmer and restart BurnKit before retrying."),
                true,
                false,
            )
        }
    }
}

fn transfer(
    handle: &mut MiniproHandle,
    chip: &Device,
    paths: &DatabasePaths,
    operation: JobOperation,
    updates: &JobUpdates,
) -> minipro_core::error::Result<ReadOutcome> {
    if operations::pin_check_gate_applies(handle.info.model, false, chip) {
        let report = operations::pin_contact_check(handle, &paths.infoic)?;
        if !report.bad_pins.is_empty() {
            return Ok(ReadOutcome::Report(JobResult::PinContact {
                bad_pins: report.bad_pins,
            }));
        }
    }
    let id = operations::chip_id_info(handle)?;
    if operation == JobOperation::ReadId || !id.is_match {
        return Ok(ReadOutcome::Report(JobResult::ChipId {
            expected: id.expected,
            observed: id.id,
            matches: id.is_match,
        }));
    }

    match operation {
        JobOperation::Read => {
            updates.progress(JobPhase::Transfer, Some((0, chip.code_memory_bytes())));
            let mut last_percent = 0;
            let bytes = operations::read_chip_buffer(
                handle,
                0,
                Some(&mut |done, total| {
                    let percent = done * 100 / total.max(1);
                    if percent > last_percent {
                        last_percent = percent;
                        updates.progress(JobPhase::Transfer, Some((done, total)));
                    }
                }),
            )?;
            Ok(ReadOutcome::Dump(bytes))
        }
        JobOperation::BlankCheck => {
            updates.progress(JobPhase::Transfer, None);
            blank_check_result(operations::blank_check(handle), chip.blank_value as u8)
                .map(ReadOutcome::Report)
        }
        _ => Err(MiniproError::UnsupportedOperation),
    }
}

fn blank_check_result(
    result: minipro_core::error::Result<()>,
    blank_value: u8,
) -> minipro_core::error::Result<JobResult> {
    let first_non_blank_address = match result {
        Ok(()) => None,
        Err(MiniproError::NotBlank { address }) => Some(address),
        Err(error) => return Err(error),
    };
    Ok(JobResult::BlankCheck {
        blank_value,
        first_non_blank_address,
    })
}

fn operation_error(
    message: impl Into<String>,
    requires_reconnect: bool,
    check_placement: bool,
) -> JobResult {
    JobResult::OperationError {
        message: message.into(),
        target_may_have_changed: false,
        requires_reconnect,
        check_placement,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_job_rejects_writes_variants_and_unsupported_connection() {
        let mut request = JobRequest {
            operation: JobOperation::Read,
            chip_name: QUALIFIED_CHIP.into(),
            connection: ConnectionMethod::Zif,
            region: "code".into(),
            image: None,
        };
        assert!(validate_request(&request).is_ok());
        request.operation = JobOperation::Program;
        assert!(matches!(
            validate_request(&request),
            Err(JobRejection::Unavailable { .. })
        ));
        request.operation = JobOperation::ReadId;
        request.chip_name = "SST39SF040@PLCC32".into();
        assert!(matches!(
            validate_request(&request),
            Err(JobRejection::Unavailable { .. })
        ));
        request.chip_name = QUALIFIED_CHIP.into();
        request.connection = ConnectionMethod::Icsp;
        assert!(matches!(
            validate_request(&request),
            Err(JobRejection::InvalidRequest { .. })
        ));
    }

    #[test]
    fn blank_nonblank_and_operation_error_are_distinct() {
        assert_eq!(
            blank_check_result(Ok(()), 0xFF).unwrap(),
            JobResult::BlankCheck {
                blank_value: 0xFF,
                first_non_blank_address: None
            }
        );
        assert_eq!(
            blank_check_result(Err(MiniproError::NotBlank { address: 0 }), 0xFF).unwrap(),
            JobResult::BlankCheck {
                blank_value: 0xFF,
                first_non_blank_address: Some(0)
            }
        );
        assert!(matches!(
            blank_check_result(Err(MiniproError::NoProgrammerFound), 0xFF),
            Err(MiniproError::NoProgrammerFound)
        ));
    }
}
