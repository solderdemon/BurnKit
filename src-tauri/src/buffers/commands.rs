//! Tauri entry points for the buffers. File dialogs run on a blocking thread
//! and the store does the work.

use super::compare::{ComparisonSummary, Jump, Side};
use super::{BufferList, BufferMetadata, BufferStore, OpenOutcome, import::file_name};
use crate::image_format::{ImageFormat, OPEN_EXTENSIONS};
use crate::jobs::{BufferReference, MemoryRegion};
use crate::model_profile::ConnectedModel;
use std::{io::Write, path::Path, sync::Arc};
use tauri::{State, WebviewWindow, ipc::Response};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn list_buffers(store: State<'_, Arc<BufferStore>>) -> Result<BufferList, String> {
    let buffers = store.lock()?;
    Ok(BufferList {
        image: buffers.image.as_ref().map(|buffer| buffer.metadata.clone()),
        dump: buffers.dump.as_ref().map(|buffer| buffer.metadata.clone()),
    })
}

#[tauri::command]
pub async fn buffer_range(
    store: State<'_, Arc<BufferStore>>,
    reference: BufferReference,
    offset: usize,
    length: usize,
) -> Result<Response, String> {
    store.range(&reference, offset, length).map(Response::new)
}

/// Compares the image with the dump, using the size of `chip_name`'s region for the size rule.
#[tauri::command]
pub async fn compare_buffers(
    store: State<'_, Arc<BufferStore>>,
    connected: State<'_, ConnectedModel>,
    image: BufferReference,
    dump: BufferReference,
    chip_name: Option<String>,
) -> Result<ComparisonSummary, String> {
    let store = Arc::clone(&store);
    let model = connected.profile().model();
    tauri::async_runtime::spawn_blocking(move || {
        let chip = chip_name
            .map(|name| crate::support::find(&name, model).map_err(|error| error.to_string()))
            .transpose()?;
        store.compare(&image, &dump, chip.as_ref())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn jump_to_difference(
    store: State<'_, Arc<BufferStore>>,
    token: u64,
    from: Option<usize>,
    forward: bool,
) -> Result<Option<Jump>, String> {
    store.jump_to_difference(token, from, forward)
}

/// The other buffer's values for a window of the buffer on screen.
#[tauri::command]
pub async fn comparison_window(
    store: State<'_, Arc<BufferStore>>,
    token: u64,
    viewed: Side,
    offset: usize,
    length: usize,
) -> Result<Response, String> {
    store
        .comparison_window(token, viewed, offset, length)
        .map(Response::new)
}

#[tauri::command]
pub async fn open_image(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    title: String,
    filter: String,
    region: Option<MemoryRegion>,
) -> Result<Option<OpenOutcome>, String> {
    let store = Arc::clone(&store);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = store
            .file_dialog
            .try_lock()
            .map_err(|_| "A file dialog is already open.")?;
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .add_filter(filter, &OPEN_EXTENSIONS)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        store
            .open_path(&path, region.unwrap_or(MemoryRegion::Code))
            .map(Some)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Shows the last image opened for `region`, if the image shown is of
/// another region. Returns the image shown.
#[tauri::command]
pub async fn show_region_image(
    store: State<'_, Arc<BufferStore>>,
    region: MemoryRegion,
) -> Result<Option<BufferMetadata>, String> {
    store.show_region(region)
}

/// Opens the file last dropped on the window, as the dialog would.
/// Returns `None` when there is none, or it was already opened.
#[tauri::command]
pub async fn open_dropped_image(
    store: State<'_, Arc<BufferStore>>,
    region: Option<MemoryRegion>,
) -> Result<Option<OpenOutcome>, String> {
    let store = Arc::clone(&store);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = store.dropped.lock().ok().and_then(|mut path| path.take()) else {
            return Ok(None);
        };
        store
            .open_path(&path, region.unwrap_or(MemoryRegion::Code))
            .map(Some)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn confirm_import(
    store: State<'_, Arc<BufferStore>>,
    token: u64,
    base_address: u32,
) -> Result<BufferMetadata, String> {
    store.confirm_import(token, base_address)
}

#[tauri::command]
pub async fn cancel_import(store: State<'_, Arc<BufferStore>>, token: u64) -> Result<(), String> {
    store.cancel_import(token)
}

#[tauri::command]
pub async fn save_image(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    reference: BufferReference,
    format: ImageFormat,
    title: String,
    filter: String,
) -> Result<Option<String>, String> {
    let store = Arc::clone(&store);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = store
            .file_dialog
            .try_lock()
            .map_err(|_| "A file dialog is already open.")?;
        let (metadata, output) = store.export(&reference, format)?;
        let stem = Path::new(&metadata.source)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .set_file_name(format!("{stem}.{}", format.extension()))
            .add_filter(filter, save_extensions(format))
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        write_file(&path, &output)?;
        Ok(Some(file_name(&path)))
    })
    .await
    .map_err(|error| error.to_string())?
}

fn save_extensions(format: ImageFormat) -> &'static [&'static str] {
    match format {
        ImageFormat::Bin => &["bin"],
        ImageFormat::IntelHex => &["hex", "ihx", "ihex"],
        ImageFormat::SRecord => &["srec", "s19", "s28", "s37", "mot"],
        ImageFormat::Jedec => &["jed"],
    }
}

/// Writes through a temporary file in the same folder so a failed save
/// never leaves a partial file in place of the original.
pub(super) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        let parent = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        output.write_all(bytes)?;
        output.as_file().sync_all()?;
        output.persist(path)?;
        Ok(())
    };
    write().map_err(|error| format!("Could not save the file. {error}"))
}
