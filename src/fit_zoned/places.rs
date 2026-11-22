//! A look statement's PLACES as zones of their own.
//!
//! A stated look may move a small object or a band of the frame on its own
//! (`advisor::place`). Fitted as part of the whole target, such a move is
//! followed only by what the fit has at that scale — the 12-column colour
//! field and the spatial tiles — and both smear a small object's change into
//! its neighbours (the live cafe run of 2026-11-22: a deep-red sign left a
//! magenta halo in the sky around it, mean ΔE 1.95 against the target in a
//! ring 2-6 % of the frame width outside the sign, where the frame itself was
//! 0.88 from it). So the caller fits the frame WITHOUT the places first, and
//! each place is then solved here, inside its own soft mask, by the zone
//! estimator every semantic zone uses (`one_zone::attach_one_zone`): a
//! Bitmap-masked local adjustment that renders only through that mask, so the
//! place's change cannot leave it.

use super::*;

/// One place to solve: its stable ASCII tag (the rationale's), its display
/// name, its soft mask in the source's frame, and the raster it ships on —
/// freshly claimed by the caller, removed here when the place is not kept.
pub struct PlaceZone<'a> {
    pub label: String,
    pub name: String,
    pub mask: &'a GrayImage,
    pub raster: crate::store::OwnedRaster,
}

/// Solve each place against `target` (the frame WITH the places' moves) on
/// top of `report`'s recipe (the fit of the frame without them), in the
/// place's three TONAL BANDS — its shadows, midtones and highlights, as the
/// statement moved it — each a zone of its own inside the place's soft mask,
/// kept when the zone gates accept it. Nothing to do — and nothing touched —
/// without places.
pub fn attach_place_zones(src: &DynamicImage, target: &DynamicImage, report: &mut FitReport, places: Vec<PlaceZone<'_>>) {
    if places.is_empty() {
        return;
    }
    let (s_img, t_img) = fit::analysis_pair(src, target);
    let tgt_px = fit::pixels_of(&t_img);
    // A place is judged on ITS OWN pixels only. Its mask confines it — the
    // pixels outside cannot move — and the frame-global distribution reading,
    // the guard every semantic zone gets (`fit::ships_local`), refuses the
    // very correction a place asks for: on the live cafe dump the sign's
    // midtones landed their own pixels from residual 0.077 to 0.006 and were
    // dropped because the frame's hue-band reading rose 0.0024 against a
    // 0.0019 allowance. So the guard is given no frame to protect, for every
    // band alike (`solve_band`).
    let geometry = Geometry { analysis: (s_img.width(), s_img.height()), target: (t_img.width(), t_img.height()) };
    let tgt_lab: Vec<[f32; 3]> = tgt_px.iter().map(fit::cie_lab).collect();
    let paired = Paired { px: &tgt_px, lab: &tgt_lab };
    for p in places {
        let bands = tonal_bands(src, p.mask);
        let mut rasters = Vec::with_capacity(bands.len());
        for _ in 1..bands.len() {
            // A prefix of its own: a sibling must never take the first
            // band's name, whatever is on disk yet.
            match p.raster.claim_sibling("mask-zone-place-band") {
                Ok(r) => rasters.push(r),
                Err(e) => note_failure(report, &anyhow::Error::from(e)),
            }
        }
        rasters.insert(0, p.raster);
        for ((band, mask), raster) in bands.iter().zip(rasters) {
            let zone = BandZone { label: format!("{}-{band}", p.label), name: format!("{} ({band})", p.name), mask, raster };
            solve_band(&s_img, paired, report, geometry, zone);
        }
    }
}

/// The target on the analysis grid, as pixels and as CIELAB.
#[derive(Clone, Copy)]
struct Paired<'a> {
    px: &'a [[f32; 3]],
    lab: &'a [[f32; 3]],
}

