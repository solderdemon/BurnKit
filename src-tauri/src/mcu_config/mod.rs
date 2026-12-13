//! The configuration of an MCU: its fuse words, user IDs, and lock bits,
//! by the names the catalog gives them, and the plan of a write.
//!
//! The catalog names whole words (`lfuse`, `hfuse`, `word1`, `lock`), not
//! their bits. Where the AVR or AT89 fuse bit table or the PIC configuration table
//! names a word's bits, the risk of a change is judged by the bits it
//! changes; elsewhere per word.

mod bits;
mod io;
mod pic_bits;
#[cfg(test)]
mod tests;

use minipro_core::{
    device::{ChipConfig, ChipType, Device},
    operations::{fuse_element_size, uid_element_size},
};
use serde::{Deserialize, Serialize};

pub use bits::ConfigBit;
pub use io::{read, write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigSection {
    Fuse,
    UserId,
    Lock,
}

/// Why changing a word can leave the chip unprogrammable in the socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigRisk {
    /// Lock bits block reading and writing until a chip erase, and for
    /// good on a chip without one.
    LockBits,
    /// The word holds bits such as RSTDISBL, SPIEN, DWEN, code
    /// protection, or MCLRE.
    ProgrammingAccess,
    /// The word selects the clock; a source the socket does not provide
    /// stops programming.
    ClockSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigField {
    pub name: String,
    pub section: ConfigSection,
    /// The bits of the word that the chip uses.
    pub mask: u16,
    /// The factory value, where the catalog gives one.
    pub default: Option<u16>,
    /// Hex digits of the word: 2 for a byte, 4 for a PIC word.
    pub digits: u8,
    /// The risk of the word: the worst of its bits where they are named.
    pub risk: Option<ConfigRisk>,
    /// The named bits of the word, bit 7 first; empty where unknown.
    pub bits: Vec<ConfigBit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigValue {
    pub name: String,
    pub value: u16,
}

/// A Write Config request: the values the user saw, the words to change,
/// and the confirmation of changes that can block programming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigWrite {
    pub observed: Vec<ConfigValue>,
    pub proposed: Vec<ConfigValue>,
    #[serde(default)]
    pub access_risk_confirmed: bool,
}

/// One word a write changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub section: ConfigSection,
    pub mask: u16,
    pub from: u16,
    pub to: u16,
    pub risk: Option<ConfigRisk>,
}

pub const NO_CHANGES: &str = "The proposed configuration matches the chip.";
pub const ACCESS_RISK_UNCONFIRMED: &str =
    "Confirm the settings that can block programming before writing.";
pub const OBSERVED_INCOMPLETE: &str = "Read the configuration before writing it.";
pub const UNKNOWN_FIELD: &str = "The proposed configuration names a word this chip does not have.";
pub const VALUE_TOO_WIDE: &str = "A proposed value is wider than its word.";
pub const STALE_OBSERVED: &str =
    "The configuration on the chip differs from the values shown. Read it again.";

/// The configuration words of an MCU, in the library's order: fuses, user
/// IDs, then locks. `None` for a chip without any.
pub fn layout(chip: &Device) -> Option<Vec<ConfigField>> {
    if chip.chip_type != ChipType::Mcu as u32 {
        return None;
    }
    let Some(ChipConfig::Mcu(config)) = &chip.config else {
        return None;
    };
    let element = fuse_element_size(&config.name);
    let digits = (element * 2) as u8;
    let word_mask = if element == 1 { 0xff } else { 0xffff };
    let family = config.name.split('_').next().unwrap_or_default();
    let has_hfuse = config.fuses.iter().any(|field| field.name == "hfuse");
    let mut fields: Vec<ConfigField> = config
        .fuses
        .iter()
        .map(|field| {
            let mask = field.mask & word_mask;
            let bits = match family {
                "avr" | "at90" => bits::avr_fuse_bits(&chip.name, &field.name, mask),
                "at89" => bits::at89_fuse_bits(&chip.name, &field.name, mask),
                "pic" => pic_bits::pic_config_bits(&chip.name, &field.name, mask),
                _ => None,
            }
            .unwrap_or_default();
            let risk = if bits.is_empty() {
                fuse_risk(family, &field.name, has_hfuse)
            } else {
                bits::change_risk(&bits, mask)
            };
            ConfigField {
                name: field.name.clone(),
                section: ConfigSection::Fuse,
                mask,
                default: Some(field.default & word_mask),
                digits,
                risk,
                bits,
            }
        })
        .collect();
    let uid_element = uid_element_size(chip);
    let uid_mask = chip.compare_mask & if uid_element == 1 { 0xff } else { 0xffff };
    fields.extend((0..config.num_uids).map(|index| ConfigField {
        name: format!("user_id{index}"),
        section: ConfigSection::UserId,
        mask: uid_mask,
        default: None,
        digits: (uid_element * 2) as u8,
        risk: None,
        bits: Vec::new(),
    }));
    fields.extend(config.locks.iter().map(|field| ConfigField {
        name: field.name.clone(),
        section: ConfigSection::Lock,
        mask: field.mask & word_mask,
        default: Some(field.default & word_mask),
        digits,
        risk: Some(ConfigRisk::LockBits),
        bits: Vec::new(),
    }));
    (!fields.is_empty()).then_some(fields)
}

