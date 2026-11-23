//! The edit request's standing paragraphs: what each part of the answer may
//! name, and the scale of the numbers an expected look is stated in.

use super::{COLOR_GRADE_FIELDS, GLOBAL_CURVES, GLOBAL_SLIDERS, MASK_SLIDERS};
use crate::recipe::{GradeStrength, StrengthTier};

/// The vocabulary paragraph: what each part of the answer may name.
///
/// Lessons of the live runs of 2026-11-22/23 are written into it: an
/// `ai subject` is whatever the segmenter calls the main subject (a sign
/// WITH its poles, the road of a landscape) — the AREAS list gives its span;
/// an `ai object` is the whole thing the segmenter sees under the point,
/// poles included, and the engine keeps the body (`keep_body` in the edit
/// session); the swatch paints a flat patch when used heavily; and a
/// luminance range reads the picture as the other edits leave it, so a land
/// mask that leans on one to stay off the sky takes the sky in once the sky
/// is darkened — `exclude` leaves the sky out by the sky's own selection.
pub(super) fn vocabulary() -> String {
    let sliders: Vec<String> = GLOBAL_SLIDERS
        .iter()
        .map(|n| match crate::advisor::catalogue::global_control(n) {
            Some(c) => format!("{n} ({})", c.spec()),
            None => n.to_string(),
        })
        .collect();
    let mask_sliders: Vec<String> = MASK_SLIDERS
        .iter()
        .map(|n| match crate::advisor::catalogue::LOCAL_CONTROLS.iter().find(|c| c.name == *n) {
            Some(c) => format!("{n} ({})", c.spec()),
            None => n.to_string(),
        })
        .collect();
    format!(
        "WHAT YOU ANSWER - EDITS to the controls listed above, relative to them. Every control you do not \
mention stays exactly as it is.\n\
- \"global\": the global controls you set, each {{\"control\", \"value\"}} with the NEW value (not a change): \
{}; hsl.<hue|saturation|luminance>.<red|orange|yellow|green|aqua|blue|purple|magenta> (-100..100); \
color_grade.<{}> (hues 0..360, the rest -100..100).\n\
- \"curves\": a point curve you replace whole, {{\"curve\": one of {}, \"points\": [{{\"input\", \"output\"}}, ...] \
0..255}}.\n\
- \"masks\": local adjustments. op \"add\" makes a new one: \"name\" (short, unique), \"mask\" its selection - \
kind \"ai\" with what = sky (the area \"sky\" above), subject (EXACTLY the area \"subject\" above, where one is \
listed - mind its span: it may hold more than the thing you mean, a sign together with its poles), object (the \
object under the point ref_x, ref_y; frame coordinates 0..1, origin top-left - the segmenter takes the WHOLE \
thing it sees under the point, with what it stands on (a sign with its poles); the engine keeps the body under the \
point and drops parts joined to it by a narrow neck, so put the point on the body of what you mean), face, eyes or background (everything but the person); kind \"linear\" a gradient from \
zero_x, zero_y (no effect) to full_x, full_y (full effect, and everything beyond it to the frame's edge); kind \
\"radial\" an ellipse inside top/left/bottom/right with feather 0..1 (flipped = the outside) - then \"range\" \
null or a luminance/colour range that confines it, \"inverted\", \"exclude\" null or an area the selection \
leaves out (\"sky\" or \"subject\", cut by the same segmenter), and \"set\" its adjustments \
[{{\"control\", \"value\"}}] from: {}; \"curve\" null or its point curve. A range reads the picture AS YOUR \
OTHER EDITS LEAVE IT: a sky you darken falls into a luminance range meant for the land below it - to keep a \
mask on the land off the sky, exclude the sky. A gradient band takes in EVERYTHING across it - the rock, the \
haze behind it, the land below - and its Color swatch paints all of it one hue: light meant for one surface goes \
on a selection of that surface (an object at a point on it). op \"change\" alters a mask listed above by its exact name: \
\"mask\" null keeps its selection, \"set\" only the adjustments that change. op \"remove\" deletes one. When a \
clause of the brief is bound to a PLACE or an OBJECT - \"only the far mesas\", \"the sign\", \"the left \
foreground\" - that change goes on a MASK selecting exactly that, never on the globals; a mood that belongs to \
the whole picture goes on the globals. A colour a surface does not have (a red on a faded grey-brown sign) \
comes from the mask's Color swatch, toning_hue with toning_amount; saturation and hue only scale or turn the \
colour it already has. The swatch adds the SAME colour to every pixel it covers, shadows and highlights alike: a \
little of it tints, a lot of it paints a flat patch with a cut-out edge. Light that falls on a surface (a last \
glow, a dusk) is temperature, exposure and the highlights, which keep the surface's own shading.\n\
- \"expect\": for each area above that your edits change, and each mask you add or change (by its name), how \
it should LOOK afterwards in the same numbers (L* at the five anchors; (a*, b*) of its shadows, midtones and \
highlights). The engine renders your edits, MEASURES each area and mask, and doses each edited control up or \
down until the result reaches these numbers - so state the look you really want, plainly.",
        sliders.join(", "),
        COLOR_GRADE_FIELDS.join("|"),
        GLOBAL_CURVES.join(", "),
        mask_sliders.join(", "),
    )
}

/// The scale of the (a*, b*) numbers, and what the strength asks of them.
///
/// A model states CIELAB looks timidly: the blue-hour canyon of 2026-11-22
/// asked for "deep blue shadows" and stated a ground the dose reached at
/// 97 % — which the judge then saw as slate grey, because the stated chroma
/// was that of a grey. The chroma bands are the CIE76 lengths of (a*, b*) as
/// the areas of finished photographs measure: a neutral grey under 5, a tint
/// such as morning light 8-15, a named colour such as a dusk blue or golden
/// light 20-35, paint or neon 40 and more.
pub(super) fn scale(strength: GradeStrength) -> String {
    let named = match strength.tier() {
        StrengthTier::Restrained => "at least a clear tint (chroma 12 or more)",
        StrengthTier::Balanced => "a named colour (chroma 20 or more)",
        StrengthTier::Committed => "a strong colour (chroma 28 or more)",
    };
    format!(
        "THE SCALE OF THE NUMBERS. Chroma is the length of (a*, b*): under 5 reads as grey, 8-15 as a tint (a cool \
morning, a warm afternoon), 20-35 as a named colour (a deep dusk blue, golden light, a red sign), 40 and more as \
paint or neon. b* -20 is a clear blue, b* +30 a clear gold; a* +30 a clear red. A colour the brief names must \
reach that colour's chroma in the area or mask it names - at this strength {named} - and a DEEP colour is darker \
AND more chromatic, never greyer: lowering an area's chroma is the opposite of deepening its colour. A MASK's look \
stays within what light could do to that surface beside what surrounds it: a local change far beyond its \
neighbourhood's reads as a cut-out, and the engine holds a mask whose edit leaves a step where the picture has \
no edge."
    )
}
