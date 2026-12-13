//! Jobs on entries opened by the T48 memory family default, through the
//! whole job path on a scripted T48.
//!
//! The host side of these jobs is the same command set as for the
//! SST39SF040: the T48 firmware runs the chip's algorithm from the catalog
//! fields sent in `begin_transaction`. The scripted replies follow the
//! protocol code, not hardware captures, so they show what BurnKit sends,
//! not that a chip would be read or erased.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    operations,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, EP_DATA2_IN, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::Channel;

use super::{ChipJobs, ChipTarget, execute, updates::JobUpdates};
use crate::{
    buffers::BufferStore,
    jobs::{JobOperation, JobResult, MemoryRegion, ProgramOptions},
    programmer::HardwareLock,
    support,
    trace::JobTraces,
};

pub(super) const BEGIN_TRANSACTION: u8 = 0x03;
const END_TRANSACTION: u8 = 0x04;
pub(super) const READ_CHIP_ID: u8 = 0x05;
pub(super) const ERASE: u8 = 0x0E;

pub(super) fn chip(name: &str) -> Device {
    support::find(name, ProgrammerModel::T48).unwrap()
}

/// A T48 on firmware 00.1.39, in the layout `get_system_info` parses.
fn t48_system_info() -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[4] = 39;
    reply[5] = 1;
    reply[6] = 7;
    reply
}

pub(super) fn queue_overcurrent_status(transport: &ScriptedTransport) {
    // No error, no overcurrent.
    transport.queue(EP_CMD_IN, vec![0u8; 32]);
}

/// A fake T48 holding `chip`, up to the start of the job's transfer:
/// system info, the status after `begin_transaction`, a passing pin
/// detect, and the chip's own ID where it has one. Memory reads return
/// `byte(address)`.
pub(super) fn fake_t48(chip: &Device, byte: fn(usize) -> u8) -> ScriptedTransport {
    fake_t48_on(chip, byte, false)
}

/// As `fake_t48`, for a chip in the socket or, with `icsp`, on its board,
/// where no pin detect runs.
pub(super) fn fake_t48_on(chip: &Device, byte: fn(usize) -> u8, icsp: bool) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.queue(EP_CMD_IN, t48_system_info());
    queue_overcurrent_status(&transport);
    if !icsp && operations::pin_check_gate_applies(ProgrammerModel::T48, false, chip) {
        let mut pins = vec![0u8; 16];
        pins[0] = 0x3E;
        pins[8..13].fill(0xFF);
        transport.queue(EP_CMD_IN, pins);
    }
    if chip.flags.has_chip_id {
        let id_len = chip.chip_id_bytes_count as usize;
        let mut id_reply = vec![0u8; 32];
        id_reply[0] = 1;
        id_reply[2..2 + id_len].copy_from_slice(&chip.chip_id.to_be_bytes()[4 - id_len..]);
        transport.queue(EP_CMD_IN, id_reply);
    }
    let mut served = 0usize;
    transport.respond_with(move |request, _| {
        if request.endpoint != EP_DATA2_IN {
            return None;
        }
        let reply = (served..served + request.len).map(byte).collect();
        served += request.len;
        Some(reply)
    });
    transport
}

fn run(
    transport: &ScriptedTransport,
    chip: Device,
    operation: JobOperation,
    buffers: &BufferStore,
) -> (JobResult, bool) {
    run_program(
        transport,
        chip,
        operation,
        buffers,
        ProgramOptions::default(),
    )
}

fn run_program(
    transport: &ScriptedTransport,
    chip: Device,
    operation: JobOperation,
    buffers: &BufferStore,
    program: ProgramOptions,
) -> (JobResult, bool) {
    run_in(
        transport,
        chip,
        operation,
        MemoryRegion::Code,
        buffers,
        program,
    )
}

/// Runs a job on `region`; Program and Verify use an all-zero image.
pub(super) fn run_in(
    transport: &ScriptedTransport,
    chip: Device,
    operation: JobOperation,
    region: MemoryRegion,
    buffers: &BufferStore,
    program: ProgramOptions,
) -> (JobResult, bool) {
    run_over(transport, chip, operation, region, buffers, program, None)
}

