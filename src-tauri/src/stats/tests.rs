use std::time::Duration;

use super::*;
use crate::{
    chip_jobs::logic::LogicReport,
    jobs::{JobOperation, JobResult},
};

fn success() -> JobResult {
    JobResult::Success {
        message: "done".into(),
    }
}

fn error(target_may_have_changed: bool) -> JobResult {
    JobResult::OperationError {
        message: "USB disconnected".into(),
        target_may_have_changed,
        requires_reconnect: true,
        check_placement: false,
    }
}

fn logic(passed: bool) -> JobResult {
    JobResult::LogicTest(LogicReport {
        passed,
        pin_count: 14,
        vector_count: 8,
        mismatch_count: u32::from(!passed),
        failing_vectors: Vec::new(),
        failing_pins: Vec::new(),
        checked_pins: Vec::new(),
    })
}

#[test]
fn programming_counts_only_when_the_chip_was_written() {
    let program = |result| chip_job(JobOperation::Program, &result);
    assert_eq!(
        program(success()),
        Some(Tally {
            kind: tally::Kind::Programmed,
            passed: true
        })
    );
    assert_eq!(program(error(true)).map(|tally| tally.passed), Some(false));
    let mismatch = JobResult::VerificationMismatch {
        address: Some(0x10),
        expected: Some(1),
        actual: Some(2),
    };
    assert_eq!(program(mismatch).map(|tally| tally.passed), Some(false));
    // Stopped before the write: nothing is said about the chip.
    assert_eq!(program(error(false)), None);
}

#[test]
fn reads_verifies_and_tests_have_their_own_counters() {
    let verify = chip_job(JobOperation::Verify, &success()).unwrap();
    assert_eq!(verify.kind, tally::Kind::Verified);
    assert_eq!(chip_job(JobOperation::Verify, &error(false)), None);
    assert_eq!(
        chip_job(JobOperation::LogicTest, &logic(false)),
        Some(Tally::test(false))
    );
    assert_eq!(chip_job(JobOperation::Erase, &success()), None);
    assert_eq!(chip_job(JobOperation::ReadId, &success()), None);
}

#[test]
fn every_job_adds_its_time_and_the_first_sets_the_start() {
    let mut stats = UsageStats::default();
    stats.record(None, Duration::from_millis(1500), 100);
    stats.record(Some(Tally::test(true)), Duration::from_millis(500), 200);
    stats.record(Some(Tally::test(false)), Duration::ZERO, 300);
    assert_eq!(stats.since, Some(100));
    assert_eq!(stats.jobs, 3);
    assert_eq!(stats.busy_millis, 2000);
    assert_eq!(
        stats.tested,
        Counts {
            passed: 1,
            failed: 1
        }
    );
}

#[test]
fn statistics_survive_a_restart_and_a_damaged_file_starts_over() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("nested").join("stats.json");
    let store = StatsStore::default();
    store.load(path.clone());
    store.record(
        chip_job(JobOperation::Program, &success()),
        Duration::from_secs(4),
    );

    let reopened = StatsStore::default();
    reopened.load(path.clone());
    let saved = reopened.snapshot();
    assert_eq!(saved.programmed.passed, 1);
    assert_eq!(saved.busy_millis, 4000);

    std::fs::write(&path, b"{not json").unwrap();
    let damaged = StatsStore::default();
    damaged.load(path);
    assert_eq!(damaged.snapshot(), UsageStats::default());
}

#[test]
fn files_from_older_versions_fill_missing_counters_with_zero() {
    let stats: UsageStats = serde_json::from_str(r#"{"jobs":2,"busyMillis":10}"#).unwrap();
    assert_eq!(stats.jobs, 2);
    assert_eq!(stats.read, Counts::default());
}
