//! The package of a catalog entry, read from its `@package` suffix.
//!
//! The catalog names packages only in the suffix (`SOIC8`, `TSOP48`,
//! `SOP8-208MIL`, `WSON85X6`, `TSOP32(ADP:PIN9TO1)`); the library has no
//! package or adapter table. The record's pin count field holds the real pin
//! count for most packages but a code for BGA, QFP, and some TSOP entries,
//! so the suffix decides and the field only splits digits such as `85X6`
//! (8 pins, 5x6 mm). Families whose letters BurnKit cannot read with
//! confidence stay `Unknown` rather than being guessed.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PackageFamily {
    /// A DIP that does not fit the socket (more pins than it has).
    Dip,
    /// Gull-wing small-outline packages: SOIC, SOP, SO, SOP-J, SSOP,
    /// TSSOP, MSOP, TMSOP.
    SmallOutline,
    /// Thin small-outline packages: TSOP.
    Tsop,
    /// Plastic leaded chip carriers.
    Plcc,
    /// Leadless packages with pads underneath: DFN, SON, QFN, MLF, MLP,
    /// LGA and their variants.
    Leadless,
    /// Quad flat packages: TQFP, PQFP, LQFP, VQFP.
    Qfp,
    /// Ball grid arrays.
    Bga,
    /// No socket package: programmed in the circuit through ICSP.
    InSystem,
    /// A package name BurnKit cannot classify with confidence.
    Unknown,
}

/// What the catalog name says about a package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    /// The suffix exactly as the catalog writes it.
    pub catalog: String,
    pub family: PackageFamily,
    /// The family as the catalog spells it (`SOIC`, `TSSOP`), when known.
    pub name: Option<String>,
    pub pins: Option<u8>,
    /// A body width in mil (`SOP8-208MIL`).
    pub width_mil: Option<u16>,
    /// The rest of the suffix (`5X6MM`, `(9V)`, `(ADP:PIN9TO1)`).
    pub note: Option<String>,
}

const FAMILIES: &[(&str, PackageFamily)] = &[
    ("DIP", PackageFamily::Dip),
    ("PDIP", PackageFamily::Dip),
    ("SOIC", PackageFamily::SmallOutline),
    ("SOP", PackageFamily::SmallOutline),
    ("SOP-J", PackageFamily::SmallOutline),
    ("SO", PackageFamily::SmallOutline),
    ("SSOP", PackageFamily::SmallOutline),
    ("TSSOP", PackageFamily::SmallOutline),
    ("MSOP", PackageFamily::SmallOutline),
    ("TMSOP", PackageFamily::SmallOutline),
    ("TSOP", PackageFamily::Tsop),
    ("PLCC", PackageFamily::Plcc),
    ("DFN", PackageFamily::Leadless),
    ("PDFN", PackageFamily::Leadless),
    ("TDFN", PackageFamily::Leadless),
    ("UDFN", PackageFamily::Leadless),
    ("VDFN", PackageFamily::Leadless),
    ("SON", PackageFamily::Leadless),
    ("USON", PackageFamily::Leadless),
    ("VSON", PackageFamily::Leadless),
    ("WSON", PackageFamily::Leadless),
    ("QFN", PackageFamily::Leadless),
    ("QFPN", PackageFamily::Leadless),
    ("VQFPN", PackageFamily::Leadless),
    ("MLF", PackageFamily::Leadless),
    ("MLP", PackageFamily::Leadless),
    ("LGA", PackageFamily::Leadless),
    ("TQFP", PackageFamily::Qfp),
    ("PQFP", PackageFamily::Qfp),
    ("LQFP", PackageFamily::Qfp),
    ("VQFP", PackageFamily::Qfp),
    ("BGA", PackageFamily::Bga),
    ("FBGA", PackageFamily::Bga),
    ("VFBGA", PackageFamily::Bga),
    ("TBGA", PackageFamily::Bga),
    ("EBGA", PackageFamily::Bga),
];

/// Reads a catalog package suffix. `pin_field` is the record's pin count
/// field, used only to split run-together digits.
pub fn classify(suffix: &str, pin_field: u8) -> Package {
    let catalog = suffix.to_owned();
    let upper = suffix.trim_start_matches('@').to_ascii_uppercase();
    if upper == "ISP" || upper.ends_with("_ISP") {
        return Package {
            catalog,
            family: PackageFamily::InSystem,
            name: None,
            pins: None,
            width_mil: None,
            note: None,
        };
    }
    let letters: String = upper
        .chars()
        .take_while(|c| c.is_ascii_alphabetic() || *c == '-')
        .collect();
    let letters = letters.trim_end_matches('-');
    let family = FAMILIES
        .iter()
        .find(|(name, _)| *name == letters)
        .map(|&(_, family)| family);
    let rest = &upper[letters.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let (pins, after) = split_pins(&digits, pin_field, &rest[digits.len()..]);
    let tail = format!("{after}{}", &rest[digits.len()..]);
    let (width_mil, note) = width(&tail);
    Package {
        catalog,
        family: family.unwrap_or(PackageFamily::Unknown),
        name: family.map(|_| letters.to_owned()),
        pins: pins.filter(|_| family.is_some()),
        width_mil: width_mil.filter(|_| family.is_some()),
        note: note.filter(|_| family.is_some()),
    }
}

/// The pin count at the start of `digits`, and the digits after it. When
/// the digits run on (`85` in `WSON85X6`), the record's pin count field
/// says where the pin count ends; when it cannot (`BGA245X5BALL`), the pin
/// count is unknown.
fn split_pins<'a>(digits: &'a str, pin_field: u8, after: &str) -> (Option<u8>, &'a str) {
    if digits.is_empty() {
        return ((pin_field > 0).then_some(pin_field), "");
    }
    let field = pin_field.to_string();
    if pin_field > 0 && digits.len() > field.len() && digits.starts_with(&field) {
        return (Some(pin_field), &digits[field.len()..]);
    }
    if after.starts_with('X') {
        return (None, digits);
    }
    (digits.parse().ok(), "")
}

/// A `-150`, `-208MIL`, or `-300MIL` body width, and what is left.
fn width(tail: &str) -> (Option<u16>, Option<String>) {
    let width = tail.strip_prefix('-').and_then(|rest| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let after = &rest[digits.len()..];
        let ends = after.is_empty() || after.starts_with("MIL");
        let after = after.strip_prefix("MIL").unwrap_or(after);
        (digits.len() == 3 && ends)
            .then(|| {
                digits
                    .parse::<u16>()
                    .ok()
                    .map(|mil| (mil, after.to_owned()))
            })
            .flatten()
    });
    let (width_mil, rest) = match width {
        Some((mil, rest)) => (Some(mil), rest),
        None => (None, tail.to_owned()),
    };
    let note = rest.trim_matches(|c| c == '-' || c == '_').to_owned();
    (width_mil, (!note.is_empty()).then_some(note))
}

/// The package of an entry without a suffix that still cannot sit in the
/// socket: in-system programming when the record has ICSP flags and no
/// pin count, otherwise unknown.
pub fn unnamed(pin_field: u8, icsp: u8) -> Package {
    Package {
        catalog: String::new(),
        family: if pin_field == 0 && icsp != 0 {
            PackageFamily::InSystem
        } else {
            PackageFamily::Unknown
        },
        name: None,
        pins: (pin_field > 0).then_some(pin_field),
        width_mil: None,
        note: None,
    }
}
