//! Replays a trace as a scripted programmer (tests only).
//!
//! [`Replay`] builds a [`ScriptedTransport`] that answers every read from
//! the trace, in trace order, and checks each outgoing transfer against the
//! recorded one before it answers the next read. The first difference stops
//! the replay: the read that follows it fails, and [`Replay::finish`]
//! reports the transfer's index among outgoing transfers and both forms.
//!
//! Recorded payload reads carry only a length, CRC-32, and prefix, so the
//! bytes they return come from a [`PayloadSource`]. Recorded payload
//! writes are compared by endpoint, length, and CRC-32.

use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Mutex, MutexGuard},
};

use minipro_core::scripted_usb::{Packet, ReadRequest, ScriptedTransport};

use super::{
    format::{Direction, Trace, TransferRecord},
    hex::{Crc32, encode},
};

/// Where payload reads get their bytes.
pub enum PayloadSource {
    /// The recorded prefix, then this byte to the recorded length. Enough
    /// for jobs whose commands do not depend on the data read (Read,
    /// Read ID); a verify against such data fails early and diverges.
    Fill(u8),
    /// A companion payload stream: every payload read's bytes concatenated
    /// in trace order. For a T48 read this is exactly the chip image the
    /// job produced. Each slice must match the recorded CRC-32.
    Stream(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    /// Outgoing transfer `index` differs from the recorded one.
    Divergence {
        index: usize,
        expected: String,
        actual: String,
    },
    /// The job asked for a read the trace does not have next.
    UnexpectedRead { expected: String, actual: String },
    /// The companion stream does not match the trace.
    Payload(String),
    /// The job stopped before sending every recorded transfer.
    Incomplete { index: usize, expected: String },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Divergence {
                index,
                expected,
                actual,
            } => write!(
                f,
                "outgoing transfer {index} differs: expected {expected}, sent {actual}"
            ),
            Self::UnexpectedRead { expected, actual } => {
                write!(f, "unexpected read: expected {expected}, got {actual}")
            }
            Self::Payload(message) => write!(f, "payload stream: {message}"),
            Self::Incomplete { index, expected } => {
                write!(
                    f,
                    "the job ended before outgoing transfer {index}: {expected}"
                )
            }
        }
    }
}

struct State {
    outgoing: Vec<TransferRecord>,
    reads: VecDeque<TransferRecord>,
    payload: PayloadSource,
    offset: usize,
    checked: usize,
    error: Option<ReplayError>,
}

impl State {
    /// Compare every packet sent since the last check.
    fn check_sent(&mut self, sent: &[Packet]) -> Result<(), ReplayError> {
        for (index, packet) in sent.iter().enumerate().skip(self.checked) {
            let expected = self.outgoing.get(index);
            if !expected.is_some_and(|record| matches(record, packet)) {
                return Err(ReplayError::Divergence {
                    index,
                    expected: expected.map_or("no further transfer".into(), |r| r.describe()),
                    actual: describe_sent(packet, expected),
                });
            }
            self.checked = index + 1;
        }
        Ok(())
    }

    /// The reply to `request`; `None` replays a recorded failed read.
    fn answer(
        &mut self,
        request: &ReadRequest,
        sent: &[Packet],
    ) -> Result<Option<Vec<u8>>, ReplayError> {
        self.check_sent(sent)?;
        let actual = format!("EP {:#04x} read of {} bytes", request.endpoint, request.len);
        let record = match self.reads.pop_front() {
            Some(record)
                if record.ep.0 == request.endpoint && record.requested == Some(request.len) =>
            {
                record
            }
            other => {
                return Err(ReplayError::UnexpectedRead {
                    expected: other.map_or("no further read".into(), |r| {
                        format!("EP {:#04x} read of {:?} bytes", r.ep.0, r.requested)
                    }),
                    actual,
                });
            }
        };
        if record.error.is_some() {
            return Ok(None);
        }
        if let Some(data) = record.data {
            return Ok(Some(data.0));
        }
        let prefix = record.prefix.map(|p| p.0).unwrap_or_default();
        match &self.payload {
            PayloadSource::Fill(byte) => {
                let mut data = prefix;
                data.resize(record.len, *byte);
                Ok(Some(data))
            }
            PayloadSource::Stream(stream) => {
                let end = self.offset + record.len;
                let data = stream.get(self.offset..end).ok_or_else(|| {
                    ReplayError::Payload(format!("ends before byte {end} (seq {})", record.seq))
                })?;
                if Some(Crc32::of(data)) != record.crc32 {
                    return Err(ReplayError::Payload(format!(
                        "bytes {}..{end} do not match the CRC-32 of seq {}",
                        self.offset, record.seq
                    )));
                }
                self.offset = end;
                Ok(Some(data.to_vec()))
            }
        }
    }
}

