//! Block 1, align: B put on A's frame with an accuracy report and a tier
//! per area — the port of the night-pair prototype (`blocks.md`, "Block 1:
//! Align"; `r4_align.py`, `r4_lib.py`, `r3_lib.py`).
//!
//! The stages, in the contract's order: the automatic start from the two
//! skyline profiles ([`outline`]); the wide refinement, the final multi-scale
//! fit and the radial terms by BIC ([`tiles`]); the joint refit with the land
//! when its content agrees; the skyline coverage and the mapping's
//! uncertainty; then B warped onto A at the frame's size with its lateral
//! colour corrected ([`fringe`]) and the tiers decided on the result
//! ([`tiers`], [`measure`]).
//!
//! **Units.** Every px the report states is a full-resolution px of photo A
//! ([`PairFrames::full_scale`]): the working copies' px are converted at the
//! place each number is measured, so the tiers' thresholds ("pixel for
//! pixel" is a median shift of at most 1 px) mean the same whether the
//! frames came in at 2048 px or at full size. B-side numbers (the mapping's
//! uncertainty, which lives in B's frame) are carried into A's px through
//! the fitted scale.
//!
//! **Working size.** The transform is estimated on working copies whose long
//! edge is at most [`WORK_EDGE`] (the measure step's edge) and applied at the
//! frame's own size: a working pixel covers exactly `k × k` frame pixels, so
//! the model moves between the two by one scale ([`model::Model::scaled`]).
//! At a 61 MP frame the one full-size buffer this block makes is aligned B
//! (≈ 730 MB as `[f32; 3]`) with its coverage and residual (≈ 0.3 GB); the
//! working copies are a few tens of MB.
//!
//! **Domain.** The frames are sRGB-encoded; every measurement here takes them
//! into linear light first ([`img::lin_luma`]), the warp interpolates in
//! linear light, and only the output is encoded again.
//!
//! **Focal lengths.** The start needs each frame's focal length in px as its
//! prior: the metadata's focal length ([`crate::pair::Optics`]) over a 36 mm
//! long sensor edge — the crate's metadata reader carries no focal-plane
//! resolution, and two frames from one body share the assumption, so the
//! scale prior is unaffected and only the profiles' angles are. When either
//! frame states no focal length the model is the planar form (a long-lens
//! limit, [`model`]) with the two frames assumed to span one field across
//! their long edges.

pub(crate) mod fringe;
pub(crate) mod img;
pub(crate) mod measure;
pub(crate) mod model;
mod outline;
pub(crate) mod tiers;
pub(crate) mod tiles;

use rayon::prelude::*;

use self::img::{area_down, boundary, dilate, distance, erode, lin_luma, otsu, quantile, top_component, Plane};
use self::model::{Kind, Model};
use self::tiers::AreaMask;
use self::tiles::{Fit, Free, Pyr, Tile};
use super::types::{AlignDetail, Aligned, AlignReport, Area, Coverage, Frame, Masks, ModelOut, PairFrames, Params, RadialFit, Refusal, Sigma, Spread};

/// The working copies' long edge at most, px: the measure step's edge
/// (`workshop::run::pair::MEASURE_EDGE`).
pub const WORK_EDGE: usize = 2048;

/// The sensor's long edge the focal prior assumes, mm (full frame).
const SENSOR_LONG_MM: f64 = 36.0;

/// A frame's linear luminance at the working size, and the frame px per
/// working px.
pub(crate) struct WorkCopy {
    pub lum: Plane,
    pub k: f64,
}

pub(crate) fn work_factor(w: usize, h: usize) -> f64 {
    (w.max(h) as f64 / WORK_EDGE as f64).max(1.0)
}

pub(crate) fn work_copy(px: &[[f32; 3]], w: usize, h: usize) -> WorkCopy {
    let k = work_factor(w, h);
    WorkCopy { lum: area_down(w, h, k, |i| lin_luma(&px[i])), k }
}

