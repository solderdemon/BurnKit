//! USB transport layer.
//!
//! Abstracts over `nusb` bulk transfers so the rest of the crate never
//! touches raw USB primitives.  All transfers are made synchronous via
//! `pollster::block_on`.
//!
//! Endpoint map (from usb_nix.c):
//!
//! | Endpoint | Direction | Purpose                         |
//! |----------|-----------|---------------------------------|
//! | 0x01     | OUT       | Send command packet (64 B)      |
//! | 0x81     | IN        | Receive response packet (64 B)  |
//! | 0x02     | OUT       | Write payload, even 64-B blocks |
//! | 0x03     | OUT       | Write payload, odd 64-B blocks  |
//! | 0x82     | IN        | Read payload, even 64-B blocks  |
//! | 0x83     | IN        | Read payload, odd 64-B blocks   |
//! | 0x05     | OUT       | T76 write payload (single EP)   |
//! | 0x82     | IN        | T76 read payload                |
//!
//! BurnKit: a [`UsbDevice`] can also carry a [`UsbTransport`] in place of
//! the nusb interface, so the protocol code runs unchanged against a
//! scripted programmer in tests. An optional [`UsbObserver`] sees every
//! transfer on either path.

use log::trace;
use nusb::transfer::RequestBuffer;
use nusb::{DeviceInfo, Interface};
use std::sync::Arc;
use std::time::Duration;

use crate::{
    device::ProgrammerModel,
    error::{MiniproError, Result},
};

/// Timeout for outgoing USB transfers (sends, payload writes).  Matches
/// the C minipro's `MP_USBTIMEOUT` (5 seconds).  Sends are fast — the
/// firmware accepts data quickly even if processing it takes longer.
const USB_SEND_TIMEOUT: Duration = Duration::from_secs(5);

/// Timeout for incoming USB transfers (responses, payload reads).  Matches
/// the C minipro's `MP_USB_READ_TIMEOUT` (6 minutes).  The firmware may
/// take a long time to respond during slow operations like EPROM writes
/// (e.g. 27512 takes >5s per block to program before the status response
/// is ready).  Using the short send timeout here caused false timeouts on
/// slow EPROMs.
const USB_RECV_TIMEOUT: Duration = Duration::from_secs(360);

/// Race a future against a timer.  If the timer fires first, return a
/// timeout error.  Dropping the losing future cancels the pending USB
/// transfer (nusb cancels transfers when their futures are dropped).
fn block_on_with_timeout<F, T>(fut: F, timeout: Duration) -> Result<T>
where
    F: std::future::Future<Output = T> + std::marker::Unpin,
{
    let timer = timer_future(timeout);
    match pollster::block_on(futures::future::select(fut, timer)) {
        futures::future::Either::Left((result, _)) => Ok(result),
        futures::future::Either::Right(_) => Err(MiniproError::Protocol(
            "USB transfer timed out — the programmer may be in a bad state. \
             Unplug it, wait 20-30 seconds, plug it back in, and try again."
                .into(),
        )),
    }
}

/// A timer whose worker is cancelled and joined when the transfer completes.
struct CancelableTimer {
    receiver: futures::channel::oneshot::Receiver<()>,
    signal: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl std::future::Future for CancelableTimer {
    type Output = std::result::Result<(), futures::channel::oneshot::Canceled>;

    fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        std::pin::Pin::new(&mut self.receiver).poll(cx)
    }
}

