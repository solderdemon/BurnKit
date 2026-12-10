use super::*;
use crate::{
    jobs::{ContactOutcome, ContactReport, JobResult},
    trace::TraceHeader,
};

fn header(operation: &str, started_unix_ms: u64) -> TraceHeader {
    serde_json::from_value(serde_json::json!({
        "format": "burnkit-usb-trace",
        "version": 1,
        "burnkitVersion": "0.1.0",
        "jobId": "1",
        "jobKind": "chip",
        "operation": operation,
        "chip": "SST39SF040",
        "programmer": { "model": "T48", "firmware": "00.1.39", "usbPid": "0x0a53" },
        "startedUnixMs": started_unix_ms,
        "durationUs": 409_522,
        "transfers": 0,
        "droppedTransfers": 0,
        "truncated": false,
        "outcome": null
    }))
    .unwrap()
}

#[test]
fn entries_come_from_the_trace_header() {
    let store = HistoryStore::default();
    store.record(
        Some(header("sramTest(dataBus,addressBus)", 5)),
        Summary::passed("data bus, address bus"),
    );
    store.record(None, Summary::passed("not recorded twice"));
    let entries = store.entries();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.operation, "sramTest");
    assert_eq!(entry.chip, "SST39SF040");
    assert_eq!(entry.programmer.as_deref(), Some("T48"));
    assert_eq!(entry.firmware.as_deref(), Some("00.1.39"));
    assert_eq!(entry.duration_ms, 409);
    assert_eq!(entry.outcome, Outcome::Passed);
}

#[test]
fn history_survives_a_restart_and_skips_damaged_lines() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.jsonl");
    let first = HistoryStore::default();
    first.load(path.clone());
    first.record(Some(header("read", 1)), Summary::passed("4 bytes"));
    first.record(
        Some(header("program", 2)),
        Summary::error("USB disconnected"),
    );
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"{not json\n").unwrap();

    let second = HistoryStore::default();
    second.load(path);
    let operations: Vec<_> = second
        .entries()
        .into_iter()
        .map(|entry| (entry.operation, entry.outcome))
        .collect();
    assert_eq!(
        operations,
        [
            ("read".to_string(), Outcome::Passed),
            ("program".to_string(), Outcome::Error)
        ]
    );
}

#[test]
fn the_file_is_trimmed_to_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.jsonl");
    let store = HistoryStore::default();
    store.load(path.clone());
    for started in 0..(LIMIT + LIMIT / 10 + 1) as u64 {
        store.record(Some(header("read", started)), Summary::passed(""));
    }
    let entries = store.entries();
    assert_eq!(entries.len(), LIMIT);
    assert_eq!(entries[0].started_unix_ms, (LIMIT / 10 + 1) as u64);

    let reloaded = HistoryStore::default();
    reloaded.load(path);
    assert_eq!(reloaded.entries(), entries);
}

#[test]
fn results_are_summarized_by_what_the_chip_did() {
    let contact = |outcome, bad_pins: Vec<u16>| {
        chip_job(&JobResult::PinContact(ContactReport {
            outcome,
            bad_pins,
            bad_socket_pins: Vec::new(),
            tested_pins: vec![1, 2, 3],
        }))
    };
    assert_eq!(
        contact(ContactOutcome::Contact, vec![]),
        Summary::passed("Contact on 3 pins")
    );
    assert_eq!(
        contact(ContactOutcome::NoContact, vec![3, 28]),
        Summary::failed("No contact on pins 3, 28")
    );
    assert_eq!(
        chip_job(&JobResult::ChipId {
            expected: 0xBFB7,
            observed: 0xBFB6,
            matches: false
        }),
        Summary::failed("ID 0xBFB6, expected 0xBFB7")
    );
    assert_eq!(
        chip_job(&JobResult::BlankCheck {
            blank_value: 0xFF,
            first_non_blank_address: Some(0x12A)
        }),
        Summary::failed("Not blank at 0x12A")
    );
    assert_eq!(
        chip_job(&JobResult::VerificationMismatch {
            address: Some(0x10),
            expected: Some(0xAA),
            actual: Some(0x55)
        }),
        Summary::failed("Mismatch at 0x10: expected AA, read 55")
    );
    assert_eq!(
        chip_job(&JobResult::OperationError {
            message: "USB disconnected".into(),
            target_may_have_changed: true,
            requires_reconnect: true,
            check_placement: false
        }),
        Summary::error("USB disconnected")
    );
}

#[test]
fn the_export_is_csv_oldest_first() {
    let store = HistoryStore::default();
    store.record(
        Some(header("read", 0)),
        Summary::passed("4 bytes, CRC-32 0"),
    );
    store.record(Some(header("verify", 1000)), Summary::failed("Mismatch"));
    assert_eq!(
        export::csv(&store.entries()),
        "started_utc,duration_ms,operation,chip,programmer,firmware,outcome,detail\r\n\
         1970-01-01T00:00:00Z,409,read,SST39SF040,T48,00.1.39,passed,\"4 bytes, CRC-32 0\"\r\n\
         1970-01-01T00:00:01Z,409,verify,SST39SF040,T48,00.1.39,failed,Mismatch\r\n"
    );
}
