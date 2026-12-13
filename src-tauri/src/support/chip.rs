//! The resolved support of one chip on one model: the rule that applies,
//! the operations it enables, and why the others are disabled.

use minipro_core::device::{ChipType, DataOrg, Device, MP_ICSP_ONLY};

use super::{
    NO_CHIP_ID, NO_CONTACT_CHECK, SupportSummary, UNQUALIFIED_MODEL, UNSUPPORTED_FAMILY,
    UNSUPPORTED_OPERATION, UNSUPPORTED_PACKAGE, ZifPlacement, chip_job_rules, exclusions,
    model_is_qualified, package,
    rules::{Match, Operation, Rule},
};
use crate::{jobs::JobOperation, model_profile::ModelProfile};

pub const NO_ELECTRICAL_ERASE: &str = "No electrical erase.";
pub const WRITE_PROTECTION: &str =
    "Write protection not supported yet: Erase and Program unavailable.";
pub const NO_PIN_CHECK: &str = "No contact check: Erase and Program unavailable.";

pub const NO_CONFIGURATION: &str = "No configuration words.";
pub const NO_PIN_CHECK_CONFIG: &str = "No contact check: Write Config unavailable.";
/// Over ICSP no contact check runs; the chip ID check stands in for it.
pub const NO_ID_OVER_ICSP: &str = "No chip ID: writes over ICSP unavailable.";
pub const NO_ICSP_WIRING: &str = "No ICSP wiring for this chip on this programmer.";

pub(super) const CHIP_OPERATIONS: [JobOperation; 9] = [
    JobOperation::ReadId,
    JobOperation::Read,
    JobOperation::BlankCheck,
    JobOperation::Verify,
    JobOperation::Program,
    JobOperation::Erase,
    JobOperation::LogicTest,
    JobOperation::ReadConfig,
    JobOperation::WriteConfig,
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
            Self::Package => UNSUPPORTED_PACKAGE,
        }
    }
}

/// Where a job reaches the chip: the ZIF socket, or the ICSP header with
/// the chip on its board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Socket,
    Icsp,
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
    connection: Connection,
}

impl ChipSupport {
    /// The support of a chip where the catalog places it: over ICSP for an
    /// in-circuit-only entry, else in the socket.
    pub fn resolve_default(chip: &Device, profile: ModelProfile) -> Self {
        if chip.flags.prog_support == MP_ICSP_ONLY {
            Self::resolve_icsp(chip, profile)
        } else {
            Self::resolve(chip, profile)
        }
    }

    /// The support of a chip in the ZIF socket.
    pub fn resolve(chip: &Device, profile: ModelProfile) -> Self {
        Self::resolve_for(chip, profile, Connection::Socket)
    }

    /// The support of a chip over ICSP: the same rules, where the catalog
    /// allows in-circuit programming and the model has wiring for the
    /// chip's class. No contact check runs, so a write needs a chip ID.
    pub fn resolve_icsp(chip: &Device, profile: ModelProfile) -> Self {
        let support = Self::resolve_for(chip, profile, Connection::Icsp);
        if support.blocked.is_none() && super::icsp::guide(chip, profile.model()).is_none() {
            return Self::blocked(Blocked::Chip(NO_ICSP_WIRING), profile, Connection::Icsp);
        }
        support
    }

    fn resolve_for(chip: &Device, profile: ModelProfile, connection: Connection) -> Self {
        let mut rules = chip_job_rules(profile.model()).peekable();
        if rules.peek().is_none() {
            return Self::blocked(Blocked::Model, profile, connection);
        }
        let mut package = false;
        for rule in rules {
            match rule.matcher.match_device(chip) {
                Match::Full => {
                    if let Some(reason) = exclusions::unsupported_chip(chip, connection) {
                        return Self::blocked(Blocked::Chip(reason), profile, connection);
                    }
                    let enabled: Vec<_> = CHIP_OPERATIONS
                        .into_iter()
                        .filter(|&op| {
                            Operation::for_job(op).is_some_and(|op| rule.grants(op))
                                && chip_limit(chip, op, profile, connection).is_none()
                        })
                        .collect();
                    return Self {
                        rule: Some(rule),
                        blocked: enabled.is_empty().then_some(Blocked::Package),
                        contacts: !enabled.is_empty()
                            && connection == Connection::Socket
                            && profile.pin_check_gate_applies(chip),
                        enabled,
                        profile,
                        connection,
                    };
                }
                Match::Package => package = true,
                Match::None => {}
            }
        }
        let blocked = if package {
            Blocked::Package
        } else {
            Blocked::Family(exclusions::family_reason(chip.chip_type))
        };
        Self::blocked(blocked, profile, connection)
    }

