//! Totals and a capped, sorted index of differing runs.

use serde::{Deserialize, Serialize};

/// A maximal range of consecutive differing addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub start: usize,
    pub length: usize,
}

impl Run {
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            length: end - start,
        }
    }

    fn end(&self) -> usize {
        self.start + self.length
    }
}

/// Collects differing addresses in ascending order. Totals stay exact; the
/// run list stops growing at `limit` entries so memory stays bounded.
pub(crate) struct IndexBuilder {
    limit: usize,
    runs: Vec<Run>,
    open: Option<Run>,
    bytes: u64,
    count: u64,
    first: Option<usize>,
    last: Option<usize>,
    unindexed_from: Option<usize>,
}

impl IndexBuilder {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            runs: Vec::new(),
            open: None,
            bytes: 0,
            count: 0,
            first: None,
            last: None,
            unindexed_from: None,
        }
    }

    #[inline]
    pub fn mark(&mut self, address: usize) {
        match &mut self.open {
            Some(run) if run.end() == address => run.length += 1,
            open => {
                if let Some(run) = open.replace(Run::new(address, address + 1)) {
                    self.close(run);
                }
            }
        }
    }

    fn close(&mut self, run: Run) {
        self.count += 1;
        self.bytes += run.length as u64;
        self.first.get_or_insert(run.start);
        self.last = Some(run.end() - 1);
        if self.unindexed_from.is_some() {
            return;
        }
        if self.runs.len() < self.limit {
            self.runs.push(run);
        } else {
            self.unindexed_from = Some(run.start);
        }
    }

    pub fn finish(mut self) -> Index {
        if let Some(run) = self.open.take() {
            self.close(run);
        }
        self.runs.shrink_to_fit();
        Index {
            runs: self.runs,
            bytes: self.bytes,
            count: self.count,
            first: self.first,
            last: self.last,
            unindexed_from: self.unindexed_from,
        }
    }
}

pub(crate) struct Index {
    runs: Vec<Run>,
    pub bytes: u64,
    pub count: u64,
    pub first: Option<usize>,
    pub last: Option<usize>,
    /// The start of the first run left out of the index; every run that
    /// starts before it is indexed. `None` when the index is complete.
    pub unindexed_from: Option<usize>,
}

impl Index {
    pub fn indexed(&self) -> usize {
        self.runs.len()
    }

    /// The indexed runs, in ascending order.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The first indexed run that starts after `after`, or the first run.
    pub fn next(&self, after: Option<usize>) -> Option<Run> {
        let position = self
            .runs
            .partition_point(|run| after.is_some_and(|after| run.start <= after));
        self.runs.get(position).copied()
    }

    /// The last indexed run that starts before `before`, or the last run.
    pub fn previous(&self, before: Option<usize>) -> Option<Run> {
        let position = self
            .runs
            .partition_point(|run| before.is_none_or(|before| run.start < before));
        position.checked_sub(1).map(|position| self.runs[position])
    }
}
