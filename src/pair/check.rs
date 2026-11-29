//! Block 6, the consistency check: where A and aligned B cannot be trusted
//! to agree, by kind, and what that leaves possible (`blocks.md`, "Block 6:
//! Consistency check"). It never refuses on what it finds; it reports.
//!
//! The check measures A against aligned B itself, with the same assessment
//! `align` decides its tiers from (`align::tiers::assess`, on the same
//! working copy), so its "can replace" and "can borrow texture" are the
//! alignment's tiers to the number.
//!
//! The map is the contract's tile map, one tile per 512 px of a 9568 px
//! frame (`align::measure::tile_px`), each tile judged at the contract's mid
//! scale (`r4_sheets.py`'s map: `SCALES[1]`), its similarities over its
//! noise ceiling:
//!
//! * **NoDetail** (grey, "too noisy"): the ceiling is under 0.5 — neither
//!   photo has detail above its noise there, so nothing can be compared;
//! * **agrees** (the contract's green): normalised zero-shift similarity
//!   ≥ 0.8 — the content is in place; no kind;
//! * **Light**: agrees, but its brightness ratio B/A differs from the
//!   pair's ([`CheckReport::ev`]) by more than half a stop. The contract
//!   names the lighting difference among the things no block fixes but
//!   gives it no threshold; half a stop is the stated default here — a
//!   light match moves the whole area by one gain field, and a step of
//!   half a stop inside one area is a pattern, not an exposure;
//! * **Geometry** (amber, "agrees only after a shift"): not in place, but
//!   the normalised peak ≥ 0.8 inside the search, off its edge — the same
//!   content found again at a measured shift: parallax;
//! * **Content** (red, "different picture"): measurable, but no shift in
//!   the search agrees;
//! * no kind where B does not reach. A coarser scale is not consulted: a
//!   blurred picture of a place correlates with almost anything of its
//!   brightness layout, so its agreement is no evidence of a shift.
//!
//! A tile of 512 px marks far more than the disagreeing pixels when only
//! part of it disagrees, so inside a Geometry or Content tile whose fine
//! scale is measurable a pixel keeps the kind only where the local
//! zero-shift similarity at the fine scale (a window of an eighth of a
//! tile), over the tile's fine ceiling, is under the same 0.8. A pixel that
//! any measurable tile covers is never NoDetail.
//!
//! **Only what was asked.** The map and the report cover the asked-for
//! areas ([`Params::areas`]) and the band along their borders (a quarter of
//! a map tile either side, where a replaced area's soft edge falls), never
//! the rest of the frame: a measure of the ground says nothing of the sky.
//! The pair's exposure is read on the tiles inside that region too (on
//! every tile when none is). Inside the region, the part B does not reach
//! is marked as such ([`Map::outside`]).

use rayon::prelude::*;

use super::align::img::{area_down, bandpass, distance, lin_luma, median, Plane};
use super::align::measure::{Maps, SCALES};
use super::align::{area_masks, sky_work, tiers, work_copy};
use super::types::{Aligned, CheckReport, DisagreeKind, Disagreement, Map, Masks, PairFrames, Params, Refusal, Tier};

/// A share of an area under this is not named ([`CheckReport::disagree`]):
/// the areas' own floor ([`super::regions::MIN_SHARE`]).
const MIN_NAMED: f32 = 0.01;

/// Half a stop: a tile whose brightness ratio differs from the pair's by
/// more is lit differently.
const LIGHT_EV: f64 = 0.5;

/// The scale every tile is judged at: the contract's mid scale.
const JUDGED: usize = 1;

/// One tile's verdict: its kind, the shift at the judged scale (frame px),
/// and the fine scale's noise ceiling (0 where it is not measured), which
/// trims the tile to its disagreeing pixels.
#[derive(Clone, Copy)]
struct Verdict {
    kind: Option<DisagreeKind>,
    shift: f64,
    fine_ceiling: f64,
}

