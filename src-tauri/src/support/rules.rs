//! The support-tier rules in `tiers.json` and how a rule matches a catalog
//! entry: from the name alone, to decide whether a chip needs its record,
//! and from the full device record, which decides the tier.

use crate::jobs::JobOperation;
use minipro_core::{device::Device, device::ProgrammerModel};
use serde::{Deserialize, Deserializer, Serialize, de::Error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SupportTier {
    Verified,
    Experimental,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    ReadId,
    Read,
    BlankCheck,
    Verify,
    Program,
    Erase,
    SramTest,
    LogicTest,
    ReadConfig,
    WriteConfig,
}

impl Operation {
    /// The rule operation that grants a chip job. The contact check has
    /// none: it follows from the operations a rule grants.
    pub fn for_job(operation: JobOperation) -> Option<Self> {
        Some(match operation {
            JobOperation::ReadId => Self::ReadId,
            JobOperation::Read => Self::Read,
            JobOperation::BlankCheck => Self::BlankCheck,
            JobOperation::Verify => Self::Verify,
            JobOperation::Program => Self::Program,
            JobOperation::Erase => Self::Erase,
            JobOperation::LogicTest => Self::LogicTest,
            JobOperation::ReadConfig => Self::ReadConfig,
            JobOperation::WriteConfig => Self::WriteConfig,
            JobOperation::CheckContacts => return None,
        })
    }
}

/// The hardware record behind a Verified rule.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub firmware: String,
    pub part: String,
    pub package: String,
    pub adapter: String,
    pub date: String,
    pub record: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    #[serde(deserialize_with = "model")]
    pub model: ProgrammerModel,
    #[serde(rename = "match")]
    pub matcher: Matcher,
    pub tier: SupportTier,
    pub operations: Vec<Operation>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
    /// A protocol-family default: it applies only where no other rule
    /// matches, and its writes follow the library's write sequence.
    #[serde(default)]
    pub family_default: bool,
}

impl Rule {
    pub fn grants(&self, operation: Operation) -> bool {
        self.operations.contains(&operation)
    }

    pub fn grants_chip_jobs(&self) -> bool {
        self.operations.iter().any(|&op| op != Operation::SramTest)
    }
}

/// Either `part` (an exact catalog name) or `chipType` with `protocols` (a
/// protocol family, optionally narrowed by name prefixes) identifies the chip.
/// The remaining fields constrain the package.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Matcher {
    part: Option<String>,
    chip_type: Option<u32>,
    #[serde(default, deserialize_with = "hex_list")]
    protocols: Vec<u32>,
    #[serde(default)]
    name_prefixes: Vec<String>,
    /// Whether catalog names with an `@package` suffix match.
    #[serde(default)]
    package_variants: bool,
    pins: Option<u8>,
    adapter: Option<u8>,
    #[serde(default, deserialize_with = "hex_option")]
    chip_id: Option<u32>,
    code_bytes: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// The rule applies.
    Full,
    /// The part or family matches, but this package is not covered.
    Package,
    None,
}

/// The protocol ID as the catalog lists it. The device record keeps only
/// the low byte and a flag for the custom-protocol bit, so a custom protocol
/// such as `0x80000001` (bipolar PROMs) must not read as protocol `0x01`.
pub fn device_protocol(chip: &Device) -> u32 {
    const CUSTOM_PROTOCOL: u32 = 0x8000_0000;
    let custom = if chip.flags.custom_protocol {
        CUSTOM_PROTOCOL
    } else {
        0
    };
    u32::from(chip.protocol_id) | custom
}

fn base_name(name: &str) -> &str {
    name.split_once('@').map_or(name, |(base, _)| base)
}

impl Matcher {
    fn identifies(&self, name: &str) -> bool {
        let base = base_name(name);
        match &self.part {
            Some(part) => base == part,
            None => {
                self.name_prefixes.is_empty()
                    || self
                        .name_prefixes
                        .iter()
                        .any(|prefix| base.starts_with(prefix.as_str()))
            }
        }
    }

    fn in_family(&self, chip_type: u32, protocol_id: u32) -> bool {
        self.chip_type.is_none_or(|expected| expected == chip_type)
            && (self.protocols.is_empty() || self.protocols.contains(&protocol_id))
    }

    fn package_name_fits(&self, name: &str) -> bool {
        self.package_variants || !name.contains('@')
    }

