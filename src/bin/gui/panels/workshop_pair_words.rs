//! The Workshop's two-photo lines in the user's language (phase 2): each
//! area, each pair step, each fit, each refusal of the pair blocks and each
//! line the program says itself after a measure or a composite — the
//! window's twin of `workshop::english` for the phase-2 keys. Every line is
//! built from the reports' numbers, never from the model's words.

use crate::panels::workshop_pair::upper;
use crate::*;
use autoshade::pair::{AlignReport, Area, Refusal, Tier};
use autoshade::rationale::Note;
use autoshade::workshop::{self as ws, keys, Step};

/// An area as the user reads it.
pub(crate) fn area_words(lang: Lang, area: &str) -> &'static str {
    match area {
        "all" => tr(lang, "the whole frame"),
        "sky" => tr(lang, "the sky"),
        "ground" => tr(lang, "the ground"),
        "subject" => tr(lang, "the subject"),
        "box" => tr(lang, "the box you drew"),
        _ => tr(lang, "that area"),
    }
}

/// A `measure` or `composite` in plain words, for its progress line and
/// the plan card.
pub(crate) fn pair_step_words(lang: Lang, step: &Step) -> String {
    match step {
        Step::Measure { other, areas } => {
            let areas: Vec<&str> = areas.iter().map(|a| area_words(lang, a.name())).collect();
            trf(lang, "Measure how photo {other} lines up with this one: {areas}", &[("other", &upper(other)), ("areas", &areas.join(tr(lang, ", ")))])
        }
        Step::Composite { other, area, light, grain, dehaze, fill } => {
            let mut with = Vec::new();
            for (on, what) in [(*light, tr(lang, "its light matched")), (*grain, tr(lang, "its grain matched")), (*dehaze, tr(lang, "its haze taken off"))] {
                if on {
                    with.push(what);
                }
            }
            let mut put = trf(lang, "Put {area} of photo {other} into this photo, as a new version card", &[("area", area_words(lang, area.name())), ("other", &upper(other))]);
            if !fill.is_empty() {
                let photos: Vec<String> = fill.iter().map(|f| upper(f)).collect();
                put = trf(lang, "{put}, filling where it does not reach from photo {photos}", &[("put", &put), ("photos", &photos.join(tr(lang, ", ")))]);
            }
            if with.is_empty() { put } else { trf(lang, "{put} ({with})", &[("put", &put), ("with", &with.join(tr(lang, ", ")))]) }
        }
        _ => step.name().to_string(),
    }
}

/// Each area's fit in words, in `lang` (English is the note's own argument,
/// the words the planner reads).
pub(crate) fn fits_words(lang: Lang, align: &AlignReport) -> String {
    align
        .regions
        .iter()
        .map(|r| {
            let area = area_words(lang, r.area.name());
            let off = if r.err_px.is_finite() { trf(lang, " ({px} px off)", &[("px", &format!("{:.1}", r.err_px))]) } else { String::new() };
            match r.tier {
                Tier::Pixel => trf(lang, "{area} lines up pixel for pixel{off}", &[("area", area), ("off", &off)]),
                Tier::Outline => trf(lang, "{area} lines up in outline only{off}", &[("area", area), ("off", &off)]),
                Tier::None => trf(lang, "{area} does not line up", &[("area", area)]),
            }
        })
        .collect::<Vec<_>>()
        .join(tr(lang, ", "))
}