/// The mean CIE76 distance of `px` from the target over `weights`: what a
/// place is judged on, pixel by pixel. Zone MOMENTS (a mean and a chroma)
/// cannot tell a band that moved like the target from one whose mean was hit
/// by blowing half of it out and crushing the rest — the live canyon of
/// 2026-11-22 (`converge_place`).
fn pixel_err(px: &[[f32; 3]], target_lab: &[[f32; 3]], weights: &[f32]) -> f32 {
    let (mut sum, mut total) = (0.0f64, 0.0f64);
    for ((p, t), &w) in px.iter().zip(target_lab).zip(weights) {
        if w <= 0.0 {
            continue;
        }
        let l = fit::cie_lab(p);
        let d = ((l[0] - t[0]).powi(2) + (l[1] - t[1]).powi(2) + (l[2] - t[2]).powi(2)).sqrt();
        sum += f64::from(w) * f64::from(d);
        total += f64::from(w);
    }
    if total > 0.0 { (sum / total) as f32 } else { 0.0 }
}

#[derive(Clone, Copy)]
struct Geometry {
    analysis: (u32, u32),
    target: (u32, u32),
}

struct BandZone<'a> {
    label: String,
    name: String,
    mask: &'a GrayImage,
    raster: crate::store::OwnedRaster,
}

fn note_failure(report: &mut FitReport, e: &anyhow::Error) {
    crate::rationale::push_note(
        &mut report.recipe.rationale,
        &mut report.notes,
        crate::rationale::Note::new(crate::rationale::keys::ZONED_UNAVAILABLE, vec![("e", crate::rationale::error_line(e))]),
    );
}

/// One tonal band of one place: its raster written, its zone solved by the
/// estimator every semantic zone uses and chased in a closed loop
/// ([`converge_place`]), and KEPT only when it brings the band's own pixels
/// at least 1% nearer the target ([`pixel_err`]) than the recipe without it
/// — otherwise the recipe and notes are put back as they were, the raster
/// released, and a note says so. The estimator's own gates read moments
/// with the frame guard off (`attach_place_zones`), so this is the one
/// reading that sees the band pixel by pixel.
fn solve_band(s_img: &DynamicImage, tgt: Paired<'_>, report: &mut FitReport, g: Geometry, z: BandZone<'_>) {
    let mut frame_err = f32::INFINITY;
    if let Err(e) = z.raster.save_mask(z.mask) {
        z.raster.remove();
        note_failure(report, &e);
        return;
    }
    let attachment = ZoneAttachment {
        source_weights: mask_weights(z.mask, g.analysis.0, g.analysis.1),
        target_weights: mask_weights(z.mask, g.target.0, g.target.1),
        coverage: None,
        mask: MaskGeometry::Bitmap { path: z.raster.path().to_string_lossy().into_owned() },
        components: Vec::new(),
        range: None,
        name: z.name,
        role: MaskRole::Custom,
        inverted: false,
        label: z.label,
        // A place is the model's own selection, as small as the object it
        // names; the estimator's pixel floor (`MIN_MASK_PIXELS`) still stands
        // under it.
        min_share: crate::advisor::place::MIN_PLACE_SHARE as f32,
    };
    let without = pixel_err(&fit::pixels_of(&render::develop_preview(s_img, &report.recipe)), tgt.lab, &attachment.source_weights);
    let saved = (report.recipe.clone(), report.notes.clone());
    // The target is the source moved in place: its pixels pair one to one,
    // so there is no divergence to read and no correspondence to ask.
    let Some(zone) = attach_one_zone(s_img, tgt.px, report, &mut frame_err, &attachment, None, None) else {
        z.raster.remove();
        return;
    };
    let with = converge_place(s_img, tgt, report, zone.mask_index, &attachment);
    if settle_band(report, saved, &attachment.label, without, with) {
        let _kept = z.raster.into_path();
    } else {
        z.raster.remove();
    }
}

