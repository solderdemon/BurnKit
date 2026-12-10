//! The history as CSV, saved through the native save dialog.

use std::sync::Arc;

use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use super::{HistoryEntry, HistoryStore, Outcome};

const HEADER: &str = "started_utc,duration_ms,operation,chip,programmer,firmware,outcome,detail";

/// Every entry, oldest first, as RFC 4180 CSV with a header row.
pub fn csv(entries: &[HistoryEntry]) -> String {
    let mut csv = format!("{HEADER}\r\n");
    for entry in entries {
        let outcome = match entry.outcome {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::Error => "error",
        };
        let fields = [
            utc(entry.started_unix_ms),
            entry.duration_ms.to_string(),
            field(&entry.operation),
            field(&entry.chip),
            field(entry.programmer.as_deref().unwrap_or("")),
            field(entry.firmware.as_deref().unwrap_or("")),
            outcome.into(),
            field(&entry.detail),
        ];
        csv += &fields.join(",");
        csv += "\r\n";
    }
    csv
}

/// Quotes a field that holds a comma, a quote, or a line break. A field
/// that a spreadsheet would run as a formula gets a leading apostrophe.
fn field(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@']) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

/// Unix milliseconds as `YYYY-MM-DDTHH:MM:SSZ`.
fn utc(unix_ms: u64) -> String {
    let seconds = unix_ms / 1000;
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's civil_from_days, for days since 1970-01-01.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

/// Saves the history as CSV. Returns false when the user cancels.
#[tauri::command]
pub async fn save_operation_history(
    window: WebviewWindow,
    history: State<'_, Arc<HistoryStore>>,
    title: String,
    filter: String,
) -> Result<bool, String> {
    let contents = csv(&history.entries());
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .set_file_name("burnkit-history.csv")
            .add_filter(filter, &["csv"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        std::fs::write(path, contents).map_err(|error| error.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_795_866_010_069), "2026-11-28T11:40:10Z");
        assert_eq!(utc(951_782_400_000), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn fields_are_quoted_and_formulas_defused() {
        assert_eq!(field("SST39SF040"), "SST39SF040");
        assert_eq!(field("a, b"), "\"a, b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(field("=SUM(A1)"), "'=SUM(A1)");
    }
}
