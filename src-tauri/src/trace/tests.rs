//! Record, save, parse, and replay a scripted SST39SF040 read on a T48.

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    error::Result as ProgrammerResult,
    operations,
    scripted_usb::{EP_CMD_IN, EP_CMD_OUT, EP_DATA2_IN, ScriptedTransport},
    usb::{TL866II_PID, UsbDevice},
};

use super::{
    format::{Direction, JobKind, Trace, TraceJob},
    hex::encode,
    recorder::{PREFIX_LEN, TraceRecorder},
    replay::{PayloadSource, Replay, ReplayError},
};
use crate::support;

const SERIAL: &[u8] = b"TEST-SERIAL1";
const DEVICE_CODE: &[u8] = b"SCRIPTED";

/// A T48 on firmware 00.1.39, in the layout `get_system_info` parses.
fn t48_system_info() -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[4] = 39;
    reply[5] = 1;
    reply[6] = 7;
    reply[24..32].copy_from_slice(DEVICE_CODE);
    reply[32..44].copy_from_slice(SERIAL);
    reply
}

fn chip() -> Device {
    support::find("SST39SF040", ProgrammerModel::T48).unwrap()
}

/// A fake T48 holding a chip whose byte at address `a` is `a % 251`.
fn fake_t48(chip: &Device) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.queue(EP_CMD_IN, t48_system_info());
    // Overcurrent status: no error, no OVC.
    transport.queue(EP_CMD_IN, vec![0u8; 32]);
    let id_len = chip.chip_id_bytes_count as usize;
    let mut id_reply = vec![0u8; 32];
    id_reply[0] = 1;
    id_reply[2..2 + id_len].copy_from_slice(&chip.chip_id.to_be_bytes()[4 - id_len..]);
    transport.queue(EP_CMD_IN, id_reply);
    transport.respond_with(|request, sent| {
        if request.endpoint != EP_DATA2_IN {
            return None;
        }
        let command = &sent.iter().rev().find(|p| p.endpoint == EP_CMD_OUT)?.data;
        let address = u32::from_le_bytes(command[4..8].try_into().unwrap()) as usize;
        Some(
            (0..request.len)
                .map(|i| ((address + i) % 251) as u8)
                .collect(),
        )
    });
    transport
}

/// The job under test: what a BurnKit Read does once the chip is known.
fn read_job(handle: &mut MiniproHandle, chip: &Device) -> ProgrammerResult<Vec<u8>> {
    handle.begin_transaction(Arc::new(chip.clone()))?;
    operations::check_chip_id(handle)?;
    let image = operations::read_chip_buffer(handle, 0, None)?;
    handle.end_transaction()?;
    Ok(image)
}

fn job() -> TraceJob {
    TraceJob {
        job_id: "1".into(),
        kind: JobKind::Chip,
        operation: "read".into(),
        chip: "SST39SF040".into(),
    }
}

fn record_read(recorder: TraceRecorder) -> (Trace, Vec<u8>) {
    let chip = chip();
    let recorder = Arc::new(recorder);
    let mut usb = UsbDevice::from_transport(fake_t48(&chip).boxed(), TL866II_PID);
    usb.set_observer(Some(recorder.clone()));
    let mut handle = MiniproHandle::open_with_device(usb).unwrap();
    recorder.set_programmer(&handle.info, handle.usb.pid());
    let image = read_job(&mut handle, &chip).unwrap();
    let trace = recorder.trace(&job(), serde_json::json!({ "kind": "readComplete" }));
    (trace, image)
}

fn replay_read(trace: &Trace, payload: PayloadSource) -> (Result<Vec<u8>, String>, Replay) {
    let replay = Replay::new(trace, payload);
    let result = MiniproHandle::open_with_transport(replay.transport().boxed(), TL866II_PID)
        .and_then(|mut handle| read_job(&mut handle, &chip()))
        .map_err(|error| error.to_string());
    (result, replay)
}

