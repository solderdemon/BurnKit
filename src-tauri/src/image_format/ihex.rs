//! Intel HEX: I8HEX, I16HEX (segment addressing), and I32HEX (linear addressing).

use super::{DataSink, FileFacts, decode_hex, end_address, line_error, push_hex, record_lines};

const DATA: u8 = 0x00;
const END_OF_FILE: u8 = 0x01;
const EXTENDED_SEGMENT: u8 = 0x02;
const START_SEGMENT: u8 = 0x03;
const EXTENDED_LINEAR: u8 = 0x04;
const START_LINEAR: u8 = 0x05;
const RECORD_BYTES: usize = 16;

pub fn parse(text: &[u8], sink: &mut DataSink) -> Result<FileFacts, String> {
    let mut facts = FileFacts::default();
    let mut upper: u64 = 0;
    for (line, record) in record_lines(text) {
        let error = |detail: &str| line_error(line, detail);
        if facts.end_record {
            return Err(error("Records follow the end record."));
        }
        let digits = record
            .strip_prefix(b":")
            .ok_or_else(|| error("The record does not start with ':'."))?;
        let bytes = decode_hex(digits).map_err(error)?;
        if bytes.len() < 5 {
            return Err(error("The record is too short."));
        }
        let count = bytes[0] as usize;
        if bytes.len() != count + 5 {
            return Err(error("The record length does not match its byte count."));
        }
        let (content, checksum) = bytes.split_at(bytes.len() - 1);
        let expected = content
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
            .wrapping_neg();
        if checksum[0] != expected {
            return Err(line_error(
                line,
                format!(
                    "The record checksum is 0x{:02X}, but its content requires 0x{expected:02X}.",
                    checksum[0]
                ),
            ));
        }
        let offset = u16::from_be_bytes([bytes[1], bytes[2]]) as u64;
        let data = &bytes[4..4 + count];
        match bytes[3] {
            DATA if data.is_empty() => {}
            DATA => {
                if offset + count as u64 > 0x10000 {
                    return Err(error(
                        "The record's data crosses a 64 KiB segment boundary.",
                    ));
                }
                sink(line, upper + offset, data)?;
            }
            END_OF_FILE if !data.is_empty() => {
                return Err(error("The end record must not contain data."));
            }
            END_OF_FILE => facts.end_record = true,
            EXTENDED_SEGMENT | EXTENDED_LINEAR => {
                let [high, low] = data else {
                    return Err(error("An extended address record must have 2 data bytes."));
                };
                let value = u16::from_be_bytes([*high, *low]) as u64;
                upper = if bytes[3] == EXTENDED_SEGMENT {
                    value << 4
                } else {
                    value << 16
                };
            }
            START_SEGMENT | START_LINEAR => {
                let &[a, b, c, d] = data else {
                    return Err(error("A start address record must have 4 data bytes."));
                };
                let start = if bytes[3] == START_SEGMENT {
                    (u16::from_be_bytes([a, b]) as u32) * 16 + u16::from_be_bytes([c, d]) as u32
                } else {
                    u32::from_be_bytes([a, b, c, d])
                };
                if facts.start_address.is_some_and(|known| known != start) {
                    return Err(error("The file sets two different start addresses."));
                }
                facts.start_address = Some(start);
            }
            other => {
                return Err(line_error(
                    line,
                    format!("Unsupported record type 0x{other:02X}."),
                ));
            }
        }
    }
    Ok(facts)
}

/// Writes 16-byte data records. Images that reach past 64 KiB use extended
/// linear address records (I32HEX), and no record crosses a 64 KiB boundary.
pub fn write(bytes: &[u8], base: u32, start_address: Option<u32>) -> Result<Vec<u8>, String> {
    let end = end_address(bytes, base)?;
    let linear = end > 0x10000;
    let mut output = Vec::with_capacity(bytes.len() * 3);
    let mut upper = None;
    let mut position = 0;
    while position < bytes.len() {
        let address = base as u64 + position as u64;
        let high = (address >> 16) as u16;
        if linear && upper != Some(high) {
            record(&mut output, EXTENDED_LINEAR, 0, &high.to_be_bytes());
            upper = Some(high);
        }
        let low = (address & 0xFFFF) as usize;
        let length = RECORD_BYTES.min(bytes.len() - position).min(0x10000 - low);
        record(
            &mut output,
            DATA,
            low as u16,
            &bytes[position..position + length],
        );
        position += length;
    }
    if let Some(start) = start_address {
        record(&mut output, START_LINEAR, 0, &start.to_be_bytes());
    }
    record(&mut output, END_OF_FILE, 0, &[]);
    Ok(output)
}

fn record(output: &mut Vec<u8>, kind: u8, offset: u16, data: &[u8]) {
    let mut content = Vec::with_capacity(data.len() + 4);
    content.push(data.len() as u8);
    content.extend_from_slice(&offset.to_be_bytes());
    content.push(kind);
    content.extend_from_slice(data);
    let checksum = content
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
        .wrapping_neg();
    output.push(b':');
    push_hex(output, &content);
    push_hex(output, &[checksum]);
    output.extend_from_slice(b"\r\n");
}
