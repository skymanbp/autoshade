//! PLACES: the extra areas a look statement may define for a clause bound to
//! a place or an object ("warm light only on the far mesas", "make the sign
//! redder"), which no tonal zone of sky / ground / subject can express — a
//! "ground highlights warmer" move warms every bright ground pixel everywhere.
//!
//! A place is cut LOCALLY by a selector the app already has the means for:
//! the object under a point (the segmenter's `object` target, as a
//! `kind=ai what=object` mask uses it), a linear band, or an ellipse —
//! optionally intersected with the sky or the ground. Its change is RELATIVE
//! (ΔL* per tonal anchor, Δ(a*, b*) per tonal zone): the model names the
//! place in the same answer that moves it, before any number of it could be
//! measured, so it says how far to move it, and the engine measures the cut
//! area and turns the change into the absolute look `look::moved` applies.
//!
//! Pure: parsing, validation, the geometric weights and the conversion. The
//! object cut is the caller's (`pipeline::statement`).

use serde_json::{json, Value};

use super::look::{AreaLook, AreaStatement};
use super::BoundedUntrustedText;

/// At most this many places per statement; more are dropped with a note.
pub const MAX_PLACES: usize = 3;
/// The bound on a place's name (untrusted model text).
const NAME_MAX_BYTES: usize = 48;
/// The bound on one relative change, in L* or in a*/b*: a place is moved
/// boldly but not past a believable colour.
pub const MAX_CHANGE: f32 = 40.0;
/// The narrowest band and the smallest ellipse radius, as a fraction of the
/// frame: under it a selector selects next to nothing.
pub const MIN_EXTENT: f32 = 0.02;
/// A cut place under this share of the frame selected nothing and is dropped.
pub const MIN_PLACE_SHARE: f64 = 0.002;
/// The band's default feather (a fraction of the frame) and the ellipse's
/// (a fraction of its radius) when the model gives none.
const BAND_FEATHER: f32 = 0.05;
const RADIAL_FEATHER: f32 = 0.3;

/// Which way a band runs: `Vertical` spans a range of heights (from the top),
/// `Horizontal` a range of widths (from the left).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Vertical,
    Horizontal,
}

/// How a place is cut. All coordinates are fractions of the frame, origin
/// top-left.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Selector {
    /// The object under the point, cut by the local segmenter.
    Object { x: f32, y: f32 },
    /// Everything between `from` and `to` along the axis, ramping out over
    /// `feather` beyond each edge.
    Band { axis: Axis, from: f32, to: f32, feather: f32 },
    /// An ellipse with radii `rx` (of the width) and `ry` (of the height),
    /// fully selected within `1 - feather` of its radius, ramping out to it.
    Radial { x: f32, y: f32, rx: f32, ry: f32, feather: f32 },
}

/// The base area a place is confined to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Within {
    Any,
    Sky,
    Ground,
}

/// A place's RELATIVE change: ΔL* at the five tonal anchors, Δ(a*, b*) of its
/// shadows, midtones and highlights.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct PlaceChange {
    pub dl: [f32; 5],
    pub dab: [[f32; 2]; 3],
}

/// One validated place.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Place {
    /// The model's short name for it (bounded untrusted text).
    pub name: String,
    pub selector: Selector,
    pub within: Within,
    pub change: PlaceChange,
}

/// A place the reply named and the engine could not use, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct DroppedPlace {
    pub name: String,
    pub why: String,
}

/// The strict schema of one place: every field present, the ones a selector
/// does not use null.
pub fn place_schema() -> Value {
    let numbers = json!({"type": "array", "items": {"type": "number"}});
    let maybe = json!({"type": ["number", "null"]});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "kind", "x", "y", "axis", "from", "to", "rx", "ry", "feather", "within",
                     "dL", "dab_shadows", "dab_mids", "dab_highlights"],
        "properties": {
            "name": {"type": "string"},
            "kind": {"type": "string", "enum": ["object", "band", "radial"]},
            "x": maybe, "y": maybe,
            "axis": {"type": ["string", "null"], "enum": ["vertical", "horizontal", null]},
            "from": maybe, "to": maybe, "rx": maybe, "ry": maybe, "feather": maybe,
            "within": {"type": "string", "enum": ["any", "sky", "ground"]},
            "dL": numbers, "dab_shadows": numbers, "dab_mids": numbers, "dab_highlights": numbers
        }
    })
}

fn num(v: &Value, key: &str) -> Result<Option<f32>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|f| Some(f as f32))
            .ok_or_else(|| format!("{key} is not a finite number")),
    }
}

fn unit(v: &Value, key: &str) -> Result<f32, String> {
    let x = num(v, key)?.ok_or_else(|| format!("it gives no {key}"))?;
    if (0.0..=1.0).contains(&x) { Ok(x) } else { Err(format!("{key} {x} is outside 0..1")) }
}

