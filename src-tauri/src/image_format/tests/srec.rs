use super::{pattern, read, round_trip, s_record};
use crate::image_format::ImageFormat::SRecord;

fn data_kinds(text: &[u8]) -> Vec<String> {
    let text = String::from_utf8(text.to_vec()).unwrap();
    let mut kinds: Vec<String> = text.lines().map(|line| line[..2].to_string()).collect();
    kinds.dedup();
    kinds
}

#[test]
fn address_width_follows_the_highest_address() {
    let s1 = round_trip(SRecord, &pattern(0x10000), 0);
    assert_eq!(data_kinds(&s1), ["S0", "S1", "S5", "S9"]);
    let s2 = round_trip(SRecord, &pattern(0x10001), 0);
    assert_eq!(data_kinds(&s2), ["S0", "S2", "S5", "S8"]);
    let based = round_trip(SRecord, &pattern(0x10000), 0xF0000);
    assert_eq!(data_kinds(&based), ["S0", "S2", "S5", "S8"]);
    let s3 = round_trip(SRecord, &pattern(0x1_0000), 0xFF_8000);
    assert_eq!(data_kinds(&s3), ["S0", "S3", "S5", "S7"]);
    round_trip(SRecord, &pattern(16), 0xFFFF_FFF0);
}

#[test]
fn more_than_65535_records_use_a_24_bit_count() {
    let text = round_trip(SRecord, &pattern(0x10_0010), 0);
    assert_eq!(data_kinds(&text), ["S0", "S2", "S6", "S8"]);
}

#[test]
fn bad_checksum_and_malformed_records_name_the_line() {
    let cases = [
        (
            "S1070000010203040A\n",
            "Line 1: The record checksum is 0x0A, but its content requires 0xEE.",
        ),
        (
            "X1070000010203040A\n",
            "Line 1: The record does not start with 'S'.",
        ),
        ("S\n", "Line 1: The record is too short."),
        ("SX0300\n", "Line 1: The record type is not a digit."),
        (
            "S10300\n",
            "Line 1: The record length does not match its byte count.",
        ),
        ("S1020000\n", "Line 1: The record is too short."),
        (
            "S10G0000\n",
            "Line 1: The record contains a character that is not a hex digit.",
        ),
    ];
    for (text, message) in cases {
        assert_eq!(read(SRecord, text).unwrap_err(), message, "{text}");
    }
}

#[test]
fn unsupported_record_type_is_rejected() {
    let text = s_record(1, 0, 2, &[1]) + &s_record(4, 0, 2, &[]);
    assert_eq!(
        read(SRecord, &text).unwrap_err(),
        "Line 2: Unsupported record type S4."
    );
}

#[test]
fn count_record_must_match_the_data_records() {
    let text = s_record(1, 0, 2, &[1]) + &s_record(5, 2, 2, &[]) + &s_record(9, 0, 2, &[]);
    assert_eq!(
        read(SRecord, &text).unwrap_err(),
        "Line 2: The record count is 2, but the file has 1 data records."
    );
}

#[test]
fn end_record_carries_the_start_address_and_nothing_may_follow() {
    let text = s_record(2, 0xF0000, 3, &[1, 2]) + &s_record(8, 0xF0001, 3, &[]);
    let image = read(SRecord, &text).unwrap();
    assert_eq!(image.layout.start_address, Some(0xF0001));
    assert_eq!(image.layout.lowest_address, 0xF0000);
    assert!(image.layout.end_record);

    let after = text + &s_record(1, 0, 2, &[1]);
    assert_eq!(
        read(SRecord, &after).unwrap_err(),
        "Line 3: Records follow the end record."
    );
    let missing = read(SRecord, &s_record(1, 0, 2, &[1])).unwrap();
    assert!(!missing.layout.end_record);
}

#[test]
fn gaps_and_overlaps() {
    let text = s_record(1, 0x0000, 2, &[1, 2])
        + &s_record(1, 0x0010, 2, &[3])
        + &s_record(1, 0x0001, 2, &[2])
        + &s_record(1, 0x0020, 2, &[4, 5])
        + &s_record(9, 0, 2, &[]);
    let image = read(SRecord, &text).unwrap();
    let layout = &image.layout;
    assert_eq!(layout.range_count, 3);
    assert_eq!(layout.gap_count, 2);
    assert_eq!(layout.gap_bytes, 0x22 - 5);
    assert_eq!(layout.data_bytes, 5);
    assert_eq!(layout.duplicate_bytes, 1);
    assert_eq!(layout.ranges[1].start, 0x10);
    assert_eq!(layout.ranges[1].end, 0x10);
    assert_eq!(image.bytes[0x0F], 0xFF);

    let conflict = s_record(1, 0, 2, &[1, 2]) + &s_record(1, 1, 2, &[7]);
    assert_eq!(
        read(SRecord, &conflict).unwrap_err(),
        "Line 2: Data at 0x1 conflicts with an earlier record (0x07 here, 0x02 before)."
    );
}

#[test]
fn addresses_past_32_bits_are_rejected() {
    let text = s_record(3, 0xFFFF_FFF8, 4, &[0; 16]);
    assert_eq!(
        read(SRecord, &text).unwrap_err(),
        "Line 1: The address 0x100000007 is beyond the 32-bit address space."
    );
}
