//! Usage statistics: what the programmer did on this machine, kept
//! between sessions in the app data folder.

mod tally;
#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::State;

pub use tally::{Tally, chip_job};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Counts {
    pub passed: u64,
    pub failed: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageStats {
    /// When the first job was recorded, in Unix milliseconds.
    pub since: Option<u64>,
    pub programmed: Counts,
    pub verified: Counts,
    pub read: Counts,
    /// Logic IC and SRAM tests.
    pub tested: Counts,
    /// Every job that ran on the programmer, and their total time.
    pub jobs: u64,
    pub busy_millis: u64,
}

impl UsageStats {
    fn record(&mut self, tally: Option<Tally>, elapsed: Duration, now: u64) {
        self.since.get_or_insert(now);
        self.jobs += 1;
        self.busy_millis = self
            .busy_millis
            .saturating_add(elapsed.as_millis().try_into().unwrap_or(u64::MAX));
        if let Some(tally) = tally {
            let counts = match tally.kind {
                tally::Kind::Programmed => &mut self.programmed,
                tally::Kind::Verified => &mut self.verified,
                tally::Kind::Read => &mut self.read,
                tally::Kind::Tested => &mut self.tested,
            };
            if tally.passed {
                counts.passed += 1;
            } else {
                counts.failed += 1;
            }
        }
    }
}

/// The statistics in memory and the file they are saved to. Until a file
/// is set, jobs are counted for this session only.
#[derive(Default)]
pub struct StatsStore {
    path: OnceLock<PathBuf>,
    stats: Mutex<UsageStats>,
}

impl StatsStore {
    /// Reads the saved statistics, if any, and saves every later job to `path`.
    pub fn load(&self, path: PathBuf) {
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<UsageStats>(&bytes).ok());
        if let (Some(saved), Ok(mut stats)) = (saved, self.stats.lock()) {
            *stats = saved;
        }
        let _ = self.path.set(path);
    }

    /// Counts a finished job. Statistics never fail a job, so a file that
    /// cannot be written is skipped.
    pub fn record(&self, tally: Option<Tally>, elapsed: Duration) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis() as u64);
        let Ok(mut stats) = self.stats.lock() else {
            return;
        };
        stats.record(tally, elapsed, now);
        if let Some(path) = self.path.get() {
            let _ = save(path, &stats);
        }
    }

    pub fn snapshot(&self) -> UsageStats {
        self.stats
            .lock()
            .map(|stats| stats.clone())
            .unwrap_or_default()
    }
}

/// Writes through a temporary file so a crash never leaves half a file.
fn save(path: &Path, stats: &UsageStats) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec(stats)?)?;
    std::fs::rename(temporary, path)
}

#[tauri::command]
pub fn usage_stats(stats: State<'_, Arc<StatsStore>>) -> UsageStats {
    stats.snapshot()
}