fn changes<const N: usize>(v: &Value, key: &str) -> Result<[f32; N], String> {
    let arr = v.get(key).and_then(Value::as_array).ok_or_else(|| format!("it gives no {key} list"))?;
    if arr.len() != N {
        return Err(format!("{key} has {} numbers, not {N}", arr.len()));
    }
    let mut out = [0.0f32; N];
    for (o, x) in out.iter_mut().zip(arr) {
        let f = x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| format!("{key} holds a value that is not a finite number"))?;
        *o = (f as f32).clamp(-MAX_CHANGE, MAX_CHANGE);
    }
    Ok(out)
}

fn selector(v: &Value) -> Result<Selector, String> {
    let kind = v.get("kind").and_then(Value::as_str).ok_or("it names no kind")?;
    match kind {
        "object" => Ok(Selector::Object { x: unit(v, "x")?, y: unit(v, "y")? }),
        "band" => {
            let axis = match v.get("axis").and_then(Value::as_str) {
                Some("vertical") => Axis::Vertical,
                Some("horizontal") => Axis::Horizontal,
                _ => return Err("a band needs an axis, vertical or horizontal".into()),
            };
            let (a, b) = (unit(v, "from")?, unit(v, "to")?);
            let (from, to) = (a.min(b), a.max(b));
            if to - from < MIN_EXTENT {
                return Err(format!("the band is narrower than {MIN_EXTENT} of the frame"));
            }
            let feather = num(v, "feather")?.unwrap_or(BAND_FEATHER).clamp(0.0, 0.5);
            Ok(Selector::Band { axis, from, to, feather })
        }
        "radial" => {
            let (rx, ry) = (unit(v, "rx")?, unit(v, "ry")?);
            if rx < MIN_EXTENT || ry < MIN_EXTENT {
                return Err(format!("a radius is under {MIN_EXTENT} of the frame"));
            }
            let feather = num(v, "feather")?.unwrap_or(RADIAL_FEATHER).clamp(0.0, 1.0);
            Ok(Selector::Radial { x: unit(v, "x")?, y: unit(v, "y")?, rx, ry, feather })
        }
        other => Err(format!("its kind {:?} is not object, band or radial", BoundedUntrustedText::new(other, 32, &[]).as_str())),
    }
}

fn place(v: &Value) -> Result<(Selector, Within, PlaceChange), String> {
    let within = match v.get("within").and_then(Value::as_str) {
        None | Some("any") => Within::Any,
        Some("sky") => Within::Sky,
        Some("ground") => Within::Ground,
        Some(_) => return Err("within is not any, sky or ground".into()),
    };
    let change = PlaceChange {
        dl: changes::<5>(v, "dL")?,
        dab: [changes::<2>(v, "dab_shadows")?, changes::<2>(v, "dab_mids")?, changes::<2>(v, "dab_highlights")?],
    };
    Ok((selector(v)?, within, change))
}

/// The places of a reply: each validated on its own, so one malformed place
/// is dropped (and named, with why) while the rest and the statement stand.
/// A missing or null `places` is none; past [`MAX_PLACES`] the rest are
/// dropped.
pub fn parse_places(v: Option<&Value>, secrets: &[&str]) -> Result<(Vec<Place>, Vec<DroppedPlace>), String> {
    let list = match v {
        None | Some(Value::Null) => return Ok((Vec::new(), Vec::new())),
        Some(Value::Array(a)) => a,
        Some(_) => return Err("has a places value that is not a list".into()),
    };
    let (mut kept, mut dropped) = (Vec::new(), Vec::new());
    for (i, p) in list.iter().enumerate() {
        let raw = p.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let name = BoundedUntrustedText::new(raw.unwrap_or(&format!("place {}", i + 1)), NAME_MAX_BYTES, secrets).into_string();
        if kept.len() == MAX_PLACES {
            dropped.push(DroppedPlace { name, why: format!("a statement may define at most {MAX_PLACES} places") });
            continue;
        }
        match place(p) {
            Ok((selector, within, change)) => kept.push(Place { name, selector, within, change }),
            Err(why) => dropped.push(DroppedPlace { name, why }),
        }
    }
    Ok((kept, dropped))
}

/// 0 at `d >= 1`, 1 at `d <= 0`, a smoothstep between.
fn ramp(d: f32) -> f32 {
    let t = (1.0 - d).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The weight of a BAND or RADIAL selector over a `w` x `h` frame, row-major,
/// or `None` for an object (the segmenter's to cut).
pub fn geometric_weight(sel: &Selector, w: u32, h: u32) -> Option<Vec<f32>> {
    let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
    let at = |f: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| f((x as f32 + 0.5) / wf, (y as f32 + 0.5) / hf)).collect()
    };
    match *sel {
        Selector::Object { .. } => None,
        Selector::Band { axis, from, to, feather } => Some(at(&|x, y| {
            let t = if axis == Axis::Vertical { y } else { x };
            let d = (from - t).max(t - to).max(0.0);
            if d == 0.0 {
                1.0
            } else if feather <= 0.0 {
                0.0
            } else {
                ramp(d / feather)
            }
        })),
        Selector::Radial { x: cx, y: cy, rx, ry, feather } => Some(at(&|x, y| {
            let r = (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt();
            let inner = 1.0 - feather;
            if r <= inner {
                1.0
            } else if feather <= 0.0 {
                0.0
            } else {
                ramp((r - inner) / feather)
            }
        })),
    }
}