/// A soft mask of `mw × mh` on A's frame (`fw × fh`) on A's working copy: by
/// area when it is at the frame's size, else read bilinearly.
pub(crate) fn mask_to_work(v: &[f32], (mw, mh): (usize, usize), (fw, fh): (usize, usize), wc: &WorkCopy) -> Vec<f32> {
    let (ww, wh) = (wc.lum.w, wc.lum.h);
    if (mw, mh) == (fw, fh) {
        let p = area_down(mw, mh, wc.k, |i| v[i]);
        if (p.w, p.h) == (ww, wh) {
            return p.v;
        }
    }
    let src = Plane::new(mw, mh, v.to_vec());
    let (sx, sy) = (mw as f64 / fw as f64, mh as f64 / fh as f64);
    (0..ww * wh)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (((i % ww) as f64 + 0.5) * wc.k * sx, ((i / ww) as f64 + 0.5) * wc.k * sy);
            src.sample(x.clamp(0.5, mw as f64 - 0.5), y.clamp(0.5, mh as f64 - 0.5)).unwrap_or(0.0)
        })
        .collect()
}

/// A's sky on its working copy: the segmenter's (through [`Masks::sky`],
/// held at half weight) when it was cut, else the prototype's Otsu sky at
/// 2 px of blur; of either, the part connected to the top edge.
pub(crate) fn sky_work(masks: &Masks, a: &Frame, wc: &WorkCopy) -> Vec<bool> {
    let (w, h) = (wc.lum.w, wc.lum.h);
    match &masks.sky {
        Some(m) => {
            let v = mask_to_work(&m.v, (m.w, m.h), (a.w, a.h), wc);
            top_component(&v.iter().map(|&s| s >= 0.5).collect::<Vec<_>>(), w, h)
        }
        None => img::sky_otsu(&wc.lum, 2.0),
    }
}

/// The asked-for areas' masks on A's working copy; an area the masks cannot
/// give is refused with [`Masks::get`]'s refusal.
pub(crate) fn area_masks(masks: &Masks, areas: &[Area], a: &Frame, wc: &WorkCopy) -> Result<Vec<AreaMask>, Refusal> {
    areas
        .iter()
        .map(|&area| {
            let m = masks.get(area)?;
            Ok(AreaMask { area, v: mask_to_work(&m.v, (m.w, m.h), (a.w, a.h), wc) })
        })
        .collect()
}

/// The model's form in frame px, and the planar form's scale prior (B px
/// per A px): rotation when both frames state a focal length.
fn form(pair: &PairFrames) -> (Kind, f64) {
    let long = |f: &Frame| f.w.max(f.h) as f64;
    let (la, lb) = (long(&pair.a), long(&pair.b));
    match (pair.optics[0].focal_mm, pair.optics[1].focal_mm) {
        (Some(fa), Some(fb)) => (Kind::Rotation { fa: fa as f64 / SENSOR_LONG_MM * la, fb: fb as f64 / SENSOR_LONG_MM * lb }, 1.0),
        _ => (Kind::Planar, lb / la),
    }
}

/// The outline grid's bin for a working copy: about 598 px wide (bin 8 of
/// half resolution on the prototype's 9568 px frames).
fn outline_bin(long: usize) -> usize {
    ((long as f64 / 598.0).round() as usize).max(1)
}

/// B's working luminance read onto A's working grid through `model`
/// (bilinear), and where it has data.
fn warp_work(b: &Plane, model: &Model, w: usize, h: usize) -> (Plane, Vec<bool>) {
    let vals: Vec<Option<f32>> = (0..w * h)
        .into_par_iter()
        .map(|k| {
            let q = model.map((k % w) as f64 + 0.5, (k / w) as f64 + 0.5);
            b.sample(q[0], q[1])
        })
        .collect();
    let cov: Vec<bool> = vals.iter().map(|v| v.is_some()).collect();
    (Plane::new(w, h, vals.iter().map(|v| v.unwrap_or(0.0)).collect()), cov)
}

fn cancelled() -> Result<(), Refusal> {
    if crate::advisor::spend::cancelled() {
        return Err(Refusal::Cancelled);
    }
    Ok(())
}

