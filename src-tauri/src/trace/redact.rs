//! Removes the programmer's identity from recorded system-info replies.

use std::ops::Range;

/// First byte of the system-info (`GET_INFO`) command on every model.
pub const CMD_GET_INFO: u8 = 0x00;

/// Byte ranges holding the device code and serial number in a system-info
/// reply, chosen by the device-type byte at offset 6 as the library's
/// parsers do (`protocol/tl866a.rs`, `protocol/tl866iiplus.rs`).
fn identity_ranges(reply: &[u8]) -> [Range<usize>; 2] {
    match reply.get(6) {
        // TL866A and TL866CS.
        Some(1 | 2) => [7..15, 15..39],
        // TL866II+.
        Some(5) => [8..16, 16..36],
        // T56, T48, and T76.
        Some(6..=8) => [24..32, 32..56],
        // Unknown layout: cover every range any known layout uses.
        _ => [7..32, 32..56],
    }
}

/// Zero the device code and serial number in `reply`. Returns true when
/// any byte was in range, so the record can be marked as redacted.
pub fn redact_system_info(reply: &mut [u8]) -> bool {
    let mut redacted = false;
    for range in identity_ranges(reply) {
        let end = range.end.min(reply.len());
        if range.start < end {
            reply[range.start..end].fill(0);
            redacted = true;
        }
    }
    redacted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_bytes_are_zeroed_for_each_layout() {
        let mut t48 = vec![0xAA; 64];
        t48[6] = 7;
        assert!(redact_system_info(&mut t48));
        assert!(
            t48[..24]
                .iter()
                .enumerate()
                .all(|(i, &b)| i == 6 || b == 0xAA)
        );
        assert!(t48[24..56].iter().all(|&b| b == 0));
        assert!(t48[56..].iter().all(|&b| b == 0xAA));

        let mut tl866a = vec![0xAA; 40];
        tl866a[6] = 1;
        assert!(redact_system_info(&mut tl866a));
        assert!(tl866a[7..39].iter().all(|&b| b == 0));
        assert_eq!(tl866a[39], 0xAA);

        let mut short = vec![0xAA; 5];
        assert!(!redact_system_info(&mut short));
        assert_eq!(short, vec![0xAA; 5]);
    }
}
