//! The T48 microcontroller family default: socket MCUs are written like
//! memories, the in-circuit-only ones stay Unavailable, and only MCUs have
//! a data region.

use super::tests::{T48_CATALOG, enabled, t48};
use super::*;
use crate::{jobs::JobOperation, memory_region::MemoryRegion};
use chip::{NO_ELECTRICAL_ERASE, NO_PIN_CHECK};
use minipro_core::device::{ChipType, MP_ICSP_ONLY};

fn chip(name: &str) -> Device {
    find(name, ProgrammerModel::T48).unwrap()
}

#[test]
fn socket_microcontrollers_are_written_behind_the_contact_check() {
    use JobOperation::*;
    for name in ["ATMEGA328P@DIP28", "PIC16F628A@DIP18", "AT89C51@DIP40"] {
        let mcu = chip(name);
        let support = ChipSupport::resolve(&mcu, t48());
        assert_eq!(
            support.summary().tier(),
            SupportTier::Experimental,
            "{name}"
        );
        assert!(support.family_default(), "{name}");
        assert!(support.allows(CheckContacts), "{name}");
        assert!(support.allows(Program) && support.allows(Erase), "{name}");
    }
    assert_eq!(
        enabled("ATMEGA328P@DIP28", t48()),
        [
            ReadId,
            Read,
            BlankCheck,
            Verify,
            Program,
            Erase,
            ReadConfig,
            WriteConfig
        ]
    );

    // One-time-programmable parts are programmed without the erase step.
    for name in ["PIC12C508", "87C51"] {
        let mcu = chip(name);
        let support = ChipSupport::resolve(&mcu, t48());
        assert!(support.allows(Program), "{name}");
        assert_eq!(support.reason(&mcu, Erase), NO_ELECTRICAL_ERASE, "{name}");
    }

    // Without a contact check on the T48, nothing is written.
    let unchecked = chip("PIC16F1454@DIP14");
    let support = ChipSupport::resolve(&unchecked, t48());
    assert!(support.allows(Read));
    assert_eq!(support.reason(&unchecked, Program), NO_PIN_CHECK);
    assert_eq!(support.reason(&unchecked, Erase), NO_PIN_CHECK);
    // Its catalog entry has no configuration words.
    assert_eq!(support.reason(&unchecked, ReadConfig), NO_CONFIGURATION);

    let in_circuit = chip("PIC18F24J10(ISP)");
    let support = ChipSupport::resolve(&in_circuit, t48());
    assert_eq!(support.reason(&in_circuit, Read), exclusions::IN_SYSTEM);
}

#[test]
fn every_t48_socket_microcontroller_is_written_where_its_pins_are_checked() {
    let mut written = 0;
    for (entry, record) in T48_CATALOG.iter() {
        let mcu = record.as_ref().unwrap();
        if mcu.chip_type != ChipType::Mcu as u32 {
            continue;
        }
        let support = ChipSupport::resolve(mcu, t48());
        let in_socket = mcu.flags.prog_support != MP_ICSP_ONLY;
        let checked = t48().pin_check_gate_applies(mcu);
        assert_eq!(
            support.allows(JobOperation::Program),
            in_socket && checked,
            "{}",
            entry.name
        );
        assert_eq!(
            support.allows(JobOperation::Erase),
            in_socket && checked && mcu.flags.can_erase,
            "{}",
            entry.name
        );
        written += usize::from(support.allows(JobOperation::Program));
    }
    eprintln!("T48 microcontrollers with Program: {written}");
    assert!(written > 1000);
}

#[test]
fn only_microcontrollers_have_a_data_region() {
    let mcu = chip("ATMEGA328P@DIP28");
    assert_eq!(MemoryRegion::Data.bytes(&mcu), Some(1024));
    assert_eq!(MemoryRegion::Code.bytes(&mcu), Some(32768));
    assert_eq!(MemoryRegion::Fuses.bytes(&mcu), None);
    assert_eq!(MemoryRegion::Data.page(), 1);

    let flash = chip("SST39SF040");
    assert_eq!(MemoryRegion::Data.bytes(&flash), None);
    assert_eq!(MemoryRegion::main(&flash), MemoryRegion::Code);

    let pld = chip("ATF22V10C");
    assert_eq!(MemoryRegion::main(&pld), MemoryRegion::Fuses);
    assert_eq!(MemoryRegion::Code.bytes(&pld), None);

    // A PIC16 without data memory has no EEPROM region.
    let no_eeprom = chip("PIC16F54@DIP18");
    assert_eq!(MemoryRegion::Data.bytes(&no_eeprom), None);
}

#[test]
fn only_microcontrollers_with_configuration_words_read_them() {
    use JobOperation::*;
    let memory = chip("SST39SF040");
    let support = ChipSupport::resolve(&memory, t48());
    assert!(!support.allows(ReadConfig) && !support.allows(WriteConfig));
    for (entry, record) in T48_CATALOG.iter() {
        let mcu = record.as_ref().unwrap();
        let support = ChipSupport::resolve(mcu, t48());
        if support.allows(ReadConfig) {
            assert_eq!(mcu.chip_type, ChipType::Mcu as u32, "{}", entry.name);
            assert!(crate::mcu_config::layout(mcu).is_some(), "{}", entry.name);
        }
        if support.allows(WriteConfig) {
            assert!(support.allows(CheckContacts), "{}", entry.name);
        } else if support.allows(ReadConfig) {
            // Without a contact check, the configuration is only read.
            assert_eq!(
                support.reason(mcu, WriteConfig),
                chip::NO_PIN_CHECK_CONFIG,
                "{}",
                entry.name
            );
        }
    }
}
