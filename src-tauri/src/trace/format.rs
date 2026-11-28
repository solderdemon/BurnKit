//! Trace data types and their JSON Lines form. See the [module
//! documentation](super) for the format itself.

use std::io::{self, Write};

use serde::{Deserialize, Serialize};

use super::hex::{Crc32, Endpoint, Hex};

/// Value of the header's `format` field.
pub const FORMAT_NAME: &str = "burnkit-usb-trace";
/// Value of the header's `version` field; bump it on incompatible changes.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobKind {
    Chip,
    SramTest,
    SelfTest,
}

/// What the job was, as known when it started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceJob {
    pub job_id: String,
    pub kind: JobKind,
    pub operation: String,
    pub chip: String,
}

/// The programmer as the system-info query reported it. It deliberately
/// has no serial number or device code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgrammerSummary {
    pub model: String,
    pub firmware: String,
    pub usb_pid: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceHeader {
    pub format: String,
    pub version: u32,
    pub burnkit_version: String,
    pub job_id: String,
    pub job_kind: JobKind,
    pub operation: String,
    pub chip: String,
    /// Absent when the programmer could not be opened.
    pub programmer: Option<ProgrammerSummary>,
    pub started_unix_ms: u64,
    pub duration_us: u64,
    /// Number of transfer lines that follow the header.
    pub transfers: u64,
    /// Transfers seen after the record limit was reached and not written.
    pub dropped_transfers: u64,
    pub truncated: bool,
    /// The job's result as BurnKit reported it to the interface.
    pub outcome: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Out,
    In,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// One bulk transfer. Exactly one of `data` (the full bytes) or
/// `crc32` with `prefix` (a digest of payload bytes) is present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord {
    pub seq: u64,
    pub t_us: u64,
    pub dir: Direction,
    pub ep: Endpoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested: Option<usize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub probe: bool,
    pub len: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crc32: Option<Crc32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<Hex>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub redacted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl TransferRecord {
    /// A short human-readable form used in replay reports.
    #[cfg(test)]
    pub fn describe(&self) -> String {
        let ep = self.ep.0;
        match (&self.data, self.crc32, &self.prefix) {
            (Some(data), ..) => format!("EP {ep:#04x} {}", super::hex::encode(&data.0)),
            (None, Some(crc), prefix) => format!(
                "EP {ep:#04x} {} bytes, CRC-32 {:08X}, prefix {}",
                self.len,
                crc.0,
                prefix
                    .as_ref()
                    .map(|p| super::hex::encode(&p.0))
                    .unwrap_or_default()
            ),
            _ => format!("EP {ep:#04x} {} bytes", self.len),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    pub header: TraceHeader,
    pub transfers: Vec<TransferRecord>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LineRef<'a> {
    Header(&'a TraceHeader),
    Transfer(&'a TransferRecord),
}

#[cfg(test)]
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Line {
    Header(TraceHeader),
    Transfer(TransferRecord),
}

impl Trace {
    /// Write the header line, then one line per transfer.
    pub fn write_jsonl(&self, mut out: impl Write) -> io::Result<()> {
        serde_json::to_writer(&mut out, &LineRef::Header(&self.header))?;
        out.write_all(b"\n")?;
        for transfer in &self.transfers {
            serde_json::to_writer(&mut out, &LineRef::Transfer(transfer))?;
            out.write_all(b"\n")?;
        }
        out.flush()
    }

    #[cfg(test)]
    pub fn to_jsonl(&self) -> String {
        let mut out = Vec::new();
        self.write_jsonl(&mut out).expect("writing to memory");
        String::from_utf8(out).expect("JSON is UTF-8")
    }

    /// Parse a saved trace, checking the format name, version, and count.
    #[cfg(test)]
    pub fn from_jsonl(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().filter(|line| !line.trim().is_empty());
        let header = match lines.next().map(serde_json::from_str::<Line>) {
            Some(Ok(Line::Header(header))) => header,
            Some(Err(error)) => return Err(format!("line 1: {error}")),
            _ => return Err("a trace must start with a header line".into()),
        };
        if header.format != FORMAT_NAME || header.version != FORMAT_VERSION {
            return Err(format!(
                "unsupported trace format {} version {}",
                header.format, header.version
            ));
        }
        let transfers = lines
            .enumerate()
            .map(|(index, line)| match serde_json::from_str::<Line>(line) {
                Ok(Line::Transfer(record)) => Ok(record),
                Ok(Line::Header(_)) => Err(format!("line {}: a second header", index + 2)),
                Err(error) => Err(format!("line {}: {error}", index + 2)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if transfers.len() as u64 != header.transfers {
            return Err(format!(
                "the header lists {} transfers but the trace has {}",
                header.transfers,
                transfers.len()
            ));
        }
        Ok(Self { header, transfers })
    }
}
