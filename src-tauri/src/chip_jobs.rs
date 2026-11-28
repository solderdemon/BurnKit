use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, atomic::Ordering},
};

use minipro_core::{
    MiniproHandle,
    database::DatabasePaths,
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
    model_profile::{ConnectedModel, ModelProfile},
    pld,
    programmer::HardwareLock,
    support::{self, ChipSupport, UNQUALIFIED_MODEL},
    trace::{JobTrace, JobTraces},
    transaction::{self, TransactionError},
};

const HISTORY_LIMIT: usize = 16;

#[derive(Default)]
pub struct ChipJobs {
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
    jobs: Arc<ChipJobs>,
    id: String,
    events: Channel<JobProgress>,
    trace: JobTrace,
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

    fn byte_progress(&self, phase: JobPhase, total: usize) -> impl FnMut(usize, usize) + '_ {
        self.progress(phase.clone(), Some((0, total)));
        let mut last_percent = 0;
        move |done, total| {
            let percent = done * 100 / total.max(1);
            if percent > last_percent {
                last_percent = percent;
                self.progress(phase.clone(), Some((done, total)));
            }
        }
    }
}

fn validate_request(request: &JobRequest, profile: ModelProfile) -> Result<(), JobRejection> {
    if !support::model_is_qualified(profile.model()) {
        return Err(JobRejection::Unavailable {
            message: UNQUALIFIED_MODEL.into(),
        });
    }
    if request.connection != ConnectionMethod::Zif
        || !matches!(request.region.as_str(), "code" | "fuses")
    {
        return Err(invalid_request(
            "Chip jobs use ZIF and the code or fuse region.",
        ));
    }
    if request.operation.uses_image() != request.image.is_some() {
        return Err(invalid_request(if request.operation.uses_image() {
            "Select a buffer for this operation."
        } else {
            "This operation does not use a buffer."
        }));
    }
    if request.operation.is_destructive() && !request.confirmed {
        return Err(invalid_request(
            "Confirm the destructive operation before starting.",
        ));
    }
    if !support::may_support(profile.model(), &request.chip_name) {
        return Err(JobRejection::Unavailable {
            message: "This chip and operation are unavailable on the T48.".into(),
        });
    }
    Ok(())
}

fn invalid_request(message: impl Into<String>) -> JobRejection {
    JobRejection::InvalidRequest {
        message: message.into(),
    }
}

#[tauri::command]
pub async fn start_job(
    request: JobRequest,
    on_progress: Channel<JobProgress>,
    hardware: State<'_, HardwareLock>,
    jobs: State<'_, Arc<ChipJobs>>,
    buffers: State<'_, Arc<BufferStore>>,
    connected: State<'_, ConnectedModel>,
    traces: State<'_, Arc<JobTraces>>,
) -> Result<String, JobRejection> {
    let profile = connected.profile();
    validate_request(&request, profile)?;
    let reservation = hardware.reserve()?;
    let paths = support::bundled_database();
    let chip = support::find(&request.chip_name, profile.model()).map_err(|error| {
        JobRejection::Unavailable {
            message: error.to_string(),
        }
    })?;
    if !ChipSupport::resolve(&chip, profile).allows(request.operation) {
        return Err(JobRejection::Unavailable {
            message: "The bundled chip profile does not support this operation.".into(),
        });
    }
    if request.region
        != if pld::fuse_count(&chip).is_some() {
            "fuses"
        } else {
            "code"
        }
    {
        return Err(invalid_request(
            "The selected memory region does not match the chip.",
        ));
    }
    let image = request
        .image
        .as_ref()
        .map(|reference| {
            buffers
                .capture_for_job(reference, &chip, &request.region)
                .map_err(invalid_request)
        })
        .transpose()?;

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
        trace: traces.begin_chip_job(&id, &request.operation, &request.chip_name),
        id: id.clone(),
        events: on_progress,
    };
    let hardware = hardware.inner().clone();
    let buffers = Arc::clone(&buffers);
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths,
        image,
        operation: request.operation,
        model: profile.model(),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let mut target_may_have_changed = false;
        let result = catch_unwind(AssertUnwindSafe(|| {
            run(
                &target,
                &updates,
                &hardware,
                &buffers,
                &mut target_may_have_changed,
            )
        }))
        .unwrap_or_else(|_| {
            operation_error(
                "The chip job stopped unexpectedly.",
                true,
                false,
                target_may_have_changed,
            )
        });
        updates.trace.finish(&result);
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
pub async fn job_status(id: String, jobs: State<'_, Arc<ChipJobs>>) -> Result<JobStatus, String> {
    jobs.history
        .lock()
        .map_err(|_| "The job history is unavailable.")?
        .statuses
        .iter()
        .find(|(job_id, _)| *job_id == id)
        .map(|(_, status)| status.clone())
        .ok_or_else(|| "This chip job is no longer in the history.".into())
}

