//! The image and chip-dump buffers held for the workspace and for jobs.

mod capture;
pub mod commands;
pub mod compare;
mod import;
#[cfg(test)]
mod region_tests;
#[cfg(test)]
mod tests;

use crate::image_format::{self, AddressedImage, ImageFormat, ImageLayout};
use crate::jobs::{BufferReference, MemoryRegion};
use capture::validate_size;
use minipro_core::device::Device;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

const MAX_RANGE_BYTES: usize = 4096;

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
    region: MemoryRegion,
    /// The file format the image was read from; `None` for a chip dump.
    format: Option<ImageFormat>,
    /// Address facts for images read from Intel HEX or S-Record.
    layout: Option<Box<ImageLayout>>,
    /// For a dump from a stable read, the number of passes that agreed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stable_passes: Option<u8>,
}

impl BufferMetadata {
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn crc32(&self) -> &str {
        &self.crc32
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn region(&self) -> MemoryRegion {
        self.region
    }

    pub fn format(&self) -> Option<ImageFormat> {
        self.format
    }

    pub fn layout(&self) -> Option<&ImageLayout> {
        self.layout.as_deref()
    }
}

/// A buffer's metadata with its bytes.
pub type Snapshot = (BufferMetadata, Arc<[u8]>);

/// An image as a project holds it, for [`BufferStore::replace_images`].
pub struct RegionImage {
    pub region: MemoryRegion,
    pub source: String,
    pub format: Option<ImageFormat>,
    pub layout: Option<ImageLayout>,
    pub bytes: Vec<u8>,
}

#[cfg(test)]
impl BufferMetadata {
    pub fn reference(&self) -> &BufferReference {
        &self.reference
    }

    pub fn stable_passes(&self) -> Option<u8> {
        self.stable_passes
    }
}

/// Where a buffer came from, recorded in its metadata.
struct Origin {
    source: String,
    chip_name: Option<String>,
    region: MemoryRegion,
    format: Option<ImageFormat>,
    layout: Option<ImageLayout>,
    stable_passes: Option<u8>,
}

#[derive(Clone)]
struct Buffer {
    metadata: BufferMetadata,
    bytes: Arc<[u8]>,
}

/// A parsed record file waiting for the user to confirm its base address.
struct PendingImport {
    token: u64,
    source: String,
    region: MemoryRegion,
    format: ImageFormat,
    image: AddressedImage,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    token: u64,
    source: String,
    format: ImageFormat,
    layout: ImageLayout,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OpenOutcome {
    Loaded { buffer: BufferMetadata },
    Preview { preview: ImportPreview },
}

#[derive(Default)]
struct Buffers {
    image: Option<Buffer>,
    /// The last image of each region. Switching the region shows its
    /// image again, and a project saves them all.
    region_images: BTreeMap<MemoryRegion, Buffer>,
    dump: Option<Buffer>,
    pending: Option<PendingImport>,
    revision: u64,
    /// The latest comparison, dropped whenever either buffer is replaced.
    comparison: Option<Arc<compare::Comparison>>,
    comparisons: u64,
}

impl Buffers {
    fn is_current(&self, reference: &BufferReference) -> bool {
        let buffer = match reference.id.as_str() {
            "image" => &self.image,
            "dump" => &self.dump,
            _ => return false,
        };
        buffer
            .as_ref()
            .is_some_and(|buffer| &buffer.metadata.reference == reference)
    }

    fn next_comparison(&mut self) -> u64 {
        self.comparisons += 1;
        self.comparisons
    }
}

#[derive(Debug, Serialize)]
pub struct BufferList {
    image: Option<BufferMetadata>,
    dump: Option<BufferMetadata>,
}

#[derive(Default)]
pub struct BufferStore {
    buffers: Mutex<Buffers>,
    file_dialog: Mutex<()>,
    /// The file last dropped on the window, until the interface opens it.
    /// The path never passes through the webview.
    dropped: Mutex<Option<std::path::PathBuf>>,
}

impl BufferStore {
    /// Keeps the one file dropped on the window; a drop of several files
    /// keeps none. Returns the number of files dropped.
    pub fn drop_files(&self, paths: &[std::path::PathBuf]) -> usize {
        if let Ok(mut dropped) = self.dropped.lock() {
            *dropped = match paths {
                [path] => Some(path.clone()),
                _ => None,
            };
        }
        paths.len()
    }

