//! Reading and writing the configuration inside an open transaction.
//!
//! The library's `read_fuses` turns a failed or short read into erased
//! values; here either is an error, so an observed value is always one the
//! chip returned.

use minipro_core::{
    MiniproHandle,
    device::Device,
    error::{MiniproError, Result},
    operations::{
        self, FuseValue, MP_FUSE_CFG, MP_FUSE_LOCK, MP_FUSE_USER, normalize_fuse_value,
        parse_fuse_element,
    },
};

use super::{ConfigField, ConfigSection, ConfigValue};

/// Reads every word of `fields`, section by section.
pub fn read(
    handle: &mut MiniproHandle,
    chip: &Device,
    fields: &[ConfigField],
) -> Result<Vec<ConfigValue>> {
    let mut values = Vec::with_capacity(fields.len());
    for section in [
        ConfigSection::Fuse,
        ConfigSection::UserId,
        ConfigSection::Lock,
    ] {
        let words: Vec<&ConfigField> = fields
            .iter()
            .filter(|field| field.section == section)
            .collect();
        let Some(first) = words.first() else {
            continue;
        };
        let element = usize::from(first.digits / 2);
        let length = words.len() * element;
        // The library's item counts: one per fuse word, none for user IDs,
        // and the element size for locks.
        let (fuse_type, items) = match section {
            ConfigSection::Fuse => (MP_FUSE_CFG, words.len() as u8),
            ConfigSection::UserId => (MP_FUSE_USER, 0),
            ConfigSection::Lock => (MP_FUSE_LOCK, element as u8),
        };
        let bytes = handle
            .protocol
            .read_fuses(&handle.usb, chip, fuse_type, length, items)?;
        if bytes.len() < length {
            return Err(MiniproError::Protocol(format!(
                "The programmer returned {} of {length} configuration bytes.",
                bytes.len()
            )));
        }
        values.extend(words.iter().enumerate().map(|(index, field)| {
            let raw = parse_fuse_element(&bytes, index, element);
            ConfigValue {
                name: field.name.clone(),
                value: if section == ConfigSection::UserId {
                    raw & field.mask
                } else {
                    normalize_fuse_value(raw, field.mask, element)
                },
            }
        }));
    }
    Ok(values)
}

/// Writes the values through the library, which packs them by name.
pub fn write(handle: &mut MiniproHandle, values: &[ConfigValue]) -> Result<()> {
    let values: Vec<FuseValue> = values
        .iter()
        .map(|value| FuseValue {
            name: value.name.clone(),
            value: value.value,
        })
        .collect();
    operations::write_fuses(handle, &values)
}
