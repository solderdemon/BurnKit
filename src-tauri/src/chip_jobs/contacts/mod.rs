//! The pin contact check: before a job's read or write phase, and as the
//! standalone Check Contacts operation.
//!
//! The library reports chip pins. They are mapped to ZIF positions with the
//! mapping the socket placement uses, so the diagram and the text agree.

use minipro_core::{
    MiniproHandle,
    database::DatabasePaths,
    device::Device,
    error::{MiniproError, Result},
    operations,
    protocol::PinTestResult,
};

use crate::{
    jobs::{ContactOutcome, ContactReport, JobOperation, JobResult},
    model_profile::ModelProfile,
    support,
};

pub mod probe;
#[cfg(test)]
mod scripted_tests;

/// Grades a measured result. A result that measured nothing is not a pass,
/// and every tested pin open is reported as an empty socket.
pub fn grade(result: &PinTestResult, chip: &Device, profile: ModelProfile) -> ContactReport {
    let outcome = if !result.ran() {
        ContactOutcome::NotAvailable
    } else if result.all_expected_open() {
        ContactOutcome::EmptySocket
    } else if result.bad_pins.is_empty() {
        ContactOutcome::Contact
    } else {
        ContactOutcome::NoContact
    };
    let mut bad_pins = result.bad_pins.clone();
    bad_pins.sort_unstable();
    bad_pins.dedup();
    let bad_socket_pins = bad_pins
        .iter()
        .filter_map(|&pin| support::socket_position(chip, profile, usize::from(pin)))
        .collect();
    let mut tested_pins = result.expected_pins.clone();
    tested_pins.sort_unstable();
    ContactReport {
        outcome,
        bad_pins,
        bad_socket_pins,
        tested_pins,
    }
}

fn not_available() -> ContactReport {
    ContactReport {
        outcome: ContactOutcome::NotAvailable,
        bad_pins: Vec::new(),
        bad_socket_pins: Vec::new(),
        tested_pins: Vec::new(),
    }
}

/// Runs the check inside the open transaction, or reports it unavailable
/// when this model does not measure this chip's pins in the ZIF socket.
fn measure(
    handle: &mut MiniproHandle,
    chip: &Device,
    paths: &DatabasePaths,
) -> Result<ContactReport> {
    let profile = ModelProfile::new(handle.info.model);
    if !profile.pin_check_gate_applies(chip) {
        return Ok(not_available());
    }
    let result = operations::pin_contact_check(handle, &paths.infoic)?;
    Ok(grade(&result, chip, profile))
}

/// The standalone operation: only the check, never a read or a write.
pub fn check(
    handle: &mut MiniproHandle,
    chip: &Device,
    paths: &DatabasePaths,
) -> Result<JobResult> {
    measure(handle, chip, paths).map(JobResult::PinContact)
}

/// The check before a job's read or destructive phase. Returns the result
/// that stops the job, or `None` to continue. A destructive job needs a
/// measured pass; other jobs continue where the check is unavailable.
pub fn gate(
    handle: &mut MiniproHandle,
    chip: &Device,
    paths: &DatabasePaths,
    operation: JobOperation,
) -> Result<Option<JobResult>> {
    let report = measure(handle, chip, paths)?;
    match report.outcome {
        ContactOutcome::Contact => Ok(None),
        ContactOutcome::NotAvailable if !operation.is_destructive() => Ok(None),
        ContactOutcome::NotAvailable => Err(MiniproError::Protocol(
            "The chip profile has no pin-contact map.".into(),
        )),
        ContactOutcome::NoContact | ContactOutcome::EmptySocket => {
            Ok(Some(JobResult::PinContact(report)))
        }
    }
}
