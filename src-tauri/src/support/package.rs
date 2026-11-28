//! Where a chip sits: directly in the ZIF socket as a DIP, or on an adapter
//! that the catalog names by package. Only direct placements are drawn.

use minipro_core::{
    device::{ChipType, Device},
    zif::device_to_zif,
};
use serde::Serialize;

use crate::model_profile::ModelProfile;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    pub(crate) socket_pins: usize,
    pub(crate) chip_pin_to_socket: Vec<usize>,
}

/// The `@package` suffix of a catalog name. Logic IC names use the suffix
/// for a variant (`7405@OC`, open collector), not a package: every logic
/// IC is a DIP in the socket.
fn package_suffix(chip: &Device) -> Option<&str> {
    if chip.chip_type == ChipType::Logic as u32 {
        return None;
    }
    chip.name.split_once('@').map(|(_, package)| package)
}

/// The package a chip needs an adapter for, as the catalog names it, or
/// `None` for a DIP that sits directly in the socket. Catalog names without
/// an `@package` suffix are the DIP part.
pub fn adapter_package(chip: &Device, profile: ModelProfile) -> Option<String> {
    let details = &chip.package_details;
    let pins = usize::from(details.pin_count);
    let suffix = package_suffix(chip);
    let direct = details.adapter == 0
        && pins > 0
        && pins % 2 == 0
        && pins <= profile.socket_pins()
        && suffix.is_none_or(|package| package.to_ascii_uppercase().starts_with("DIP"));
    if direct {
        return None;
    }
    Some(suffix.map_or_else(
        || format!("adapter code {}", details.adapter),
        str::to_owned,
    ))
}

/// The ZIF socket position of a chip pin with the chip placed directly in
/// the socket, as the placement diagram shows it. A chip on an adapter has
/// no such position.
pub fn socket_position(chip: &Device, profile: ModelProfile, chip_pin: usize) -> Option<usize> {
    if adapter_package(chip, profile).is_some() {
        return None;
    }
    device_to_zif(
        &profile.zif(),
        chip_pin,
        usize::from(chip.package_details.pin_count),
    )
}

/// The direct ZIF placement, or `None` for a chip on an adapter.
pub fn direct_placement(chip: &Device, profile: ModelProfile) -> Option<ZifPlacement> {
    if adapter_package(chip, profile).is_some() {
        return None;
    }
    let pin_count = usize::from(chip.package_details.pin_count);
    Some(ZifPlacement {
        socket_pins: profile.socket_pins(),
        chip_pin_to_socket: (1..=pin_count)
            .filter_map(|pin| socket_position(chip, profile, pin))
            .collect(),
    })
}
