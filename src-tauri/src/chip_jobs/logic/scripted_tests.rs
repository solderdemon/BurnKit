//! Logic tests and auto-find on a scripted T48 that behaves like a 7400.
//!
//! The replies follow the library's protocol code (`do_ic_test_pass` and
//! `get_ovc_status` in `protocol/tl866iiplus.rs`): each vector is one
//! 32-byte `0x28` request carrying the pin states as nibbles, with the pull
//! direction in bit 7 of byte 1, and the reply carries one level nibble per
//! pin from byte 8 and the overcurrent flag in byte 1. No reply was taken
//! from a hardware capture, so these tests show what BurnKit sends and how
//! it reads the replies, not how a T48 answers.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    device::ProgrammerModel,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, Packet, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::Channel;

use super::auto_find::{self, AutoFindRequest, Scan};
use crate::{
    buffers::BufferStore,
    chip_jobs::{ChipJobs, ChipTarget, execute, updates::JobUpdates},
    jobs::{JobOperation, JobResult},
    model_profile::ModelProfile,
    programmer::HardwareLock,
    support,
    trace::JobTraces,
};

const BEGIN_TRANSACTION: u8 = 0x03;
const END_TRANSACTION: u8 = 0x04;
const LOGIC_TEST: u8 = 0x28;
const REQUEST_STATUS: u8 = 0x39;

/// A 7400's four NAND gates as `(input, input, output)` pins.
const GATES: [(usize, usize, usize); 4] = [(1, 2, 3), (4, 5, 6), (9, 10, 8), (12, 13, 11)];

/// What a pin of the fake chip reads: a fixed level or nothing driving it.
#[derive(Clone, Copy)]
enum Fault {
    Stuck(u8),
    Open,
}

/// The level each pin of a 7400 reads for one request. Pins the programmer
/// drives (`0`, `1`) read back as driven, the supply and ground as such, and
/// undriven inputs follow the pull resistors.
fn nand_levels(states: &[u8], pull_down: bool, faults: &[(usize, Fault)]) -> Vec<u8> {
    let pull = u8::from(!pull_down);
    let mut levels: Vec<u8> = states
        .iter()
        .map(|&state| match state {
            0 | 1 => state,
            7 => 0,
            8 => 1,
            _ => pull,
        })
        .collect();
    for (a, b, y) in GATES {
        levels[y - 1] = u8::from(!(levels[a - 1] == 1 && levels[b - 1] == 1));
    }
    for &(pin, fault) in faults {
        levels[pin - 1] = match fault {
            Fault::Stuck(level) => level,
            Fault::Open => pull,
        };
    }
    levels
}

/// The pin states of a `0x28` request.
fn sent_states(packet: &[u8]) -> Vec<u8> {
    let pins = usize::from(packet[2]);
    (0..pins)
        .map(|pin| (packet[8 + pin / 2] >> (4 * (pin & 1))) & 0xf)
        .collect()
}

fn reply(packet: &Packet, faults: &[(usize, Fault)]) -> Option<Vec<u8>> {
    let mut reply = vec![0u8; 32];
    match packet.data.first()? {
        // System info: a T48 on firmware 00.1.39.
        0x00 => {
            reply.resize(64, 0);
            reply[4] = 39;
            reply[5] = 1;
            reply[6] = 7;
        }
        // No error, no overcurrent.
        &REQUEST_STATUS => {}
        &LOGIC_TEST => {
            let levels = nand_levels(
                &sent_states(&packet.data),
                packet.data[1] & 0x80 != 0,
                faults,
            );
            for (pin, level) in levels.into_iter().enumerate() {
                reply[8 + pin / 2] |= level << (4 * (pin & 1));
            }
        }
        _ => return None,
    }
    Some(reply)
}

