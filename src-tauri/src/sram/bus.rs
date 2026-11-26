use minipro_core::{
    MiniproHandle,
    error::{MiniproError, Result},
    protocol::DataSet,
};

use super::Mismatch;

pub(super) fn test_data_bus(handle: &MiniproHandle) -> Result<Option<Mismatch>> {
    for bit in 0..8 {
        let high = 1 << bit;
        for expected in [high, !high] {
            write_byte(handle, 0, expected)?;
            if let Some(mismatch) = check_byte(handle, 0, expected)? {
                return Ok(Some(mismatch));
            }
        }
    }
    Ok(None)
}

pub(super) fn test_address_bus(handle: &MiniproHandle) -> Result<Option<Mismatch>> {
    let last = handle.device()?.code_memory_size - 1;
    let offsets = std::iter::once(0).chain((0..last.ilog2() + 1).map(|bit| 1 << bit));
    // One-hot and one-cold addresses exercise both polarities. Distinct values
    // expose aliasing when two of these addresses map to the same cell.
    let probes: Vec<_> = offsets
        .flat_map(|offset| [offset, last ^ offset])
        .enumerate()
        .map(|(index, address)| (address, 0x55 ^ index as u8))
        .collect();
    for &(address, value) in &probes {
        write_byte(handle, address, value)?;
    }
    for (address, expected) in probes {
        if let Some(mismatch) = check_byte(handle, address, expected)? {
            return Ok(Some(mismatch));
        }
    }
    Ok(None)
}

fn write_byte(handle: &MiniproHandle, address: u32, value: u8) -> Result<()> {
    let chip = handle.device()?;
    let block = DataSet {
        data: vec![value],
        address,
        block_count: 0,
        page_type: 0,
        init: true,
        total_blocks: 1,
    };
    handle.protocol.write_block(&handle.usb, chip, &block)?;
    let (status, overcurrent) = handle.protocol.get_ovc_status(&handle.usb, chip)?;
    if overcurrent != 0 {
        return Err(MiniproError::Overcurrent {
            address: status.address,
        });
    }
    if status.error != 0 {
        return Err(MiniproError::WriteFailed {
            address: status.address,
            code: status.error,
        });
    }
    Ok(())
}

fn check_byte(handle: &MiniproHandle, address: u32, expected: u8) -> Result<Option<Mismatch>> {
    let chip = handle.device()?;
    // Use a full USB packet to avoid short reads, keeping the block inside SRAM.
    let start = address.min(chip.code_memory_size - 64);
    let mut block = DataSet {
        data: vec![0; 64],
        address: start,
        block_count: 1,
        page_type: 0,
        init: true,
        total_blocks: 1,
    };
    handle.protocol.read_block(&handle.usb, chip, &mut block)?;
    let index = (address - start) as usize;
    let actual = *block
        .data
        .get(index)
        .ok_or(MiniproError::ResponseTooShort {
            expected: index + 1,
            actual: block.data.len(),
        })?;
    Ok((expected != actual).then_some(Mismatch {
        address,
        expected,
        actual,
    }))
}
