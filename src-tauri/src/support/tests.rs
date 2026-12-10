use super::*;
use crate::{jobs::JobOperation, model_profile::ModelProfile};
use chip::CHIP_OPERATIONS;
use minipro_core::{
    database::{DeviceListItem, list_devices_for_model},
    device::ChipType,
};
use std::{path::Path, sync::LazyLock};

pub(super) const OTHER_MODELS: [ProgrammerModel; 5] = [
    ProgrammerModel::Tl866a,
    ProgrammerModel::Tl866cs,
    ProgrammerModel::Tl866iiPlus,
    ProgrammerModel::T56,
    ProgrammerModel::T76,
];

pub(super) fn t48() -> ModelProfile {
    ModelProfile::new(ProgrammerModel::T48)
}

/// The T48 catalog list with each entry's bundled record, built once.
pub(super) static T48_CATALOG: LazyLock<Vec<(DeviceListItem, Option<Device>)>> =
    LazyLock::new(|| {
        let mut records = bundled_records(ProgrammerModel::T48).unwrap();
        list_devices_for_model(&bundled_database(), None, ProgrammerModel::T48)
            .unwrap()
            .into_iter()
            .map(|entry| {
                let record = records.remove(&entry.name.to_ascii_lowercase());
                (entry, record)
            })
            .collect()
    });

/// The support the chip picker shows for a T48 catalog entry.
pub(super) fn listed_support(entry: &DeviceListItem, record: Option<&Device>) -> SupportSummary {
    named_support(t48(), &entry.name, record).summary()
}

pub(super) fn enabled(name: &str, profile: ModelProfile) -> Vec<JobOperation> {
    let chip = find(name, ProgrammerModel::T48).unwrap();
    let support = ChipSupport::resolve(&chip, profile);
    CHIP_OPERATIONS
        .into_iter()
        .filter(|&op| support.allows(op))
        .collect()
}

#[test]
fn tier_data_parses_and_verified_rules_cite_their_hardware_record() {
    assert!(!RULES.is_empty());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for rule in RULES.iter() {
        let Some(evidence) = &rule.evidence else {
            assert_ne!(rule.tier, SupportTier::Verified, "{}", rule.id);
            continue;
        };
        assert!(
            [
                &evidence.firmware,
                &evidence.part,
                &evidence.package,
                &evidence.adapter,
                &evidence.date,
                &evidence.record,
            ]
            .iter()
            .all(|field| !field.is_empty()),
            "{}",
            rule.id
        );
        let (file, anchor) = evidence.record.split_once('#').unwrap();
        let record = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|error| panic!("{}: {file}: {error}", rule.id));
        let headings: Vec<String> = record
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .map(|heading| {
                heading
                    .to_ascii_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
                    .map(|c| if c == ' ' { '-' } else { c })
                    .collect()
            })
            .collect();
        assert!(
            headings.iter().any(|heading| heading == anchor),
            "{}",
            rule.id
        );
        assert!(record.contains(&evidence.firmware), "{}", rule.id);
        assert!(record.contains(&evidence.date), "{}", rule.id);
        assert!(record.contains(&evidence.part), "{}", rule.id);
    }
}

