//! Configuration layouts from the catalog and the plan of a write.

use minipro_core::device::{Device, ProgrammerModel};

use super::*;

fn chip(name: &str) -> Device {
    crate::support::find(name, ProgrammerModel::T48).unwrap()
}

fn values(words: &[(&str, u16)]) -> Vec<ConfigValue> {
    words
        .iter()
        .map(|&(name, value)| ConfigValue {
            name: name.into(),
            value,
        })
        .collect()
}

fn names(fields: &[ConfigField]) -> Vec<(&str, ConfigSection, Option<ConfigRisk>)> {
    fields
        .iter()
        .map(|field| (field.name.as_str(), field.section, field.risk))
        .collect()
}

const ATMEGA: [(&str, u16); 4] = [
    ("lfuse", 0x62),
    ("hfuse", 0xd9),
    ("efuse", 0xff),
    ("lock", 0xff),
];

fn write(proposed: &[(&str, u16)], confirmed: bool) -> ConfigWrite {
    ConfigWrite {
        observed: values(&ATMEGA),
        proposed: values(proposed),
        access_risk_confirmed: confirmed,
    }
}

#[test]
fn layouts_name_the_catalog_words_and_their_risks() {
    use ConfigRisk::*;
    use ConfigSection::*;
    let avr = layout(&chip("ATMEGA328P@DIP28")).unwrap();
    assert_eq!(
        names(&avr),
        [
            ("lfuse", Fuse, Some(ClockSource)),
            ("hfuse", Fuse, Some(ProgrammingAccess)),
            ("efuse", Fuse, None),
            ("lock", Lock, Some(LockBits)),
        ]
    );
    assert_eq!((avr[0].default, avr[0].digits), (Some(0x62), 2));
    assert_eq!(avr[2].mask, 0x07);

    let pic = layout(&chip("PIC16F628A@DIP18")).unwrap();
    assert_eq!(pic[0].name, "word1");
    assert_eq!(pic[0].risk, Some(ProgrammingAccess));
    assert_eq!(pic[0].digits, 4);
    let ids: Vec<_> = pic.iter().filter(|field| field.section == UserId).collect();
    assert_eq!(ids.len(), 4);
    assert!(ids.iter().all(|field| field.risk.is_none()));

    let at89 = layout(&chip("AT89C51@DIP40")).unwrap();
    assert!(
        at89.iter()
            .all(|field| field.section != Fuse || field.risk.is_some())
    );
    assert!(at89.iter().any(|field| field.section == Lock));

    assert!(layout(&chip("SST39SF040")).is_none());
}

#[test]
fn a_write_changes_only_the_words_whose_used_bits_differ() {
    let fields = layout(&chip("ATMEGA328P@DIP28")).unwrap();
    // efuse bits outside its mask do not count.
    assert_eq!(
        plan(&fields, &write(&[("efuse", 0xfd)], false))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        plan(&fields, &write(&[("efuse", 0x07)], false)),
        Err(NO_CHANGES)
    );
    assert_eq!(
        plan(&fields, &write(&[("lfuse", 0x62)], false)),
        Err(NO_CHANGES)
    );
    assert_eq!(
        plan(&fields, &write(&[("fuse9", 1)], true)),
        Err(UNKNOWN_FIELD)
    );
    assert_eq!(
        plan(&fields, &write(&[("lfuse", 0x162)], true)),
        Err(VALUE_TOO_WIDE)
    );
    let mut partial = write(&[("efuse", 0xfd)], false);
    partial.observed.pop();
    assert_eq!(plan(&fields, &partial), Err(OBSERVED_INCOMPLETE));
}

#[test]
fn changes_that_can_block_programming_need_their_own_confirmation() {
    let fields = layout(&chip("ATMEGA328P@DIP28")).unwrap();
    for word in [("lfuse", 0xff), ("hfuse", 0x59), ("lock", 0xfc)] {
        assert_eq!(
            plan(&fields, &write(&[word], false)),
            Err(ACCESS_RISK_UNCONFIRMED),
            "{}",
            word.0
        );
        assert!(plan(&fields, &write(&[word], true)).is_ok(), "{}", word.0);
    }
}

#[test]
fn user_ids_are_written_only_when_one_changes() {
    let fields = layout(&chip("PIC16F628A@DIP18")).unwrap();
    let observed: Vec<ConfigValue> = fields
        .iter()
        .map(|field| ConfigValue {
            name: field.name.clone(),
            value: field.mask,
        })
        .collect();
    let plan_for = |proposed: &[(&str, u16)]| {
        let write = ConfigWrite {
            observed: observed.clone(),
            proposed: values(proposed),
            access_risk_confirmed: true,
        };
        let changes = plan(&fields, &write).unwrap();
        values_to_write(&fields, &observed, &changes)
    };
    let words = plan_for(&[("word1", 0x3f00)]);
    assert!(words.iter().all(|value| !value.name.starts_with("user_id")));
    assert_eq!(find(&words, "word1"), Some(0x3f00));
    let with_ids = plan_for(&[("user_id2", 0)]);
    assert_eq!(
        with_ids
            .iter()
            .filter(|value| value.name.starts_with("user_id"))
            .count(),
        4
    );
    assert_eq!(find(&with_ids, "user_id2"), Some(0));
}