/// As `run_in`, over ICSP when `icsp` gives the target power setting.
pub(super) fn run_over(
    transport: &ScriptedTransport,
    chip: Device,
    operation: JobOperation,
    region: MemoryRegion,
    buffers: &BufferStore,
    program: ProgramOptions,
    icsp: Option<bool>,
) -> (JobResult, bool) {
    let image = operation
        .uses_image()
        .then(|| Arc::from(vec![0u8; region.bytes(&chip).unwrap()]));
    let updates = JobUpdates::new(
        Arc::new(ChipJobs::default()),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_chip_job("1", &operation, &chip.name),
    );
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths: support::bundled_database(),
        image,
        operation,
        region,
        passes: None,
        program,
        config: None,
        model: ProgrammerModel::T48,
        library_write_sequence: true,
        icsp,
    };
    let handle = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
    let mut changed = false;
    let result = execute(
        handle,
        &target,
        &updates,
        &HardwareLock::default(),
        buffers,
        &mut changed,
    );
    (result, changed)
}

pub(super) fn commands(transport: &ScriptedTransport) -> Vec<u8> {
    transport
        .sent_on(EP_CMD_OUT)
        .iter()
        .filter_map(|packet| packet.first().copied())
        .collect()
}

/// The catalog fields the T48 runs the chip's algorithm from.
fn assert_begin_carries_the_catalog_entry(transport: &ScriptedTransport, chip: &Device) {
    let sent = transport.sent_on(EP_CMD_OUT);
    let begin = sent
        .iter()
        .find(|packet| packet.first() == Some(&BEGIN_TRANSACTION))
        .expect("a begin_transaction packet");
    assert_eq!(begin[1], chip.protocol_id, "{}", chip.name);
    let mut voltages = chip.voltages.clone();
    voltages.pack();
    assert_eq!(
        u16::from_le_bytes([begin[4], begin[5]]),
        (voltages.raw & 0xffff) as u16,
        "{}",
        chip.name
    );
    assert_eq!(
        u32::from_le_bytes(begin[16..20].try_into().unwrap()),
        chip.code_memory_size,
        "{}",
        chip.name
    );
}

#[test]
fn newly_opened_families_read_through_the_same_job_path() {
    let byte = |address: usize| (address % 253) as u8;
    // A 28-series parallel EEPROM and an I²C EEPROM, neither with an ID.
    for name in ["AT28C256", "AT24C256"] {
        let part = chip(name);
        assert!(!part.flags.has_chip_id, "{name}");
        let size = part.code_memory_bytes();
        let buffers = BufferStore::default();
        let transport = fake_t48(&part, byte);
        let (result, changed) = run(&transport, part.clone(), JobOperation::Read, &buffers);
        let JobResult::ReadComplete { buffer } = result else {
            panic!("{name}: expected a complete read, got {result:?}");
        };
        assert!(!changed, "{name}");
        let bytes = buffers
            .capture_for_job(buffer.reference(), &part, MemoryRegion::Code)
            .unwrap();
        assert_eq!(bytes.len(), size, "{name}");
        assert!(
            bytes.iter().enumerate().all(|(a, &b)| b == byte(a)),
            "{name}"
        );
        // A chip without an ID is never sent the ID command.
        assert!(!commands(&transport).contains(&READ_CHIP_ID), "{name}");
        assert_begin_carries_the_catalog_entry(&transport, &part);
        assert!(transport.failures().is_empty(), "{name}");
        assert_eq!(transport.pending(), 0, "{name}");
    }
}

/// A chip that answers with another ID stops Erase and Program before any
/// erase, unprotect, or write command, on the Verified part and on a family
/// default entry alike.
#[test]
fn a_chip_id_mismatch_stops_erase_and_program_before_any_destructive_command() {
    for name in ["SST39SF040", "SST39SF010A"] {
        for operation in [JobOperation::Erase, JobOperation::Program] {
            let part = chip(name);
            let mut other = part.clone();
            other.chip_id ^= 0x01;
            let transport = fake_t48(&other, |_| 0xFF);
            let (result, changed) = run(&transport, part, operation, &BufferStore::default());
            assert!(
                matches!(result, JobResult::ChipId { matches: false, .. }),
                "{name} {operation:?}: {result:?}"
            );
            assert!(!changed, "{name} {operation:?}");
            let commands = commands(&transport);
            for destructive in [ERASE, PROTECT_OFF, WRITE_CODE] {
                assert!(
                    !commands.contains(&destructive),
                    "{name} {operation:?} sent {destructive:#04x}"
                );
            }
            assert!(transport.failures().is_empty(), "{name} {operation:?}");
        }
    }
}

