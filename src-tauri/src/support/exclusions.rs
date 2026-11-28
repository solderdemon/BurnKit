//! Why a catalog entry stays Unavailable where no support rule covers it,
//! and the chips that no rule may enable because the job engine cannot run
//! them correctly yet.

use minipro_core::device::{ChipType, DataOrg, Device};

use super::UNSUPPORTED_FAMILY;

pub const MCU: &str =
    "Microcontrollers need fuse and lock-bit handling, which BurnKit does not have yet.";
pub const NAND: &str = "NAND flash needs bad-block handling, which BurnKit does not have yet.";
pub const EMMC: &str = "eMMC devices are not supported yet.";
pub const LOGIC: &str = "Logic IC tests are not supported yet.";
pub const PLD: &str =
    "Of the PLD and GAL parts, only the ATF16V8, ATF20V8, and ATF22V10 profiles are supported.";
pub const SRAM: &str = "SRAM parts are offered only as SRAM test profiles.";
pub const EDID: &str = "EDID parts are not supported yet.";
pub const WORD_MEMORY: &str = "16-bit memories are not supported yet.";
pub const LARGE_MEMORY: &str = "Memories larger than 128 MiB are not supported yet.";

/// Memory protocol families whose entries are all 16-bit organised in the
/// bundled catalog (27C1024-type EPROMs, x16 parallel flash).
const WORD_PROTOCOLS: [u32; 3] = [0x09, 0x12, 0x14];

/// The largest code region a dump or an image may hold.
const MAX_CODE_BYTES: usize = 128 * 1024 * 1024;

/// Why an entry of this device type and protocol has no rule.
pub fn family_reason(chip_type: u32, protocol_id: u32) -> &'static str {
    match ChipType::try_from(chip_type) {
        Ok(ChipType::Mcu) => MCU,
        Ok(ChipType::Nand) => NAND,
        Ok(ChipType::Emmc) => EMMC,
        Ok(ChipType::Logic) => LOGIC,
        Ok(ChipType::Pld) => PLD,
        Ok(ChipType::Sram) => SRAM,
        Ok(ChipType::Vga) => EDID,
        Ok(ChipType::Memory) if WORD_PROTOCOLS.contains(&protocol_id) => WORD_MEMORY,
        _ => UNSUPPORTED_FAMILY,
    }
}

/// A chip that the job engine cannot run whatever its tier: its code region
/// would be sized or addressed wrongly.
pub fn unsupported_chip(chip: &Device) -> Option<&'static str> {
    if crate::pld::fuse_count(chip).is_some() {
        return None;
    }
    if chip.flags.data_org == DataOrg::Words {
        // The library reads `code_memory_size` bytes with word addresses,
        // while the job and buffer code size the region at twice that.
        Some(WORD_MEMORY)
    } else if chip.code_memory_bytes() > MAX_CODE_BYTES {
        Some(LARGE_MEMORY)
    } else {
        None
    }
}
