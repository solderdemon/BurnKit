mod bus;
mod firmware;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use minipro_core::{
    MiniproHandle,
    device::{Device, ProgrammerModel},
    error::Result as ProgrammerResult,
    operations,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};

use crate::{
    history::{HistoryStore, Summary},
    model_profile::ModelProfile,
    programmer::HardwareLock,
    stats::{StatsStore, Tally},
    support::{self, SupportTier},
    trace::{JobTrace, JobTraces},
    transaction::{self, TransactionError},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SramProfile {
    part: String,
    profile: String,
    pins: u8,
    bytes: usize,
    cell_test_firmware: Option<String>,
}

fn sram_profiles() -> Result<Vec<SramProfile>, String> {
    serde_json::from_str(include_str!(
        "../../src/features/diagnostics/sramProfiles.json"
    ))
    .map_err(|error| format!("Could not load the SRAM test profiles: {error}"))
}

/// Resolves an SRAM test profile for a model whose support tiers enable it.
fn resolve_profile(profile: &SramProfile, model: ProgrammerModel) -> Result<Device, String> {
    let expected = support::sram_test_model(&profile.profile).unwrap_or(ProgrammerModel::T48);
    let unsupported = || format!("Expected a {expected}; found {model}.");
    let chip = support::find(&profile.profile, model).map_err(|_| unsupported())?;
    if support::sram_test_support(model, &chip).tier() == SupportTier::Unavailable {
        return Err(unsupported());
    }
    if !chip.is_volatile_sram()
        || chip.word_size() != 1
        || chip.code_memory_bytes() != profile.bytes
        || chip.package_details.pin_count != profile.pins
        || chip.package_details.adapter != 0
        || ModelProfile::new(model).pin_check_gate_applies(&chip)
    {
        return Err(format!(
            "Unexpected settings for the {} SRAM profile.",
            profile.profile
        ));
    }
    Ok(chip)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    done: usize,
    total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mismatch {
    address: u32,
    expected: u8,
    actual: u8,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SramTest {
    DataBus,
    AddressBus,
    MemoryCells,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum TestFailure {
    MemoryCell {
        address: u32,
    },
    Mismatch {
        pattern: Option<String>,
        mismatch: Mismatch,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TestResult {
    test: SramTest,
    failures: Vec<TestFailure>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SramReport {
    firmware: String,
    tests: Vec<TestResult>,
}

impl SramReport {
    fn passed(&self) -> bool {
        self.tests.iter().all(|test| test.failures.is_empty())
    }

    /// The history line: the tests that ran, or those that failed.
    fn summary(&self) -> Summary {
        let names = |failed: bool| {
            self.tests
                .iter()
                .filter(|test| !failed || !test.failures.is_empty())
                .map(|test| test.test.name())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if self.passed() {
            Summary::passed(names(false))
        } else {
            Summary::failed(format!("Failed: {}", names(true)))
        }
    }
}

impl SramTest {
    fn name(self) -> &'static str {
        match self {
            Self::DataBus => "data bus",
            Self::AddressBus => "address bus",
            Self::MemoryCells => "memory cells",
        }
    }
}

fn run_selected_tests(
    handle: &mut MiniproHandle,
    tests: &[SramTest],
    use_firmware_cell_test: bool,
    on_progress: &Channel<Progress>,
) -> ProgrammerResult<Vec<TestResult>> {
    let mut results = Vec::with_capacity(tests.len());
    let total = tests.len() * 100;
    for (index, &test) in tests.iter().enumerate() {
        let failures = match test {
            SramTest::DataBus => bus::test_data_bus(handle)?
                .into_iter()
                .map(bus_failure)
                .collect(),
            SramTest::AddressBus => bus::test_address_bus(handle)?
                .into_iter()
                .map(bus_failure)
                .collect(),
            SramTest::MemoryCells if use_firmware_cell_test => {
                let _ = on_progress.send(Progress { done: 0, total: 0 });
                firmware::test_memory_cells(handle)?
                    .into_iter()
                    .map(|address| TestFailure::MemoryCell { address })
                    .collect()
            }
            SramTest::MemoryCells => {
                let mut last_percent = 0;
                let report = operations::sram_test(
                    handle,
                    Some(&mut |done, bytes| {
                        let percent = done.saturating_mul(100) / bytes.max(1);
                        if percent > last_percent {
                            last_percent = percent;
                            let _ = on_progress.send(Progress {
                                done: index * 100 + percent,
                                total,
                            });
                        }
                    }),
                )?;
                report
                    .patterns
                    .into_iter()
                    .filter_map(|pattern| {
                        pattern
                            .mismatch
                            .map(|(address, expected, actual)| TestFailure::Mismatch {
                                pattern: Some(pattern.name),
                                mismatch: Mismatch {
                                    address,
                                    expected,
                                    actual,
                                },
                            })
                    })
                    .collect()
            }
        };
        results.push(TestResult { test, failures });
        let _ = on_progress.send(Progress {
            done: (index + 1) * 100,
            total,
        });
    }
    Ok(results)
}

fn bus_failure(mismatch: Mismatch) -> TestFailure {
    TestFailure::Mismatch {
        pattern: None,
        mismatch,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SramError {
    message: String,
    requires_reconnect: bool,
}

impl From<String> for SramError {
    fn from(message: String) -> Self {
        Self {
            message,
            requires_reconnect: false,
        }
    }
}

#[tauri::command]
pub async fn test_sram(
    part: String,
    tests: Vec<SramTest>,
    on_progress: Channel<Progress>,
    lock: State<'_, HardwareLock>,
    traces: State<'_, Arc<JobTraces>>,
    stats: State<'_, Arc<StatsStore>>,
    history: State<'_, Arc<HistoryStore>>,
) -> Result<SramReport, SramError> {
    let tests: Vec<_> = [
        SramTest::DataBus,
        SramTest::AddressBus,
        SramTest::MemoryCells,
    ]
    .into_iter()
    .filter(|test| tests.contains(test))
    .collect();
    if tests.is_empty() {
        return Err("Select at least one SRAM test.".to_owned().into());
    }
    let reservation = lock.reserve().map_err(|reason| reason.to_string())?;
    let invalid = lock.invalid.clone();
    let traces = Arc::clone(&traces);
    let stats = Arc::clone(&stats);
    let history = Arc::clone(&history);
    tauri::async_runtime::spawn_blocking(move || {
        let _reservation = reservation;
        let started = std::time::Instant::now();
        let trace = traces.begin_sram_test(&tests, &part);
        let result = run_tests(&part, &tests, &invalid, &on_progress, &trace);
        let header = trace.finish(&result);
        history.record(
            header,
            match &result {
                Ok(report) => report.summary(),
                Err(error) => Summary::error(error.message.clone()),
            },
        );
        let tally = result
            .as_ref()
            .ok()
            .map(|report| Tally::test(report.passed()));
        stats.record(tally, started.elapsed());
        result
    })
    .await
    .map_err(|error| format!("SRAM worker failed: {error}"))?
}

fn run_tests(
    part: &str,
    tests: &[SramTest],
    invalid: &AtomicBool,
    on_progress: &Channel<Progress>,
    trace: &JobTrace,
) -> Result<SramReport, SramError> {
    let profiles = sram_profiles()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.part == part)
        .ok_or_else(|| "Select a supported SRAM part and package.".to_owned())?;
    let mut handle = trace.open().map_err(|error| SramError {
        message: error.to_string(),
        requires_reconnect: error.is_usb_communication_error(),
    })?;
    let chip = resolve_profile(profile, handle.info.model)?;
    // A reply left by an earlier session would answer the wrong command.
    firmware::discard_stale_replies(&handle);
    let firmware = handle.info.firmware_str.clone();
    let use_firmware_cell_test = profile.cell_test_firmware.as_deref() == Some(firmware.as_str());
    let result = transaction::run(
        &mut handle,
        |handle| {
            handle.begin_transaction(Arc::new(chip))?;
            run_selected_tests(handle, tests, use_firmware_cell_test, on_progress)
        },
        |handle| handle.end_transaction(),
    );
    let report = result.map_err(|error| {
            let cleanup_failed = matches!(error, TransactionError::Cleanup(_) | TransactionError::CleanupPanicked);
            if cleanup_failed {
                invalid.store(true, Ordering::SeqCst);
            }
            let (message, requires_reconnect) = match error {
                TransactionError::Cleanup(error) => (
                    format!("Could not finish the programmer transaction: {error}. Reconnect the programmer before retrying."),
                    true,
                ),
                TransactionError::CleanupPanicked => (
                    "Programmer transaction cleanup stopped unexpectedly. Reconnect the programmer before retrying.".into(),
                    true,
                ),
                TransactionError::Operation(error) => {
                    let requires_reconnect = error.is_usb_communication_error();
                    if requires_reconnect {
                        // After a timeout the firmware may still queue its reply.
                        invalid.store(true, Ordering::SeqCst);
                    }
                    (error.to_string(), requires_reconnect)
                }
                TransactionError::OperationPanicked => (
                    "The SRAM test stopped unexpectedly. The programmer transaction ended.".into(),
                    false,
                ),
            };
            SramError { message, requires_reconnect }
        })?;
    Ok(SramReport {
        firmware,
        tests: report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chip_options_resolve_to_bundled_direct_zif_sram_profiles() {
        for profile in sram_profiles().unwrap() {
            resolve_profile(&profile, ProgrammerModel::T48)
                .unwrap_or_else(|error| panic!("{}: {error}", profile.part));
            assert_eq!(
                resolve_profile(&profile, ProgrammerModel::T56).unwrap_err(),
                "Expected a T48; found T56."
            );
        }
    }
}
