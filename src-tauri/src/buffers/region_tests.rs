//! Buffers of an MCU's EEPROM: files opened for it, dumps read from it, and
//! the size rule of jobs and comparisons.

use super::*;
use crate::support;
use minipro_core::device::ProgrammerModel;

fn mcu() -> Device {
    support::find("ATMEGA328P@DIP28", ProgrammerModel::T48).unwrap()
}

fn open(store: &BufferStore, bytes: &[u8], region: MemoryRegion) -> BufferMetadata {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.bin");
    std::fs::write(&path, bytes).unwrap();
    match store.open_path(&path, region).unwrap() {
        OpenOutcome::Loaded { buffer } => buffer,
        OpenOutcome::Preview { preview } => panic!("unexpected preview {preview:?}"),
    }
}

#[test]
fn an_image_opened_for_the_eeprom_is_padded_to_the_eeprom() {
    let chip = mcu();
    let store = BufferStore::default();
    let image = open(&store, &[0x5A; 100], MemoryRegion::Data);
    assert_eq!(image.region, MemoryRegion::Data);
    let captured = store
        .capture_for_job(&image.reference, &chip, MemoryRegion::Data)
        .unwrap();
    assert_eq!(captured.len(), 1024);
    assert!(captured[..100].iter().all(|&b| b == 0x5A));
    assert!(captured[100..].iter().all(|&b| b == 0xFF));
    // Not a code image, and too large for the EEPROM is refused.
    assert!(
        store
            .capture_for_job(&image.reference, &chip, MemoryRegion::Code)
            .is_err()
    );
    let large = open(&store, &[0; 2048], MemoryRegion::Data);
    assert!(
        store
            .capture_for_job(&large.reference, &chip, MemoryRegion::Data)
            .is_err()
    );
    // A JEDEC file stays a fuse map whatever region it is opened for.
    let dir = tempfile::tempdir().unwrap();
    let jedec = dir.path().join("logic.jed");
    std::fs::write(&jedec, b"\x02QF8*F0*L0 1*\x03").unwrap();
    let OpenOutcome::Loaded { buffer } = store.open_path(&jedec, MemoryRegion::Data).unwrap()
    else {
        panic!("a JEDEC file loads at once");
    };
    assert_eq!(buffer.region, MemoryRegion::Fuses);
}

#[test]
fn an_eeprom_dump_has_the_eeprom_size_and_compares_with_an_eeprom_image() {
    let chip = mcu();
    let store = BufferStore::default();
    assert!(
        store
            .publish_dump(&chip, MemoryRegion::Data, vec![0xFF; 1023], None)
            .is_err()
    );
    let dump = store
        .publish_dump(&chip, MemoryRegion::Data, vec![0xFF; 1024], None)
        .unwrap();
    assert_eq!(dump.region, MemoryRegion::Data);
    assert_eq!(dump.source, "ATMEGA328P@DIP28 EEPROM dump");
    let image = open(&store, &[0x00; 16], MemoryRegion::Data);
    let summary = store
        .compare(&image.reference, &dump.reference, Some(&chip))
        .unwrap();
    // The image is padded to the EEPROM, so only its 16 bytes differ.
    assert_eq!(summary.padded_to, Some(1024));
    assert_eq!(summary.differing_bytes, 16);

    let code = open(&store, &[0x00; 16], MemoryRegion::Code);
    assert!(
        store
            .compare(&code.reference, &dump.reference, Some(&chip))
            .is_err()
    );
}

#[test]
fn each_region_keeps_its_last_image() {
    let store = BufferStore::default();
    let code = open(&store, &[0x0C; 32], MemoryRegion::Code);
    let data = open(&store, &[0x0D; 8], MemoryRegion::Data);
    assert_eq!(data.region, MemoryRegion::Data);

    let shown = store.show_region(MemoryRegion::Code).unwrap().unwrap();
    assert_eq!(shown, code);
    assert!(store.lock().unwrap().is_current(code.reference()));
    // A region without an image leaves the image shown.
    assert_eq!(
        store.show_region(MemoryRegion::Fuses).unwrap().unwrap(),
        code
    );
    assert_eq!(
        store.show_region(MemoryRegion::Data).unwrap().unwrap(),
        data
    );
    let regions: Vec<_> = store
        .region_images()
        .unwrap()
        .into_iter()
        .map(|(metadata, _)| metadata.region)
        .collect();
    assert_eq!(regions, [MemoryRegion::Code, MemoryRegion::Data]);
}
