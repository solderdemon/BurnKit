//! ATF fuse-map transfers, following the minipro GAL row mapping.
use minipro_core::{
    MiniproHandle,
    device::{ChipConfig, Device, GalConfig},
    error::{MiniproError, Result},
    operations,
    protocol::JedecSet,
};

pub fn fuse_count(chip: &Device) -> Option<usize> {
    (chip.chip_type == 3).then_some(chip.code_memory_bytes())
}

pub fn is_atf_profile(name: &str) -> bool {
    name.get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ATF"))
}

pub fn omitted_signature(chip: &Device) -> Option<(usize, String)> {
    let Some(ChipConfig::Pld(config)) = &chip.config else {
        return None;
    };
    let (part, package) = chip.name.split_once('@').unwrap_or((&chip.name, ""));
    if chip.code_memory_bytes() != config.ues_address as usize || !part.starts_with("ATF22V10C") {
        return None;
    }
    let mut signature_profile = format!("{part}(UES)");
    if !package.is_empty() {
        signature_profile.push('@');
        signature_profile.push_str(package);
    }
    Some((
        chip.code_memory_bytes() + config.ues_size as usize,
        signature_profile,
    ))
}

pub fn supported(chip: &Device) -> bool {
    config(chip).is_ok()
}

fn config(chip: &Device) -> Result<&GalConfig> {
    let unsupported = MiniproError::UnsupportedOperation;
    let Some(ChipConfig::Pld(config)) = &chip.config else {
        return Err(unsupported);
    };
    // The bundled 16V8, 20V8 and 22V10 DIP profiles use the GAL row protocol.
    // Other packages need their own placement and ATF750/2500 need separate mappings.
    let family = match chip.protocol_id {
        0x2a if chip.name.starts_with("ATF16V8") || chip.name.starts_with("ATF16LV8") => {
            (20, 32, 64, 60, 82)
        }
        0x2b if chip.name.starts_with("ATF20V8") => (24, 40, 64, 60, 82),
        0x2c if chip.name.starts_with("ATF22V10") => (24, 44, 132, 16, 20),
        _ => return Err(unsupported),
    };
    if fuse_count(chip).is_none()
        || chip.name.contains('@')
        || chip.package_details.adapter != 0
        || !chip.flags.can_erase
        || chip.flags.custom_protocol
        || family
            != (
                chip.package_details.pin_count,
                config.fuses_size,
                config.row_width,
                config.acw_address,
                config.acw_bits.len(),
            )
        || config.ues_size != 64
        || !matches!(config.powerdown_row, 0 | 59)
    {
        return Err(unsupported);
    }
    // Every fuse in a supported profile must have a single mapping. Fixed
    // power-down profiles can reserve a final bit that always reads as zero.
    let mut mapped = vec![false; chip.code_memory_bytes()];
    let matrix_end = (config.fuses_size * config.row_width) as usize;
    let signature = config.ues_address as usize;
    let payload_end =
        mapped.len() - usize::from(chip.flags.has_power_down || fixed_powerdown_bit(chip, config));
    if matrix_end > payload_end
        || signature > payload_end
        || (chip.flags.has_power_down && config.powerdown_row == 0)
    {
        return Err(unsupported);
    }
    mapped[..matrix_end].fill(true);
    if signature < payload_end {
        let Some(ues) = mapped.get_mut(signature..signature + config.ues_size as usize) else {
            return Err(unsupported);
        };
        if ues.iter().any(|&bit| bit) {
            return Err(unsupported);
        }
        ues.fill(true);
    }
    for &address in &config.acw_bits {
        let Some(bit) = mapped[..payload_end].get_mut(address as usize) else {
            return Err(unsupported);
        };
        if std::mem::replace(bit, true) {
            return Err(unsupported);
        }
    }
    if mapped[..payload_end].iter().any(|&bit| !bit) {
        return Err(unsupported);
    }
    Ok(config)
}

fn fixed_powerdown_bit(chip: &Device, config: &GalConfig) -> bool {
    let standard =
        (config.fuses_size * config.row_width + config.ues_size) as usize + config.acw_bits.len();
    config.powerdown_row != 0
        && chip.flags.is_powerdown_disabled
        && chip.code_memory_bytes() == standard + 1
}

pub fn standard_fuse_count(chip: &Device) -> Option<usize> {
    let Some(ChipConfig::Pld(config)) = &chip.config else {
        return None;
    };
    fixed_powerdown_bit(chip, config).then(|| chip.code_memory_bytes() - 1)
}

pub fn validate_image(chip: &Device, fuses: &[u8]) -> Result<()> {
    let config = config(chip)?;
    if fuses.len() != chip.code_memory_bytes() {
        return Err(MiniproError::Protocol(format!(
            "The JEDEC map contains {} fuses. {} requires {}.",
            fuses.len(),
            chip.name,
            chip.code_memory_bytes()
        )));
    }
    if fuses.iter().any(|&bit| bit > 1) {
        return Err(MiniproError::Protocol("Invalid PLD fuse map.".into()));
    }
    if fixed_powerdown_bit(chip, config) && fuses.last() == Some(&1) {
        return Err(MiniproError::Protocol(
            "This profile requires the power-down fuse to be 0. Select the EXT profile to enable power-down.".into(),
        ));
    }
    Ok(())
}

