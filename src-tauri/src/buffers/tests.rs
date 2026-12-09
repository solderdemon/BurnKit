use super::*;
use crate::jobs::MemoryRegion;
use crate::support;
use std::path::Path;

fn find(name: &str) -> minipro_core::error::Result<Device> {
    support::find(name, minipro_core::device::ProgrammerModel::T48)
}

fn target() -> Device {
    find("SST39SF040").unwrap()
}

/// Opens a file that must load without a preview.
fn load(store: &BufferStore, path: &Path) -> Result<BufferMetadata, String> {
    match store.open_path(path, MemoryRegion::Code)? {
        OpenOutcome::Loaded { buffer } => Ok(buffer),
        OpenOutcome::Preview { preview } => Err(format!("unexpected preview {preview:?}")),
    }
}

#[test]
fn jedec_map_requires_the_matching_pld_profile() {
    let chip = find("ATF22V10C(UES)").unwrap();
    let other = find("ATF22V10C").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("firmware.jed");
    std::fs::write(&file, b"\x02QF5892*F1*L0 0*\x03").unwrap();
    let store = BufferStore::default();
    let image = load(&store, &file).unwrap();
    assert_eq!(image.region, MemoryRegion::Fuses);
    let captured = store
        .capture_for_job(&image.reference, &chip, MemoryRegion::Fuses)
        .unwrap();
    assert_eq!(captured.len(), 5892);
    assert_eq!(captured[0], 0);
    assert_eq!(captured[1], 1);
    let compatible = store
        .capture_for_job(&image.reference, &other, MemoryRegion::Fuses)
        .unwrap();
    assert_eq!(compatible.len(), 5828);
    assert_eq!(&*compatible, &captured[..5828]);
    assert!(
        store
            .capture_for_job(&image.reference, &chip, MemoryRegion::Code)
            .is_err()
    );
}

#[test]
fn standard_atf16v8_jedec_survives_switching_to_the_fixed_powerdown_profile() {
    let standard = find("ATF16V8B").unwrap();
    let fixed = find("ATF16V8C").unwrap();
    let extended = find("ATF16V8CEXT").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("firmware.jed");
    std::fs::write(&file, b"\x02QF2194*F0*L0 1*\x03").unwrap();
    let store = BufferStore::default();
    let image = load(&store, &file).unwrap();
    let original = store
        .capture_for_job(&image.reference, &standard, MemoryRegion::Fuses)
        .unwrap();
    let normalized = store
        .capture_for_job(&image.reference, &fixed, MemoryRegion::Fuses)
        .unwrap();
    assert_eq!(original.len(), 2194);
    assert_eq!(original[0], 1);
    assert_eq!(normalized.len(), 2195);
    assert_eq!(&*original, &normalized[..2194]);
    assert_eq!(normalized[2194], 0);
    assert!(
        store
            .capture_for_job(&image.reference, &extended, MemoryRegion::Fuses)
            .is_err()
    );
    assert!(
        store
            .capture_for_job(&image.reference, &standard, MemoryRegion::Code)
            .is_err()
    );
}

#[test]
fn rom_image_loads_as_raw_binary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("firmware.rom");
    let original = [0x00, 0x7F, 0xFF];
    std::fs::write(&path, original).unwrap();
    let store = BufferStore::default();
    let image = load(&store, &path).unwrap();
    assert_eq!(image.source, "firmware.rom");
    assert_eq!(image.region, MemoryRegion::Code);
    assert_eq!(&*store.snapshot(&image.reference).unwrap().1, &original);
}

#[test]
fn raw_bin_round_trips_and_empty_import_preserves_previous_image() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("test.bin");
    let original = b"123456789";
    std::fs::write(&input, original).unwrap();
    let store = BufferStore::default();
    let image = load(&store, &input).unwrap();
    assert_eq!(image.crc32, "CBF43926");
    assert_eq!(image.size, original.len());
    assert_eq!(image.source, "test.bin");

    let output = dir.path().join("output.bin");
    std::fs::write(&output, [0xFF; 16]).unwrap();
    let (_, bytes) = store.snapshot(&image.reference).unwrap();
    commands::write_file(&output, &bytes).unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), original);

    std::fs::write(&input, []).unwrap();
    assert!(load(&store, &input).is_err());
    assert_eq!(&*store.snapshot(&image.reference).unwrap().1, original);

    assert_eq!(store.range(&image.reference, 6, 3).unwrap(), b"789");
    assert!(store.range(&image.reference, 6, 4).is_err());
    assert!(store.range(&image.reference, usize::MAX, 1).is_err());
    assert!(store.range(&image.reference, 0, 4097).is_err());
}