/// The risk of a fuse word. AVR `hfuse` holds RSTDISBL, SPIEN, and DWEN,
/// and `lfuse` the clock source, except on parts with a single fuse byte,
/// where it holds both. `efuse` holds brown-out and self-programming bits.
/// PIC words hold code protection, MCLRE, and the oscillator; AT89 and AT90
/// fuse bytes hold the ISP enable. Unknown families count as risky.
fn fuse_risk(family: &str, name: &str, has_hfuse: bool) -> Option<ConfigRisk> {
    match (family, name) {
        ("avr", "efuse") => None,
        ("avr", "lfuse") if has_hfuse => Some(ConfigRisk::ClockSource),
        _ => Some(ConfigRisk::ProgrammingAccess),
    }
}

/// The risk of changing a word from one value to another: that of the bits
/// that change where the word's bits are named, else the word's own.
pub fn change_risk(field: &ConfigField, from: u16, to: u16) -> Option<ConfigRisk> {
    if field.bits.is_empty() {
        return field.risk;
    }
    bits::change_risk(&field.bits, (from ^ to) & field.mask)
}

/// Whether two values of a word agree in the bits the chip uses.
pub fn same(mask: u16, a: u16, b: u16) -> bool {
    (a ^ b) & mask == 0
}

/// The words a write changes. The observed values must cover every word;
/// the proposed ones name only words of this chip, within their width.
pub fn plan(fields: &[ConfigField], write: &ConfigWrite) -> Result<Vec<Change>, &'static str> {
    if write
        .proposed
        .iter()
        .any(|value| !fields.iter().any(|field| field.name == value.name))
    {
        return Err(UNKNOWN_FIELD);
    }
    let mut changes = Vec::new();
    for field in fields {
        let from = find(&write.observed, &field.name).ok_or(OBSERVED_INCOMPLETE)?;
        let Some(to) = find(&write.proposed, &field.name) else {
            continue;
        };
        if field.digits == 2 && to > 0xff {
            return Err(VALUE_TOO_WIDE);
        }
        if !same(field.mask, from, to) {
            changes.push(Change {
                name: field.name.clone(),
                section: field.section,
                mask: field.mask,
                from,
                to,
                risk: change_risk(field, from, to),
            });
        }
    }
    if changes.is_empty() {
        return Err(NO_CHANGES);
    }
    if changes.iter().any(|change| change.risk.is_some()) && !write.access_risk_confirmed {
        return Err(ACCESS_RISK_UNCONFIRMED);
    }
    Ok(changes)
}

/// The values the library writes: every fuse and lock word, the changed
/// ones proposed and the rest as observed. User IDs go with them only when
/// one of them changes, since the library writes that section whole.
pub fn values_to_write(
    fields: &[ConfigField],
    observed: &[ConfigValue],
    changes: &[Change],
) -> Vec<ConfigValue> {
    let user_ids = changes
        .iter()
        .any(|change| change.section == ConfigSection::UserId);
    fields
        .iter()
        .filter(|field| user_ids || field.section != ConfigSection::UserId)
        .filter_map(|field| {
            let value = changes
                .iter()
                .find(|change| change.name == field.name)
                .map(|change| change.to)
                .or_else(|| find(observed, &field.name))?;
            Some(ConfigValue {
                name: field.name.clone(),
                value,
            })
        })
        .collect()
}

/// Whether the chip still holds the values the user saw.
pub fn matches_observed(
    fields: &[ConfigField],
    shown: &[ConfigValue],
    current: &[ConfigValue],
) -> bool {
    fields.iter().all(
        |field| match (find(shown, &field.name), find(current, &field.name)) {
            (Some(a), Some(b)) => same(field.mask, a, b),
            _ => false,
        },
    )
}

pub fn find(values: &[ConfigValue], name: &str) -> Option<u16> {
    values
        .iter()
        .find(|value| value.name == name)
        .map(|value| value.value)
}
