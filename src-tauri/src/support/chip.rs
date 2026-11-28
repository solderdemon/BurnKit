//! The resolved support of one chip on one model: the rule that applies,
//! the operations it enables, and why the others are disabled.

use minipro_core::device::{ChipType, Device};

use super::{
    NO_CHIP_ID, NO_CONTACT_CHECK, SupportSummary, UNQUALIFIED_MODEL, UNSUPPORTED_FAMILY,
    UNVALIDATED_OPERATION, UNVALIDATED_PACKAGE, ZifPlacement, chip_job_rules, exclusions,
    model_is_qualified, package,
    rules::{self, Match, Operation, Rule},
};
use crate::{jobs::JobOperation, model_profile::ModelProfile};

pub const NO_ELECTRICAL_ERASE: &str =
    "This chip has no electrical erase. Erasing and programming it are not supported yet.";
pub const WRITE_PROTECTION: &str = "This chip uses write protection, which BurnKit cannot clear yet. Erase and Program are disabled.";
pub const NO_PIN_CHECK: &str =
    "Erase and Program need a pin contact check, which this chip profile lacks.";

pub(super) const CHIP_OPERATIONS: [JobOperation; 7] = [
    JobOperation::ReadId,
    JobOperation::Read,
    JobOperation::BlankCheck,
    JobOperation::Verify,
    JobOperation::Program,
    JobOperation::Erase,
    JobOperation::LogicTest,
];

#[derive(Clone, Copy)]
enum Blocked {
    Model,
    Family(&'static str),
    Package,
    /// A rule matches, but the job engine cannot run this chip.
    Chip(&'static str),
}

impl Blocked {
    fn reason(self) -> &'static str {
        match self {
            Self::Model => UNQUALIFIED_MODEL,
            Self::Family(reason) | Self::Chip(reason) => reason,
            Self::Package => UNVALIDATED_PACKAGE,
        }
    }
}

/// The resolved support of one chip on one model.
pub struct ChipSupport {
    rule: Option<&'static Rule>,
    blocked: Option<Blocked>,
    enabled: Vec<JobOperation>,
    /// The standalone contact check: offered where another operation is
    /// enabled and the model measures this chip's pins.
    contacts: bool,
    profile: ModelProfile,
}

impl ChipSupport {
    pub fn resolve(chip: &Device, profile: ModelProfile) -> Self {
        let mut rules = chip_job_rules(profile.model()).peekable();
        if rules.peek().is_none() {
            return Self::blocked(Blocked::Model, profile);
        }
        let mut package = false;
        for rule in rules {
            match rule.matcher.match_device(chip) {
                Match::Full => {
                    if let Some(reason) = exclusions::unsupported_chip(chip) {
                        return Self::blocked(Blocked::Chip(reason), profile);
                    }
                    let enabled: Vec<_> = CHIP_OPERATIONS
                        .into_iter()
                        .filter(|&op| {
                            Operation::for_job(op).is_some_and(|op| rule.grants(op))
                                && chip_limit(chip, op, profile).is_none()
                        })
                        .collect();
                    return Self {
                        rule: Some(rule),
                        blocked: enabled.is_empty().then_some(Blocked::Package),
                        contacts: !enabled.is_empty() && profile.pin_check_gate_applies(chip),
                        enabled,
                        profile,
                    };
                }
                Match::Package => package = true,
                Match::None => {}
            }
        }
        let blocked = if package {
            Blocked::Package
        } else {
            Blocked::Family(exclusions::family_reason(
                chip.chip_type,
                rules::device_protocol(chip),
            ))
        };
        Self::blocked(blocked, profile)
    }

    /// The support of a chip that is not in the bundled catalog.
    pub fn unmatched(profile: ModelProfile) -> Self {
        let blocked = if model_is_qualified(profile.model()) {
            Blocked::Family(UNSUPPORTED_FAMILY)
        } else {
            Blocked::Model
        };
        Self::blocked(blocked, profile)
    }

