use std::time::Duration;

use minipro_core::{
    MiniproHandle,
    error::{MiniproError, Result},
};

const TEST_RAM: u8 = 0x0f;
const STATUS_PASSED: u8 = 0x10;
const STATUS_FAILED: u8 = 0x20;
const CELL_FAILURE: u8 = 4;
/// Silence on the command endpoint for this long means no reply is queued.
const QUIET: Duration = Duration::from_millis(250);
const MAX_STALE_REPLIES: usize = 8;

pub(super) fn test_memory_cells(handle: &MiniproHandle) -> Result<Option<u32>> {
    let size = handle.device()?.code_memory_size;
    // MiniPro's T48 SRAM request has four mode bytes at offsets 8–11.
    // Enable only Unit. The active transaction supplies the memory size.
    let mut request = [0; 18];
    request[..4].copy_from_slice(&[TEST_RAM, 1, 4, 0]);
    request[11] = 1;
    handle.usb.msg_send(&request)?;
    let response = handle.usb.msg_recv_timeout(64, Duration::from_secs(45))?;
    // Upstream reads one reply and ends the session. The firmware can queue
    // more, which the next status request would read as a write error.
    discard_stale_replies(handle);
    parse_cell_result(&response, size)
}

/// Discards replies queued on the command endpoint so the next command
/// reads its own reply. Returns how many were discarded.
pub(super) fn discard_stale_replies(handle: &MiniproHandle) -> usize {
    (0..MAX_STALE_REPLIES)
        .take_while(|_| !handle.usb.msg_recv_probe(64, QUIET).is_empty())
        .count()
}

fn parse_cell_result(response: &[u8], size: u32) -> Result<Option<u32>> {
    let [status, reason, _, _, _, _, _, _, a0, a1, a2, a3, ..] = *response else {
        return Err(MiniproError::ResponseTooShort {
            expected: 12,
            actual: response.len(),
        });
    };
    match (status, reason) {
        (STATUS_PASSED, 0) => Ok(None),
        (STATUS_FAILED, CELL_FAILURE) => {
            let address = u32::from_le_bytes([a0, a1, a2, a3]);
            if address >= size {
                return Err(MiniproError::Protocol(format!(
                    "T48 reported an out-of-range SRAM cell address {address:#x}."
                )));
            }
            Ok(Some(address))
        }
        _ => Err(MiniproError::Protocol(format!(
            "Unexpected T48 SRAM result (status {status:#04x}, reason {reason:#04x})."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use minipro_core::{
        scripted_usb::{EP_CMD_IN, ScriptedTransport},
        usb::TL866II_PID,
    };

    use super::*;

    #[test]
    fn stale_replies_are_discarded_until_the_endpoint_is_quiet() {
        let transport = ScriptedTransport::new();
        let mut info = vec![0; 64];
        info[4..7].copy_from_slice(&[39, 1, 7]);
        transport.queue(EP_CMD_IN, info);
        let handle = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).unwrap();
        let mut passed = vec![0; 64];
        passed[0] = STATUS_PASSED;
        transport.queue_probe(EP_CMD_IN, passed.clone());
        transport.queue_probe(EP_CMD_IN, passed);
        assert_eq!(discard_stale_replies(&handle), 2);
        assert_eq!(discard_stale_replies(&handle), 0);
    }

    #[test]
    fn only_known_cell_results_are_accepted() {
        let size = 0x80000;
        let mut reply = [0; 32];
        reply[0] = STATUS_PASSED;
        assert_eq!(parse_cell_result(&reply, size).unwrap(), None);

        reply[..2].copy_from_slice(&[STATUS_FAILED, CELL_FAILURE]);
        reply[8..12].copy_from_slice(&(size - 1).to_le_bytes());
        assert_eq!(parse_cell_result(&reply, size).unwrap(), Some(size - 1));

        assert!(parse_cell_result(&reply[..8], size).is_err());
        reply[8..12].copy_from_slice(&size.to_le_bytes());
        assert!(parse_cell_result(&reply, size).is_err());
        reply[..2].copy_from_slice(&[0, 0]);
        assert!(parse_cell_result(&reply, size).is_err());
        reply[..2].copy_from_slice(&[STATUS_FAILED, 1]);
        assert!(parse_cell_result(&reply, size).is_err());
    }
}
