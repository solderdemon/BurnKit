//! What a finished job reported, as a history outcome and a short line.

use crate::jobs::{ContactOutcome, JobResult};

use super::Outcome;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub outcome: Outcome,
    pub detail: String,
}

impl Summary {
    pub fn passed(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Passed, detail)
    }

    pub fn failed(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Failed, detail)
    }

    pub fn error(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Error, detail)
    }

    fn new(outcome: Outcome, detail: impl Into<String>) -> Self {
        Self {
            outcome,
            detail: detail.into(),
        }
    }
}

fn pins(pins: &[u16]) -> String {
    pins.iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

/// The summary of a chip job, auto-find, SPI autodetect, or self-test.
pub fn chip_job(result: &JobResult) -> Summary {
    match result {
        JobResult::ReadComplete { buffer } => Summary::passed(format!(
            "{} bytes, CRC-32 {}",
            buffer.size(),
            buffer.crc32()
        )),
        JobResult::ChipId {
            expected,
            observed,
            matches,
        } => {
            if *matches {
                Summary::passed(format!("ID 0x{observed:X}"))
            } else {
                Summary::failed(format!("ID 0x{observed:X}, expected 0x{expected:X}"))
            }
        }
        JobResult::BlankCheck {
            first_non_blank_address,
            ..
        } => match first_non_blank_address {
            None => Summary::passed("Blank"),
            Some(address) => Summary::failed(format!("Not blank at 0x{address:X}")),
        },
        JobResult::PinContact(report) => match report.outcome {
            ContactOutcome::Contact => {
                Summary::passed(format!("Contact on {} pins", report.tested_pins.len()))
            }
            ContactOutcome::NoContact => {
                Summary::failed(format!("No contact on pins {}", pins(&report.bad_pins)))
            }
            ContactOutcome::EmptySocket => Summary::failed("No pin makes contact"),
            ContactOutcome::NotAvailable => Summary::error("Contact check not available"),
        },
        JobResult::Success { message } => Summary::passed(message.clone()),
        JobResult::UnstableRead(report) => Summary::failed(format!(
            "{} bytes differ across {} passes",
            report.differing_bytes, report.passes
        )),
        JobResult::LogicTest(report) => {
            if report.passed {
                Summary::passed(format!("{} vectors", report.vector_count))
            } else {
                Summary::failed(format!(
                    "{} of {} vectors failed, pins {}",
                    report.failing_vectors.len(),
                    report.vector_count,
                    pins(&report.failing_pins)
                ))
            }
        }
        JobResult::LogicAutoFind(report) => {
            let stopped = if report.cancelled { ", stopped" } else { "" };
            if report.matches.is_empty() {
                Summary::failed(format!(
                    "No match, {} of {} tested{stopped}",
                    report.tested, report.candidates
                ))
            } else {
                Summary::passed(format!(
                    "{}{stopped}",
                    names(report.matches.iter().map(|part| part.name.as_str()))
                ))
            }
        }
        JobResult::SpiDetect(report) => {
            let id = format!("JEDEC ID {:06X}", report.jedec_id);
            if !report.responded {
                Summary::failed(format!("{id}, no response"))
            } else if report.matches.is_empty() {
                Summary::passed(format!("{id}, not in the catalog"))
            } else {
                Summary::passed(format!(
                    "{id}: {}",
                    names(report.matches.iter().map(|part| part.name.as_str()))
                ))
            }
        }
        JobResult::SelfTest(report) => {
            if report.passed {
                Summary::passed("Passed")
            } else if !report.completed {
                Summary::error(format!("Stopped, {} errors", report.error_count))
            } else {
                Summary::failed(format!("{} errors", report.error_count))
            }
        }
        JobResult::Configuration(report) => {
            if report.unset.is_empty() {
                let words = if report.written.is_empty() {
                    names(report.values.iter().map(|value| value.name.as_str()))
                } else {
                    names(report.written.iter().map(String::as_str))
                };
                Summary::passed(words)
            } else {
                Summary::failed(format!(
                    "Did not take: {}",
                    names(report.unset.iter().map(|word| word.name.as_str()))
                ))
            }
        }
        JobResult::VerificationMismatch {
            address,
            expected,
            actual,
        } => {
            let mut detail = "Mismatch".to_string();
            if let Some(address) = address {
                detail += &format!(" at 0x{address:X}");
            }
            if let (Some(expected), Some(actual)) = (expected, actual) {
                detail += &format!(": expected {expected:02X}, read {actual:02X}");
            }
            Summary::failed(detail)
        }
        JobResult::OperationError { message, .. } => Summary::error(message.clone()),
    }
}