impl Drop for CancelableTimer {
    fn drop(&mut self) {
        let (lock, wake) = &*self.signal;
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
        wake.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn timer_future(duration: Duration) -> CancelableTimer {
    let (tx, receiver) = futures::channel::oneshot::channel();
    let signal = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let worker_signal = signal.clone();
    let worker = std::thread::spawn(move || {
        let (lock, wake) = &*worker_signal;
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _) = wake.wait_timeout_while(guard, duration, |cancelled| !*cancelled)
            .unwrap_or_else(|e| e.into_inner());
        if !*guard { let _ = tx.send(()); }
    });
    CancelableTimer { receiver, signal, worker: Some(worker) }
}

// ── USB VID/PID constants ────────────────────────────────────────────────────

const TL866_VID: u16 = 0x04d8;
/// USB PID of the TL866A/CS.
pub const TL866_PID: u16 = 0xe11c;
const TL866II_VID: u16 = 0xa466;
/// USB PID shared by the TL866II+, T48, and T56.
pub const TL866II_PID: u16 = 0x0a53;
const T76_VID: u16 = 0xa466;
/// USB PID of the T76, which selects its single-endpoint payload path.
pub const T76_PID: u16 = 0x1a86;

#[allow(dead_code)]
const USB_TIMEOUT_MS: u32 = 5_000;

const CMD_EP_OUT: u8 = 0x01;
const CMD_EP_IN: u8 = 0x81;
const DATA_EP2_OUT: u8 = 0x02;
const DATA_EP3_OUT: u8 = 0x03;
const DATA_EP2_IN: u8 = 0x82;
const DATA_EP3_IN: u8 = 0x83;
const T76_DATA_EP_OUT: u8 = 0x05;

// ── Device open ──────────────────────────────────────────────────────────────

/// Identifies which USB VID/PID a `DeviceInfo` matches.
fn classify(info: &DeviceInfo) -> Option<ProgrammerModel> {
    let (vid, pid) = (info.vendor_id(), info.product_id());
    match (vid, pid) {
        (T76_VID, T76_PID) => Some(ProgrammerModel::T76),
        (TL866II_VID, TL866II_PID) => {
            // T56 and T48 share the same VID/PID as TL866II+; the model is
            // determined after opening by reading the system-info response.
            Some(ProgrammerModel::Tl866iiPlus)
        }
        (TL866_VID, TL866_PID) => Some(ProgrammerModel::Tl866a),
        _ => None,
    }
}

/// Programmer model family implied by a USB PID alone, as [`classify`]
/// reports it before the system-info query refines it.
pub fn model_for_pid(pid: u16) -> Option<ProgrammerModel> {
    match pid {
        T76_PID => Some(ProgrammerModel::T76),
        TL866II_PID => Some(ProgrammerModel::Tl866iiPlus),
        TL866_PID => Some(ProgrammerModel::Tl866a),
        _ => None,
    }
}

/// A bulk-transfer backend that stands in for real USB (BurnKit).
///
/// [`UsbDevice`] keeps all endpoint selection (command endpoint, EP2/EP3
/// payload splitting, the T76 single-endpoint path); a transport only
/// carries individual transfers. Transfers the real path submits
/// concurrently (EP2 and EP3) reach a transport as two calls, EP2 first.
pub trait UsbTransport: Send + Sync {
    /// Carry one bulk OUT transfer on `endpoint`.
    fn bulk_out(&self, endpoint: u8, data: &[u8]) -> Result<()>;

    /// Carry one bulk IN transfer of at most `len` bytes on `endpoint`.
    fn bulk_in(&self, endpoint: u8, len: usize, timeout: Duration) -> Result<Vec<u8>>;

    /// Poll `endpoint` for data that may or may not be pending, as the
    /// trailing-byte probe and the T76 pipe drain do. `None` means nothing
    /// arrived, which on real hardware is a timeout rather than an error.
    fn bulk_in_probe(&self, endpoint: u8, len: usize, timeout: Duration) -> Option<Vec<u8>> {
        self.bulk_in(endpoint, len, timeout).ok()
    }
}

/// How a transfer seen by a [`UsbObserver`] was made (BurnKit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferKind {
    /// A bulk OUT transfer.
    Out,
    /// A bulk IN transfer of at most `requested` bytes.
    In { requested: usize },
    /// A bulk IN poll that tolerates silence (trailing-byte probe, T76
    /// pipe drain). Silence, including a timeout, is reported as empty data.
    Probe { requested: usize },
}

/// One finished bulk transfer, successful or not (BurnKit).
///
/// Transfers the real path submits concurrently (EP2 and EP3) are
/// reported after both complete, EP2 first.
#[derive(Debug, Clone, Copy)]
pub struct Transfer<'a> {
    /// Endpoint address.
    pub endpoint: u8,
    /// Direction, and for reads the requested length.
    pub kind: TransferKind,
    /// Bytes sent (OUT) or received (IN); empty for a failed read.
    pub data: &'a [u8],
    /// Why the transfer failed, timeouts included.
    pub error: Option<&'a MiniproError>,
}

