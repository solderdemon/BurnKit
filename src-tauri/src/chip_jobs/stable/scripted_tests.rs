//! Stable reads of an SST39SF040 on a scripted T48, through the whole job
//! path: pin check, chip ID, the passes, cleanup, and publishing.
//!
//! The scripted replies follow the protocol code, not hardware captures.

use std::sync::{Arc, Mutex};

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    operations,
    scripted_usb::{EP_CMD_IN, EP_DATA2_IN, ScriptedTransport},
    usb::TL866II_PID,
};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::jobs::MemoryRegion;
use crate::{
    buffers::{BufferMetadata, BufferStore, compare::Run},
    chip_jobs::{ChipJobs, ChipTarget, execute, updates::JobUpdates},
    jobs::{JobOperation, JobPhase, JobProgress, JobResult, UnstableReport},
    programmer::HardwareLock,
    support,
    trace::JobTraces,
};

const CHIP: &str = "SST39SF040";

fn chip() -> Device {
    support::find(CHIP, ProgrammerModel::T48).unwrap()
}

/// The chip's byte at `address` on a good read.
fn byte(address: usize) -> u8 {
    (address % 251) as u8
}

/// A T48 on firmware 00.1.39, in the layout `get_system_info` parses.
fn t48_system_info() -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[4] = 39;
    reply[5] = 1;
    reply[6] = 7;
    reply
}

/// A fake T48 holding the chip. `payload(pass, address)` gives the byte a
/// pass reads at `address`, or `None` to fail the transfer there.
fn fake_t48(
    chip: &Device,
    payload: impl Fn(usize, usize) -> Option<u8> + Send + 'static,
) -> ScriptedTransport {
    let transport = ScriptedTransport::new();
    transport.queue(EP_CMD_IN, t48_system_info());
    // Overcurrent status after begin_transaction: no error, no OVC.
    transport.queue(EP_CMD_IN, vec![0u8; 32]);
    if operations::pin_check_gate_applies(ProgrammerModel::T48, false, chip) {
        // T48 pin detect: every ZIF pin has contact.
        let mut pins = vec![0u8; 16];
        pins[0] = 0x3E;
        pins[8..13].fill(0xFF);
        transport.queue(EP_CMD_IN, pins);
    }
    let id_len = chip.chip_id_bytes_count as usize;
    let mut id_reply = vec![0u8; 32];
    id_reply[0] = 1;
    id_reply[2..2 + id_len].copy_from_slice(&chip.chip_id.to_be_bytes()[4 - id_len..]);
    transport.queue(EP_CMD_IN, id_reply);
    let size = chip.code_memory_bytes();
    let mut served = 0usize;
    transport.respond_with(move |request, _| {
        if request.endpoint != EP_DATA2_IN {
            return None;
        }
        let reply = (served..served + request.len)
            .map(|offset| payload(offset / size + 1, offset % size))
            .collect::<Option<Vec<u8>>>()?;
        served += request.len;
        Some(reply)
    });
    transport
}

struct Outcome {
    result: JobResult,
    progress: Vec<JobProgress>,
    transport: ScriptedTransport,
}

/// Runs a Read job, with `passes` for a stable read, against `transport`.
fn run_read(transport: ScriptedTransport, passes: Option<u8>, buffers: &BufferStore) -> Outcome {
    let progress = Arc::new(Mutex::new(Vec::new()));
    let events = Channel::<JobProgress>::new({
        let progress = Arc::clone(&progress);
        move |body| {
            if let InvokeResponseBody::Json(json) = body {
                progress
                    .lock()
                    .unwrap()
                    .push(serde_json::from_str(&json).unwrap());
            }
            Ok(())
        }
    });
    let traces = Arc::new(JobTraces::default());
    let updates = JobUpdates::new(
        Arc::new(ChipJobs::default()),
        "1".into(),
        events,
        traces.begin_chip_job("1", &JobOperation::Read, CHIP),
    );
    let target = ChipTarget {
        chip: Arc::new(chip()),
        paths: support::bundled_database(),
        image: None,
        operation: JobOperation::Read,
        region: crate::jobs::MemoryRegion::Code,
        passes,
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
        buffers,
        &mut changed,
    );
    assert!(!changed, "a read never changes the chip");
    let progress = progress.lock().unwrap().clone();
    Outcome {
        result,
        progress,
        transport,
    }
}

