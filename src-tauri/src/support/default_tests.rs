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
    // Parallel flash without write protection: every operation, with writes
    // through the library's write sequence.
    assert_eq!(
        enabled("SST39SF010A", t48()),
        [ReadId, Read, BlankCheck, Verify, Program, Erase]
    );
    let flash = chip("SST39SF010A");
    let support = ChipSupport::resolve(&flash, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(support.family_default());
    assert!(support.summary().reason().is_none());
    assert!(support.allows(CheckContacts));

    // SPI NOR flash: its block protection is cleared before a write; one
    // without an electrical erase is programmed without it.
    assert_eq!(
        enabled("W25Q64FV", t48()),
        [ReadId, Read, BlankCheck, Verify, Program, Erase]
    );
    assert!(clears_write_protection(&chip("W25Q64FV")));
    let support = ChipSupport::resolve(&chip("AF25BC08"), t48());
    assert!(support.allows(Program) && !support.allows(Erase));

    // Other protected families stay read-only: parallel NOR flash and SPI
    // EEPROMs with block protection.
    for name in ["AM29F002B@DIP32", "AT25F512"] {
        let part = chip(name);
        let support = ChipSupport::resolve(&part, t48());
        assert!(support.allows(Read), "{name}");
        assert_eq!(support.reason(&part, Program), WRITE_PROTECTION, "{name}");
        assert_eq!(support.reason(&part, Erase), WRITE_PROTECTION, "{name}");
    }

    // Software data protection is cleared before a write on parallel
    // EEPROMs; a 28C without an electrical erase is programmed without it.
    for (name, program, erase) in [
        ("AT28C256", true, true),
        ("AT28C64B", true, true),
        ("AT28C010", true, true),
        ("AT28C256@PLCC32", true, true),
        ("CAT28C256", true, false),
        ("AT29C010A", false, false),
        ("M29F002B", false, false),
    ] {
        let support = ChipSupport::resolve(&chip(name), t48());
        assert_eq!(support.allows(Program), program, "{name}");
        assert_eq!(support.allows(Erase), erase, "{name}");
    }

    // An I²C EEPROM and a UV EPROM have no electrical erase: Program runs
    // without it.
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
        assert!(support.allows(Program), "{name}");
        assert_eq!(support.reason(&part, Erase), NO_ELECTRICAL_ERASE, "{name}");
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
    assert!(!flash.family_default());
    let pld = ChipSupport::resolve(&chip("ATF22V10C"), t48());
    assert_eq!(pld.summary().tier(), SupportTier::Verified);
    assert!(!pld.family_default());

    // The PLCC package is outside the Verified rule, so the default applies.
    let plcc = chip("SST39SF040@PLCC32");
    let support = ChipSupport::resolve(&plcc, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(support.family_default());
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
    // In-circuit only, without a socket connection.
    let part = chip("PIC18F24J10(ISP)");
    let support = ChipSupport::resolve(&part, t48());
    assert_eq!(support.summary().reason(), Some(exclusions::IN_SYSTEM));
    assert!(!support.allows(JobOperation::Read));
    // Beyond the 128 MiB image limit.
    let large = chip("GD55B02GE@WSON8");
    let support = ChipSupport::resolve(&large, t48());
    assert_eq!(support.summary().tier(), SupportTier::Unavailable);
    assert_eq!(support.summary().reason(), Some(exclusions::LARGE_MEMORY));
}

#[test]
fn word_memories_are_sized_in_bytes() {
    for (name, bytes) in [("ACE93C46(x16)", 128), ("AM27C1024@DIP40", 131_072)] {
        let part = chip(name);
        assert_eq!(part.flags.data_org, DataOrg::Words, "{name}");
        assert_eq!(part.code_memory_bytes(), bytes, "{name}");
        assert!(
            ChipSupport::resolve(&part, t48()).allows(JobOperation::Read),
            "{name}"
        );
    }
}

#[test]
fn nvram_is_read_only_and_other_device_types_are_not_written() {
    use JobOperation::*;
    assert_eq!(enabled("DS1225(RW)", t48()), [Read, Verify]);
    for (entry, record) in T48_CATALOG.iter() {
        let written = [ChipType::Memory, ChipType::Pld, ChipType::Mcu]
            .iter()
            .any(|&kind| entry.chip_type == kind as u32);
        if !written {
            let support = ChipSupport::resolve(record.as_ref().unwrap(), t48());
            assert!(!support.allows(Program), "{}", entry.name);
            assert!(!support.allows(Erase), "{}", entry.name);
        }
    }
}

#[test]
fn the_t48_catalog_splits_into_default_entries_and_reasoned_exclusions() {
    let protocols = default_protocols();
    let mut tiers = [0usize; 3];
    let mut excluded = 0;
    let mut in_circuit = 0;
    for (entry, record) in T48_CATALOG.iter() {
        let record = record.as_ref().unwrap();
        let summary = listed_support(entry, Some(record));
        tiers[summary.tier() as usize] += 1;
        let unnamed_pld = !["16V8", "16LV8", "20V8", "22V10"]
            .iter()
            .any(|family| entry.name.contains(family));
        let protocol = entry.protocol_id;
        let covered = match ChipType::try_from(entry.chip_type).unwrap() {
            ChipType::Memory => protocols.contains(&protocol) || [0x30, 0x34].contains(&protocol),
            ChipType::Mcu => (0x17..=0x25).contains(&protocol),
            ChipType::Sram => [0x07, 0x0b, 0x0e, 0x2f].contains(&protocol),
            ChipType::Pld => !unnamed_pld,
            ChipType::Logic => true,
            _ => false,
        };
        // An in-circuit-only entry resolves over ICSP, where it needs
        // wiring for its class.
        let icsp_only = record.flags.prog_support == minipro_core::device::MP_ICSP_ONLY;
        let expected = if !covered {
            Some(exclusions::family_reason(entry.chip_type))
        } else if icsp_only {
            let reason = exclusions::unsupported_chip(record, super::Connection::Icsp).or(
                super::icsp::guide(record, ProgrammerModel::T48)
                    .is_none()
                    .then_some(super::chip::NO_ICSP_WIRING),
            );
            excluded += usize::from(reason.is_some());
            in_circuit += usize::from(reason.is_none());
            reason
        } else {
            let reason = exclusions::unsupported_chip(record, super::Connection::Socket);
            excluded += usize::from(reason.is_some());
            reason
        };
        assert_eq!(summary.reason(), expected, "{}", entry.name);
    }
    let [verified, experimental, unavailable] = tiers;
    eprintln!(
        "T48 catalog: {} entries, {verified} Verified, {experimental} Experimental, {unavailable} Unavailable, {excluded} in a default family but excluded, {in_circuit} in circuit only",
        T48_CATALOG.len()
    );
    // The SST39SF040 and the 20 DIP ATF16V8 and ATF22V10 names.
    assert_eq!(verified, 21);
    assert_eq!(verified + experimental + unavailable, T48_CATALOG.len());
    // Memories over 128 MiB; the in-circuit-only microcontrollers run
    // over ICSP.
    assert_eq!(excluded, 22);
    assert_eq!(in_circuit, 120);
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

#[test]
fn the_t56_and_t76_open_the_same_families_as_experimental() {
    use JobOperation::*;
    for model in [ProgrammerModel::T56, ProgrammerModel::T76] {
        let profile = ModelProfile::new(model);
        let flash = find("SST39SF010A", model).unwrap();
        let support = ChipSupport::resolve(&flash, profile);
        assert_eq!(
            support.summary().tier(),
            SupportTier::Experimental,
            "{model}"
        );
        assert!(support.family_default());
        for operation in [ReadId, Read, BlankCheck, Verify] {
            assert!(support.allows(operation), "{model} {operation:?}");
        }
        // A write needs the contact gate, which the library runs on the
        // T76 for some chips and never on the T56.
        let gated = profile.pin_check_gate_applies(&flash);
        assert_eq!(support.allows(Program), gated, "{model}");
        if !gated {
            assert_eq!(support.reason(&flash, Program), NO_PIN_CHECK);
        }
        // The T48 profiles of PLDs, SRAMs, and logic ICs stay on the T48.
        let pld = find("ATF22V10C", model).unwrap();
        assert!(enabled_on(&pld, profile).is_empty(), "{model}");
        assert!(!model_grants(model, Operation::SramTest));
        assert!(!model_grants(model, Operation::LogicTest));
    }
    assert!(
        !ModelProfile::new(ProgrammerModel::T56)
            .pin_check_gate_applies(&find("SST39SF010A", ProgrammerModel::T56).unwrap())
    );
}

fn enabled_on(chip: &Device, profile: ModelProfile) -> Vec<JobOperation> {
    let support = ChipSupport::resolve(chip, profile);
    chip::CHIP_OPERATIONS
        .into_iter()
        .filter(|&operation| support.allows(operation))
        .collect()
}
