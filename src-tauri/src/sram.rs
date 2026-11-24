use std::sync::{Arc, atomic::Ordering};

use minipro_core::{
    MiniproHandle,
    database::{DatabasePaths, find_device},
    device::ProgrammerModel,
    operations,
};
use serde::Serialize;
use tauri::{State, ipc::Channel};

use crate::{
    programmer::HardwareLock,
    transaction::{self, TransactionError},
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    done: usize,
    total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mismatch {
    address: u32,
    expected: u8,
    actual: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternResult {
    name: String,
    mismatch: Option<Mismatch>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SramReport {
    firmware: String,
    bytes: usize,
    patterns: Vec<PatternResult>,
}

#[tauri::command]
pub async fn test_sram(
    confirmed: bool,
    on_progress: Channel<Progress>,
    lock: State<'_, HardwareLock>,
) -> Result<SramReport, String> {
    if !confirmed {
        return Err("Confirm that the SRAM test overwrites its contents.".into());
    }
    let invalid = lock.invalid.clone();
    let lock = lock.lock.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.try_lock().map_err(|_| "Programmer is busy or unavailable".to_string())?;
        if invalid.load(Ordering::SeqCst) {
            return Err("The programmer session is invalid. Disconnect the programmer and restart BurnKit before retrying.".into());
        }
        let paths = DatabasePaths::resolve(None, None, None).map_err(|e| e.to_string())?;
        let chip = find_device(&paths, "628512", ProgrammerModel::T48).map_err(|e| e.to_string())?;
        if !chip.is_volatile_sram() || chip.code_memory_bytes() != 524_288 {
            return Err("Unexpected SRAM profile in the chip database.".into());
        }
        let mut handle = MiniproHandle::open().map_err(|e| e.to_string())?;
        if handle.info.model != ProgrammerModel::T48 {
            return Err(format!("Expected a T48; found {}.", handle.info.model));
        }
        let firmware = handle.info.firmware_str.clone();
        let result = transaction::run(&mut handle, |handle| {
            handle.begin_transaction(Arc::new(chip))?;
            let mut last_percent = 0;
            operations::sram_test(handle, Some(&mut |done, total| {
                let percent = done.saturating_mul(100) / total.max(1);
                if percent > last_percent {
                    last_percent = percent;
                    let _ = on_progress.send(Progress { done, total });
                }
            }))
        }, |handle| handle.end_transaction());
        let report = result.map_err(|error| match error {
            TransactionError::Cleanup(error) => {
                invalid.store(true, Ordering::SeqCst);
                format!("Could not finish the programmer transaction: {error}. Disconnect the programmer and restart BurnKit before retrying.")
            }
            TransactionError::CleanupPanicked => {
                invalid.store(true, Ordering::SeqCst);
                "Programmer transaction cleanup stopped unexpectedly. Disconnect the programmer and restart BurnKit before retrying.".into()
            }
            TransactionError::Operation(error) => format!("SRAM test failed: {error}"),
            TransactionError::OperationPanicked => "The SRAM test stopped unexpectedly; the transaction was ended.".into(),
        })?;
        Ok(SramReport {
            firmware,
            bytes: report.bytes,
            patterns: report.patterns.into_iter().map(|pattern| PatternResult {
                name: pattern.name,
                mismatch: pattern.mismatch.map(|(address, expected, actual)| Mismatch { address, expected, actual }),
            }).collect(),
        })
    }).await.map_err(|error| format!("SRAM worker failed: {error}"))?
}
