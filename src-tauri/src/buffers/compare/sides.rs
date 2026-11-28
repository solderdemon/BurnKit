//! The two buffers as they are compared: the image, padded with the blank
//! value when the size rule asks for it, and the chip dump.

use super::index::IndexBuilder;
use crate::image_format::BLANK;
use std::sync::Arc;

/// Equal chunks are skipped with one slice comparison, which compiles to `memcmp`.
const CHUNK: usize = 64;
const BLANK_CHUNK: [u8; CHUNK] = [BLANK; CHUNK];

pub(super) struct Sides {
    image: Arc<[u8]>,
    dump: Arc<[u8]>,
    /// The image length after padding; equal to `image.len()` without padding.
    image_len: usize,
}

impl Sides {
    /// Pads the image to `padded_to` when it is given and the image fits in it.
    pub fn new(image: Arc<[u8]>, dump: Arc<[u8]>, padded_to: Option<usize>) -> Self {
        let image_len = padded_to
            .filter(|&len| len >= image.len())
            .unwrap_or(image.len());
        Self {
            image,
            dump,
            image_len,
        }
    }

    pub fn image_len(&self) -> usize {
        self.image_len
    }

    pub fn dump_len(&self) -> usize {
        self.dump.len()
    }

    /// Addresses below this hold a value in both buffers.
    pub fn compared_len(&self) -> usize {
        self.image_len.min(self.dump.len())
    }

    pub fn image_at(&self, address: usize) -> Option<u8> {
        if address >= self.image_len {
            return None;
        }
        Some(self.image.get(address).copied().unwrap_or(BLANK))
    }

    pub fn dump_at(&self, address: usize) -> Option<u8> {
        self.dump.get(address).copied()
    }

    fn differs(&self, address: usize) -> bool {
        address < self.compared_len() && self.image_at(address) != self.dump_at(address)
    }

    /// Feeds every differing address in the compared range to `index`, in order.
    pub fn scan(&self, index: &mut IndexBuilder) {
        let compared = self.compared_len();
        let stored = self.image.len().min(compared);
        scan_slices(&self.image[..stored], &self.dump[..stored], 0, index);
        let mut address = stored;
        for dump in self.dump[stored..compared].chunks(CHUNK) {
            scan_slices(&BLANK_CHUNK[..dump.len()], dump, address, index);
            address += dump.len();
        }
    }

    /// The other buffer's values for `[offset, offset + length)`, stopping
    /// where that buffer ends. `viewed_image` names the buffer on screen.
    pub fn other_values(&self, viewed_image: bool, offset: usize, length: usize) -> Vec<u8> {
        let (other_len, value): (usize, &dyn Fn(usize) -> Option<u8>) = if viewed_image {
            (self.dump.len(), &|address| self.dump_at(address))
        } else {
            (self.image_len, &|address| self.image_at(address))
        };
        let end = offset.saturating_add(length).min(other_len);
        (offset.min(end)..end).filter_map(value).collect()
    }

    /// The first run that starts at or after `from`. `from` must not be inside
    /// a run that starts before `floor`, the start of the unindexed range.
    pub fn run_from(&self, from: usize, floor: usize) -> Option<(usize, usize)> {
        let compared = self.compared_len();
        let mut address = from;
        if address > floor {
            while address < compared && self.differs(address - 1) && self.differs(address) {
                address += 1;
            }
        }
        while address < compared && !self.differs(address) {
            address += 1;
        }
        (address < compared).then(|| (address, self.run_end(address)))
    }

    /// The last run that starts before `before` and at or after `floor`.
    pub fn run_before(&self, before: usize, floor: usize) -> Option<(usize, usize)> {
        let mut address = before.min(self.compared_len());
        while address > floor && !self.differs(address - 1) {
            address -= 1;
        }
        if address <= floor {
            return None;
        }
        let mut start = address - 1;
        while start > floor && self.differs(start - 1) {
            start -= 1;
        }
        Some((start, self.run_end(start)))
    }

    fn run_end(&self, start: usize) -> usize {
        let mut end = start;
        while self.differs(end) {
            end += 1;
        }
        end
    }
}

fn scan_slices(image: &[u8], dump: &[u8], base: usize, index: &mut IndexBuilder) {
    for (chunk, (image, dump)) in image.chunks(CHUNK).zip(dump.chunks(CHUNK)).enumerate() {
        if image == dump {
            continue;
        }
        let start = base + chunk * CHUNK;
        for (offset, (a, b)) in image.iter().zip(dump).enumerate() {
            if a != b {
                index.mark(start + offset);
            }
        }
    }
}
