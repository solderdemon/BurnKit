//! Support tiers: whether a catalog entry is Verified, Experimental, or
//! Unavailable on a programmer model, and which operations it allows.
//!
//! Qualification lives in `tiers.json`. The checks in [`chip_can_run`] are
//! about the chip itself and apply to every tier.

mod rules;

use crate::{jobs::JobOperation, model_profile::ModelProfile};
use minipro_core::{
    database::{DatabasePaths, DbSource, DeviceListItem, find_device},
    device::{Device, ProgrammerModel},
    error::MiniproError,
    zif::device_to_zif,
};
use rules::{Match, Operation, Rule};
use serde::Serialize;
use std::sync::LazyLock;

pub use rules::{Evidence, SupportTier};

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    rules::parse(include_str!("tiers.json")).unwrap_or_else(|error| panic!("tiers.json: {error}"))
});

pub const UNQUALIFIED_MODEL: &str =
    "Chip operations have not been validated on this programmer model.";
pub const UNSUPPORTED_FAMILY: &str = "This chip family is not yet supported.";
pub const UNVALIDATED_PACKAGE: &str = "This package has not been validated for this chip family.";
pub const UNVALIDATED_OPERATION: &str = "This chip and operation have not been validated on a T48.";
pub const NO_CHIP_ID: &str = "This chip has no electronic ID.";
pub const NO_CONTACT_CHECK: &str =
    "This programmer has no pin contact check for this chip in the ZIF socket.";

/// The tier and, for Verified entries, the hardware record behind it.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportSummary {
    tier: SupportTier,
    evidence: Option<&'static Evidence>,
}

impl SupportSummary {
    const UNAVAILABLE: Self = Self {
        tier: SupportTier::Unavailable,
        evidence: None,
    };

    fn of(rule: &'static Rule) -> Self {
        Self {
            tier: rule.tier,
            evidence: rule.evidence.as_ref(),
        }
    }

