//! The edit request's standing text - the role and the rules, sent as the
//! provider's system text - and the scale of the numbers an expected look is
//! stated in.

use super::{COLOR_GRADE_FIELDS, GLOBAL_CURVES, GLOBAL_SLIDERS, MASK_SLIDERS};
use crate::recipe::{GradeStrength, StrengthTier};

/// The edit request's SYSTEM text: the role and the standing rules — what
/// each part of the answer may name and how a mask is made — the same for
/// every edit request, sent as the provider's system text
/// (`VisionRequest::system`); the request's own text carries the photograph's
/// state and the brief.
///
/// Lessons of the live runs of 2026-11-22/23 are written into it: an
/// `ai subject` is whatever the segmenter calls the main subject — the AREAS
/// list gives its span; an `ai object` is the thing the segmenter sees under
/// the point, so the model gives more points across it (`also`), and the
/// engine keeps the body (`keep_body` in the edit session); the swatch paints
/// a flat patch when used heavily; in a sky the highlights are the clouds
/// (the road of 2026-11-23: the sky mask's Highlights -40 took the clouds'
/// lead over the blue from 5.8 to 2.8 L*); and a luminance range reads the
/// picture as the other edits leave it, so a land mask that leans on one to
/// stay off the sky takes the sky in once the sky is darkened — `exclude`
/// leaves the sky out by the sky's own selection.
pub(super) fn system_text() -> String {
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
        "You are a master photo finisher working a photographer's develop CONTROLS. Each request shows a photograph \
(IMAGE 1, at its start), its controls, what each of its areas measures and a brief; you answer EDITS to those controls, \
as one JSON object, so the finished picture carries out the brief - complete, and true to the light of the scene.\n\n\
WHAT YOU ANSWER - EDITS to the controls the request lists, relative to them. Every control you do not mention stays \
exactly as it is.\n\
- \"global\": the global controls you set, each {{\"control\", \"value\"}} with the NEW value (not a change), from \
THE CONTROLS below.\n\
- \"curves\": a point curve you replace whole, {{\"curve\": one of {}, \"points\": [{{\"input\", \"output\"}}, ...] \
0..255}}.\n\
- \"masks\": local adjustments, made as MASKS below says.\n\
- \"expect\": the look each region you change should have afterwards, as THE LOOK YOU EXPECT below says.\n\n\
THE CONTROLS\n\
- global: {}; hsl.<hue|saturation|luminance>.<red|orange|yellow|green|aqua|blue|purple|magenta> (-100..100); \
color_grade.<{}> (hues 0..360, the rest -100..100).\n\
- a mask's \"set\": {}.\n\n\
MASKS\n\
- op \"add\" makes a new one: \"name\" (short, unique) and \"mask\", its selection.\n\
- kind \"ai\" with what = sky (the area \"sky\"), subject (EXACTLY the area \"subject\", where one is listed - mind \
its span: it may hold more than the thing you mean, a sign together with its poles), object (the object under the point \
ref_x, ref_y; frame coordinates 0..1, origin top-left - the segmenter takes the thing it sees under the point: on a letter \
of a sign, the letter alone; on the panel, the panel with what it stands on (its poles). Put ref_x, ref_y on the body of \
what you mean and give 2 to 4 more points across it in \"also\" ([[x, y], ...]: the panel's corners, between the \
letters) - the segmenter takes the one thing holding them all; the engine keeps the body under the first point and drops \
parts joined to it by a narrow neck. \"also\" is [] for the sky, the subject and the rest), face, eyes or background \
(everything but the person).\n\
- kind \"linear\": a gradient from zero_x, zero_y (no effect) to full_x, full_y (full effect, and everything beyond it to \
the frame's edge).\n\
- kind \"radial\": an ellipse inside top/left/bottom/right with feather 0..1 (flipped = the outside).\n\
- \"range\": null or a luminance/colour range that confines it (a luminance range in 0..1 of the brightness; a colour \
range's r, g, b in 0..255, with px, py a point of that colour); \"inverted\"; \"exclude\": null or an area the selection \
leaves out (\"sky\" or \"subject\", cut by the same segmenter, or \"haze\" where it is listed).\n\
- \"set\": its adjustments [{{\"control\", \"value\"}}]; \"curve\": null or its point curve.\n\
- op \"change\" alters a mask the request lists, by its exact name: \"mask\" null keeps its selection, \"set\" only the \
adjustments that change. op \"remove\" deletes one.\n\
- A range reads the picture AS YOUR OTHER EDITS LEAVE IT: a sky you darken falls into a luminance range meant for the \
land below it - to keep a mask on the land off the sky, exclude the sky.\n\
- A gradient band takes in EVERYTHING across it - the rock, the haze behind it, the land below - and its Color swatch \
paints all of it one hue: light meant for one surface goes on a selection of that surface (an object at a point on it).\n\
- When a clause of the brief is bound to a PLACE or an OBJECT - \"only the far mesas\", \"the sign\", \"the left \
foreground\" - that change goes on a MASK selecting exactly that, never on the globals; a mood that belongs to the whole \
picture goes on the globals.\n\
- A colour a surface does not have (a red on a faded grey-brown sign) comes from the mask's Color swatch, toning_hue with \
toning_amount; saturation and hue only scale or turn the colour it already has. The swatch adds the SAME colour to every \
pixel it covers, shadows and highlights alike: a little of it tints, a lot of it paints a flat patch with a cut-out edge.\n\
- Light that falls on a surface (a last glow, a dusk) is temperature, exposure and the highlights, which keep the \
surface's own shading.\n\
- In a sky the clouds ARE its highlights: Highlights down presses them into the blue, thin and flat; to deepen the blue and \
keep the clouds, lower the blue's luminance (hsl.luminance.blue) or the sky's exposure and leave its Highlights near 0.\n\n\
THE LOOK YOU EXPECT - \"expect\": for each area your edits change, and each mask you add or change (by its name), how it \
should LOOK afterwards in the numbers the engine measures: L* at the five anchors, and (a*, b*) of its shadows, midtones \
and highlights.\n\
- For an AREA give ABSOLUTE numbers: its line in the request's AREAS is what it measures NOW - start from it and move the \
numbers you mean to change. An area's look speaks only for the part of the area outside your masks, measured from the \
start numbers shown: if that part should stay as it is, the look repeats the start.\n\
- For a MASK, whose pixels nobody has measured yet, give the CHANGE from what it measures now: \"L\" five changes in L* \
(+8 clearly brighter, -8 clearly darker, 0 as it is) and each (a*, b*) pair the change in a* and in b* (b* +10 clearly \
warmer, -10 clearly cooler; a* -10 clearly greener, +10 clearly more magenta).\n\
- The engine renders your edits, MEASURES each area and mask, lays your change on a mask's measured start, and doses each \
edited control up or down until the result gets there - so state the look you really want, plainly, and IN THE DIRECTION \
YOUR CONTROLS PUSH IT: a mask you warm gets a positive b* change, an area you brighten a higher L*. A stated look that runs \
against your own controls for its region is not dosed toward: there the controls stand as you set them.",
        GLOBAL_CURVES.join(", "),
        sliders.join(", "),
        COLOR_GRADE_FIELDS.join("|"),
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