/// A pair block's no in the user's words.
pub(crate) fn refusal_words(lang: Lang, r: &Refusal) -> String {
    let area = |a: &Area| area_words(lang, a.name());
    let pct = |share: &f32| format!("{:.0}", share * 100.0);
    match r {
        Refusal::OtherNotOnBench { other } => trf(lang, "photo {other} is not on the bench", &[("other", other)]),
        Refusal::OtherIsCanvas { other } => trf(lang, "photo {other} is the photo on the canvas itself", &[("other", other)]),
        Refusal::NoBox => tr(lang, "no box is drawn on the photo").into(),
        Refusal::NoSegmenter { area: a } => trf(lang, "{area} needs the AI area finder, and it is not available", &[("area", area(a))]),
        Refusal::SegmenterFailed { area: a, why } => trf(lang, "the AI area finder could not find {area}: {why}", &[("area", area(a)), ("why", why)]),
        Refusal::TooSmall { area: a, .. } => trf(lang, "{area} covers under 1 % of the frame", &[("area", area(a))]),
        Refusal::NoBorder { area: a } => trf(lang, "the edge of {area} cannot be placed on the other photo", &[("area", area(a))]),
        Refusal::NoOverlap { share } => trf(lang, "the other photo covers only {pct} % of this one", &[("pct", &pct(share))]),
        Refusal::NoSky { .. } => tr(lang, "this photo has no sky reaching its top edge, and the alignment hangs on the skyline").into(),
        Refusal::SearchEdge { .. } => tr(lang, "the two skylines match best at the edge of what was tried, so the match cannot be trusted").into(),
        Refusal::SkylinesUnlike { similarity } => {
            trf(lang, "the two skylines do not have the same shape (similarity {sim}, at least 0.80 needed)", &[("sim", &format!("{similarity:.2}"))])
        }
        Refusal::SkylineAmbiguous { .. } => tr(lang, "the skyline fits in more than one place").into(),
        Refusal::SkylineOverlap { share } => trf(lang, "the two skylines overlap over only {pct} % of this photo's width", &[("pct", &pct(share))]),
        Refusal::FewTiles { good } => trf(lang, "only {good} places along the skyline could be matched (at least 12 needed)", &[("good", &good.to_string())]),
        Refusal::NoMemory { need_mb, free_mb } => {
            trf(lang, "the composite needs about {need} MB of memory and only {free} MB is free", &[("need", &need_mb.to_string()), ("free", &free_mb.to_string())])
        }
        Refusal::NotSameSize { a, b } => trf(
            lang,
            "the photos differ in size ({a} and {b}), and a stack needs one framing",
            &[("a", &format!("{} x {}", a.0, a.1)), ("b", &format!("{} x {}", b.0, b.1))],
        ),
        Refusal::NotSameLens => tr(lang, "the photos are not in one lens frame, and a stack needs one").into(),
        Refusal::Unreadable { photo, why } => trf(lang, "photo {photo} could not be read: {why}", &[("photo", photo), ("why", why)]),
        Refusal::Cancelled => tr(lang, "stopped").into(),
    }
}

