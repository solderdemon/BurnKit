//! Read Config and Write Config inside an open transaction, after the
//! contact gate and the chip ID check.

use minipro_core::{MiniproHandle, error::MiniproError};

use super::{ChipOutcome, ChipTarget, updates::JobUpdates};
use crate::{
    jobs::{ConfigReport, JobOperation, JobPhase, JobResult, UnsetWord},
    mcu_config::{self, STALE_OBSERVED},
};

pub(super) fn run(
    handle: &mut MiniproHandle,
    target: &ChipTarget,
    updates: &JobUpdates,
    target_may_have_changed: &mut bool,
) -> minipro_core::error::Result<ChipOutcome> {
    let chip = &target.chip;
    let fields = mcu_config::layout(chip).ok_or(MiniproError::UnsupportedOperation)?;
    updates.progress(JobPhase::Transfer, None);
    let observed = mcu_config::read(handle, chip, &fields)?;
    let report = |values, written, unset| {
        Ok(ChipOutcome::Report(JobResult::Configuration(
            ConfigReport {
                values,
                written,
                unset,
            },
        )))
    };
    if target.operation == JobOperation::ReadConfig {
        return report(observed, Vec::new(), Vec::new());
    }
    let write = target
        .config
        .as_ref()
        .ok_or(MiniproError::UnsupportedOperation)?;
    // The plan was checked against the values the user saw; the chip in
    // the socket must still hold them.
    if !mcu_config::matches_observed(&fields, &write.observed, &observed) {
        return Ok(ChipOutcome::Report(JobResult::OperationError {
            message: STALE_OBSERVED.into(),
            target_may_have_changed: false,
            requires_reconnect: false,
            check_placement: false,
        }));
    }
    let changes =
        mcu_config::plan(&fields, write).map_err(|reason| MiniproError::Protocol(reason.into()))?;
    let values = mcu_config::values_to_write(&fields, &observed, &changes);
    *target_may_have_changed = true;
    mcu_config::write(handle, &values)?;
    updates.progress(JobPhase::Verification, None);
    let readback = mcu_config::read(handle, chip, &fields)?;
    let unset = changes
        .iter()
        .filter_map(|change| {
            let actual = mcu_config::find(&readback, &change.name)?;
            (!mcu_config::same(change.mask, change.to, actual)).then(|| UnsetWord {
                name: change.name.clone(),
                expected: change.to,
                actual,
            })
        })
        .collect();
    let written = changes.into_iter().map(|change| change.name).collect();
    report(readback, written, unset)
}
