use super::{hex_record, pattern, read, round_trip};
use crate::image_format::ImageFormat::IntelHex;

const END: &str = ":00000001FF\n";

fn file(records: &[String]) -> String {
    records.concat() + END
}

#[test]
fn sixteen_bit_images_up_to_64_kib_use_no_extended_records() {
    let text = round_trip(IntelHex, &pattern(0x10000), 0);
    let text = String::from_utf8(text).unwrap();
    assert!(!text.contains(":02000004"));
    assert!(text.ends_with(":00000001FF\r\n"));
    assert_eq!(text.lines().count(), 0x10000 / 16 + 2);
}

#[test]
fn one_byte_past_64_kib_switches_to_extended_linear_addressing() {
    let text = round_trip(IntelHex, &pattern(0x10001), 0);
    let text = String::from_utf8(text).unwrap();
    assert!(text.starts_with(":020000040000FA\r\n"));
    assert!(text.contains(":020000040001F9\r\n"));
}

#[test]
fn records_split_at_a_64_kib_boundary_inside_the_image() {
    let text = round_trip(IntelHex, &pattern(40), 0xFFF8);
    let text = String::from_utf8(text).unwrap();
    // 8 bytes before the boundary, then the upper address changes.
    assert!(text.contains(":08FFF800"));
    assert!(text.contains(":020000040001F9\r\n:10000000"));
}

#[test]
fn twenty_four_and_thirty_two_bit_addresses_round_trip() {
    round_trip(IntelHex, &pattern(0x20010), 0xF0000);
    round_trip(IntelHex, &pattern(300), 0x0800_0000);
    round_trip(IntelHex, &pattern(16), 0xFFFF_FFF0);
}

#[test]
fn based_eprom_image_keeps_its_address_range() {
    let text = file(&[
        hex_record(4, 0, &[0x00, 0x0F]),
        hex_record(0, 0x0000, &[1, 2, 3, 4]),
        hex_record(0, 0xFFFC, &[5, 6, 7, 8]),
        hex_record(5, 0, &[0x00, 0x0F, 0xFF, 0xF0]),
    ]);
    let image = read(IntelHex, &text).unwrap();
    let layout = &image.layout;
    assert_eq!(layout.lowest_address, 0xF0000);
    assert_eq!(layout.highest_address, 0xFFFFF);
    assert_eq!(layout.base_address, 0xF0000);
    assert_eq!(layout.range_count, 2);
    assert_eq!(layout.gap_count, 1);
    assert_eq!(layout.gap_bytes, 0x10000 - 8);
    assert_eq!(layout.start_address, Some(0xFFFF0));
    assert!(!layout.is_simple());
    assert_eq!(image.bytes.len(), 0x10000);
    assert_eq!(&image.bytes[..5], &[1, 2, 3, 4, 0xFF]);
    assert_eq!(&image.bytes[0xFFFC..], &[5, 6, 7, 8]);
}

#[test]
fn segment_addressing_and_start_segment_address() {
    let text = file(&[
        hex_record(2, 0, &[0x10, 0x00]),
        hex_record(0, 0x0010, &[0xAA]),
        hex_record(3, 0, &[0xF0, 0x00, 0xFF, 0xF0]),
    ]);
    let image = read(IntelHex, &text).unwrap();
    assert_eq!(image.layout.lowest_address, 0x10010);
    assert_eq!(image.layout.start_address, Some(0xFFFF0));
}

#[test]
fn bad_checksum_names_the_line_and_both_values() {
    let text = format!("{}:0400000001020304F1\n{END}", hex_record(0, 0, &[0]));
    assert_eq!(
        read(IntelHex, &text).unwrap_err(),
        "Line 2: The record checksum is 0xF1, but its content requires 0xF2."
    );
}

#[test]
fn malformed_records_are_rejected_with_their_line() {
    let cases = [
        ("10000000\n", "Line 1: The record does not start with ':'."),
        (
            ":0000001\n",
            "Line 1: The record has an odd number of hex digits.",
        ),
        (
            ":0Z00000000\n",
            "Line 1: The record contains a character that is not a hex digit.",
        ),
        (":000000\n", "Line 1: The record is too short."),
        (
            ":0200000001FD\n",
            "Line 1: The record length does not match its byte count.",
        ),
    ];
    for (text, message) in cases {
        assert_eq!(read(IntelHex, text).unwrap_err(), message, "{text}");
    }
}