    fn package_fits(&self, chip: &Device) -> bool {
        self.pins
            .is_none_or(|pins| pins == chip.package_details.pin_count)
            && self
                .adapter
                .is_none_or(|adapter| adapter == chip.package_details.adapter)
            && self
                .chip_id
                .is_none_or(|id| chip.flags.has_chip_id && chip.chip_id == id)
            && self
                .code_bytes
                .is_none_or(|bytes| bytes == chip.code_memory_bytes())
    }

    /// Matches from the catalog name alone; the family is not yet known.
    pub fn match_name(&self, name: &str) -> Match {
        if !self.identifies(name) {
            Match::None
        } else if !self.package_name_fits(name) {
            Match::Package
        } else {
            Match::Full
        }
    }

    pub fn match_device(&self, chip: &Device) -> Match {
        if !self.in_family(chip.chip_type, device_protocol(chip)) {
            return Match::None;
        }
        match self.match_name(&chip.name) {
            Match::Full if !self.package_fits(chip) => Match::Package,
            result => result,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TierFile {
    #[serde(rename = "description")]
    _description: String,
    rules: Vec<Rule>,
}

pub fn parse(json: &str) -> Result<Vec<Rule>, String> {
    let file: TierFile = serde_json::from_str(json).map_err(|error| error.to_string())?;
    for (index, rule) in file.rules.iter().enumerate() {
        validate(rule).map_err(|error| format!("rule {}: {error}", rule.id))?;
        if file.rules[..index].iter().any(|other| other.id == rule.id) {
            return Err(format!("rule {}: duplicate id", rule.id));
        }
    }
    Ok(file.rules)
}

fn validate(rule: &Rule) -> Result<(), String> {
    let matcher = &rule.matcher;
    match (&matcher.part, matcher.chip_type) {
        (Some(_), None) if matcher.protocols.is_empty() && matcher.name_prefixes.is_empty() => {}
        (None, Some(_)) if !matcher.protocols.is_empty() => {}
        _ => {
            return Err(
                "match either an exact part or a chip type with protocols, not both".into(),
            );
        }
    }
    if rule.operations.is_empty() {
        return Err("list at least one operation".into());
    }
    if rule.family_default
        && (rule.tier != SupportTier::Experimental
            || rule.evidence.is_some()
            || matcher.part.is_some()
            || !matcher.name_prefixes.is_empty())
    {
        return Err("a family default is an experimental protocol-family rule".into());
    }
    match (rule.tier, &rule.evidence) {
        (SupportTier::Unavailable, _) => Err("entries without a rule are unavailable".into()),
        (SupportTier::Verified, None) => Err("verified rules need evidence".into()),
        (SupportTier::Verified, Some(evidence)) => validate_evidence(evidence),
        (SupportTier::Experimental, _) => Ok(()),
    }
}

fn validate_evidence(evidence: &Evidence) -> Result<(), String> {
    let fields = [
        &evidence.firmware,
        &evidence.part,
        &evidence.package,
        &evidence.adapter,
        &evidence.date,
        &evidence.record,
    ];
    if fields.iter().any(|field| field.trim().is_empty()) {
        return Err("evidence fields must not be empty".into());
    }
    let date = evidence.date.as_bytes();
    let iso_date = date.len() == 10
        && date.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !iso_date {
        return Err("evidence date must be YYYY-MM-DD".into());
    }
    if !evidence.record.starts_with("docs/") || !evidence.record.contains(".md#") {
        return Err("evidence record must link to a section of a file in docs/".into());
    }
    Ok(())
}

fn model<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ProgrammerModel, D::Error> {
    use ProgrammerModel::*;
    let name = String::deserialize(deserializer)?;
    [Tl866a, Tl866cs, Tl866iiPlus, T48, T56, T76]
        .into_iter()
        .find(|model| model.to_string() == name)
        .ok_or_else(|| D::Error::custom(format!("unknown programmer model {name}")))
}

fn parse_hex<E: Error>(text: &str) -> Result<u32, E> {
    text.strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| E::custom(format!("expected a 0x-prefixed hex value, found {text}")))
}

fn hex_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u32>, D::Error> {
    Vec::<String>::deserialize(deserializer)?
        .iter()
        .map(|text| parse_hex(text))
        .collect()
}

fn hex_option<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| parse_hex(&text))
        .transpose()
}
