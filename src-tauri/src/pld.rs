//! ATF22V10C fuse-map transfers, following the minipro GAL row mapping.
use minipro_core::{
    MiniproHandle,
    device::{ChipConfig, Device, GalConfig},
    error::{MiniproError, Result},
    operations,
    protocol::JedecSet,
};

pub const PARTS: [&str; 2] = ["ATF22V10C", "ATF22V10C(UES)"];

pub fn supported(chip: &Device) -> bool {
    let Some(ChipConfig::Pld(config)) = &chip.config else {
        return false;
    };
    PARTS.contains(&chip.name.as_str())
        && chip.chip_type == 3
        && chip.protocol_id == 0x2c
        && chip.package_details.pin_count == 24
        && chip.package_details.adapter == 0
        && chip.flags.can_erase
        && !chip.flags.custom_protocol
        && matches!(
            (chip.name.as_str(), chip.code_memory_bytes()),
            ("ATF22V10C", 5828) | ("ATF22V10C(UES)", 5892)
        )
        && config.fuses_size == 44
        && config.row_width == 132
        && config.ues_address == 5828
        && config.ues_size == 64
        && config.acw_address == 16
        && config.acw_bits
            == [
                5809, 5808, 5811, 5810, 5813, 5812, 5815, 5814, 5817, 5816, 5819, 5818, 5821, 5820,
                5823, 5822, 5825, 5824, 5827, 5826,
            ]
}

fn config(chip: &Device) -> Result<&GalConfig> {
    if !supported(chip) {
        return Err(MiniproError::UnsupportedOperation);
    }
    match &chip.config {
        Some(ChipConfig::Pld(config)) => Ok(config),
        _ => Err(MiniproError::UnsupportedOperation),
    }
}

fn row(bits: impl Iterator<Item = u8>, count: usize, address: u8, flags: u8) -> JedecSet {
    let mut data = vec![0; count.div_ceil(8)];
    for (i, value) in bits.enumerate() {
        data[i / 8] |= value << (7 - i % 8);
    }
    JedecSet {
        data,
        bit_count: count as u8,
        row: address,
        flags,
        set_type: 0,
    }
}

fn rows(chip: &Device, fuses: &[u8]) -> Result<Vec<JedecSet>> {
    let c = config(chip)?;
    if fuses.len() != chip.code_memory_bytes() || fuses.iter().any(|&bit| bit > 1) {
        return Err(MiniproError::Protocol("Invalid PLD fuse map.".into()));
    }
    let width = c.row_width as usize;
    let count = c.fuses_size as usize;
    let mut rows: Vec<_> = (0..count)
        .map(|i| row((0..width).map(|j| fuses[count * j + i]), width, i as u8, 0))
        .collect();
    let ues = c.ues_address as usize;
    rows.push(row(
        (0..c.ues_size as usize).map(|i| fuses.get(ues + i).copied().unwrap_or(0)),
        c.ues_size as usize,
        count as u8,
        0,
    ));
    rows.push(row(
        c.acw_bits.iter().map(|&i| fuses[i as usize]),
        c.acw_bits.len(),
        c.acw_address as u8,
        c.acw_address as u8,
    ));
    if c.powerdown_row != 0
        && (chip.flags.is_powerdown_disabled
            || (chip.flags.has_power_down && fuses[fuses.len() - 1] == 0))
    {
        rows.push(row(std::iter::once(0), 1, c.powerdown_row as u8, 0));
    }
    Ok(rows)
}

pub fn write(
    handle: &mut MiniproHandle,
    chip: &Device,
    fuses: &[u8],
    progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    let rows = rows(chip, fuses)?;
    operations::check_ovc(handle)?;
    for (i, row) in rows.iter().enumerate() {
        handle.protocol.write_jedec_row(&handle.usb, chip, row)?;
        progress(i + 1, rows.len());
    }
    operations::check_ovc(handle)?;
    Ok(())
}

pub fn read(
    handle: &mut MiniproHandle,
    chip: &Device,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<u8>> {
    let c = config(chip)?;
    let count = c.fuses_size as usize;
    let width = c.row_width as usize;
    let mut fuses = vec![0; chip.code_memory_bytes()];
    operations::check_ovc(handle)?;
    for i in 0..count {
        let mut transfer = row(std::iter::empty(), width, i as u8, 0);
        handle
            .protocol
            .read_jedec_row(&handle.usb, chip, &mut transfer)?;
        for j in 0..width {
            fuses[count * j + i] = (transfer.data[j / 8] >> (7 - j % 8)) & 1;
        }
        progress(i + 1, count + 2);
    }
    if fuses.len() >= c.ues_address as usize + c.ues_size as usize {
        let mut transfer = row(std::iter::empty(), c.ues_size as usize, count as u8, 0);
        handle
            .protocol
            .read_jedec_row(&handle.usb, chip, &mut transfer)?;
        for j in 0..c.ues_size as usize {
            fuses[c.ues_address as usize + j] = (transfer.data[j / 8] >> (7 - j % 8)) & 1;
        }
    }
    progress(count + 1, count + 2);
    let mut transfer = row(
        std::iter::empty(),
        c.acw_bits.len(),
        c.acw_address as u8,
        c.acw_address as u8,
    );
    handle
        .protocol
        .read_jedec_row(&handle.usb, chip, &mut transfer)?;
    for (i, address) in c.acw_bits.iter().enumerate() {
        fuses[*address as usize] = (transfer.data[i / 8] >> (7 - i % 8)) & 1;
    }
    progress(count + 2, count + 2);
    operations::check_ovc(handle)?;
    Ok(fuses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programmer::qualified_database;
    use minipro_core::{database::find_device, device::ProgrammerModel};

    #[test]
    fn bundled_profiles_map_matrix_signature_and_control_bits() {
        for name in PARTS {
            let chip = find_device(&qualified_database(), name, ProgrammerModel::T48).unwrap();
            assert!(
                supported(&chip),
                "unsupported bundled profile {name}: {chip:?}"
            );
            let mut fuses = vec![0; chip.code_memory_bytes()];
            fuses[0] = 1;
            fuses[44] = 1;
            fuses[5809] = 1;
            if fuses.len() > 5828 {
                fuses[5828] = 1;
            }
            assert!(rows(&chip, &fuses[..fuses.len() - 1]).is_err());
            let rows = rows(&chip, &fuses).unwrap();
            assert_eq!(
                (rows[0].row, rows[0].bit_count, rows[0].data[0]),
                (0, 132, 0xc0)
            );
            assert_eq!(
                (rows[44].row, rows[44].bit_count, rows[44].data[0]),
                (44, 64, if fuses.len() > 5828 { 0x80 } else { 0 })
            );
            assert_eq!(
                (
                    rows[45].row,
                    rows[45].flags,
                    rows[45].bit_count,
                    rows[45].data[0]
                ),
                (16, 16, 20, 0x80)
            );
        }
    }
}