/// Keep the band zone just attached when it brought the band's pixels at
/// least 1% nearer the target (`with` against `without`, mean ΔE); else put
/// the recipe and notes back as they were before it (`saved`) and note why.
/// Returns whether the zone is kept.
fn settle_band(
    report: &mut FitReport,
    saved: (crate::recipe::EditRecipe, Vec<crate::rationale::Note>),
    label: &str,
    without: f32,
    with: f32,
) -> bool {
    if with < without * 0.99 {
        return true;
    }
    (report.recipe, report.notes) = saved;
    crate::rationale::push_note(
        &mut report.recipe.rationale,
        &mut report.notes,
        crate::rationale::Note::new(
            crate::rationale::keys::PLACE_ZONE_DROPPED,
            vec![("label", label.to_string()), ("before", format!("{without:.2}")), ("after", format!("{with:.2}"))],
        ),
    );
    false
}

/// The place's mask split into its shadows, midtones and highlights — the
/// three tonal zones the statement states a place's colour in — by the
/// source's own L* against the place's weighted terciles, the band edges
/// softened over a sixth of the midtone span (at least 2 L*), so the three
/// masks sum to the place's and meet without a seam. A band that holds next
/// to nothing of the place is left out.
fn tonal_bands(src: &DynamicImage, mask: &GrayImage) -> Vec<(&'static str, GrayImage)> {
    let (w, h) = (src.width(), src.height());
    let mask = if mask.dimensions() == (w, h) {
        mask.clone()
    } else {
        image::imageops::resize(mask, w, h, image::imageops::FilterType::Triangle)
    };
    let lab = crate::advisor::look::lab_of_image(&src.to_rgb8());
    let l: Vec<f32> = lab.iter().map(|p| p[0]).collect();
    let weight: Vec<f32> = mask.pixels().map(|p| f32::from(p.0[0]) / 255.0).collect();
    let q = crate::advisor::look::weighted_quantiles(&l, &weight, &[1.0 / 3.0, 2.0 / 3.0]);
    let (e1, e2) = (q[0] as f32, q[1] as f32);
    let soft = ((e2 - e1) / 6.0).max(2.0);
    let step = |v: f32, edge: f32| {
        let t = ((v - (edge - soft)) / (2.0 * soft)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let total: f64 = weight.iter().map(|&v| f64::from(v)).sum::<f64>().max(1e-9);
    let mut out = Vec::with_capacity(3);
    for (name, k) in [("shadows", 0usize), ("midtones", 1), ("highlights", 2)] {
        let part: Vec<f32> = l
            .iter()
            .zip(&weight)
            .map(|(&v, &m)| {
                let (lo, hi) = (1.0 - step(v, e1), step(v, e2));
                m * match k {
                    0 => lo,
                    2 => hi,
                    _ => (1.0 - lo - hi).max(0.0),
                }
            })
            .collect();
        let share = part.iter().map(|&v| f64::from(v)).sum::<f64>() / total;
        if share * total / weight.len().max(1) as f64 >= crate::advisor::place::MIN_PLACE_SHARE {
            out.push((name, GrayImage::from_fn(w, h, |x, y| image::Luma([(part[(y * w + x) as usize] * 255.0).round() as u8]))));
        }
    }
    out
}

/// The most closed-loop rounds one place's exposure and colour gains get.
pub const PLACE_ROUNDS: usize = 6;

/// A place's recolour, chased in a closed loop on its own pixels.
///
/// The zone estimator solves its exposure and per-channel gains ONCE, from
/// the moments of the render before its own saturation step; a semantic zone
/// asks for a gentle shift and lands. A place asks for what the brief names —
/// on the live cafe dump a near-neutral sign (mean a* 8) made a deep red (a* 36,
/// b* 21) — and the one-shot solve, with its saturation at the zone cap, left
/// it at mean ΔE 19.4 from the target (22.98 untouched). So the place's dials
/// are re-solved on the render they produce (the same `fit_zone_dials`
/// against the zone's own target moments, composed onto the shipped dials,
/// each held to the zone law's range), a round kept only when it brings the
/// zone's PIXELS at least 1% nearer the target's ([`pixel_err`]). Judged on
/// the moments alone, the loop chased a mean the band could reach only by
/// tearing it apart: on the live canyon of 2026-11-22 the far mesas'
/// midtones went to +1.3 EV with gains [2.57, 0.74, 0.29] — blown pale
/// slabs over dark silhouettes. The mask is the place's, so nothing outside
/// it moves; the frame-global fit is not re-read. Returns the band's pixel
/// distance as the recipe now renders it.
fn converge_place(s_img: &DynamicImage, tgt: Paired<'_>, report: &mut FitReport, index: usize, attachment: &ZoneAttachment) -> f32 {
    let target_moments = zone_moments(tgt.px, &attachment.target_weights);
    let err = |px: &[[f32; 3]]| pixel_err(px, tgt.lab, &attachment.source_weights);
    let mut current = fit::pixels_of(&render::develop_preview(s_img, &report.recipe));
    let (start, mut now) = (err(&current), err(&current));
    let mut rounds = 0usize;
    for _ in 0..PLACE_ROUNDS {
        let d = fit_zone_dials(&zone_moments(&current, &attachment.source_weights), &target_moments);
        let mut trial = report.recipe.clone();
        let Some(m) = trial.masks.get_mut(index) else { return now };
        m.exposure_ev = ((m.exposure_ev + d.exposure_ev).clamp(-ZONE_EV_LIMIT, ZONE_EV_LIMIT) * 10.0).round() / 10.0;
        let g = m.color_gains.unwrap_or([1.0; 3]);
        m.color_gains = Some(std::array::from_fn(|c| ((g[c] * d.color_gains[c]).clamp(0.05, 8.0) * 100.0).round() / 100.0));
        let px = fit::pixels_of(&render::develop_preview(s_img, &trial));
        let e = err(&px);
        if e >= now * 0.99 {
            break;
        }
        report.recipe = trial;
        current = px;
        now = e;
        rounds += 1;
    }
    if rounds > 0 {
        crate::rationale::push_note(
            &mut report.recipe.rationale,
            &mut report.notes,
            crate::rationale::Note::new(
                crate::rationale::keys::PLACE_ZONE_CONVERGED,
                vec![
                    ("label", attachment.label.clone()),
                    ("n", rounds.to_string()),
                    ("before", format!("{start:.2}")),
                    ("after", format!("{now:.2}")),
                ],
            ),
        );
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grey-green field with a small blue square in it, and the target: the
    /// square alone made a deep red.
    fn pair() -> (DynamicImage, DynamicImage, GrayImage) {
        let (w, h) = (192u32, 128u32);
        let inside = |x: u32, y: u32| (80..112).contains(&x) && (48..80).contains(&y);
        let src = DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            if inside(x, y) { image::Rgb([60, 80, 150]) } else { image::Rgb([110 + (x % 7) as u8, 130 + (y % 5) as u8, 100]) }
        }));
        let tgt = DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            let s = src.as_rgb8().unwrap().get_pixel(x, y).0;
            if inside(x, y) { image::Rgb([170, 30, 35]) } else { image::Rgb(s) }
        }));
        let mask = GrayImage::from_fn(w, h, |x, y| image::Luma([if inside(x, y) { 255 } else { 0 }]));
        (src, tgt, mask)
    }

    /// A place's adjustment stays inside its mask: solved as a zone of its own,
    /// the square moves toward the target red while every pixel outside the
    /// mask renders exactly as the fit without the place.
    ///
    /// MUTATION: ship the place's change as a global move (or with no mask) —
    /// pixels outside the square move and the leak assertion goes red; drop
    /// the attachment — the square does not move and the first assertion goes
    /// red.
    #[test]
    fn a_place_zone_moves_its_object_and_nothing_outside_its_mask() {
        let (src, tgt, mask) = pair();
        let dir = std::env::temp_dir().join(format!("autoshade-place-zone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raster = crate::store::OwnedRaster::scratch(dir.join("mask-zone-place.png"));
        let mut report = fit::fit_recipe(&src, &src);
        let before = render::develop_preview(&src, &report.recipe).to_rgb8();
        attach_place_zones(
            &src,
            &tgt,
            &mut report,
            vec![PlaceZone { label: "place-1".into(), name: "the sign".into(), mask: &mask, raster }],
        );
        assert!(!report.recipe.masks.is_empty(), "{}", report.recipe.rationale);
        assert!(report.recipe.masks.iter().all(|m| m.name.starts_with("the sign (")), "one zone per tonal band of the place");
        let after = render::develop_preview(&src, &report.recipe).to_rgb8();
        let t = tgt.to_rgb8();
        let dist = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).map(|(x, y)| (i32::from(*x) - i32::from(y)).abs()).sum::<i32>();
        let (cx, cy) = (96, 64);
        assert!(
            dist(after.get_pixel(cx, cy).0, t.get_pixel(cx, cy).0) < dist(before.get_pixel(cx, cy).0, t.get_pixel(cx, cy).0) / 2,
            "the square moves toward the red: {:?} -> {:?}, target {:?}",
            before.get_pixel(cx, cy),
            after.get_pixel(cx, cy),
            t.get_pixel(cx, cy)
        );
        let leak = after
            .enumerate_pixels()
            .filter(|(x, y, _)| mask.get_pixel(*x, *y).0[0] == 0)
            .map(|(x, y, p)| dist(p.0, before.get_pixel(x, y).0))
            .max()
            .unwrap_or(0);
        assert!(leak <= 3, "outside the mask the render is the fit without the place: worst {leak} codes");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A band zone is kept only when it brought the band's own PIXELS at
    /// least 1% nearer the target; one that did not is taken back whole —
    /// the recipe and the notes exactly as before it — and a note says so.
    ///
    /// MUTATION: keep the zone whatever its pixels read (`settle_band`
    /// returning true) — the zone that left its band no nearer stays in the
    /// recipe and the first assertions go red; restore the recipe but not
    /// the notes — the estimator's own note survives and the note count
    /// assertion goes red.
    #[test]
    fn a_place_band_that_brings_its_pixels_no_nearer_is_taken_back() {
        let (src, _, _) = pair();
        let mut report = fit::fit_recipe(&src, &src);
        let saved = (report.recipe.clone(), report.notes.clone());
        let attach = |report: &mut FitReport| {
            report.recipe.masks.push(crate::recipe::LocalAdjustment { exposure_ev: 1.3, ..Default::default() });
            crate::rationale::push_note(
                &mut report.recipe.rationale,
                &mut report.notes,
                crate::rationale::Note::new(crate::rationale::keys::ZONED_UNAVAILABLE, vec![("e", "the estimator's own".into())]),
            );
        };
        attach(&mut report);
        assert!(!settle_band(&mut report, saved.clone(), "place-1-midtones", 5.0, 4.98), "under 1% nearer: taken back");
        assert!(report.recipe.masks.is_empty(), "the recipe as it was before the zone");
        assert_eq!(report.notes.len(), saved.1.len() + 1, "the notes as they were, plus the one saying why");
        assert_eq!(report.notes.last().map(|n| n.key), Some(crate::rationale::keys::PLACE_ZONE_DROPPED));
        assert!(report.recipe.rationale.contains("place-1-midtones was left to the rest of the fit"), "{}", report.recipe.rationale);
        attach(&mut report);
        let saved = (crate::recipe::EditRecipe::default(), Vec::new());
        assert!(settle_band(&mut report, saved, "place-1-midtones", 5.0, 4.0), "20% nearer: kept");
        assert_eq!(report.recipe.masks.len(), 1);
    }

    /// No places: nothing is read, nothing changes — the fit without places is
    /// the deliverable byte for byte.
    ///
    /// MUTATION: run the zone pass before the emptiness check (a re-render, a
    /// note) — the recipe differs and this goes red.
    #[test]
    fn without_places_the_report_is_untouched() {
        let (src, tgt, _) = pair();
        let mut report = fit::fit_recipe(&src, &src);
        let before = report.recipe.clone();
        attach_place_zones(&src, &tgt, &mut report, Vec::new());
        assert_eq!(report.recipe, before);
    }
}
