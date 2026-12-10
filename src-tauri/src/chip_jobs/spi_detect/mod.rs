//! SPI autodetect: the programmer reads the JEDEC ID of a 25-series SPI
//! flash in the socket (firmware command `0x37`, `minipro -a`), and BurnKit
//! lists the catalog parts with that ID and pin count.
//!
//! The firmware powers the chip where an 8-pin or 16-pin SPI flash sits, so
//! anything else there takes that power. The request must carry the user's
//! confirmation that the chip is a 25-series SPI flash. The command needs no
//! chip transaction; the pin drivers are reset afterwards, as after the
//! self-test.

#[cfg(test)]
mod scripted_tests;

use std::sync::Arc;

use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, find_devices_by_chip_id},
    device::ProgrammerModel,
    operations,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};

use super::{ChipJobs, launch, operation_error, updates::JobUpdates};
use crate::{
    chip_jobs::logic::auto_find::AutoFindMatch,
    jobs::{JobPhase, JobProgress, JobRejection, JobResult},
    model_profile::{ConnectedModel, ModelProfile},
    programmer::HardwareLock,
    support::{self, UNQUALIFIED_MODEL, ZifPlacement},
    trace::JobTraces,
};

pub const UNCONFIRMED: &str = "Confirm that the chip in the socket is a 25-series SPI flash.";
pub const UNKNOWN_PACKAGE: &str = "SPI autodetect reads 8-pin or 16-pin chips.";

/// The pin counts the firmware command reads, with its package code.
const PACKAGES: [(u8, u8); 2] = [(8, 0), (16, 1)];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiDetectRequest {
    pub pins: u8,
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiDetectReport {
    pub pins: u8,
    /// The three ID bytes the programmer read: manufacturer, then device.
    pub jedec_id: u32,
    /// The chip answered: the ID is neither all zeros nor all ones, which
    /// an empty socket or a missing contact reads.
    pub responded: bool,
    /// The catalog parts with this ID and pin count, by name.
    pub matches: Vec<AutoFindMatch>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiDetectOptions {
    /// Why autodetect is unavailable on this model, if it is.
    reason: Option<&'static str>,
    pin_counts: Vec<u8>,
    /// Where an 8-pin chip, or the DIP side of its SOIC-8 adapter, sits.
    placement: ZifPlacement,
}

pub fn options(profile: ModelProfile) -> SpiDetectOptions {
    SpiDetectOptions {
        reason: (!support::model_is_qualified(profile.model())).then_some(UNQUALIFIED_MODEL),
        pin_counts: PACKAGES.iter().map(|&(pins, _)| pins).collect(),
        placement: support::dip_placement(8, profile),
    }
}

#[tauri::command]
pub fn spi_detect_options(connected: State<'_, ConnectedModel>) -> SpiDetectOptions {
    options(connected.profile())
}

/// The firmware package code of an admitted request.
pub(super) fn admit(request: &SpiDetectRequest, profile: ModelProfile) -> Result<u8, JobRejection> {
    if !support::model_is_qualified(profile.model()) {
        return Err(JobRejection::Unavailable {
            message: UNQUALIFIED_MODEL.into(),
        });
    }
    if crate::algorithms::needed(profile.model()) && crate::algorithms::installed().is_none() {
        return Err(JobRejection::Unavailable {
            message: crate::algorithms::MISSING.into(),
        });
    }
    let id_type = PACKAGES
        .iter()
        .find(|&&(pins, _)| pins == request.pins)
        .map(|&(_, code)| code)
        .ok_or_else(|| JobRejection::InvalidRequest {
            message: UNKNOWN_PACKAGE.into(),
        })?;
    if !request.confirmed {
        return Err(JobRejection::InvalidRequest {
            message: UNCONFIRMED.into(),
        });
    }
    Ok(id_type)
}

#[tauri::command]
pub async fn start_spi_detect(
    request: SpiDetectRequest,
    on_progress: Channel<JobProgress>,
    hardware: State<'_, HardwareLock>,
    jobs: State<'_, Arc<ChipJobs>>,
    connected: State<'_, ConnectedModel>,
    traces: State<'_, Arc<JobTraces>>,
) -> Result<String, JobRejection> {
    let profile = connected.profile();
    let id_type = admit(&request, profile)?;
    let reservation = hardware.reserve()?;
    let detect = Detect {
        model: profile.model(),
        pins: request.pins,
        id_type,
        paths: support::bundled_database(),
    };
    launch(
        &jobs,
        reservation,
        on_progress,
        |id| traces.begin_chip_job(id, &"spiAutodetect", &format!("{} pins", request.pins)),
        None,
        move |updates, _| run(updates, &detect),
    )
}

pub(super) struct Detect {
    pub model: ProgrammerModel,
    pub pins: u8,
    pub id_type: u8,
    pub paths: DatabasePaths,
}

fn run(updates: &JobUpdates, detect: &Detect) -> JobResult {
    match updates.trace.open() {
        Ok(mut handle) => execute(&mut handle, updates, detect),
        Err(error) => operation_error(error.to_string(), true, false, false),
    }
}

/// Reads the ID on an opened programmer and looks it up. After an error the
/// pin driver state is unknown, so the programmer must be reconnected.
pub(super) fn execute(
    handle: &mut MiniproHandle,
    updates: &JobUpdates,
    detect: &Detect,
) -> JobResult {
    if handle.info.model != detect.model {
        return operation_error(
            format!("Expected a {}. Found {}.", detect.model, handle.info.model),
            true,
            false,
            false,
        );
    }
    updates.progress(JobPhase::ChipId, None);
    let read = operations::spi_autodetect(handle, detect.id_type);
    let reset = handle.protocol.reset_state(&handle.usb);
    let jedec_id = match (read, reset) {
        (Ok(id), Ok(())) => id,
        (Err(error), _) | (Ok(_), Err(error)) => {
            return operation_error(error.to_string(), true, false, false);
        }
    };
    let responded = jedec_id != 0 && jedec_id != 0xFF_FFFF;
    let matches = if responded {
        match find_devices_by_chip_id(&detect.paths, jedec_id, detect.pins, detect.model) {
            Ok(found) => found
                .into_iter()
                .map(|item| AutoFindMatch {
                    name: item.name,
                    manufacturer: item.manufacturer,
                })
                .collect(),
            Err(error) => return operation_error(error.to_string(), false, false, false),
        }
    } else {
        Vec::new()
    };
    updates.progress(JobPhase::Cleanup, None);
    JobResult::SpiDetect(SpiDetectReport {
        pins: detect.pins,
        jedec_id,
        responded,
        matches,
    })
}