#[test]
fn dump_and_image_are_independent_and_jobs_capture_only_compatible_revisions() {
    let chip = target();
    let store = BufferStore::default();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.bin");
    std::fs::write(&path, [0xAA]).unwrap();
    let short_image = load(&store, &path).unwrap();
    let size = chip.code_memory_bytes();
    let padded = store
        .capture_for_job(&short_image.reference, &chip, MemoryRegion::Code)
        .unwrap();
    assert_eq!(padded.len(), size);
    assert_eq!(padded[0], 0xAA);
    assert!(padded[1..].iter().all(|byte| *byte == 0xFF));

    std::fs::write(&path, vec![0xAB; size + 1]).unwrap();
    let oversized = load(&store, &path).unwrap();
    assert!(
        store
            .capture_for_job(&oversized.reference, &chip, MemoryRegion::Code)
            .is_err()
    );

    std::fs::write(&path, vec![0xAA; size]).unwrap();
    let short_image = load(&store, &path).unwrap();

    let dump = store
        .publish_dump(&chip, MemoryRegion::Code, vec![0xBB; size], None)
        .unwrap();
    assert!(
        store
            .publish_dump(&chip, MemoryRegion::Code, vec![0xCC; size - 1], None)
            .is_err()
    );
    assert_eq!(store.range(&dump.reference, 0, 1).unwrap(), [0xBB]);
    assert_eq!(store.range(&short_image.reference, 0, 1).unwrap(), [0xAA]);

    std::fs::write(&path, vec![0xDD; size]).unwrap();
    let image = load(&store, &path).unwrap();
    let captured = store
        .capture_for_job(&image.reference, &chip, MemoryRegion::Code)
        .unwrap();
    assert_eq!(captured.len(), size);
    assert!(
        store
            .capture_for_job(&image.reference, &chip, MemoryRegion::Data)
            .is_err()
    );
    assert!(store.snapshot(&short_image.reference).is_err());

    std::fs::write(&path, vec![0xEE; size]).unwrap();
    load(&store, &path).unwrap();
    assert!(store.snapshot(&image.reference).is_err());
    assert_eq!(captured[0], 0xDD);
    assert_eq!(store.range(&dump.reference, 0, 1).unwrap(), [0xBB]);
}

fn hex_record(kind: u8, offset: u16, data: &[u8]) -> String {
    let mut content = vec![data.len() as u8];
    content.extend_from_slice(&offset.to_be_bytes());
    content.push(kind);
    content.extend_from_slice(data);
    content.push(
        content
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
            .wrapping_neg(),
    );
    let digits: String = content.iter().map(|byte| format!("{byte:02X}")).collect();
    format!(":{digits}\n")
}

fn current_image(store: &BufferStore) -> Option<BufferMetadata> {
    let buffers = store.lock().unwrap();
    buffers.image.as_ref().map(|buffer| buffer.metadata.clone())
}

fn preview(store: &BufferStore, path: &Path) -> ImportPreview {
    match store.open_path(path, MemoryRegion::Code).unwrap() {
        OpenOutcome::Preview { preview } => preview,
        OpenOutcome::Loaded { buffer } => panic!("expected a preview, loaded {buffer:?}"),
    }
}

#[test]
fn contiguous_zero_based_hex_loads_without_a_preview() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("firmware.bin");
    let text = hex_record(0, 0, b"123456789") + ":00000001FF\n";
    std::fs::write(&path, text).unwrap();
    let store = BufferStore::default();
    let image = load(&store, &path).unwrap();
    assert_eq!(image.format, Some(ImageFormat::IntelHex));
    assert_eq!(image.crc32, "CBF43926");
    assert_eq!(image.layout.unwrap().base_address, 0);
}

