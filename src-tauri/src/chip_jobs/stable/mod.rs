//! Stable reads: read the region several times and accept the data only
//! when every pass agrees.
//!
//! A stable read is a Read with a pass count, so the support tiers allow it
//! exactly where they allow Read. All passes run inside the job's single
//! programmer transaction. Each later pass is compared with pass 1 as soon
//! as it completes and then dropped, so at most two copies of the region
//! are held, plus a bitmap of differing addresses (one bit per byte) that is
//! allocated only once a pass disagrees.
//!
//! When every pass agrees, pass 1 is published as the chip dump, marked
//! with the pass count. When any pass disagrees, the job ends with
//! [`JobResult::UnstableRead`] and nothing is published: the previous dump
//! stays as it was, because data known to be unreliable must never replace
//! it or be mistaken for a good dump. A user who wants the bytes anyway can
//! run a plain Read, whose result is then explicitly a single read.

#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod tests;

use super::{ChipOutcome, updates::JobUpdates};
use crate::{
    buffers::compare::index::IndexBuilder,
    jobs::{JobOperation, JobPhase, JobRequest, JobResult, UnstableReport},
};
use minipro_core::error::Result as ProgrammerResult;

pub const MIN_PASSES: u8 = 2;
pub const MAX_PASSES: u8 = 5;
/// At most this many differing runs are reported.
pub const REPORTED_RUNS: usize = 16;
/// Passes are compared in chunks; only differing chunks are scanned by byte.
const CHUNK: usize = 4096;

/// A pass count is only valid on a Read, from 2 to 5.
pub(super) fn validate(request: &JobRequest) -> Result<(), String> {
    match request.passes {
        None => Ok(()),
        Some(_) if request.operation != JobOperation::Read => {
            Err("Only Read takes a pass count.".into())
        }
        Some(passes) if !(MIN_PASSES..=MAX_PASSES).contains(&passes) => {
            Err("A stable read takes 2 to 5 passes.".into())
        }
        Some(_) => Ok(()),
    }
}

/// Reads the region once, or `passes` times for a stable read. `read`
/// performs one complete pass and reports `(done, total)` progress.
pub(super) fn read_region(
    updates: &JobUpdates,
    passes: Option<u8>,
    total: usize,
    mut read: impl FnMut(&mut dyn FnMut(usize, usize)) -> ProgrammerResult<Vec<u8>>,
) -> ProgrammerResult<ChipOutcome> {
    let Some(passes) = passes else {
        let mut progress = updates.byte_progress(JobPhase::Transfer, total);
        return read(&mut progress).map(|bytes| ChipOutcome::Dump {
            bytes,
            stable_passes: None,
        });
    };
    let outcome = compare_passes(passes, |pass| {
        updates.set_pass(Some((pass, passes)));
        let mut progress = updates.byte_progress(JobPhase::Transfer, total);
        read(&mut progress)
    });
    updates.set_pass(None);
    let outcome = outcome?;
    Ok(match outcome {
        PassOutcome::Stable(bytes) => ChipOutcome::Dump {
            bytes,
            stable_passes: Some(passes),
        },
        PassOutcome::Unstable(report) => ChipOutcome::Report(JobResult::UnstableRead(report)),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PassOutcome {
    /// Every pass agreed; the bytes of pass 1.
    Stable(Vec<u8>),
    Unstable(UnstableReport),
}

/// Runs `read_pass` for passes 1 to `passes` and compares each later pass
/// with pass 1 as it completes. The first error ends the read.
pub(super) fn compare_passes<E>(
    passes: u8,
    mut read_pass: impl FnMut(u8) -> Result<Vec<u8>, E>,
) -> Result<PassOutcome, E> {
    let first = read_pass(1)?;
    let mut differences = Differences::default();
    let mut differing_passes = Vec::new();
    for pass in 2..=passes {
        let bytes = read_pass(pass)?;
        if differences.mark(&first, &bytes) {
            differing_passes.push(pass);
        }
    }
    if differing_passes.is_empty() {
        return Ok(PassOutcome::Stable(first));
    }
    Ok(PassOutcome::Unstable(
        differences.report(passes, differing_passes),
    ))
}

/// The union of addresses where any pass differed from pass 1.
#[derive(Default)]
struct Differences {
    words: Vec<u64>,
}

impl Differences {
    /// Marks where `other` differs from `first`; true when it differs at all.
    /// Bytes past the end of the shorter pass count as differing.
    fn mark(&mut self, first: &[u8], other: &[u8]) -> bool {
        let common = first.len().min(other.len());
        let mut differs = false;
        let chunks = first[..common]
            .chunks(CHUNK)
            .zip(other[..common].chunks(CHUNK));
        for (index, (a, b)) in chunks.enumerate() {
            if a == b {
                continue;
            }
            differs = true;
            for (offset, _) in a.iter().zip(b).enumerate().filter(|(_, (x, y))| x != y) {
                self.set(index * CHUNK + offset);
            }
        }
        for address in common..first.len().max(other.len()) {
            differs = true;
            self.set(address);
        }
        differs
    }

    fn set(&mut self, address: usize) {
        let word = address / 64;
        if word >= self.words.len() {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1 << (address % 64);
    }

    fn report(&self, passes: u8, differing_passes: Vec<u8>) -> UnstableReport {
        let mut builder = IndexBuilder::new(REPORTED_RUNS);
        for (word, &bits) in self.words.iter().enumerate() {
            let mut bits = bits;
            while bits != 0 {
                builder.mark(word * 64 + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
        let index = builder.finish();
        UnstableReport {
            passes,
            differing_passes,
            differing_bytes: index.bytes,
            run_count: index.count,
            runs: index.runs().to_vec(),
            last_address: index.last.map(|address| address as u64),
        }
    }
}
