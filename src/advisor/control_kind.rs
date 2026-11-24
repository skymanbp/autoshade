//! The KIND of each control the AI edit sets and each tool the engine
//! brings — the one table the edit's rules read (beside [`super::catalogue`],
//! which names the controls).
//!
//! A control's kind is what it is FOR: a tone control (exposure, contrast,
//! the highlights to the blacks, a tone curve) sets a region's lightness, a
//! colour control (white balance, saturation, the Color swatch, a colour
//! curve, the HSL and colour-grade fields) its colour, a detail control
//! (clarity, texture, dehaze, sharpening, noise reduction) its local
//! contrast and is never dosed. A control moves the other kind too — a lift
//! of the shadows turns dusk shadows blue, a white balance moves lightness a
//! little — and that move is a BY-PRODUCT: nothing the reply asked for.
//!
//! Read by the dose (`pipeline::dose::tool_answers`, the reply's knobs
//! against the by-products the tools correct) and by the edit's laying
//! (the global tone tools, the surface-colour test of
//! `keep_shapes_off_cuts`). It never says which WAY a control moves a
//! region: that is measured (`pipeline::edit::measured_push`).

/// What a control is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Lightness: the five L* anchors of a region.
    Tone,
    /// Colour: the a* b* of a region's three bands.
    Colour,
    /// Local contrast; never dosed, no number of a region is its purpose.
    Detail,
}

/// Every control by key (a recipe field, a mask adjustment, or the family
/// of a nested one: `hsl.*`, `color_grade.*`), and its kind. The engine's
/// tools (`edit_apply::MASK_TOOLS`) are controls of this table too.
pub const KINDS: [(&str, Kind); 28] = [
    ("exposure_ev", Kind::Tone),
    ("contrast", Kind::Tone),
    ("highlights", Kind::Tone),
    ("shadows", Kind::Tone),
    ("whites", Kind::Tone),
    ("blacks", Kind::Tone),
    ("tone_curve", Kind::Tone),
    ("main_curve", Kind::Tone),
    ("base_curve", Kind::Tone),
    ("temperature_k", Kind::Colour),
    ("temperature", Kind::Colour),
    ("tint", Kind::Colour),
    ("vibrance", Kind::Colour),
    ("saturation", Kind::Colour),
    ("hue", Kind::Colour),
    ("toning_hue", Kind::Colour),
    ("toning_amount", Kind::Colour),
    ("red_curve", Kind::Colour),
    ("green_curve", Kind::Colour),
    ("blue_curve", Kind::Colour),
    ("hsl", Kind::Colour),
    ("color_grade", Kind::Colour),
    ("point_colors", Kind::Colour),
    ("clarity", Kind::Detail),
    ("texture", Kind::Detail),
    ("dehaze", Kind::Detail),
    ("sharpening", Kind::Detail),
    ("noise_reduction", Kind::Detail),
];

/// The kind of control `key` (its family for a nested key), `None` for a
/// control the table does not name — read as both kinds where it matters.
pub fn kind_of(key: &str) -> Option<Kind> {
    let family = key.split('.').next().unwrap_or(key);
    KINDS.iter().find(|(k, _)| *k == family).map(|(_, kind)| *kind)
}

/// The kind of number `j` of a region's eleven: the five L* anchors are
/// tone, the bands' a* b* colour.
pub fn kind_of_number(j: usize) -> Kind {
    if j < 5 { Kind::Tone } else { Kind::Colour }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The controls resolve to their kind, a nested key to its family's;
    /// the numbers split tone and colour at the bands.
    ///
    /// MUTATION: give `saturation` the tone kind — the colour assertion goes
    /// red.
    #[test]
    fn every_control_resolves_to_its_kind() {
        assert_eq!(kind_of("hsl.saturation"), Some(Kind::Colour));
        assert_eq!(kind_of("color_grade.shadow_sat"), Some(Kind::Colour));
        assert_eq!(["saturation", "temperature", "tint", "toning_amount"].map(kind_of), [Some(Kind::Colour); 4]);
        assert_eq!(["exposure_ev", "contrast", "shadows", "main_curve"].map(kind_of), [Some(Kind::Tone); 4]);
        assert_eq!((kind_of_number(4), kind_of_number(5)), (Kind::Tone, Kind::Colour));
    }
}