/// Put B on A's frame and report, per asked-for area ([`Params::areas`]),
/// how well it landed, with everything the block measured
/// ([`AlignReport::detail`]); a refusal carries the contract's reason
/// (`blocks.md`, "Refusal (numbers)") as its own [`Refusal`] kind.
pub fn align(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Aligned, AlignReport), Refusal> {
    cancelled()?;
    let (a, b) = (&pair.a, &pair.b);
    let (wa, wb) = (work_copy(&a.px, a.w, a.h), work_copy(&b.px, b.w, b.h));
    let (aw, ah) = (wa.lum.w, wa.lum.h);
    // Full-resolution px of A per working px: what every reported px of A's
    // grid is multiplied by (module docs, units).
    let [full_a, full_b] = pair.full_scale;
    let ua = wa.k * full_a;
    let areas = area_masks(masks, &params.areas, a, &wa)?;
    let sky = sky_work(masks, a, &wa);
    let sky_share = sky.iter().filter(|&&s| s).count() as f32 / (aw * ah).max(1) as f32;
    if sky_share < 0.05 {
        return Err(Refusal::NoSky { share: sky_share });
    }

    // 1. The automatic start.
    let (kind_frame, prior_frame) = form(pair);
    let base = Model::zero(kind_frame, (a.w, a.h), (b.w, b.h)).scaled(1.0 / wa.k, 1.0 / wb.k);
    let prior = prior_frame * wa.k / wb.k;
    let bin_a = outline_bin(aw.max(ah));
    let oa = outline::skyline(&wa.lum, bin_a);
    let ob = outline::skyline(&wb.lum, outline_bin(wb.lum.w.max(wb.lum.h)));
    let mut start = outline::search(&oa, &ob, base.kind, base.ca, base.cb, bin_a, prior)?;
    let seed = outline::seed(&start, &base, prior);
    cancelled()?;

    // 2–4. Refinement on the skyline band, final multi-scale fit, radial
    // terms by BIC.
    let band = dilate(&img::sky_boundary(&sky, aw, ah), aw, ah, 2);
    let bins = tiles::bins(aw.max(ah));
    let (sched, fin) = (tiles::schedule(bins), tiles::final_stages(bins));
    let pyr = Pyr::new(&wa.lum, &wb.lum, &bins);
    let same = |o: &super::types::Optics| (o.lens.clone(), o.focal_mm);
    let tie = matches!(base.kind, Kind::Rotation { .. })
        && matches!((same(&pair.optics[0]), same(&pair.optics[1])), ((Some(la), Some(fa)), (Some(lb), Some(fb))) if la == lb && (fa - fb).abs() < 0.5);
    let free_all = Free { ka: true, kb: true, tie };
    let (p_sky, fit_log) = tiles::run(&pyr, &seed, &band, aw, ah, &sched, free_all).map_err(|good| Refusal::FewTiles { good })?;
    cancelled()?;
    let few = || Refusal::FewTiles { good: 0 };
    let (f_free, _, _) = tiles::final_fit(&pyr, &p_sky, &band, aw, ah, &fin, free_all, 2).ok_or_else(few)?;
    let cands: &[(bool, bool)] = if tie { &[(false, false), (true, true)] } else { &[(false, false), (false, true), (true, false), (true, true)] };
    let mut radial = Vec::new();
    let mut chosen: Option<(f64, Fit, Vec<Tile>, Vec<f64>)> = None;
    for &(ka, kb) in cands {
        let free = Free { ka, kb, tie };
        let mut m0 = f_free.model;
        if !ka {
            m0.p[4] = 0.0;
        }
        if !kb {
            m0.p[5] = 0.0;
        }
        let Some((f, t, e)) = tiles::final_fit(&pyr, &m0, &band, aw, ah, &fin, free, 2) else { continue };
        let bic = tiles::bic(&f);
        radial.push(RadialFit { k_a_free: ka, k_b_free: kb, bic, n: f.fun.len(), m: f.m, k_a: f.model.p[4], k_b: f.model.p[5], residual: tiles::spread(&e, ua) });
        if chosen.as_ref().is_none_or(|c| bic < c.0) {
            chosen = Some((bic, f, t, e));
        }
    }
    let (_, sky_fit, sky_tiles, sky_e) = chosen.ok_or_else(few)?;
    let skyline_residual = tiles::spread(&sky_e, ua);
    cancelled()?;

    // 5. The joint refit with the land, when the land's content agrees under
    // the skyline model (the sky is never an anchor).
    let land: Vec<f32> = sky.iter().map(|&s| if s { 0.0 } else { 1.0 }).collect();
    let (bw_sky, cov_sky) = warp_work(&wb.lum, &sky_fit.model, aw, ah);
    let ground = [AreaMask { area: Area::Ground, v: land }];
    let pre = tiers::assess(&wa.lum, &bw_sky, &cov_sky, &sky, &ground, ua);
    let g = &pre.regions[0].1;
    let land_agrees = g.finest_usable.is_some_and(|n| g.scales.iter().any(|s| s.name == n && s.norm_peak >= 0.8));
    let (mut model, mut sigma_fit, mut joint_used, mut joint_skyline) = (sky_fit.model, None, false, None);
    if land_agrees {
        let allow: Vec<bool> = sky.iter().zip(&band).map(|(&s, &b)| !s || b).collect();
        if let Ok((p_joint, _)) = tiles::run(&pyr, &model, &allow, aw, ah, &sched, sky_fit.free) {
            let t: Vec<Tile> = fin.iter().flat_map(|&st| tiles::measure(&pyr, st, &p_joint, &band, aw, ah)).filter(|t| t.peak > 0.6).collect();
            let s = tiles::spread(&tiles::along(&p_joint, &t), ua);
            joint_skyline = Some(s);
            if !t.is_empty() && s.p90 <= 1.5 * skyline_residual.p90 {
                model = p_joint;
                joint_used = true;
                sigma_fit = tiles::final_fit(&pyr, &p_joint, &allow, aw, ah, &fin, sky_fit.free, 1).map(|(f, _, _)| f);
            }
        }
    }
    let sigma_fit = sigma_fit.unwrap_or(sky_fit);
    cancelled()?;

    // B onto A's frame at the frame's size, lateral colour corrected.
    let model_frame = model.scaled(wa.k, wb.k);
    let lateral = fringe::lateral_colour(b);
    let scales = lateral.map_or([1.0; 3], |l| [l.s_r, 1.0, l.s_b]);
    let (b_on_a, covered) = fringe::warp(a, b, &model_frame, scales);
    cancelled()?;

    // 7. The tiers, on aligned B at the working size.
    let bw = area_down(a.w, a.h, wa.k, |i| lin_luma(&b_on_a[i]));
    let cov_w: Vec<bool> = area_down(a.w, a.h, wa.k, |i| if covered[i] { 1.0 } else { 0.0 }).v.iter().map(|&c| c >= 0.999).collect();
    let asm = tiers::assess(&wa.lum, &bw, &cov_w, &sky, &areas, ua);
    // The fitted scale between the frames, and B's px of its own frame into
    // A's full-resolution px (the mapping's uncertainty lives in B's frame).
    let (scale, rotation_deg) = model_frame.similarity_at_centre();
    let b_to_a_full = wb.k / scale * full_a;

    // 6. Coverage of A's skyline, and the mapping's uncertainty.
    let half = 256.0 * aw.max(ah) as f64 / 9568.0;
    let near = |x: f64, y: f64| sky_tiles.iter().any(|t| (x - t.p[0]).abs() <= half && (y - t.p[1]).abs() <= half);
    let fine = outline::skyline(&wa.lum, ((aw.max(ah) as f64 / 2392.0).round() as usize).max(1));
    let cols: Vec<(f64, bool)> = fine.x.iter().zip(&fine.y).filter(|(_, y)| y.is_finite()).map(|(&x, &y)| (x, near(x, y))).collect();
    let measured_share = cols.iter().filter(|c| c.1).count() as f32 / cols.len().max(1) as f32;
    let mut unmeasured_x = Vec::new();
    let mut run: Option<(f64, f64)> = None;
    for &(x, c) in cols.iter().chain(std::iter::once(&(f64::NAN, true))) {
        match (c, run) {
            (false, None) => run = Some((x, x)),
            (false, Some((s, _))) => run = Some((s, x)),
            (true, Some((s, e))) => {
                if e - s >= half {
                    unmeasured_x.push([(s * ua) as f32, (e * ua) as f32]);
                }
                run = None;
            }
            _ => {}
        }
    }
    let skl: Vec<[f64; 2]> = oa.x.iter().zip(&oa.y).filter(|(_, y)| y.is_finite()).map(|(&x, &y)| [x, y]).collect();
    let (skl_m, skl_u): (Vec<[f64; 2]>, Vec<[f64; 2]>) = skl.into_iter().partition(|p| near(p[0], p[1]));
    let max_sigma = |pts: &[[f64; 2]]| tiles::sigma(&sigma_fit, pts).iter().fold(0.0f64, |m, v| m.max(*v)) * b_to_a_full;
    let corners = [[0.0, 0.0], [a.w as f64, 0.0], [0.0, a.h as f64], [a.w as f64, a.h as f64]].map(|c| [c[0] / wa.k, c[1] / wa.k]);
    let corner_sigma = tiles::sigma(&sigma_fit, &corners);
    let sigma = Sigma {
        skyline_measured_max: max_sigma(&skl_m) as f32,
        skyline_unmeasured_max: (!skl_u.is_empty()).then(|| max_sigma(&skl_u) as f32),
        corners: [0, 1, 2, 3].map(|i| (corner_sigma[i] * b_to_a_full) as f32),
    };

    let mut fits = Vec::new();
    let mut regions = Vec::new();
    for ((fit, mut d), m) in asm.regions.iter().cloned().zip(&areas) {
        let pts: Vec<[f64; 2]> = (0..aw * ah).step_by(7).filter(|&k| m.v[k] >= 0.5).map(|k| [(k % aw) as f64 + 0.5, (k / aw) as f64 + 0.5]).collect();
        d.sigma_max = (tiles::sigma(&sigma_fit, &pts).iter().fold(0.0f64, |m, v| m.max(*v)) * b_to_a_full) as f32;
        fits.push(fit);
        regions.push(d);
    }

    // The residual left at each pixel: the fine-scale shift of its map tile
    // where the content agrees there.
    let maps = &asm.maps;
    let residual_px: Vec<f32> = (0..a.w * a.h)
        .into_par_iter()
        .map(|k| {
            if !covered[k] || maps.cols == 0 || maps.rows == 0 {
                return f32::NAN;
            }
            let (xw, yw) = (((k % a.w) as f64 + 0.5) / wa.k, ((k / a.w) as f64 + 0.5) / wa.k);
            let idx = |v: f64, n: usize| (((v - maps.tile as f64 / 2.0) / maps.step as f64).round().max(0.0) as usize).min(n - 1);
            match maps.sims[0][idx(yw, maps.rows) * maps.cols + idx(xw, maps.cols)] {
                Some(s) if s.norm_peak() >= 0.8 && !s.edge => (s.shift() * ua) as f32,
                _ => f32::NAN,
            }
        })
        .collect();

    // Both skylines read from their own light, as the prototype measures
    // them: the segmenter's sky is a guide whose border can sit tens of px
    // off the picture's (`super::silhouette`), which this number would
    // report instead of the alignment.
    let (contour_raised, contour_all) = contours(&wa.lum, &bw, &cov_w, &img::sky_otsu(&wa.lum, 2.0), ua);
    let p = &model_frame.p;
    let model_out = match model_frame.kind {
        Kind::Rotation { fa, fb } => ModelOut {
            form: "rotation",
            rotation_deg: (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().to_degrees(),
            ratio: fb * p[3].exp() / fa,
            k_a: p[4],
            k_b: p[5],
            k_a_free: sigma_fit.free.ka,
            k_b_free: sigma_fit.free.kb,
            tied: tie,
        },
        Kind::Planar => ModelOut { form: "planar", rotation_deg: p[2].to_degrees(), ratio: p[3].exp() * full_b / full_a, k_a: p[4], k_b: p[5], k_a_free: sigma_fit.free.ka, k_b_free: sigma_fit.free.kb, tied: tie },
    };
    let focal = |k: Kind, i: usize| match k {
        Kind::Rotation { fa, fb } => Some(if i == 0 { fa * full_a } else { fb * full_b }),
        Kind::Planar => None,
    };
    // The planar start's pan and offset are working px of A.
    if matches!(kind_frame, Kind::Planar) {
        start.pan = (start.pan_raw * ua) as f32;
        start.dtilt = (start.dtilt_raw * ua) as f32;
    }
    let detail = AlignDetail {
        work_a: (aw as u32, ah as u32),
        work_b: (wb.lum.w as u32, wb.lum.h as u32),
        px_a: wa.k,
        px_b: wb.k,
        focal_a_px: focal(kind_frame, 0),
        focal_b_px: focal(kind_frame, 1),
        start,
        fit_log,
        radial,
        model: model_out,
        skyline_residual,
        skyline_remeasured: Spread { n: asm.skyline.n, median: asm.skyline.median * ua as f32, p90: asm.skyline.p90 * ua as f32 },
        contour_raised,
        contour_all,
        edge_width: tiles::spread(&asm.edge, ua),
        sigma,
        coverage: Coverage { measured_share, columns: cols.len(), unmeasured_x },
        land_agrees,
        joint_used,
        joint_skyline,
        lateral_colour: lateral,
        regions,
        mapping: Some(model_frame),
    };
    let report = AlignReport {
        scale: (scale * full_b / full_a) as f32,
        rotation_deg: rotation_deg as f32,
        size_a: a.size(),
        size_b: b.size(),
        full_scale: full_a as f32,
        regions: fits,
        detail,
    };
    let aligned = Aligned { b_on_a: Frame { px: b_on_a, w: a.w, h: a.h, baked: a.baked.clone() }, covered, residual_px };
    Ok((aligned, report))
}

/// Contour-to-contour distance of the two skylines (`r4_align` step 4) on
/// the working copy (so to within one working px; the replace measures it
/// at full resolution on the silhouettes it uses), frame px: A's sky the
/// Otsu sky of its own light, B's sky cut on aligned B (Otsu on its blurred log luminance;
/// where B has no data above the horizon it counts as sky; the part
/// touching the top), each boundary's points measured to the other's
/// boundary, away from B's data edge — for the raised outline (above the
/// median horizon by 20 px) and for all of it.
fn contours(a: &Plane, b: &Plane, covered: &[bool], sky_a: &[bool], k: f64) -> (Spread, Spread) {
    let (w, h) = (a.w, a.h);
    let bnd_a = img::sky_boundary(sky_a, w, h);
    let rows: Vec<f64> = (0..w).step_by(8).filter_map(|c| (0..h).find(|&r| bnd_a[r * w + c]).map(|r| r as f64)).collect();
    let hz = img::median(&rows);
    let masked = Plane::new(w, h, b.v.iter().zip(covered).map(|(v, c)| if *c { *v } else { 0.0 }).collect()).blur(2.0);
    let lg: Vec<f32> = masked.v.iter().map(|v| v.max(1e-3).ln()).collect();
    let valid_lg: Vec<f32> = lg.iter().zip(covered).filter(|(_, c)| **c).map(|(v, _)| *v).collect();
    let thr = otsu(&valid_lg);
    let top: Vec<bool> = (0..w * h).map(|i| (lg[i] > thr && covered[i]) || (!covered[i] && ((i / w) as f64) < hz)).collect();
    let sky_b: Vec<bool> = top_component(&top, w, h).iter().zip(covered).map(|(s, c)| *s && *c).collect();
    let mut inner = covered.to_vec();
    for _ in 0..8 {
        inner = erode(&inner, w, h);
    }
    let bnd_b: Vec<bool> = boundary(&sky_b, w, h).iter().zip(&inner).map(|(b, i)| *b && *i).collect();
    let (db, da) = (distance(&bnd_b, w, h), distance(&bnd_a, w, h));
    let raised = |i: usize| ((i / w) as f64) < hz - 20.0;
    let collect = |only_raised: bool| -> Vec<f64> {
        let mut d: Vec<f64> = (0..w * h).filter(|&i| bnd_a[i] && inner[i] && (!only_raised || raised(i))).map(|i| db[i] as f64).collect();
        d.extend((0..w * h).filter(|&i| bnd_b[i] && (!only_raised || raised(i))).map(|i| da[i] as f64));
        d.retain(|v| v.is_finite());
        d
    };
    let s = |v: Vec<f64>| Spread { n: v.len(), median: (img::median(&v) * k) as f32, p90: (quantile(&v, 0.9) * k) as f32 };
    (s(collect(true)), s(collect(false)))
}