/// A place's absolute look: its measured numbers plus the relative change,
/// L* held in 0..=100 and made non-decreasing, a*, b* in ±100.
pub fn stated_for(measured: &AreaLook, change: &PlaceChange) -> AreaStatement {
    let mut run = 0.0f32;
    let l = std::array::from_fn(|k| {
        run = run.max((measured.l[k] + change.dl[k]).clamp(0.0, 100.0));
        run
    });
    let ab = std::array::from_fn(|k| std::array::from_fn(|c| (measured.ab[k][c] + change.dab[k][c]).clamp(-100.0, 100.0)));
    AreaStatement { l, ab }
}

/// One line of a place for a revision request: its selector and its change.
pub fn place_line(p: &Place) -> String {
    let sel = serde_json::to_string(&p.selector).unwrap_or_default();
    let within = serde_json::to_string(&p.within).unwrap_or_default();
    format!("place \"{}\": {sel}, within {within}, dL {:?}, dab {:?}", p.name, p.change.dl, p.change.dab)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(kind: &str, extra: Value) -> Value {
        let mut v = json!({
            "name": "far mesas", "kind": kind, "x": null, "y": null, "axis": null, "from": null, "to": null,
            "rx": null, "ry": null, "feather": null, "within": "ground",
            "dL": [0, 2, 4, 6, 8], "dab_shadows": [0, 0], "dab_mids": [2, 6], "dab_highlights": [4, 90]
        });
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    /// Each selector parses with its fields, changes clamp to `MAX_CHANGE`;
    /// a malformed place is DROPPED with its reason while the others stand,
    /// and a fourth is dropped by the count bound.
    ///
    /// MUTATION: fail the whole list on one bad place (`?` the place error) —
    /// the kept count goes to zero and this goes red; drop the clamp — 90
    /// stays 90.
    #[test]
    fn places_parse_one_by_one_and_a_malformed_one_is_dropped_with_its_reason() {
        let list = json!([
            reply("band", json!({"axis": "vertical", "from": 0.5, "to": 0.35})),
            reply("object", json!({"x": 0.4})),
            reply("radial", json!({"x": 0.5, "y": 0.5, "rx": 0.2, "ry": 0.1})),
            reply("object", json!({"x": 0.4, "y": 0.6})),
            reply("object", json!({"x": 0.1, "y": 0.1})),
        ]);
        let (kept, dropped) = parse_places(Some(&list), &[]).unwrap();
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].selector, Selector::Band { axis: Axis::Vertical, from: 0.35, to: 0.5, feather: BAND_FEATHER });
        assert_eq!(kept[0].within, Within::Ground);
        assert_eq!(kept[0].change.dab[2], [4.0, MAX_CHANGE], "clamped");
        assert!(matches!(kept[1].selector, Selector::Radial { feather, .. } if feather == RADIAL_FEATHER));
        assert_eq!(dropped.len(), 2);
        assert!(dropped[0].why.contains("no y"), "{:?}", dropped[0]);
        assert!(dropped[1].why.contains("at most 3"), "{:?}", dropped[1]);
        let bad = json!([reply("lasso", json!({}))]);
        assert!(parse_places(Some(&bad), &[]).unwrap().1[0].why.contains("not object, band or radial"));
        assert!(parse_places(Some(&json!({})), &[]).is_err(), "a places value that is not a list");
        assert_eq!(parse_places(None, &[]).unwrap().0.len(), 0);
    }

    /// A band is 1 inside, 0 far outside, and ramps across its feather.
    ///
    /// MUTATION: make the band hard (ignore the feather) — no value between 0
    /// and 1 is found and this goes red.
    #[test]
    fn a_band_ramps_across_its_feather() {
        let sel = Selector::Band { axis: Axis::Vertical, from: 0.4, to: 0.6, feather: 0.1 };
        let w = geometric_weight(&sel, 1, 100).unwrap();
        assert_eq!(w[50], 1.0);
        assert_eq!(w[5], 0.0);
        assert!(w[35] > 0.0 && w[35] < 1.0, "{}", w[35]);
        assert!(geometric_weight(&Selector::Object { x: 0.5, y: 0.5 }, 4, 4).is_none());
    }

    /// The relative change lands on the measured numbers, bounded.
    #[test]
    fn the_change_is_relative_to_the_measured_area() {
        let m = AreaLook { share: 0.1, l: [10.0, 20.0, 30.0, 40.0, 95.0], centres: [15.0, 30.0, 60.0], ab: [[0.0, 0.0], [1.0, 2.0], [3.0, 4.0]] };
        let s = stated_for(&m, &PlaceChange { dl: [5.0, 5.0, 5.0, 5.0, 10.0], dab: [[0.0, 0.0], [0.0, 10.0], [0.0, 20.0]] });
        assert_eq!(s.l, [15.0, 25.0, 35.0, 45.0, 100.0]);
        assert_eq!(s.ab[2], [3.0, 24.0]);
    }
}
