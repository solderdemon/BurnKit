//! Programmer presence, connection checks, and exclusive hardware access.

use crate::jobs::JobRejection;
use crate::model_profile::{ConnectedModel, ModelProfile};
use minipro_core::MiniproHandle;
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct HardwareLock {
    claimed: Arc<AtomicBool>,
    pub invalid: Arc<AtomicBool>,
}

pub struct HardwareReservation(Arc<AtomicBool>);

impl Drop for HardwareReservation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl HardwareLock {
    pub fn reserve(&self) -> Result<HardwareReservation, JobRejection> {
        self.claim(true)
    }

    /// Connection checks must still run after a cleanup failure so that a
    /// reconnected programmer can revalidate the session.
    pub fn reserve_for_check(&self) -> Result<HardwareReservation, JobRejection> {
        self.claim(false)
    }

    fn claim(&self, require_valid: bool) -> Result<HardwareReservation, JobRejection> {
        self.claimed
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| JobRejection::Busy)?;
        let reservation = HardwareReservation(self.claimed.clone());
        if require_valid && self.invalid.load(Ordering::Acquire) {
            return Err(JobRejection::Unavailable {
                message: "The programmer session is invalid. Disconnect and reconnect the programmer, then check the connection before retrying.".into(),
            });
        }
        Ok(reservation)
    }

    /// Call only after a fresh handle has been opened and interrogated.
    pub fn revalidate(&self) {
        self.invalid.store(false, Ordering::Release);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgrammerStatus {
    model: String,
    firmware: String,
    supported: bool,
    socket_pins: usize,
}

/// Detect programmer USB devices without opening or claiming their interfaces.
/// A missing programmer returns the catalog to the default model profile.
#[tauri::command]
pub async fn programmer_present(
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<bool, String> {
    let present = tauri::async_runtime::spawn_blocking(|| {
        nusb::list_devices()
            .map(|devices| {
                devices
                    .into_iter()
                    .any(|device| is_programmer_usb_id(device.vendor_id(), device.product_id()))
            })
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    if !present {
        connected.set(None);
    }
    Ok(present)
}

fn is_programmer_usb_id(vendor: u16, product: u16) -> bool {
    matches!(
        (vendor, product),
        (0x04d8, 0xe11c) | (0xa466, 0x0a53) | (0xa466, 0x1a86)
    )
}

/// Opens the first supported programmer and reports its actual model and firmware.
/// The reported model selects the model profile for the catalog and chip details.
/// A successful interrogation of a freshly opened handle revalidates a session
/// that a failed cleanup had invalidated.
#[tauri::command]
pub async fn check_programmer(
    lock: tauri::State<'_, HardwareLock>,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<ProgrammerStatus, String> {
    let reservation = lock
        .reserve_for_check()
        .map_err(|reason| reason.to_string())?;
    let hardware = lock.inner().clone();
    let connected = connected.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reservation = reservation;
        let handle = MiniproHandle::open().map_err(|error| {
            connected.set(None);
            error.to_string()
        })?;
        hardware.revalidate();
        connected.set(Some(handle.info.model));
        let profile = ModelProfile::new(handle.info.model);
        Ok(ProgrammerStatus {
            model: handle.info.model.to_string(),
            firmware: handle.info.firmware_str.clone(),
            supported: crate::support::model_is_qualified(profile.model()),
            socket_pins: profile.socket_pins(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_known_programmer_usb_ids() {
        assert!(super::is_programmer_usb_id(0xa466, 0x0a53));
        assert!(super::is_programmer_usb_id(0xa466, 0x1a86));
        assert!(super::is_programmer_usb_id(0x04d8, 0xe11c));
        assert!(!super::is_programmer_usb_id(0xa466, 0xffff));
    }

    use super::*;

    #[test]
    fn hardware_reservation_serializes_consumers_and_rejects_invalid_sessions() {
        let hardware = HardwareLock::default();
        let worker = hardware.clone();
        let reservation = hardware.reserve().unwrap();
        assert!(matches!(worker.reserve(), Err(JobRejection::Busy)));
        drop(reservation);
        let reservation = worker.reserve().unwrap();
        worker.invalid.store(true, Ordering::Release);
        drop(reservation);
        assert!(matches!(
            hardware.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));
        assert!(matches!(
            worker.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));
    }

    #[test]
    fn connection_check_revalidates_an_invalid_session() {
        let hardware = HardwareLock::default();
        hardware.invalid.store(true, Ordering::Release);
        assert!(matches!(
            hardware.reserve(),
            Err(JobRejection::Unavailable { .. })
        ));

        let reservation = hardware.reserve_for_check().unwrap();
        assert!(matches!(hardware.reserve(), Err(JobRejection::Busy)));
        hardware.revalidate();
        assert!(matches!(hardware.reserve(), Err(JobRejection::Busy)));
        drop(reservation);
        assert!(hardware.reserve().is_ok());
    }
}