/// The two-photo notes in the app's language — `note_text`'s arms for the
/// phase-2 keys, the window's twin of [`ws::english`]. Any other key is the
/// library's English.
pub(crate) fn pair_note_text(lang: Lang, n: &Note) -> String {
    let a = |k: &str| n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
    let area = area_words(lang, a("area"));
    let three = [("other", a("other")), ("area", area), ("share", a("share"))];
    match n.key {
        keys::PAIR_MEASURED => {
            let regions = n.args.iter().find(|(k, _)| *k == "shown").map_or(a("regions"), |(_, v)| v.as_str());
            trf(lang, "Measured photo {other} on this one: {regions}; the exposures differ by {ev} EV.", &[("other", a("other")), ("regions", regions), ("ev", a("ev"))])
        }
        keys::PAIR_NO_TEXTURE => trf(lang, "In photo {other}, {area} does not line up pixel for pixel, so its detail cannot be borrowed; it can only be put in whole.", &three),
        keys::CANNOT_VIEWPOINT => trf(lang, "About {share} % of {area} is seen from another viewpoint in photo {other}: the same detail sits about {px} px away there; no step can undo that.", &[("other", a("other")), ("area", area), ("share", a("share")), ("px", a("px"))]),
        keys::PAIR_OTHER_DETAIL => trf(lang, "About {share} % of {area} shows different detail in photo {other}: no nearby shift matches it.", &three),
        keys::PAIR_NO_DETAIL => trf(lang, "About {share} % of {area} has too little detail above the noise to compare the two photos there.", &three),
        keys::CANNOT_LIGHT => trf(lang, "About {share} % of {area} is lit differently in photo {other}; matching the light cannot fully fix that.", &three),
        keys::PAIR_UNCOVERED => trf(lang, "{share} % of {area} lies outside photo {other} and keeps this photo's pixels.", &three),
        keys::COMPOSITED => trf(
            lang,
            "Put {area} of photo {other} into a new card, \"{card}\" ({share} % of the frame).",
            &[("area", area), ("other", a("other")), ("card", a("card")), ("share", a("share"))],
        ),
        keys::GRAIN_MATCHED => trf(lang, "The grain of {area} now matches its surroundings ({before}x before, {after}x after).", &[("area", area), ("before", a("before")), ("after", a("after"))]),
        keys::DEHAZED => trf(lang, "Haze taken off {area}: {removed} % of full light removed.", &[("area", area), ("removed", a("removed"))]),
        keys::PAIR_SKYLINE_ESTIMATED => {
            trf(lang, "Along {share} % of the skyline there was nothing to measure the fit on, so the position there is estimated.", &[("share", a("share"))])
        }
        keys::HAZE_LEFT => trf(lang, "{share} % of the haze found on {area} was left in place: taking off more would bring out noise.", &[("share", a("share")), ("area", area)]),
        keys::NO_HAZE => trf(lang, "No haze was found on {area}, so none was taken off.", &[("area", area)]),
        keys::FACES_KEPT_HAZE if ws::one(a("faces")) => trf(lang, "No haze was taken off {faces} steep face: its colours gave no clear measure of it.", &[("faces", a("faces"))]),
        keys::FACES_KEPT_HAZE => trf(lang, "No haze was taken off {faces} steep faces: their colours gave no clear measure of it.", &[("faces", a("faces"))]),
        keys::HAZE_NO_SKY => tr(lang, "The haze was not taken off: this photo has no sky to read its colour from.").into(),
        keys::HAZE_NO_HORIZON_SKY => trf(lang, "The haze was not taken off: photo {other} shows no sky just above the horizon to read its colour from.", &[("other", a("other"))]),
        keys::HAZE_FEW_ROWS if ws::one(a("rows")) => trf(lang, "The haze was not taken off: only {rows} row of ground could be measured, and it takes 3.", &[("rows", a("rows"))]),
        keys::HAZE_FEW_ROWS => trf(lang, "The haze was not taken off: only {rows} rows of ground could be measured, and it takes 3.", &[("rows", a("rows"))]),
        keys::HAZE_POOR_FIT => {
            trf(lang, "The haze was not taken off: the ground does not fade with distance the way haze does (misfit {misfit}, at most 0.05).", &[("misfit", a("misfit"))])
        }
        keys::HAZE_FIT_AT_EDGE => tr(lang, "The haze was not taken off: its measure of the ground ran to the end of the range it tries, so it cannot be trusted.").into(),
        keys::LIGHT_ONE_RATIO => trf(
            lang,
            "The light of {area} was matched with one ratio per colour: a finer match did no better on the parts held back to test it ({flat} against {best}).",
            &[("area", area), ("flat", a("flat")), ("best", a("best"))],
        ),
        keys::LIGHT_ONE_RATIO_SMALL => trf(
            lang,
            "The light of {area} was matched with one ratio per colour: at {share} % of the frame it is too small to test a finer match.",
            &[("area", area), ("share", a("share"))],
        ),
        keys::LIGHTS_KEPT_OUT if ws::one(a("count")) => trf(lang, "{count} light of this photo was kept out of the light match.", &[("count", a("count"))]),
        keys::LIGHTS_KEPT_OUT => trf(lang, "{count} lights of this photo were kept out of the light match.", &[("count", a("count"))]),
        keys::PAIR_FILL_USED => trf(lang, "Photo {photo} filled {share} % of the frame where photo {other} does not reach; where the two overlap they sit {joined} px apart in the median.", &[("photo", a("photo")), ("other", a("other")), ("share", a("share")), ("joined", a("joined"))]),
        keys::PAIR_FILL_LEFT_OUT => trf(lang, "Photo {photo} was left out of the fill: {why}.", &[("photo", a("photo")), ("why", a("shown_why"))]),
        _ => ws::english(n),
    }
}