enum ChipOutcome {
    Dump(Vec<u8>),
    Report(JobResult),
}

struct ChipTarget {
    chip: Arc<Device>,
    paths: DatabasePaths,
    image: Option<Arc<[u8]>>,
    operation: JobOperation,
    /// The model the request was validated for.
    model: ProgrammerModel,
}

fn run(
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    buffers: &BufferStore,
    target_may_have_changed: &mut bool,
) -> JobResult {
    let mut handle = match updates.trace.open() {
        Ok(handle) => handle,
        Err(error) => return operation_error(error.to_string(), true, false, false),
    };
    if handle.info.model != target.model {
        return operation_error(
            format!("Expected a {}. Found {}.", target.model, handle.info.model),
            true,
            false,
            false,
        );
    }

    let size = handle.protocol.effective_code_size(&target.chip);
    if !pld::supported(&target.chip) && size != target.chip.code_memory_bytes() as u64 {
        return operation_error(
            "The programmer reported an unexpected code region size.",
            false,
            false,
            false,
        );
    }

    let outcome = transaction::run(
        &mut handle,
        |handle| {
            handle.begin_transaction(Arc::clone(&target.chip))?;
            transfer(handle, target, updates, hardware, target_may_have_changed)
        },
        |handle| {
            updates.progress(JobPhase::Cleanup, None);
            handle.end_transaction()
        },
    );

    match outcome {
        Ok(ChipOutcome::Dump(bytes)) => match buffers.publish_dump(&target.chip, bytes) {
            Ok(buffer) => JobResult::ReadComplete { buffer },
            Err(reason) => operation_error(reason, false, false, false),
        },
        Ok(ChipOutcome::Report(result)) => result,
        Err(TransactionError::Operation(error)) => operation_error(
            error.to_string(),
            error.is_usb_communication_error(),
            matches!(error, MiniproError::Overcurrent { .. }),
            *target_may_have_changed,
        ),
        Err(TransactionError::OperationPanicked) => operation_error(
            "The chip operation stopped unexpectedly. The transaction ended.",
            *target_may_have_changed,
            false,
            *target_may_have_changed,
        ),
        Err(cleanup_error) => {
            hardware.invalid.store(true, Ordering::Release);
            let mut message = match cleanup_error {
                TransactionError::Cleanup(error) => {
                    format!("Could not end the programmer transaction. {error}")
                }
                _ => "Programmer cleanup stopped unexpectedly.".into(),
            };
            if !message.ends_with('.') {
                message.push('.');
            }
            operation_error(
                format!(
                    "{message} Disconnect and reconnect the programmer, then check the connection before retrying."
                ),
                true,
                false,
                *target_may_have_changed,
            )
        }
    }
}

