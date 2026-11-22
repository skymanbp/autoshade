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
            solve_band(&s_img, &tgt_px, report, geometry, zone);
        }
    }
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
/// ([`converge_place`]); the raster released when the zone is not kept.
fn solve_band(s_img: &DynamicImage, tgt_px: &[[f32; 3]], report: &mut FitReport, g: Geometry, z: BandZone<'_>) {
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
    // The target is the source moved in place: its pixels pair one to one,
    // so there is no divergence to read and no correspondence to ask.
    match attach_one_zone(s_img, tgt_px, report, &mut frame_err, &attachment, None, None) {
        Some(zone) => {
            converge_place(s_img, tgt_px, report, zone.mask_index, &attachment);
            let _kept = z.raster.into_path();
        }
        None => z.raster.remove(),
    }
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
/// zone's moments at least 1% nearer the target's. The mask is the place's,
/// so nothing outside it moves; the frame-global fit is not re-read.
fn converge_place(s_img: &DynamicImage, tgt_px: &[[f32; 3]], report: &mut FitReport, index: usize, attachment: &ZoneAttachment) {
    let target_moments = zone_moments(tgt_px, &attachment.target_weights);
    let err = |px: &[[f32; 3]]| zone_err(&zone_moments(px, &attachment.source_weights), &target_moments);
    let mut current = fit::pixels_of(&render::develop_preview(s_img, &report.recipe));
    let (start, mut now) = (err(&current), err(&current));
    let mut rounds = 0usize;
    for _ in 0..PLACE_ROUNDS {
        let d = fit_zone_dials(&zone_moments(&current, &attachment.source_weights), &target_moments);
        let mut trial = report.recipe.clone();
        let Some(m) = trial.masks.get_mut(index) else { return };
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
                    ("before", format!("{start:.3}")),
                    ("after", format!("{now:.3}")),
                ],
            ),
        );
    }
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
