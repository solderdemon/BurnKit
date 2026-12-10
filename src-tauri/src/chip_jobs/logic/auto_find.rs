//! Auto-find for unmarked logic ICs.
//!
//! This follows the library's `operations::logic_auto_find`: the candidates
//! are the catalog's logic ICs with the chosen pin count, in catalog order;
//! each is tested in its own transaction at its catalog voltage or at one
//! override from the library's logic voltage table; a USB failure stops the
//! scan, and any other error counts that candidate as no match. BurnKit
//! runs the loop itself so that a scan can stop between candidates and every
//! candidate's transaction ends like any other job's, and it tests names
//! that one catalog entry lists together only once.
//!
//! Every candidate drives its own vectors, supply and ground pins included,
//! and candidates with the same pin count power different pins. The request
//! must carry the user's confirmation of that.

use std::sync::{Arc, LazyLock};

use minipro_core::{
    device::{Device, LOGIC_VCC_VOLTAGES, ProgrammerModel},
    operations,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};

use super::{is_logic, power_pins, supply_name};
use crate::{
    chip_jobs::{ChipJobs, cleanup_failed, launch, operation_error, updates::JobUpdates},
    jobs::{JobOperation, JobPhase, JobProgress, JobRejection, JobResult},
    model_profile::{ConnectedModel, ModelProfile},
    programmer::HardwareLock,
    support::{self, ChipSupport, UNQUALIFIED_MODEL},
    trace::JobTraces,
    transaction::{self, TransactionError},
};

pub const UNCONFIRMED: &str =
    "Confirm that auto-find may power the chip on the pins of every candidate before starting.";
pub const UNKNOWN_SUPPLY: &str = "Choose a supply voltage from the library's logic voltage table.";

