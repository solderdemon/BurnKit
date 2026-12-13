//! The ICSP wiring of a chip on the connected programmer: which header pin
//! carries which signal to which chip pin, from the library's tables, which
//! it fills only from Xgecu's wiring images or hardware measurement.

use minipro_core::{
    device::{Device, MP_ZIF_ONLY, ProgrammerModel},
    icsp_wiring,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcspGuide {
    /// The wiring class, such as "24xx I2C EEPROM".
    pub title: &'static str,
    /// The catalog entry is programmed in circuit only, not in the socket.
    pub in_circuit_only: bool,
    /// The connections, by header pin.
    pub wires: Vec<IcspConnection>,
    pub notes: &'static [&'static str],
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcspConnection {
    pub header_pin: u8,
    /// The signal on the header pin.
    pub signal: &'static str,
    /// The chip pin, where the class has a fixed 8-pin pinout and the chip
    /// is in an 8-pin package; else the chip side is named only.
    pub chip_pin: Option<u8>,
    /// The chip side: its pin name, or a signal and port on an MCU.
    pub chip_signal: &'static str,
}

/// The ICSP wiring of a chip that the catalog allows to be programmed in
/// circuit, where the library has a table for its class on this model.
pub fn guide(chip: &Device, model: ProgrammerModel) -> Option<IcspGuide> {
    let support = chip.flags.prog_support;
    let class = chip.package_details.icsp;
    if support == MP_ZIF_ONLY || class == 0 {
        return None;
    }
    let wiring = icsp_wiring(model, class)?;
    // The numbered tables give an 8-pin pinout; the catalog's SOIC-16,
    // BGA, and other packages of the same class place the pins elsewhere.
    let numbered =
        wiring.numbered && usize::from(chip.package_details.pin_count) == wiring.chip_labels.len();
    let mut wires: Vec<IcspConnection> = wiring
        .wires
        .iter()
        .map(|wire| IcspConnection {
            header_pin: wire.header_pin,
            signal: wire.signal,
            chip_pin: numbered.then_some(wire.chip_pin),
            chip_signal: wiring.chip_labels[usize::from(wire.chip_pin) - 1],
        })
        .collect();
    wires.sort_by_key(|wire| wire.header_pin);
    Some(IcspGuide {
        title: wiring.title,
        in_circuit_only: support == minipro_core::device::MP_ICSP_ONLY,
        wires,
        notes: wiring.notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::bundled_records;

    fn chip(name: &str) -> Device {
        bundled_records(ProgrammerModel::T48)
            .unwrap()
            .remove(&name.to_ascii_lowercase())
            .unwrap_or_else(|| panic!("{name}"))
    }

    fn wires(guide: &IcspGuide) -> Vec<(u8, &str, Option<u8>, &str)> {
        guide
            .wires
            .iter()
            .map(|wire| {
                (
                    wire.header_pin,
                    wire.signal,
                    wire.chip_pin,
                    wire.chip_signal,
                )
            })
            .collect()
    }

    #[test]
    fn an_8_pin_eeprom_is_wired_by_chip_pin() {
        let guide = guide(&chip("AT24C02@SOIC8"), ProgrammerModel::T48).unwrap();
        assert_eq!(guide.title, "24xx I2C EEPROM");
        assert!(!guide.in_circuit_only);
        assert_eq!(
            wires(&guide),
            [
                (1, "SDA", Some(5), "SDA"),
                (3, "SCL", Some(6), "SCL"),
                (5, "WP", Some(7), "WP"),
                (13, "VCC", Some(8), "VCC"),
                (16, "GND", Some(4), "VSS"),
            ]
        );
    }

    #[test]
    fn an_mcu_is_wired_by_signal_only() {
        let guide = guide(&chip("ATMEGA328P@DIP28"), ProgrammerModel::T48).unwrap();
        assert_eq!(guide.title, "AVR SPI ISP (PB3/4/5)");
        assert!(guide.wires.iter().all(|wire| wire.chip_pin.is_none()));
        assert_eq!(guide.wires[0].signal, "/RST");
        assert_eq!(guide.wires[0].chip_signal, "RST/nRST");

        let pic = guide_for("PIC18F25J11(ISP)");
        assert!(pic.in_circuit_only);
        assert_eq!(pic.title, "PIC ICSP (ICD2-compatible)");
    }

    fn guide_for(name: &str) -> IcspGuide {
        guide(&chip(name), ProgrammerModel::T48).unwrap()
    }

    #[test]
    fn packages_other_than_8_pins_lose_the_pin_numbers() {
        let wide = guide_for("W25Q80JV(OTP)@SOIC16");
        assert_eq!(wide.title, "25-series SPI NOR / SPI EEPROM");
        assert!(wide.wires.iter().all(|wire| wire.chip_pin.is_none()));
        let narrow = guide_for("W25Q64FV@SOIC8");
        assert!(narrow.wires.iter().all(|wire| wire.chip_pin.is_some()));
    }

    #[test]
    fn socket_only_chips_and_unknown_classes_have_no_wiring() {
        assert!(guide(&chip("SST39SF040"), ProgrammerModel::T48).is_none());
        // eMMC has no T48 table.
        let records = bundled_records(ProgrammerModel::T48).unwrap();
        let emmc = records
            .values()
            .find(|chip| chip.package_details.icsp == 0x40)
            .unwrap();
        assert!(guide(emmc, ProgrammerModel::T48).is_none());
    }

    /// The interface translates the library's titles and notes by their
    /// English text: each one a T48 chip can show is in the English locale.
    #[test]
    fn every_t48_title_and_note_has_an_english_message() {
        let locale: std::collections::HashMap<String, String> = serde_json::from_str(include_str!(
            "../../../src/shared/i18n/locales/en/icsp.json"
        ))
        .unwrap();
        let messages: std::collections::HashSet<&str> =
            locale.values().map(String::as_str).collect();
        let records = bundled_records(ProgrammerModel::T48).unwrap();
        let mut shown = 0;
        for chip in records.values() {
            let Some(guide) = guide(chip, ProgrammerModel::T48) else {
                continue;
            };
            shown += 1;
            for text in std::iter::once(guide.title).chain(guide.notes.iter().copied()) {
                assert!(messages.contains(text), "{}: {text}", chip.name);
            }
        }
        assert!(shown > 10_000, "{shown}");
    }
}