/// A store holding a complete earlier dump of `0xAA` bytes.
fn store_with_earlier_dump() -> (BufferStore, BufferMetadata) {
    let buffers = BufferStore::default();
    let earlier = buffers
        .publish_dump(
            &chip(),
            MemoryRegion::Code,
            vec![0xAA; chip().code_memory_bytes()],
            None,
        )
        .unwrap();
    (buffers, earlier)
}

fn dump_bytes(buffers: &BufferStore, dump: &BufferMetadata) -> Arc<[u8]> {
    buffers
        .capture_for_job(dump.reference(), &chip(), MemoryRegion::Code)
        .expect("the dump is still current")
}

fn passes_seen(progress: &[JobProgress]) -> Vec<(u8, u8)> {
    let mut passes: Vec<_> = progress
        .iter()
        .filter_map(|update| Some((update.pass?, update.pass_count?)))
        .collect();
    passes.dedup();
    passes
}

#[test]
fn identical_passes_publish_a_stable_dump() {
    let (buffers, _) = store_with_earlier_dump();
    let outcome = run_read(fake_t48(&chip(), |_, a| Some(byte(a))), Some(3), &buffers);
    let JobResult::ReadComplete { buffer } = &outcome.result else {
        panic!("expected a complete read, got {:?}", outcome.result);
    };
    assert_eq!(buffer.stable_passes(), Some(3));
    let bytes = dump_bytes(&buffers, buffer);
    assert!(bytes.iter().enumerate().all(|(a, &b)| b == byte(a)));
    assert_eq!(passes_seen(&outcome.progress), [(1, 3), (2, 3), (3, 3)]);
    assert!(outcome.transport.failures().is_empty());
    assert_eq!(outcome.transport.pending(), 0);
}

#[test]
fn a_plain_read_is_not_marked_stable() {
    let buffers = BufferStore::default();
    let outcome = run_read(fake_t48(&chip(), |_, a| Some(byte(a))), None, &buffers);
    let JobResult::ReadComplete { buffer } = &outcome.result else {
        panic!("expected a complete read, got {:?}", outcome.result);
    };
    assert_eq!(buffer.stable_passes(), None);
    assert!(passes_seen(&outcome.progress).is_empty());
}

#[test]
fn differing_passes_report_where_and_keep_the_earlier_dump() {
    let (buffers, earlier) = store_with_earlier_dump();
    let last = chip().code_memory_bytes() - 1;
    let flipped = [0x10, 0x11, 0x400, last];
    let outcome = run_read(
        fake_t48(&chip(), move |pass, a| {
            Some(if pass == 2 && flipped.contains(&a) {
                !byte(a)
            } else {
                byte(a)
            })
        }),
        Some(3),
        &buffers,
    );
    assert_eq!(
        outcome.result,
        JobResult::UnstableRead(UnstableReport {
            passes: 3,
            differing_passes: vec![2],
            differing_bytes: 4,
            run_count: 3,
            runs: vec![
                Run::new(0x10, 0x12),
                Run::new(0x400, 0x401),
                Run::new(last, last + 1),
            ],
            last_address: Some(last as u64),
        })
    );
    assert!(dump_bytes(&buffers, &earlier).iter().all(|&b| b == 0xAA));
    assert_eq!(passes_seen(&outcome.progress), [(1, 3), (2, 3), (3, 3)]);
    assert!(outcome.transport.failures().is_empty());
}

#[test]
fn a_transfer_failure_in_the_second_pass_is_an_interruption() {
    let (buffers, earlier) = store_with_earlier_dump();
    let half = chip().code_memory_bytes() / 2;
    let outcome = run_read(
        fake_t48(&chip(), move |pass, a| {
            (pass == 1 || a < half).then(|| byte(a))
        }),
        Some(2),
        &buffers,
    );
    assert!(
        matches!(
            outcome.result,
            JobResult::OperationError {
                target_may_have_changed: false,
                ..
            }
        ),
        "{:?}",
        outcome.result
    );
    assert!(dump_bytes(&buffers, &earlier).iter().all(|&b| b == 0xAA));
    assert_eq!(passes_seen(&outcome.progress), [(1, 2), (2, 2)]);
    let last = outcome
        .progress
        .iter()
        .rfind(|update| update.phase == JobPhase::Transfer)
        .unwrap();
    assert!(last.bytes_done < last.bytes_total, "{last:?}");
    assert_eq!(outcome.transport.failures().len(), 1);
}