fn transfer(
    handle: &mut MiniproHandle,
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    target_may_have_changed: &mut bool,
) -> minipro_core::error::Result<ChipOutcome> {
    let ChipTarget {
        chip,
        paths,
        operation,
        image,
        ..
    } = target;
    if pld::supported(chip) {
        return transfer_pld(handle, target, updates, hardware, target_may_have_changed);
    }
    if operations::pin_check_gate_applies(handle.info.model, false, chip) {
        let report = operations::pin_contact_check(handle, &paths.infoic)?;
        if operation.is_destructive() && report.expected_pins.is_empty() {
            return Err(MiniproError::Protocol(
                "The chip profile has no pin-contact map.".into(),
            ));
        }
        if !report.bad_pins.is_empty() {
            return Ok(ChipOutcome::Report(JobResult::PinContact {
                bad_pins: report.bad_pins,
            }));
        }
    }
    let id = operations::chip_id_info(handle)?;
    if *operation == JobOperation::ReadId || !id.is_match {
        return Ok(ChipOutcome::Report(JobResult::ChipId {
            expected: id.expected,
            observed: id.id,
            matches: id.is_match,
        }));
    }

    match operation {
        JobOperation::Read => {
            let mut progress = updates.byte_progress(JobPhase::Transfer, chip.code_memory_bytes());
            let bytes = operations::read_chip_buffer(handle, 0, Some(&mut progress))?;
            Ok(ChipOutcome::Dump(bytes))
        }
        JobOperation::BlankCheck => {
            updates.progress(JobPhase::Transfer, None);
            blank_check_result(operations::blank_check(handle), chip.blank_value as u8)
                .map(ChipOutcome::Report)
        }
        JobOperation::Erase => {
            updates.progress(JobPhase::Erase, None);
            *target_may_have_changed = true;
            operations::erase_chip(handle)?;
            updates.progress(JobPhase::Verification, None);
            operations::blank_check(handle)?;
            Ok(ChipOutcome::Report(JobResult::Success {
                message: "Code memory erased and checked blank.".into(),
            }))
        }
        JobOperation::Program | JobOperation::Verify => {
            let image = image.as_deref().ok_or(MiniproError::UnsupportedOperation)?;
            if *operation == JobOperation::Program {
                updates.progress(JobPhase::Erase, None);
                *target_may_have_changed = true;
                operations::erase_chip(handle)?;
                updates.progress(JobPhase::Verification, None);
                operations::blank_check(handle)?;
                let mut progress = updates.byte_progress(JobPhase::Transfer, image.len());
                operations::write_chip_bytes(
                    handle,
                    image.to_vec(),
                    0,
                    operations::SizeMismatch::Error,
                    true,
                    Some(&mut progress),
                )?;
            }
            let mut progress = updates.byte_progress(JobPhase::Verification, image.len());
            let result =
                operations::verify_chip_bytes(handle, image.to_vec(), 0, Some(&mut progress));
            verification_result(result, *operation, image.len()).map(ChipOutcome::Report)
        }
        _ => Err(MiniproError::UnsupportedOperation),
    }
}

fn transfer_pld(
    handle: &mut MiniproHandle,
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    changed: &mut bool,
) -> minipro_core::error::Result<ChipOutcome> {
    let chip = &target.chip;
    let restart = |handle: &mut MiniproHandle| {
        if let Err(error) = handle.end_transaction() {
            hardware.invalid.store(true, Ordering::Release);
            return Err(error);
        }
        handle.begin_transaction(Arc::clone(chip))
    };
    if target.operation == JobOperation::Erase || target.operation == JobOperation::Program {
        updates.progress(JobPhase::Erase, None);
        operations::check_ovc(handle)?;
        *changed = true;
        operations::erase_chip(handle)?;
        operations::check_ovc(handle)?;
        if target.operation == JobOperation::Erase {
            return Ok(ChipOutcome::Report(JobResult::Success {
                message: "PLD erased.".into(),
            }));
        }
        let image = target
            .image
            .as_deref()
            .ok_or(MiniproError::UnsupportedOperation)?;
        restart(handle)?;
        let mut progress =
            updates.byte_progress(JobPhase::Transfer, pld::write_row_count(chip, image)?);
        pld::write(handle, chip, image, &mut progress)?;
        restart(handle)?;
    }
    let mut progress = updates.byte_progress(
        if target.operation == JobOperation::Read {
            JobPhase::Transfer
        } else {
            JobPhase::Verification
        },
        pld::read_row_count(chip)?,
    );
    let actual = pld::read(handle, chip, &mut progress)?;
    if target.operation == JobOperation::Read {
        return Ok(ChipOutcome::Dump(actual));
    }
    let image = target
        .image
        .as_deref()
        .ok_or(MiniproError::UnsupportedOperation)?;
    if let Some((address, (&expected, &observed))) = image
        .iter()
        .zip(&actual)
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        return Ok(ChipOutcome::Report(JobResult::VerificationMismatch {
            address: Some(address as u64),
            expected: Some(expected),
            actual: Some(observed),
        }));
    }
    Ok(ChipOutcome::Report(JobResult::Success {
        message: format!(
            "{} all {} fuses.",
            if target.operation == JobOperation::Program {
                "Programmed and verified"
            } else {
                "Verified"
            },
            image.len()
        ),
    }))
}

