//! The pin contact check of an SST39SF040 on a scripted T48, standalone and
//! inside a Read job.
//!
//! The pin-detect replies follow `pin_test_t48` in the vendored
//! `protocol/tl866iiplus.rs` (the T48 path of the protocol code): command
//! `0x3E`, and a reply whose bytes 8..13 hold the ZIF1–ZIF40 contact bitmap,
//! bit `p - 1` of byte `8 + (p - 1) / 8` set when ZIF pin `p` has contact.
//! They come from reading that code, not from hardware captures.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    database::get_pin_map,
    device::{Device, ProgrammerModel},
    operations,
    protocol::PinTestResult,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, EP_DATA2_IN, EP_DATA3_IN, ScriptedTransport},
    usb::TL866II_PID,
    zif::zif_to_device,
};
use tauri::ipc::Channel;

use super::grade;
use crate::jobs::MemoryRegion;
use crate::{
    buffers::BufferStore,
    chip_jobs::{ChipJobs, ChipTarget, admit, execute, updates::JobUpdates, validate_request},
    jobs::{
        ConnectionMethod, ContactOutcome, ContactReport, JobOperation, JobRejection, JobRequest,
        JobResult,
    },
    model_profile::ModelProfile,
    programmer::HardwareLock,
    support::{self, ChipSupport, NO_CONTACT_CHECK},
    trace::JobTraces,
};

const CHIP: &str = "SST39SF040";
const PIN_DETECT: u8 = 0x3E;
const BEGIN_TRANSACTION: u8 = 0x03;
const END_TRANSACTION: u8 = 0x04;

fn t48() -> ModelProfile {
    ModelProfile::new(ProgrammerModel::T48)
}

fn chip() -> Device {
    support::find(CHIP, ProgrammerModel::T48).unwrap()
}

/// The chip pins the T48 tests for this chip, from its pin map.
fn tested_pins(chip: &Device) -> Vec<u16> {
    let paths = support::bundled_database();
    let map = get_pin_map(&paths.infoic, chip.pin_map & 0xFF)
        .unwrap()
        .unwrap();
    let pin_count = usize::from(chip.package_details.pin_count);
    let mut pins: Vec<u16> = map
        .mask
        .iter()
        .filter_map(|&zif| {
            zif_to_device(&t48().zif(), usize::from(zif), pin_count).map(|pin| pin as u16)
        })
        .collect();
    pins.sort_unstable();
    pins
}

/// A T48 on firmware 00.1.39, in the layout `get_system_info` parses.
fn t48_system_info() -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[4] = 39;
    reply[5] = 1;
    reply[6] = 7;
    reply
}

/// The pin-detect reply with every ZIF pin in contact except the socket
/// positions of `open_chip_pins`.
fn pin_detect_reply(chip: &Device, open_chip_pins: &[u16]) -> Vec<u8> {
    let mut reply = vec![0u8; 16];
    reply[0] = PIN_DETECT;
    reply[8..13].fill(0xFF);
    for &pin in open_chip_pins {
        let zif = support::socket_position(chip, t48(), usize::from(pin)).unwrap() - 1;
        reply[8 + zif / 8] &= !(1 << (zif % 8));
    }
    reply
}

/// A fake T48 that answers the system info, the overcurrent status after
/// `begin_transaction`, and, when `pins` is set, one pin detect. Nothing
/// else is answered, so a later chip ID or memory read fails the job.
fn fake_t48(pins: Option<Vec<u8>>) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.queue(EP_CMD_IN, t48_system_info());
    transport.queue(EP_CMD_IN, vec![0u8; 32]);
    if let Some(pins) = pins {
        transport.queue(EP_CMD_IN, pins);
    }
    transport
}

