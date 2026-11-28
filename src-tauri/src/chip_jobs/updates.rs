//! The job history and the progress a running job reports.

use std::{cell::Cell, collections::VecDeque, sync::Arc};

use tauri::ipc::Channel;

use super::ChipJobs;
use crate::{
    jobs::{JobPhase, JobProgress, JobStatus},
    trace::JobTrace,
};

const HISTORY_LIMIT: usize = 16;

#[derive(Default)]
pub(super) struct JobHistory {
    last_id: u64,
    pub statuses: VecDeque<(String, JobStatus)>,
}

impl JobHistory {
    pub fn start(&mut self) -> JobProgress {
        self.last_id += 1;
        let progress = JobProgress {
            job_id: self.last_id.to_string(),
            phase: JobPhase::Preflight,
            bytes_done: None,
            bytes_total: None,
            pass: None,
            pass_count: None,
        };
        self.statuses.push_back((
            progress.job_id.clone(),
            JobStatus::Running {
                progress: progress.clone(),
            },
        ));
        if self.statuses.len() > HISTORY_LIMIT {
            self.statuses.pop_front();
        }
        progress
    }
}

pub(super) struct JobUpdates {
    pub jobs: Arc<ChipJobs>,
    pub id: String,
    events: Channel<JobProgress>,
    pub trace: JobTrace,
    /// The current pass of a stable read and the pass count.
    pass: Cell<Option<(u8, u8)>>,
}

impl JobUpdates {
    pub fn new(
        jobs: Arc<ChipJobs>,
        id: String,
        events: Channel<JobProgress>,
        trace: JobTrace,
    ) -> Self {
        Self {
            jobs,
            id,
            events,
            trace,
            pass: Cell::new(None),
        }
    }

    /// Whether the user asked this job to stop.
    pub fn cancel_requested(&self) -> bool {
        self.jobs
            .cancel
            .lock()
            .is_ok_and(|cancel| cancel.as_deref() == Some(self.id.as_str()))
    }

    /// Tag the following progress reports with `(pass, count)`, or not.
    pub fn set_pass(&self, pass: Option<(u8, u8)>) {
        self.pass.set(pass);
    }

    pub fn progress(&self, phase: JobPhase, bytes: Option<(usize, usize)>) {
        let pass = self.pass.get();
        let progress = JobProgress {
            job_id: self.id.clone(),
            phase,
            bytes_done: bytes.map(|(done, _)| done as u64),
            bytes_total: bytes.map(|(_, total)| total as u64),
            pass: pass.map(|(pass, _)| pass),
            pass_count: pass.map(|(_, count)| count),
        };
        if let Ok(mut history) = self.jobs.history.lock()
            && let Some((id, status)) = history.statuses.back_mut()
            && *id == self.id
        {
            *status = JobStatus::Running {
                progress: progress.clone(),
            };
        }
        let _ = self.events.send(progress);
    }

    pub fn byte_progress(&self, phase: JobPhase, total: usize) -> impl FnMut(usize, usize) + '_ {
        self.progress(phase.clone(), Some((0, total)));
        let mut last_percent = 0;
        move |done, total| {
            let percent = done * 100 / total.max(1);
            if percent > last_percent {
                last_percent = percent;
                self.progress(phase.clone(), Some((done, total)));
            }
        }
    }
}
