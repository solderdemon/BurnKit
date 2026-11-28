//! Why a catalog entry stays Unavailable where no support rule covers it,
//! and the chips that no rule may enable because the job engine cannot run
//! them correctly yet.

use minipro_core::device::{ChipType, Device, MP_ICSP_ONLY};

use super::UNSUPPORTED_FAMILY;

pub const MCU: &str = "Erasing and programming microcontrollers need fuse and lock-bit handling, which BurnKit does not have yet.";
pub const NAND: &str = "NAND flash needs bad-block handling, which BurnKit does not have yet.";
pub const EMMC: &str = "eMMC devices are not supported yet.";
pub const LOGIC: &str = "Logic IC tests are not supported yet.";
pub const PLD: &str =
    "Of the PLD and GAL parts, only the 16V8, 20V8, and 22V10 profiles are supported.";
pub const SRAM: &str = "SRAM parts are offered only as SRAM test profiles.";
pub const EDID: &str = "EDID parts are not supported yet.";
pub const IN_SYSTEM: &str =
    "This chip can only be programmed in circuit, which is not supported yet.";
pub const LARGE_MEMORY: &str = "Memories larger than 128 MiB are not supported yet.";

/// The largest code region a dump or an image may hold.
const MAX_CODE_BYTES: usize = 128 * 1024 * 1024;

/// Why an entry of this device type and protocol has no rule.
pub fn family_reason(chip_type: u32) -> &'static str {
    match ChipType::try_from(chip_type) {
        Ok(ChipType::Mcu) => MCU,
        Ok(ChipType::Nand) => NAND,
        Ok(ChipType::Emmc) => EMMC,
        Ok(ChipType::Logic) => LOGIC,
        Ok(ChipType::Pld) => PLD,
        Ok(ChipType::Sram) => SRAM,
        Ok(ChipType::Vga) => EDID,
        _ => UNSUPPORTED_FAMILY,
    }
}

/// A chip that the job engine cannot run whatever its tier: it has no socket
/// connection, or its code region is too large.
pub fn unsupported_chip(chip: &Device) -> Option<&'static str> {
    if crate::pld::fuse_count(chip).is_some() {
        return None;
    }
    if chip.flags.prog_support == MP_ICSP_ONLY {
        // Chip jobs connect through the ZIF socket only.
        Some(IN_SYSTEM)
    } else if chip.code_memory_bytes() > MAX_CODE_BYTES {
        Some(LARGE_MEMORY)
    } else {
        None
    }
}
