//! The tier of each asked-for area (Block 1, step 7), and the one
//! assessment of A against aligned B that both `align` and `check` make, so
//! the two blocks state the same tiers from the same numbers.
//!
//! The contract's tier rule, per area, at the finest scale whose median
//! noise ceiling is at least 0.5 (`s*`):
//!
//! * **Pixel**: median normalised peak and zero-shift similarity ≥ 0.8, and
//!   the shift of the agreeing tiles median ≤ 1 px, p90 ≤ 2 px.
//! * **Outline**: otherwise, when the area's border can be placed. The
//!   contract's areas (sky, skyline, ground) are all bounded by the skyline,
//!   and for them that is its rule: the skyline residual p90 within A's own
//!   10–90 % edge width p90. An area the app adds (a box, the subject) can
//!   be bounded by other content; that part of its border is placed when
//!   the area's content agrees after a shift (median normalised peak ≥ 0.8
//!   at a usable scale, the same "same content" bar, with most peaks inside
//!   the search). Where a border has both parts, both must be placed.
//! * **None**: anything else.

use super::img::{boundary, distance, median, quantile, Plane};
use super::measure::{edge_width, maps, noise, Maps, SCALES};
use super::model::{Kind, Model};
use super::report::{RegionDetail, ScaleStat, Spread};
use super::tiles::{along, final_stages, measure, spread, Pyr, Tile};
use crate::pair::{Area, RegionFit, Tier};

/// An asked-for area as a soft mask on A's working copy.
pub(crate) struct AreaMask {
    pub area: Area,
    pub v: Vec<f32>,
}

/// What one assessment found: the maps, the skyline re-measured on aligned
/// B (working px), A's edge widths (working px), and each area's tier.
pub(crate) struct Assessment {
    pub maps: Maps,
    pub skyline: Spread,
    pub edge: Vec<f64>,
    pub regions: Vec<(RegionFit, RegionDetail)>,
}

/// A against aligned B on A's working grid: `a`, `b` linear luminance,
/// `covered` where B has data, `sky` A's sky, `areas` the asked-for masks,
/// `px` frame px per working px (every px the tiers compare and report is
/// converted to the frame's).
pub(crate) fn assess(a: &Plane, b: &Plane, covered: &[bool], sky: &[bool], areas: &[AreaMask], px: f64) -> Assessment {
    let (w, h) = (a.w, a.h);
    let (noise_a, noise_b) = (noise(a), noise(b));
    let maps = maps(a, b, covered, noise_a, noise_b);
    let band = super::img::dilate(&super::img::sky_boundary(sky, w, h), w, h, 2);
    // The skyline re-measured: the final fit's tiles on aligned B, under the
    // identity (the alignment is already in B's pixels).
    let ident = Model::zero(Kind::Planar, (w, h), (w, h));
    let pyr = Pyr::new(a, b, &final_stages(super::tiles::bins(w.max(h))).iter().map(|s| s.bin).collect::<Vec<_>>());
    let tiles: Vec<Tile> = final_stages(super::tiles::bins(w.max(h))).iter().flat_map(|&st| measure(&pyr, st, &ident, &band, w, h)).filter(|t| t.peak > 0.6).collect();
    let skyline = spread(&along(&ident, &tiles), 1.0);
    let edge = edge_width(a, sky, noise_a);
    let sky_bnd = super::img::sky_boundary(sky, w, h);
    let to_sky = distance(&sky_bnd, w, h);
    let edge_p90 = quantile(&edge, 0.9);
    let regions = areas
        .iter()
        .map(|m| decide(&maps, m, covered, &sky_bnd, &to_sky, skyline, edge_p90, px, w, h))
        .collect();
    Assessment { maps, skyline, edge, regions }
}

