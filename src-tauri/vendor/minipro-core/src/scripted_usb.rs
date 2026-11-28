//! Scripted USB transport for tests (BurnKit).
//!
//! [`ScriptedTransport`] implements [`UsbTransport`]: it records every
//! outgoing transfer per endpoint and answers reads from per-endpoint
//! queues, then from an optional responder closure. A read that nothing
//! answers fails at once with an error instead of waiting for a timeout.
//!
//! The transport is a cheap clone over shared state, so a test keeps one
//! clone for assertions and hands another to
//! [`MiniproHandle::open_with_transport`](crate::MiniproHandle::open_with_transport).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::{
    error::{MiniproError, Result},
    usb::UsbTransport,
};

/// Command endpoint OUT (64-byte command packets).
pub const EP_CMD_OUT: u8 = 0x01;
/// Command endpoint IN (responses).
pub const EP_CMD_IN: u8 = 0x81;
/// Payload OUT, even 64-byte blocks (or the whole payload).
pub const EP_DATA2_OUT: u8 = 0x02;
/// Payload OUT, odd 64-byte blocks.
pub const EP_DATA3_OUT: u8 = 0x03;
/// Payload IN, even 64-byte blocks (or the whole payload; T76 reads).
pub const EP_DATA2_IN: u8 = 0x82;
/// Payload IN, odd 64-byte blocks.
pub const EP_DATA3_IN: u8 = 0x83;
/// T76 payload OUT.
pub const EP_T76_DATA_OUT: u8 = 0x05;

/// One recorded outgoing transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Endpoint address the transfer was sent on.
    pub endpoint: u8,
    /// Bytes sent.
    pub data: Vec<u8>,
}

/// One read the code under test asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadRequest {
    /// Endpoint address read from.
    pub endpoint: u8,
    /// Maximum number of bytes requested.
    pub len: usize,
    /// True for a poll that tolerates silence (trailing-byte probe, T76
    /// pipe drain). Probes are answered only from the probe queue.
    pub probe: bool,
}

/// Answers a read the queues do not cover. Receives the request and every
/// packet sent so far; `None` leaves the read unanswered, which fails it.
pub type Responder = Box<dyn FnMut(&ReadRequest, &[Packet]) -> Option<Vec<u8>> + Send>;

#[derive(Default)]
struct State {
    sent: Vec<Packet>,
    reads: Vec<ReadRequest>,
    responses: HashMap<u8, VecDeque<Vec<u8>>>,
    probe_responses: HashMap<u8, VecDeque<Vec<u8>>>,
    responder: Option<Responder>,
    failures: Vec<String>,
}

/// A fake programmer that records transfers and replays scripted replies.
#[derive(Clone, Default)]
pub struct ScriptedTransport {
    state: Arc<Mutex<State>>,
}

impl ScriptedTransport {
    /// Create a transport with empty queues and no responder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Box a clone of this transport for a [`UsbDevice`](crate::usb::UsbDevice)
    /// or [`MiniproHandle`](crate::MiniproHandle).
    pub fn boxed(&self) -> Box<dyn UsbTransport> {
        Box::new(self.clone())
    }

    /// Queue the reply to the next unanswered read on `endpoint`.
    pub fn queue(&self, endpoint: u8, data: impl Into<Vec<u8>>) -> &Self {
        self.lock()
            .responses
            .entry(endpoint)
            .or_default()
            .push_back(data.into());
        self
    }

    /// Queue data that the next probe of `endpoint` finds pending.
    pub fn queue_probe(&self, endpoint: u8, data: impl Into<Vec<u8>>) -> &Self {
        self.lock()
            .probe_responses
            .entry(endpoint)
            .or_default()
            .push_back(data.into());
        self
    }

    /// Answer reads the queues do not cover with `responder`.
    pub fn respond_with(
        &self,
        responder: impl FnMut(&ReadRequest, &[Packet]) -> Option<Vec<u8>> + Send + 'static,
    ) -> &Self {
        self.lock().responder = Some(Box::new(responder));
        self
    }

    /// Every outgoing transfer, in the order it was sent.
    pub fn sent(&self) -> Vec<Packet> {
        self.lock().sent.clone()
    }

    /// The payloads sent on `endpoint`, in order.
    pub fn sent_on(&self, endpoint: u8) -> Vec<Vec<u8>> {
        self.lock()
            .sent
            .iter()
            .filter(|p| p.endpoint == endpoint)
            .map(|p| p.data.clone())
            .collect()
    }

    /// Every read requested, in order, including probes.
    pub fn reads(&self) -> Vec<ReadRequest> {
        self.lock().reads.clone()
    }

    /// Descriptions of reads that nothing answered or that were answered
    /// with more bytes than requested.
    pub fn failures(&self) -> Vec<String> {
        self.lock().failures.clone()
    }

    /// Number of queued replies (normal and probe) not yet consumed.
    pub fn pending(&self) -> usize {
        let state = self.lock();
        state
            .responses
            .values()
            .chain(state.probe_responses.values())
            .map(VecDeque::len)
            .sum()
    }

    /// Forget recorded transfers, reads, and failures; keep queues and the
    /// responder.
    pub fn clear_log(&self) {
        let mut state = self.lock();
        state.sent.clear();
        state.reads.clear();
        state.failures.clear();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn answer(&self, request: ReadRequest) -> Result<Option<Vec<u8>>> {
        let mut guard = self.lock();
        let state = &mut *guard;
        state.reads.push(request);
        let queues = if request.probe {
            &mut state.probe_responses
        } else {
            &mut state.responses
        };
        let mut reply = queues
            .get_mut(&request.endpoint)
            .and_then(VecDeque::pop_front);
        if reply.is_none() && !request.probe {
            if let Some(responder) = state.responder.as_mut() {
                reply = responder(&request, &state.sent);
            }
        }
        match reply {
            Some(data) if data.len() > request.len => {
                let message = format!(
                    "scripted transport: reply of {} bytes overflows a {}-byte read on EP {:#04x}",
                    data.len(),
                    request.len,
                    request.endpoint
                );
                state.failures.push(message.clone());
                Err(MiniproError::Protocol(message))
            }
            Some(data) => Ok(Some(data)),
            None if request.probe => Ok(None),
            None => {
                let message = format!(
                    "scripted transport: unexpected {}-byte read on EP {:#04x} with no scripted reply \
                     (after {} sent packets)",
                    request.len,
                    request.endpoint,
                    state.sent.len()
                );
                state.failures.push(message.clone());
                Err(MiniproError::Protocol(message))
            }
        }
    }
}

impl UsbTransport for ScriptedTransport {
    fn bulk_out(&self, endpoint: u8, data: &[u8]) -> Result<()> {
        self.lock().sent.push(Packet {
            endpoint,
            data: data.to_vec(),
        });
        Ok(())
    }

    fn bulk_in(&self, endpoint: u8, len: usize, _timeout: Duration) -> Result<Vec<u8>> {
        let request = ReadRequest {
            endpoint,
            len,
            probe: false,
        };
        self.answer(request)?
            .ok_or_else(|| MiniproError::Protocol("scripted transport: no reply".into()))
    }

    fn bulk_in_probe(&self, endpoint: u8, len: usize, _timeout: Duration) -> Option<Vec<u8>> {
        let request = ReadRequest {
            endpoint,
            len,
            probe: true,
        };
        self.answer(request).ok().flatten()
    }
}

#[cfg(test)]
mod tests;
