//! Read Config and Write Config on a scripted T48 holding an ATmega328P:
//! what is read, what is written, and when nothing is.
//!
//! The replies follow the protocol code, not hardware captures, so these
//! show what BurnKit sends, not that a fuse would be programmed.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::Channel;

use super::{
    ChipJobs, ChipTarget,
    default_scripted_tests::{chip, commands, fake_t48},
    execute,
    updates::JobUpdates,
};
use crate::{
    buffers::BufferStore,
    jobs::{ConfigReport, JobOperation, JobResult, MemoryRegion, ProgramOptions, UnsetWord},
    mcu_config::{ConfigValue, ConfigWrite, STALE_OBSERVED},
    programmer::HardwareLock,
    support,
    trace::JobTraces,
};

const READ_FUSES: u8 = 0x08;
const WRITE_FUSES: u8 = 0x09;
const WRITE_LOCK: u8 = 0x14;
const READ_LOCK: u8 = 0x15;

const MCU: &str = "ATMEGA328P@DIP28";

/// The factory fuses of an ATmega328P and its unlocked lock byte.
const FACTORY: [(&str, u16); 4] = [
    ("lfuse", 0x62),
    ("hfuse", 0xd9),
    ("efuse", 0xff),
    ("lock", 0xff),
];

fn values(words: &[(&str, u16)]) -> Vec<ConfigValue> {
    words
        .iter()
        .map(|&(name, value)| ConfigValue {
            name: name.into(),
            value,
        })
        .collect()
}

/// Queues the replies of one read: the fuse bytes, then the lock byte,
/// each after the reply's 8-byte header.
fn queue_read(transport: &ScriptedTransport, fuses: [u8; 3], lock: u8) {
    let mut reply = vec![0u8; 64];
    reply[8..11].copy_from_slice(&fuses);
    transport.queue(EP_CMD_IN, reply);
    let mut reply = vec![0u8; 64];
    reply[8] = lock;
    transport.queue(EP_CMD_IN, reply);
}

fn run(
    transport: &ScriptedTransport,
    chip: Device,
    operation: JobOperation,
    config: Option<ConfigWrite>,
) -> (JobResult, bool) {
    let updates = JobUpdates::new(
        Arc::new(ChipJobs::default()),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_chip_job("1", &operation, &chip.name),
    );
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths: support::bundled_database(),
        image: None,
        operation,
        region: MemoryRegion::Code,
        passes: None,
        program: ProgramOptions::default(),
        config,
        model: ProgrammerModel::T48,
        library_write_sequence: true,
        icsp: None,
    };
    let handle = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
    let mut changed = false;
    let result = execute(
        handle,
        &target,
        &updates,
        &HardwareLock::default(),
        &BufferStore::default(),
        &mut changed,
    );
    (result, changed)
}

fn hfuse_write(observed: &[(&str, u16)], hfuse: u16) -> ConfigWrite {
    ConfigWrite {
        observed: values(observed),
        proposed: values(&[("hfuse", hfuse)]),
        access_risk_confirmed: true,
    }
}

fn sent(transport: &ScriptedTransport, command: u8) -> Vec<u8> {
    transport
        .sent_on(EP_CMD_OUT)
        .into_iter()
        .find(|packet| packet.first() == Some(&command))
        .unwrap_or_else(|| panic!("no packet {command:#04x}"))
}

#[test]
fn read_config_reports_the_fuse_and_lock_words_by_name() {
    let part = chip(MCU);
    let transport = fake_t48(&part, |_| 0);
    queue_read(&transport, [0x62, 0xd9, 0x07], 0xff);
    let (result, changed) = run(&transport, part, JobOperation::ReadConfig, None);
    assert!(!changed);
    assert_eq!(
        result,
        JobResult::Configuration(ConfigReport {
            // The efuse bits outside its mask read as ones.
            values: values(&FACTORY),
            written: Vec::new(),
            unset: Vec::new(),
        })
    );
    let commands = commands(&transport);
    assert!(commands.contains(&READ_FUSES) && commands.contains(&READ_LOCK));
    assert!(!commands.contains(&WRITE_FUSES) && !commands.contains(&WRITE_LOCK));
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}

#[test]
fn a_short_reply_is_an_error_and_never_reads_as_erased() {
    let part = chip(MCU);
    let transport = fake_t48(&part, |_| 0);
    transport.queue(EP_CMD_IN, vec![0u8; 9]);
    let (result, _) = run(&transport, part, JobOperation::ReadConfig, None);
    let JobResult::OperationError { message, .. } = result else {
        panic!("expected an error, got {result:?}");
    };
    assert!(
        message.ends_with("The programmer returned 1 of 3 configuration bytes."),
        "{message}"
    );
}

#[test]
fn write_config_writes_every_word_and_reads_it_back() {
    let part = chip(MCU);
    let transport = fake_t48(&part, |_| 0);
    queue_read(&transport, [0x62, 0xd9, 0xff], 0xff);
    queue_read(&transport, [0x62, 0xda, 0xff], 0xff);
    let (result, changed) = run(
        &transport,
        part,
        JobOperation::WriteConfig,
        Some(hfuse_write(&FACTORY, 0xda)),
    );
    assert!(changed);
    assert_eq!(
        result,
        JobResult::Configuration(ConfigReport {
            values: values(&[
                ("lfuse", 0x62),
                ("hfuse", 0xda),
                ("efuse", 0xff),
                ("lock", 0xff)
            ]),
            written: vec!["hfuse".into()],
            unset: Vec::new(),
        })
    );
    // The unchanged words are written back as they were read.
    assert_eq!(sent(&transport, WRITE_FUSES)[8..11], [0x62, 0xda, 0xff]);
    assert_eq!(sent(&transport, WRITE_LOCK)[8], 0xff);
    assert!(
        transport.failures().is_empty(),
        "{:?}",
        transport.failures()
    );
    assert_eq!(transport.pending(), 0);
}

#[test]
fn a_word_that_reads_back_otherwise_is_reported_unset() {
    let part = chip(MCU);
    let transport = fake_t48(&part, |_| 0);
    queue_read(&transport, [0x62, 0xd9, 0xff], 0xff);
    queue_read(&transport, [0x62, 0xd9, 0xff], 0xff);
    let (result, changed) = run(
        &transport,
        part,
        JobOperation::WriteConfig,
        Some(hfuse_write(&FACTORY, 0xda)),
    );
    assert!(changed);
    let JobResult::Configuration(report) = result else {
        panic!("expected a configuration, got {result:?}");
    };
    assert_eq!(
        report.unset,
        [UnsetWord {
            name: "hfuse".into(),
            expected: 0xda,
            actual: 0xd9,
        }]
    );
}

#[test]
fn a_chip_that_no_longer_holds_the_shown_values_is_not_written() {
    let part = chip(MCU);
    let transport = fake_t48(&part, |_| 0);
    // Another chip in the socket: its lfuse differs from the one shown.
    queue_read(&transport, [0xff, 0xd9, 0xff], 0xff);
    let (result, changed) = run(
        &transport,
        part,
        JobOperation::WriteConfig,
        Some(hfuse_write(&FACTORY, 0xda)),
    );
    assert!(!changed);
    assert!(
        matches!(&result, JobResult::OperationError { message, .. } if message == STALE_OBSERVED),
        "{result:?}"
    );
    let commands = commands(&transport);
    assert!(!commands.contains(&WRITE_FUSES) && !commands.contains(&WRITE_LOCK));
    assert_eq!(transport.pending(), 0);
}