#[test]
fn malformed_rules_are_rejected() {
    let file = |rule: &str| format!(r#"{{"description": "", "rules": [{rule}]}}"#);
    let both = r#"{"id": "a", "model": "T48", "match": {"part": "X", "chipType": 1, "protocols": ["0x01"]}, "tier": "experimental", "operations": ["read"]}"#;
    let neither = r#"{"id": "a", "model": "T48", "match": {"pins": 8}, "tier": "experimental", "operations": ["read"]}"#;
    let unproven = r#"{"id": "a", "model": "T48", "match": {"part": "X"}, "tier": "verified", "operations": ["read"]}"#;
    let partial = r#"{"id": "a", "model": "T48", "match": {"part": "X"}, "tier": "verified", "operations": ["read"], "evidence": {"firmware": "", "part": "X", "package": "DIP-8", "adapter": "none", "date": "2026-11-24", "record": "docs/a.md#b"}}"#;
    let model = r#"{"id": "a", "model": "T99", "match": {"part": "X"}, "tier": "experimental", "operations": ["read"]}"#;
    for rule in [both, neither, unproven, partial, model] {
        assert!(rules::parse(&file(rule)).is_err(), "{rule}");
    }
    let family = r#"{"id": "a", "model": "T56", "match": {"chipType": 1, "protocols": ["0x03"], "pins": 8}, "tier": "experimental", "operations": ["read"]}"#;
    assert_eq!(rules::parse(&file(family)).unwrap().len(), 1);
}

#[test]
fn explicit_rules_keep_their_operations() {
    use JobOperation::*;
    assert_eq!(
        enabled("SST39SF040", t48()),
        [ReadId, Read, BlankCheck, Verify, Program, Erase]
    );
    assert_eq!(enabled("ATF22V10C", t48()), [Read, Verify, Program, Erase]);
    for name in ["ATF750C-TEST", "628512"] {
        assert!(enabled(name, t48()).is_empty(), "{name}");
    }
    for model in OTHER_MODELS {
        for name in ["SST39SF040", "ATF22V10C", "AT28C256"] {
            assert!(
                enabled(name, ModelProfile::new(model)).is_empty(),
                "{model} {name}"
            );
        }
    }
}

#[test]
fn tiers_and_reasons_follow_the_rules() {
    let chip = |name| find(name, ProgrammerModel::T48).unwrap();
    let flash = chip("SST39SF040");
    let support = ChipSupport::resolve(&flash, t48());
    assert_eq!(support.summary().tier(), SupportTier::Verified);
    assert!(support.summary().reason().is_none());
    let pld = chip("ATF16V8B");
    let support = ChipSupport::resolve(&pld, t48());
    assert_eq!(support.summary().tier(), SupportTier::Verified);
    assert!(support.summary().reason().is_none());
    assert_eq!(
        support.reason(&pld, JobOperation::BlankCheck),
        UNSUPPORTED_OPERATION
    );

    // Only the DIP ATF16V8 and ATF22V10 have a hardware record.
    for name in ["ATF20V8B", "GAL16V8", "ATF16LV8C"] {
        let support = ChipSupport::resolve(&chip(name), t48());
        assert_eq!(
            support.summary().tier(),
            SupportTier::Experimental,
            "{name}"
        );
    }

    let variant = chip("ATF16V8B@SOIC20");
    let support = ChipSupport::resolve(&variant, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(support.placement(&variant, t48()).is_none());
    let other = chip("ATF750C-TEST");
    let support = ChipSupport::resolve(&other, t48());
    assert_eq!(support.summary().reason(), Some(exclusions::PLD));
    let support = ChipSupport::resolve(&flash, ModelProfile::new(ProgrammerModel::T56));
    assert_eq!(support.summary().tier(), SupportTier::Unavailable);
    assert_eq!(
        support.reason(&flash, JobOperation::Read),
        UNQUALIFIED_MODEL
    );
    assert!(support.placement(&flash, t48()).is_none());
    assert_eq!(
        ChipSupport::unmatched(t48()).reason(&other, JobOperation::Read),
        UNSUPPORTED_FAMILY
    );

    assert!(model_is_qualified(ProgrammerModel::T48));
    for model in OTHER_MODELS {
        assert!(!model_is_qualified(model), "{model}");
    }
}

#[test]
fn sram_test_tiers_follow_the_hardware_records() {
    for (profile, tier) in [
        ("628512", SupportTier::Verified),
        ("62256", SupportTier::Verified),
        ("6264", SupportTier::Verified),
    ] {
        let chip = find(profile, ProgrammerModel::T48).unwrap();
        assert_eq!(sram_test_support(ProgrammerModel::T48, &chip).tier(), tier);
        assert_eq!(sram_test_model(profile), Some(ProgrammerModel::T48));
        for model in OTHER_MODELS {
            assert_eq!(
                sram_test_support(model, &chip).tier(),
                SupportTier::Unavailable
            );
        }
        // SRAM test profiles grant no chip jobs.
        assert_eq!(
            ChipSupport::resolve(&chip, t48()).summary().tier(),
            SupportTier::Unavailable
        );
    }
}

/// The allowlist that the tier data replaced, kept verbatim as the oracle
/// for the entries it covered.
fn previous_allowlist(chip: &Device, operation: JobOperation) -> bool {
    let profile = t48();
    let qualified_flash = chip.name == "SST39SF040"
        && chip.package_details.pin_count == 32
        && chip.package_details.adapter == 0
        && chip.flags.has_chip_id
        && chip.chip_id == 0xBFB7
        && chip.code_memory_bytes() == 524_288;
    if operation == JobOperation::ReadId && !chip.flags.has_chip_id
        || matches!(
            operation,
            JobOperation::LogicTest | JobOperation::ReadConfig | JobOperation::WriteConfig
        )
    {
        return false;
    }
    if crate::pld::supported(chip) {
        return matches!(
            operation,
            JobOperation::Read | JobOperation::Program | JobOperation::Verify | JobOperation::Erase
        );
    }
    qualified_flash
        && (!operation.is_destructive()
            || (chip.flags.can_erase
                && chip.blank_value == 0xff
                && profile.pin_check_gate_applies(chip)))
}

/// Whether the entry was covered by the previous allowlist.
fn previous_candidate(entry: &DeviceListItem) -> bool {
    let pld = ChipType::try_from(entry.chip_type) == Ok(ChipType::Pld);
    entry.name == "SST39SF040"
        || (pld
            && entry
                .name
                .get(..3)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ATF"))
            && !entry.name.contains('@'))
}

#[test]
fn explicit_rule_entries_keep_the_previous_allowlist() {
    let mut supported = 0;
    for (entry, record) in T48_CATALOG
        .iter()
        .filter(|(entry, _)| previous_candidate(entry))
    {
        let tier = listed_support(entry, record.as_ref()).tier();
        let chip = find(&entry.name, ProgrammerModel::T48).unwrap();
        let support = ChipSupport::resolve(&chip, t48());
        assert!(!support.family_default(), "{}", entry.name);
        for op in CHIP_OPERATIONS {
            assert_eq!(
                support.allows(op),
                previous_allowlist(&chip, op),
                "{} {op:?}",
                entry.name
            );
        }
        let any = CHIP_OPERATIONS.into_iter().any(|op| support.allows(op));
        assert_eq!(
            support.placement(&chip, t48()).is_some(),
            any,
            "{}",
            entry.name
        );
        assert_eq!(tier == SupportTier::Unavailable, !any, "{}", entry.name);
        assert_eq!(
            support.allows(JobOperation::CheckContacts),
            any && t48().pin_check_gate_applies(&chip),
            "{}",
            entry.name
        );
        assert_eq!(support.summary().tier(), tier, "{}", entry.name);
        supported += usize::from(any);
    }
    // The SST39SF040 and the 27 DIP ATF profiles.
    assert_eq!(supported, 28);
}

#[test]
fn no_catalog_entry_is_supported_on_other_models() {
    for model in [ProgrammerModel::T56, ProgrammerModel::T76] {
        let catalog = list_devices_for_model(&bundled_database(), None, model).unwrap();
        let profile = ModelProfile::new(model);
        let records = bundled_records(model).unwrap();
        assert!(catalog.iter().all(|entry| {
            let record = records.get(&entry.name.to_ascii_lowercase());
            named_support(profile, &entry.name, record).summary().tier() == SupportTier::Unavailable
        }));
        assert!(!may_support(model, "SST39SF040"));
    }
}

#[test]
fn logic_ics_open_only_their_test_on_the_t48() {
    let gate = find("7400", ProgrammerModel::T48).unwrap();
    let support = ChipSupport::resolve(&gate, t48());
    assert_eq!(support.summary().tier(), SupportTier::Experimental);
    assert!(!support.family_default());
    assert!(support.allows(JobOperation::LogicTest));
    for op in CHIP_OPERATIONS
        .into_iter()
        .filter(|&op| op != JobOperation::LogicTest)
    {
        assert!(!support.allows(op), "{op:?}");
        assert_ne!(support.reason(&gate, op), "", "{op:?}");
    }
    // No pin contact map: a logic IC has no contact check.
    assert!(!support.allows(JobOperation::CheckContacts));
    // A DIP logic IC sits directly in the socket.
    assert_eq!(support.placement(&gate, t48()).unwrap().socket_pins, 40);
    // Memories never run test vectors.
    let flash = find("SST39SF040", ProgrammerModel::T48).unwrap();
    let support = ChipSupport::resolve(&flash, t48());
    assert!(!support.allows(JobOperation::LogicTest));
    assert_eq!(
        support.reason(&flash, JobOperation::LogicTest),
        UNSUPPORTED_OPERATION
    );
    // Every catalog logic IC on the T48, and none on other models.
    let logic: Vec<_> = T48_CATALOG
        .iter()
        .filter(|(entry, _)| entry.chip_type == ChipType::Logic as u32)
        .collect();
    // 289 vendored names and 30 that the generated profiles add.
    assert_eq!(logic.len(), 319);
    for (entry, record) in logic {
        let record = record.as_ref().unwrap();
        assert!(record.vector_count > 0, "{}", entry.name);
        assert!(
            ChipSupport::resolve(record, t48()).allows(JobOperation::LogicTest),
            "{}",
            entry.name
        );
    }
    for model in OTHER_MODELS {
        let support = ChipSupport::resolve(&gate, ModelProfile::new(model));
        assert_eq!(
            support.summary().tier(),
            SupportTier::Unavailable,
            "{model}"
        );
        assert!(!support.allows(JobOperation::LogicTest), "{model}");
    }
}

#[test]
fn logic_variant_suffixes_are_not_packages() {
    let open_collector = find("7405@OC", ProgrammerModel::T48).unwrap();
    assert_eq!(adapter_package(&open_collector, t48()), None);
    let support = ChipSupport::resolve(&open_collector, t48());
    assert!(support.allows(JobOperation::LogicTest));
    assert!(support.placement(&open_collector, t48()).is_some());
}