#[test]
fn based_hex_waits_for_confirmation_and_keeps_its_base_when_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eprom.hex");
    let text = hex_record(4, 0, &[0x00, 0x0F])
        + &hex_record(0, 0x0000, &[1, 2])
        + &hex_record(0, 0x8000, &[3])
        + ":00000001FF\n";
    std::fs::write(&path, text).unwrap();
    let store = BufferStore::default();
    let first = preview(&store, &path);
    assert_eq!(first.layout.lowest_address, 0xF0000);
    assert_eq!(first.layout.gap_count, 1);
    assert!(current_image(&store).is_none());

    let second = preview(&store, &path);
    assert!(store.confirm_import(first.token, 0xF0000).is_err());
    assert_eq!(
        store.confirm_import(second.token, 0xF0001).unwrap_err(),
        "Data at 0xF0000 is below the base address 0xF0001."
    );
    let image = store.confirm_import(second.token, 0xE0000).unwrap();
    assert_eq!(image.size, 0x18001);
    let layout = image.layout.clone().unwrap();
    assert_eq!(layout.base_address, 0xE0000);
    assert_eq!(layout.leading_fill, 0x10000);
    assert!(store.confirm_import(second.token, 0xE0000).is_err());

    let (_, bytes) = store.snapshot(&image.reference).unwrap();
    assert_eq!(&bytes[0x10000..0x10003], &[1, 2, 0xFF]);
    let formats = [
        ImageFormat::IntelHex,
        ImageFormat::SRecord,
        ImageFormat::Bin,
    ];
    let saved: Vec<_> = formats
        .iter()
        .map(|format| {
            let (_, output) = store.export(&image.reference, *format).unwrap();
            let saved = dir.path().join(format!("saved.{}", format.extension()));
            commands::write_file(&saved, &output).unwrap();
            saved
        })
        .collect();
    for (format, saved) in formats.into_iter().zip(saved) {
        // A based file is shown in the preview again, now without gaps.
        let reopened = match store.open_path(&saved, MemoryRegion::Code).unwrap() {
            OpenOutcome::Loaded { buffer } => buffer,
            OpenOutcome::Preview { preview } => {
                assert_eq!(preview.layout.lowest_address, 0xE0000);
                assert_eq!(preview.layout.gap_count, 0);
                store.confirm_import(preview.token, 0xE0000).unwrap()
            }
        };
        assert_eq!(reopened.format, Some(format));
        assert_eq!(reopened.size, image.size);
        assert_eq!(reopened.crc32, image.crc32, "{format:?}");
    }
}

#[test]
fn cancelled_import_leaves_the_current_image() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("a.bin");
    std::fs::write(&bin, [7]).unwrap();
    let store = BufferStore::default();
    let current = load(&store, &bin).unwrap();
    let hex = dir.path().join("gap.hex");
    std::fs::write(&hex, hex_record(0, 0, &[1]) + &hex_record(0, 4, &[2])).unwrap();
    let pending = preview(&store, &hex);
    assert!(!pending.layout.end_record);
    store.cancel_import(pending.token).unwrap();
    assert!(store.confirm_import(pending.token, 0).is_err());
    assert_eq!(current_image(&store).unwrap(), current);
}

#[test]
fn parse_errors_name_the_format_and_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.s19");
    std::fs::write(&path, "S1070000010203040A\n").unwrap();
    assert_eq!(
        BufferStore::default()
            .open_path(&path, MemoryRegion::Code)
            .unwrap_err(),
        "Could not read the file as S-Record. Line 1: The record checksum is 0x0A, but its content requires 0xEE."
    );
    let text = dir.path().join("notes.txt");
    std::fs::write(&text, "not an image\n").unwrap();
    assert!(
        BufferStore::default()
            .open_path(&text, MemoryRegion::Code)
            .is_err()
    );
}

#[test]
fn oversized_hex_images_are_rejected_for_the_chip_before_any_job() {
    let chip = target();
    let size = chip.code_memory_bytes();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.hex");
    let records: String = (0..=size / 16)
        .map(|index| {
            let address = index * 16;
            let mut text = String::new();
            if address % 0x10000 == 0 {
                text += &hex_record(4, 0, &((address >> 16) as u16).to_be_bytes());
            }
            text + &hex_record(0, address as u16, &[0x5A; 16])
        })
        .collect();
    std::fs::write(&path, records + ":00000001FF\n").unwrap();
    let store = BufferStore::default();
    let image = load(&store, &path).unwrap();
    assert_eq!(image.size, size + 16);
    assert_eq!(
        store
            .capture_for_job(&image.reference, &chip, MemoryRegion::Code)
            .unwrap_err(),
        format!(
            "The image has {} bytes. The selected chip holds {size} bytes for this region.",
            size + 16
        )
    );

    std::fs::write(&path, hex_record(0, 0, &[0x5A; 16]) + ":00000001FF\n").unwrap();
    let short = load(&store, &path).unwrap();
    let padded = store
        .capture_for_job(&short.reference, &chip, MemoryRegion::Code)
        .unwrap();
    assert_eq!(padded.len(), size);
    assert!(padded[16..].iter().all(|byte| *byte == 0xFF));
}

#[test]
fn file_size_limits_depend_on_the_detected_format() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("huge.bin");
    std::fs::File::create(&bin)
        .unwrap()
        .set_len(128 * 1024 * 1024 + 1)
        .unwrap();
    let store = BufferStore::default();
    assert_eq!(
        store.open_path(&bin, MemoryRegion::Code).unwrap_err(),
        "Images larger than 128 MiB are unsupported."
    );
    let hex = dir.path().join("huge.hex");
    std::fs::write(&hex, hex_record(0, 0, &[1])).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&hex)
        .unwrap()
        .set_len(512 * 1024 * 1024 + 1)
        .unwrap();
    assert_eq!(
        store.open_path(&hex, MemoryRegion::Code).unwrap_err(),
        "Files larger than 512 MiB are unsupported."
    );
}