/// The mean of `p` over the `(2r + 1)²` box around each pixel (clamped at
/// the border), by an integral image.
fn box_mean(p: &Plane, r: usize) -> Plane {
    let (w, h) = (p.w, p.h);
    let mut ii = vec![0f64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0.0;
        for x in 0..w {
            row += p.at(x, y) as f64;
            ii[(y + 1) * (w + 1) + x + 1] = ii[y * (w + 1) + x + 1] + row;
        }
    }
    let v = (0..w * h)
        .into_par_iter()
        .map(|k| {
            let (x, y) = (k % w, k / w);
            let (x0, y0, x1, y1) = (x.saturating_sub(r), y.saturating_sub(r), (x + r + 1).min(w), (y + r + 1).min(h));
            let s = ii[y1 * (w + 1) + x1] - ii[y0 * (w + 1) + x1] - ii[y1 * (w + 1) + x0] + ii[y0 * (w + 1) + x0];
            (s / ((x1 - x0) * (y1 - y0)) as f64) as f32
        })
        .collect();
    Plane::new(w, h, v)
}

/// The local zero-shift NCC of `a` and `b` over a `(2r + 1)²` window.
fn local_ncc(a: &Plane, b: &Plane, r: usize) -> Vec<f32> {
    let prod = |p: &Plane, q: &Plane| Plane::new(p.w, p.h, p.v.iter().zip(&q.v).map(|(x, y)| x * y).collect());
    let (ma, mb) = (box_mean(a, r), box_mean(b, r));
    let (maa, mbb, mab) = (box_mean(&prod(a, a), r), box_mean(&prod(b, b), r), box_mean(&prod(a, b), r));
    (0..a.v.len())
        .map(|k| {
            let cov = mab.v[k] - ma.v[k] * mb.v[k];
            let den = ((maa.v[k] - ma.v[k] * ma.v[k]).max(0.0) * (mbb.v[k] - mb.v[k] * mb.v[k]).max(0.0)).sqrt();
            if den > 0.0 { cov / den } else { 0.0 }
        })
        .collect()
}

/// Each tile's verdict against the pair's exposure `ev` (module docs).
fn verdicts(maps: &Maps, ev: f64, px: f64) -> Vec<Verdict> {
    // `px` is A's full-resolution px per working px: the shift is reported in
    // the module's units.
    (0..maps.rows * maps.cols)
        .map(|i| {
            let fine_ceiling = maps.sims[0][i].map_or(0.0, |m| m.ceiling);
            let Some(m) = maps.sims[JUDGED][i] else { return Verdict { kind: None, shift: f64::NAN, fine_ceiling } };
            if m.ceiling < 0.5 {
                return Verdict { kind: Some(DisagreeKind::NoDetail), shift: f64::NAN, fine_ceiling };
            }
            // In place: the zero-shift similarity already agrees. A peak a
            // little higher a few px over is the flat NCC surface of a tile
            // with little texture, not a move (amber is "agrees ONLY after a
            // shift").
            let kind = if m.norm_zero() >= 0.8 {
                let ratio = (maps.mean_b[i] / maps.mean_a[i]).log2();
                (ratio.is_finite() && (ratio - ev).abs() > LIGHT_EV).then_some(DisagreeKind::Light)
            } else if m.norm_peak() >= 0.8 && !m.edge {
                Some(DisagreeKind::Geometry)
            } else {
                Some(DisagreeKind::Content)
            };
            Verdict { kind, shift: m.shift() * px, fine_ceiling }
        })
        .collect()
}

