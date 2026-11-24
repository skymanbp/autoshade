//! The edit request's standing paragraphs: what each part of the answer may
//! name, and the scale of the numbers an expected look is stated in.

use super::{COLOR_GRADE_FIELDS, GLOBAL_CURVES, GLOBAL_SLIDERS, MASK_SLIDERS};
use crate::recipe::{GradeStrength, StrengthTier};

/// The vocabulary paragraph: what each part of the answer may name.
///
/// Lessons of the live runs of 2026-11-22/23 are written into it: an
/// `ai subject` is whatever the segmenter calls the main subject (a sign
/// WITH its poles, the road of a landscape) — the AREAS list gives its span;
/// an `ai object` is the thing the segmenter sees under the point — a
/// letter of a sign under a point on it, the panel with its poles under a
/// point on the panel — so the model gives more points across it (`also`),
/// and the engine keeps the body (`keep_body` in the edit session); the
/// swatch paints a flat patch when used heavily; in a sky the highlights are
/// the clouds (the road of 2026-11-23: the sky mask's Highlights -40 took the
/// clouds' lead over the blue from 5.8 to 2.8 L*); and a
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
object under the point ref_x, ref_y; frame coordinates 0..1, origin top-left - the segmenter takes the thing it \
sees under the point: on a letter of a sign, the letter alone; on the panel, the panel with what it stands on (its \
poles). Put ref_x, ref_y on the body of what you mean and give 2 to 4 more points across it in \"also\" \
([[x, y], ...]: the panel's corners, between the letters) - the segmenter takes the one thing holding them all; \
the engine keeps the body under the first point and drops parts joined to it by a narrow neck. \"also\" is [] for \
the sky, the subject and the rest), face, eyes or background (everything but the person); kind \"linear\" a gradient from \
zero_x, zero_y (no effect) to full_x, full_y (full effect, and everything beyond it to the frame's edge); kind \
\"radial\" an ellipse inside top/left/bottom/right with feather 0..1 (flipped = the outside) - then \"range\" \
null or a luminance/colour range that confines it (a luminance range in 0..1 of the brightness; a colour range's r, g, b \
in 0..255, with px, py a point of that colour), \"inverted\", \"exclude\" null or an area the selection \
leaves out (\"sky\" or \"subject\", cut by the same segmenter, or \"haze\" where it is listed), and \"set\" its adjustments \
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
glow, a dusk) is temperature, exposure and the highlights, which keep the surface's own shading. In a sky the \
clouds ARE its highlights: Highlights down presses them into the blue, thin and flat; to deepen the blue and keep \
the clouds, lower the blue's luminance (hsl.luminance.blue) or the sky's exposure and leave its Highlights near 0.\n\
- \"expect\": for each area above that your edits change, and each mask you add or change (by its name), how \
it should LOOK afterwards in the numbers the engine measures: L* at the five anchors, and (a*, b*) of its \
shadows, midtones and highlights. For an AREA give ABSOLUTE numbers: its line in THE AREAS above is what it \
measures NOW - start from it and move the numbers you mean to change. An area's look speaks only for the part of \
the area outside your masks, measured from the start numbers shown: if that part should stay as it is, the look \
repeats the start. For a MASK, whose pixels nobody has \
measured yet, give the CHANGE from what it measures now: \"L\" five changes in L* (+8 clearly brighter, -8 \
clearly darker, 0 as it is) and each (a*, b*) pair the change in a* and in b* (b* +10 clearly warmer, -10 \
clearly cooler; a* -10 clearly greener, +10 clearly more magenta). The engine renders your edits, MEASURES each \
area and mask, lays your change on a mask's measured start, and doses each edited control up or down until the \
result gets there - so state the look you really want, plainly, and IN THE DIRECTION YOUR CONTROLS PUSH IT: a \
mask you warm gets a positive b* change, an area you brighten a higher L*. A stated look that runs against your \
own controls for its region is not dosed toward: there the controls stand as you set them.",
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
no edge. A brief that asks for a change \"a little\", \"slightly\" or \"a touch\" still asks for one a viewer \
SEES at a glance beside the picture before: a change of 6 or more in L*, or 8 or more in a* or b*, where it is \
asked - under 3 reads as no change at all."
    )
}
