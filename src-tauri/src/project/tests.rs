use super::*;
use crate::{buffers::BufferMetadata, image_format::ImageFormat};

const MCU: &str = "ATMEGA328P@DIP28";

fn mcu() -> Device {
    support::find(MCU, ProgrammerModel::T48).unwrap()
}

fn image(region: MemoryRegion, bytes: &[u8]) -> RegionImage {
    RegionImage {
        region,
        source: format!("{}.bin", region.label()),
        format: Some(ImageFormat::Bin),
        layout: None,
        bytes: bytes.to_vec(),
    }
}

fn request() -> SaveRequest {
    SaveRequest {
        chip: MCU.into(),
        program: Some(ProgramOptions {
            erase: false,
            ..ProgramOptions::default()
        }),
        config: Some(vec![ConfigValue {
            name: "lfuse".into(),
            value: 0xE2,
        }]),
    }
}

fn saved_store(images: Vec<RegionImage>) -> (tempfile::TempDir, std::path::PathBuf) {
    let store = BufferStore::default();
    store.replace_images(images, MemoryRegion::Code).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("board.burnkit");
    save(&path, &store, &mcu(), request()).unwrap();
    (folder, path)
}

fn shown(list: &BufferList) -> BufferMetadata {
    serde_json::from_value(serde_json::to_value(list).unwrap()["image"].clone()).unwrap()
}

#[test]
fn a_project_reopens_with_its_chip_images_steps_and_config() {
    let (_folder, path) = saved_store(vec![
        image(MemoryRegion::Data, &[1, 2, 3]),
        image(MemoryRegion::Code, &[0xAA; 64]),
    ]);

    let store = BufferStore::default();
    let opened = open(&path, &store, ProgrammerModel::T48).unwrap();
    assert_eq!(opened.name, "board.burnkit");
    assert_eq!(opened.chip, MCU);
    assert_eq!(opened.program, request().program);
    assert_eq!(opened.config, request().config);

    let image = shown(&opened.buffers);
    assert_eq!(image.region(), MemoryRegion::Code);
    assert_eq!(image.size(), 64);
    let eeprom = store.show_region(MemoryRegion::Data).unwrap().unwrap();
    assert_eq!(eeprom.region(), MemoryRegion::Data);
    assert_eq!(eeprom.source(), "EEPROM.bin");
    assert_eq!(eeprom.crc32(), crc32(&[1, 2, 3]));
}

#[test]
fn images_of_regions_the_chip_lacks_stay_out() {
    let (_folder, path) = saved_store(vec![
        image(MemoryRegion::Code, &[0x11; 16]),
        image(MemoryRegion::Fuses, &[1, 0, 1]),
    ]);
    let file = File::open(&path).unwrap();
    let (manifest, _) = format::read(BufReader::new(file)).unwrap();
    let regions: Vec<_> = manifest.images.iter().map(|entry| entry.region).collect();
    assert_eq!(regions, [MemoryRegion::Code]);
}

#[test]
fn damaged_and_foreign_files_are_refused_before_any_image_changes() {
    let (folder, path) = saved_store(vec![image(MemoryRegion::Code, &[0x22; 32])]);
    let bytes = std::fs::read(&path).unwrap();
    let store = BufferStore::default();
    store
        .replace_images(vec![image(MemoryRegion::Code, &[7])], MemoryRegion::Code)
        .unwrap();
    let try_open = |contents: &[u8]| {
        let path = folder.path().join("other.burnkit");
        std::fs::write(&path, contents).unwrap();
        open(&path, &store, ProgrammerModel::T48).unwrap_err()
    };

    let mut flipped = bytes.clone();
    *flipped.last_mut().unwrap() ^= 1;
    assert_eq!(
        try_open(&flipped),
        "The code image in the project does not match its checksum."
    );
    assert_eq!(
        try_open(&bytes[..bytes.len() - 1]),
        "The project file is damaged."
    );
    assert_eq!(
        try_open(&[bytes.as_slice(), &[0]].concat()),
        "The project file is damaged."
    );
    assert_eq!(try_open(b"hello"), format::NOT_A_PROJECT);
    let mut newer = bytes.clone();
    newer[6] = b'2';
    assert_eq!(
        try_open(&newer),
        "This project was saved by a newer BurnKit."
    );

    let unknown = bytes.windows(MCU.len()).position(|w| w == MCU.as_bytes());
    let mut renamed = bytes.clone();
    renamed[unknown.unwrap()..][..4].copy_from_slice(b"XXXX");
    assert_eq!(
        try_open(&renamed),
        "The T48 catalog has no XXXXGA328P@DIP28, the chip of this project."
    );
    assert_eq!(store.region_images().unwrap()[0].1.as_ref(), [7]);
}
