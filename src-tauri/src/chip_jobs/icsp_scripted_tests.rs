//! Jobs over ICSP on a scripted T48: the transaction asks for the ICSP
//! header, with or without target power; no pin detect runs; and every
//! write reads the chip ID first.
//!
//! The replies follow the protocol code, not hardware captures, so these
//! show what BurnKit sends, not that a chip on a board would be programmed.

use minipro_core::{
    device::ICSP_ENABLE,
    device::ICSP_VCC,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT},
};

use super::default_scripted_tests::{
    BEGIN_TRANSACTION, ERASE, READ_CHIP_ID, chip, commands, fake_t48_on, queue_overcurrent_status,
    run_over,
};
use crate::{
    buffers::BufferStore,
    jobs::{JobOperation, JobResult, MemoryRegion, ProgramOptions},
};

const PIN_DETECT: u8 = 0x3E;
const MCU: &str = "ATMEGA328P@DIP28";

/// The ICSP byte of the first `begin_transaction`.
fn icsp_byte(transport: &minipro_core::scripted_usb::ScriptedTransport) -> u8 {
    transport
        .sent_on(EP_CMD_OUT)
        .iter()
        .find(|packet| packet.first() == Some(&BEGIN_TRANSACTION))
        .expect("a begin_transaction packet")[3]
}

fn icsp_program() -> ProgramOptions {
    ProgramOptions {
        check_contacts: false,
        blank_check: false,
        skip_blank: false,
        ..ProgramOptions::default()
    }
}

#[test]
fn a_read_over_icsp_leaves_the_target_unpowered_and_skips_the_pin_detect() {
    let part = chip(MCU);
    let transport = fake_t48_on(&part, |address| address as u8, true);
    let (result, changed) = run_over(
        &transport,
        part,
        JobOperation::Read,
        MemoryRegion::Code,
        &BufferStore::default(),
        ProgramOptions::default(),
        Some(false),
    );
    assert!(
        matches!(result, JobResult::ReadComplete { .. }),
        "{result:?}"
    );
    assert!(!changed);
    assert_eq!(icsp_byte(&transport), ICSP_ENABLE);
    let commands = commands(&transport);
    assert!(!commands.contains(&PIN_DETECT));
    assert!(commands.contains(&READ_CHIP_ID));
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}

#[test]
fn program_over_icsp_powers_the_target_and_checks_the_id_before_erasing() {
    let part = chip(MCU);
    let blocks = part.code_memory_bytes() / usize::from(part.write_buffer_size);
    let transport = fake_t48_on(&part, |_| 0x00, true);
    // The erase reply and the status after the restarted transaction, a
    // status per block, then one for the restart before the verify.
    transport.queue(EP_CMD_IN, vec![0u8; 64]);
    queue_overcurrent_status(&transport);
    for _ in 0..=blocks {
        queue_overcurrent_status(&transport);
    }
    let (result, changed) = run_over(
        &transport,
        part,
        JobOperation::Program,
        MemoryRegion::Code,
        &BufferStore::default(),
        icsp_program(),
        Some(true),
    );
    assert!(matches!(result, JobResult::Success { .. }), "{result:?}");
    assert!(changed);
    assert_eq!(icsp_byte(&transport), ICSP_ENABLE | ICSP_VCC);
    let commands = commands(&transport);
    assert!(!commands.contains(&PIN_DETECT));
    let id = commands.iter().position(|&op| op == READ_CHIP_ID).unwrap();
    let erase = commands.iter().position(|&op| op == ERASE).unwrap();
    assert!(id < erase);
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}

#[test]
fn a_wrong_id_over_icsp_stops_an_erase_before_it_starts() {
    let mut part = chip(MCU);
    // The scripted chip answers with another part's ID.
    let expected = part.chip_id;
    part.chip_id ^= 0x01;
    let transport = fake_t48_on(&part, |_| 0x00, true);
    part.chip_id = expected;
    let (result, changed) = run_over(
        &transport,
        part,
        JobOperation::Erase,
        MemoryRegion::Code,
        &BufferStore::default(),
        ProgramOptions::default(),
        Some(false),
    );
    assert!(
        matches!(result, JobResult::ChipId { matches: false, .. }),
        "{result:?}"
    );
    assert!(!changed);
    assert!(!commands(&transport).contains(&ERASE));
}
