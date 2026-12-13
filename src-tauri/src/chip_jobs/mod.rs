//! Chip jobs: validation, the programmer transaction, and the result.

mod config;
#[cfg(test)]
mod config_scripted_tests;
pub mod contacts;
#[cfg(test)]
mod default_scripted_tests;
#[cfg(test)]
mod icsp_scripted_tests;
pub mod logic;
#[cfg(test)]
mod mcu_scripted_tests;
pub mod self_test;
pub mod serial;
pub mod spi_detect;
mod stable;
#[cfg(test)]
mod tests;
mod transfer;
mod updates;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, atomic::Ordering},
};

use minipro_core::{
    MiniproHandle,
    database::DatabasePaths,
    device::{Device, ProgrammerModel},
    error::MiniproError,
};
use tauri::{State, ipc::Channel};

use crate::{
    algorithms,
    buffers::BufferStore,
    history::{self, HistoryStore},
    jobs::{
        ConnectionMethod, JobOperation, JobPhase, JobProgress, JobRejection, JobRequest, JobResult,
        JobStatus, MemoryRegion, ProgramOptions,
    },
    mcu_config::{self, ConfigWrite},
    model_profile::{ConnectedModel, ModelProfile},
    pld,
    programmer::{HardwareLock, HardwareReservation},
    stats::{self, StatsStore},
    support::{self, ChipSupport, NO_CONFIGURATION, UNQUALIFIED_MODEL},
    trace::{JobTrace, JobTraces},
    transaction::{self, TransactionError},
};
use transfer::transfer;
use updates::{JobHistory, JobUpdates};

#[derive(Default)]
pub struct ChipJobs {
    history: Mutex<JobHistory>,
    /// The running job whose cancellation was requested.
    cancel: Mutex<Option<String>>,
    stats: Arc<StatsStore>,
    operations: Arc<HistoryStore>,
}

impl ChipJobs {
    pub fn new(stats: Arc<StatsStore>, history: Arc<HistoryStore>) -> Self {
        Self {
            stats,
            operations: history,
            ..Self::default()
        }
    }
}

fn validate_request(request: &JobRequest, profile: ModelProfile) -> Result<(), JobRejection> {
    if !support::model_is_qualified(profile.model()) {
        return Err(JobRejection::Unavailable {
            message: UNQUALIFIED_MODEL.into(),
        });
    }
    if request.connection == ConnectionMethod::Zif && request.icsp_power {
        return Err(invalid_request(ICSP_POWER_IN_SOCKET));
    }
    if request.connection == ConnectionMethod::Icsp {
        // No contact check runs over ICSP, and every write there checks
        // the chip ID first.
        if request
            .program
            .is_some_and(|options| options.check_contacts || !options.check_id)
        {
            return Err(invalid_request(ICSP_PROGRAM_CHECKS));
        }
    }
    if request.region == MemoryRegion::Data
        && !matches!(
            request.operation,
            JobOperation::Read | JobOperation::Verify | JobOperation::Program
        )
    {
        return Err(invalid_request(
            "Only Read, Verify, and Program use the EEPROM.",
        ));
    }
    if request.operation.uses_image() != request.image.is_some() {
        return Err(invalid_request(if request.operation.uses_image() {
            "Select a buffer for this operation."
        } else {
            "This operation does not use a buffer."
        }));
    }
    stable::validate(request).map_err(invalid_request)?;
    serial::validate(request).map_err(invalid_request)?;
    if request.config.is_some() != (request.operation == JobOperation::WriteConfig) {
        return Err(invalid_request(if request.config.is_some() {
            "Configuration values only apply to Write Config."
        } else {
            "Write Config needs the observed and proposed values."
        }));
    }
    if matches!(
        request.operation,
        JobOperation::ReadConfig | JobOperation::WriteConfig
    ) && request.region != MemoryRegion::Code
    {
        return Err(invalid_request(
            "The selected memory region does not match the chip.",
        ));
    }
    if let Some(options) = request.program {
        if request.operation != JobOperation::Program {
            return Err(invalid_request(
                "Program options only apply to programming.",
            ));
        }
        // Blocks left unwritten must be known to be blank.
        if options.skip_blank && !options.erase && !options.blank_check {
            return Err(invalid_request(
                "Skipping blank blocks needs an erase or a blank check.",
            ));
        }
        // PLDs have no blank state to write over.
        if request.region == MemoryRegion::Fuses && !options.erase {
            return Err(invalid_request("A PLD is always erased first."));
        }
    }
    // Erasing the chip would also clear its code memory, and the blank
    // check covers only the code memory.
    if request.region == MemoryRegion::Data
        && request.operation == JobOperation::Program
        && request
            .program
            .is_none_or(|options| options.erase || options.blank_check || options.skip_blank)
    {
        return Err(invalid_request(EEPROM_WITHOUT_ERASE));
    }
    if request.operation.is_destructive() && !request.confirmed {
        return Err(invalid_request(
            "Confirm the destructive operation before starting.",
        ));
    }
    if !support::may_support(profile.model(), &request.chip_name) {
        return Err(JobRejection::Unavailable {
            message: "This operation is not supported for this chip on this programmer yet.".into(),
        });
    }
    if algorithms::needed(profile.model()) && algorithms::installed().is_none() {
        return Err(JobRejection::Unavailable {
            message: algorithms::MISSING.into(),
        });
    }
    Ok(())
}