fn write_powerdown(chip: &Device, config: &GalConfig, fuses: &[u8]) -> bool {
    config.powerdown_row != 0
        && (chip.flags.is_powerdown_disabled
            || (chip.flags.has_power_down && fuses.last() == Some(&0)))
}

pub fn write_row_count(chip: &Device, fuses: &[u8]) -> Result<usize> {
    let c = config(chip)?;
    Ok(c.fuses_size as usize + 2 + usize::from(write_powerdown(chip, c, fuses)))
}

pub fn read_row_count(chip: &Device) -> Result<usize> {
    let c = config(chip)?;
    Ok(c.fuses_size as usize
        + 1
        + usize::from(chip.code_memory_bytes() >= (c.ues_address + c.ues_size) as usize)
        + usize::from(chip.flags.has_power_down))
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
    validate_image(chip, fuses)?;
    let c = config(chip)?;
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
    if write_powerdown(chip, c, fuses) {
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
    let total = read_row_count(chip)?;
    let mut done = 0;
    operations::check_ovc(handle)?;
    for i in 0..count {
        let mut transfer = row(std::iter::empty(), width, i as u8, 0);
        handle
            .protocol
            .read_jedec_row(&handle.usb, chip, &mut transfer)?;
        for j in 0..width {
            fuses[count * j + i] = (transfer.data[j / 8] >> (7 - j % 8)) & 1;
        }
        done += 1;
        progress(done, total);
    }
    if fuses.len() >= c.ues_address as usize + c.ues_size as usize {
        let mut transfer = row(std::iter::empty(), c.ues_size as usize, count as u8, 0);
        handle
            .protocol
            .read_jedec_row(&handle.usb, chip, &mut transfer)?;
        for j in 0..c.ues_size as usize {
            fuses[c.ues_address as usize + j] = (transfer.data[j / 8] >> (7 - j % 8)) & 1;
        }
        done += 1;
        progress(done, total);
    }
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
    done += 1;
    progress(done, total);
    if chip.flags.has_power_down {
        let mut transfer = row(std::iter::empty(), 1, c.powerdown_row as u8, 0);
        handle
            .protocol
            .read_jedec_row(&handle.usb, chip, &mut transfer)?;
        *fuses.last_mut().ok_or(MiniproError::UnsupportedOperation)? = transfer.data[0] >> 7;
        progress(done + 1, total);
    }
    operations::check_ovc(handle)?;
    Ok(fuses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qualified_profiles::qualified_database;
    use minipro_core::{database::find_device, device::ProgrammerModel};

    #[test]
    fn atf_package_profiles_report_fuses_even_when_direct_zif_jobs_are_unavailable() {
        let paths = qualified_database();
        let model = ProgrammerModel::T48;
        for (name, count, direct_zif) in [
            ("ATF16V8B", 2194, true),
            ("ATF16V8B@SOIC20", 2194, false),
            ("ATF16LV8CZ", 2195, true),
            ("ATF22V10CQ(UES)", 5892, true),
            ("ATF750C-TEST", 14504, false),
        ] {
            let chip = find_device(&paths, name, model).unwrap();
            assert_eq!(fuse_count(&chip), Some(count), "{name}");
            assert_eq!(supported(&chip), direct_zif, "{name}");
        }
    }

    #[test]
    fn atf16v8b_and_atf20v8b_use_their_own_matrix_and_control_rows() {
        for (name, count) in [("ATF16V8B", 32), ("ATF20V8B", 40)] {
            let chip = find_device(&qualified_database(), name, ProgrammerModel::T48).unwrap();
            let mut image = vec![0; chip.code_memory_bytes()];
            image[count] = 1;
            image[count * 64] = 1;
            image[count * 64 + 8] = 1;
            let rows = rows(&chip, &image).unwrap();
            assert_eq!(rows.len(), count + 2);
            assert_eq!((rows[0].bit_count, rows[0].data[0]), (64, 0x40));
            assert_eq!((rows[count].row, rows[count].data[0]), (count as u8, 0x80));
            let control = &rows[count + 1];
            assert_eq!(
                (
                    control.row,
                    control.flags,
                    control.bit_count,
                    control.data[0]
                ),
                (60, 60, 82, 0x80)
            );
            assert_eq!(read_row_count(&chip).unwrap(), rows.len());
        }
    }

    #[test]
    fn extended_profile_programs_power_down_only_when_disabled_in_image() {
        let chip = find_device(&qualified_database(), "ATF16V8CEXT", ProgrammerModel::T48).unwrap();
        let mut image = vec![0; chip.code_memory_bytes()];
        let disabled = rows(&chip, &image).unwrap();
        assert_eq!(disabled.len(), read_row_count(&chip).unwrap());
        let control = disabled.last().unwrap();
        assert_eq!(
            (control.row, control.bit_count, control.data[0]),
            (59, 1, 0)
        );
        *image.last_mut().unwrap() = 1;
        assert_eq!(rows(&chip, &image).unwrap().len(), disabled.len() - 1);
    }

    #[test]
    fn bundled_profiles_map_matrix_signature_and_control_bits() {
        for name in ["ATF22V10C", "ATF22V10C(UES)"] {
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
