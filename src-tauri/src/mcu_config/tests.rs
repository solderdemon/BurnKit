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
    // The worst of its named fields: code protection.
    assert_eq!(pic[0].risk, Some(LockBits));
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

#[test]
fn the_avr_bit_table_names_catalog_parts_within_their_words() {
    assert!(bits::table_layouts_are_complete());
    let records = crate::support::bundled_records(ProgrammerModel::T48).unwrap();
    let mut named = std::collections::BTreeSet::new();
    for device in records.values() {
        let Some(fields) = layout(device) else {
            continue;
        };
        for field in fields.iter().filter(|field| !field.bits.is_empty()) {
            named.insert(device.name.split('@').next().unwrap().to_ascii_uppercase());
            let mut seen = 0;
            for bit in &field.bits {
                assert_eq!(bit.mask & !field.mask, 0, "{} {}", device.name, bit.name);
                assert_eq!(bit.mask & seen, 0, "{} {}", device.name, bit.name);
                seen |= bit.mask;
            }
        }
    }
    // Every listed part on the T48 has its bits named; the USB AVRs are in
    // the T56 and T76 catalogs only.
    for part in bits::table_parts() {
        assert!(
            named.contains(&part) || part.contains("U2") || part.contains("U4"),
            "{part}"
        );
    }
}

#[test]
fn bits_are_named_from_bit_7_and_share_a_name_across_an_index() {
    let avr = layout(&chip("ATMEGA328P@DIP28")).unwrap();
    let bits = |index: usize| -> Vec<(&str, u16, Option<ConfigRisk>)> {
        avr[index]
            .bits
            .iter()
            .map(|bit| (bit.name.as_str(), bit.mask, bit.risk))
            .collect()
    };
    use ConfigRisk::*;
    assert_eq!(
        bits(0),
        [
            ("CKDIV8", 0x80, None),
            ("CKOUT", 0x40, None),
            ("SUT", 0x30, None),
            ("CKSEL", 0x0f, Some(ClockSource)),
        ]
    );
    assert_eq!(
        bits(1),
        [
            ("RSTDISBL", 0x80, Some(ProgrammingAccess)),
            ("DWEN", 0x40, Some(ProgrammingAccess)),
            ("SPIEN", 0x20, Some(ProgrammingAccess)),
            ("WDTON", 0x10, None),
            ("EESAVE", 0x08, None),
            ("BOOTSZ", 0x06, None),
            ("BOOTRST", 0x01, None),
        ]
    );
    assert_eq!(bits(2), [("BODLEVEL", 0x07, None)]);
    assert!(avr[3].bits.is_empty());

    // A part whose catalog masks disagree with avrdude keeps the risk of
    // the word.
    let plain = layout(&chip("AT90S8515@DIP40")).unwrap();
    assert!(plain.iter().all(|field| field.bits.is_empty()));
    assert!(plain.iter().all(|field| field.risk.is_some()));
}