/// A chip admitted for a job, and whether its writes follow the library's
/// write sequence.
struct Admitted {
    chip: Device,
    library_write_sequence: bool,
}

/// The bundled chip for a validated request, if its support tier allows
/// the operation. A stable read is a Read, so it is admitted exactly where
/// Read is.
fn admit(request: &JobRequest, profile: ModelProfile) -> Result<Admitted, JobRejection> {
    let chip = support::find(&request.chip_name, profile.model()).map_err(|error| {
        JobRejection::Unavailable {
            message: error.to_string(),
        }
    })?;
    let support = match request.connection {
        ConnectionMethod::Zif => ChipSupport::resolve(&chip, profile),
        ConnectionMethod::Icsp => ChipSupport::resolve_icsp(&chip, profile),
    };
    if !support.allows(request.operation) {
        return Err(JobRejection::Unavailable {
            message: "The bundled chip profile does not support this operation.".into(),
        });
    }
    let region_fits = match request.region {
        MemoryRegion::Data => request.region.bytes(&chip).is_some(),
        region => region == MemoryRegion::main(&chip),
    };
    if !region_fits {
        return Err(invalid_request(
            "The selected memory region does not match the chip.",
        ));
    }
    if request.operation == JobOperation::Program
        && !chip.flags.can_erase
        && request.program.unwrap_or_default().erase
    {
        return Err(invalid_request(NO_ERASE_STEP));
    }
    if let Some(write) = &request.config {
        let fields = mcu_config::layout(&chip).ok_or_else(|| invalid_request(NO_CONFIGURATION))?;
        mcu_config::plan(&fields, write).map_err(invalid_request)?;
    }
    Ok(Admitted {
        library_write_sequence: support.family_default(),
        chip,
    })
}

pub const ICSP_POWER_IN_SOCKET: &str = "Target power applies to ICSP only.";

pub const ICSP_PROGRAM_CHECKS: &str =
    "Over ICSP, Program checks the chip ID and has no contact check.";

pub const EEPROM_WITHOUT_ERASE: &str =
    "The EEPROM is written without erasing the chip or checking it blank.";

pub const NO_ERASE_STEP: &str =
    "This chip has no electrical erase. Program it without the erase step.";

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
    let Admitted {
        chip,
        library_write_sequence,
    } = admit(&request, profile)?;
    let image = request
        .image
        .as_ref()
        .map(|reference| {
            let image = buffers
                .capture_for_job(reference, &chip, request.region)
                .map_err(invalid_request)?;
            match &request.serial {
                Some(serial) => serial::patch(&image, serial)
                    .map(Arc::from)
                    .map_err(invalid_request),
                None => Ok(image),
            }
        })
        .transpose()?;
    let serial = request.serial.as_ref().map(serial::SerialPatch::label);

    let hardware = hardware.inner().clone();
    let buffers = Arc::clone(&buffers);
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths,
        image,
        operation: request.operation,
        region: request.region,
        passes: request.passes,
        program: request.program.unwrap_or_default(),
        config: request.config.clone(),
        model: profile.model(),
        library_write_sequence,
        icsp: (request.connection == ConnectionMethod::Icsp).then_some(request.icsp_power),
    };
    launch(
        &jobs,
        reservation,
        on_progress,
        |id| traces.begin_chip_job(id, &request.operation, &request.chip_name),
        Some(request.operation),
        move |updates, target_may_have_changed| {
            let result = run(
                &target,
                updates,
                &hardware,
                &buffers,
                target_may_have_changed,
            );
            match (result, serial) {
                (JobResult::Success { message }, Some(serial)) => JobResult::Success {
                    message: format!("{message} Serial {serial}."),
                },
                (result, _) => result,
            }
        },
    )
}