/// One area's tier and its numbers.
#[allow(clippy::too_many_arguments)]
fn decide(
    maps: &Maps,
    m: &AreaMask,
    covered: &[bool],
    sky_bnd: &[bool],
    to_sky: &[f32],
    skyline: Spread,
    edge_p90: f64,
    px: f64,
    w: usize,
    h: usize,
) -> (RegionFit, RegionDetail) {
    let n_px = (w * h) as f64;
    let weight: f64 = m.v.iter().map(|&v| v as f64).sum();
    let inside: f64 = m.v.iter().zip(covered).filter(|(_, c)| **c).map(|(v, _)| *v as f64).sum();
    let share = (weight / n_px) as f32;
    let covered_share = if weight > 0.0 { (inside / weight) as f32 } else { 0.0 };
    // The area's tiles: half their pixels in the area; for the sky and the
    // ground, none on the skyline (the skyline is measured on its own).
    let skyline_area = matches!(m.area, Area::Sky | Area::Ground);
    let tiles: Vec<usize> = (0..maps.rows * maps.cols)
        .filter(|&i| {
            let (x0, y0) = maps.origin(i);
            let (mut s, mut on_bnd) = (0.0f64, false);
            for y in y0..y0 + maps.tile {
                for x in x0..x0 + maps.tile {
                    s += m.v[y * w + x] as f64;
                    on_bnd |= sky_bnd[y * w + x];
                }
            }
            s >= 0.5 * (maps.tile * maps.tile) as f64 && !(skyline_area && on_bnd)
        })
        .collect();
    let scales: Vec<ScaleStat> = SCALES
        .iter()
        .enumerate()
        .map(|(si, sc)| {
            let sims: Vec<_> = tiles.iter().filter_map(|&i| maps.sims[si][i]).collect();
            let col = |f: &dyn Fn(&super::measure::Sim) -> f64| sims.iter().map(f).collect::<Vec<f64>>();
            let content: Vec<f64> = sims.iter().filter(|s| s.norm_peak() >= 0.8 && !s.edge).map(|s| s.shift() * px).collect();
            ScaleStat {
                name: sc.0,
                n: sims.len(),
                ceiling: median(&col(&|s| s.ceiling)) as f32,
                norm_peak: median(&col(&|s| s.norm_peak())) as f32,
                norm_zero: median(&col(&|s| s.norm_zero())) as f32,
                shift_median: median(&content) as f32,
                shift_p90: quantile(&content, 0.9) as f32,
                frac_edge: if sims.is_empty() { f32::NAN } else { sims.iter().filter(|s| s.edge).count() as f32 / sims.len() as f32 },
            }
        })
        .collect();
    let usable: Vec<usize> = (0..3).filter(|&i| scales[i].n > 0 && scales[i].ceiling >= 0.5).collect();
    // The border: the area's edge inside the frame, on the skyline when
    // within half a map tile of A's sky boundary.
    let hard: Vec<bool> = m.v.iter().map(|&v| v >= 0.5).collect();
    let edge_px: Vec<usize> = boundary(&hard, w, h)
        .iter()
        .enumerate()
        .filter(|(k, b)| **b && { let (x, y) = (k % w, k / w); x > 1 && y > 1 && x + 2 < w && y + 2 < h })
        .map(|(k, _)| k)
        .collect();
    let near = maps.tile as f32 * 0.5;
    let on_sky = edge_px.iter().filter(|&&k| to_sky[k] <= near).count();
    let (border_on_skyline, border_inside) = if edge_px.is_empty() { (0.0, 0.0) } else { (on_sky as f32 / edge_px.len() as f32, (edge_px.len() - on_sky) as f32 / edge_px.len() as f32) };
    // The whole frame has no border of its own; its outline is the skyline.
    let skyline_part = m.area == Area::All || border_on_skyline > 0.0;
    let inside_part = m.area != Area::All && border_inside > 0.0;
    let skyline_ok = (skyline.p90 as f64) <= edge_p90;
    let inside_ok = usable.iter().any(|&i| scales[i].norm_peak >= 0.8 && scales[i].frac_edge < 0.5);
    let placeable = (!skyline_part || skyline_ok) && (!inside_part || inside_ok);
    let star = usable.first().map(|&i| &scales[i]);
    let pixel = star.is_some_and(|s| s.norm_peak >= 0.8 && s.norm_zero >= 0.8 && s.shift_median <= 1.0 && s.shift_p90 <= 2.0);
    let tier = if pixel {
        Tier::Pixel
    } else if placeable {
        Tier::Outline
    } else {
        Tier::None
    };
    let reason = match star {
        None => format!("no scale with a median noise ceiling >= 0.5; border placed: {placeable}"),
        Some(s) => format!(
            "at {}: norm sim peak/zero {:.2}/{:.2}, shift median/p90 {:.2}/{:.2} px; skyline residual p90 {:.2} px vs A edge width p90 {:.2} px; content agrees after a shift: {inside_ok}",
            s.name,
            s.norm_peak,
            s.norm_zero,
            s.shift_median,
            s.shift_p90,
            skyline.p90 as f64 * px,
            edge_p90 * px
        ),
    };
    // The residual: the agreeing tiles' shifts at s*; where none agree and
    // the border is the skyline, the skyline's residual.
    let (err, p90) = match star {
        Some(s) if s.shift_median.is_finite() => (s.shift_median, s.shift_p90),
        _ if skyline_part => (skyline.median * px as f32, skyline.p90 * px as f32),
        _ => (f32::NAN, f32::NAN),
    };
    let fit = RegionFit { area: m.area, tier, err_px: err, p90_px: p90, covered: covered_share, share };
    let detail = RegionDetail {
        area: m.area,
        tier,
        reason,
        finest_usable: star.map(|s| s.name),
        border_on_skyline,
        border_inside,
        sigma_max: f32::NAN,
        scales,
    };
    (fit, detail)
}