#[test]
fn a_default_entry_erase_restarts_the_transaction_before_the_blank_check() {
    let part = chip("SST39SF010A");
    let transport = fake_t48(&part, |_| 0xFF);
    // The erase reply, then the status after the restarted transaction.
    transport.queue(EP_CMD_IN, vec![0u8; 64]);
    queue_overcurrent_status(&transport);
    let (result, changed) = run(
        &transport,
        part,
        JobOperation::Erase,
        &BufferStore::default(),
    );
    assert!(matches!(result, JobResult::Success { .. }), "{result:?}");
    assert!(changed);
    let commands = commands(&transport);
    let erase = commands.iter().position(|&op| op == ERASE).unwrap();
    assert_eq!(
        commands[erase + 1..erase + 3],
        [END_TRANSACTION, BEGIN_TRANSACTION]
    );
    assert!(transport.failures().is_empty());
    assert_eq!(transport.pending(), 0);
}

const READ_CODE: u8 = 0x0D;

/// The addresses of the read commands sent for a job.
fn read_addresses(transport: &ScriptedTransport) -> Vec<u32> {
    transport
        .sent_on(EP_CMD_OUT)
        .iter()
        .filter(|packet| packet.first() == Some(&READ_CODE))
        .map(|packet| u32::from_le_bytes(packet[4..8].try_into().unwrap()))
        .collect()
}

#[test]
fn word_memories_read_and_blank_check_with_word_addresses() {
    let part = chip("AM27C1024@DIP40");
    let blocks = part.code_memory_bytes() / usize::from(part.read_buffer_size);
    let expected: Vec<_> = (0..blocks)
        .map(|block| (block * usize::from(part.read_buffer_size) / 2) as u32)
        .collect();
    for operation in [JobOperation::Read, JobOperation::BlankCheck] {
        let transport = fake_t48(&part, |_| 0xFF);
        let (result, changed) = run(&transport, part.clone(), operation, &BufferStore::default());
        assert!(
            matches!(
                result,
                JobResult::ReadComplete { .. }
                    | JobResult::BlankCheck {
                        first_non_blank_address: None,
                        ..
                    }
            ),
            "{result:?}"
        );
        assert!(!changed);
        assert_eq!(read_addresses(&transport), expected);
        assert!(transport.failures().is_empty());
    }
}

#[test]
fn microcontrollers_read_their_code_memory() {
    for name in ["ATMEGA328P@DIP28", "PIC12F1822@DIP8"] {
        let part = chip(name);
        let buffers = BufferStore::default();
        let transport = fake_t48(&part, |address| address as u8);
        let (result, changed) = run(&transport, part.clone(), JobOperation::Read, &buffers);
        assert!(
            matches!(result, JobResult::ReadComplete { .. }),
            "{name}: {result:?}"
        );
        assert!(!changed, "{name}");
        assert_begin_carries_the_catalog_entry(&transport, &part);
        assert!(!commands(&transport).contains(&ERASE), "{name}");
        assert!(transport.failures().is_empty(), "{name}");
    }
}

#[test]
fn switched_off_program_steps_send_nothing() {
    let part = chip("SST39SF010A");
    // No ID reply is queued: the job must not ask for one.
    let mut silent = part.clone();
    silent.flags.has_chip_id = false;
    let transport = fake_t48(&silent, |_| 0x00);
    let (result, changed) = run_program(
        &transport,
        part,
        JobOperation::Program,
        &BufferStore::default(),
        ProgramOptions {
            check_id: false,
            erase: false,
            ..Default::default()
        },
    );
    // The blank check finds the old contents before anything is written.
    assert!(
        matches!(
            result,
            JobResult::OperationError {
                target_may_have_changed: false,
                requires_reconnect: false,
                ..
            }
        ),
        "{result:?}"
    );
    assert!(!changed);
    let commands = commands(&transport);
    assert!(!commands.contains(&READ_CHIP_ID));
    assert!(!commands.contains(&ERASE));
    assert!(transport.failures().is_empty());
    assert_eq!(transport.pending(), 0);
}

const PROTECT_OFF: u8 = 0x18;
const WRITE_CODE: u8 = 0x0C;