fn verification_result(
    result: minipro_core::error::Result<()>,
    operation: JobOperation,
    bytes: usize,
) -> minipro_core::error::Result<JobResult> {
    match result {
        Ok(()) => Ok(JobResult::Success {
            message: if operation == JobOperation::Program {
                format!("Programmed and verified all {bytes} bytes.")
            } else {
                format!("Verified all {bytes} bytes.")
            },
        }),
        Err(MiniproError::VerifyFailed {
            address,
            expected,
            actual,
        }) => Ok(JobResult::VerificationMismatch {
            address: Some(u64::from(address)),
            expected: Some(expected),
            actual: Some(actual),
        }),
        Err(error) => Err(error),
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
    target_may_have_changed: bool,
) -> JobResult {
    JobResult::OperationError {
        message: message.into(),
        target_may_have_changed,
        requires_reconnect,
        check_placement,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUALIFIED_CHIP: &str = "SST39SF040";

    #[test]
    fn jobs_are_unavailable_on_unqualified_models() {
        let request = JobRequest {
            operation: JobOperation::Read,
            chip_name: QUALIFIED_CHIP.into(),
            connection: ConnectionMethod::Zif,
            region: "code".into(),
            image: None,
            confirmed: false,
        };
        assert!(validate_request(&request, ModelProfile::new(ProgrammerModel::T48)).is_ok());
        for model in [
            ProgrammerModel::T56,
            ProgrammerModel::T76,
            ProgrammerModel::Tl866iiPlus,
        ] {
            assert!(matches!(
                validate_request(&request, ModelProfile::new(model)),
                Err(JobRejection::Unavailable { .. })
            ));
        }
    }

    #[test]
    fn job_requires_images_and_destructive_confirmation_and_rejects_other_targets() {
        let t48 = ModelProfile::new(ProgrammerModel::T48);
        let mut request = JobRequest {
            operation: JobOperation::Read,
            chip_name: QUALIFIED_CHIP.into(),
            connection: ConnectionMethod::Zif,
            region: "code".into(),
            image: None,
            confirmed: false,
        };
        assert!(validate_request(&request, t48).is_ok());
        request.operation = JobOperation::Program;
        assert!(matches!(
            validate_request(&request, t48),
            Err(JobRejection::InvalidRequest { .. })
        ));
        request.image = Some(crate::jobs::BufferReference {
            id: "image".into(),
            revision: 1,
        });
        assert!(matches!(
            validate_request(&request, t48),
            Err(JobRejection::InvalidRequest { .. })
        ));
        request.confirmed = true;
        assert!(validate_request(&request, t48).is_ok());
        request.image = None;
        request.operation = JobOperation::ReadId;
        request.chip_name = "SST39SF040@PLCC32".into();
        assert!(matches!(
            validate_request(&request, t48),
            Err(JobRejection::Unavailable { .. })
        ));
        request.chip_name = QUALIFIED_CHIP.into();
        request.connection = ConnectionMethod::Icsp;
        assert!(matches!(
            validate_request(&request, t48),
            Err(JobRejection::InvalidRequest { .. })
        ));
    }

    #[test]
    fn verification_distinguishes_byte_mismatch_from_interruption() {
        assert_eq!(
            verification_result(
                Err(MiniproError::VerifyFailed {
                    address: 0x7ffff,
                    expected: 0x5a,
                    actual: 0xff,
                }),
                JobOperation::Program,
                524_288,
            )
            .unwrap(),
            JobResult::VerificationMismatch {
                address: Some(0x7ffff),
                expected: Some(0x5a),
                actual: Some(0xff),
            }
        );
        assert!(matches!(
            verification_result(
                Err(MiniproError::NoProgrammerFound),
                JobOperation::Program,
                524_288,
            ),
            Err(MiniproError::NoProgrammerFound)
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