    fn lock(&self) -> Result<MutexGuard<'_, Buffers>, String> {
        self.buffers
            .lock()
            .map_err(|_| "Buffer store unavailable.".into())
    }

    fn publish(
        &self,
        kind: BufferKind,
        origin: Origin,
        bytes: Vec<u8>,
    ) -> Result<BufferMetadata, String> {
        if bytes.is_empty() {
            return Err("The image is empty.".into());
        }
        let crc32 = format!("{:08X}", crc32fast::hash(&bytes));
        let size = bytes.len();
        let bytes = Arc::from(bytes);
        let mut buffers = self.lock()?;
        buffers.revision += 1;
        buffers.comparison = None;
        let metadata = BufferMetadata {
            reference: BufferReference {
                id: kind.id().into(),
                revision: buffers.revision,
            },
            source: origin.source,
            size,
            crc32,
            chip_name: origin.chip_name,
            region: origin.region,
            format: origin.format,
            layout: origin.layout.map(Box::new),
            stable_passes: origin.stable_passes,
        };
        let buffer = Buffer {
            metadata: metadata.clone(),
            bytes,
        };
        match kind {
            BufferKind::Image => {
                buffers
                    .region_images
                    .insert(metadata.region, buffer.clone());
                buffers.image = Some(buffer);
            }
            BufferKind::Dump => buffers.dump = Some(buffer),
        }
        Ok(metadata)
    }

    /// Shows the last image of `region` in place of an image of another
    /// region. Returns the image shown, unchanged when `region` has none.
    pub fn show_region(&self, region: MemoryRegion) -> Result<Option<BufferMetadata>, String> {
        let mut buffers = self.lock()?;
        let shown = buffers.image.as_ref().map(|image| image.metadata.region);
        if shown != Some(region)
            && let Some(kept) = buffers.region_images.get(&region).cloned()
        {
            buffers.comparison = None;
            buffers.image = Some(kept);
        }
        Ok(buffers.image.as_ref().map(|image| image.metadata.clone()))
    }

    /// The last image of each region, in region order.
    pub fn region_images(&self) -> Result<Vec<Snapshot>, String> {
        Ok(self
            .lock()?
            .region_images
            .values()
            .map(|buffer| (buffer.metadata.clone(), Arc::clone(&buffer.bytes)))
            .collect())
    }

    /// Replaces every region's image with `images`, as a project opens,
    /// and shows the one of `show`, or else the first.
    pub fn replace_images(
        &self,
        images: Vec<RegionImage>,
        show: MemoryRegion,
    ) -> Result<BufferList, String> {
        self.lock()?.region_images.clear();
        let mut shown = None;
        for image in images {
            let origin = Origin {
                source: image.source,
                chip_name: None,
                region: image.region,
                format: image.format,
                layout: image.layout,
                stable_passes: None,
            };
            let metadata = self.publish(BufferKind::Image, origin, image.bytes)?;
            if shown.is_none() || metadata.region == show {
                shown = Some(metadata.region);
            }
        }
        if let Some(region) = shown {
            self.show_region(region)?;
        }
        let mut buffers = self.lock()?;
        if shown.is_none() {
            buffers.image = None;
            buffers.comparison = None;
        }
        Ok(BufferList {
            image: buffers.image.as_ref().map(|buffer| buffer.metadata.clone()),
            dump: buffers.dump.as_ref().map(|buffer| buffer.metadata.clone()),
        })
    }