#[test]
fn parts_without_an_avr_libc_header_take_their_bits_from_avrdude() {
    use ConfigRisk::*;
    let bits = |chip_name: &str, word: &str| -> Vec<(String, u16, Option<ConfigRisk>)> {
        let fields = layout(&chip(chip_name)).unwrap();
        let field = fields.iter().find(|field| field.name == word).unwrap();
        field
            .bits
            .iter()
            .map(|bit| (bit.name.clone(), bit.mask, bit.risk))
            .collect()
    };
    let named =
        |list: &[(&str, u16, Option<ConfigRisk>)]| -> Vec<(String, u16, Option<ConfigRisk>)> {
            list.iter()
                .map(|&(name, mask, risk)| (name.to_owned(), mask, risk))
                .collect()
        };
    // The ATmega328 has the ATmega328P's fuses.
    assert_eq!(
        bits("ATMEGA328@DIP28", "efuse"),
        named(&[("BODLEVEL", 0x07, None)])
    );
    assert_eq!(
        bits("ATMEGA328@DIP28", "hfuse"),
        bits("ATMEGA328P@DIP28", "hfuse")
    );
    // The boot section is in efuse on the ATmega88A and ATmega168A.
    assert_eq!(
        bits("ATMEGA168A@DIP28", "efuse"),
        named(&[("BOOTSZ", 0x06, None), ("BOOTRST", 0x01, None)])
    );
    assert_eq!(
        bits("ATTINY84A@DIP14", "efuse"),
        named(&[("SELFPRGEN", 0x01, None)])
    );
    assert_eq!(
        bits("ATMEGA324A@DIP40", "efuse"),
        named(&[("BODLEVEL", 0x07, None)])
    );
    // RSTDISBL sits in efuse bit 0 on the LCD and 64-pin parts.
    assert_eq!(
        bits("ATMEGA169A@TQFP64", "efuse"),
        named(&[
            ("BODLEVEL", 0x0e, None),
            ("RSTDISBL", 0x01, Some(ProgrammingAccess))
        ])
    );
    assert_eq!(
        bits("ATMEGA329A@TQFP64", "efuse"),
        named(&[
            ("BODLEVEL", 0x06, None),
            ("RSTDISBL", 0x01, Some(ProgrammingAccess))
        ])
    );
    // Single fuse bytes of the classic parts.
    assert_eq!(
        bits("ATTINY11@DIP8", "fuse"),
        named(&[
            ("FSTRT", 0x10, None),
            ("RSTDISBL", 0x08, Some(ProgrammingAccess)),
            ("CKSEL", 0x07, Some(ClockSource)),
        ])
    );
    assert_eq!(
        bits("AT90S1200@DIP20", "fuse"),
        named(&[
            ("SPIEN", 0x20, Some(ProgrammingAccess)),
            ("RCEN", 0x01, Some(ClockSource))
        ])
    );
    assert_eq!(
        bits("AT90LS2313@DIP20", "fuse"),
        named(&[
            ("SPIEN", 0x20, Some(ProgrammingAccess)),
            ("FSTRT", 0x01, None)
        ])
    );
}

#[test]
fn only_changed_bits_that_can_block_programming_need_confirmation() {
    let fields = layout(&chip("ATMEGA328P@DIP28")).unwrap();
    // CKDIV8 off, EESAVE on, a boot section, a brown-out level.
    for word in [
        ("lfuse", 0xe2),
        ("hfuse", 0xd1),
        ("hfuse", 0xdf),
        ("efuse", 0xfd),
    ] {
        let changes = plan(&fields, &write(&[word], false)).unwrap();
        assert_eq!(changes[0].risk, None, "{word:?}");
    }
    // The clock source, and SPIEN with a safe bit.
    for (word, risk) in [
        (("lfuse", 0x6f), ConfigRisk::ClockSource),
        (("hfuse", 0xf1), ConfigRisk::ProgrammingAccess),
    ] {
        assert_eq!(
            plan(&fields, &write(&[word], false)),
            Err(ACCESS_RISK_UNCONFIRMED),
            "{word:?}"
        );
        let changes = plan(&fields, &write(&[word], true)).unwrap();
        assert_eq!(changes[0].risk, Some(risk), "{word:?}");
    }

    // A bit the catalog uses but the table does not name counts as risky:
    // the ATmega165P's efuse bit 0.
    let fields = layout(&chip("ATMEGA165P@TQFP64")).unwrap();
    let efuse = fields.iter().find(|field| field.name == "efuse").unwrap();
    assert_eq!(change_risk(efuse, 0xff, 0xfd), None);
    assert_eq!(
        change_risk(efuse, 0xff, 0xfe),
        Some(ConfigRisk::ProgrammingAccess)
    );
    assert_eq!(efuse.risk, Some(ConfigRisk::ProgrammingAccess));
}

#[test]
fn the_pic_table_names_catalog_parts_within_their_words() {
    assert_eq!(pic_bits::unreviewed_fields(), Vec::<String>::new());
    let records = crate::support::bundled_records(ProgrammerModel::T48).unwrap();
    let mut named = std::collections::BTreeSet::new();
    for device in records.values() {
        let Some(fields) = layout(device) else {
            continue;
        };
        for field in fields.iter().filter(|field| !field.bits.is_empty()) {
            if field.name.starts_with("word") {
                named.insert(bits::part_name(&device.name));
            }
            let mut seen = 0;
            for bit in &field.bits {
                assert_eq!(bit.mask & !field.mask, 0, "{} {}", device.name, bit.name);
                assert_eq!(bit.mask & seen, 0, "{} {}", device.name, bit.name);
                seen |= bit.mask;
            }
        }
    }
    let table = pic_bits::table_parts();
    assert!(table.len() > 300);
    assert!(named.iter().all(|part| table.contains(part)));
    // The catalog numbers this part's words otherwise than gputils.
    assert!(!table.contains(&"PIC18F46K22".to_owned()));
}

