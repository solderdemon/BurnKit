use crate::jobs::BufferReference;
use minipro_core::device::Device;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};
use tauri::{State, WebviewWindow, ipc::Response};
use tauri_plugin_dialog::DialogExt;

const MAX_IMAGE_BYTES: usize = 128 * 1024 * 1024;
const MAX_RANGE_BYTES: usize = 4096;
const REGION: &str = "code";

enum BufferKind {
    Image,
    Dump,
}

impl BufferKind {
    fn id(&self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Dump => "dump",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferMetadata {
    #[serde(flatten)]
    reference: BufferReference,
    source: String,
    size: usize,
    crc32: String,
    chip_name: Option<String>,
    region: String,
}

struct Buffer {
    metadata: BufferMetadata,
    bytes: Arc<[u8]>,
}

#[derive(Default)]
struct Buffers {
    image: Option<Buffer>,
    dump: Option<Buffer>,
    revision: u64,
}

#[derive(Serialize)]
pub struct BufferList {
    image: Option<BufferMetadata>,
    dump: Option<BufferMetadata>,
}

#[derive(Default)]
pub struct BufferStore {
    buffers: Mutex<Buffers>,
    file_dialog: Mutex<()>,
}

impl BufferStore {
    fn lock(&self) -> Result<MutexGuard<'_, Buffers>, String> {
        self.buffers
            .lock()
            .map_err(|_| "Buffer store unavailable.".into())
    }

    fn publish(
        &self,
        kind: BufferKind,
        source: String,
        chip_name: Option<String>,
        bytes: Vec<u8>,
        region: &str,
    ) -> Result<BufferMetadata, String> {
        if bytes.is_empty() {
            return Err("The image is empty.".into());
        }
        let crc32 = format!("{:08X}", crc32fast::hash(&bytes));
        let size = bytes.len();
        let bytes = Arc::from(bytes);
        let mut buffers = self.lock()?;
        buffers.revision += 1;
        let metadata = BufferMetadata {
            reference: BufferReference {
                id: kind.id().into(),
                revision: buffers.revision,
            },
            source,
            size,
            crc32,
            chip_name,
            region: region.into(),
        };
        let slot = match kind {
            BufferKind::Image => &mut buffers.image,
            BufferKind::Dump => &mut buffers.dump,
        };
        *slot = Some(Buffer {
            metadata: metadata.clone(),
            bytes,
        });
        Ok(metadata)
    }

    fn load_bin(&self, path: &Path) -> Result<BufferMetadata, String> {
        let file = File::open(path).map_err(|error| format!("Could not open image. {error}"))?;
        let file_metadata = file
            .metadata()
            .map_err(|error| format!("Could not inspect image. {error}"))?;
        if !file_metadata.is_file() {
            return Err("Select a regular file.".into());
        }
        if file_metadata.len() > MAX_IMAGE_BYTES as u64 {
            return Err("Images larger than 128 MiB are unsupported.".into());
        }
        let mut bytes = Vec::with_capacity(file_metadata.len() as usize);
        file.take(MAX_IMAGE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("Could not read image. {error}"))?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err("Images larger than 128 MiB are unsupported.".into());
        }
        let jedec = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jed"));
        let (bytes, region) = if jedec {
            (crate::jedec::parse(&bytes)?, "fuses")
        } else {
            (bytes, REGION)
        };
        self.publish(BufferKind::Image, file_name(path), None, bytes, region)
    }

    /// Call after a complete read and successful transaction cleanup.
    pub fn publish_dump(&self, chip: &Device, bytes: Vec<u8>) -> Result<BufferMetadata, String> {
        validate_size(bytes.len(), chip.code_memory_bytes())?;
        self.publish(
            BufferKind::Dump,
            format!("{} dump", chip.name),
            Some(chip.name.clone()),
            bytes,
            if crate::pld::fuse_count(chip).is_some() {
                "fuses"
            } else {
                REGION
            },
        )
    }

