//! Microcontroller jobs on a scripted T48: the EEPROM is read, written,
//! and verified on its own memory page, and is never erased.
//!
//! The replies follow the protocol code, not hardware captures, so these
//! show what BurnKit sends, not that an MCU would be programmed.

use super::default_scripted_tests::{
    ERASE, chip, commands, fake_t48, queue_overcurrent_status, run_in,
};
use crate::{
    buffers::BufferStore,
    jobs::{JobOperation, JobResult, MemoryRegion, ProgramOptions},
};

const READ_CODE: u8 = 0x0D;
const WRITE_CODE: u8 = 0x0C;
const READ_DATA: u8 = 0x10;
const WRITE_DATA: u8 = 0x11;

const MCU: &str = "ATMEGA328P@DIP28";

/// The steps a Program of the EEPROM takes: no erase and no blank check,
/// which would act on the code memory.
fn eeprom_steps() -> ProgramOptions {
    ProgramOptions {
        erase: false,
        blank_check: false,
        skip_blank: false,
        ..ProgramOptions::default()
    }
}

#[test]
fn the_eeprom_is_read_from_the_data_page() {
    let part = chip(MCU);
    let size = MemoryRegion::Data.bytes(&part).unwrap();
    let byte = |address: usize| (address % 251) as u8;
    let transport = fake_t48(&part, byte);
    let buffers = BufferStore::default();
    let (result, changed) = run_in(
        &transport,
        part.clone(),
        JobOperation::Read,
        MemoryRegion::Data,
        &buffers,
        ProgramOptions::default(),
    );
    let JobResult::ReadComplete { buffer } = result else {
        panic!("expected a complete read, got {result:?}");
    };
    assert!(!changed);
    let bytes = buffers
        .capture_for_job(buffer.reference(), &part, MemoryRegion::Data)
        .unwrap();
    assert_eq!(bytes.len(), size);
    assert!(bytes.iter().enumerate().all(|(a, &b)| b == byte(a)));
    // The EEPROM dump is not a code image.
    assert!(
        buffers
            .capture_for_job(buffer.reference(), &part, MemoryRegion::Code)
            .is_err()
    );
    let commands = commands(&transport);
    assert!(commands.contains(&READ_DATA));
    assert!(!commands.contains(&READ_CODE));
    assert!(transport.failures().is_empty());
    assert_eq!(transport.pending(), 0);
}

#[test]
fn the_eeprom_is_written_and_verified_without_an_erase() {
    let part = chip(MCU);
    let size = MemoryRegion::Data.bytes(&part).unwrap();
    let blocks = size.div_ceil(usize::from(part.write_buffer_size).min(size));
    // Reads return the written zeros.
    let transport = fake_t48(&part, |_| 0x00);
    // A status per block, then one for the restart before the verify.
    for _ in 0..=blocks {
        queue_overcurrent_status(&transport);
    }
    let (result, changed) = run_in(
        &transport,
        part,
        JobOperation::Program,
        MemoryRegion::Data,
        &BufferStore::default(),
        eeprom_steps(),
    );
    assert!(changed);
    assert_eq!(
        result,
        JobResult::Success {
            message: format!("Programmed and verified all {size} bytes."),
        }
    );
    let commands = commands(&transport);
    assert!(!commands.contains(&ERASE));
    assert!(!commands.contains(&WRITE_CODE));
    assert!(!commands.contains(&READ_CODE));
    assert_eq!(
        commands.iter().filter(|&&op| op == WRITE_DATA).count(),
        blocks
    );
    assert!(commands.contains(&READ_DATA));
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}

#[test]
fn the_code_memory_of_an_mcu_is_erased_before_it_is_written() {
    let part = chip(MCU);
    let size = part.code_memory_bytes();
    let blocks = size / usize::from(part.write_buffer_size);
    let transport = fake_t48(&part, |_| 0x00);
    // The erase reply and the status after the restarted transaction, a
    // status per block, then one for the restart before the verify.
    transport.queue(minipro_core::scripted_usb::EP_CMD_IN, vec![0u8; 64]);
    queue_overcurrent_status(&transport);
    for _ in 0..=blocks {
        queue_overcurrent_status(&transport);
    }
    let (result, changed) = run_in(
        &transport,
        part,
        JobOperation::Program,
        MemoryRegion::Code,
        &BufferStore::default(),
        ProgramOptions {
            blank_check: false,
            skip_blank: false,
            ..ProgramOptions::default()
        },
    );
    assert!(changed);
    assert!(matches!(result, JobResult::Success { .. }), "{result:?}");
    let commands = commands(&transport);
    let erase = commands.iter().position(|&op| op == ERASE).unwrap();
    let write = commands.iter().position(|&op| op == WRITE_CODE).unwrap();
    assert!(erase < write);
    assert!(!commands.contains(&WRITE_DATA));
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}
