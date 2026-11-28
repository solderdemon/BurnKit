//! Flattens sparse, addressed records into one image and keeps the facts the
//! preview needs: address range, data ranges, gaps, and the applied base.

use super::{BLANK, DataSink, FileFacts, MAX_IMAGE_BYTES, line_error};
use serde::{Deserialize, Serialize};

/// The preview lists this many data ranges; the counts cover all of them.
const LISTED_RANGES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct AddressRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLayout {
    pub lowest_address: u32,
    pub highest_address: u32,
    /// The file address that maps to buffer offset 0.
    pub base_address: u32,
    pub data_bytes: u64,
    pub range_count: usize,
    pub ranges: Vec<AddressRange>,
    pub gap_count: usize,
    pub gap_bytes: u64,
    /// Bytes between the base address and the lowest data address.
    pub leading_fill: u64,
    pub fill: u8,
    pub start_address: Option<u32>,
    pub end_record: bool,
    /// Bytes defined more than once with the same value.
    pub duplicate_bytes: u64,
}

impl ImageLayout {
    /// A contiguous, zero-based file with an end record needs no preview.
    pub fn is_simple(&self) -> bool {
        self.lowest_address == 0 && self.gap_count == 0 && self.end_record
    }

    /// Checks a base address and returns the layout and size it produces.
    pub fn with_base(&self, base: u32) -> Result<(Self, usize), String> {
        if base > self.lowest_address {
            return Err(format!(
                "Data at 0x{:X} is below the base address 0x{base:X}.",
                self.lowest_address
            ));
        }
        let size = self.highest_address as u64 + 1 - base as u64;
        if size > MAX_IMAGE_BYTES as u64 {
            return Err(format!(
                "With base address 0x{base:X}, the image would be {size} bytes. The limit is 128 MiB."
            ));
        }
        let layout = Self {
            base_address: base,
            leading_fill: (self.lowest_address - base) as u64,
            ..self.clone()
        };
        Ok((layout, size as usize))
    }
}

/// A parsed record file, flattened from its lowest data address.
#[derive(Debug)]
pub struct AddressedImage {
    pub bytes: Vec<u8>,
    pub layout: ImageLayout,
}

impl AddressedImage {
    /// Reads the file twice: once for the bounds, then into a buffer of
    /// exactly that span, so memory stays proportional to the image.
    pub fn read(
        text: &[u8],
        parse: fn(&[u8], &mut DataSink) -> Result<FileFacts, String>,
    ) -> Result<Self, String> {
        let mut bounds: Option<(u64, u64)> = None;
        parse(text, &mut |line, address, data| {
            let last = address + data.len() as u64 - 1;
            if last > u32::MAX as u64 {
                return Err(line_error(
                    line,
                    format!("The address 0x{last:X} is beyond the 32-bit address space."),
                ));
            }
            let (low, high) = bounds.map_or((address, last), |(low, high)| {
                (low.min(address), high.max(last))
            });
            if high - low >= MAX_IMAGE_BYTES as u64 {
                return Err(line_error(
                    line,
                    format!("The data spans more than 128 MiB from the lowest address 0x{low:X}."),
                ));
            }
            bounds = Some((low, high));
            Ok(())
        })?;
        let (low, high) = bounds.ok_or("The file has no data records.")?;
        let span = (high - low + 1) as usize;
        let mut bytes = vec![BLANK; span];
        let mut defined = vec![0u64; span.div_ceil(64)];
        let mut duplicate_bytes = 0;
        let facts = parse(text, &mut |line, address, data| {
            let offset = (address - low) as usize;
            for (index, &value) in data.iter().enumerate() {
                let position = offset + index;
                let (word, bit) = (position / 64, 1u64 << (position % 64));
                if defined[word] & bit == 0 {
                    defined[word] |= bit;
                    bytes[position] = value;
                } else if bytes[position] == value {
                    duplicate_bytes += 1;
                } else {
                    return Err(line_error(
                        line,
                        format!(
                            "Data at 0x{:X} conflicts with an earlier record (0x{value:02X} here, 0x{:02X} before).",
                            low + position as u64,
                            bytes[position]
                        ),
                    ));
                }
            }
            Ok(())
        })?;
        let (ranges, range_count, data_bytes) = data_ranges(&defined, span, low as u32);
        let layout = ImageLayout {
            lowest_address: low as u32,
            highest_address: high as u32,
            base_address: low as u32,
            data_bytes,
            range_count,
            ranges,
            gap_count: range_count - 1,
            gap_bytes: span as u64 - data_bytes,
            leading_fill: 0,
            fill: BLANK,
            start_address: facts.start_address,
            end_record: facts.end_record,
            duplicate_bytes,
        };
        Ok(Self { bytes, layout })
    }

    /// Moves the image to `base`, filling the bytes before the data with blank.
    pub fn rebase(self, base: u32) -> Result<(Vec<u8>, ImageLayout), String> {
        let (layout, size) = self.layout.with_base(base)?;
        if layout.leading_fill == 0 {
            return Ok((self.bytes, layout));
        }
        let mut bytes = Vec::with_capacity(size);
        bytes.resize(layout.leading_fill as usize, BLANK);
        bytes.extend_from_slice(&self.bytes);
        Ok((bytes, layout))
    }
}

/// Returns the first listed ranges, the range count, and the defined byte count.
fn data_ranges(defined: &[u64], span: usize, low: u32) -> (Vec<AddressRange>, usize, u64) {
    let mut ranges = Vec::new();
    let mut count = 0;
    let mut data_bytes = 0;
    let mut position = 0;
    while let Some(start) = next_bit(defined, span, position, true) {
        let end = next_bit(defined, span, start, false).unwrap_or(span);
        count += 1;
        data_bytes += (end - start) as u64;
        if ranges.len() < LISTED_RANGES {
            ranges.push(AddressRange {
                start: low + start as u32,
                end: low + (end - 1) as u32,
            });
        }
        position = end;
    }
    (ranges, count, data_bytes)
}

/// Finds the next position at or after `from` whose bit equals `set`.
fn next_bit(words: &[u64], span: usize, from: usize, set: bool) -> Option<usize> {
    let mut word_index = from / 64;
    let mut mask = !0u64 << (from % 64);
    while word_index < words.len() {
        let word = if set {
            words[word_index]
        } else {
            !words[word_index]
        } & mask;
        if word != 0 {
            let position = word_index * 64 + word.trailing_zeros() as usize;
            return (position < span).then_some(position);
        }
        word_index += 1;
        mask = !0;
    }
    None
}
