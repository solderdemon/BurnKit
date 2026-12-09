//! Which counter a finished job adds to, and whether it passed.

use crate::jobs::{JobOperation, JobResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Programmed,
    Verified,
    Read,
    Tested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub kind: Kind,
    pub passed: bool,
}

impl Tally {
    pub fn test(passed: bool) -> Self {
        Self {
            kind: Kind::Tested,
            passed,
        }
    }
}

/// The counter of a chip job. A job stopped before it changed or measured
/// the chip (a missing contact, a wrong ID, a lost connection) counts only
/// as time: it says nothing about the chip.
pub fn chip_job(operation: JobOperation, result: &JobResult) -> Option<Tally> {
    let (kind, passed) = match (operation, result) {
        (JobOperation::Program, JobResult::Success { .. }) => (Kind::Programmed, true),
        (JobOperation::Program, JobResult::VerificationMismatch { .. }) => {
            (Kind::Programmed, false)
        }
        (
            JobOperation::Program,
            JobResult::OperationError {
                target_may_have_changed: true,
                ..
            },
        ) => (Kind::Programmed, false),
        (JobOperation::Verify, JobResult::Success { .. }) => (Kind::Verified, true),
        (JobOperation::Verify, JobResult::VerificationMismatch { .. }) => (Kind::Verified, false),
        (JobOperation::Read, JobResult::ReadComplete { .. }) => (Kind::Read, true),
        (JobOperation::Read, JobResult::UnstableRead(_)) => (Kind::Read, false),
        (JobOperation::LogicTest, JobResult::LogicTest(report)) => (Kind::Tested, report.passed),
        _ => return None,
    };
    Some(Tally { kind, passed })
}
