use std::collections::BTreeMap;

use minipro_core::{
    database::list_device_records_for_model,
    device::{Device, ProgrammerModel},
};

use super::{
    DipIndex, classify,
    classify::{Package, PackageFamily},
    dip_index, guide_with,
};
use crate::{
    model_profile::ModelProfile,
    support::{bundled_database, find, package},
};

/// A suffix, the pin count field, and the expected family, pins, width, note.
type Case = (
    &'static str,
    u8,
    (PackageFamily, Option<u8>, Option<u16>, Option<&'static str>),
);

fn t48() -> ModelProfile {
    ModelProfile::new(ProgrammerModel::T48)
}

fn read(suffix: &str, pin_field: u8) -> (PackageFamily, Option<u8>, Option<u16>, Option<String>) {
    let Package {
        family,
        pins,
        width_mil,
        note,
        ..
    } = classify(suffix, pin_field);
    (family, pins, width_mil, note)
}

#[test]
fn catalog_suffixes_read_as_family_pins_width_and_note() {
    use PackageFamily::*;
    let cases: &[Case] = &[
        ("SOIC8", 8, (SmallOutline, Some(8), None, None)),
        ("SOP8-208MIL", 8, (SmallOutline, Some(8), Some(208), None)),
        ("SOP8-150", 8, (SmallOutline, Some(8), Some(150), None)),
        ("SOP-J8", 8, (SmallOutline, Some(8), None, None)),
        ("SO28", 28, (SmallOutline, Some(28), None, None)),
        (
            "SOIC16(9V)",
            16,
            (SmallOutline, Some(16), None, Some("(9V)")),
        ),
        ("WSON85X6", 8, (Leadless, Some(8), None, Some("5X6"))),
        (
            "USON8-1.5X1.5",
            8,
            (Leadless, Some(8), None, Some("1.5X1.5")),
        ),
        ("DFN8(5X6MM)", 8, (Leadless, Some(8), None, Some("(5X6MM)"))),
        ("WSON", 8, (Leadless, Some(8), None, None)),
        ("TSOP48", 0, (Tsop, Some(48), None, None)),
        (
            "TSOP32(ADP:PIN9TO1)",
            0,
            (Tsop, Some(32), None, Some("(ADP:PIN9TO1)")),
        ),
        ("PLCC32", 32, (Plcc, Some(32), None, None)),
        ("TQFP44", 57, (Qfp, Some(44), None, None)),
        // The pin count field of a BGA holds a code, not 64.
        ("BGA64(13X11)", 35, (Bga, Some(64), None, Some("(13X11)"))),
        ("BGA245X5BALL", 34, (Bga, None, None, Some("245X5BALL"))),
        ("DIP42", 42, (Dip, Some(42), None, None)),
        ("ISP", 0, (InSystem, None, None, None)),
        ("QFN64_ISP", 0, (InSystem, None, None, None)),
        ("MAP8", 8, (Unknown, None, None, None)),
        ("[LGA8]SD_ADP", 44, (Unknown, None, None, None)),
        ("16PIN", 16, (Unknown, None, None, None)),
    ];
    for &(suffix, field, (family, pins, width, note)) in cases {
        assert_eq!(
            read(suffix, field),
            (family, pins, width, note.map(str::to_owned)),
            "{suffix}"
        );
    }
}

fn records() -> Vec<Device> {
    list_device_records_for_model(&bundled_database(), ProgrammerModel::T48).unwrap()
}

#[test]
fn the_whole_t48_catalog_classifies_into_direct_a_family_or_unknown() {
    let records = records();
    let index: DipIndex = dip_index(&records, t48());
    let by_name: std::collections::HashMap<String, &Device> = records
        .iter()
        .map(|chip| (chip.name.to_ascii_uppercase(), chip))
        .collect();
    let mut buckets: BTreeMap<String, usize> = BTreeMap::new();
    let mut equivalents: BTreeMap<PackageFamily, usize> = BTreeMap::new();
    let mut unknown: BTreeMap<String, usize> = BTreeMap::new();
    for chip in &records {
        let Some(guide) = guide_with(chip, t48(), &index) else {
            assert!(package::adapter_package(chip, t48()).is_none());
            *buckets.entry("direct DIP".into()).or_default() += 1;
            continue;
        };
        let family = guide.package.family;
        *buckets.entry(format!("{family:?}")).or_default() += 1;
        match family {
            PackageFamily::Unknown => {
                *unknown
                    .entry(if guide.package.catalog.is_empty() {
                        "(no suffix)".into()
                    } else {
                        guide.package.catalog.clone()
                    })
                    .or_default() += 1
            }
            PackageFamily::InSystem => assert!(guide.package.pins.is_none(), "{}", chip.name),
            // A known family names itself and, but for one run-together
            // BGA suffix, its pin count.
            _ => {
                assert!(guide.package.name.is_some(), "{}", chip.name);
                assert!(
                    guide.package.pins.is_some() || family == PackageFamily::Bga,
                    "{}",
                    chip.name
                );
            }
        }
        if let Some(dip) = &guide.dip_equivalent {
            *equivalents.entry(family).or_default() += 1;
            // The DIP entry exists, sits directly in the socket, and is
            // drawn exactly where the adapter's DIP side goes.
            let sibling = by_name[&dip.name.to_ascii_uppercase()];
            assert!(package::adapter_package(sibling, t48()).is_none());
            assert_eq!(
                dip.placement.clone(),
                package::direct_placement(sibling, t48())
            );
            assert_eq!(sibling.protocol_id, chip.protocol_id);
            assert_eq!(sibling.variant, chip.variant);
            assert_eq!(sibling.pin_map, chip.pin_map);
            assert_eq!(Some(dip.pins), guide.package.pins);
        }
    }
    eprintln!("T48 package buckets: {buckets:?}");
    eprintln!("placements derived from a DIP equivalent: {equivalents:?}");
    eprintln!("unknown packages: {unknown:?}");
    assert_eq!(buckets.values().sum::<usize>(), records.len());
    // Placement is derived only for packages that become a DIP footprint.
    assert!(equivalents.keys().all(|family| matches!(
        family,
        PackageFamily::SmallOutline
            | PackageFamily::Tsop
            | PackageFamily::Plcc
            | PackageFamily::Leadless
            | PackageFamily::Unknown
    )));
    assert!(equivalents[&PackageFamily::SmallOutline] > 0);
}

#[test]
fn a_dip_equivalent_needs_the_same_algorithm_and_contacts() {
    let records = records();
    let index = dip_index(&records, t48());
    let soic = find("W25Q64FV@SOIC8", ProgrammerModel::T48).unwrap();
    let guide = guide_with(&soic, t48(), &index).unwrap();
    assert_eq!(guide.package.family, PackageFamily::SmallOutline);
    let dip = guide.dip_equivalent.unwrap();
    assert_eq!(dip.name, "W25Q64FV");
    assert_eq!(
        dip.placement.unwrap().chip_pin_to_socket,
        [1, 2, 3, 4, 37, 38, 39, 40]
    );

    let mut other_algorithm = soic.clone();
    other_algorithm.variant ^= 1;
    assert_eq!(
        guide_with(&other_algorithm, t48(), &index)
            .unwrap()
            .dip_equivalent,
        None
    );
    let mut other_contacts = soic.clone();
    other_contacts.pin_map ^= 1;
    assert_eq!(
        guide_with(&other_contacts, t48(), &index)
            .unwrap()
            .dip_equivalent,
        None
    );
    let mut coded = soic;
    coded.package_details.adapter = 3;
    assert_eq!(
        guide_with(&coded, t48(), &index).unwrap().dip_equivalent,
        None
    );

    // A TSOP48 has no DIP version that fits the socket.
    let tsop = records
        .iter()
        .find(|chip| chip.name.to_ascii_uppercase().ends_with("@TSOP48"))
        .unwrap();
    let guide = guide_with(tsop, t48(), &index).unwrap();
    assert_eq!(guide.package.family, PackageFamily::Tsop);
    assert_eq!(guide.dip_equivalent, None);
}

#[test]
fn pdip_entries_sit_directly_in_the_socket() {
    let records = records();
    let pdip: Vec<_> = records
        .iter()
        .filter(|chip| chip.name.to_ascii_uppercase().contains("@PDIP"))
        .collect();
    assert!(!pdip.is_empty());
    for chip in pdip {
        assert_eq!(package::adapter_package(chip, t48()), None, "{}", chip.name);
        let placement = package::direct_placement(chip, t48()).unwrap();
        assert_eq!(
            placement.chip_pin_to_socket.len(),
            usize::from(chip.package_details.pin_count)
        );
    }
}
