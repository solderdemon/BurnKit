//! The T56 and T76 FPGA algorithms. Both models load a bitstream for each
//! chip from `algorithm.xml`, which the library builds from the official
//! XGPro installers, checked against pinned SHA-256 hashes. It is kept in
//! the library's per-user data folder, where the minipro CLI keeps it too.

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::UNIX_EPOCH,
};

use minipro_core::{
    database::user_data_dir,
    device::ProgrammerModel,
    xgpro_fetch::{self, FetchOptions, Progress},
};
use serde::Serialize;
use tauri::{WebviewWindow, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

pub const MISSING: &str = "Install the T56 and T76 algorithms in Settings first.";
const BUSY: &str = "The algorithms are being installed.";
const CANCELLED: &str = "Installation cancelled.";

static INSTALLING: AtomicBool = AtomicBool::new(false);

/// Whether this model loads an algorithm for every chip.
pub fn needed(model: ProgrammerModel) -> bool {
    matches!(model, ProgrammerModel::T56 | ProgrammerModel::T76)
}

fn location() -> Option<PathBuf> {
    user_data_dir().map(|dir| dir.join("algorithm.xml"))
}

/// The installed `algorithm.xml`, if there is one.
pub fn installed() -> Option<PathBuf> {
    location().filter(|path| path.is_file())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlgorithmStatus {
    /// When `algorithm.xml` was written, or `None` while it is missing.
    installed_unix_ms: Option<u64>,
}

fn status() -> AlgorithmStatus {
    let installed_unix_ms = installed()
        .and_then(|path| path.metadata().ok())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|age| age.as_millis() as u64);
    AlgorithmStatus { installed_unix_ms }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum InstallProgress {
    Download {
        archive: &'static str,
        received: u64,
        total: Option<u64>,
    },
    Extract {
        archive: &'static str,
        done: usize,
        total: usize,
    },
}

/// Progress for the webview. Byte counts are sent at most once per MiB.
struct Reporter {
    events: Channel<InstallProgress>,
    total: Option<u64>,
    sent: u64,
}

impl Reporter {
    fn report(&mut self, progress: Progress) -> bool {
        let event = match progress {
            Progress::DownloadStart { archive, total } => {
                self.total = total;
                self.sent = 0;
                InstallProgress::Download {
                    archive,
                    received: 0,
                    total,
                }
            }
            Progress::DownloadBytes { archive, received } => {
                if received - self.sent < 1 << 20 {
                    return true;
                }
                self.sent = received;
                InstallProgress::Download {
                    archive,
                    received,
                    total: self.total,
                }
            }
            Progress::Processed {
                archive,
                done,
                total,
            } => InstallProgress::Extract {
                archive,
                done,
                total,
            },
            _ => return true,
        };
        // A closed window cancels the installation.
        self.events.send(event).is_ok()
    }
}

/// Builds `algorithm.xml` from the given installers, downloading the rest.
fn install(inputs: &[PathBuf], events: Channel<InstallProgress>) -> Result<(), String> {
    let mut reporter = Reporter {
        events,
        total: None,
        sent: 0,
    };
    let mut report = |progress| reporter.report(progress);
    let mut options = FetchOptions {
        input_files: inputs,
        progress: Some(&mut report),
        ..FetchOptions::default()
    };
    xgpro_fetch::fetch(&mut options)
        .map(|_| ())
        .map_err(|error| match error {
            minipro_core::error::MiniproError::Cancelled => CANCELLED.into(),
            error => error.to_string(),
        })
}

#[tauri::command]
pub fn algorithm_status() -> AlgorithmStatus {
    status()
}

/// Downloads the installers, or, with `from_files`, takes the ones the user
/// picks and downloads only what they lack. `None` when the pick is
/// cancelled.
#[tauri::command]
pub async fn install_algorithms(
    window: WebviewWindow,
    from_files: bool,
    title: String,
    filter: String,
    on_progress: Channel<InstallProgress>,
) -> Result<Option<AlgorithmStatus>, String> {
    if INSTALLING
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return Err(BUSY.into());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        let inputs = if from_files {
            let Some(picked) = window
                .dialog()
                .file()
                .set_parent(&window)
                .set_title(title)
                .add_filter(filter, &["rar", "exe"])
                .blocking_pick_files()
            else {
                return Ok(None);
            };
            picked
                .into_iter()
                .map(|path| path.into_path().map_err(|error| error.to_string()))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };
        install(&inputs, on_progress).map(|()| Some(status()))
    })
    .await
    .map_err(|error| error.to_string());
    INSTALLING.store(false, Ordering::Release);
    result?
}
