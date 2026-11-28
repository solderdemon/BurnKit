//! The self-test job on a scripted T48.
//!
//! The fake answers each `0x35` read-pins request as the library's parser
//! reads it (`read_pins` and `zif_pin_state` in `protocol/t48.rs`): the
//! overcurrent flag in byte 1 and one bit per pin driver from byte 8. The
//! levels follow what the library expects of a healthy programmer: a
//! switched-on VPP or VCC driver reads high, a GND driver low, a driven I/O
//! pin its level, and every other pin the pull resistors; the overcurrent
//! flag is set while a GND driver and a VPP or VCC driver are on together.
//! No reply was taken from a hardware capture, so these tests show what
//! BurnKit sends and how it reads the replies, not how a T48 answers.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle, SelfTestGroup,
    protocol::t48::self_test_pin_bits,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, Packet, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::Channel;

use super::{execute, report::Group};
use crate::{
    chip_jobs::{ChipJobs, updates::JobUpdates},
    jobs::JobResult,
    trace::JobTraces,
};

const RESET_PIN_DRIVERS: u8 = 0x2D;
const SET_VCC: u8 = 0x2E;
const SET_VPP: u8 = 0x2F;
const SET_GND: u8 = 0x30;
const PULL_UPS: u8 = 0x31;
const PULL_DOWNS: u8 = 0x32;
const READ_PINS: u8 = 0x35;
const SET_OUT: u8 = 0x36;
const END_TRANSACTION: u8 = 0x04;
const DRIVERS: usize = 56;

/// Faults of the fake programmer.
#[derive(Clone, Default)]
struct Faults {
    /// Drivers whose pin reads this level whatever drives it.
    stuck: Vec<(u8, u8)>,
    /// Drivers that never drive their pin.
    dead: Vec<u8>,
    /// Trip the overcurrent flag while this driver is on (opcode, pin).
    trip: Option<(u8, u8)>,
    /// The overcurrent protection never trips.
    no_protection: bool,
}

#[derive(Default)]
struct Drivers {
    vpp: Vec<u8>,
    vcc: Vec<u8>,
    gnd: Vec<u8>,
    pull_up: bool,
    out: Option<(u8, u8)>,
}

fn switched_on(packet: &[u8], group: SelfTestGroup) -> Vec<u8> {
    self_test_pin_bits(group)
        .into_iter()
        .filter(|&(_, byte, mask)| packet.get(byte).is_some_and(|&b| b & mask != 0))
        .map(|(pin, _, _)| pin)
        .collect()
}

/// The driver state after every command sent so far.
fn drivers(sent: &[Packet]) -> Drivers {
    let mut state = Drivers::default();
    for packet in sent.iter().filter(|p| p.endpoint == EP_CMD_OUT) {
        let data = &packet.data;
        match data[0] {
            RESET_PIN_DRIVERS => state = Drivers::default(),
            PULL_UPS | PULL_DOWNS => {
                state.pull_up = data[0] == PULL_UPS;
                state.out = None;
            }
            SET_VPP => state.vpp = switched_on(data, SelfTestGroup::Vpp),
            SET_VCC => state.vcc = switched_on(data, SelfTestGroup::Vcc),
            SET_GND => state.gnd = switched_on(data, SelfTestGroup::Gnd),
            SET_OUT => state.out = Some((data[1], data[4] + 1)),
            _ => {}
        }
    }
    state
}

fn read_pins(state: &Drivers, faults: &Faults) -> Vec<u8> {
    let mut reply = vec![0u8; 16];
    let live = |pins: &[u8], pin: u8| pins.contains(&pin) && !faults.dead.contains(&pin);
    for pin in 1..=DRIVERS as u8 {
        let mut level = u8::from(state.pull_up);
        if live(&state.vpp, pin) || live(&state.vcc, pin) {
            level = 1;
        }
        if live(&state.gnd, pin) {
            level = 0;
        }
        if let Some((driven, out)) = state.out
            && out == pin
            && !faults.dead.contains(&pin)
        {
            level = driven;
        }
        if let Some(&(_, stuck)) = faults.stuck.iter().find(|(p, _)| *p == pin) {
            level = stuck;
        }
        let index = usize::from(pin - 1);
        reply[8 + index / 8] |= level << (index % 8);
    }
    let powered = !state.vpp.is_empty() || !state.vcc.is_empty();
    let tripped = faults.trip.is_some_and(|(opcode, pin)| match opcode {
        SET_VPP => state.vpp.contains(&pin),
        SET_VCC => state.vcc.contains(&pin),
        _ => state.gnd.contains(&pin),
    });
    reply[1] = u8::from(tripped || (!faults.no_protection && powered && !state.gnd.is_empty()));
    reply
}

/// A fake T48 with an empty socket; it stops answering after `answers`
/// read-pins requests when that is set.
fn fake_t48(faults: Faults, answers: Option<usize>) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.respond_with(move |request, sent| {
        if request.endpoint != EP_CMD_IN {
            return None;
        }
        let last = sent.iter().rev().find(|p| p.endpoint == EP_CMD_OUT)?;
        match last.data[0] {
            // System info: a T48 on firmware 00.1.39.
            0x00 => {
                let mut reply = vec![0u8; 64];
                reply[4] = 39;
                reply[5] = 1;
                reply[6] = 7;
                Some(reply)
            }
            READ_PINS => {
                let asked = sent
                    .iter()
                    .filter(|p| p.endpoint == EP_CMD_OUT && p.data[0] == READ_PINS)
                    .count();
                if answers.is_some_and(|limit| asked > limit) {
                    return None;
                }
                Some(read_pins(&drivers(sent), &faults))
            }
            _ => None,
        }
    });
    transport
}