/// Sees every transfer a [`UsbDevice`] makes (BurnKit).
pub trait UsbObserver: Send + Sync {
    /// Called once per transfer, after it finishes.
    fn transfer(&self, transfer: &Transfer<'_>);
}

/// A claimed USB interface ready for transfers.
#[derive(Default)]
pub struct UsbDevice {
    interface: Option<Interface>,
    /// BurnKit: replaces `interface` when the device runs on a scripted
    /// transport instead of real USB.
    transport: Option<Box<dyn UsbTransport>>,
    /// BurnKit: told about every transfer when set.
    observer: Option<Arc<dyn UsbObserver>>,
    /// The USB PID, used to select T76-specific payload endpoints.
    pid: u16,
}

impl UsbDevice {
    /// Build a device whose transfers go to `transport` instead of USB.
    /// `pid` selects the endpoint layout exactly as a real device's PID does.
    pub fn from_transport(transport: Box<dyn UsbTransport>, pid: u16) -> Self {
        Self {
            interface: None,
            transport: Some(transport),
            observer: None,
            pid,
        }
    }

    /// Install or remove the observer told about every transfer.
    pub fn set_observer(&mut self, observer: Option<Arc<dyn UsbObserver>>) {
        self.observer = observer;
    }

    /// The installed observer, if any.
    pub fn observer(&self) -> Option<Arc<dyn UsbObserver>> {
        self.observer.clone()
    }

    /// True when this device runs on a [`UsbTransport`] rather than USB.
    pub fn is_scripted(&self) -> bool {
        self.transport.is_some()
    }

    /// Return the USB product ID of this device.
    pub fn pid(&self) -> u16 {
        self.pid
    }

    fn transport(&self) -> Option<&dyn UsbTransport> {
        self.transport.as_deref()
    }

