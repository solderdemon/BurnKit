//! The rules for handing a buffer to a hardware job.

use super::BufferStore;
use crate::image_format::BLANK;
use crate::jobs::{BufferReference, MemoryRegion};
use minipro_core::device::Device;
use std::sync::Arc;

impl BufferStore {
    /// Resolves the submitted revision against the exact device from the backend catalog.
    /// The returned bytes are immutable and can be held by a job if the UI opens another file.
    /// A dump must match its region exactly. A loaded image may be shorter and is
    /// padded with `0xFF`, the erased state of the qualified parts, like XGPro does.
    pub fn capture_for_job(
        &self,
        reference: &BufferReference,
        chip: &Device,
        region: MemoryRegion,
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
        let expected = region
            .bytes(chip)
            .ok_or("The selected memory region does not match the chip.")?;
        if crate::pld::fuse_count(chip).is_some() {
            if metadata.region != MemoryRegion::Fuses {
                return Err("Needs a JEDEC fuse map.".into());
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
}

pub(super) fn validate_size(actual: usize, expected: usize) -> Result<(), String> {
    if actual == 0 || actual != expected {
        return Err(format!(
            "Buffer has {actual} bytes. The selected chip requires {expected} bytes for this region."
        ));
    }
    Ok(())
}

/// Pads a loaded image to its region with `0xFF`, the erased state of the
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
    let mut padded = vec![BLANK; expected];
    padded[..bytes.len()].copy_from_slice(bytes);
    Ok(padded)
}
