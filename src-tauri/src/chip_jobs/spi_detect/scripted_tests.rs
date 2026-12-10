//! SPI autodetect on a scripted T48.
//!
//! The fake answers the `0x37` request as the library's parser reads it
//! (`spi_autodetect` in `protocol/tl866iiplus.rs`): 32 bytes with the ID
//! big-endian in bytes 2 to 4. No reply was taken from a hardware capture,
//! so these tests show what BurnKit sends and how it reads the reply, not
//! how a T48 answers.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    device::ProgrammerModel,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::Channel;

use super::{Detect, SpiDetectRequest, UNCONFIRMED, UNKNOWN_PACKAGE, admit, execute};
use crate::{
    chip_jobs::{ChipJobs, updates::JobUpdates},
    jobs::{JobRejection, JobResult},
    model_profile::ModelProfile,
    support::{UNQUALIFIED_MODEL, bundled_database},
    trace::JobTraces,
};

const AUTODETECT: u8 = 0x37;
const RESET_PIN_DRIVERS: u8 = 0x2D;
/// Winbond W25Q64: manufacturer 0xEF, memory type 0x40, capacity 0x17.
const W25Q64: [u8; 3] = [0xEF, 0x40, 0x17];

/// A fake T48 on firmware 00.1.39 whose chip answers `id`, or that sends
/// no autodetect reply when `id` is `None`.
fn fake_t48(id: Option<[u8; 3]>) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.respond_with(move |request, sent| {
        if request.endpoint != EP_CMD_IN {
            return None;
        }
        let last = sent.iter().rev().find(|p| p.endpoint == EP_CMD_OUT)?;
        match last.data[0] {
            0x00 => {
                let mut reply = vec![0u8; 64];
                reply[4] = 39;
                reply[5] = 1;
                reply[6] = 7;
                Some(reply)
            }
            AUTODETECT => {
                let id = id?;
                let mut reply = vec![0u8; 32];
                reply[0] = AUTODETECT;
                reply[2..5].copy_from_slice(&id);
                Some(reply)
            }
            _ => None,
        }
    });
    transport
}

fn run(transport: &ScriptedTransport, pins: u8) -> JobResult {
    let jobs = Arc::new(ChipJobs::default());
    let updates = JobUpdates::new(
        Arc::clone(&jobs),
        "1".into(),
        Channel::new(|_| Ok(())),
        Arc::new(JobTraces::default()).begin_chip_job("1", &"spiAutodetect", "8 pins"),
    );
    let mut handle = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
    let detect = Detect {
        model: ProgrammerModel::T48,
        pins,
        id_type: u8::from(pins == 16),
        paths: bundled_database(),
    };
    execute(&mut handle, &updates, &detect)
}

/// The command packets after opening the programmer.
fn commands(transport: &ScriptedTransport) -> Vec<Vec<u8>> {
    transport
        .sent_on(EP_CMD_OUT)
        .into_iter()
        .skip_while(|packet| packet[0] != AUTODETECT)
        .collect()
}

#[test]
fn an_8_pin_flash_is_found_in_the_catalog() {
    let transport = fake_t48(Some(W25Q64));
    let JobResult::SpiDetect(report) = run(&transport, 8) else {
        panic!("expected an autodetect report");
    };
    assert_eq!(report.jedec_id, 0xEF4017);
    assert!(report.responded);
    let names: Vec<&str> = report.matches.iter().map(|m| m.name.as_str()).collect();
    assert!(
        names.iter().any(|name| name.starts_with("W25Q64")),
        "{names:?}"
    );
    let sent = commands(&transport);
    // The package code 0 (8-pin) in byte 8, then the pin drivers reset,
    // and no chip transaction.
    assert_eq!(sent[0].len(), 10);
    assert_eq!(sent[0][8], 0);
    assert_eq!(
        sent.iter().map(|p| p[0]).collect::<Vec<_>>(),
        [AUTODETECT, RESET_PIN_DRIVERS]
    );
    assert!(transport.failures().is_empty());
}

#[test]
fn a_16_pin_request_sends_its_package_code() {
    let transport = fake_t48(Some(W25Q64));
    let JobResult::SpiDetect(report) = run(&transport, 16) else {
        panic!("expected an autodetect report");
    };
    assert_eq!(report.pins, 16);
    assert_eq!(commands(&transport)[0][8], 1);
}

#[test]
fn an_empty_socket_is_not_looked_up() {
    for id in [[0, 0, 0], [0xFF, 0xFF, 0xFF]] {
        let JobResult::SpiDetect(report) = run(&fake_t48(Some(id)), 8) else {
            panic!("expected an autodetect report");
        };
        assert!(!report.responded);
        assert!(report.matches.is_empty());
    }
}

#[test]
fn an_unknown_id_has_no_matches() {
    let JobResult::SpiDetect(report) = run(&fake_t48(Some([0x12, 0x34, 0x56])), 8) else {
        panic!("expected an autodetect report");
    };
    assert!(report.responded);
    assert!(report.matches.is_empty());
}

#[test]
fn a_lost_reply_needs_a_reconnect_after_resetting_the_drivers() {
    let transport = fake_t48(None);
    let result = run(&transport, 8);
    let JobResult::OperationError {
        requires_reconnect, ..
    } = result
    else {
        panic!("expected an operation error, got {result:?}");
    };
    assert!(requires_reconnect);
    assert_eq!(
        commands(&transport).last().map(|p| p[0]),
        Some(RESET_PIN_DRIVERS)
    );
}

#[test]
fn requests_need_a_known_package_a_confirmation_and_a_qualified_model() {
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    let request = |pins, confirmed| SpiDetectRequest { pins, confirmed };
    assert_eq!(admit(&request(8, true), t48), Ok(0));
    assert_eq!(admit(&request(16, true), t48), Ok(1));
    let message = |result: Result<u8, JobRejection>| match result {
        Err(JobRejection::InvalidRequest { message } | JobRejection::Unavailable { message }) => {
            message
        }
        other => panic!("expected a rejection, got {other:?}"),
    };
    assert_eq!(message(admit(&request(14, true), t48)), UNKNOWN_PACKAGE);
    assert_eq!(message(admit(&request(8, false), t48)), UNCONFIRMED);
    assert_eq!(
        message(admit(
            &request(8, true),
            ModelProfile::new(ProgrammerModel::Tl866iiPlus)
        )),
        UNQUALIFIED_MODEL
    );
}
