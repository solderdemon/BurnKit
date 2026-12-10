//! Watching the socket for auto-start: the contact check alone, run
//! between Program jobs. A probe is not a job: it leaves no history,
//! statistics, or USB trace, so polling never hides the last job's.

use std::sync::{Arc, atomic::Ordering};

use minipro_core::{MiniproHandle, database::DatabasePaths, device::Device, error::MiniproError};
use tauri::State;

use super::measure;
use crate::{
    jobs::ContactOutcome,
    model_profile::{ConnectedModel, ModelProfile},
    programmer::HardwareLock,
    support,
    transaction::{self, TransactionError},
};

/// The contact check in a transaction of its own. A failed cleanup is an
/// error of the probe, which the caller reports like a job's.
pub fn probe(
    handle: &mut MiniproHandle,
    chip: Arc<Device>,
    paths: &DatabasePaths,
) -> Result<ContactOutcome, TransactionError<MiniproError>> {
    transaction::run(
        handle,
        |handle| {
            handle.begin_transaction(Arc::clone(&chip))?;
            measure(handle, &chip, paths).map(|report| report.outcome)
        },
        MiniproHandle::end_transaction,
    )
}

/// Whether `chip_name` sits in the socket. Refused while a job holds the
/// programmer; `notAvailable` where the model does not check this chip.
#[tauri::command]
pub async fn probe_socket(
    chip_name: String,
    lock: State<'_, HardwareLock>,
    connected: State<'_, ConnectedModel>,
) -> Result<ContactOutcome, String> {
    let profile = connected.profile();
    if !support::model_is_qualified(profile.model()) {
        return Err(support::UNQUALIFIED_MODEL.into());
    }
    if crate::algorithms::needed(profile.model()) && crate::algorithms::installed().is_none() {
        return Err(crate::algorithms::MISSING.into());
    }
    let chip = support::find(&chip_name, profile.model()).map_err(|error| error.to_string())?;
    if !ModelProfile::new(profile.model()).pin_check_gate_applies(&chip) {
        return Ok(ContactOutcome::NotAvailable);
    }
    let reservation = lock.reserve().map_err(|reason| reason.to_string())?;
    let hardware = lock.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reservation = reservation;
        let mut handle = MiniproHandle::open().map_err(|error| error.to_string())?;
        handle.db_paths = Some(support::bundled_database());
        if handle.info.model != profile.model() {
            return Err(format!(
                "Expected a {}. Found {}.",
                profile.model(),
                handle.info.model
            ));
        }
        probe(&mut handle, Arc::new(chip), &support::bundled_database()).map_err(|error| {
            match error {
                TransactionError::Operation(error) => error.to_string(),
                TransactionError::OperationPanicked => "The socket check stopped unexpectedly.".into(),
                TransactionError::Cleanup(_) | TransactionError::CleanupPanicked => {
                    hardware.invalid.store(true, Ordering::Release);
                    "Could not end the programmer transaction. Disconnect and reconnect the programmer, then check the connection before retrying.".into()
                }
            }
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
