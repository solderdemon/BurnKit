//! Image file formats: detection, strict Intel HEX and S-Record readers, and
//! writers for every format BurnKit can save.
//!
//! The vendored `minipro-core` readers skip checksums, ignore unknown record
//! types, and clamp data to a target size, so they cannot report the address
//! range, gaps, and line-numbered errors BurnKit shows before loading a file.

mod detect;
pub mod ihex;
mod layout;
pub mod srec;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use detect::{OPEN_EXTENSIONS, detect};
pub use layout::{AddressedImage, ImageLayout};

/// The largest image BurnKit holds in memory, after flattening.
pub const MAX_IMAGE_BYTES: usize = 128 * 1024 * 1024;
/// The value used for gaps and for padding to the chip region.
pub const BLANK: u8 = 0xFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageFormat {
    Bin,
    IntelHex,
    SRecord,
    Jedec,
}

impl ImageFormat {
    /// Text formats can be several times larger than the image they describe.
    pub fn max_file_bytes(self) -> usize {
        match self {
            Self::Bin => MAX_IMAGE_BYTES,
            Self::IntelHex | Self::SRecord | Self::Jedec => 4 * MAX_IMAGE_BYTES,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Bin => "bin",
            Self::IntelHex => "hex",
            Self::SRecord => "srec",
            Self::Jedec => "jed",
        }
    }
}

/// What a record file says besides its data.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FileFacts {
    pub start_address: Option<u32>,
    pub end_record: bool,
}

/// Receives each data record: line number, absolute address, bytes.
pub type DataSink<'a> = dyn FnMut(usize, u64, &[u8]) -> Result<(), String> + 'a;

pub(crate) fn line_error(line: usize, detail: impl std::fmt::Display) -> String {
    format!("Line {line}: {detail}")
}

/// Splits text into numbered, trimmed lines, skipping blank ones.
pub(crate) fn record_lines(text: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    text.split(|byte| *byte == b'\n')
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim_ascii()))
        .filter(|(_, line)| !line.is_empty())
}

pub(crate) fn decode_hex(digits: &[u8]) -> Result<Vec<u8>, &'static str> {
    if !digits.len().is_multiple_of(2) {
        return Err("The record has an odd number of hex digits.");
    }
    let (pairs, _) = digits.as_chunks::<2>();
    pairs
        .iter()
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16);
            let low = (pair[1] as char).to_digit(16);
            match (high, low) {
                (Some(high), Some(low)) => Ok((high * 16 + low) as u8),
                _ => Err("The record contains a character that is not a hex digit."),
            }
        })
        .collect()
}

pub(crate) fn push_hex(output: &mut Vec<u8>, bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize]);
        output.push(DIGITS[(byte & 0x0F) as usize]);
    }
}

/// Parses a record file into a flat image based at its lowest data address.
pub fn read_addressed(format: ImageFormat, text: &[u8]) -> Result<AddressedImage, String> {
    let parse: fn(&[u8], &mut DataSink) -> Result<FileFacts, String> = match format {
        ImageFormat::IntelHex => ihex::parse,
        ImageFormat::SRecord => srec::parse,
        _ => return Err("This format has no addressed records.".into()),
    };
    AddressedImage::read(text, parse)
}

/// Serializes a flat image whose first byte sits at `base`.
pub fn write(
    format: ImageFormat,
    bytes: &[u8],
    base: u32,
    start_address: Option<u32>,
) -> Result<Vec<u8>, String> {
    match format {
        ImageFormat::Bin => Ok(bytes.to_vec()),
        ImageFormat::IntelHex => ihex::write(bytes, base, start_address),
        ImageFormat::SRecord => srec::write(bytes, base, start_address),
        ImageFormat::Jedec => Err("Saving JEDEC fuse maps is not supported yet.".into()),
    }
}

/// Fails when `base + len` does not fit in a 32-bit address space.
pub(crate) fn end_address(bytes: &[u8], base: u32) -> Result<u64, String> {
    if bytes.is_empty() {
        return Err("The image is empty.".into());
    }
    let end = base as u64 + bytes.len() as u64;
    if end > 1 << 32 {
        return Err(format!(
            "The address 0x{:X} is beyond the 32-bit address space.",
            end - 1
        ));
    }
    Ok(end)
}