fn matches(record: &TransferRecord, packet: &Packet) -> bool {
    record.ep.0 == packet.endpoint
        && record.len == packet.data.len()
        && match &record.data {
            Some(data) => data.0 == packet.data,
            None => record.crc32 == Some(Crc32::of(&packet.data)),
        }
}

/// The sent packet in the same form as the record it is compared with.
fn describe_sent(packet: &Packet, expected: Option<&TransferRecord>) -> String {
    let ep = packet.endpoint;
    if expected.is_none_or(|record| record.data.is_some()) {
        return format!("EP {ep:#04x} {}", encode(&packet.data));
    }
    format!(
        "EP {ep:#04x} {} bytes, CRC-32 {:08X}, prefix {}",
        packet.data.len(),
        Crc32::of(&packet.data).0,
        encode(&packet.data[..packet.data.len().min(16)])
    )
}

/// A scripted programmer that plays back one trace.
pub struct Replay {
    transport: ScriptedTransport,
    state: Arc<Mutex<State>>,
}

impl Replay {
    pub fn new(trace: &Trace, payload: PayloadSource) -> Self {
        let transport = ScriptedTransport::new();
        let mut reads = VecDeque::new();
        let mut outgoing = Vec::new();
        for record in &trace.transfers {
            match (record.dir, record.probe) {
                (Direction::Out, _) => outgoing.push(record.clone()),
                // Probes have their own queue; a silent probe replays as an
                // empty one, which every caller treats the same way.
                (Direction::In, true) => {
                    let data = record
                        .data
                        .as_ref()
                        .map(|d| d.0.clone())
                        .unwrap_or_default();
                    transport.queue_probe(record.ep.0, data);
                }
                (Direction::In, false) => reads.push_back(record.clone()),
            }
        }
        let state = Arc::new(Mutex::new(State {
            outgoing,
            reads,
            payload,
            offset: 0,
            checked: 0,
            error: None,
        }));
        let responder_state = Arc::clone(&state);
        transport.respond_with(move |request, sent| {
            let mut state = lock(&responder_state);
            if state.error.is_some() {
                return None;
            }
            // An unanswered read fails in the code under test.
            state.answer(request, sent).unwrap_or_else(|error| {
                state.error = Some(error);
                None
            })
        });
        Self { transport, state }
    }

    /// The transport to open a [`MiniproHandle`](minipro_core::MiniproHandle) on.
    pub fn transport(&self) -> &ScriptedTransport {
        &self.transport
    }

    /// Check the transfers sent after the last read and that none are
    /// missing, then report the first problem, if any.
    pub fn finish(&self) -> Result<(), ReplayError> {
        let mut state = lock(&self.state);
        if let Some(error) = state.error.clone() {
            return Err(error);
        }
        let sent = self.transport.sent();
        state.check_sent(&sent)?;
        if let Some(record) = state.outgoing.get(sent.len()) {
            return Err(ReplayError::Incomplete {
                index: sent.len(),
                expected: record.describe(),
            });
        }
        Ok(())
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|error| error.into_inner())
}
