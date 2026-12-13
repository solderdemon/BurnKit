//! Why a catalog entry stays Unavailable where no support rule covers it,
//! and the chips that no rule may enable because the job engine cannot run
//! them correctly yet.

use minipro_core::device::{ChipType, Device, MP_ICSP_ONLY};

use super::{UNSUPPORTED_FAMILY, chip::Connection};

pub const MCU: &str = "MCU family not supported.";
pub const NAND: &str = "NAND bad-block handling is not supported.";
pub const EMMC: &str = "eMMC is not supported.";
pub const LOGIC: &str = "Logic IC tests are not supported.";
pub const PLD: &str = "PLD: only 16V8, 20V8, and 22V10 are supported.";
pub const SRAM: &str = "SRAM: test profiles only.";
pub const EDID: &str = "EDID is not supported.";
pub const IN_SYSTEM: &str = "In-circuit programming is not supported.";
pub const LARGE_MEMORY: &str = "Over 128 MiB is not supported.";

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
/// connection and the job is in the socket, or its code region is too large.
pub fn unsupported_chip(chip: &Device, connection: Connection) -> Option<&'static str> {
    if crate::pld::fuse_count(chip).is_some() {
        return None;
    }
    if chip.flags.prog_support == MP_ICSP_ONLY && connection == Connection::Socket {
        // Chip jobs connect through the ZIF socket only.
        Some(IN_SYSTEM)
    } else if chip.code_memory_bytes() > MAX_CODE_BYTES {
        Some(LARGE_MEMORY)
    } else {
        None
    }
}