/// A fake T48 with a 7400 in the socket, answering every command read.
fn fake_7400(faults: Vec<(usize, Fault)>) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.respond_with(move |request, sent| {
        if request.endpoint != EP_CMD_IN {
            return None;
        }
        let last = sent
            .iter()
            .rev()
            .find(|packet| packet.endpoint == EP_CMD_OUT)?;
        reply(last, &faults)
    });
    transport
}

fn updates(jobs: &Arc<ChipJobs>, operation: &str) -> JobUpdates {
    JobUpdates::new(
        Arc::clone(jobs),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_chip_job("1", &operation, "7400"),
    )
}

fn open(transport: &ScriptedTransport) -> MiniproHandle {
    MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap()
}

fn commands(transport: &ScriptedTransport) -> Vec<Vec<u8>> {
    transport.sent_on(EP_CMD_OUT)
}

fn test_7400(faults: Vec<(usize, Fault)>) -> (JobResult, ScriptedTransport) {
    let chip = support::find("7400", ProgrammerModel::T48).unwrap();
    let transport = fake_7400(faults);
    let target = ChipTarget {
        chip: Arc::new(chip),
        paths: support::bundled_database(),
        image: None,
        operation: JobOperation::LogicTest,
        region: crate::jobs::MemoryRegion::Code,
        passes: None,
        program: Default::default(),
        config: None,
        model: ProgrammerModel::T48,
        library_write_sequence: false,
        icsp: None,
    };
    let jobs = Arc::new(ChipJobs::default());
    let result = execute(
        open(&transport),
        &target,
        &updates(&jobs, "logicTest"),
        &HardwareLock::default(),
        &BufferStore::default(),
        &mut false,
    );
    (result, transport)
}

#[test]
fn a_logic_test_sends_every_vector_in_both_pull_directions() {
    let (result, transport) = test_7400(Vec::new());
    let JobResult::LogicTest(report) = result else {
        panic!("expected a logic test report, got {result:?}");
    };
    assert!(report.passed, "{report:?}");
    let sent = commands(&transport);
    let opcodes: Vec<u8> = sent.iter().map(|packet| packet[0]).collect();
    // Info, begin, status, 4 vectors with pull-ups and 4 with pull-downs, end.
    assert_eq!(
        opcodes,
        [
            0x00,
            BEGIN_TRANSACTION,
            REQUEST_STATUS,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            LOGIC_TEST,
            END_TRANSACTION
        ]
    );
    let tests: Vec<_> = sent
        .iter()
        .filter(|packet| packet[0] == LOGIC_TEST)
        .collect();
    let chip = support::find("7400", ProgrammerModel::T48).unwrap();
    for (index, packet) in tests.iter().enumerate() {
        // 5 V is code 0 in the library's table; bit 7 selects the pull-downs.
        assert_eq!(packet[1], if index < 4 { 0x00 } else { 0x80 });
        assert_eq!(packet[2], 14);
        assert_eq!(usize::from(packet[4]), index % 4);
        assert_eq!(
            sent_states(packet),
            chip.vectors.as_deref().unwrap()[index % 4 * 14..][..14]
        );
    }
    assert!(transport.failures().is_empty());
}

#[test]
fn a_faulty_part_reports_its_failing_pins() {
    let (result, _) = test_7400(vec![(3, Fault::Stuck(1)), (8, Fault::Open)]);
    let JobResult::LogicTest(report) = result else {
        panic!("expected a logic test report, got {result:?}");
    };
    assert!(!report.passed);
    assert_eq!(report.failing_pins, [3, 8]);
    assert_eq!(report.mismatch_count, 5);
    assert_eq!(report.failing_vectors.len(), 4);
}

fn scan(transport: &ScriptedTransport, jobs: &Arc<ChipJobs>, supply: Option<&str>) -> JobResult {
    let request = AutoFindRequest {
        pin_count: 14,
        supply: supply.map(Into::into),
        confirmed: true,
    };
    let (candidates, vcc) =
        auto_find::admit(&request, ModelProfile::new(ProgrammerModel::T48)).unwrap();
    let scan = Scan {
        model: ProgrammerModel::T48,
        pin_count: 14,
        supply: request.supply,
        vcc,
        candidates,
    };
    auto_find::execute(
        &mut open(transport),
        &updates(jobs, "logicAutoFind"),
        &HardwareLock::default(),
        scan,
    )
}

