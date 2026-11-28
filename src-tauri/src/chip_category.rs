use serde::{Deserialize, Serialize};

/// Coarse chip family shown in the chip picker.
///
/// The database only distinguishes broad device types, so memories are split
/// further by programming protocol. Protocols shared by several technologies
/// (27-series EPROMs and 28-series EEPROMs, SPI flash and SPI EEPROMs) stay
/// in one category rather than being guessed from part numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChipCategory {
    ParallelRom,
    SerialEeprom,
    Spi,
    NorFlash,
    Nand,
    Mcu,
    Pld,
    Sram,
    Logic,
    Other,
}

impl ChipCategory {
    /// Classifies a database entry from its raw `type` and `protocol_id`.
    pub fn classify(chip_type: u32, protocol_id: u32) -> Self {
        match chip_type {
            0x01 => match protocol_id {
                0x01 | 0x02 | 0x34 => Self::SerialEeprom,
                0x03 | 0x04 | 0x0f => Self::Spi,
                0x07..=0x0b | 0x0d | 0x420a => Self::ParallelRom,
                0x05 | 0x06 | 0x10..=0x15 | 0x30 => Self::NorFlash,
                _ => Self::Other,
            },
            0x02 => Self::Mcu,
            0x03 => Self::Pld,
            0x04 => Self::Sram,
            0x05 => Self::Logic,
            0x06 => Self::Nand,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChipCategory;

    #[test]
    fn memories_split_by_protocol_and_other_types_by_device_type() {
        assert_eq!(ChipCategory::classify(1, 0x01), ChipCategory::SerialEeprom);
        assert_eq!(ChipCategory::classify(1, 0x03), ChipCategory::Spi);
        assert_eq!(ChipCategory::classify(1, 0x07), ChipCategory::ParallelRom);
        assert_eq!(ChipCategory::classify(1, 0x06), ChipCategory::NorFlash);
        // SRAM shares protocol 0x07 with EPROMs; the device type wins.
        assert_eq!(ChipCategory::classify(4, 0x07), ChipCategory::Sram);
        assert_eq!(ChipCategory::classify(5, 0), ChipCategory::Logic);
        assert_eq!(ChipCategory::classify(7, 0x31), ChipCategory::Other);
    }
}