/// Starts a job in the history and runs `work` on a worker thread, which
/// holds the hardware reservation until the job's result is stored. `work`
/// sets its flag once the chip may have changed, which a panic reports.
/// The statistics count every job's time, and the result of a chip job of
/// operation `counted`; the operation history records every job.
fn launch(
    jobs: &Arc<ChipJobs>,
    reservation: HardwareReservation,
    on_progress: Channel<JobProgress>,
    trace: impl FnOnce(&str) -> JobTrace,
    counted: Option<JobOperation>,
    work: impl FnOnce(&JobUpdates, &mut bool) -> JobResult + Send + 'static,
) -> Result<String, JobRejection> {
    let progress = jobs
        .history
        .lock()
        .map_err(|_| JobRejection::Unavailable {
            message: "The job history is unavailable.".into(),
        })?
        .start();
    let id = progress.job_id.clone();
    if let Ok(mut cancel) = jobs.cancel.lock() {
        *cancel = None;
    }
    let _ = on_progress.send(progress);
    let updates = JobUpdates::new(Arc::clone(jobs), id.clone(), on_progress, trace(&id));
    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let mut target_may_have_changed = false;
        let result = catch_unwind(AssertUnwindSafe(|| {
            work(&updates, &mut target_may_have_changed)
        }))
        .unwrap_or_else(|_| {
            operation_error(
                "The chip job stopped unexpectedly.",
                true,
                false,
                target_may_have_changed,
            )
        });
        let header = updates.trace.finish(&result);
        updates
            .jobs
            .operations
            .record(header, history::chip_job(&result));
        let tally = counted.and_then(|operation| stats::chip_job(operation, &result));
        updates.jobs.stats.record(tally, started.elapsed());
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

/// Asks a running job to stop at its next safe point. Only auto-find has
/// such points, between candidates; other jobs run to their end.
#[tauri::command]
pub async fn cancel_job(id: String, jobs: State<'_, Arc<ChipJobs>>) -> Result<(), String> {
    let running = jobs
        .history
        .lock()
        .map_err(|_| "The job history is unavailable.")?
        .statuses
        .iter()
        .any(|(job_id, status)| *job_id == id && matches!(status, JobStatus::Running { .. }));
    if running {
        *jobs
            .cancel
            .lock()
            .map_err(|_| "The job history is unavailable.")? = Some(id);
    }
    Ok(())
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
    /// A complete read; `stable_passes` is set when that many passes agreed.
    Dump {
        bytes: Vec<u8>,
        stable_passes: Option<u8>,
    },
    Report(JobResult),
}

struct ChipTarget {
    chip: Arc<Device>,
    paths: DatabasePaths,
    image: Option<Arc<[u8]>>,
    operation: JobOperation,
    region: MemoryRegion,
    /// The pass count of a stable read.
    passes: Option<u8>,
    program: ProgramOptions,
    /// The values of a Write Config job.
    config: Option<ConfigWrite>,
    /// The model the request was validated for.
    model: ProgrammerModel,
    /// Restart the transaction after the erase and before the verification
    /// of a write, as the library's batch write does. The SST39SF040 was
    /// validated without these restarts, so explicit rules keep that path.
    library_write_sequence: bool,
    /// Over ICSP, whether the programmer powers the target; `None` in the
    /// ZIF socket.
    icsp: Option<bool>,
}

fn run(
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    buffers: &BufferStore,
    target_may_have_changed: &mut bool,
) -> JobResult {
    match updates.trace.open() {
        Ok(handle) => execute(
            handle,
            target,
            updates,
            hardware,
            buffers,
            target_may_have_changed,
        ),
        Err(error) => operation_error(error.to_string(), true, false, false),
    }
}

/// Runs the job on an opened programmer. A dump is published only after a
/// complete read and a clean end of the transaction.
fn execute(
    mut handle: MiniproHandle,
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    buffers: &BufferStore,
    target_may_have_changed: &mut bool,
) -> JobResult {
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

    if let Some(power) = target.icsp {
        handle.set_icsp(power);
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
        Ok(ChipOutcome::Dump {
            bytes,
            stable_passes,
        }) => match buffers.publish_dump(&target.chip, target.region, bytes, stable_passes) {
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
        Err(cleanup_error) => cleanup_failed(hardware, cleanup_error, *target_may_have_changed),
    }
}

/// The result of a transaction whose cleanup failed or panicked. The
/// programmer state is unknown, so the session is invalid until reconnected.
fn cleanup_failed(
    hardware: &HardwareLock,
    error: TransactionError<MiniproError>,
    target_may_have_changed: bool,
) -> JobResult {
    hardware.invalid.store(true, Ordering::Release);
    let mut message = match error {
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
        target_may_have_changed,
    )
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