    /// Resolves the submitted revision against the exact device from the backend catalog.
    /// The returned bytes are immutable and can be held by a job if the UI opens another file.
    /// A dump must match the code region exactly. A loaded image may be shorter and is
    /// padded with `0xFF`, the erased state of the qualified parts, like XGPro does.
    pub fn capture_for_job(
        &self,
        reference: &BufferReference,
        chip: &Device,
        region: &str,
    ) -> Result<Arc<[u8]>, String> {
        let (metadata, bytes) = self.snapshot(reference)?;
        if metadata.region != region {
            return Err("The buffer belongs to a different memory region.".into());
        }
        let is_dump = metadata.chip_name.is_some();
        if metadata
            .chip_name
            .as_ref()
            .is_some_and(|name| name != &chip.name)
        {
            return Err("The dump belongs to a different chip.".into());
        }
        let expected = chip.code_memory_bytes();
        if crate::pld::fuse_count(chip).is_some() {
            if metadata.region != "fuses" {
                return Err("Select a JEDEC fuse map for this PLD.".into());
            }
            let bytes = if !is_dump
                && crate::pld::omitted_signature(chip)
                    .is_some_and(|(count, _)| bytes.len() == count)
            {
                Arc::from(&bytes[..expected])
            } else if !is_dump && crate::pld::standard_fuse_count(chip) == Some(bytes.len()) {
                let mut fuses = bytes.to_vec();
                fuses.push(0);
                Arc::from(fuses)
            } else {
                bytes
            };
            crate::pld::validate_image(chip, &bytes).map_err(|error| error.to_string())?;
            return Ok(bytes);
        }
        if is_dump {
            validate_size(bytes.len(), expected)?;
            return Ok(bytes);
        }
        Ok(Arc::from(pad_image(&bytes, expected)?))
    }

    fn snapshot(&self, reference: &BufferReference) -> Result<(BufferMetadata, Arc<[u8]>), String> {
        let buffers = self.lock()?;
        let buffer = match reference.id.as_str() {
            "image" => &buffers.image,
            "dump" => &buffers.dump,
            _ => return Err("Unknown buffer.".into()),
        };
        let buffer = buffer
            .as_ref()
            .filter(|buffer| &buffer.metadata.reference == reference)
            .ok_or("This buffer is no longer current.")?;
        Ok((buffer.metadata.clone(), Arc::clone(&buffer.bytes)))
    }

    fn range(
        &self,
        reference: &BufferReference,
        offset: usize,
        length: usize,
    ) -> Result<Vec<u8>, String> {
        if length == 0 || length > MAX_RANGE_BYTES {
            return Err("Request between 1 and 4096 bytes.".into());
        }
        let (_, bytes) = self.snapshot(reference)?;
        let end = offset
            .checked_add(length)
            .ok_or("Byte range is outside the buffer.")?;
        Ok(bytes
            .get(offset..end)
            .ok_or("Byte range is outside the buffer.")?
            .to_vec())
    }
}

fn validate_size(actual: usize, expected: usize) -> Result<(), String> {
    if actual == 0 || actual != expected {
        return Err(format!(
            "Buffer has {actual} bytes. The selected chip requires {expected} bytes for this region."
        ));
    }
    Ok(())
}

/// Pads a loaded image to the code region with `0xFF`, the erased state of the
/// qualified parts. Empty images and images larger than the region are rejected
/// before any hardware write.
fn pad_image(bytes: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    if bytes.is_empty() {
        return Err("The image is empty.".into());
    }
    if bytes.len() > expected {
        return Err(format!(
            "The image has {} bytes. The selected chip holds {expected} bytes for this region.",
            bytes.len()
        ));
    }
    let mut padded = vec![0xFF; expected];
    padded[..bytes.len()].copy_from_slice(bytes);
    Ok(padded)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn write_bin(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        let parent = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        output.write_all(bytes)?;
        output.as_file().sync_all()?;
        output.persist(path)?;
        Ok(())
    };
    write().map_err(|error| format!("Could not save BIN. {error}"))
}

