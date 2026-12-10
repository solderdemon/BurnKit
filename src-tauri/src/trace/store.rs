//! The trace of the job in progress and of the most recent finished job.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use minipro_core::{MiniproHandle, error::Result as ProgrammerResult};
use serde::Serialize;

use super::{
    format::{JobKind, Trace, TraceHeader, TraceJob},
    recorder::TraceRecorder,
};

/// Tauri state: keeps the trace of the most recent finished job.
#[derive(Default)]
pub struct JobTraces {
    last: Mutex<Option<Arc<Trace>>>,
    sram_tests: AtomicU64,
}

impl JobTraces {
    /// Start recording chip job `job_id`; `operation` is written in its
    /// wire form (`read`, `blankCheck`, ...).
    pub fn begin_chip_job(
        self: &Arc<Self>,
        job_id: &str,
        operation: &impl Serialize,
        chip: &str,
    ) -> JobTrace {
        self.begin(TraceJob {
            job_id: job_id.into(),
            kind: JobKind::Chip,
            operation: wire_name(operation),
            chip: chip.into(),
        })
    }

    /// Start recording an SRAM test of `part`. SRAM tests have no job
    /// history of their own, so their IDs come from here (`sram-1`, ...).
    /// The operation reads `sramTest(dataBus,addressBus,...)`.
    pub fn begin_sram_test(self: &Arc<Self>, tests: &[impl Serialize], part: &str) -> JobTrace {
        let number = self.sram_tests.fetch_add(1, Ordering::Relaxed) + 1;
        let tests: Vec<String> = tests.iter().map(wire_name).collect();
        self.begin(TraceJob {
            job_id: format!("sram-{number}"),
            kind: JobKind::SramTest,
            operation: format!("sramTest({})", tests.join(",")),
            chip: part.into(),
        })
    }

    /// Start recording programmer self-test `job_id`. It has no chip, so
    /// `chip` is empty and the operation reads `selfTest`.
    pub fn begin_self_test(self: &Arc<Self>, job_id: &str) -> JobTrace {
        self.begin(TraceJob {
            job_id: job_id.into(),
            kind: JobKind::SelfTest,
            operation: "selfTest".into(),
            chip: String::new(),
        })
    }

    fn begin(self: &Arc<Self>, job: TraceJob) -> JobTrace {
        JobTrace {
            store: Arc::clone(self),
            recorder: Arc::new(TraceRecorder::default()),
            job,
            finished: AtomicBool::new(false),
        }
    }

    /// The trace of the most recent finished job, if any.
    pub fn last(&self) -> Option<Arc<Trace>> {
        self.last
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn store(&self, trace: Trace) -> TraceHeader {
        let header = trace.header.clone();
        *self.last.lock().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(trace));
        header
    }
}

/// The serialized name of a unit enum variant such as `JobOperation::Read`.
fn wire_name(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// Records one job. The trace replaces the stored one when the job calls
/// [`finish`](Self::finish), or when this is dropped unfinished (a panic).
pub struct JobTrace {
    store: Arc<JobTraces>,
    recorder: Arc<TraceRecorder>,
    job: TraceJob,
    finished: AtomicBool,
}

impl JobTrace {
    /// Open the programmer with this trace observing every transfer.
    pub fn open(&self) -> ProgrammerResult<MiniproHandle> {
        let mut handle = MiniproHandle::open_observed(self.recorder.clone())?;
        // The T56 and T76 find each chip's algorithm through these paths.
        handle.db_paths = Some(crate::support::bundled_database());
        self.recorder.set_programmer(&handle.info, handle.usb.pid());
        Ok(handle)
    }

    /// Store the trace with the job's result. Returns its header, which
    /// the operation history records, unless the trace was already stored.
    pub fn finish(&self, outcome: &impl Serialize) -> Option<TraceHeader> {
        let outcome = serde_json::to_value(outcome).unwrap_or(serde_json::Value::Null);
        self.store_once(outcome)
    }

    fn store_once(&self, outcome: serde_json::Value) -> Option<TraceHeader> {
        (!self.finished.swap(true, Ordering::AcqRel))
            .then(|| self.store.store(self.recorder.trace(&self.job, outcome)))
    }
}

impl Drop for JobTrace {
    fn drop(&mut self) {
        let _ = self.store_once(serde_json::json!({ "kind": "interrupted" }));
    }
}
