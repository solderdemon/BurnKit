//! Support tiers: whether a catalog entry is Verified, Experimental, or
//! Unavailable on a programmer model, and which operations it allows.
//!
//! Qualification lives in `tiers.json`. The checks in `chip` and
//! `exclusions` are about the chip itself and apply to every tier.

pub mod adapter;
mod chip;
mod exclusions;
mod package;
mod rules;

use crate::model_profile::ModelProfile;
use minipro_core::{
    database::{DatabasePaths, DbSource, find_device, list_device_records_for_model},
    device::{Device, ProgrammerModel},
    error::MiniproError,
};
use rules::{Match, Operation, Rule};
use serde::Serialize;
use std::{collections::HashMap, sync::LazyLock};

pub use chip::ChipSupport;
pub use package::{ZifPlacement, adapter_package, socket_position};
pub use rules::{Evidence, SupportTier};

/// The rules in file order, with family defaults after every other rule so
/// that a more specific rule always takes precedence.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let mut rules = rules::parse(include_str!("tiers.json"))
        .unwrap_or_else(|error| panic!("tiers.json: {error}"));
    rules.sort_by_key(|rule| rule.family_default);
    rules
});

pub const UNQUALIFIED_MODEL: &str =
    "Chip operations have not been validated on this programmer model.";
pub const UNSUPPORTED_FAMILY: &str = "This chip family is not yet supported.";
pub const UNVALIDATED_PACKAGE: &str = "This package has not been validated for this chip family.";
pub const UNVALIDATED_OPERATION: &str = "This chip and operation have not been validated on a T48.";
pub const NO_CHIP_ID: &str = "This chip has no electronic ID.";
pub const NO_CONTACT_CHECK: &str =
    "This programmer has no pin contact check for this chip in the ZIF socket.";
pub const UNACKNOWLEDGED: &str = "Acknowledge that this part has not been validated on hardware before erasing or programming it.";

/// The tier and, for Verified entries, the hardware record behind it.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportSummary {
    tier: SupportTier,
    evidence: Option<&'static Evidence>,
    /// Why an Unavailable entry is unavailable.
    reason: Option<&'static str>,
    /// Whether Erase and Program need the acknowledgement that BurnKit has
    /// not validated this part on hardware.
    acknowledge_destructive: bool,
}

impl SupportSummary {
    fn unavailable(reason: &'static str) -> Self {
        Self {
            tier: SupportTier::Unavailable,
            evidence: None,
            reason: Some(reason),
            acknowledge_destructive: false,
        }
    }

    fn of(rule: &'static Rule) -> Self {
        Self {
            tier: rule.tier,
            evidence: rule.evidence.as_ref(),
            reason: None,
            acknowledge_destructive: rule.family_default,
        }
    }

    pub fn tier(self) -> SupportTier {
        self.tier
    }

    #[cfg(test)]
    pub fn reason(self) -> Option<&'static str> {
        self.reason
    }

    #[cfg(test)]
    pub fn acknowledge_destructive(self) -> bool {
        self.acknowledge_destructive
    }
}

fn chip_job_rules(model: ProgrammerModel) -> impl Iterator<Item = &'static Rule> {
    RULES
        .iter()
        .filter(move |rule| rule.model == model && rule.grants_chip_jobs())
}

/// Whether any chip operation is enabled on this model.
pub fn model_is_qualified(model: ProgrammerModel) -> bool {
    chip_job_rules(model).next().is_some()
}

/// The support of a catalog name as the chip inspector and the job admission
/// resolve it, given the name's record in the bundled catalog (`None` when
/// the bundled catalog has none).
pub fn named_support(profile: ModelProfile, name: &str, record: Option<&Device>) -> ChipSupport {
    match record {
        Some(chip) if may_support(profile.model(), name) => ChipSupport::resolve(chip, profile),
        _ => ChipSupport::unmatched(profile),
    }
}

/// The bundled catalog records of a model, by lowercase name, for resolving
/// the tier of every catalog entry in one pass.
pub fn bundled_records(model: ProgrammerModel) -> Result<HashMap<String, Device>, MiniproError> {
    Ok(list_device_records_for_model(&bundled_database(), model)?
        .into_iter()
        .map(|chip| (chip.name.to_ascii_lowercase(), chip))
        .collect())
}

/// Whether a rule could apply to this catalog name. Only such chips are
/// loaded from the bundled catalog the rules were written against.
pub fn may_support(model: ProgrammerModel, name: &str) -> bool {
    chip_job_rules(model).any(|rule| rule.matcher.match_name(name) == Match::Full)
}

/// The tier of an SRAM test profile on this model.
pub fn sram_test_support(model: ProgrammerModel, chip: &Device) -> SupportSummary {
    RULES
        .iter()
        .find(|rule| {
            rule.model == model
                && rule.grants(Operation::SramTest)
                && rule.matcher.match_device(chip) == Match::Full
        })
        .map_or(
            SupportSummary::unavailable(UNQUALIFIED_MODEL),
            SupportSummary::of,
        )
}

/// A model on which the SRAM test profile is enabled, for error messages.
pub fn sram_test_model(profile: &str) -> Option<ProgrammerModel> {
    RULES
        .iter()
        .find(|rule| {
            rule.grants(Operation::SramTest) && rule.matcher.match_name(profile) == Match::Full
        })
        .map(|rule| rule.model)
}

/// Looks a chip up in the bundled catalog the rules were written against.
pub fn find(name: &str, model: ProgrammerModel) -> Result<Device, MiniproError> {
    find_device(&bundled_database(), name, model)
}

pub fn bundled_database() -> DatabasePaths {
    DatabasePaths {
        infoic: DbSource::Embedded(include_bytes!(
            "../../vendor/minipro-core/embedded/infoic.xml.gz"
        )),
        logicic: DbSource::Embedded(include_bytes!(
            "../../vendor/minipro-core/embedded/logicic.xml.gz"
        )),
        algorithms: None,
    }
}

#[cfg(test)]
mod default_tests;
#[cfg(test)]
mod tests;
