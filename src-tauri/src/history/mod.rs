//! The operation history: every finished job on the programmer, kept
//! between sessions in the app data folder and exportable as CSV.
//!
//! The file is JSON Lines, one entry per line, appended as jobs finish.
//! It keeps the most recent [`LIMIT`] entries; a line that cannot be read
//! is skipped, so a damaged file loses only that line.

pub mod export;
mod summary;
#[cfg(test)]
mod tests;

use std::{
    collections::VecDeque,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::trace::TraceHeader;

pub use summary::{Summary, chip_job};

/// The most entries kept. The file is trimmed back to this once it holds
/// a tenth more, so that most jobs only append a line.
pub const LIMIT: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// The job did what was asked and the chip answered as expected.
    Passed,
    /// The job ran and the chip did not pass: a mismatch, a failed test,
    /// a wrong ID, a chip that is not blank.
    Failed,
    /// The job could not run to its end.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub started_unix_ms: u64,
    pub duration_ms: u64,
    /// The job operation in its wire form (`read`, `program`,
    /// `logicAutoFind`, `selfTest`, `sramTest`, ...).
    pub operation: String,
    /// The catalog name, or the job's own label; empty for a self-test.
    pub chip: String,
    /// The programmer model and firmware, when the programmer opened.
    pub programmer: Option<String>,
    pub firmware: Option<String>,
    pub outcome: Outcome,
    /// What the job reported, in English.
    pub detail: String,
}

impl HistoryEntry {
    fn new(header: &TraceHeader, summary: Summary) -> Self {
        let operation = header
            .operation
            .split_once('(')
            .map_or(header.operation.as_str(), |(name, _)| name);
        Self {
            started_unix_ms: header.started_unix_ms,
            duration_ms: header.duration_us / 1000,
            operation: operation.into(),
            chip: header.chip.clone(),
            programmer: header.programmer.as_ref().map(|p| p.model.clone()),
            firmware: header.programmer.as_ref().map(|p| p.firmware.clone()),
            outcome: summary.outcome,
            detail: summary.detail,
        }
    }
}

/// The history in memory and the file it is saved to. Until a file is
/// set, jobs are kept for this session only.
#[derive(Default)]
pub struct HistoryStore {
    path: OnceLock<PathBuf>,
    entries: Mutex<VecDeque<HistoryEntry>>,
}

impl HistoryStore {
    /// Reads the saved history, if any, and saves every later job to `path`.
    pub fn load(&self, path: PathBuf) {
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        let mut entries: VecDeque<HistoryEntry> = saved
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let excess = entries.len().saturating_sub(LIMIT);
        entries.drain(..excess);
        if excess > 0 {
            let _ = rewrite(&path, &entries);
        }
        if let Ok(mut kept) = self.entries.lock() {
            *kept = entries;
        }
        let _ = self.path.set(path);
    }

    /// Records a finished job from its trace header. `None` means the
    /// trace was already stored, and with it the entry. The history never
    /// fails a job, so a file that cannot be written is skipped.
    pub fn record(&self, header: Option<TraceHeader>, summary: Summary) {
        let Some(header) = header else {
            return;
        };
        let entry = HistoryEntry::new(&header, summary);
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        entries.push_back(entry.clone());
        let Some(path) = self.path.get() else {
            entries.truncate_front(LIMIT);
            return;
        };
        if entries.len() > LIMIT + LIMIT / 10 {
            entries.truncate_front(LIMIT);
            let _ = rewrite(path, &entries);
        } else {
            let _ = append(path, &entry);
        }
    }

    /// Every kept entry, oldest first.
    pub fn entries(&self) -> Vec<HistoryEntry> {
        self.entries
            .lock()
            .map(|entries| entries.iter().cloned().collect())
            .unwrap_or_default()
    }
}

trait TruncateFront {
    fn truncate_front(&mut self, len: usize);
}

impl<T> TruncateFront for VecDeque<T> {
    fn truncate_front(&mut self, len: usize) {
        let excess = self.len().saturating_sub(len);
        self.drain(..excess);
    }
}

fn append(path: &Path, entry: &HistoryEntry) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(&line)
}

/// Writes through a temporary file so a crash never leaves half a file.
fn rewrite(path: &Path, entries: &VecDeque<HistoryEntry>) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut contents = Vec::new();
    for entry in entries {
        serde_json::to_writer(&mut contents, entry)?;
        contents.push(b'\n');
    }
    let temporary = path.with_extension("jsonl.tmp");
    std::fs::write(&temporary, contents)?;
    std::fs::rename(temporary, path)
}

/// Every kept entry, newest first.
#[tauri::command]
pub fn operation_history(history: State<'_, Arc<HistoryStore>>) -> Vec<HistoryEntry> {
    let mut entries = history.entries();
    entries.reverse();
    entries
}