#[test]
fn recorded_read_round_trips_through_text_and_replays() {
    let (trace, image) = record_read(TraceRecorder::default());
    assert_eq!(image.len(), 512 * 1024);

    let header = &trace.header;
    assert_eq!(header.job_kind, JobKind::Chip);
    let programmer = header.programmer.as_ref().unwrap();
    assert_eq!(programmer.model, "T48");
    assert_eq!(programmer.firmware, "00.1.39");
    assert_eq!(programmer.usb_pid, "0x0a53");
    assert!(!header.truncated);

    // The system-info reply keeps model and firmware but loses its identity.
    let info = &trace.transfers[1];
    assert_eq!(
        (info.dir, info.ep.0, info.redacted),
        (Direction::In, EP_CMD_IN, true)
    );
    let info_bytes = &info.data.as_ref().unwrap().0;
    assert_eq!(info_bytes[4..7], [39, 1, 7]);
    assert!(info_bytes[24..56].iter().all(|&b| b == 0));

    // Payload reads are digests; no chip image reaches the text.
    let payloads: Vec<_> = trace
        .transfers
        .iter()
        .filter(|t| t.ep.0 == EP_DATA2_IN)
        .collect();
    assert!(!payloads.is_empty());
    assert!(payloads.iter().all(|t| t.data.is_none()
        && t.crc32.is_some()
        && t.prefix.as_ref().unwrap().0.len() == PREFIX_LEN));
    let text = trace.to_jsonl();
    assert!(text.len() < image.len() / 4, "{} bytes", text.len());
    for secret in [SERIAL, DEVICE_CODE] {
        assert!(!text.contains(&encode(secret)));
        assert!(!text.contains(std::str::from_utf8(secret).unwrap()));
    }
    assert!(!text.contains(&encode(&image[..64])));

    let parsed = Trace::from_jsonl(&text).unwrap();
    assert_eq!(parsed, trace);

    // Replaying with the dumped image as the payload stream reproduces it.
    let (result, replay) = replay_read(&parsed, PayloadSource::Stream(image.clone()));
    assert_eq!(result.unwrap(), image);
    replay.finish().unwrap();

    // A read's commands do not depend on its data, so a fill also replays.
    let (result, replay) = replay_read(&parsed, PayloadSource::Fill(0xFF));
    assert_eq!(result.unwrap().len(), image.len());
    replay.finish().unwrap();
}

#[test]
fn replay_reports_the_first_altered_command() {
    let (mut trace, _) = record_read(TraceRecorder::default());
    // Outgoing transfers: GET_INFO, BEGIN_TRANS, REQUEST_STATUS, READ_CHIP_ID,
    // then one READ_CODE per block. Alter the address of the third block read.
    let outgoing: Vec<usize> = (0..trace.transfers.len())
        .filter(|&i| trace.transfers[i].dir == Direction::Out)
        .collect();
    let altered_index = 6;
    let record = &mut trace.transfers[outgoing[altered_index]];
    let original = encode(&record.data.as_ref().unwrap().0);
    record.data.as_mut().unwrap().0[5] ^= 0x01;
    let altered = encode(&record.data.as_ref().unwrap().0);
    let trace = Trace::from_jsonl(&trace.to_jsonl()).unwrap();

    let (result, replay) = replay_read(&trace, PayloadSource::Fill(0xFF));
    assert!(result.is_err(), "the read after a divergence must fail");
    assert_eq!(
        replay.finish(),
        Err(ReplayError::Divergence {
            index: altered_index,
            expected: format!("EP 0x01 {altered}"),
            actual: format!("EP 0x01 {original}"),
        })
    );
}

#[test]
fn replay_rejects_a_companion_stream_that_does_not_match() {
    let (trace, mut image) = record_read(TraceRecorder::default());
    image[100] ^= 0xFF;
    let (result, replay) = replay_read(&trace, PayloadSource::Stream(image));
    assert!(result.is_err());
    assert!(matches!(replay.finish(), Err(ReplayError::Payload(_))));
}

#[test]
fn recording_stops_at_the_limit_and_marks_truncation() {
    let (trace, _) = record_read(TraceRecorder::with_limit(10));
    assert_eq!(trace.transfers.len(), 10);
    assert_eq!(trace.header.transfers, 10);
    assert!(trace.header.truncated);
    assert!(trace.header.dropped_transfers > 0);
    let text = trace.to_jsonl();
    assert_eq!(text.lines().count(), 11);
    assert_eq!(Trace::from_jsonl(&text).unwrap(), trace);
}

#[test]
fn malformed_traces_are_rejected() {
    let (trace, _) = record_read(TraceRecorder::with_limit(3));
    let text = trace.to_jsonl();
    let mut lines: Vec<&str> = text.lines().collect();
    assert!(Trace::from_jsonl(&lines[1..].join("\n")).is_err());
    lines.pop();
    assert!(Trace::from_jsonl(&lines.join("\n")).is_err());
    let other = text.replace("\"version\":1", "\"version\":2");
    assert!(Trace::from_jsonl(&other).is_err());
}
