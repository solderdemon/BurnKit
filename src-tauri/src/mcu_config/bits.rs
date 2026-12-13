//! The named bits of AVR fuse words, from `avr_fuse_bits.json`, and of
//! AT89 (8051) fuse bytes, from `at89_fuse_bits.json`; the risk of changing
//! each of them, and the risk of a change to named bits.

use std::{collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

use super::ConfigRisk;

/// One named field of a configuration word: a single bit, or several bits
/// that share a name (CKSEL3…CKSEL0 as `CKSEL`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigBit {
    pub name: String,
    pub mask: u16,
    pub risk: Option<ConfigRisk>,
}

#[derive(Deserialize)]
struct Table {
    /// Per source layout (avr-libc header, avrdude part, or datasheet), per
    /// fuse word: the bit names, bit 7 first.
    layouts: HashMap<String, HashMap<String, Vec<Option<String>>>>,
    /// Catalog part name to layout.
    parts: HashMap<String, String>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(include_str!("avr_fuse_bits.json")).expect("valid AVR fuse bit table")
});

static AT89_TABLE: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(include_str!("at89_fuse_bits.json")).expect("valid AT89 fuse bit table")
});

/// The named bits of an AVR fuse word, within the bits the catalog says the
/// word uses. `None` where the part or the word is not in the table.
pub fn avr_fuse_bits(chip_name: &str, word: &str, mask: u16) -> Option<Vec<ConfigBit>> {
    table_bits(&TABLE, chip_name, word, mask)
}

/// The named bits of an AT89 fuse byte, as `avr_fuse_bits`.
pub fn at89_fuse_bits(chip_name: &str, word: &str, mask: u16) -> Option<Vec<ConfigBit>> {
    table_bits(&AT89_TABLE, chip_name, word, mask)
}

fn table_bits(table: &Table, chip_name: &str, word: &str, mask: u16) -> Option<Vec<ConfigBit>> {
    let layout = table.layouts.get(table.parts.get(&part_name(chip_name))?)?;
    Some(group(layout.get(word)?, mask))
}

/// The part a catalog name stands for, without its package or mode
/// (`ATMEGA328P@DIP28` and `PIC18F46K22(ICSP)` as `ATMEGA328P`, `PIC18F46K22`).
pub(super) fn part_name(chip_name: &str) -> String {
    chip_name
        .split(['@', '('])
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase()
}

/// Joins the bits that differ only in a trailing index (`SUT1`, `SUT0`),
/// in order from bit 7. A name with a single bit keeps its digits
/// (`CKDIV8`).
fn group(names: &[Option<String>], mask: u16) -> Vec<ConfigBit> {
    let bits = names.iter().enumerate().filter_map(|(index, name)| {
        let bit = 1u16 << (names.len() - 1 - index);
        name.as_deref()
            .filter(|_| bit & mask != 0)
            .map(|name| (name, bit))
    });
    let base = |name: &str| {
        name.trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned()
    };
    let mut counts = HashMap::new();
    for (name, _) in bits.clone() {
        *counts.entry(base(name)).or_insert(0) += 1;
    }
    let mut fields: Vec<ConfigBit> = Vec::new();
    for (name, bit) in bits {
        let shared = base(name);
        let name = if counts[&shared] > 1 {
            shared
        } else {
            name.to_owned()
        };
        match fields.iter_mut().find(|field| field.name == name) {
            Some(field) => field.mask |= bit,
            None => fields.push(ConfigBit {
                risk: bit_risk(&name),
                name,
                mask: bit,
            }),
        }
    }
    fields
}

/// RSTDISBL, SPIEN, and DWEN can each end serial programming, as can
/// SERIALPRG on the AT89; a reserved bit is not known to be safe. The clock
/// bits, RCEN on the AT90S1200, and X2 on the AT89S8253 can select a source
/// or a speed the socket does not provide. The AT89S8253's USERROWPRG only
/// guards its user row. Brown-out, boot, watchdog, EEPROM, debug, and
/// compatibility bits leave the chip programmable.
fn bit_risk(name: &str) -> Option<ConfigRisk> {
    match name {
        "RSTDISBL" | "SPIEN" | "DWEN" | "SERIALPRG" | "RESERVED" => {
            Some(ConfigRisk::ProgrammingAccess)
        }
        "CKSEL" | "CLKSEL" | "SUT_CKSEL" | "CKOPT" | "PLLCK" | "INTCAP" | "RCEN" | "X2" => {
            Some(ConfigRisk::ClockSource)
        }
        _ => None,
    }
}

/// The more severe of two risks: lock bits, then programming access, then
/// the clock source.
pub fn worse(a: Option<ConfigRisk>, b: Option<ConfigRisk>) -> Option<ConfigRisk> {
    let rank = |risk: Option<ConfigRisk>| match risk {
        None => 0,
        Some(ConfigRisk::ClockSource) => 1,
        Some(ConfigRisk::ProgrammingAccess) => 2,
        Some(ConfigRisk::LockBits) => 3,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// The risk of changing `changed` bits of a word with named `bits`: that of
/// the named bits it touches, and programming access for any bit the table
/// does not name.
pub fn change_risk(bits: &[ConfigBit], changed: u16) -> Option<ConfigRisk> {
    let named = bits.iter().fold(0, |mask, bit| mask | bit.mask);
    let unnamed = (changed & !named != 0).then_some(ConfigRisk::ProgrammingAccess);
    bits.iter()
        .filter(|bit| bit.mask & changed != 0)
        .fold(unnamed, |risk, bit| worse(risk, bit.risk))
}

#[cfg(test)]
pub(super) fn table_parts() -> Vec<String> {
    TABLE.parts.keys().cloned().collect()
}

#[cfg(test)]
pub(super) fn table_layouts_are_complete() -> bool {
    [&*TABLE, &*AT89_TABLE].iter().all(|table| {
        table
            .parts
            .values()
            .all(|layout| table.layouts.contains_key(layout))
            && table
                .layouts
                .values()
                .flat_map(|words| words.values())
                .all(|names| names.len() == 8)
    })
}
