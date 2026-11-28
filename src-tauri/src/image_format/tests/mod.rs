mod detection;
mod ihex;
mod layout;
mod srec;

use super::{AddressedImage, ImageFormat, read_addressed, write};

/// Builds an Intel HEX record with a correct checksum.
pub(super) fn hex_record(kind: u8, offset: u16, data: &[u8]) -> String {
    let mut content = vec![data.len() as u8];
    content.extend_from_slice(&offset.to_be_bytes());
    content.push(kind);
    content.extend_from_slice(data);
    let checksum = content
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
        .wrapping_neg();
    content.push(checksum);
    format!(":{}\n", hex(&content))
}

/// Builds an S-Record with a correct byte count and checksum.
pub(super) fn s_record(kind: u8, address: u32, width: usize, data: &[u8]) -> String {
    let mut content = vec![(width + data.len() + 1) as u8];
    content.extend_from_slice(&address.to_be_bytes()[4 - width..]);
    content.extend_from_slice(data);
    let checksum = !content
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    content.push(checksum);
    format!("S{kind}{}\n", hex(&content))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

pub(super) fn read(format: ImageFormat, text: &str) -> Result<AddressedImage, String> {
    read_addressed(format, text.as_bytes())
}

/// Writes `bytes` at `base`, reads them back, and checks every byte and the range.
pub(super) fn round_trip(format: ImageFormat, bytes: &[u8], base: u32) -> Vec<u8> {
    let text = write(format, bytes, base, Some(base)).unwrap();
    let image = read_addressed(format, &text).unwrap();
    assert_eq!(image.layout.lowest_address, base);
    assert_eq!(
        image.layout.highest_address as u64,
        base as u64 + bytes.len() as u64 - 1
    );
    assert_eq!(image.layout.gap_count, 0);
    assert!(image.layout.end_record);
    assert_eq!(image.layout.start_address, Some(base));
    assert_eq!(image.bytes, bytes);
    text
}

pub(super) fn pattern(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| (index * 7 + index / 251) as u8)
        .collect()
}
