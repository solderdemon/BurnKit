//! Format detection: content first, extension second.
//!
//! 1. If the first non-blank line is a structurally complete Intel HEX or
//!    S-Record record (record marker, hex digits only, length matching its
//!    byte count), the file is that format whatever its extension. The
//!    checksum is not required here, so a damaged first record is reported
//!    by the reader instead of being loaded as raw bytes.
//! 2. Otherwise a HEX, S-Record, JEDEC, BIN, or ROM extension decides. A
//!    `.hex` or `.srec` file that fails rule 1 is still read as that format,
//!    so the user sees the line and the problem.
//! 3. Otherwise text content is rejected and anything else loads as BIN.
//!    A raw image may contain any bytes, so `.bin` and `.rom` files are never
//!    rejected for looking like text.

use super::ImageFormat;

const PROBE_BYTES: usize = 4096;
const HEX_EXTENSIONS: [&str; 3] = ["hex", "ihx", "ihex"];
const SREC_EXTENSIONS: [&str; 5] = ["srec", "s19", "s28", "s37", "mot"];

/// Every extension the open dialog offers.
pub const OPEN_EXTENSIONS: [&str; 11] = [
    "bin", "rom", "hex", "ihx", "ihex", "srec", "s19", "s28", "s37", "mot", "jed",
];

pub fn detect(prefix: &[u8], extension: Option<&str>) -> Result<ImageFormat, String> {
    let prefix = &prefix[..prefix.len().min(PROBE_BYTES)];
    if let Some(format) = detect_content(prefix) {
        return Ok(format);
    }
    let extension = extension.map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some(ext) if HEX_EXTENSIONS.contains(&ext) => Ok(ImageFormat::IntelHex),
        Some(ext) if SREC_EXTENSIONS.contains(&ext) => Ok(ImageFormat::SRecord),
        Some("jed") => Ok(ImageFormat::Jedec),
        Some("bin" | "rom") => Ok(ImageFormat::Bin),
        _ if looks_like_text(prefix) => Err(
            "The file is text but not Intel HEX or S-Record. Use a .bin extension to load it as raw binary."
                .into(),
        ),
        _ => Ok(ImageFormat::Bin),
    }
}

fn detect_content(prefix: &[u8]) -> Option<ImageFormat> {
    let text = prefix.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(prefix);
    let text = text.trim_ascii_start();
    let line = text.split(|byte| *byte == b'\n').next()?.trim_ascii_end();
    let (marker, digits) = line.split_first()?;
    match marker {
        b':' if record_shape(digits, 5) => Some(ImageFormat::IntelHex),
        b'S' => {
            let (kind, digits) = digits.split_first()?;
            (kind.is_ascii_digit() && record_shape(digits, 1)).then_some(ImageFormat::SRecord)
        }
        _ => None,
    }
}

/// Hex digits only, and as many as the leading byte count announces.
fn record_shape(digits: &[u8], overhead: usize) -> bool {
    if digits.len() < 2 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return false;
    }
    let count = u8::from_str_radix(std::str::from_utf8(&digits[..2]).unwrap_or(""), 16);
    count.is_ok_and(|count| digits.len() == 2 * (count as usize + overhead))
}

fn looks_like_text(prefix: &[u8]) -> bool {
    let utf8 = match std::str::from_utf8(prefix) {
        Ok(_) => true,
        // The probe may end inside a multibyte character.
        Err(error) => error.error_len().is_none(),
    };
    !prefix.is_empty()
        && utf8
        && prefix
            .iter()
            .all(|byte| !byte.is_ascii_control() || byte.is_ascii_whitespace())
}
