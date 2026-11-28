//! The bundled logic IC catalog: the vendored `logicic.xml` with BurnKit's
//! generated 74-series profiles (`tools/logic-profiles`) ahead of it. The
//! library takes the first entry of a name, so a profile with a vendored
//! name replaces that entry.

pub mod marking;
#[cfg(test)]
mod tests;

use std::{
    io::{Read, Write},
    sync::LazyLock,
};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use minipro_core::{
    database::{DatabasePaths, DbSource},
    error::MiniproError,
};

static VENDORED: &[u8] = include_bytes!("../../vendor/minipro-core/embedded/logicic.xml.gz");
static PROFILES: &str = include_str!("profiles.xml");
const SECTION: &str = r#"<database type="LOGIC">"#;

static MERGED: LazyLock<&'static [u8]> = LazyLock::new(|| {
    let mut vendored = String::new();
    GzDecoder::new(VENDORED)
        .read_to_string(&mut vendored)
        .expect("the bundled logic catalog is valid gzip");
    let start = vendored
        .find(SECTION)
        .expect("the bundled logic catalog has a logic section")
        + SECTION.len();
    let mut merged = GzEncoder::new(Vec::new(), Compression::fast());
    for part in [&vendored[..start], "\n", PROFILES, &vendored[start..]] {
        merged
            .write_all(part.as_bytes())
            .expect("writing to memory succeeds");
    }
    merged.finish().expect("writing to memory succeeds").leak()
});

pub fn bundled() -> DbSource {
    DbSource::Embedded(*MERGED)
}

/// The library's database paths. A logic catalog on disk still wins over
/// the bundled one.
pub fn resolve_paths() -> Result<DatabasePaths, MiniproError> {
    let mut paths = DatabasePaths::resolve(None, None, None)?;
    if matches!(paths.logicic, DbSource::Embedded(_)) {
        paths.logicic = bundled();
    }
    Ok(paths)
}