#[test]
fn auto_find_lists_the_parts_whose_vectors_the_chip_passes() {
    let transport = fake_7400(Vec::new());
    let result = scan(&transport, &Arc::new(ChipJobs::default()), None);
    let JobResult::LogicAutoFind(report) = result else {
        panic!("expected an auto-find report, got {result:?}");
    };
    assert!(!report.cancelled);
    assert_eq!(report.tested, report.candidates);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let names: Vec<_> = report.matches.iter().map(|m| m.name.as_str()).collect();
    eprintln!(
        "auto-find on a fake 7400: {names:?} of {}",
        report.candidates
    );
    // The 7400 and the parts the catalog lists with the same vectors.
    for name in ["7400", "7437", "74132"] {
        assert!(names.contains(&name), "{names:?}");
    }
    assert!(!names.contains(&"7404"), "{names:?}");
    // Each catalog entry in its own transaction, aliases once.
    let opcodes: Vec<u8> = commands(&transport).iter().map(|p| p[0]).collect();
    let begins = opcodes
        .iter()
        .filter(|&&op| op == BEGIN_TRANSACTION)
        .count();
    let ends = opcodes.iter().filter(|&&op| op == END_TRANSACTION).count();
    assert_eq!(begins, ends);
    assert!(begins < report.candidates, "{begins}");
    assert!(transport.failures().is_empty());
}

#[test]
fn auto_find_sends_the_chosen_supply_to_every_candidate() {
    let transport = fake_7400(Vec::new());
    let result = scan(&transport, &Arc::new(ChipJobs::default()), Some("3.3"));
    assert!(matches!(result, JobResult::LogicAutoFind(_)), "{result:?}");
    let tests: Vec<_> = commands(&transport)
        .into_iter()
        .filter(|packet| packet[0] == LOGIC_TEST)
        .collect();
    assert!(!tests.is_empty());
    assert!(tests.iter().all(|packet| packet[1] & 0x7f == 0x01));
}

#[test]
fn a_cancelled_scan_stops_between_candidates_and_keeps_its_matches() {
    let jobs = Arc::new(ChipJobs::default());
    let transport = ScriptedTransport::new();
    let cancel = Arc::clone(&jobs);
    transport.respond_with(move |request, sent| {
        // Ask to stop once three candidates have ended.
        let ended = sent
            .iter()
            .filter(|p| p.endpoint == EP_CMD_OUT && p.data[0] == END_TRANSACTION)
            .count();
        if ended >= 3 {
            *cancel.cancel.lock().unwrap() = Some("1".into());
        }
        if request.endpoint != EP_CMD_IN {
            return None;
        }
        let last = sent.iter().rev().find(|p| p.endpoint == EP_CMD_OUT)?;
        reply(last, &[])
    });
    let result = scan(&transport, &jobs, None);
    let JobResult::LogicAutoFind(report) = result else {
        panic!("expected an auto-find report, got {result:?}");
    };
    assert!(report.cancelled);
    assert!(report.tested >= 3 && report.tested < report.candidates);
    let opcodes: Vec<u8> = commands(&transport).iter().map(|p| p[0]).collect();
    // Every begun candidate ended, and the scan stopped one entry after
    // the request.
    let begins = opcodes
        .iter()
        .filter(|&&op| op == BEGIN_TRANSACTION)
        .count();
    let ended = opcodes.iter().filter(|&&op| op == END_TRANSACTION).count();
    assert_eq!(begins, ended);
    assert_eq!(begins, 4);
    assert_eq!(opcodes.last(), Some(&END_TRANSACTION));
}