#[test]
fn a_protected_chip_is_unprotected_before_the_erase() {
    for name in ["AT28C256", "W25X20CL", "SST39SF010A"] {
        let part = chip(name);
        let transport = fake_t48(&part, |_| 0xFF);
        transport.queue(EP_CMD_IN, vec![0u8; 64]);
        queue_overcurrent_status(&transport);
        let (result, changed) = run(
            &transport,
            part,
            JobOperation::Erase,
            &BufferStore::default(),
        );
        assert!(matches!(result, JobResult::Success { .. }), "{result:?}");
        assert!(changed);
        let commands = commands(&transport);
        let erase = commands.iter().position(|&op| op == ERASE).unwrap();
        let off: Vec<_> = (0..commands.len())
            .filter(|&i| commands[i] == PROTECT_OFF)
            .collect();
        if name != "SST39SF010A" {
            assert_eq!(off, [erase - 1], "{name}");
        } else {
            assert!(off.is_empty());
        }
        assert!(transport.failures().is_empty());
        assert_eq!(transport.pending(), 0);
    }
}

/// With every block's status and the restarts scripted, Program clears the
/// protection exactly once, before the first write, with and without erase:
/// the software data protection of a 28C EEPROM and the block protection of
/// SPI flash.
#[test]
fn a_protected_chip_is_unprotected_once_before_programming() {
    for (name, erase) in [
        ("AT28C256", true),
        ("AT28C256", false),
        ("W25X20CL", true),
        ("W25X20CL", false),
    ] {
        let part = chip(name);
        let blocks = part.code_memory_bytes() / usize::from(part.write_buffer_size);
        let transport = fake_t48(&part, |_| 0x00);
        if erase {
            transport.queue(EP_CMD_IN, vec![0u8; 64]);
            queue_overcurrent_status(&transport);
        }
        // A status per block, then one for the restart before the verify.
        for _ in 0..=blocks {
            queue_overcurrent_status(&transport);
        }
        let (result, _) = run_program(
            &transport,
            part,
            JobOperation::Program,
            &BufferStore::default(),
            ProgramOptions {
                erase,
                blank_check: false,
                ..Default::default()
            },
        );
        assert!(matches!(result, JobResult::Success { .. }), "{result:?}");
        let commands = commands(&transport);
        let off: Vec<_> = (0..commands.len())
            .filter(|&i| commands[i] == PROTECT_OFF)
            .collect();
        assert_eq!(off.len(), 1, "{name}");
        let write = commands.iter().position(|&op| op == WRITE_CODE).unwrap();
        assert!(off[0] < write, "{name}");
        assert_eq!(commands.contains(&ERASE), erase, "{name}");
        assert!(transport.failures().is_empty());
        assert_eq!(transport.pending(), 0);
    }
}

/// A chip that turns out not blank is left protected.
#[test]
fn a_failed_blank_check_leaves_the_protection_on() {
    for name in ["AT28C256", "W25X20CL"] {
        let part = chip(name);
        let transport = fake_t48(&part, |_| 0x00);
        let (_, changed) = run_program(
            &transport,
            part,
            JobOperation::Program,
            &BufferStore::default(),
            ProgramOptions {
                erase: false,
                ..Default::default()
            },
        );
        assert!(!changed);
        assert!(!commands(&transport).contains(&PROTECT_OFF), "{name}");
    }
}

/// Without an electrical erase, Program writes the chip directly and sends
/// no erase command; the blank check and the verify still run.
#[test]
fn chips_without_electrical_erase_are_written_without_an_erase() {
    for name in ["AT24C256", "M27C256B@DIP28"] {
        let part = chip(name);
        assert!(!part.flags.can_erase, "{name}");
        let blocks = part.code_memory_bytes() / usize::from(part.write_buffer_size);
        let transport = fake_t48(&part, |_| 0xFF);
        for _ in 0..=blocks {
            queue_overcurrent_status(&transport);
        }
        let (result, changed) = run_program(
            &transport,
            part,
            JobOperation::Program,
            &BufferStore::default(),
            ProgramOptions {
                erase: false,
                skip_blank: false,
                ..Default::default()
            },
        );
        assert!(changed, "{name}");
        let commands = commands(&transport);
        assert!(!commands.contains(&ERASE), "{name}");
        assert!(commands.contains(&WRITE_CODE), "{name}");
        assert!(
            transport.failures().is_empty(),
            "{name}: {:?}",
            transport.failures()
        );
        // The image is all zeros and the fake reads 0xFF, so the verify
        // reports the difference after the write.
        assert!(
            matches!(result, JobResult::VerificationMismatch { .. }),
            "{name}: {result:?}"
        );
    }
}
