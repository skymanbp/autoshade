//! The values an edit doses: the interpolation of a delta, the white
//! balance in mireds, the comparisons and the compact text of a value, the
//! controls the dose never scales, and the defaults a recipe leaves out.

use serde_json::{Value, json};

use crate::recipe::{EditRecipe, LocalAdjustment};

/// `a + f (b - a)` over two JSON values of one shape: numbers interpolated
/// (integers rounded and kept integers), objects key by key, arrays element
/// by element when they have one length. A curve that was the identity (an
/// empty list) is dosed toward it: each point's output from its input. Any
/// other shape takes `b` as it is.
pub(super) fn lerp(a: &Value, b: &Value, f: f64) -> Value {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            let v = x + f * (y - x);
            if b.is_u64() || b.is_i64() { json!(v.round().clamp(0.0, 255.0) as u64) } else { json!(v) }
        }
        (Value::Object(x), Value::Object(y)) => {
            Value::Object(y.iter().map(|(k, yv)| (k.clone(), x.get(k).map_or_else(|| yv.clone(), |xv| lerp(xv, yv, f)))).collect())
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => Value::Array(x.iter().zip(y).map(|(p, q)| lerp(p, q, f)).collect()),
        (Value::Array(x), Value::Array(y)) if x.is_empty() => Value::Array(
            y.iter()
                .map(|p| {
                    let input = p["input"].as_f64().unwrap_or(0.0);
                    let output = p["output"].as_f64().unwrap_or(input);
                    json!({"input": input as u64, "output": (input + f * (output - input)).round().clamp(0.0, 255.0) as u64})
                })
                .collect(),
        ),
        _ => b.clone(),
    }
}

/// The white balance is dosed in mireds, where equal steps look equal; a
/// start with no temperature of its own starts from the as-shot anchor, and
/// one with no anchor either is not dosed.
pub(super) fn lerp_temperature(start: &Value, edited: &Value, f: f64) -> Value {
    let from = start.get("temperature_k").and_then(Value::as_f64).or_else(|| start.get("as_shot_k").and_then(Value::as_f64));
    match (from, edited.get("temperature_k").and_then(Value::as_f64)) {
        (Some(a), Some(b)) if a > 0.0 && b > 0.0 => {
            let (ma, mb) = (1e6 / a, 1e6 / b);
            json!(1e6 / (ma + f * (mb - ma)).max(1.0))
        }
        _ => edited.get("temperature_k").cloned().unwrap_or(Value::Null),
    }
}

/// Do two values differ by more than the f32 round trip of a dose (numbers
/// by 1e-3, curves and objects leaf by leaf)?
pub(super) fn differs(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() > 1e-3,
        (Value::Object(x), Value::Object(y)) => x.iter().any(|(k, v)| y.get(k).is_some_and(|w| differs(v, w))),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x.iter().zip(y).any(|(v, w)| differs(v, w)),
        _ => a != b,
    }
}

/// The leaves of `now` that differ from `start`, as `path value`: a whole
/// slider or curve, or the HSL cells (`hsl.saturation.blue`) and colour-grade
/// fields (`color_grade.shadow_hue`) that changed.
pub(super) fn changed_leaves(path: &str, start: &Value, now: &Value, out: &mut Vec<String>) {
    match (start, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                changed_leaves(&format!("{path}.{k}"), a.get(k).unwrap_or(&Value::Null), v, out);
            }
        }
        (Value::Array(a), Value::Array(b)) if path.starts_with("hsl.") && a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    let band = crate::recipe::HSL_BANDS.get(i).map_or_else(|| i.to_string(), |n| n.to_lowercase());
                    out.push(format!("{path}.{band} {}", compact(y)));
                }
            }
        }
        _ if start != now => out.push(format!("{path} {}", compact(now))),
        _ => {}
    }
}

pub(super) fn compact(v: &Value) -> String {
    match v {
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if (f - f.round()).abs() < 1e-4 { format!("{f:.0}") } else { format!("{f:.2}") }
        }
        Value::Array(a) if a.iter().all(|p| p.get("input").is_some()) => {
            a.iter().map(|p| format!("({},{})", p["input"], p["output"])).collect::<Vec<_>>().join(" ")
        }
        other => other.to_string(),
    }
}

/// Controls an edit sets but the dose never scales: positions and shapes,
/// not amounts — how much of a mask applies, the hue its toning sits at, the
/// vignette's midpoint and feather — and the DETAIL controls (clarity,
/// texture, dehaze, sharpening, noise reduction). The dose reads an area's
/// tonal anchors and band colours; a detail control moves those only as a
/// side effect of the local contrast it adds at every edge, which the area's
/// numbers cannot see and the eye sees as halos. The library-guided road of
/// 2026-11-22 dosed clarity 15 -> 60, texture 10 -> 40 and its sky mask's
/// dehaze 20 -> 80 to reach the references' tonal spread, and its clouds
/// came back crunchy and rimmed. The reply's own value of a detail control
/// stands.
pub(super) const NOT_DOSED: [&str; 10] = [
    "amount",
    "toning_hue",
    "post_crop_vignette_mid",
    "post_crop_vignette_feather",
    "clarity",
    "texture",
    "dehaze",
    "sharpening",
    "sharpness",
    "noise_reduction",
];

/// The colour-grading fields the dose never scales (see [`NOT_DOSED`]).
pub(super) const NOT_DOSED_GRADE: [&str; 6] = ["shadow_hue", "midtone_hue", "highlight_hue", "global_hue", "blending", "balance"];

/// A global control's default value as JSON — the start's value when its
/// recipe JSON leaves the control out (a default value is not written).
pub(super) fn default_global(k: &str) -> Value {
    let neutral = EditRecipe::default();
    match crate::advisor::catalogue::global_value(&neutral, k) {
        Some(crate::advisor::catalogue::GlobalValue::Curve(_)) => json!([]),
        Some(v) => v.scalar().map_or(Value::Null, |v| json!(v)),
        None => Value::Null,
    }
}

/// A mask adjustment's default value as JSON (see [`default_global`]).
pub(super) fn default_local(k: &str) -> Value {
    let neutral = LocalAdjustment::default();
    match crate::advisor::catalogue::local_value(&neutral, k) {
        Some(crate::advisor::catalogue::LocalValue::Curve(_)) => json!([]),
        Some(v) => v.scalar().map_or(Value::Null, |v| json!(v)),
        None => Value::Null,
    }
}
