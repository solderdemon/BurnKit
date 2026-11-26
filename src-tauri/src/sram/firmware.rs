use std::time::Duration;

use minipro_core::{
    MiniproHandle,
    error::{MiniproError, Result},
};

const TEST_RAM: u8 = 0x0f;
const STATUS_PASSED: u8 = 0x10;
const STATUS_FAILED: u8 = 0x20;
const CELL_FAILURE: u8 = 4;

pub(super) fn test_memory_cells(handle: &MiniproHandle) -> Result<Option<u32>> {
    let size = handle.device()?.code_memory_size;
    // MiniPro's T48 SRAM request has four mode bytes at offsets 8–11.
    // Enable only Unit. The active transaction supplies the memory size.
    let mut request = [0; 18];
    request[..4].copy_from_slice(&[TEST_RAM, 1, 4, 0]);
    request[11] = 1;
    handle.usb.msg_send(&request)?;
    let response = handle.usb.msg_recv_timeout(64, Duration::from_secs(45))?;
    parse_cell_result(&response, size)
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
    use super::*;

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