    fn blocked(blocked: Blocked, profile: ModelProfile) -> Self {
        Self {
            rule: None,
            blocked: Some(blocked),
            enabled: Vec::new(),
            contacts: false,
            profile,
        }
    }

    pub fn summary(&self) -> SupportSummary {
        match (self.rule, self.blocked) {
            (_, Some(blocked)) => SupportSummary::unavailable(blocked.reason()),
            (Some(rule), None) => SupportSummary::of(rule),
            (None, None) => SupportSummary::unavailable(UNSUPPORTED_FAMILY),
        }
    }

    /// Whether the resolved rule is a family default, whose writes follow
    /// the library's write sequence.
    pub fn family_default(&self) -> bool {
        self.rule.is_some_and(|rule| rule.family_default)
    }

    /// Whether this operation needs the acknowledgement that BurnKit has
    /// not validated the part on hardware.
    pub fn needs_acknowledgement(&self, operation: JobOperation) -> bool {
        operation.is_destructive() && self.family_default()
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
        if let Some(blocked) = self.blocked {
            return blocked.reason();
        }
        let granted = self.rule.is_some_and(|rule| {
            Operation::for_job(operation).is_some_and(|operation| rule.grants(operation))
        });
        if granted {
            chip_limit(chip, operation, self.profile).unwrap_or(UNVALIDATED_OPERATION)
        } else {
            UNVALIDATED_OPERATION
        }
    }

    /// Whether a placement, direct or on an adapter, is shown: only where an
    /// operation is enabled.
    pub fn shows_placement(&self) -> bool {
        !self.enabled.is_empty()
    }

    /// Direct ZIF placement, offered only where an operation is enabled and
    /// the chip sits in the socket without an adapter.
    pub fn placement(&self, chip: &Device, profile: ModelProfile) -> Option<ZifPlacement> {
        if self.enabled.is_empty() {
            return None;
        }
        package::direct_placement(chip, profile)
    }
}

/// Why the job engine cannot run this operation on this chip, whatever the
/// tier, or `None` when it can.
fn chip_limit(
    chip: &Device,
    operation: JobOperation,
    profile: ModelProfile,
) -> Option<&'static str> {
    let logic = chip.chip_type == ChipType::Logic as u32;
    if logic || operation == JobOperation::LogicTest {
        // Logic ICs have no memory; only they run test vectors.
        return (!(logic && operation == JobOperation::LogicTest)).then_some(UNVALIDATED_OPERATION);
    }
    if crate::pld::fuse_count(chip).is_some() {
        // Fuse maps transfer through the GAL row mapping only.
        let runs = crate::pld::supported(chip)
            && matches!(
                operation,
                JobOperation::Read
                    | JobOperation::Program
                    | JobOperation::Verify
                    | JobOperation::Erase
            );
        return (!runs).then_some(UNVALIDATED_OPERATION);
    }
    match operation {
        JobOperation::ReadId => (!chip.flags.has_chip_id).then_some(NO_CHIP_ID),
        JobOperation::Program | JobOperation::Erase => {
            if !chip.flags.can_erase {
                // Program erases first and checks the chip blank.
                Some(NO_ELECTRICAL_ERASE)
            } else if chip.flags.off_protect_before || chip.flags.protect_after {
                // Writing such a chip may need its protection cleared
                // first, an option of the library's batch write that
                // BurnKit does not offer yet.
                Some(WRITE_PROTECTION)
            } else if chip.blank_value != 0xff {
                Some(UNVALIDATED_OPERATION)
            } else if !profile.pin_check_gate_applies(chip) {
                Some(NO_PIN_CHECK)
            } else {
                None
            }
        }
        JobOperation::Read | JobOperation::BlankCheck | JobOperation::Verify => None,
        // Offered by `ChipSupport::resolve` from the other operations.
        JobOperation::CheckContacts => Some(UNVALIDATED_OPERATION),
        // Answered for every chip above.
        JobOperation::LogicTest => Some(UNVALIDATED_OPERATION),
    }
}