    /// The support of a chip that is not in the bundled catalog.
    pub fn unmatched(profile: ModelProfile) -> Self {
        let blocked = if model_is_qualified(profile.model()) {
            Blocked::Family(UNSUPPORTED_FAMILY)
        } else {
            Blocked::Model
        };
        Self::blocked(blocked, profile, Connection::Socket)
    }

    fn blocked(blocked: Blocked, profile: ModelProfile, connection: Connection) -> Self {
        Self {
            rule: None,
            blocked: Some(blocked),
            enabled: Vec::new(),
            contacts: false,
            profile,
            connection,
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
            chip_limit(chip, operation, self.profile, self.connection)
                .unwrap_or(UNSUPPORTED_OPERATION)
        } else {
            UNSUPPORTED_OPERATION
        }
    }

    /// Whether a placement, direct or on an adapter, is shown: only where an
    /// operation is enabled.
    pub fn shows_placement(&self) -> bool {
        !self.enabled.is_empty() && self.connection == Connection::Socket
    }

    /// Direct ZIF placement, offered only where an operation is enabled and
    /// the chip sits in the socket without an adapter.
    pub fn placement(&self, chip: &Device, profile: ModelProfile) -> Option<ZifPlacement> {
        if !self.shows_placement() {
            return None;
        }
        package::direct_placement(chip, profile)
    }
}

/// Whether Program and Erase clear this chip's write protection first: the
/// software data protection of byte-wide parallel EEPROMs (the 28C family)
/// and the block protection bits in the status register of SPI NOR flash
/// (protocol `0x03`). Other families, such as parallel NOR flash, protect
/// blocks in ways the programmer's unprotect command is not known to clear.
pub fn clears_write_protection(chip: &Device) -> bool {
    chip.chip_type == ChipType::Memory as u32
        && matches!(chip.protocol_id, 0x03 | 0x07 | 0x0a | 0x0d)
        && !chip.flags.custom_protocol
        && chip.flags.data_org == DataOrg::Bytes
        && chip.flags.off_protect_before
}

/// Why the job engine cannot run this operation on this chip, whatever the
/// tier, or `None` when it can.
fn chip_limit(
    chip: &Device,
    operation: JobOperation,
    profile: ModelProfile,
    connection: Connection,
) -> Option<&'static str> {
    // In the socket a write needs the contact gate; over ICSP, where none
    // runs, the chip ID check that every write makes there.
    let write_gate = |socket_reason| match connection {
        Connection::Socket => (!profile.pin_check_gate_applies(chip)).then_some(socket_reason),
        Connection::Icsp => (!chip.flags.has_chip_id).then_some(NO_ID_OVER_ICSP),
    };
    let logic = chip.chip_type == ChipType::Logic as u32;
    if logic || operation == JobOperation::LogicTest {
        // Logic ICs have no memory; only they run test vectors.
        return (!(logic && operation == JobOperation::LogicTest)).then_some(UNSUPPORTED_OPERATION);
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
        return (!runs).then_some(UNSUPPORTED_OPERATION);
    }
    match operation {
        JobOperation::ReadId => (!chip.flags.has_chip_id).then_some(NO_CHIP_ID),
        JobOperation::Program | JobOperation::Erase => {
            // Program runs without its erase step on such a chip: serial
            // EEPROMs overwrite in place, and a UV EPROM must be blank.
            if operation == JobOperation::Erase && !chip.flags.can_erase {
                Some(NO_ELECTRICAL_ERASE)
            } else if (chip.flags.off_protect_before || chip.flags.protect_after)
                && !clears_write_protection(chip)
            {
                Some(WRITE_PROTECTION)
            } else if chip.blank_value != 0xff {
                Some(UNSUPPORTED_OPERATION)
            } else {
                write_gate(NO_PIN_CHECK)
            }
        }
        JobOperation::Read | JobOperation::BlankCheck | JobOperation::Verify => None,
        JobOperation::ReadConfig | JobOperation::WriteConfig
            if crate::mcu_config::layout(chip).is_none() =>
        {
            Some(NO_CONFIGURATION)
        }
        JobOperation::ReadConfig => None,
        // A write needs the same gate as Program and Erase.
        JobOperation::WriteConfig => write_gate(NO_PIN_CHECK_CONFIG),
        // Offered by `ChipSupport::resolve` from the other operations.
        JobOperation::CheckContacts => Some(UNSUPPORTED_OPERATION),
        // Answered for every chip above.
        JobOperation::LogicTest => Some(UNSUPPORTED_OPERATION),
    }
}