    pub fn tier(self) -> SupportTier {
        self.tier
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

/// The tier of a catalog search result, from its name, type, and protocol.
pub fn catalog_support(model: ProgrammerModel, entry: &DeviceListItem) -> SupportSummary {
    chip_job_rules(model)
        .find(|rule| rule.matcher.match_entry(entry) == Match::Full)
        .map_or(SupportSummary::UNAVAILABLE, SupportSummary::of)
}

/// Whether a rule could apply to this catalog name. Only such chips are
/// loaded from the bundled catalog the rules were written against.
pub fn may_support(model: ProgrammerModel, name: &str) -> bool {
    chip_job_rules(model).any(|rule| rule.matcher.match_name(name) == Match::Full)
}

#[derive(Clone, Copy)]
enum Blocked {
    Model,
    Family,
    Package,
}

/// The resolved support of one chip on one model.
pub struct ChipSupport {
    rule: Option<&'static Rule>,
    blocked: Option<Blocked>,
    enabled: Vec<JobOperation>,
    /// The standalone contact check: offered where another operation is
    /// enabled and the model measures this chip's pins.
    contacts: bool,
}

const CHIP_OPERATIONS: [JobOperation; 6] = [
    JobOperation::ReadId,
    JobOperation::Read,
    JobOperation::BlankCheck,
    JobOperation::Verify,
    JobOperation::Program,
    JobOperation::Erase,
];

impl ChipSupport {
    pub fn resolve(chip: &Device, profile: ModelProfile) -> Self {
        let mut rules = chip_job_rules(profile.model()).peekable();
        if rules.peek().is_none() {
            return Self::blocked(Blocked::Model);
        }
        let mut package = false;
        for rule in rules {
            match rule.matcher.match_device(chip) {
                Match::Full => {
                    let enabled: Vec<_> = CHIP_OPERATIONS
                        .into_iter()
                        .filter(|&op| {
                            Operation::for_job(op).is_some_and(|op| rule.grants(op))
                                && chip_can_run(chip, op, profile)
                        })
                        .collect();
                    return Self {
                        rule: Some(rule),
                        blocked: enabled.is_empty().then_some(Blocked::Package),
                        contacts: !enabled.is_empty() && profile.pin_check_gate_applies(chip),
                        enabled,
                    };
                }
                Match::Package => package = true,
                Match::None => {}
            }
        }
        Self::blocked(if package {
            Blocked::Package
        } else {
            Blocked::Family
        })
    }

    /// The support of a chip that is not in the bundled catalog.
    pub fn unmatched(profile: ModelProfile) -> Self {
        Self::blocked(if model_is_qualified(profile.model()) {
            Blocked::Family
        } else {
            Blocked::Model
        })
    }

    fn blocked(blocked: Blocked) -> Self {
        Self {
            rule: None,
            blocked: Some(blocked),
            enabled: Vec::new(),
            contacts: false,
        }
    }

    pub fn summary(&self) -> SupportSummary {
        match self.rule {
            Some(rule) if self.blocked.is_none() => SupportSummary::of(rule),
            _ => SupportSummary::UNAVAILABLE,
        }
    }

    pub fn allows(&self, operation: JobOperation) -> bool {
        if operation == JobOperation::CheckContacts {
            return self.contacts;
        }
        self.enabled.contains(&operation)
    }

    /// Why an operation is disabled, or an empty string when it is enabled.
    pub fn reason(&self, chip: &Device, operation: JobOperation) -> &'static str {
        if operation == JobOperation::ReadId && !chip.flags.has_chip_id {
            return NO_CHIP_ID;
        }
        if self.allows(operation) {
            return "";
        }
        if operation == JobOperation::CheckContacts && !self.enabled.is_empty() {
            return NO_CONTACT_CHECK;
        }
        match self.blocked {
            Some(Blocked::Model) => UNQUALIFIED_MODEL,
            Some(Blocked::Family) => UNSUPPORTED_FAMILY,
            Some(Blocked::Package) => UNVALIDATED_PACKAGE,
            None => UNVALIDATED_OPERATION,
        }
    }

    /// Direct ZIF placement, offered only where an operation is enabled.
    pub fn placement(&self, chip: &Device, profile: ModelProfile) -> Option<ZifPlacement> {
        if self.enabled.is_empty() {
            return None;
        }
        let pin_count = usize::from(chip.package_details.pin_count);
        Some(ZifPlacement {
            socket_pins: profile.socket_pins(),
            chip_pin_to_socket: (1..=pin_count)
                .filter_map(|pin| socket_position(chip, profile, pin))
                .collect(),
        })
    }
}

/// The ZIF socket position of a chip pin with the chip placed directly in
/// the socket, as the placement diagram shows it.
pub fn socket_position(chip: &Device, profile: ModelProfile, chip_pin: usize) -> Option<usize> {
    device_to_zif(
        &profile.zif(),
        chip_pin,
        usize::from(chip.package_details.pin_count),
    )
}

/// Conditions that follow from the chip and the job engine, whatever the tier.
fn chip_can_run(chip: &Device, operation: JobOperation, profile: ModelProfile) -> bool {
    if crate::pld::fuse_count(chip).is_some() {
        // Fuse maps transfer through the GAL row mapping only.
        return crate::pld::supported(chip)
            && matches!(
                operation,
                JobOperation::Read
                    | JobOperation::Program
                    | JobOperation::Verify
                    | JobOperation::Erase
            );
    }
    match operation {
        JobOperation::ReadId => chip.flags.has_chip_id,
        JobOperation::Program | JobOperation::Erase => {
            chip.flags.can_erase && chip.blank_value == 0xff && profile.pin_check_gate_applies(chip)
        }
        JobOperation::Read | JobOperation::BlankCheck | JobOperation::Verify => true,
        // Offered by `ChipSupport::resolve` from the other operations.
        JobOperation::CheckContacts => false,
    }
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
        .map_or(SupportSummary::UNAVAILABLE, SupportSummary::of)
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    pub(crate) socket_pins: usize,
    pub(crate) chip_pin_to_socket: Vec<usize>,
}

#[cfg(test)]
mod tests;
