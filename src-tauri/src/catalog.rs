//! Catalog search for the connected programmer model. Each entry carries its
//! support tier, resolved once when the model's index is built from the
//! same device record the chip inspector and the job admission use.

use crate::chip_category::ChipCategory;
use crate::logic_catalog;
use crate::model_profile::{ConnectedModel, ModelProfile};
use crate::support::{self, SupportSummary};
use minipro_core::{
    database::{DatabasePaths, DbSource, list_devices_for_model},
    device::ProgrammerModel,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    name: String,
    manufacturer: String,
    category: ChipCategory,
    support: SupportSummary,
}

struct IndexedChip {
    entry: CatalogEntry,
    name: String,
    manufacturer: String,
}

const CATALOG_LIMIT: usize = 100;
type CatalogIndex = Arc<Result<Vec<IndexedChip>, String>>;
static BUNDLED_CATALOGS: LazyLock<Mutex<HashMap<ProgrammerModel, CatalogIndex>>> =
    LazyLock::new(Default::default);

#[tauri::command]
pub async fn search_catalog(
    query: String,
    category: Option<ChipCategory>,
    favorites: Vec<String>,
    connected: tauri::State<'_, ConnectedModel>,
) -> Result<Vec<CatalogEntry>, String> {
    let model = connected.profile().model();
    tauri::async_runtime::spawn_blocking(move || {
        let paths = logic_catalog::resolve_paths().map_err(|error| error.to_string())?;
        if is_bundled(&paths) {
            let index = bundled_catalog(&paths, model);
            return Ok(catalog_matches(
                index.as_ref().as_ref().map_err(Clone::clone)?,
                &query,
                category,
                &favorites,
            ));
        }
        Ok(catalog_matches(
            &load_catalog(&paths, model)?,
            &query,
            category,
            &favorites,
        ))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Builds the default model's index in the background, so the first search
/// does not have to wait for the window to load first.
pub fn preload() {
    tauri::async_runtime::spawn_blocking(|| {
        if let Ok(paths) = logic_catalog::resolve_paths()
            && is_bundled(&paths)
        {
            bundled_catalog(&paths, ModelProfile::default().model());
        }
    });
}

fn is_bundled(paths: &DatabasePaths) -> bool {
    matches!(paths.infoic, DbSource::Embedded(_)) && matches!(paths.logicic, DbSource::Embedded(_))
}

fn bundled_catalog(paths: &DatabasePaths, model: ProgrammerModel) -> CatalogIndex {
    let mut catalogs = BUNDLED_CATALOGS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Arc::clone(
        catalogs
            .entry(model)
            .or_insert_with(|| Arc::new(load_catalog(paths, model))),
    )
}

fn load_catalog(paths: &DatabasePaths, model: ProgrammerModel) -> Result<Vec<IndexedChip>, String> {
    let profile = ModelProfile::new(model);
    // On a model without a qualified rule every entry is Unavailable for the
    // same reason, so its records need not be built.
    let load_records = || {
        if support::model_is_qualified(model) {
            support::bundled_records(model)
        } else {
            Ok(HashMap::new())
        }
    };
    // Each is a full pass over the database, so they run side by side.
    let (entries, records) = std::thread::scope(|scope| {
        let records = scope.spawn(load_records);
        let entries = list_devices_for_model(paths, None, model);
        (
            entries,
            records.join().expect("building the records does not panic"),
        )
    });
    let mut entries = entries.map_err(|error| error.to_string())?;
    let records = records.map_err(|error| error.to_string())?;
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(entries
        .into_iter()
        .map(|entry| {
            let name = entry.name.to_ascii_lowercase();
            let support = support::named_support(profile, &entry.name, records.get(&name));
            IndexedChip {
                name,
                manufacturer: entry.manufacturer.to_ascii_lowercase(),
                entry: CatalogEntry {
                    category: ChipCategory::classify(entry.chip_type, entry.protocol_id),
                    support: support.summary(),
                    name: entry.name,
                    manufacturer: entry.manufacturer,
                },
            }
        })
        .collect())
}

/// Matching favorites lead the results, so they are never cut by the limit.
fn catalog_matches(
    index: &[IndexedChip],
    query: &str,
    category: Option<ChipCategory>,
    favorites: &[String],
) -> Vec<CatalogEntry> {
    let query = query.trim().to_ascii_lowercase();
    let favorites: HashSet<String> = favorites
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let in_category = |chip: &&IndexedChip| category.is_none_or(|c| chip.entry.category == c);
    if query.is_empty() {
        let chips = index.iter().filter(in_category);
        let favored: Vec<_> = chips
            .clone()
            .filter(|chip| favorites.contains(&chip.name))
            .collect();
        let limit = CATALOG_LIMIT.max(favored.len());
        return favored
            .into_iter()
            .chain(chips.filter(|chip| !favorites.contains(&chip.name)))
            .take(limit)
            .map(|chip| chip.entry.clone())
            .collect();
    }

    let marked_parts = logic_catalog::marking::catalog_names(&query);
    let mut favored = Vec::new();
    let mut groups: [Vec<&IndexedChip>; 4] = Default::default();
    for chip in index.iter().filter(in_category) {
        let marked = chip.entry.category == ChipCategory::Logic
            && marked_parts
                .iter()
                .any(|part| chip.name.split('@').next() == Some(part));
        if !marked
            && !query
                .split_whitespace()
                .all(|term| chip.name.contains(term) || chip.manufacturer.contains(term))
        {
            continue;
        }
        if favorites.contains(&chip.name) {
            favored.push(chip);
            continue;
        }
        let rank = if marked || chip.name == query {
            0
        } else if chip.name.starts_with(&query) {
            1
        } else if query
            .split_whitespace()
            .any(|term| chip.name.contains(term))
        {
            2
        } else {
            3
        };
        if groups[rank].len() < CATALOG_LIMIT {
            groups[rank].push(chip);
        }
    }
    let limit = CATALOG_LIMIT.max(favored.len());
    favored
        .into_iter()
        .chain(groups.into_iter().flatten())
        .take(limit)
        .map(|chip| chip.entry.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{SupportTier, bundled_database};
    use minipro_core::database::find_device;

    #[test]
    fn catalog_search_accepts_part_numbers_and_manufacturers() {
        let paths = bundled_database();
        let index = load_catalog(&paths, ProgrammerModel::T48).unwrap();
        let entries = catalog_matches(&index, " sst39sf040 ", None, &[]);
        let entry = &entries[0];
        assert_eq!(entry.name, "SST39SF040");
        let chip = find_device(&paths, &entry.name, ProgrammerModel::T48).unwrap();
        assert_eq!(chip.code_memory_bytes(), 524_288);

        let entries = catalog_matches(&index, " winbond ", None, &[]);
        assert!(!entries.is_empty());
        assert!(
            entries
                .iter()
                .any(|entry| !entry.name.to_ascii_lowercase().contains("winbond"))
        );
        assert!(
            entries
                .iter()
                .all(|entry| entry.manufacturer.eq_ignore_ascii_case("winbond")
                    || entry.name.to_ascii_lowercase().contains("winbond"))
        );

        let entry = entries
            .iter()
            .find(|entry| entry.manufacturer.eq_ignore_ascii_case("winbond"))
            .unwrap();
        let mixed = catalog_matches(&index, &format!("{}  WINBOND", entry.name), None, &[]);
        assert!(mixed.iter().any(|chip| chip.name == entry.name));
        assert_eq!(catalog_matches(&index, "", None, &[]).len(), CATALOG_LIMIT);

        assert_eq!(
            entries_category(&index, "SST39SF040"),
            ChipCategory::NorFlash
        );
        assert_eq!(entries_category(&index, "ATF22V10C"), ChipCategory::Pld);
        let nand = catalog_matches(&index, "", Some(ChipCategory::Nand), &[]);
        assert_eq!(nand.len(), CATALOG_LIMIT);
        assert!(
            nand.iter()
                .all(|entry| entry.category == ChipCategory::Nand)
        );
        assert!(catalog_matches(&index, "sst39sf040", Some(ChipCategory::Mcu), &[]).is_empty());
    }

    #[test]
    fn favorites_lead_the_results_beyond_the_limit() {
        let index = load_catalog(&bundled_database(), ProgrammerModel::T48).unwrap();
        let favorites = ["w25q64fv".to_string(), "SST39SF040".to_string()];
        let names = |query: &str, category| {
            catalog_matches(&index, query, category, &favorites)
                .into_iter()
                .map(|entry| entry.name)
                .collect::<Vec<_>>()
        };

        let all = names("", None);
        assert_eq!(all.len(), CATALOG_LIMIT);
        assert_eq!(all[..2], ["SST39SF040", "W25Q64FV"]);
        assert_eq!(names("", Some(ChipCategory::NorFlash))[0], "SST39SF040");

        let searched = names("39sf", None);
        assert_eq!(searched[0], "SST39SF040");
        assert!(!searched.contains(&"W25Q64FV".to_string()));
        assert_eq!(
            searched.iter().filter(|name| *name == "SST39SF040").count(),
            1
        );
    }

    #[test]
    fn logic_ics_are_found_by_their_full_marking() {
        let index = load_catalog(&bundled_database(), ProgrammerModel::T48).unwrap();
        for (marking, name) in [
            ("SN74LS148N", "74148"),
            ("74HC4017", "4017"),
            ("CD4011BE", "4011"),
            ("SN74LS670N", "74670"),
        ] {
            assert_eq!(catalog_matches(&index, marking, None, &[])[0].name, name);
        }
        assert!(catalog_matches(&index, "SN74LS148N", Some(ChipCategory::Mcu), &[]).is_empty());
    }

    #[test]
    fn catalog_entries_carry_their_support_tier() {
        let paths = bundled_database();
        let t48 = load_catalog(&paths, ProgrammerModel::T48).unwrap();
        let t56 = load_catalog(&paths, ProgrammerModel::T56).unwrap();
        assert!(!t56.is_empty());
        assert_ne!(t48.len(), t56.len());
        let tier = |index: &[IndexedChip], name: &str| {
            catalog_matches(index, name, None, &[])[0].support.tier()
        };
        assert_eq!(tier(&t48, "SST39SF040"), SupportTier::Verified);
        assert_eq!(tier(&t48, "ATF22V10C"), SupportTier::Verified);
        assert_eq!(tier(&t48, "ATF20V8B"), SupportTier::Experimental);
        assert_eq!(tier(&t48, "SST39SF040@PLCC32"), SupportTier::Experimental);
        assert_eq!(tier(&t48, "ATMEGA328P@DIP28"), SupportTier::Experimental);
        assert_eq!(tier(&t56, "SST39SF040"), SupportTier::Experimental);
    }

    /// The chip picker shows the tier and reason that the inspector and the
    /// job admission resolve, for every T48 entry. Loading each chip on its
    /// own takes a full catalog pass, so the inspector's own path runs on a
    /// sample and on the families where the two used to differ; the rest is
    /// checked against the same record that path loads.
    #[test]
    fn picker_tiers_match_the_inspector_for_every_t48_entry() {
        let profile = ModelProfile::new(ProgrammerModel::T48);
        let index = load_catalog(&bundled_database(), ProgrammerModel::T48).unwrap();
        let records = support::bundled_records(ProgrammerModel::T48).unwrap();
        let shown = |chip: &IndexedChip| serde_json::to_value(chip.entry.support).unwrap();
        for chip in &index {
            let record = &records[&chip.name];
            let resolved = support::ChipSupport::resolve_default(record, profile).summary();
            assert_eq!(
                shown(chip),
                serde_json::to_value(resolved).unwrap(),
                "{}",
                chip.entry.name
            );
        }
        // Every logic IC, whose record carries its test vectors.
        let logic: Vec<_> = index
            .iter()
            .filter(|chip| chip.entry.category == ChipCategory::Logic)
            .map(|chip| chip.name.as_str())
            .collect();
        // 289 vendored names and 30 that the generated profiles add.
        assert_eq!(logic.len(), 319);
        let named = [
            "ace93c46(x16)",
            "gd55b02ge@wson8",
            "82s129",
            "sst39sf040",
            "w25q64fv",
            "atf22v10c",
            "atmega328p@dip28",
            "7400",
        ];
        let sample = index
            .iter()
            .step_by(2500)
            .chain(index.iter().filter(|chip| {
                named.contains(&chip.name.as_str()) || logic.contains(&chip.name.as_str())
            }));
        let mut checked = 0;
        for chip in sample {
            let (found, support) =
                crate::chip_detail::resolve_chip(&chip.entry.name, profile).unwrap();
            assert_eq!(
                shown(chip),
                serde_json::to_value(support.summary()).unwrap(),
                "{}",
                chip.entry.name
            );
            assert_eq!(
                format!("{found:?}"),
                format!("{:?}", records[&chip.name]),
                "{}",
                chip.entry.name
            );
            checked += 1;
        }
        assert!(checked >= index.len().div_ceil(2500) + logic.len());
        let tier = |name: &str| catalog_matches(&index, name, None, &[])[0].support.tier();
        assert_eq!(tier("ACE93C46(x16)"), SupportTier::Experimental);
        assert_eq!(tier("ACE93C46(x8)"), SupportTier::Experimental);
        assert_eq!(tier("GD55B02GE@WSON8"), SupportTier::Unavailable);
    }

    fn entries_category(index: &[IndexedChip], name: &str) -> ChipCategory {
        catalog_matches(index, name, None, &[])[0].category
    }
}
