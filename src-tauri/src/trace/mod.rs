//! USB command traces of chip jobs and SRAM tests.
//!
//! Every job opens the programmer with a [`JobTrace`] observing the USB
//! layer, so the trace holds exactly what BurnKit sent and what the
//! programmer answered, from the system-info query on. The most recent
//! finished job's trace (success, failure, or panic) stays in [`JobTraces`]
//! until the next job finishes, and [`save::save_job_trace`] writes it to a file
//! for a bug report. In tests, `replay` plays a parsed trace back as a
//! scripted programmer.
//!
//! # Format, version 1
//!
//! UTF-8 JSON Lines: one JSON object per line, each with a `type` field.
//! The first line is the header; every following line is one transfer in
//! the order it finished. Field names are camelCase.
//!
//! ```text
//! {"type":"header","format":"burnkit-usb-trace","version":1,"burnkitVersion":"0.1.0","jobId":"1","jobKind":"chip","operation":"read","chip":"SST39SF040","programmer":{"model":"T48","firmware":"00.1.39","usbPid":"0x0a53"},"startedUnixMs":1795866010069,"durationUs":409522,"transfers":264,"droppedTransfers":0,"truncated":false,"outcome":{"kind":"readComplete","buffer":{...}}}
//! {"type":"transfer","seq":0,"tUs":4032,"dir":"out","ep":"0x01","len":5,"data":"0000000000"}
//! {"type":"transfer","seq":1,"tUs":4095,"dir":"in","ep":"0x81","requested":80,"len":64,"data":"0000000027010700...0000","redacted":true}
//! {"type":"transfer","seq":7,"tUs":4169,"dir":"out","ep":"0x01","len":8,"data":"0d00001000000000"}
//! {"type":"transfer","seq":8,"tUs":4182,"dir":"in","ep":"0x82","requested":4096,"len":4096,"crc32":"D465F907","prefix":"000102030405060708090a0b0c0d0e0f"}
//! ```
//!
//! (The `...` elisions are for this example only; a trace has no elisions.)
//!
//! Header fields:
//!
//! - `format` is always `"burnkit-usb-trace"`; `version` is this format's
//!   version and changes only on incompatible changes.
//! - `jobId` is the chip job ID the interface showed, or `sram-N` for SRAM
//!   tests; `jobKind` is `chip`, `sramTest`, or `selfTest` (the
//!   programmer self-test, whose `chip` is empty); `operation` is the job
//!   operation (`read`, `program`, ...) or `sramTest(dataBus,...)`.
//! - `programmer` holds the model, firmware version, and USB PID reported
//!   by the system-info query, or is null when the programmer did not
//!   open. The serial number and device code are never written.
//! - `startedUnixMs` is the wall-clock start; every record's `tUs` and the
//!   header's `durationUs` are microseconds since that start.
//! - `transfers` counts the lines that follow. When a job exceeds the
//!   record limit (100,000 transfers), later transfers are counted in
//!   `droppedTransfers` and not written, and `truncated` is true.
//! - `outcome` is the job result exactly as the interface received it, or
//!   `{"kind":"interrupted"}` when the job stopped unexpectedly.
//!
//! Transfer fields:
//!
//! - `seq` numbers every observed transfer from 0, `dir` is `out` or `in`,
//!   and `ep` is the endpoint address. Reads carry `requested` (the
//!   requested length) and `probe: true` when they were polls that tolerate
//!   silence; a silent probe has `len` 0. A failed transfer, timeouts
//!   included, carries `error` with the library's message.
//! - Command-endpoint transfers (`0x01`, `0x81`) up to 4096 bytes are
//!   written in full as lowercase hex in `data`.
//! - Payload transfers (every other endpoint) and longer command transfers
//!   carry chip contents, so they are written as `len`, `crc32` (IEEE
//!   CRC-32 as eight uppercase hex digits, the form BurnKit shows for
//!   buffers), and `prefix` (at most the first 16 bytes). Whole chip images
//!   never appear in a trace.
//! - In the reply to a system-info command, the bytes holding the device
//!   code and serial number are zeroed and the record has `redacted: true`.
//!   The model, firmware, and status bytes stay.
//!
//! # Replay
//!
//! A replay answers reads from the recorded replies and fails at the first
//! outgoing transfer that differs from the recorded one (by bytes, or by
//! length and CRC-32 for payloads). Payload reads get their bytes either
//! from a deterministic fill (the recorded prefix, then a fill byte) or
//! from an optional companion stream: all payload-read bytes concatenated
//! in trace order, which for a T48 read is the dumped chip image itself.
//! A replay cannot reproduce a failed outgoing transfer.

mod format;
mod hex;
mod recorder;
mod redact;
#[cfg(test)]
mod replay;
pub mod save;
mod store;
#[cfg(test)]
mod tests;

pub use format::TraceHeader;
pub use store::{JobTrace, JobTraces};
