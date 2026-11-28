use minipro_core::{
    database::{find_device, list_logic_device_records},
    device::{Device, ProgrammerModel},
};

use super::{PROFILES, marking::catalog_names};
use crate::support;

fn profile_names() -> Vec<&'static str> {
    PROFILES
        .lines()
        .filter_map(|line| line.trim().strip_prefix("<ic name=\""))
        .flat_map(|line| line.split('"').next().unwrap().split(','))
        .collect()
}

fn chip(name: &str) -> Device {
    find_device(&support::bundled_database(), name, ProgrammerModel::T48).unwrap()
}

#[test]
fn every_profile_resolves_once_and_the_same_way() {
    let records = list_logic_device_records(&support::bundled_database()).unwrap();
    let names = profile_names();
    assert_eq!(names.len(), 38);
    for name in names {
        let listed: Vec<_> = records.iter().filter(|chip| chip.name == name).collect();
        assert_eq!(listed.len(), 1, "{name}");
        assert_eq!(format!("{:?}", listed[0]), format!("{:?}", chip(name)));
        let pins = usize::from(listed[0].package_details.pin_count);
        let vectors = listed[0].vectors.as_ref().unwrap();
        assert_eq!(vectors.len(), pins * listed[0].vector_count, "{name}");
        for vector in vectors.chunks(pins) {
            assert_eq!((vector[pins / 2 - 1], vector[pins - 1]), (7, 8), "{name}");
        }
    }
}

#[test]
fn profiles_replace_wrong_vendored_entries() {
    assert_eq!(chip("7425").package_details.pin_count, 14);
    assert_eq!(chip("74245").package_details.pin_count, 20);
    for name in ["7405", "7406", "7407", "7412", "7416", "7433", "7447"] {
        let vectors = chip(name).vectors.unwrap();
        assert!(vectors.contains(&5) && !vectors.contains(&3), "{name}");
    }
    assert!(chip("7404").vectors.unwrap().contains(&3));
}

#[test]
fn markings_read_as_catalog_names() {
    for (marking, names) in [
        ("sn74ls148n", vec!["74148"]),
        ("74hct245", vec!["74245"]),
        ("dm7400n", vec!["7400"]),
        ("sn74ls00", vec!["7400"]),
        ("m74hc4017b1", vec!["744017", "4017"]),
        ("cd4011be", vec!["4011"]),
        ("hef4511bp", vec!["4511"]),
        ("sn 74 ls 06 n", vec!["7406"]),
        ("74ls", vec![]),
        ("sst39sf040", vec![]),
        ("w25q64fv", vec![]),
        ("winbond", vec![]),
    ] {
        assert_eq!(catalog_names(marking), names, "{marking}");
    }
}