#[tauri::command]
pub async fn list_buffers(store: State<'_, Arc<BufferStore>>) -> Result<BufferList, String> {
    let buffers = store.lock()?;
    Ok(BufferList {
        image: buffers.image.as_ref().map(|buffer| buffer.metadata.clone()),
        dump: buffers.dump.as_ref().map(|buffer| buffer.metadata.clone()),
    })
}

#[tauri::command]
pub async fn buffer_range(
    store: State<'_, Arc<BufferStore>>,
    reference: BufferReference,
    offset: usize,
    length: usize,
) -> Result<Response, String> {
    store.range(&reference, offset, length).map(Response::new)
}

#[tauri::command]
pub async fn open_bin(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    title: String,
    filter: String,
) -> Result<Option<BufferMetadata>, String> {
    let store = Arc::clone(&store);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = store
            .file_dialog
            .try_lock()
            .map_err(|_| "A file dialog is already open.")?;
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .add_filter(filter, &["bin", "rom", "jed"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        store.load_bin(&path).map(Some)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_bin(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    reference: BufferReference,
    title: String,
    filter: String,
) -> Result<Option<String>, String> {
    let store = Arc::clone(&store);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = store
            .file_dialog
            .try_lock()
            .map_err(|_| "A file dialog is already open.")?;
        let (metadata, bytes) = store.snapshot(&reference)?;
        if metadata.region != REGION {
            return Err("Saving JEDEC fuse maps is not supported yet.".into());
        }
        let stem = Path::new(&metadata.source)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .set_file_name(format!("{stem}.bin"))
            .add_filter(filter, &["bin"])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        write_bin(&path, &bytes)?;
        Ok(Some(file_name(&path)))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use minipro_core::{
        database::{DatabasePaths, DbSource, find_device},
        device::ProgrammerModel,
    };

    fn target() -> Device {
        let paths = DatabasePaths {
            infoic: DbSource::Embedded(include_bytes!(
                "../vendor/minipro-core/embedded/infoic.xml.gz"
            )),
            logicic: DbSource::Embedded(include_bytes!(
                "../vendor/minipro-core/embedded/logicic.xml.gz"
            )),
            algorithms: None,
        };
        find_device(&paths, "SST39SF040", ProgrammerModel::T48).unwrap()
    }

    #[test]
    fn jedec_map_requires_the_matching_pld_profile() {
        let paths = crate::qualified_profiles::qualified_database();
        let chip = find_device(&paths, "ATF22V10C(UES)", ProgrammerModel::T48).unwrap();
        let other = find_device(&paths, "ATF22V10C", ProgrammerModel::T48).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("firmware.jed");
        std::fs::write(&file, b"\x02QF5892*F1*L0 0*\x03").unwrap();
        let store = BufferStore::default();
        let image = store.load_bin(&file).unwrap();
        assert_eq!(image.region, "fuses");
        let captured = store
            .capture_for_job(&image.reference, &chip, "fuses")
            .unwrap();
        assert_eq!(captured.len(), 5892);
        assert_eq!(captured[0], 0);
        assert_eq!(captured[1], 1);
        let compatible = store
            .capture_for_job(&image.reference, &other, "fuses")
            .unwrap();
        assert_eq!(compatible.len(), 5828);
        assert_eq!(&*compatible, &captured[..5828]);
        assert!(
            store
                .capture_for_job(&image.reference, &chip, "code")
                .is_err()
        );
    }

    #[test]
    fn standard_atf16v8_jedec_survives_switching_to_the_fixed_powerdown_profile() {
        let paths = crate::qualified_profiles::qualified_database();
        let model = ProgrammerModel::T48;
        let standard = find_device(&paths, "ATF16V8B", model).unwrap();
        let fixed = find_device(&paths, "ATF16V8C", model).unwrap();
        let extended = find_device(&paths, "ATF16V8CEXT", model).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("firmware.jed");
        std::fs::write(&file, b"\x02QF2194*F0*L0 1*\x03").unwrap();
        let store = BufferStore::default();
        let image = store.load_bin(&file).unwrap();
        let original = store
            .capture_for_job(&image.reference, &standard, "fuses")
            .unwrap();
        let normalized = store
            .capture_for_job(&image.reference, &fixed, "fuses")
            .unwrap();
        assert_eq!(original.len(), 2194);
        assert_eq!(original[0], 1);
        assert_eq!(normalized.len(), 2195);
        assert_eq!(&*original, &normalized[..2194]);
        assert_eq!(normalized[2194], 0);
        assert!(
            store
                .capture_for_job(&image.reference, &extended, "fuses")
                .is_err()
        );
        assert!(
            store
                .capture_for_job(&image.reference, &standard, "code")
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
        let image = store.load_bin(&path).unwrap();
        assert_eq!(image.source, "firmware.rom");
        assert_eq!(image.region, REGION);
        assert_eq!(&*store.snapshot(&image.reference).unwrap().1, &original);
    }

    #[test]
    fn raw_bin_round_trips_and_empty_import_preserves_previous_image() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("test.bin");
        let original = b"123456789";
        std::fs::write(&input, original).unwrap();
        let store = BufferStore::default();
        let image = store.load_bin(&input).unwrap();
        assert_eq!(image.crc32, "CBF43926");
        assert_eq!(image.size, original.len());
        assert_eq!(image.source, "test.bin");

        let output = dir.path().join("output.bin");
        std::fs::write(&output, [0xFF; 16]).unwrap();
        let (_, bytes) = store.snapshot(&image.reference).unwrap();
        write_bin(&output, &bytes).unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), original);

        std::fs::write(&input, []).unwrap();
        assert!(store.load_bin(&input).is_err());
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
        let short_image = store.load_bin(&path).unwrap();
        let size = chip.code_memory_bytes();
        let padded = store
            .capture_for_job(&short_image.reference, &chip, REGION)
            .unwrap();
        assert_eq!(padded.len(), size);
        assert_eq!(padded[0], 0xAA);
        assert!(padded[1..].iter().all(|byte| *byte == 0xFF));

        std::fs::write(&path, vec![0xAB; size + 1]).unwrap();
        let oversized = store.load_bin(&path).unwrap();
        assert!(
            store
                .capture_for_job(&oversized.reference, &chip, REGION)
                .is_err()
        );

        std::fs::write(&path, vec![0xAA; size]).unwrap();
        let short_image = store.load_bin(&path).unwrap();

        let dump = store.publish_dump(&chip, vec![0xBB; size]).unwrap();
        assert!(store.publish_dump(&chip, vec![0xCC; size - 1]).is_err());
        assert_eq!(store.range(&dump.reference, 0, 1).unwrap(), [0xBB]);
        assert_eq!(store.range(&short_image.reference, 0, 1).unwrap(), [0xAA]);

        std::fs::write(&path, vec![0xDD; size]).unwrap();
        let image = store.load_bin(&path).unwrap();
        let captured = store
            .capture_for_job(&image.reference, &chip, REGION)
            .unwrap();
        assert_eq!(captured.len(), size);
        assert!(
            store
                .capture_for_job(&image.reference, &chip, "eeprom")
                .is_err()
        );
        assert!(store.snapshot(&short_image.reference).is_err());

        std::fs::write(&path, vec![0xEE; size]).unwrap();
        store.load_bin(&path).unwrap();
        assert!(store.snapshot(&image.reference).is_err());
        assert_eq!(captured[0], 0xDD);
        assert_eq!(store.range(&dump.reference, 0, 1).unwrap(), [0xBB]);
    }
}
