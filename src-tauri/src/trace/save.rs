//! Saving the last job's trace through the native save dialog.

use std::{fs::File, io::BufWriter, sync::Arc};

use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use super::JobTraces;

const NO_TRACE: &str = "No USB trace is available yet. Run a chip job or SRAM test first.";

/// Save the most recent job's trace. Returns false when the user cancels.
#[tauri::command]
pub async fn save_job_trace(
    window: WebviewWindow,
    traces: State<'_, Arc<JobTraces>>,
    title: String,
    filter: String,
) -> Result<bool, String> {
    let trace = traces.last().ok_or(NO_TRACE)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .set_file_name(format!("burnkit-job-{}.trace.jsonl", trace.header.job_id))
            .add_filter(filter, &["jsonl"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        let file = File::create(path).map_err(|error| error.to_string())?;
        trace
            .write_jsonl(BufWriter::new(file))
            .map_err(|error| error.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}
