//! Compares the loaded image with the chip dump.
//!
//! Size rule: when a chip with a code region is selected and the image fits
//! in that region, the image is padded with the blank value (`0xFF`) to the
//! region size, exactly as Program and Verify do, so Compare reports what
//! Verify would. Otherwise (no chip, a PLD fuse map, or an image larger than
//! the region) the buffers are compared as they are. Either way, bytes past
//! the end of the shorter buffer are not compared; the summary names the
//! shorter buffer and how many bytes the other one has beyond it.

pub(crate) mod index;
mod sides;
#[cfg(test)]
mod tests;

use super::{BufferStore, REGION};
use crate::jobs::BufferReference;
pub use index::Run;
use index::{Index, IndexBuilder};
use minipro_core::device::Device;
use serde::{Deserialize, Serialize};
use sides::Sides;
use std::sync::Arc;

/// At most this many runs are indexed (16 bytes each, so 1 MiB).
pub const RUN_LIMIT: usize = 65_536;

pub(super) struct Comparison {
    pub token: u64,
    pub image: BufferReference,
    pub dump: BufferReference,
    sides: Sides,
    index: Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Image,
    Dump,
}

/// The buffer that ends first and how many bytes the other has past its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shorter {
    pub buffer: Side,
    pub uncompared_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonSummary {
    pub token: u64,
    pub image: BufferReference,
    pub dump: BufferReference,
    /// The chip whose code region decided the size rule.
    pub chip_name: Option<String>,
    /// The region size the image was padded to, when padding applied.
    pub padded_to: Option<usize>,
    /// A chip is selected but the image is larger than its region.
    pub image_exceeds_region: bool,
    pub compared_bytes: usize,
    pub identical: bool,
    pub differing_bytes: u64,
    pub runs: u64,
    pub first: Option<usize>,
    pub last: Option<usize>,
    pub shorter: Option<Shorter>,
    pub indexed_runs: usize,
    pub run_limit: usize,
    /// Runs from this address on are found by scanning instead of the index.
    pub unindexed_from: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Jump {
    #[serde(flatten)]
    pub run: Run,
    /// The search passed the end of the buffers and continued from the other end.
    pub wrapped: bool,
}

impl Comparison {
    fn new(
        sides: Sides,
        limit: usize,
        token: u64,
        image: BufferReference,
        dump: BufferReference,
    ) -> Self {
        let mut builder = IndexBuilder::new(limit);
        sides.scan(&mut builder);
        Self {
            token,
            image,
            dump,
            sides,
            index: builder.finish(),
        }
    }

    /// The first run that starts after `after`, or the first run.
    pub fn next(&self, after: Option<usize>) -> Option<Run> {
        if let Some(run) = self.index.next(after) {
            return Some(run);
        }
        let floor = self.index.unindexed_from?;
        let from = after.map_or(floor, |after| after.saturating_add(1).max(floor));
        self.sides
            .run_from(from, floor)
            .map(|(start, end)| Run::new(start, end))
    }

    /// The last run that starts before `before`, or the last run.
    pub fn previous(&self, before: Option<usize>) -> Option<Run> {
        if let Some(floor) = self.index.unindexed_from {
            let before = before.unwrap_or(self.sides.compared_len());
            if let Some((start, end)) = self.sides.run_before(before, floor) {
                return Some(Run::new(start, end));
            }
        }
        self.index.previous(before)
    }

    /// Moves to the neighbouring run, wrapping around at either end.
    pub fn jump(&self, from: Option<usize>, forward: bool) -> Option<Jump> {
        let (found, wrapped) = if forward {
            (self.next(from), self.next(None))
        } else {
            (self.previous(from), self.previous(None))
        };
        match found {
            Some(run) => Some(Jump {
                run,
                wrapped: false,
            }),
            None => wrapped.map(|run| Jump { run, wrapped: true }),
        }
    }

    pub fn other_values(&self, viewed: Side, offset: usize, length: usize) -> Vec<u8> {
        self.sides
            .other_values(viewed == Side::Image, offset, length)
    }

    fn summary(
        &self,
        chip: Option<&Device>,
        padded_to: Option<usize>,
        image_size: usize,
        limit: usize,
    ) -> ComparisonSummary {
        let (image_len, dump_len) = (self.sides.image_len(), self.sides.dump_len());
        let shorter = (image_len != dump_len).then(|| Shorter {
            buffer: if image_len < dump_len {
                Side::Image
            } else {
                Side::Dump
            },
            uncompared_bytes: image_len.abs_diff(dump_len),
        });
        let index = &self.index;
        ComparisonSummary {
            token: self.token,
            image: self.image.clone(),
            dump: self.dump.clone(),
            chip_name: chip.map(|chip| chip.name.clone()),
            padded_to: padded_to.filter(|&len| len > image_size && image_len == len),
            image_exceeds_region: padded_to.is_some_and(|len| image_size > len),
            compared_bytes: self.sides.compared_len(),
            identical: index.count == 0 && shorter.is_none(),
            differing_bytes: index.bytes,
            runs: index.count,
            first: index.first,
            last: index.last,
            shorter,
            indexed_runs: index.indexed(),
            run_limit: limit,
            unindexed_from: index.unindexed_from,
        }
    }
}

/// The region size the image is padded to for `chip`, if any.
fn padding_rule(chip: Option<&Device>, region: &str) -> Option<usize> {
    chip.filter(|chip| region == REGION && crate::pld::fuse_count(chip).is_none())
        .map(Device::code_memory_bytes)
}

impl BufferStore {
    pub fn compare(
        &self,
        image: &BufferReference,
        dump: &BufferReference,
        chip: Option<&Device>,
    ) -> Result<ComparisonSummary, String> {
        self.compare_with_limit(image, dump, chip, RUN_LIMIT)
    }

    fn compare_with_limit(
        &self,
        image: &BufferReference,
        dump: &BufferReference,
        chip: Option<&Device>,
        limit: usize,
    ) -> Result<ComparisonSummary, String> {
        if image.id != "image" || dump.id != "dump" {
            return Err("Compare needs the image and the chip dump.".into());
        }
        let (image_metadata, image_bytes) = self.snapshot(image)?;
        let (dump_metadata, dump_bytes) = self.snapshot(dump)?;
        if image_metadata.region != dump_metadata.region {
            return Err("The image and the chip dump hold different memory regions.".into());
        }
        let padded_to = padding_rule(chip, &image_metadata.region);
        let image_size = image_bytes.len();
        let sides = Sides::new(image_bytes, dump_bytes, padded_to);
        let token = self.lock()?.next_comparison();
        let comparison = Comparison::new(sides, limit, token, image.clone(), dump.clone());
        let summary = comparison.summary(chip, padded_to, image_size, limit);
        let mut buffers = self.lock()?;
        if !buffers.is_current(image) || !buffers.is_current(dump) {
            return Err("This buffer is no longer current.".into());
        }
        buffers.comparison = Some(Arc::new(comparison));
        Ok(summary)
    }

    /// The current comparison with `token`; gone once either buffer changes.
    fn comparison(&self, token: u64) -> Result<Arc<Comparison>, String> {
        let buffers = self.lock()?;
        buffers
            .comparison
            .as_ref()
            .filter(|comparison| {
                comparison.token == token
                    && buffers.is_current(&comparison.image)
                    && buffers.is_current(&comparison.dump)
            })
            .cloned()
            .ok_or_else(|| "This comparison is no longer current.".into())
    }

    pub fn jump_to_difference(
        &self,
        token: u64,
        from: Option<usize>,
        forward: bool,
    ) -> Result<Option<Jump>, String> {
        Ok(self.comparison(token)?.jump(from, forward))
    }

    pub fn comparison_window(
        &self,
        token: u64,
        viewed: Side,
        offset: usize,
        length: usize,
    ) -> Result<Vec<u8>, String> {
        if length == 0 || length > super::MAX_RANGE_BYTES {
            return Err("Request between 1 and 4096 bytes.".into());
        }
        Ok(self.comparison(token)?.other_values(viewed, offset, length))
    }
}