/// Where A and aligned B disagree, and of what kind, inside each asked-for
/// area.
pub fn check(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params) -> Result<(Map, CheckReport), Refusal> {
    if crate::advisor::spend::cancelled() {
        return Err(Refusal::Cancelled);
    }
    let a = &pair.a;
    let b = &aligned.b_on_a;
    if (b.w, b.h) != (a.w, a.h) || aligned.covered.len() != a.w * a.h {
        return Err(Refusal::NoOverlap { share: 0.0 });
    }
    let wa = work_copy(&a.px, a.w, a.h);
    let (w, h) = (wa.lum.w, wa.lum.h);
    let bw = area_down(a.w, a.h, wa.k, |i| lin_luma(&b.px[i]));
    let cov: Vec<bool> = area_down(a.w, a.h, wa.k, |i| if aligned.covered[i] { 1.0 } else { 0.0 }).v.iter().map(|&c| c >= 0.999).collect();
    let sky = sky_work(masks, a, &wa);
    let areas = area_masks(masks, &params.areas, a, &wa)?;
    // A's full-resolution px per working px (the module's units).
    let ua = wa.k * pair.full_scale[0];
    let asm = tiers::assess(&wa.lum, &bw, &cov, &sky, &areas, ua);
    let maps = &asm.maps;

    // The region asked about: every asked-for area at half weight or more,
    // and a band a quarter of a map tile wide along its edge.
    let inside: Vec<bool> = (0..w * h).map(|k| areas.iter().any(|m| m.v[k] >= 0.5)).collect();
    let band = (maps.tile as f32 / 4.0).max(1.0);
    let to_inside = distance(&inside, w, h);
    let asked: Vec<bool> = to_inside.iter().map(|&d| d <= band).collect();
    let tile_asked = |i: usize| {
        let (ox, oy) = maps.origin(i);
        let (cx, cy) = ((ox + maps.tile / 2).min(w - 1), (oy + maps.tile / 2).min(h - 1));
        asked[cy * w + cx]
    };
    let any_asked = (0..maps.rows * maps.cols).any(tile_asked);

    // The pair's exposure: over the tiles that agree at the judged scale,
    // B's linear light over A's; over every measured tile when none agrees.
    // Only tiles in the asked region count, when any is.
    let pick = |agreeing: bool| -> (f64, f64) {
        (0..maps.rows * maps.cols)
            .filter(|&i| !any_asked || tile_asked(i))
            .filter(|&i| maps.sims[JUDGED][i].filter(|m| m.ceiling >= 0.5).is_some_and(|m| !agreeing || m.norm_zero() >= 0.8))
            .filter(|&i| maps.mean_a[i].is_finite() && maps.mean_b[i].is_finite())
            .fold((0.0, 0.0), |(sa, sb), i| (sa + maps.mean_a[i], sb + maps.mean_b[i]))
    };
    let (sa, sb) = match pick(true) {
        (sa, sb) if sa > 0.0 && sb > 0.0 => (sa, sb),
        _ => pick(false),
    };
    let ev = if sa > 0.0 && sb > 0.0 { (sb / sa).log2() } else { 0.0 };
    let verdict = verdicts(maps, ev, ua);

    // The fine scale's local similarity, for trimming a tile to the pixels
    // that disagree.
    let (_, _, s1, s2, _) = SCALES[0];
    let fill = {
        let (s, n) = bw.v.iter().zip(&cov).filter(|(_, c)| **c).fold((0.0f64, 0usize), |(s, n), (v, _)| (s + *v as f64, n + 1));
        if n > 0 { (s / n as f64) as f32 } else { 0.0 }
    };
    let bf = Plane::new(w, h, bw.v.iter().zip(&cov).map(|(v, c)| if *c { *v } else { fill }).collect());
    let local = local_ncc(&bandpass(&wa.lum, s1, s2), &bandpass(&bf, s1, s2), (maps.tile / 8).max(2));
    // Where tiles overlap, the most specific finding wins: content found
    // elsewhere (Geometry) over a tile that is only part different (Content,
    // the mixed tiles along a patch's edge), either over a lighting change,
    // and any measurement over none.
    let rank = |k: DisagreeKind| match k {
        DisagreeKind::Geometry => 3,
        DisagreeKind::Content => 2,
        DisagreeKind::Light => 1,
        DisagreeKind::NoDetail => 0,
    };
    let span = |v: usize, n: usize| -> std::ops::RangeInclusive<usize> {
        let hi = (v / maps.step).min(n.saturating_sub(1));
        let lo = (v + 1).saturating_sub(maps.tile).div_ceil(maps.step).min(hi);
        lo..=hi
    };
    let work_map: Vec<Option<(DisagreeKind, f64)>> = (0..w * h)
        .into_par_iter()
        .map(|k| {
            if !cov[k] || !asked[k] || maps.rows == 0 || maps.cols == 0 {
                return None;
            }
            let (x, y) = (k % w, k / w);
            let mut best: Option<(DisagreeKind, f64)> = None;
            let mut measured = false;
            for r in span(y, maps.rows) {
                for c in span(x, maps.cols) {
                    let (ox, oy) = maps.origin(r * maps.cols + c);
                    if x < ox || y < oy || x >= ox + maps.tile || y >= oy + maps.tile {
                        continue;
                    }
                    let v = verdict[r * maps.cols + c];
                    if maps.sims[JUDGED][r * maps.cols + c].is_some_and(|m| m.ceiling >= 0.5) {
                        measured = true;
                    }
                    let Some(kind) = v.kind else { continue };
                    let keep = match kind {
                        DisagreeKind::Geometry | DisagreeKind::Content if v.fine_ceiling >= 0.5 => (local[k] as f64) / v.fine_ceiling < 0.8,
                        _ => true,
                    };
                    if keep && best.is_none_or(|(b, _)| rank(kind) > rank(b)) {
                        best = Some((kind, v.shift));
                    }
                }
            }
            best.filter(|(kind, _)| !(measured && *kind == DisagreeKind::NoDetail))
        })
        .collect();

    // The report, per asked-for area.
    let mut disagree = Vec::new();
    for m in &areas {
        let total: f64 = m.v.iter().map(|&v| v as f64).sum();
        if total <= 0.0 {
            continue;
        }
        for kind in [DisagreeKind::Geometry, DisagreeKind::Light, DisagreeKind::Content, DisagreeKind::NoDetail] {
            let (mut wsum, mut shifts) = (0.0f64, Vec::new());
            for (k, hit) in work_map.iter().enumerate() {
                if let Some((kk, s)) = hit
                    && *kk == kind
                    && m.v[k] > 0.0
                {
                    wsum += m.v[k] as f64;
                    if m.v[k] >= 0.5 {
                        shifts.push(*s);
                    }
                }
            }
            let share = (wsum / total) as f32;
            if share >= MIN_NAMED {
                let px = if matches!(kind, DisagreeKind::Content | DisagreeKind::NoDetail) { f32::NAN } else { median(&shifts) as f32 };
                disagree.push(Disagreement { area: m.area, kind, share, px });
            }
        }
    }
    disagree.sort_by(|x, y| y.share.total_cmp(&x.share));
    let tier_of = |t: Tier| asm.regions.iter().filter(move |(f, _)| f.tier == t).map(|(f, _)| f.area);
    let replace = asm.regions.iter().filter(|(f, _)| f.tier != Tier::None).map(|(f, _)| f.area).collect();
    let borrow_texture = tier_of(Tier::Pixel).collect();

    // The map at A's size: each pixel takes its working pixel's kind, and
    // inside the asked region the pixels B does not reach are marked.
    let work_of = |k: usize| {
        let (x, y) = (((k % a.w) as f64 / wa.k) as usize, ((k / a.w) as f64 / wa.k) as usize);
        y.min(h - 1) * w + x.min(w - 1)
    };
    let kind: Vec<Option<DisagreeKind>> =
        (0..a.w * a.h).into_par_iter().map(|k| work_map[work_of(k)].map(|(kind, _)| kind).filter(|_| aligned.covered[k])).collect();
    let outside: Vec<bool> = (0..a.w * a.h).into_par_iter().map(|k| !aligned.covered[k] && asked[work_of(k)]).collect();
    let report = CheckReport { disagree, ev: ev as f32, replace, borrow_texture };
    Ok((Map { w: a.w, h: a.h, kind, outside }, report))
}