#[test]
fn pic_fields_carry_the_risk_of_protection_access_and_clock() {
    use ConfigRisk::*;
    let pic = layout(&chip("PIC16F628A@DIP18")).unwrap();
    let fields: Vec<_> = pic[0]
        .bits
        .iter()
        .map(|bit| (bit.name.as_str(), bit.mask, bit.risk))
        .collect();
    assert_eq!(
        fields,
        [
            ("CP", 0x2000, Some(LockBits)),
            ("CPD", 0x0100, Some(LockBits)),
            ("LVP", 0x0080, Some(ProgrammingAccess)),
            ("BOREN", 0x0040, None),
            ("MCLRE", 0x0020, Some(ProgrammingAccess)),
            ("FOSC", 0x0013, Some(ClockSource)),
            ("PWRTE", 0x0008, None),
            ("WDTE", 0x0004, None),
        ]
    );
    assert_eq!(pic[0].risk, Some(LockBits));
    let word = &pic[0];
    assert_eq!(change_risk(word, 0x3fff, 0x3ffb), None);
    assert_eq!(change_risk(word, 0x3fff, 0x3ff7), None);
    assert_eq!(change_risk(word, 0x3fff, 0x3fdf), Some(ProgrammingAccess));
    assert_eq!(change_risk(word, 0x3fff, 0x1fff), Some(LockBits));

    // PIC18 words pair CONFIGxL with CONFIGxH in bits 8–15.
    let pic18 = layout(&chip("PIC18F4550@DIP40")).unwrap();
    let find = |word: &str, name: &str| {
        let field = pic18.iter().find(|field| field.name == word).unwrap();
        field
            .bits
            .iter()
            .find(|bit| bit.name == name)
            .cloned()
            .unwrap()
    };
    assert_eq!(find("word1", "FOSC").mask, 0x0f00);
    assert_eq!(find("word1", "PLLDIV").risk, None);
    assert_eq!(find("word3", "MCLRE").mask, 0x8000);
    assert_eq!(find("word5", "CP0").risk, Some(LockBits));
    assert_eq!(find("word6", "WRTC").mask, 0x2000);

    // The catalog gives this in-circuit entry the PIC18F66J90's words, kept
    // in flash at 0xfff8, not the K22's at 0x300000: its bits are not named.
    let other = layout(&chip("PIC18F46K22(ICSP)")).unwrap();
    assert!(other.iter().all(|field| field.bits.is_empty()));
    assert!(layout(&chip("PIC18F46K22@DIP40")).is_none());
}

#[test]
fn at89_fuse_bytes_name_the_datasheet_fuses() {
    use ConfigRisk::*;
    let fuse = |chip_name: &str| {
        layout(&chip(chip_name))
            .unwrap()
            .into_iter()
            .find(|field| field.name == "fuse")
            .unwrap()
    };
    let bits = |field: &ConfigField| -> Vec<(String, u16, Option<ConfigRisk>)> {
        field
            .bits
            .iter()
            .map(|bit| (bit.name.clone(), bit.mask, bit.risk))
            .collect()
    };
    let s8253 = fuse("AT89S8253@DIP40");
    assert_eq!(
        bits(&s8253),
        [
            ("CLKSEL".to_owned(), 0x08, Some(ClockSource)),
            ("USERROWPRG".to_owned(), 0x04, None),
            ("X2".to_owned(), 0x02, Some(ClockSource)),
            ("SERIALPRG".to_owned(), 0x01, Some(ProgrammingAccess)),
        ]
    );
    // The factory value: serial programming and the user row enabled.
    assert_eq!(s8253.default, Some(0xfa));
    assert_eq!(change_risk(&s8253, 0xfa, 0xfe), None);
    assert_eq!(change_risk(&s8253, 0xfa, 0xf8), Some(ClockSource));
    assert_eq!(change_risk(&s8253, 0xfa, 0xfb), Some(ProgrammingAccess));

    assert_eq!(
        bits(&fuse("AT89S8252@DIP40")),
        [("SERIALPRG".to_owned(), 0x01, Some(ProgrammingAccess))]
    );
    // No datasheet was read for the AT89S53.
    assert!(fuse("AT89S53@DIP40").bits.is_empty());
}
