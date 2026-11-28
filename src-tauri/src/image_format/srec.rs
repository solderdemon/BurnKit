//! Motorola S-Record: S1/S2/S3 data with 16-, 24-, and 32-bit addresses.

use super::{DataSink, FileFacts, decode_hex, end_address, line_error, push_hex, record_lines};

const RECORD_BYTES: usize = 16;

pub fn parse(text: &[u8], sink: &mut DataSink) -> Result<FileFacts, String> {
    let mut facts = FileFacts::default();
    let mut data_records: u64 = 0;
    let mut count_record = None;
    for (line, record) in record_lines(text) {
        let error = |detail: &str| line_error(line, detail);
        if facts.end_record {
            return Err(error("Records follow the end record."));
        }
        let rest = record
            .strip_prefix(b"S")
            .ok_or_else(|| error("The record does not start with 'S'."))?;
        let (&kind, digits) = rest
            .split_first()
            .ok_or_else(|| error("The record is too short."))?;
        if !kind.is_ascii_digit() {
            return Err(error("The record type is not a digit."));
        }
        let address_bytes = match kind {
            b'0' | b'1' | b'5' | b'9' => 2,
            b'2' | b'6' | b'8' => 3,
            b'3' | b'7' => 4,
            _ => {
                return Err(line_error(
                    line,
                    format!("Unsupported record type S{}.", kind as char),
                ));
            }
        };
        let bytes = decode_hex(digits).map_err(error)?;
        let Some((&count, _)) = bytes.split_first() else {
            return Err(error("The record is too short."));
        };
        if bytes.len() != count as usize + 1 {
            return Err(error("The record length does not match its byte count."));
        }
        if (count as usize) < address_bytes + 1 {
            return Err(error("The record is too short."));
        }
        let (content, checksum) = bytes.split_at(bytes.len() - 1);
        let expected = !content
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        if checksum[0] != expected {
            return Err(line_error(
                line,
                format!(
                    "The record checksum is 0x{:02X}, but its content requires 0x{expected:02X}.",
                    checksum[0]
                ),
            ));
        }
        let address = content[1..=address_bytes]
            .iter()
            .fold(0u64, |value, byte| value << 8 | *byte as u64);
        let data = &content[1 + address_bytes..];
        match kind {
            b'0' => {}
            b'1' | b'2' | b'3' => {
                data_records += 1;
                if !data.is_empty() {
                    sink(line, address, data)?;
                }
            }
            b'5' | b'6' if !data.is_empty() => {
                return Err(error("A count record must not contain data."));
            }
            b'5' | b'6' => count_record = Some((line, address)),
            _ if !data.is_empty() => {
                return Err(error("An end record must not contain data."));
            }
            _ => {
                facts.start_address = Some(address as u32);
                facts.end_record = true;
            }
        }
    }
    if let Some((line, expected)) = count_record
        && expected != data_records
    {
        return Err(line_error(
            line,
            format!(
                "The record count is {expected}, but the file has {data_records} data records."
            ),
        ));
    }
    Ok(facts)
}

/// Writes 16-byte records, choosing S1/S9, S2/S8, or S3/S7 by the highest
/// address, followed by a count record and the end record with the start address.
pub fn write(bytes: &[u8], base: u32, start_address: Option<u32>) -> Result<Vec<u8>, String> {
    let end = end_address(bytes, base)?;
    let highest = (end - 1).max(start_address.unwrap_or(0) as u64);
    let (data_kind, end_kind, width) = if highest <= 0xFFFF {
        (b'1', b'9', 2)
    } else if highest <= 0xFF_FFFF {
        (b'2', b'8', 3)
    } else {
        (b'3', b'7', 4)
    };
    let mut output = Vec::with_capacity(bytes.len() * 3);
    record(&mut output, b'0', 0, 2, &[]);
    let mut records: u64 = 0;
    for (index, chunk) in bytes.chunks(RECORD_BYTES).enumerate() {
        let address = base as u64 + (index * RECORD_BYTES) as u64;
        record(&mut output, data_kind, address, width, chunk);
        records += 1;
    }
    if records <= 0xFFFF {
        record(&mut output, b'5', records, 2, &[]);
    } else if records <= 0xFF_FFFF {
        record(&mut output, b'6', records, 3, &[]);
    }
    record(
        &mut output,
        end_kind,
        start_address.unwrap_or(0) as u64,
        width,
        &[],
    );
    Ok(output)
}

fn record(output: &mut Vec<u8>, kind: u8, address: u64, width: usize, data: &[u8]) {
    let mut content = Vec::with_capacity(data.len() + width + 1);
    content.push((width + data.len() + 1) as u8);
    content.extend_from_slice(&address.to_be_bytes()[8 - width..]);
    content.extend_from_slice(data);
    let checksum = !content
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    output.push(b'S');
    output.push(kind);
    push_hex(output, &content);
    push_hex(output, &[checksum]);
    output.extend_from_slice(b"\r\n");
}