    fn iface(&self) -> Result<&Interface> {
        self.interface
            .as_ref()
            .ok_or_else(|| MiniproError::Protocol("USB device not open".into()))
    }
}

/// Poll USB until the programmer with the given PID disappears.
/// Returns `Ok(())` when disconnected or `Err` on timeout.
pub fn wait_for_disconnect(pid: u16, timeout_ms: u64) -> Result<()> {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < timeout_ms as u128 {
        let devices = nusb::list_devices().map_err(MiniproError::Usb)?;
        let found = devices
            .filter(|d| classify(d).is_some() && d.product_id() == pid)
            .count();
        if found == 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(MiniproError::Protocol(
        "Timed out waiting for programmer to disconnect".into(),
    ))
}

/// Poll USB until the programmer with the given PID reappears.
/// Returns `Ok(())` when reconnected or `Err` on timeout.
pub fn wait_for_reconnect(pid: u16, timeout_ms: u64) -> Result<()> {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < timeout_ms as u128 {
        let devices = nusb::list_devices().map_err(MiniproError::Usb)?;
        let found = devices
            .filter(|d| classify(d).is_some() && d.product_id() == pid)
            .count();
        if found > 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(MiniproError::Protocol(
        "Timed out waiting for programmer to reconnect".into(),
    ))
}

/// Open the first connected programmer.
///
/// Selects among TL866 (VID 0x04D8), TL866II+/T48/T56 (VID 0xA466 PID 0x0A53),
/// and T76 (VID 0xA466 PID 0x1A86).
pub fn open_programmer() -> Result<(UsbDevice, ProgrammerModel)> {
    let devices = nusb::list_devices().map_err(MiniproError::Usb)?;

    let mut found: Vec<(DeviceInfo, ProgrammerModel)> = devices
        .filter_map(|info| classify(&info).map(|model| (info, model)))
        .collect();

    match found.len() {
        0 => Err(MiniproError::NoProgrammerFound),
        1 => {
            let (info, model) = found.remove(0);
            let pid = info.product_id();
            let device = info.open().map_err(|e| {
                MiniproError::Protocol(format!(
                    "USB device found but cannot open it. \
                     This can happen after the computer wakes from sleep. \
                     Unplug the programmer, wait 20-30 seconds, plug it back in, and try again. \
                     If the problem persists, the WinUSB driver may need reinstallation \
                     with Zadig (https://zadig.akeo.ie/). (nusb error: {})",
                    e
                ))
            })?;

            // On macOS and Linux, the device may be left in USB configuration 0
            // (unconfigured) after a power-cycle. The C minipro (libusb)
            // detects this and calls SetConfiguration(1) before claiming the
            // interface. Without this, claim_interface fails with "interface
            // not found".
            //
            // This is not needed on Windows because WinUSB handles it, and
            // set_configuration is not supported per nusb docs.
            //
            // In nusb 0.1.14, set_configuration returns Result<(), Error>
            // directly (no MaybeFuture / .wait() — those were added in nusb
            // 0.2.x).
            #[cfg(not(target_os = "windows"))]
            {
                if device.active_configuration().is_err() {
                    device.set_configuration(1).map_err(|e| {
                        MiniproError::Protocol(format!(
                            "USB device is in configuration 0 (unconfigured) \
                             and cannot be set to configuration 1. \
                             This can happen after a power-cycle. \
                             Unplug the programmer, wait 20-30 seconds, \
                             plug it back in, and try again. (nusb error: {})",
                            e
                        ))
                    })?;
                }
            }

            let interface = device.claim_interface(0).map_err(|e| {
                MiniproError::Protocol(format!(
                    "USB device opened but cannot claim interface 0. \
                     This can happen after the computer wakes from sleep. \
                     Unplug the programmer, wait 20-30 seconds, plug it back in, and try again. \
                     If the problem persists, use Zadig to reinstall the WinUSB driver. (nusb error: {})",
                    e
                ))
            })?;
            Ok((
                UsbDevice {
                    interface: Some(interface),
                    transport: None,
                    observer: None,
                    pid,
                },
                model,
            ))
        }
        _ => Err(MiniproError::MultipleProgrammersFound),
    }
}

// ── Transfer primitives ──────────────────────────────────────────────────────

impl UsbDevice {
    /// Send a command packet on EP 0x01.
    ///
    /// Sends exactly `buf.len()` bytes — no padding. This matches the
    /// upstream C minipro behaviour, where different commands send
    /// different sizes (5, 8, 32, 48, 64 bytes). Padding short buffers
    /// to 64 bytes can cause the firmware to interpret the trailing
    /// zeros as a new command, desynchronising the protocol.
    pub fn msg_send(&self, buf: &[u8]) -> Result<()> {
        trace!(
            "msg_send: cmd=0x{:02x} len={} buf={:02x?}",
            buf.first().copied().unwrap_or(0),
            buf.len(),
            &buf[..buf.len().min(16)]
        );
        self.transfer_out(CMD_EP_OUT, buf)
    }

    /// Send an arbitrary-length packet to the command endpoint (EP 0x01).
    ///
    /// Unlike [`msg_send`], this does **not** pad or truncate the buffer.
    /// Used for T56/T76 FPGA bitstream upload where packets are larger than 64 B.
    pub fn msg_send_large(&self, buf: &[u8]) -> Result<()> {
        self.bulk_out_raw(CMD_EP_OUT, buf)
    }

    /// Receive a response packet (64 bytes by default; pass a larger size for
    /// commands that return more).
    pub fn msg_recv(&self, size: usize) -> Result<Vec<u8>> {
        self.msg_recv_timeout(size, USB_RECV_TIMEOUT)
    }

    /// Receive a response packet with a caller-specified timeout — for
    /// places where a wedged device should fail faster than the generous
    /// default (e.g. the TL866A bootloader erase, which either answers
    /// within seconds or never will).
    pub fn msg_recv_timeout(&self, size: usize, timeout: Duration) -> Result<Vec<u8>> {
        trace!("msg_recv: waiting for {size} bytes on EP 0x81");
        self.transfer_in(CMD_EP_IN, size, timeout)
    }

    /// Probe EP 0x81 for unexpected trailing bytes, returning whatever
    /// arrives within `timeout` (empty on timeout or error). Used to
    /// detect reply-size mismatches that would desync the next command's
    /// response without hanging on a quiet endpoint.
    pub fn msg_recv_probe(&self, size: usize, timeout: Duration) -> Vec<u8> {
        self.transfer_probe(CMD_EP_IN, size, timeout)
            .unwrap_or_default()
    }

    /// Write a payload to the chip.
    ///
    /// For payloads > 64 bytes the data is split across EP2/EP3 in the
    /// interleaved pattern expected by the TL866II+ firmware.
    pub fn write_payload(&self, data: &[u8]) -> Result<()> {
        self.write_payload_limit(data, 64)
    }

    /// Write a payload stream, splitting across endpoints when the data
    /// exceeds `limit` bytes. `limit == 0` forces single-endpoint writes
    /// (required by the T48, which never services EP3-OUT).
    pub fn write_payload_limit(&self, data: &[u8], limit: usize) -> Result<()> {
        // T76 uses a single endpoint for writes
        if self.pid == T76_PID {
            return self.bulk_out_raw(T76_DATA_EP_OUT, data);
        }

        // `limit == 0` means single-endpoint write (upstream `!limit` in
        // write_payload2 — used by the T48, which never services EP3-OUT).
        if limit == 0 || data.len() <= limit {
            return self.bulk_out_raw(DATA_EP2_OUT, data);
        }

        // Split into two halves for EP2 / EP3 (see usb_nix.c write_payload2).
        // Both transfers must be submitted concurrently — the firmware
        // expects data on both endpoints simultaneously.
        let (ep2_len, ep3_len) = split_lengths(data.len());
        let (ep2_data, ep3_data) = (&data[..ep2_len], &data[ep2_len..ep2_len + ep3_len]);
        if self.transport().is_some() {
            self.transfer_out(DATA_EP2_OUT, ep2_data)?;
            return self.transfer_out(DATA_EP3_OUT, ep3_data);
        }

        let iface = self.iface()?;
        let f2 = iface.bulk_out(DATA_EP2_OUT, ep2_data.to_vec());
        let f3 = iface.bulk_out(DATA_EP3_OUT, ep3_data.to_vec());
        let (c2, c3) = match block_on_with_timeout(futures::future::join(f2, f3), USB_SEND_TIMEOUT) {
            Ok(completions) => completions,
            Err(error) => {
                self.observe(DATA_EP2_OUT, TransferKind::Out, ep2_data, Some(&error));
                self.observe(DATA_EP3_OUT, TransferKind::Out, ep3_data, Some(&error));
                return Err(error);
            }
        };
        let r2 = c2.status.map_err(|e| MiniproError::Protocol(e.to_string()));
        let r3 = c3.status.map_err(|e| MiniproError::Protocol(e.to_string()));
        self.observe(DATA_EP2_OUT, TransferKind::Out, ep2_data, r2.as_ref().err());
        self.observe(DATA_EP3_OUT, TransferKind::Out, ep3_data, r3.as_ref().err());
        r2?;
        r3?;
        Ok(())
    }

    /// Discard any stale data queued on the T76 read endpoint.
    ///
    /// T76 streamed reads are firmware-pushed: `CMD_READ_CODE` starts a
    /// continuous `total_blocks`-chunk stream that the host pulls one
    /// block at a time. An op that stops mid-stream (blank_check hitting
    /// a non-blank byte, a failed verify, an aborted read) leaves one
    /// buffered chunk behind, and the next streamed read would consume
    /// it as block 0 — silently returning the whole image shifted by one
    /// block. Draining before a stream starts keeps block 0 aligned.
    /// Cheap no-op on other models or an already-empty pipe.
    pub fn drain_read_pipe(&self) {
        if self.pid != T76_PID {
            return;
        }
        for _ in 0..8 {
            // A timeout, an error, or an empty transfer means the pipe is empty.
            match self.transfer_probe(DATA_EP2_IN, 64 * 1024, Duration::from_millis(100)) {
                Some(data) if !data.is_empty() => {
                    trace!("drain_read_pipe: discarded {} stale bytes", data.len());
                }
                _ => break,
            }
        }
    }

    /// Read a payload from the chip.
    pub fn read_payload(&self, length: usize) -> Result<Vec<u8>> {
        self.read_payload_limit(length, 64)
    }

    /// Read `length` payload bytes, splitting across endpoints when the
    /// request exceeds `limit` bytes per transfer.
    pub fn read_payload_limit(&self, length: usize, limit: usize) -> Result<Vec<u8>> {
        trace!("read_payload_limit: length={length} limit={limit}");
        if self.transport().is_some() {
            return self.read_payload_scripted(length, limit);
        }
        // T76 uses EP 0x82 only for reads
        if self.pid == T76_PID {
            trace!("  -> T76 path: bulk_in(EP 0x82, {length})");
            return self.transfer_in(DATA_EP2_IN, length, USB_RECV_TIMEOUT);
        }

        // Small reads: single EP2 transfer
        if length < 64 {
            trace!("  -> small path: bulk_in(EP 0x82, 64)");
            let data = self.transfer_in(DATA_EP2_IN, 64, USB_RECV_TIMEOUT)?;
            return Ok(data[..length].to_vec());
        }

        if length == 64 || length <= limit || limit == 0 {
            trace!("  -> single-EP2 path: bulk_in(EP 0x82, {length})");
            return self.transfer_in(DATA_EP2_IN, length, USB_RECV_TIMEOUT);
        }

        // Large reads: interleaved EP2 + EP3, then de-interleave.
        // Both transfers must be submitted concurrently — the firmware
        // interleaves data across both endpoints and will block if only
        // one is being read.  Matches the C payload_transfer() which
        // submits both URBs then waits for both.
        let half = length / 2;
        trace!("  -> dual-EP path: concurrent bulk_in(EP 0x82, {half}) + bulk_in(EP 0x83, {half})");
        let iface = self.iface()?;
        let f2 = iface.bulk_in(DATA_EP2_IN, RequestBuffer::new(half));
        let f3 = iface.bulk_in(DATA_EP3_IN, RequestBuffer::new(half));
        let kind = TransferKind::In { requested: half };
        let (c2, c3) = match block_on_with_timeout(futures::future::join(f2, f3), USB_RECV_TIMEOUT) {
            Ok(completions) => completions,
            Err(error) => {
                self.observe(DATA_EP2_IN, kind, &[], Some(&error));
                self.observe(DATA_EP3_IN, kind, &[], Some(&error));
                return Err(error);
            }
        };
        trace!(
            "  <- EP 0x82 complete: {} bytes, status={:?}",
            c2.data.len(),
            c2.status
        );
        trace!(
            "  <- EP 0x83 complete: {} bytes, status={:?}",
            c3.data.len(),
            c3.status
        );
        let r2 = c2.status.map(|()| c2.data).map_err(|e| MiniproError::Protocol(e.to_string()));
        let r3 = c3.status.map(|()| c3.data).map_err(|e| MiniproError::Protocol(e.to_string()));
        self.observe_in(DATA_EP2_IN, half, &r2);
        self.observe_in(DATA_EP3_IN, half, &r3);
        let (ep2, ep3) = (r2?, r3?);

        // De-interleave 64-byte blocks: even blocks from EP2, odd from EP3
        Ok(deinterleave(&ep2, &ep3, length))
    }

    /// The endpoint routing of [`read_payload_limit`](Self::read_payload_limit)
    /// on a [`UsbTransport`], one transfer at a time.
    fn read_payload_scripted(&self, length: usize, limit: usize) -> Result<Vec<u8>> {
        if self.pid == T76_PID {
            return self.transfer_in(DATA_EP2_IN, length, USB_RECV_TIMEOUT);
        }
        if length < 64 {
            let mut data = self.transfer_in(DATA_EP2_IN, 64, USB_RECV_TIMEOUT)?;
            if data.len() < length {
                return Err(MiniproError::ResponseTooShort {
                    expected: length,
                    actual: data.len(),
                });
            }
            data.truncate(length);
            return Ok(data);
        }
        if length == 64 || length <= limit || limit == 0 {
            return self.transfer_in(DATA_EP2_IN, length, USB_RECV_TIMEOUT);
        }
        let half = length / 2;
        let ep2 = self.transfer_in(DATA_EP2_IN, half, USB_RECV_TIMEOUT)?;
        let ep3 = self.transfer_in(DATA_EP3_IN, half, USB_RECV_TIMEOUT)?;
        if ep2.len() < half || ep3.len() < half {
            return Err(MiniproError::ResponseTooShort {
                expected: length,
                actual: ep2.len() + ep3.len(),
            });
        }
        Ok(deinterleave(&ep2, &ep3, length))
    }

    fn bulk_out_raw(&self, ep: u8, data: &[u8]) -> Result<()> {
        trace!(
            "bulk_out_raw: ep=0x{:02x} len={} data={:02x?}",
            ep,
            data.len(),
            &data[..data.len().min(16)]
        );
        self.transfer_out(ep, data)
    }

    // BurnKit: every single transfer goes through one of the three
    // `transfer_*` helpers, which pick the transport or nusb and then tell
    // the observer. Only the concurrent EP2/EP3 paths above call `observe`
    // themselves.

    fn transfer_out(&self, ep: u8, data: &[u8]) -> Result<()> {
        let result = match self.transport() {
            Some(transport) => transport.bulk_out(ep, data),
            None => self.nusb_out(ep, data),
        };
        self.observe(ep, TransferKind::Out, data, result.as_ref().err());
        result
    }

    fn transfer_in(&self, ep: u8, len: usize, timeout: Duration) -> Result<Vec<u8>> {
        let result = match self.transport() {
            Some(transport) => transport.bulk_in(ep, len, timeout),
            None => self.nusb_in(ep, len, timeout),
        };
        self.observe_in(ep, len, &result);
        result
    }

    fn transfer_probe(&self, ep: u8, len: usize, timeout: Duration) -> Option<Vec<u8>> {
        let data = match self.transport() {
            Some(transport) => transport.bulk_in_probe(ep, len, timeout),
            None => self.nusb_in(ep, len, timeout).ok(),
        };
        let kind = TransferKind::Probe { requested: len };
        self.observe(ep, kind, data.as_deref().unwrap_or_default(), None);
        data
    }

    fn nusb_out(&self, ep: u8, data: &[u8]) -> Result<()> {
        let c = block_on_with_timeout(self.iface()?.bulk_out(ep, data.to_vec()), USB_SEND_TIMEOUT)?;
        c.status
            .map_err(|e| MiniproError::Protocol(e.to_string()))?;
        Ok(())
    }

    fn nusb_in(&self, ep: u8, len: usize, timeout: Duration) -> Result<Vec<u8>> {
        let c = block_on_with_timeout(self.iface()?.bulk_in(ep, RequestBuffer::new(len)), timeout)?;
        trace!(
            "  <- EP 0x{:02x} complete: {} bytes, status={:?}",
            ep,
            c.data.len(),
            c.status
        );
        c.status
            .map_err(|e| MiniproError::Protocol(e.to_string()))?;
        Ok(c.data)
    }

    fn observe_in(&self, ep: u8, requested: usize, result: &Result<Vec<u8>>) {
        let (data, error) = match result {
            Ok(data) => (data.as_slice(), None),
            Err(error) => (&[][..], Some(error)),
        };
        self.observe(ep, TransferKind::In { requested }, data, error);
    }

    #[inline]
    fn observe(&self, endpoint: u8, kind: TransferKind, data: &[u8], error: Option<&MiniproError>) {
        if let Some(observer) = &self.observer {
            observer.transfer(&Transfer { endpoint, kind, data, error });
        }
    }
}

// ── Payload split/deinterleave helpers ───────────────────────────────────────

/// Compute (ep2_len, ep3_len) for a split payload write (mirrors usb_nix.c).
fn split_lengths(total: usize) -> (usize, usize) {
    let j = total % 128;
    if j != 0 {
        let k = (total - j) / 2;
        if j > 64 {
            (k + 64, j + k - 64)
        } else {
            (k, j + k)
        }
    } else {
        let half = total / 2;
        (half, half)
    }
}

/// Re-interleave data from EP2 and EP3 into contiguous buffer.
/// Even-numbered 64-byte blocks come from `ep2`, odd from `ep3`.
fn deinterleave(ep2: &[u8], ep3: &[u8], total: usize) -> Vec<u8> {
    let blocks = total / 64;
    let mut out = vec![0u8; total];
    let mut ep2_off = 0usize;
    let mut ep3_off = 0usize;

    for i in 0..blocks {
        let dst = i * 64;
        if i % 2 == 0 {
            out[dst..dst + 64].copy_from_slice(&ep2[ep2_off..ep2_off + 64]);
            ep2_off += 64;
        } else {
            out[dst..dst + 64].copy_from_slice(&ep3[ep3_off..ep3_off + 64]);
            ep3_off += 64;
        }
    }
    out
}

#[cfg(test)]
mod burnkit_timer_tests {
    use super::*;

    #[test]
    fn canceled_timers_finish_promptly() {
        let start = std::time::Instant::now();
        for _ in 0..200 {
            drop(timer_future(Duration::from_secs(360)));
        }
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn timer_still_expires() {
        assert!(pollster::block_on(timer_future(Duration::from_millis(1))).is_ok());
    }
}
