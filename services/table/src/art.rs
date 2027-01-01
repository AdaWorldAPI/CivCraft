//! The sheets of CivCraft's own tileset, made by `scripts/table-art.py`. A browser asks for each
//! of them once and keeps it: the address changes with what is in them.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::OnceLock;

macro_rules! sheets {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../art/", $name, ".webp")).as_slice())),*]
    };
}

const SHEETS: &[(&str, &[u8])] = sheets! {
    "cities"
    "desert-grass-coast"
    "desert-grass-plains"
    "desert-plains-coast"
    "floodplains"
    "grass-coast"
    "hills"
    "hills-forest"
    "hills-jungle"
    "hills-plains"
    "icons"
    "irrigation"
    "irrigation-desert"
    "irrigation-plains"
    "irrigation-tundra"
    "leaders"
    "marsh"
    "mountains"
    "mountains-forest"
    "mountains-jungle"
    "mountains-snow"
    "ocean"
    "parchment"
    "plains-grass-coast"
    "resources"
    "river-delta"
    "river-mountain"
    "sea"
    "tundra-grass-coast"
    "units-0"
    "units-1"
    "units-10"
    "units-11"
    "units-12"
    "units-13"
    "units-14"
    "units-15"
    "units-2"
    "units-3"
    "units-4"
    "units-5"
    "units-6"
    "units-7"
    "units-8"
    "units-9"
    "vegetation"
    "vegetation-plains"
    "vegetation-tundra"
    "volcano"
    "volcano-forest"
    "volcano-jungle"
    "volcano-snow"
    "water"
};

/// The sheet that `path` names, as in `/art/hills.webp`.
#[must_use]
pub fn sheet(path: &str) -> Option<&'static [u8]> {
    let name = path.strip_prefix("/art/")?.strip_suffix(".webp")?;
    let found = SHEETS.iter().find(|(known, _)| *known == name);
    found.map(|(_, bytes)| *bytes)
}

/// Another one for other sheets.
#[must_use]
pub fn version() -> u64 {
    static VERSION: OnceLock<u64> = OnceLock::new();
    *VERSION.get_or_init(|| {
        let mut hasher = DefaultHasher::new();
        SHEETS.hash(&mut hasher);
        hasher.finish()
    })
}
