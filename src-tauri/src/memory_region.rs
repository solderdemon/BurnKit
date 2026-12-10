//! The memory regions a chip job and a buffer refer to: the code memory,
//! the data memory (an MCU's EEPROM), and the fuse map of a PLD.

use minipro_core::device::{ChipType, Device};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryRegion {
    Code,
    /// The data memory, such as an MCU's EEPROM.
    Data,
    /// The fuse map of a PLD.
    Fuses,
}

impl MemoryRegion {
    /// The region that holds the chip's main contents.
    pub fn main(chip: &Device) -> Self {
        if crate::pld::fuse_count(chip).is_some() {
            Self::Fuses
        } else {
            Self::Code
        }
    }

    /// The library's memory page of this region.
    pub fn page(self) -> u8 {
        match self {
            Self::Data => 0x01,
            Self::Code | Self::Fuses => 0x00,
        }
    }

    /// The bytes this region holds on the chip, or `None` where the chip has
    /// no such region. Only MCUs have a data region here.
    pub fn bytes(self, chip: &Device) -> Option<usize> {
        match self {
            Self::Data => (chip.chip_type == ChipType::Mcu as u32 && chip.data_memory_size > 0)
                .then_some(chip.data_memory_size as usize),
            region => (region == Self::main(chip)).then_some(chip.code_memory_bytes()),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Data => "EEPROM",
            Self::Fuses => "fuse",
        }
    }
}
