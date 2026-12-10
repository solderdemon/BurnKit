//! The project file: a manifest and the images it names, in one file.
//!
//! # Format, version 1
//!
//! - 8 bytes: `BKPROJ`, then the version byte `1`, then `\n`.
//! - 4 bytes: the manifest length, little-endian; at most 1 MiB.
//! - The manifest: UTF-8 JSON, [`Manifest`] with camelCase fields.
//! - The bytes of each image in the manifest's `images`, in that order,
//!   with nothing after the last one.
//!
//! Every image carries its size and CRC-32 (eight uppercase hex digits),
//! and a file whose bytes do not match them is refused.

use std::io::{Read, Write};

use serde::{Deserialize, Serialize};

use crate::{
    image_format::{ImageFormat, ImageLayout, MAX_IMAGE_BYTES},
    jobs::{MemoryRegion, ProgramOptions},
    mcu_config::ConfigValue,
};

const MAGIC: &[u8; 8] = b"BKPROJ1\n";
const MAX_MANIFEST_BYTES: u32 = 1024 * 1024;
pub const NOT_A_PROJECT: &str = "This is not a BurnKit project.";
const DAMAGED: &str = "The project file is damaged.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// The catalog name of the chip.
    pub chip: String,
    /// The steps of Program; `None` keeps the user's own.
    pub program: Option<ProgramOptions>,
    /// The configuration words to write, by name.
    pub config: Option<Vec<ConfigValue>>,
    pub images: Vec<ImageEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEntry {
    pub region: MemoryRegion,
    /// The file the image was opened from.
    pub source: String,
    pub format: Option<ImageFormat>,
    pub layout: Option<ImageLayout>,
    pub size: u64,
    pub crc32: String,
}

pub fn crc32(bytes: &[u8]) -> String {
    format!("{:08X}", crc32fast::hash(bytes))
}

/// Writes `manifest` and `images`, which hold the bytes of its entries in order.
pub fn write(
    mut output: impl Write,
    manifest: &Manifest,
    images: &[impl AsRef<[u8]>],
) -> std::io::Result<()> {
    let json = serde_json::to_vec(manifest)?;
    let length = u32::try_from(json.len())
        .ok()
        .filter(|&length| length <= MAX_MANIFEST_BYTES)
        .ok_or_else(|| std::io::Error::other("The project manifest is too large."))?;
    output.write_all(MAGIC)?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(&json)?;
    for image in images {
        output.write_all(image.as_ref())?;
    }
    output.flush()
}

/// Reads a project, checking every image against its size and CRC-32.
pub fn read(mut input: impl Read) -> Result<(Manifest, Vec<Vec<u8>>), String> {
    let mut magic = [0; 8];
    input
        .read_exact(&mut magic)
        .map_err(|_| NOT_A_PROJECT.to_string())?;
    if &magic != MAGIC {
        return Err(if magic.starts_with(b"BKPROJ") {
            "This project was saved by a newer BurnKit.".into()
        } else {
            NOT_A_PROJECT.into()
        });
    }
    let mut length = [0; 4];
    input
        .read_exact(&mut length)
        .map_err(|_| DAMAGED.to_string())?;
    let length = u32::from_le_bytes(length);
    if length > MAX_MANIFEST_BYTES {
        return Err(DAMAGED.into());
    }
    let mut json = vec![0; length as usize];
    input
        .read_exact(&mut json)
        .map_err(|_| DAMAGED.to_string())?;
    let manifest: Manifest = serde_json::from_slice(&json).map_err(|_| DAMAGED.to_string())?;
    validate(&manifest)?;

    let mut images = Vec::with_capacity(manifest.images.len());
    for entry in &manifest.images {
        let mut bytes = vec![0; entry.size as usize];
        input
            .read_exact(&mut bytes)
            .map_err(|_| DAMAGED.to_string())?;
        if crc32(&bytes) != entry.crc32 {
            return Err(format!(
                "The {} image in the project does not match its checksum.",
                entry.region.label()
            ));
        }
        images.push(bytes);
    }
    if input.read(&mut [0]).map_err(|_| DAMAGED.to_string())? != 0 {
        return Err(DAMAGED.into());
    }
    Ok((manifest, images))
}

/// Refuses a manifest no BurnKit writes, before any image is read.
fn validate(manifest: &Manifest) -> Result<(), String> {
    let mut regions = Vec::new();
    for entry in &manifest.images {
        if entry.size == 0 || entry.size > MAX_IMAGE_BYTES as u64 || regions.contains(&entry.region)
        {
            return Err(DAMAGED.into());
        }
        regions.push(entry.region);
    }
    if manifest.chip.trim().is_empty() {
        return Err(DAMAGED.into());
    }
    Ok(())
}
