//! Projects: a chip, its images, the steps of Program, and the
//! configuration words to write, saved together and reopened in one step.

mod format;
#[cfg(test)]
mod tests;

use std::{
    fs::File,
    io::{BufReader, BufWriter},
    path::Path,
    sync::Arc,
};

use minipro_core::device::{Device, ProgrammerModel};
use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::{
    buffers::{BufferList, BufferStore, RegionImage},
    jobs::{MemoryRegion, ProgramOptions},
    mcu_config::ConfigValue,
    model_profile::ConnectedModel,
    support,
};

pub use format::Manifest;
use format::{ImageEntry, crc32};

const EXTENSION: &str = "burnkit";

/// What the interface saves beside the images.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
    pub chip: String,
    pub program: Option<ProgramOptions>,
    pub config: Option<Vec<ConfigValue>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedProject {
    /// The project's file name.
    pub name: String,
    pub chip: String,
    pub program: Option<ProgramOptions>,
    pub config: Option<Vec<ConfigValue>>,
    pub buffers: BufferList,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Saves the chip's last image of each of its regions with `request`.
/// Images of regions the chip does not have stay out.
pub fn save(
    path: &Path,
    store: &BufferStore,
    chip: &Device,
    request: SaveRequest,
) -> Result<(), String> {
    let mut entries = Vec::new();
    let mut images = Vec::new();
    for (metadata, bytes) in store.region_images()? {
        if metadata.region().bytes(chip).is_none() {
            continue;
        }
        entries.push(ImageEntry {
            region: metadata.region(),
            source: metadata.source().into(),
            format: metadata.format(),
            layout: metadata.layout().cloned(),
            size: bytes.len() as u64,
            crc32: crc32(&bytes),
        });
        images.push(bytes);
    }
    let manifest = Manifest {
        chip: chip.name.clone(),
        program: request.program,
        config: request.config,
        images: entries,
    };
    let error = |error: std::io::Error| format!("Could not save the project. {error}");
    let file = File::create(path).map_err(error)?;
    format::write(BufWriter::new(file), &manifest, &images).map_err(error)
}

/// Opens a project for `model`, replacing every region's image. A chip
/// the model's catalog does not have is refused before any image changes.
pub fn open(
    path: &Path,
    store: &BufferStore,
    model: ProgrammerModel,
) -> Result<OpenedProject, String> {
    let file = File::open(path).map_err(|error| format!("Could not open the project. {error}"))?;
    let (manifest, images) = format::read(BufReader::new(file))?;
    let chip = support::find(&manifest.chip, model).map_err(|_| {
        format!(
            "The {model} catalog has no {}, the chip of this project.",
            manifest.chip
        )
    })?;
    if let Some(entry) = manifest
        .images
        .iter()
        .find(|entry| entry.region.bytes(&chip).is_none())
    {
        return Err(format!(
            "The project holds a {} image, which {} does not have.",
            entry.region.label(),
            chip.name
        ));
    }
    let images = manifest
        .images
        .iter()
        .zip(images)
        .map(|(entry, bytes)| RegionImage {
            region: entry.region,
            source: entry.source.clone(),
            format: entry.format,
            layout: entry.layout.clone(),
            bytes,
        })
        .collect();
    let buffers = store.replace_images(images, MemoryRegion::main(&chip))?;
    Ok(OpenedProject {
        name: file_name(path),
        chip: chip.name,
        program: manifest.program,
        config: manifest.config,
        buffers,
    })
}

/// Saves a project through the native save dialog. Returns its file
/// name, or `None` when the user cancels.
#[tauri::command]
pub async fn save_project(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    connected: State<'_, ConnectedModel>,
    request: SaveRequest,
    title: String,
    filter: String,
) -> Result<Option<String>, String> {
    let store = Arc::clone(&store);
    let model = connected.profile().model();
    tauri::async_runtime::spawn_blocking(move || {
        let chip = support::find(&request.chip, model).map_err(|error| error.to_string())?;
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .set_file_name(format!("{}.{EXTENSION}", safe_name(&chip.name)))
            .add_filter(filter, &[EXTENSION])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        save(&path, &store, &chip, request)?;
        Ok(Some(file_name(&path)))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Opens a project through the native open dialog. Returns `None` when
/// the user cancels.
#[tauri::command]
pub async fn open_project(
    window: WebviewWindow,
    store: State<'_, Arc<BufferStore>>,
    connected: State<'_, ConnectedModel>,
    title: String,
    filter: String,
) -> Result<Option<OpenedProject>, String> {
    let store = Arc::clone(&store);
    let model = connected.profile().model();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .add_filter(filter, &[EXTENSION])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|error| error.to_string())?;
        open(&path, &store, model).map(Some)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// A chip name as a file name: catalog names hold `/`, `@`, and spaces.
fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect()
}
