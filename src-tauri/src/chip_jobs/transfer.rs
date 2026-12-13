//! The memory transfer of a chip job inside an open transaction: the
//! contact gate, the chip ID check, and the read, blank check, erase,
//! program, or verify itself, with the GAL row path for PLDs. The contact
//! check and the logic test run on their own.

use std::sync::{Arc, atomic::Ordering};

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    error::MiniproError,
    operations,
};

use super::{ChipOutcome, ChipTarget, config, contacts, logic, stable, updates::JobUpdates};
use crate::{
    jobs::{JobOperation, JobPhase, JobResult, MemoryRegion},
    pld,
    programmer::HardwareLock,
    support,
};

pub(super) fn transfer(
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
        region,
        ..
    } = target;
    let page = region.page();
    if *operation == JobOperation::CheckContacts {
        return contacts::check(handle, chip, paths).map(ChipOutcome::Report);
    }
    if *operation == JobOperation::LogicTest {
        return logic::test(handle, chip, updates).map(ChipOutcome::Report);
    }
    if pld::supported(chip) {
        return transfer_pld(handle, target, updates, hardware, target_may_have_changed);
    }
    let programming = *operation == JobOperation::Program;
    // The ZIF pin test means nothing for a chip on its board.
    if target.icsp.is_none() && (!programming || target.program.check_contacts) {
        if programming {
            updates.progress(JobPhase::Contacts, None);
        }
        if let Some(stop) = contacts::gate(handle, chip, paths, *operation)? {
            return Ok(ChipOutcome::Report(stop));
        }
    }
    // A chip without an electronic ID is never sent the ID command, as in
    // the library's own ID check. A mismatching ID stops every other job.
    if chip.flags.has_chip_id && (!programming || target.program.check_id) {
        if programming {
            updates.progress(JobPhase::ChipId, None);
        }
        let id = operations::chip_id_info(handle)?;
        if *operation == JobOperation::ReadId || !id.is_match {
            return Ok(ChipOutcome::Report(JobResult::ChipId {
                expected: id.expected,
                observed: id.id,
                matches: id.is_match,
            }));
        }
    } else if *operation == JobOperation::ReadId {
        return Err(MiniproError::UnsupportedOperation);
    }
    let restart = |handle: &mut MiniproHandle| {
        if !target.library_write_sequence {
            return Ok(());
        }
        restart_transaction(handle, chip, hardware)
    };

    match operation {
        JobOperation::ReadConfig | JobOperation::WriteConfig => {
            config::run(handle, target, updates, target_may_have_changed)
        }
        JobOperation::Read => stable::read_region(
            updates,
            target.passes,
            region
                .bytes(chip)
                .ok_or(MiniproError::UnsupportedOperation)?,
            |progress| operations::read_chip_buffer(handle, page, Some(progress)),
        ),
        JobOperation::BlankCheck => {
            updates.progress(JobPhase::Transfer, None);
            blank_check_result(operations::blank_check(handle), chip.blank_value as u8)
                .map(ChipOutcome::Report)
        }
        JobOperation::Erase => {
            updates.progress(JobPhase::Erase, None);
            *target_may_have_changed = true;
            clear_write_protection(handle, chip, hardware)?;
            operations::erase_chip(handle)?;
            restart(handle)?;
            updates.progress(JobPhase::Verification, None);
            operations::blank_check(handle)?;
            Ok(ChipOutcome::Report(JobResult::Success {
                message: "Code memory erased and checked blank.".into(),
            }))
        }
        JobOperation::Program | JobOperation::Verify => {
            let image = image.as_deref().ok_or(MiniproError::UnsupportedOperation)?;
            if *operation == JobOperation::Program {
                let options = target.program;
                if options.erase {
                    updates.progress(JobPhase::Erase, None);
                    *target_may_have_changed = true;
                    clear_write_protection(handle, chip, hardware)?;
                    operations::erase_chip(handle)?;
                    restart(handle)?;
                }
                if options.blank_check {
                    updates.progress(JobPhase::Verification, None);
                    operations::blank_check(handle)?;
                }
                *target_may_have_changed = true;
                if !options.erase && *region == MemoryRegion::Code {
                    clear_write_protection(handle, chip, hardware)?;
                }
                let mut progress = updates.byte_progress(JobPhase::Transfer, image.len());
                operations::write_chip_bytes(
                    handle,
                    image.to_vec(),
                    page,
                    operations::SizeMismatch::Error,
                    options.skip_blank,
                    Some(&mut progress),
                )?;
                if !options.verify {
                    return Ok(written(image.len(), "bytes"));
                }
                restart(handle)?;
            }
            let mut progress = updates.byte_progress(JobPhase::Verification, image.len());
            let result =
                operations::verify_chip_bytes(handle, image.to_vec(), page, Some(&mut progress));
            verification_result(result, *operation, image.len()).map(ChipOutcome::Report)
        }
        _ => Err(MiniproError::UnsupportedOperation),
    }
}

/// Clears the write protection of a chip that has it: the software data
/// protection of a parallel EEPROM or the block protection of SPI flash.
/// The programmer sends no reply, so a protection that stays on shows up
/// only in the blank check or the verification. The T76 needs a new
/// transaction after it, as in the library's own write flow.
fn clear_write_protection(
    handle: &mut MiniproHandle,
    chip: &Arc<Device>,
    hardware: &HardwareLock,
) -> minipro_core::error::Result<()> {
    if support::clears_write_protection(chip) {
        handle.protocol.protect_off(&handle.usb)?;
        if handle.info.model == ProgrammerModel::T76 {
            restart_transaction(handle, chip, hardware)?;
        }
    }
    Ok(())
}

/// The result of a Program job whose verification is switched off.
fn written(count: usize, unit: &str) -> ChipOutcome {
    ChipOutcome::Report(JobResult::Success {
        message: format!("Programmed all {count} {unit}. Not verified."),
    })
}

/// Ends and begins the transaction again. A failed end leaves the
/// programmer in an unknown state, so it must be reconnected.
fn restart_transaction(
    handle: &mut MiniproHandle,
    chip: &Arc<Device>,
    hardware: &HardwareLock,
) -> minipro_core::error::Result<()> {
    if let Err(error) = handle.end_transaction() {
        hardware.invalid.store(true, Ordering::Release);
        return Err(error);
    }
    handle.begin_transaction(Arc::clone(chip))
}

fn transfer_pld(
    handle: &mut MiniproHandle,
    target: &ChipTarget,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    changed: &mut bool,
) -> minipro_core::error::Result<ChipOutcome> {
    let chip = &target.chip;
    let restart = |handle: &mut MiniproHandle| restart_transaction(handle, chip, hardware);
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
        if !target.program.verify {
            return Ok(written(image.len(), "fuses"));
        }
        restart(handle)?;
    }
    let rows = pld::read_row_count(chip)?;
    if target.operation == JobOperation::Read {
        return stable::read_region(updates, target.passes, rows, |progress| {
            pld::read(handle, chip, progress)
        });
    }
    let mut progress = updates.byte_progress(JobPhase::Verification, rows);
    let actual = pld::read(handle, chip, &mut progress)?;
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

pub(super) fn verification_result(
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

pub(super) fn blank_check_result(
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
