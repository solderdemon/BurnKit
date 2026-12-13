//! The named fields of PIC configuration words, from `pic_config_bits.json`
//! (generated from gputils by `tools/pic-config-bits`), and the risk of
//! changing each of them.

use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use super::{ConfigRisk, bits::ConfigBit, bits::part_name};

#[derive(Deserialize)]
struct Table {
    /// Per gputils layout, per catalog word: `[name, mask]`, highest first.
    layouts: HashMap<String, HashMap<String, Vec<(String, String)>>>,
    /// Catalog part name to layout.
    parts: HashMap<String, String>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(include_str!("pic_config_bits.json")).expect("valid PIC config table")
});

/// The named fields of a PIC configuration word, within the bits the
/// catalog says the word uses. `None` where the part or word is unknown.
pub fn pic_config_bits(chip_name: &str, word: &str, mask: u16) -> Option<Vec<ConfigBit>> {
    let layout = TABLE.layouts.get(TABLE.parts.get(&part_name(chip_name))?)?;
    let fields = layout.get(word)?;
    Some(
        fields
            .iter()
            .filter_map(|(name, field_mask)| {
                let field_mask = u16::from_str_radix(field_mask.trim_start_matches("0x"), 16)
                    .expect("hex mask")
                    & mask;
                (field_mask != 0).then(|| ConfigBit {
                    name: name.clone(),
                    mask: field_mask,
                    risk: field_risk(name),
                })
            })
            .collect(),
    )
}

/// Code, data, and write protection block reading or writing until a bulk
/// erase, like lock bits. MCLRE and LVP change how the chip enters
/// programming, and MODE can move code to external memory. The oscillator
/// fields select the clock source. Every other field gputils names
/// (watchdog, brown-out, power-up timer, debug, pin multiplexing, PLL and
/// dividers, boot block size, deep sleep) leaves the chip programmable; a
/// name not listed here is not known to be safe.
fn field_risk(name: &str) -> Option<ConfigRisk> {
    classify(name).unwrap_or(Some(ConfigRisk::ProgrammingAccess))
}

/// The risk of a field gputils names, or `None` for a name not reviewed.
fn classify(name: &str) -> Option<Option<ConfigRisk>> {
    let protection = ["CP", "WRT", "EBTR"]
        .iter()
        .any(|prefix| name.strip_prefix(prefix).is_some_and(is_block_suffix))
        || matches!(name, "CPD" | "CPDF" | "WPCFG" | "WPEND" | "WPFP" | "WPDIS");
    if protection {
        return Some(Some(ConfigRisk::LockBits));
    }
    Some(match name {
        "MCLRE" | "LVP" | "MODE" => Some(ConfigRisk::ProgrammingAccess),
        "FOSC" | "FOSC2" | "OSC" => Some(ConfigRisk::ClockSource),
        "DEBUG" | "IESO" | "FCMEN" | "WDTPS" | "STVREN" | "STVR" | "XINST" | "CCP2MX"
        | "CCP2MUX" | "CCP3MX" | "CCPMX" | "ECCPMX" | "P2BMX" | "T3CMX" | "PMPMX" | "WDTEN"
        | "WDTE" | "WDT" | "BOREN" | "BORV" | "BOR" | "BOR4V" | "BORSEN" | "BODENV" | "PWRTE"
        | "PWRT" | "PWRTEN" | "PBADEN" | "CPUDIV" | "PLLDIV" | "PLLEN" | "PLLCFG" | "USBDIV"
        | "VREGEN" | "LPT1OSC" | "WAIT" | "BW" | "EASHFT" | "MSSPMSK" | "MSSP7B_EN" | "T1DIG"
        | "BBSIZ" | "DSWDTPS" | "DSWDTEN" | "DSBOREN" | "DSWDTOSC" | "RTCOSC" | "RTCSOSC"
        | "IOL1WAY" | "IOSCFS" | "IOFSCS" | "OSCS" | "ICPRT" | "WURE" | "MCPU" | "CLKOUTEN"
        | "FSCM" | "PRICLKEN" | "HFOFST" => None,
        _ => return None,
    })
}

/// The block part of a protection field: nothing, a digit, or B, C, or D
/// (boot block, configuration, data EEPROM).
fn is_block_suffix(suffix: &str) -> bool {
    suffix.is_empty()
        || suffix.chars().all(|c| c.is_ascii_digit())
        || matches!(suffix, "B" | "C" | "D")
}

#[cfg(test)]
pub(super) fn table_parts() -> Vec<String> {
    TABLE.parts.keys().cloned().collect()
}

/// The field names of the table that have no reviewed risk.
#[cfg(test)]
pub(super) fn unreviewed_fields() -> Vec<String> {
    let mut names: Vec<String> = TABLE
        .layouts
        .values()
        .flat_map(|words| words.values().flatten())
        .map(|(name, _)| name.clone())
        .filter(|name| classify(name).is_none())
        .collect();
    names.sort();
    names.dedup();
    names
}
