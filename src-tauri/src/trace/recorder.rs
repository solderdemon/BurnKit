//! Turns observed USB transfers into trace records.

use std::{
    sync::{Mutex, MutexGuard},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use minipro_core::{
    device::ProgrammerInfo,
    usb::{Transfer, TransferKind, UsbObserver},
};

use super::{
    format::{
        Direction, FORMAT_NAME, FORMAT_VERSION, ProgrammerSummary, Trace, TraceHeader, TraceJob,
        TransferRecord,
    },
    hex::{Crc32, Endpoint, Hex},
    redact::{CMD_GET_INFO, redact_system_info},
};

/// Transfers kept per trace. Later ones are counted, not stored, which
/// bounds a trace of even the largest job to about 20 MB in memory.
pub const MAX_TRANSFERS: usize = 100_000;
/// Command-endpoint transfers up to this length are recorded in full;
/// longer ones (FPGA bitstream uploads) are digested like payloads.
pub const FULL_DATA_LIMIT: usize = 4096;
/// Payload bytes kept at the start of a digested transfer.
pub const PREFIX_LEN: usize = 16;

const CMD_EP_OUT: u8 = 0x01;
const CMD_EP_IN: u8 = 0x81;

#[derive(Default)]
struct State {
    transfers: Vec<TransferRecord>,
    seen: u64,
    dropped: u64,
    /// First byte of the latest command packet, to recognise its reply.
    last_command: Option<u8>,
    programmer: Option<ProgrammerSummary>,
}

/// A [`UsbObserver`] that records one job's transfers.
pub struct TraceRecorder {
    started: Instant,
    started_unix_ms: u64,
    limit: usize,
    state: Mutex<State>,
}

impl Default for TraceRecorder {
    fn default() -> Self {
        Self::with_limit(MAX_TRANSFERS)
    }
}

impl TraceRecorder {
    pub fn with_limit(limit: usize) -> Self {
        let started_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0);
        Self {
            started: Instant::now(),
            started_unix_ms,
            limit,
            state: Mutex::default(),
        }
    }

    /// Note the programmer the job opened. The serial number and device
    /// code in `info` are not kept.
    pub fn set_programmer(&self, info: &ProgrammerInfo, usb_pid: u16) {
        self.lock().programmer = Some(ProgrammerSummary {
            model: info.model.to_string(),
            firmware: info.firmware_str.clone(),
            usb_pid: format!("{usb_pid:#06x}"),
        });
    }

    /// The trace so far, with the job's `outcome` in the header.
    pub fn trace(&self, job: &TraceJob, outcome: serde_json::Value) -> Trace {
        let state = self.lock();
        Trace {
            header: TraceHeader {
                format: FORMAT_NAME.into(),
                version: FORMAT_VERSION,
                burnkit_version: env!("CARGO_PKG_VERSION").into(),
                job_id: job.job_id.clone(),
                job_kind: job.kind,
                operation: job.operation.clone(),
                chip: job.chip.clone(),
                programmer: state.programmer.clone(),
                started_unix_ms: self.started_unix_ms,
                duration_us: self.elapsed_us(),
                transfers: state.transfers.len() as u64,
                dropped_transfers: state.dropped,
                truncated: state.dropped > 0,
                outcome,
            },
            transfers: state.transfers.clone(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn elapsed_us(&self) -> u64 {
        self.started.elapsed().as_micros() as u64
    }
}

impl UsbObserver for TraceRecorder {
    fn transfer(&self, transfer: &Transfer<'_>) {
        let t_us = self.elapsed_us();
        let mut state = self.lock();
        let seq = state.seen;
        state.seen += 1;
        let (dir, requested, probe) = match transfer.kind {
            TransferKind::Out => (Direction::Out, None, false),
            TransferKind::In { requested } => (Direction::In, Some(requested), false),
            TransferKind::Probe { requested } => (Direction::In, Some(requested), true),
        };
        let endpoint = transfer.endpoint;
        let is_command = endpoint == CMD_EP_OUT || endpoint == CMD_EP_IN;
        let is_info_reply = endpoint == CMD_EP_IN
            && !probe
            && !transfer.data.is_empty()
            && state.last_command == Some(CMD_GET_INFO);
        if endpoint == CMD_EP_OUT {
            state.last_command = transfer.data.first().copied();
        } else if is_info_reply {
            state.last_command = None;
        }
        if state.transfers.len() >= self.limit {
            state.dropped += 1;
            return;
        }

        let mut record = TransferRecord {
            seq,
            t_us,
            dir,
            ep: Endpoint(endpoint),
            requested,
            probe,
            len: transfer.data.len(),
            data: None,
            crc32: None,
            prefix: None,
            redacted: false,
            error: transfer.error.map(ToString::to_string),
        };
        if is_command && transfer.data.len() <= FULL_DATA_LIMIT {
            let mut data = transfer.data.to_vec();
            record.redacted = is_info_reply && redact_system_info(&mut data);
            record.data = Some(Hex(data));
        } else {
            record.crc32 = Some(Crc32::of(transfer.data));
            let prefix = &transfer.data[..transfer.data.len().min(PREFIX_LEN)];
            record.prefix = Some(Hex(prefix.to_vec()));
        }
        state.transfers.push(record);
    }
}
