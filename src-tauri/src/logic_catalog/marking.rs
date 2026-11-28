//! Catalog names for the marking printed on a logic IC. The catalog leaves
//! out the maker prefix, logic family, and package suffix: `SN74LS148N` is
//! `74148`.

const FAMILIES: &[&str] = &[
    "", "ls", "s", "l", "h", "f", "als", "as", "c", "hc", "hct", "hcu", "ac", "act", "ahc", "ahct",
    "bct", "abt", "fct", "lv", "lvc", "lvt", "vhc", "vhct",
];

/// The catalog names a lowercase query could be the marking of. Empty when
/// it does not read as a 74-, 54-, 40-, or 45-series marking.
pub fn catalog_names(query: &str) -> Vec<String> {
    let marking: String = query
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let (prefix, rest) = split(&marking, |c| c.is_ascii_lowercase());
    if prefix.len() > 4 {
        return Vec::new();
    }
    let (series, after) = split(rest, |c| c.is_ascii_digit());
    let mut names = Vec::new();
    let part = if matches!(series, "74" | "54") {
        let (family, digits) = split(after, |c| c.is_ascii_lowercase());
        if !FAMILIES.contains(&family) {
            return names;
        }
        let (number, suffix) = split(digits, |c| c.is_ascii_digit());
        (number, suffix)
    } else if let Some(number) = series
        .strip_prefix("74")
        .or_else(|| series.strip_prefix("54"))
        .filter(|number| number.len() >= 2)
    {
        (number, after)
    } else if series.len() >= 4 && (series.starts_with("40") || series.starts_with("45")) {
        return if package_suffix(after) {
            vec![series.into()]
        } else {
            names
        };
    } else {
        return names;
    };
    let (number, suffix) = part;
    if !(2..=5).contains(&number.len()) || !package_suffix(suffix) {
        return names;
    }
    names.push(format!("74{number}"));
    // 74HC4017 and its like follow the 4000-series part.
    if number.len() >= 4 && (number.starts_with("40") || number.starts_with("45")) {
        names.push(number.into());
    }
    names
}

fn package_suffix(suffix: &str) -> bool {
    suffix.len() <= 6
        && suffix
            .chars()
            .next()
            .is_none_or(|first| first.is_ascii_lowercase())
        && suffix.chars().all(|c| c.is_ascii_alphanumeric())
}

fn split(text: &str, belongs: impl Fn(char) -> bool) -> (&str, &str) {
    text.split_at(text.find(|c| !belongs(c)).unwrap_or(text.len()))
}
