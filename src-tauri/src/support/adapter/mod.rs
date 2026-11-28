//! Adapter guidance: the package a chip needs an adapter for, and where the
//! adapter sits in the ZIF socket when the catalog determines it.
//!
//! What the catalog knows: the `@package` suffix of the name, the record's
//! pin count, an adapter code byte whose meaning neither the catalog nor the
//! library documents, and a pin contact map in ZIF socket numbers. The
//! library has no adapter table.
//!
//! The catalog never says where an adapter goes. It does determine it in
//! one case: when the package entry runs the same algorithm (protocol and
//! variant) with the same pin contact map and pin count as a DIP entry of
//! the same part that sits directly in the socket, the programmer drives the
//! socket exactly as for that DIP. The adapter then has to present that DIP
//! footprint, and its DIP side sits where the DIP sits. Everywhere else the
//! placement is not derived and not shown.

mod classify;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

use minipro_core::device::{Device, ProgrammerModel};
use serde::Serialize;

pub use classify::{Package, classify};

use super::{ZifPlacement, bundled_database, package};
use crate::model_profile::ModelProfile;

/// What the socket sees of a DIP entry that sits directly in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct DipSignature {
    protocol_id: u8,
    variant: u32,
    pin_map: u32,
    pins: u8,
}

impl DipSignature {
    fn of(chip: &Device) -> Self {
        Self {
            protocol_id: chip.protocol_id,
            variant: chip.variant,
            pin_map: chip.pin_map,
            pins: chip.package_details.pin_count,
        }
    }
}

/// The direct DIP entries of the bundled catalog, by upper-case name.
type DipIndex = HashMap<String, DipSignature>;

static DIP_INDEXES: LazyLock<Mutex<HashMap<ProgrammerModel, Arc<DipIndex>>>> =
    LazyLock::new(Default::default);

fn dip_index(records: &[Device], profile: ModelProfile) -> DipIndex {
    records
        .iter()
        .filter(|chip| package::adapter_package(chip, profile).is_none())
        .map(|chip| (chip.name.to_ascii_uppercase(), DipSignature::of(chip)))
        .collect()
}

fn bundled_dip_index(profile: ModelProfile) -> Arc<DipIndex> {
    let mut indexes = DIP_INDEXES.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(indexes.entry(profile.model()).or_insert_with(|| {
        let records = minipro_core::database::list_device_records_for_model(
            &bundled_database(),
            profile.model(),
        )
        .unwrap_or_default();
        Arc::new(dip_index(&records, profile))
    }))
}

/// The DIP entry of the same part that the socket drives exactly like
/// this package entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DipEquivalent {
    /// The catalog name of the DIP entry.
    pub name: String,
    pub pins: u8,
    /// Where that DIP, and so the adapter's DIP side, sits in the socket.
    /// Like a direct placement, it is left out where the chip has no
    /// enabled operation.
    pub placement: Option<ZifPlacement>,
}

/// The guidance for a chip that needs an adapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterGuide {
    pub package: Package,
    /// The record's adapter code; 0 for most packages. Its meaning is not
    /// documented anywhere BurnKit can read.
    pub adapter_code: u8,
    pub dip_equivalent: Option<DipEquivalent>,
}

/// The names under which the catalog lists the DIP version of a part.
fn dip_names(base: &str, pins: u8) -> [String; 3] {
    [
        base.to_owned(),
        format!("{base}@DIP{pins}"),
        format!("{base}@PDIP{pins}"),
    ]
}

/// The DIP version of `chip` that the socket drives identically, if any.
fn dip_equivalent(
    chip: &Device,
    package: &Package,
    index: &DipIndex,
    profile: ModelProfile,
) -> Option<DipEquivalent> {
    let pins = package.pins?;
    let signature = DipSignature::of(chip);
    if chip.package_details.adapter != 0
        || chip.pin_map & 0xff == 0
        || signature.pins != pins
        || usize::from(pins) > profile.socket_pins()
    {
        return None;
    }
    let (base, _) = chip.name.split_once('@')?;
    dip_names(&base.to_ascii_uppercase(), pins)
        .into_iter()
        .find(|name| index.get(name) == Some(&signature))
        .map(|name| DipEquivalent {
            placement: Some(package::dip_placement(usize::from(pins), profile)),
            name: canonical(&name, base),
            pins,
        })
}

/// The index key with the part's own spelling of the base name.
fn canonical(key: &str, base: &str) -> String {
    format!("{base}{}", &key[base.len()..])
}

/// The guidance for `chip` against a DIP index, or `None` for a chip that
/// sits directly in the socket.
fn guide_with(chip: &Device, profile: ModelProfile, index: &DipIndex) -> Option<AdapterGuide> {
    package::adapter_package(chip, profile)?;
    let details = &chip.package_details;
    let package = match chip.name.split_once('@') {
        Some((_, suffix)) => classify(suffix, details.pin_count),
        None => classify::unnamed(details.pin_count, details.icsp),
    };
    Some(AdapterGuide {
        dip_equivalent: dip_equivalent(chip, &package, index, profile),
        adapter_code: details.adapter,
        package,
    })
}

/// The guidance for `chip`, or `None` for a chip that sits directly in the
/// socket. The DIP versions come from the bundled catalog.
pub fn guide(chip: &Device, profile: ModelProfile) -> Option<AdapterGuide> {
    package::adapter_package(chip, profile)?;
    guide_with(chip, profile, &bundled_dip_index(profile))
}
