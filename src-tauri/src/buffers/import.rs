//! Reads an image file from disk and decodes it in the detected format.

use super::{BufferKind, BufferStore, OpenOutcome, image_origin};
use crate::image_format::{self, AddressedImage, ImageFormat};
use crate::jobs::MemoryRegion;
use std::{fs::File, io::Read, path::Path};

const PROBE_BYTES: u64 = 4096;

enum Decoded {
    /// BIN or JEDEC: the bytes are the buffer.
    Raw(Vec<u8>),
    Addressed(AddressedImage),
}

impl BufferStore {
    /// Opens a file for `region`, the code or the data memory; a JEDEC file
    /// is always a fuse map.
    pub(super) fn open_path(
        &self,
        path: &Path,
        region: MemoryRegion,
    ) -> Result<OpenOutcome, String> {
        let (format, contents) = read_file(path)?;
        let source = file_name(path);
        match decode(format, contents)? {
            Decoded::Raw(bytes) => {
                let origin = image_origin(source, region, format, None);
                Ok(OpenOutcome::Loaded {
                    buffer: self.publish(BufferKind::Image, origin, bytes)?,
                })
            }
            Decoded::Addressed(image) => self.open_addressed(source, region, format, image),
        }
    }
}

fn read_file(path: &Path) -> Result<(ImageFormat, Vec<u8>), String> {
    let mut file = File::open(path).map_err(|error| format!("Could not open image. {error}"))?;
    let file_metadata = file
        .metadata()
        .map_err(|error| format!("Could not inspect image. {error}"))?;
    if !file_metadata.is_file() {
        return Err("Select a regular file.".into());
    }
    let read_error = |error: std::io::Error| format!("Could not read image. {error}");
    let mut contents = Vec::new();
    (&mut file)
        .take(PROBE_BYTES)
        .read_to_end(&mut contents)
        .map_err(read_error)?;
    let extension = path.extension().and_then(|extension| extension.to_str());
    let format = image_format::detect(&contents, extension)?;
    let limit = format.max_file_bytes();
    if file_metadata.len() > limit as u64 {
        return Err(too_large(format));
    }
    contents.reserve((file_metadata.len() as usize).saturating_sub(contents.len()));
    file.take(limit as u64 + 1 - contents.len() as u64)
        .read_to_end(&mut contents)
        .map_err(read_error)?;
    if contents.len() > limit {
        return Err(too_large(format));
    }
    Ok((format, contents))
}

fn too_large(format: ImageFormat) -> String {
    match format {
        ImageFormat::Bin => "Images larger than 128 MiB are unsupported.".into(),
        _ => "Files larger than 512 MiB are unsupported.".into(),
    }
}

fn decode(format: ImageFormat, contents: Vec<u8>) -> Result<Decoded, String> {
    match format {
        ImageFormat::Bin => Ok(Decoded::Raw(contents)),
        ImageFormat::Jedec => crate::jedec::parse(&contents).map(Decoded::Raw),
        ImageFormat::IntelHex | ImageFormat::SRecord => {
            image_format::read_addressed(format, &contents)
                .map(Decoded::Addressed)
                .map_err(|detail| {
                    let name = match format {
                        ImageFormat::IntelHex => "Intel HEX",
                        _ => "S-Record",
                    };
                    format!("Could not read the file as {name}. {detail}")
                })
        }
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