fn run(transport: &ScriptedTransport) -> JobResult {
    let jobs = Arc::new(ChipJobs::default());
    let updates = JobUpdates::new(
        Arc::clone(&jobs),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_self_test("1"),
    );
    let mut handle = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
    execute(&mut handle, &updates)
}

fn opcodes(transport: &ScriptedTransport) -> Vec<u8> {
    transport
        .sent_on(EP_CMD_OUT)
        .iter()
        .map(|packet| packet[0])
        .collect()
}

#[test]
fn a_healthy_programmer_passes_every_group() {
    let transport = fake_t48(Faults::default(), None);
    let JobResult::SelfTest(report) = run(&transport) else {
        panic!("expected a self-test report");
    };
    assert!(report.passed, "{report:?}");
    assert!(report.completed);
    let tested: Vec<(Group, usize)> = report
        .groups
        .iter()
        .map(|group| (group.group, group.tested))
        .collect();
    assert_eq!(
        tested,
        [
            (Group::Vpp, 17),
            (Group::Vcc, 34),
            (Group::Gnd, 35),
            (Group::Logic0, 53),
            (Group::Logic1, 53)
        ]
    );
    let sent = opcodes(&transport);
    // One read per driver switched on, and two for the protection checks.
    assert_eq!(sent.iter().filter(|&&op| op == READ_PINS).count(), 194);
    // No transaction: the self-test needs no chip.
    assert!(!sent.contains(&0x03) && !sent.contains(&END_TRANSACTION));
    assert_eq!(sent.last(), Some(&RESET_PIN_DRIVERS));
    assert!(transport.failures().is_empty());
}

#[test]
fn bad_drivers_are_reported_by_test_and_pin() {
    // ZIF pin 5 shorted to ground, VPP driver 9 dead, ICSP J1 stuck high.
    let faults = Faults {
        stuck: vec![(5, 0), (41, 1)],
        dead: vec![9],
        ..Faults::default()
    };
    let transport = fake_t48(faults, None);
    let JobResult::SelfTest(report) = run(&transport) else {
        panic!("expected a self-test report");
    };
    assert!(!report.passed);
    assert!(report.completed);
    assert_eq!(report.failing_zif_pins, [5, 9]);
    assert_eq!(report.failing_icsp_pins, [1]);
    let vpp = &report.groups[0];
    let dead = vpp
        .failures
        .iter()
        .find(|failure| failure.pin.zif == Some(9))
        .unwrap();
    assert!(dead.wrong_level);
    // Pin 5 reads low when VCC drives it high.
    let vcc = &report.groups[1];
    assert!(
        vcc.failures
            .iter()
            .any(|failure| failure.pin.zif == Some(5) && failure.wrong_level)
    );
    // And it follows every GND driver, as a possible short.
    let gnd = &report.groups[2];
    assert!(
        gnd.failures
            .iter()
            .all(|failure| failure.followers.iter().any(|pin| pin.zif == Some(5)))
    );
    assert_eq!(report.vpp_protection, Some(true));
    assert!(report.error_count > 0);
}

#[test]
fn an_overcurrent_trip_stops_the_test_and_resets_the_drivers() {
    let faults = Faults {
        trip: Some((SET_VCC, 30)),
        ..Faults::default()
    };
    let transport = fake_t48(faults, None);
    let JobResult::SelfTest(report) = run(&transport) else {
        panic!("expected a self-test report");
    };
    assert!(!report.passed);
    assert!(!report.completed);
    let trip = report.overcurrent_trip.unwrap();
    assert_eq!(trip.group, Group::Vcc);
    assert_eq!(trip.pin.zif, Some(30));
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.vcc_protection, None);
    let sent = opcodes(&transport);
    assert_eq!(
        sent[sent.len() - 4..],
        [SET_VCC, READ_PINS, RESET_PIN_DRIVERS, END_TRANSACTION]
    );
}

#[test]
fn a_protection_that_never_trips_fails_the_test() {
    let faults = Faults {
        no_protection: true,
        ..Faults::default()
    };
    let JobResult::SelfTest(report) = run(&fake_t48(faults, None)) else {
        panic!("expected a self-test report");
    };
    assert!(!report.passed);
    assert_eq!(report.vpp_protection, Some(false));
    assert_eq!(report.vcc_protection, Some(false));
    assert!(report.failing_zif_pins.is_empty());
}

#[test]
fn a_lost_reply_ends_in_an_error_after_resetting_the_drivers() {
    let transport = fake_t48(Faults::default(), Some(20));
    let result = run(&transport);
    let JobResult::OperationError {
        requires_reconnect, ..
    } = result
    else {
        panic!("expected an operation error, got {result:?}");
    };
    assert!(requires_reconnect);
    let sent = opcodes(&transport);
    assert_eq!(sent.last(), Some(&RESET_PIN_DRIVERS));
    assert_eq!(sent.iter().filter(|&&op| op == READ_PINS).count(), 21);
}
