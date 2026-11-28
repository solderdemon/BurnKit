use super::{hex_record, read};
use crate::image_format::ImageFormat::IntelHex;

fn based_file() -> String {
    hex_record(4, 0, &[0x00, 0x0F]) + &hex_record(0, 0x0010, &[0xAA, 0xBB]) + ":00000001FF\n"
}

#[test]
fn rebasing_below_the_lowest_address_fills_the_front() {
    let image = read(IntelHex, &based_file()).unwrap();
    let (bytes, layout) = image.rebase(0xF0000).unwrap();
    assert_eq!(layout.base_address, 0xF0000);
    assert_eq!(layout.leading_fill, 0x10);
    assert_eq!(bytes.len(), 0x12);
    assert!(bytes[..0x10].iter().all(|byte| *byte == 0xFF));
    assert_eq!(&bytes[0x10..], &[0xAA, 0xBB]);

    let image = read(IntelHex, &based_file()).unwrap();
    let (bytes, layout) = image.rebase(0xF0010).unwrap();
    assert_eq!(layout.leading_fill, 0);
    assert_eq!(bytes, [0xAA, 0xBB]);
}

#[test]
fn a_base_above_the_data_or_too_far_below_it_is_rejected() {
    let image = read(IntelHex, &based_file()).unwrap();
    assert_eq!(
        image.layout.with_base(0xF0011).unwrap_err(),
        "Data at 0xF0010 is below the base address 0xF0011."
    );
    let far = hex_record(4, 0, &[0x08, 0x00]) + &hex_record(0, 0, &[1]) + ":00000001FF\n";
    let image = read(IntelHex, &far).unwrap();
    assert_eq!(
        image.layout.with_base(0).unwrap_err(),
        "With base address 0x0, the image would be 134217729 bytes. The limit is 128 MiB."
    );
    assert!(image.layout.with_base(1).is_ok());
}

#[test]
fn many_ranges_are_counted_but_only_the_first_are_listed() {
    let records: String = (0..100u16)
        .map(|index| hex_record(0, index * 4, &[index as u8]))
        .collect();
    let image = read(IntelHex, &(records + ":00000001FF\n")).unwrap();
    assert_eq!(image.layout.range_count, 100);
    assert_eq!(image.layout.gap_count, 99);
    assert_eq!(image.layout.gap_bytes, 99 * 3);
    assert_eq!(image.layout.ranges.len(), 64);
    assert_eq!(image.layout.ranges[63].start, 63 * 4);
}

#[test]
fn ranges_spanning_bitmap_words_are_found() {
    let text = hex_record(0, 0x3E, &[1; 70]) + &hex_record(0, 0x100, &[2]) + ":00000001FF\n";
    let image = read(IntelHex, &text).unwrap();
    let ranges = &image.layout.ranges;
    assert_eq!(ranges.len(), 2);
    assert_eq!((ranges[0].start, ranges[0].end), (0x3E, 0x3E + 69));
    assert_eq!((ranges[1].start, ranges[1].end), (0x100, 0x100));
}