static LOGIC_RECORDS: LazyLock<Result<Vec<Device>, String>> = LazyLock::new(|| {
    minipro_core::database::list_logic_device_records(&support::bundled_database())
        .map_err(|error| error.to_string())
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoFindRequest {
    pub pin_count: u8,
    /// One value of the library's logic voltage table, or `None` for each
    /// candidate's catalog voltage.
    pub supply: Option<String>,
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoFindMatch {
    pub name: String,
    pub manufacturer: String,
}

/// A candidate whose test stopped with an error other than a USB failure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateError {
    pub name: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoFindReport {
    pub pin_count: u8,
    /// The supply every candidate ran at, or `None` for catalog voltages.
    pub supply: Option<String>,
    pub candidates: usize,
    pub tested: usize,
    /// The scan stopped on request before every candidate was tested.
    pub cancelled: bool,
    /// The candidates that passed every vector, by name.
    pub matches: Vec<AutoFindMatch>,
    pub errors: Vec<CandidateError>,
}

/// Which pins a group of candidates powers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerLayout {
    supply_pins: Vec<u16>,
    ground_pins: Vec<u16>,
    candidates: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinCountOption {
    pins: u8,
    candidates: usize,
    /// The catalog voltages of these candidates.
    catalog_supplies: Vec<&'static str>,
    power_layouts: Vec<PowerLayout>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoFindOptions {
    /// Why auto-find is unavailable on this model, if it is.
    reason: Option<&'static str>,
    pin_counts: Vec<PinCountOption>,
    /// The library's logic voltage table, highest first.
    supplies: Vec<&'static str>,
}

/// The catalog logic ICs with this pin count whose test the tier allows.
fn candidates(profile: ModelProfile, pins: Option<u8>) -> Result<Vec<&'static Device>, String> {
    let records = LOGIC_RECORDS.as_ref().map_err(Clone::clone)?;
    Ok(records
        .iter()
        .filter(|chip| {
            is_logic(chip)
                && pins.is_none_or(|pins| chip.package_details.pin_count == pins)
                && ChipSupport::resolve(chip, profile).allows(JobOperation::LogicTest)
        })
        .collect())
}

pub fn options(profile: ModelProfile) -> Result<AutoFindOptions, String> {
    let all = candidates(profile, None)?;
    let mut pin_counts: Vec<u8> = all
        .iter()
        .map(|chip| chip.package_details.pin_count)
        .collect();
    pin_counts.sort_unstable();
    pin_counts.dedup();
    let pin_counts = pin_counts
        .into_iter()
        .map(|pins| {
            let group: Vec<_> = all
                .iter()
                .filter(|chip| chip.package_details.pin_count == pins)
                .collect();
            let mut catalog_supplies: Vec<_> = group
                .iter()
                .filter_map(|chip| supply_name(chip.voltages.vcc))
                .collect();
            catalog_supplies.sort_unstable();
            catalog_supplies.dedup();
            let mut power_layouts: Vec<PowerLayout> = Vec::new();
            for chip in &group {
                let (supply_pins, ground_pins) = power_pins(chip);
                match power_layouts.iter_mut().find(|layout| {
                    layout.supply_pins == supply_pins && layout.ground_pins == ground_pins
                }) {
                    Some(layout) => layout.candidates += 1,
                    None => power_layouts.push(PowerLayout {
                        supply_pins,
                        ground_pins,
                        candidates: 1,
                    }),
                }
            }
            power_layouts.sort_by_key(|layout| std::cmp::Reverse(layout.candidates));
            PinCountOption {
                pins,
                candidates: group.len(),
                catalog_supplies,
                power_layouts,
            }
        })
        .collect::<Vec<_>>();
    Ok(AutoFindOptions {
        reason: pin_counts.is_empty().then_some(UNQUALIFIED_MODEL),
        pin_counts,
        supplies: LOGIC_VCC_VOLTAGES
            .iter()
            .rev()
            .map(|&(name, _)| name)
            .collect(),
    })
}

#[tauri::command]
pub async fn logic_auto_find_options(
    connected: State<'_, ConnectedModel>,
) -> Result<AutoFindOptions, String> {
    let profile = connected.profile();
    tauri::async_runtime::spawn_blocking(move || options(profile))
        .await
        .map_err(|error| error.to_string())?
}

/// The candidates and the supply code of an admitted request.
pub(super) fn admit(
    request: &AutoFindRequest,
    profile: ModelProfile,
) -> Result<(Vec<Device>, Option<u8>), JobRejection> {
    let unavailable = |message: String| JobRejection::Unavailable { message };
    if !support::model_grants(profile.model(), support::Operation::LogicTest) {
        return Err(unavailable(UNQUALIFIED_MODEL.into()));
    }
    let vcc = match &request.supply {
        None => None,
        // Only a name the options listed, not another spelling of it.
        Some(supply) => Some(
            LOGIC_VCC_VOLTAGES
                .iter()
                .find(|&&(name, _)| name == supply)
                .map(|&(_, code)| code)
                .ok_or_else(|| JobRejection::InvalidRequest {
                    message: UNKNOWN_SUPPLY.into(),
                })?,
        ),
    };
    if !request.confirmed {
        return Err(JobRejection::InvalidRequest {
            message: UNCONFIRMED.into(),
        });
    }
    let candidates: Vec<Device> = candidates(profile, Some(request.pin_count))
        .map_err(unavailable)?
        .into_iter()
        .cloned()
        .collect();
    if candidates.is_empty() {
        return Err(unavailable(format!(
            "The catalog has no logic IC with {} pins.",
            request.pin_count
        )));
    }
    Ok((candidates, vcc))
}

#[tauri::command]
pub async fn start_logic_auto_find(
    request: AutoFindRequest,
    on_progress: Channel<JobProgress>,
    hardware: State<'_, HardwareLock>,
    jobs: State<'_, Arc<ChipJobs>>,
    connected: State<'_, ConnectedModel>,
    traces: State<'_, Arc<JobTraces>>,
) -> Result<String, JobRejection> {
    let profile = connected.profile();
    let (candidates, vcc) = admit(&request, profile)?;
    let reservation = hardware.reserve()?;
    let label = format!(
        "auto-find {} pins at {}",
        request.pin_count,
        request.supply.as_deref().unwrap_or("catalog voltage")
    );
    let hardware = hardware.inner().clone();
    let scan = Scan {
        model: profile.model(),
        pin_count: request.pin_count,
        supply: request.supply,
        vcc,
        candidates,
    };
    launch(
        &jobs,
        reservation,
        on_progress,
        |id| traces.begin_chip_job(id, &"logicAutoFind", &label),
        None,
        move |updates, _| run(updates, &hardware, scan),
    )
}

pub(super) struct Scan {
    pub model: ProgrammerModel,
    pub pin_count: u8,
    pub supply: Option<String>,
    pub vcc: Option<u8>,
    pub candidates: Vec<Device>,
}

fn run(updates: &JobUpdates, hardware: &HardwareLock, scan: Scan) -> JobResult {
    match updates.trace.open() {
        Ok(mut handle) => {
            if handle.info.model != scan.model {
                return operation_error(
                    format!("Expected a {}. Found {}.", scan.model, handle.info.model),
                    true,
                    false,
                    false,
                );
            }
            execute(&mut handle, updates, hardware, scan)
        }
        Err(error) => operation_error(error.to_string(), true, false, false),
    }
}

/// Consecutive candidates that the catalog lists under one entry (`7400`,
/// `7437`, `74132`) share their vectors and voltage. The library tests each
/// name; BurnKit tests each entry once, which applies power to an unknown
/// chip fewer times, and reports the result for every name.
fn alias_groups(candidates: Vec<Device>) -> Vec<Vec<Device>> {
    let mut groups: Vec<Vec<Device>> = Vec::new();
    for candidate in candidates {
        match groups.last_mut() {
            Some(group)
                if group[0].vectors == candidate.vectors
                    && group[0].voltages.vcc == candidate.voltages.vcc
                    && group[0].package_details.pin_count
                        == candidate.package_details.pin_count =>
            {
                group.push(candidate)
            }
            _ => groups.push(vec![candidate]),
        }
    }
    groups
}

/// Tests each catalog entry in its own transaction on an opened programmer.
pub(super) fn execute(
    handle: &mut minipro_core::MiniproHandle,
    updates: &JobUpdates,
    hardware: &HardwareLock,
    scan: Scan,
) -> JobResult {
    let total = scan.candidates.len();
    let mut report = AutoFindReport {
        pin_count: scan.pin_count,
        supply: scan.supply,
        candidates: total,
        tested: 0,
        cancelled: false,
        matches: Vec::new(),
        errors: Vec::new(),
    };
    let mut done = 0;
    for mut group in alias_groups(scan.candidates) {
        if updates.cancel_requested() {
            report.cancelled = true;
            break;
        }
        updates.progress(JobPhase::Transfer, Some((done, total)));
        done += group.len();
        let names: Vec<AutoFindMatch> = group
            .iter()
            .map(|candidate| AutoFindMatch {
                name: candidate.name.clone(),
                manufacturer: candidate.manufacturer.clone(),
            })
            .collect();
        let mut candidate = group.swap_remove(0);
        if let Some(code) = scan.vcc {
            candidate.voltages.vcc = code;
        }
        let outcome = transaction::run(
            handle,
            |handle| {
                handle.begin_transaction(Arc::new(candidate))?;
                operations::logic_ic_test(handle)
            },
            |handle| handle.end_transaction(),
        );
        match outcome {
            Ok(result) => {
                report.tested += names.len();
                if result.pass {
                    report.matches.extend(names);
                }
            }
            Err(TransactionError::Operation(error)) if error.is_usb_communication_error() => {
                return operation_error(error.to_string(), true, false, false);
            }
            Err(TransactionError::Operation(error)) => {
                report.tested += names.len();
                report
                    .errors
                    .extend(names.into_iter().map(|found| CandidateError {
                        name: found.name,
                        message: error.to_string(),
                    }));
            }
            Err(TransactionError::OperationPanicked) => {
                return operation_error(
                    "The logic test stopped unexpectedly. The transaction ended.",
                    false,
                    false,
                    false,
                );
            }
            Err(cleanup) => return cleanup_failed(hardware, cleanup, false),
        }
    }
    updates.progress(JobPhase::Cleanup, Some((report.tested, total)));
    report.matches.sort_by(|a, b| a.name.cmp(&b.name));
    JobResult::LogicAutoFind(report)
}