#[test]
fn unsupported_record_type_is_rejected() {
    let text = file(&[hex_record(0, 0, &[1]), hex_record(6, 0, &[])]);
    assert_eq!(
        read(IntelHex, &text).unwrap_err(),
        "Line 2: Unsupported record type 0x06."
    );
}

#[test]
fn record_shape_rules_are_enforced() {
    let crossing = file(&[hex_record(0, 0xFFF8, &[0; 16])]);
    assert_eq!(
        read(IntelHex, &crossing).unwrap_err(),
        "Line 1: The record's data crosses a 64 KiB segment boundary."
    );
    let after_end = format!("{END}{}", hex_record(0, 0, &[1]));
    assert_eq!(
        read(IntelHex, &after_end).unwrap_err(),
        "Line 2: Records follow the end record."
    );
    let bad_extended = file(&[hex_record(4, 0, &[1])]);
    assert_eq!(
        read(IntelHex, &bad_extended).unwrap_err(),
        "Line 1: An extended address record must have 2 data bytes."
    );
    let bad_end = hex_record(1, 0, &[1]);
    assert_eq!(
        read(IntelHex, &bad_end).unwrap_err(),
        "Line 1: The end record must not contain data."
    );
    let two_starts = file(&[
        hex_record(0, 0, &[1]),
        hex_record(5, 0, &[0, 0, 0, 1]),
        hex_record(5, 0, &[0, 0, 0, 2]),
    ]);
    assert_eq!(
        read(IntelHex, &two_starts).unwrap_err(),
        "Line 3: The file sets two different start addresses."
    );
}

#[test]
fn missing_end_record_loads_but_is_flagged() {
    let image = read(IntelHex, &hex_record(0, 0, &[1, 2])).unwrap();
    assert!(!image.layout.end_record);
    assert!(!image.layout.is_simple());
}

#[test]
fn identical_overlap_is_accepted_and_conflicting_overlap_is_rejected() {
    let identical = file(&[
        hex_record(0, 0, &[1, 2, 3, 4]),
        hex_record(0, 2, &[3, 4, 5]),
    ]);
    let image = read(IntelHex, &identical).unwrap();
    assert_eq!(image.bytes, [1, 2, 3, 4, 5]);
    assert_eq!(image.layout.duplicate_bytes, 2);
    assert!(image.layout.is_simple());

    let conflicting = file(&[hex_record(0, 0, &[1, 2, 3, 4]), hex_record(0, 3, &[9])]);
    assert_eq!(
        read(IntelHex, &conflicting).unwrap_err(),
        "Line 2: Data at 0x3 conflicts with an earlier record (0x09 here, 0x04 before)."
    );
}

#[test]
fn data_spanning_more_than_128_mib_is_rejected_at_the_record_that_exceeds_it() {
    let text = file(&[
        hex_record(0, 0, &[1]),
        hex_record(4, 0, &[0x08, 0x00]),
        hex_record(0, 0, &[2]),
    ]);
    assert_eq!(
        read(IntelHex, &text).unwrap_err(),
        "Line 3: The data spans more than 128 MiB from the lowest address 0x0."
    );
    let limit = file(&[
        hex_record(0, 0, &[1]),
        hex_record(4, 0, &[0x07, 0xFF]),
        hex_record(0, 0xFFFF, &[2]),
    ]);
    assert_eq!(read(IntelHex, &limit).unwrap().bytes.len(), 128 << 20);
}

#[test]
fn a_file_without_data_is_rejected() {
    assert_eq!(
        read(IntelHex, END).unwrap_err(),
        "The file has no data records."
    );
}

#[test]
fn crlf_blank_lines_and_lowercase_digits_are_accepted() {
    let text = "\r\n:0400000001020304f2\r\n\r\n:00000001ff\r\n";
    let image = read(IntelHex, text).unwrap();
    assert_eq!(image.bytes, [1, 2, 3, 4]);
}