fn run(transport: &ScriptedTransport, chip: Device, operation: JobOperation) -> JobResult {
    let updates = JobUpdates::new(
        Arc::new(ChipJobs::default()),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_chip_job("1", &operation, CHIP),
    );
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths: support::bundled_database(),
        image: None,
        operation,
        region: crate::jobs::MemoryRegion::Code,
        passes: None,
        program: Default::default(),
        config: None,
        model: ProgrammerModel::T48,
        library_write_sequence: false,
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
    assert!(!changed, "the contact check never changes the chip");
    result
}

/// The command opcodes sent after the pin detect, if one was sent.
fn commands_after_pin_detect(transport: &ScriptedTransport) -> Option<Vec<u8>> {
    let commands: Vec<u8> = transport
        .sent_on(EP_CMD_OUT)
        .iter()
        .filter_map(|packet| packet.first().copied())
        .collect();
    let detect = commands.iter().position(|&op| op == PIN_DETECT)?;
    Some(commands[detect + 1..].to_vec())
}

fn data_reads(transport: &ScriptedTransport) -> usize {
    transport
        .reads()
        .iter()
        .filter(|read| matches!(read.endpoint, EP_DATA2_IN | EP_DATA3_IN))
        .count()
}

#[test]
fn a_seated_chip_passes_the_standalone_check() {
    let chip = chip();
    let transport = fake_t48(Some(pin_detect_reply(&chip, &[])));
    let result = run(&transport, chip.clone(), JobOperation::CheckContacts);
    assert_eq!(
        result,
        JobResult::PinContact(ContactReport {
            outcome: ContactOutcome::Contact,
            bad_pins: vec![],
            bad_socket_pins: vec![],
            tested_pins: tested_pins(&chip),
        })
    );
    // Only re-entering and ending the transaction follow the detect.
    assert_eq!(
        commands_after_pin_detect(&transport).unwrap(),
        [BEGIN_TRANSACTION, END_TRANSACTION]
    );
    assert_eq!(data_reads(&transport), 0);
    assert!(transport.failures().is_empty());
    assert_eq!(transport.pending(), 0);
}

#[test]
fn failing_pins_stop_a_read_before_any_chip_command() {
    let chip = chip();
    let open = [3, 14, 28];
    assert!(open.iter().all(|pin| tested_pins(&chip).contains(pin)));
    let transport = fake_t48(Some(pin_detect_reply(&chip, &open)));
    let result = run(&transport, chip.clone(), JobOperation::Read);
    assert_eq!(
        result,
        JobResult::PinContact(ContactReport {
            outcome: ContactOutcome::NoContact,
            bad_pins: open.to_vec(),
            // DIP-32 at the USB end of the 40-pin socket: the right row
            // starts at ZIF 25.
            bad_socket_pins: vec![3, 14, 36],
            tested_pins: tested_pins(&chip),
        })
    );
    // No chip ID, read, erase, or write command after the check.
    assert_eq!(
        commands_after_pin_detect(&transport).unwrap(),
        [BEGIN_TRANSACTION, END_TRANSACTION]
    );
    assert_eq!(data_reads(&transport), 0);
    assert!(transport.failures().is_empty());
    assert_eq!(transport.pending(), 0);
}

#[test]
fn every_tested_pin_open_is_an_empty_socket() {
    let chip = chip();
    let all = tested_pins(&chip);
    let transport = fake_t48(Some(pin_detect_reply(&chip, &all)));
    let JobResult::PinContact(report) = run(&transport, chip, JobOperation::CheckContacts) else {
        panic!("expected a contact report");
    };
    assert_eq!(report.outcome, ContactOutcome::EmptySocket);
    assert_eq!(report.bad_pins, all);
    assert!(transport.failures().is_empty());
}