    /// Publishes a simple file at once; holds any other record file for preview.
    fn open_addressed(
        &self,
        source: String,
        region: MemoryRegion,
        format: ImageFormat,
        image: AddressedImage,
    ) -> Result<OpenOutcome, String> {
        if image.layout.is_simple() {
            let layout = Some(image.layout);
            let origin = image_origin(source, region, format, layout);
            return Ok(OpenOutcome::Loaded {
                buffer: self.publish(BufferKind::Image, origin, image.bytes)?,
            });
        }
        let mut buffers = self.lock()?;
        buffers.revision += 1;
        let token = buffers.revision;
        let preview = ImportPreview {
            token,
            source: source.clone(),
            format,
            layout: image.layout.clone(),
        };
        buffers.pending = Some(PendingImport {
            token,
            source,
            region,
            format,
            image,
        });
        Ok(OpenOutcome::Preview { preview })
    }

    /// Replaces the image with the pending import flattened at `base`. An
    /// invalid base keeps the import pending so the user can correct it.
    pub fn confirm_import(&self, token: u64, base: u32) -> Result<BufferMetadata, String> {
        let pending = {
            let mut buffers = self.lock()?;
            let pending = buffers
                .pending
                .as_ref()
                .filter(|pending| pending.token == token)
                .ok_or("This import is no longer pending.")?;
            pending.image.layout.with_base(base)?;
            buffers
                .pending
                .take()
                .ok_or("This import is no longer pending.")?
        };
        let (bytes, layout) = pending.image.rebase(base)?;
        let origin = image_origin(pending.source, pending.region, pending.format, Some(layout));
        self.publish(BufferKind::Image, origin, bytes)
    }

    pub fn cancel_import(&self, token: u64) -> Result<(), String> {
        let mut buffers = self.lock()?;
        if buffers.pending.as_ref().is_some_and(|p| p.token == token) {
            buffers.pending = None;
        }
        Ok(())
    }

    /// Call after a complete read of `region` and successful transaction
    /// cleanup. `stable_passes` records how many passes of a stable read agreed.
    pub fn publish_dump(
        &self,
        chip: &Device,
        region: MemoryRegion,
        bytes: Vec<u8>,
        stable_passes: Option<u8>,
    ) -> Result<BufferMetadata, String> {
        let expected = region
            .bytes(chip)
            .ok_or("The chip has no such memory region.")?;
        validate_size(bytes.len(), expected)?;
        let origin = Origin {
            source: match region {
                MemoryRegion::Data => format!("{} EEPROM dump", chip.name),
                _ => format!("{} dump", chip.name),
            },
            chip_name: Some(chip.name.clone()),
            region,
            format: None,
            layout: None,
            stable_passes,
        };
        self.publish(BufferKind::Dump, origin, bytes)
    }

    /// Serializes a code or data buffer, keeping the base and start address it was read with.
    fn export(
        &self,
        reference: &BufferReference,
        format: ImageFormat,
    ) -> Result<(BufferMetadata, Vec<u8>), String> {
        let (metadata, bytes) = self.snapshot(reference)?;
        if metadata.region == MemoryRegion::Fuses {
            return Err("Saving JEDEC fuse maps is not supported yet.".into());
        }
        let layout = metadata.layout.as_ref();
        let base = layout.map_or(0, |layout| layout.base_address);
        let start = layout.and_then(|layout| layout.start_address);
        let output = image_format::write(format, &bytes, base, start)?;
        Ok((metadata, output))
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

/// A file image: a JEDEC file is a fuse map, any other file holds bytes for
/// the code or data region the user opened it for.
fn image_origin(
    source: String,
    region: MemoryRegion,
    format: ImageFormat,
    layout: Option<ImageLayout>,
) -> Origin {
    Origin {
        source,
        chip_name: None,
        region: match (format, region) {
            (ImageFormat::Jedec, _) => MemoryRegion::Fuses,
            (_, MemoryRegion::Data) => MemoryRegion::Data,
            _ => MemoryRegion::Code,
        },
        format: Some(format),
        layout,
        stable_passes: None,
    }
}
