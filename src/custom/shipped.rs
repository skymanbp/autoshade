//! The plug-ins that come with the program: written modules like any other,
//! read from files built into it (`src/custom/shipped/<name>.json`: the module
//! and its presets). Their words are the window's i18n keys. A module the
//! photographer saves under one of these names stands in its place, and
//! deleting that one brings the program's back.

use std::sync::LazyLock;

use serde::Deserialize;

use super::presets::Preset;
use super::Module;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shipped {
    module: Module,
    presets: Vec<Preset>,
}

static ALL: LazyLock<Vec<Shipped>> = LazyLock::new(|| {
    [include_str!("shipped/highlight-bloom.json"), include_str!("shipped/light-beams.json"), include_str!("shipped/star-streaks.json")]
        .into_iter()
        .map(|text| {
            let mut s: Shipped = serde_json::from_str(text).expect("a file built into the program, read by a test");
            s.presets.iter_mut().for_each(|p| p.fixed = true);
            s
        })
        .collect()
});

/// Every one of them, by name.
pub fn all() -> impl Iterator<Item = &'static Module> {
    ALL.iter().map(|s| &s.module)
}

/// The one named `name`.
pub fn find(name: &str) -> Option<&'static Module> {
    all().find(|m| m.name == name)
}

/// Whether `m` is the program's own, not one saved in its place.
pub fn is(m: &Module) -> bool {
    find(&m.name) == Some(m)
}

/// The presets the plug-in `name` comes with.
pub fn presets(name: &str) -> &'static [Preset] {
    ALL.iter().find(|s| s.module.name == name).map_or(&[], |s| &s.presets)
}
