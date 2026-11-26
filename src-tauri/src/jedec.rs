//! JEDEC fuse-map import. Each returned byte represents one fuse bit.

pub fn parse(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "JEDEC file is not ASCII text.")?;
    if !text.is_ascii() {
        return Err("JEDEC file is not ASCII text.".into());
    }
    let start = text.find('\x02').ok_or("JEDEC file is missing STX.")? + 1;
    let end = text[start..]
        .find('\x03')
        .ok_or("JEDEC file is missing ETX.")?
        + start;
    let body = &text[start..end];
    let fields: Vec<_> = body.split('*').map(str::trim).collect();
    let counts: Vec<_> = fields
        .iter()
        .filter_map(|field| field.strip_prefix("QF"))
        .collect();
    if counts.len() != 1 {
        return Err("JEDEC file must contain one QF fuse count.".into());
    }
    let count: usize = counts[0]
        .trim()
        .parse()
        .map_err(|_| "Invalid JEDEC fuse count.")?;
    if count == 0 || count > 1_000_000 {
        return Err("Unsupported JEDEC fuse count.".into());
    }
    if fields.contains(&"G1") {
        return Err("JEDEC security fuse programming is not supported.".into());
    }
    let mut default = None;
    for field in &fields {
        if (*field == "F0" || *field == "F1") && default.replace(u8::from(*field == "F1")).is_some()
        {
            return Err("Duplicate JEDEC default fuse value.".into());
        }
    }
    let mut fuses = vec![default.unwrap_or(0); count];
    let mut assigned = vec![false; count];
    for field in &fields {
        if let Some(rest) = field.strip_prefix('L') {
            let rest = rest.trim_start();
            let split = rest
                .find(char::is_whitespace)
                .ok_or("Invalid JEDEC fuse record.")?;
            let address: usize = rest[..split]
                .parse()
                .map_err(|_| "Invalid JEDEC fuse address.")?;
            let bits: Vec<_> = rest[split..]
                .bytes()
                .filter(|b| !b.is_ascii_whitespace())
                .collect();
            if bits.is_empty()
                || address
                    .checked_add(bits.len())
                    .is_none_or(|end| end > count)
            {
                return Err("JEDEC fuse record is outside the declared fuse map.".into());
            }
            for (index, bit) in bits.into_iter().enumerate() {
                let pos = address + index;
                if assigned[pos] || !matches!(bit, b'0' | b'1') {
                    return Err("Invalid or overlapping JEDEC fuse data.".into());
                }
                assigned[pos] = true;
                fuses[pos] = bit - b'0';
            }
        }
    }
    if assigned.iter().any(|value| !value) && default.is_none() {
        return Err("JEDEC fuse map is incomplete and has no default value.".into());
    }
    let checksums: Vec<_> = fields
        .iter()
        .filter_map(|field| field.strip_prefix('C'))
        .collect();
    if checksums.len() > 1 {
        return Err("Duplicate JEDEC fuse checksum.".into());
    }
    if let Some(checksum) = checksums.first() {
        let expected =
            u16::from_str_radix(checksum.trim(), 16).map_err(|_| "Invalid JEDEC fuse checksum.")?;
        let actual = fuses.chunks(8).fold(0u16, |sum, chunk| {
            let byte = chunk
                .iter()
                .enumerate()
                .fold(0u8, |value, (bit, fuse)| value | (fuse << bit));
            sum.wrapping_add(u16::from(byte))
        });
        if expected != actual {
            return Err("JEDEC fuse checksum does not match the fuse map.".into());
        }
    }
    Ok(fuses)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_defaults_records_and_checksum() {
        assert_eq!(
            parse(b"\x02note*QF10*F1*L2 0011*C00F6*\x03").unwrap(),
            vec![1, 1, 0, 0, 1, 1, 1, 1, 1, 1]
        );
        assert!(parse(b"\x02QF10*F1*L9 00*\x03").is_err());
        assert!(parse(b"\x02QF10*F1*C0000*\x03").is_err());
        assert!(parse(b"\x02QF10*L0 1*\x03").is_err());
    }
}