#[test]
fn a_chip_without_a_pin_map_is_not_available_rather_than_a_pass() {
    // The library returns an empty result for a missing map; it is never a pass.
    assert_eq!(
        grade(&PinTestResult::default(), &chip(), t48()).outcome,
        ContactOutcome::NotAvailable
    );

    // A pin-map index the database does not hold: nothing is measured.
    let paths = support::bundled_database();
    let missing = (1..=0xFF)
        .rev()
        .find(|&index| get_pin_map(&paths.infoic, index).unwrap().is_none())
        .expect("an unused pin-map index");
    let mut unmapped = chip();
    unmapped.pin_map = missing;
    assert!(operations::pin_check_gate_applies(
        ProgrammerModel::T48,
        false,
        &unmapped
    ));
    let transport = fake_t48(None);
    let result = run(&transport, unmapped, JobOperation::CheckContacts);
    assert_eq!(
        result,
        JobResult::PinContact(ContactReport {
            outcome: ContactOutcome::NotAvailable,
            bad_pins: vec![],
            bad_socket_pins: vec![],
            tested_pins: vec![],
        })
    );
    assert_eq!(commands_after_pin_detect(&transport), None);

    // No pin map at all: the check is not offered.
    let mut none = chip();
    none.pin_map = 0;
    let support = ChipSupport::resolve(&none, t48());
    assert!(support.allows(JobOperation::Read));
    assert!(!support.allows(JobOperation::CheckContacts));
    assert_eq!(
        support.reason(&none, JobOperation::CheckContacts),
        NO_CONTACT_CHECK
    );
    let transport = fake_t48(None);
    let JobResult::PinContact(report) = run(&transport, none, JobOperation::CheckContacts) else {
        panic!("expected a contact report");
    };
    assert_eq!(report.outcome, ContactOutcome::NotAvailable);
    assert_eq!(commands_after_pin_detect(&transport), None);
}

fn check_request(chip_name: &str) -> JobRequest {
    JobRequest {
        operation: JobOperation::CheckContacts,
        chip_name: chip_name.into(),
        connection: ConnectionMethod::Zif,
        icsp_power: false,
        region: MemoryRegion::Code,
        image: None,
        confirmed: false,
        passes: None,
        program: None,
        config: None,
        serial: None,
    }
}

#[test]
fn the_standalone_check_is_refused_where_the_tiers_allow_nothing() {
    let request = check_request(CHIP);
    assert!(validate_request(&request, t48()).is_ok());
    assert!(admit(&request, t48()).is_ok());

    // Unavailable entries on the T48.
    for name in ["PIC18F24J10(ISP)", "628512"] {
        let request = check_request(name);
        assert!(
            matches!(
                validate_request(&request, t48()).and_then(|()| admit(&request, t48())),
                Err(JobRejection::Unavailable { .. })
            ),
            "{name}"
        );
    }
    // The same chip on models whose tiers allow nothing.
    for model in [ProgrammerModel::T56, ProgrammerModel::T76] {
        assert!(matches!(
            validate_request(&request, ModelProfile::new(model)),
            Err(JobRejection::Unavailable { .. })
        ));
        let chip = support::find(CHIP, model).unwrap();
        let support = ChipSupport::resolve(&chip, ModelProfile::new(model));
        assert!(!support.allows(JobOperation::CheckContacts));
    }
}

#[test]
fn the_socket_probe_tells_a_seated_chip_from_an_empty_socket() {
    let chip = chip();
    let probe = |reply: Vec<u8>| {
        let transport = fake_t48(Some(reply));
        let mut handle =
            MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
        let outcome = super::probe::probe(
            &mut handle,
            Arc::new(chip.clone()),
            &support::bundled_database(),
        )
        .unwrap();
        // The probe ends its transaction and sends nothing to the chip.
        assert_eq!(
            commands_after_pin_detect(&transport).unwrap(),
            [BEGIN_TRANSACTION, END_TRANSACTION]
        );
        assert_eq!(data_reads(&transport), 0);
        assert_eq!(transport.pending(), 0);
        outcome
    };

    assert_eq!(probe(pin_detect_reply(&chip, &[])), ContactOutcome::Contact);
    assert_eq!(
        probe(pin_detect_reply(&chip, &[3])),
        ContactOutcome::NoContact
    );
    let mut empty = pin_detect_reply(&chip, &[]);
    empty[8..13].fill(0);
    assert_eq!(probe(empty), ContactOutcome::EmptySocket);
}
