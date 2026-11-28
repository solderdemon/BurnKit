//! The T48 memory family default: what it opens, what keeps precedence over
//! it, and what stays Unavailable.

use super::tests::{OTHER_MODELS, T48_CATALOG, enabled, listed_support, t48};
use super::*;
use crate::{jobs::JobOperation, model_profile::ModelProfile};
use chip::{NO_ELECTRICAL_ERASE, NO_PIN_CHECK, WRITE_PROTECTION};
use minipro_core::device::{ChipType, DataOrg};

fn chip(name: &str) -> Device {
    find(name, ProgrammerModel::T48).unwrap()
}

/// The protocol families the default rule lists.
fn default_protocols() -> Vec<u32> {
    let rule = RULES.iter().find(|rule| rule.family_default).unwrap();
    let mut memory = chip("SST39SF010A");
    (0..=0xff)
        .filter(|&protocol| {
            memory.protocol_id = protocol;
            rule.matcher.match_device(&memory) == Match::Full
        })
        .map(u32::from)
        .collect()
}

#[test]
fn the_family_default_opens_read_only_operations_and_gates_writes() {
    use JobOperation::*;
    // Parallel flash without write protection: every operation, and the
    // destructive ones need the acknowledgement.
    assert_eq!(
        enabled("SST39SF010A", t48()),
        [ReadId, Read, BlankCheck, Verify, Program, Erase]
    );
    let flash = chip("SST39SF010A");
    let support = ChipSupport::resolve(&flash, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(support.summary().acknowledge_destructive());
    assert!(support.summary().evidence.is_none());
    assert!(support.needs_acknowledgement(Program));
    assert!(support.needs_acknowledgement(Erase));
    assert!(!support.needs_acknowledgement(Read));
    assert!(support.allows(CheckContacts));

    // SPI flash with write protection: read-only.
    let spi = chip("W25Q64FV");
    let support = ChipSupport::resolve(&spi, t48());
    assert_eq!(
        enabled("W25Q64FV", t48()),
        [ReadId, Read, BlankCheck, Verify]
    );
    assert_eq!(support.reason(&spi, Program), WRITE_PROTECTION);
    assert_eq!(support.reason(&spi, Erase), WRITE_PROTECTION);

    // An I²C EEPROM and a UV EPROM have no electrical erase.
    for (name, id) in [("AT24C256", false), ("M27C256B@DIP28", true)] {
        let part = chip(name);
        let support = ChipSupport::resolve(&part, t48());
        assert_eq!(
            support.summary().tier(),
            SupportTier::Experimental,
            "{name}"
        );
        assert_eq!(support.allows(ReadId), id, "{name}");
        assert!(support.allows(Read) && support.allows(BlankCheck) && support.allows(Verify));
        assert_eq!(
            support.reason(&part, Program),
            NO_ELECTRICAL_ERASE,
            "{name}"
        );
    }
    assert_eq!(
        ChipSupport::resolve(&chip("AT24C256"), t48()).reason(&chip("AT24C256"), ReadId),
        NO_CHIP_ID
    );
}

#[test]
fn destructive_operations_need_a_pin_contact_check() {
    let mut part = chip("SST39SF010A");
    part.pin_map &= !0xff;
    let support = ChipSupport::resolve(&part, t48());
    assert!(support.allows(JobOperation::Read));
    assert!(!support.allows(JobOperation::CheckContacts));
    assert_eq!(support.reason(&part, JobOperation::Erase), NO_PIN_CHECK);
}

#[test]
fn explicit_rules_take_precedence_over_the_family_default() {
    let flash = ChipSupport::resolve(&chip("SST39SF040"), t48());
    assert_eq!(flash.summary().tier(), SupportTier::Verified);
    assert!(!flash.summary().acknowledge_destructive());
    assert!(!flash.family_default());
    let pld = ChipSupport::resolve(&chip("ATF22V10C"), t48());
    assert_eq!(pld.summary().tier(), SupportTier::Experimental);
    assert!(!pld.needs_acknowledgement(JobOperation::Program));

    // The PLCC package is outside the Verified rule, so the default applies.
    let plcc = chip("SST39SF040@PLCC32");
    let support = ChipSupport::resolve(&plcc, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(support.needs_acknowledgement(JobOperation::Erase));
    assert_eq!(adapter_package(&plcc, t48()).as_deref(), Some("PLCC32"));
    assert!(support.placement(&plcc, t48()).is_none());
    assert_eq!(socket_position(&plcc, t48(), 1), None);

    // Family defaults rank after every other rule, whatever the file order.
    let first_default = RULES.iter().position(|rule| rule.family_default).unwrap();
    assert!(
        RULES[first_default..]
            .iter()
            .all(|rule| rule.family_default)
    );
}

#[test]
fn adapter_packages_show_the_catalog_package_instead_of_a_placement() {
    let direct = chip("W25Q64FV");
    assert_eq!(adapter_package(&direct, t48()), None);
    assert!(
        ChipSupport::resolve(&direct, t48())
            .placement(&direct, t48())
            .is_some()
    );
    let dip = chip("M27C256B@DIP28");
    assert_eq!(adapter_package(&dip, t48()), None);
    for (name, package) in [
        ("W25Q64FV@SOIC8", "SOIC8"),
        ("AT24C256@SOIC8", "SOIC8"),
        ("SST39SF040@PLCC32", "PLCC32"),
    ] {
        let part = chip(name);
        let support = ChipSupport::resolve(&part, t48());
        assert!(support.allows(JobOperation::Read), "{name}");
        assert_eq!(adapter_package(&part, t48()).as_deref(), Some(package));
        assert!(support.placement(&part, t48()).is_none(), "{name}");
    }
}

#[test]
fn chips_the_job_engine_cannot_run_stay_unavailable() {
    // 16-bit organisation, in a listed family and in an unlisted one.
    for name in ["ACE93C46(x16)", "AM27C1024@DIP40"] {
        let part = chip(name);
        assert_eq!(part.flags.data_org, DataOrg::Words, "{name}");
        let support = ChipSupport::resolve(&part, t48());
        assert_eq!(support.summary().tier(), SupportTier::Unavailable, "{name}");
        assert_eq!(
            support.reason(&part, JobOperation::Read),
            exclusions::WORD_MEMORY
        );
    }
    let byte_wide = chip("ACE93C46(x8)");
    assert!(ChipSupport::resolve(&byte_wide, t48()).allows(JobOperation::Read));
    // Beyond the 128 MiB image limit.
    let large = chip("GD55B02GE@WSON8");
    let support = ChipSupport::resolve(&large, t48());
    assert_eq!(support.summary().tier(), SupportTier::Unavailable);
    assert_eq!(support.summary().reason(), Some(exclusions::LARGE_MEMORY));
}

#[test]
fn the_t48_catalog_splits_into_default_entries_and_reasoned_exclusions() {
    let protocols = default_protocols();
    let mut tiers = [0usize; 3];
    let mut excluded = 0;
    for (entry, record) in T48_CATALOG.iter() {
        let summary = listed_support(entry, record.as_ref());
        tiers[summary.tier() as usize] += 1;
        let explicit = entry.name == "SST39SF040"
            || (entry.chip_type == ChipType::Pld as u32 && entry.name.starts_with("ATF"));
        if explicit {
            continue;
        }
        if entry.chip_type == ChipType::Logic as u32 {
            // The logic test rule, not the memory default.
            assert_eq!(summary.tier(), SupportTier::Experimental, "{}", entry.name);
            assert!(!summary.acknowledge_destructive(), "{}", entry.name);
            continue;
        }
        let memory = entry.chip_type == ChipType::Memory as u32;
        if memory && protocols.contains(&entry.protocol_id) {
            let record = record.as_ref().unwrap();
            if let Some(reason) = exclusions::unsupported_chip(record) {
                assert_eq!(summary.tier(), SupportTier::Unavailable, "{}", entry.name);
                assert_eq!(summary.reason(), Some(reason), "{}", entry.name);
                excluded += 1;
                continue;
            }
            assert_eq!(summary.tier(), SupportTier::Experimental, "{}", entry.name);
            assert!(summary.acknowledge_destructive(), "{}", entry.name);
            continue;
        }
        assert_eq!(summary.tier(), SupportTier::Unavailable, "{}", entry.name);
        let expected = match ChipType::try_from(entry.chip_type) {
            Ok(ChipType::Mcu) => exclusions::MCU,
            Ok(ChipType::Nand) => exclusions::NAND,
            Ok(ChipType::Emmc) => exclusions::EMMC,
            Ok(ChipType::Pld) => exclusions::PLD,
            Ok(ChipType::Sram) => exclusions::SRAM,
            Ok(ChipType::Vga) => exclusions::EDID,
            _ => summary.reason().unwrap(),
        };
        assert_eq!(summary.reason(), Some(expected), "{}", entry.name);
    }
    let [verified, experimental, unavailable] = tiers;
    eprintln!(
        "T48 catalog: {} entries, {verified} Verified, {experimental} Experimental, {unavailable} Unavailable, {excluded} in a default family but excluded",
        T48_CATALOG.len()
    );
    assert_eq!(verified, 1);
    assert_eq!(verified + experimental + unavailable, T48_CATALOG.len());
    // x16 Microwire parts and memories over 128 MiB.
    assert_eq!(excluded, 1410);
}

#[test]
fn custom_protocols_do_not_read_as_their_low_byte() {
    // Bipolar PROMs list protocol 0x80000001; the record keeps 0x01, the
    // I²C EEPROM family, and a custom-protocol flag.
    let prom = chip("82S129");
    assert_eq!(prom.protocol_id, 0x01);
    assert!(prom.flags.custom_protocol);
    let support = ChipSupport::resolve(&prom, t48());
    assert_eq!(support.summary().tier(), SupportTier::Unavailable);
    assert_eq!(support.summary().reason(), Some(UNSUPPORTED_FAMILY));
    let custom: Vec<_> = T48_CATALOG
        .iter()
        .filter(|(entry, _)| entry.protocol_id > 0xff)
        .collect();
    assert!(!custom.is_empty());
    for (entry, record) in custom {
        let record = record.as_ref().unwrap();
        assert_eq!(
            rules::device_protocol(record),
            entry.protocol_id,
            "{}",
            entry.name
        );
        assert_eq!(
            listed_support(entry, Some(record)).tier(),
            SupportTier::Unavailable,
            "{}",
            entry.name
        );
    }
}

#[test]
fn other_models_stay_disabled() {
    for model in OTHER_MODELS {
        let profile = ModelProfile::new(model);
        for name in ["SST39SF010A", "W25Q64FV", "AT24C256"] {
            let Ok(part) = find(name, model) else {
                continue;
            };
            let support = ChipSupport::resolve(&part, profile);
            assert_eq!(support.summary().tier(), SupportTier::Unavailable);
            assert_eq!(support.summary().reason(), Some(UNQUALIFIED_MODEL));
            assert!(
                [
                    JobOperation::Read,
                    JobOperation::Erase,
                    JobOperation::Program
                ]
                .iter()
                .all(|&op| !support.allows(op))
            );
        }
        let record = find("W25Q64FV", model).ok();
        assert_eq!(
            named_support(profile, "W25Q64FV", record.as_ref())
                .summary()
                .reason(),
            Some(UNQUALIFIED_MODEL)
        );
    }
}

#[test]
fn family_defaults_must_be_experimental_family_rules() {
    let file = |rule: &str| format!(r#"{{"description": "", "rules": [{rule}]}}"#);
    let family = r#""match": {"chipType": 1, "protocols": ["0x03"]}"#;
    let valid = format!(
        r#"{{"id": "a", "model": "T48", {family}, "tier": "experimental", "operations": ["read"], "familyDefault": true}}"#
    );
    assert!(rules::parse(&file(&valid)).is_ok());
    let part = r#"{"id": "a", "model": "T48", "match": {"part": "X"}, "tier": "experimental", "operations": ["read"], "familyDefault": true}"#;
    let verified = format!(
        r#"{{"id": "a", "model": "T48", {family}, "tier": "verified", "operations": ["read"], "familyDefault": true, "evidence": {{"firmware": "1", "part": "X", "package": "DIP-8", "adapter": "none", "date": "2026-11-24", "record": "docs/a.md#b"}}}}"#
    );
    for rule in [part, verified.as_str()] {
        assert!(rules::parse(&file(rule)).is_err(), "{rule}");
    }
}
