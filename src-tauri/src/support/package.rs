//! Where a chip sits: directly in the ZIF socket as a DIP, or on an adapter
//! that the catalog names by package. Only direct placements are drawn.

use minipro_core::{
    device::{ChipType, Device},
    zif::device_to_zif,
};
use serde::Serialize;

use crate::model_profile::ModelProfile;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZifPlacement {
    pub(crate) socket_pins: usize,
    pub(crate) chip_pin_to_socket: Vec<usize>,
    /// The lever at the socket's pin-1 end, as on the T56 and T76.
    pub(crate) lever_top: bool,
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
/// an `@package` suffix are the DIP part; `PDIP` is a DIP too, as the
/// library's own DIP check reads it.
pub fn adapter_package(chip: &Device, profile: ModelProfile) -> Option<String> {
    let details = &chip.package_details;
    let pins = usize::from(details.pin_count);
    let suffix = package_suffix(chip);
    let direct = details.adapter == 0
        && pins > 0
        && pins % 2 == 0
        && pins <= profile.socket_pins()
        && suffix.is_none_or(|package| {
            let package = package.to_ascii_uppercase();
            package.starts_with("DIP") || package.starts_with("PDIP")
        });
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
    Some(dip_placement(
        usize::from(chip.package_details.pin_count),
        profile,
    ))
}

/// Where a DIP with `pins` pins sits directly in the socket.
pub fn dip_placement(pins: usize, profile: ModelProfile) -> ZifPlacement {
    let zif = profile.zif();
    ZifPlacement {
        socket_pins: profile.socket_pins(),
        chip_pin_to_socket: (1..=pins)
            .filter_map(|pin| device_to_zif(&zif, pin, pins))
            .collect(),
        lever_top: zif.lever_top,
    }
}
