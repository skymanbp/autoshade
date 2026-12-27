//! ONE reverse fit, run the way every entry runs it: the CLI's `match`, the
//! desktop app's reverse-fit worker and the statement path of the analysis.
//!
//! The sequence after the source and the target are in one frame
//! ([`super::fit_target`]): with local areas, a fresh `mask-zone-sky` raster
//! claimed in the photo's develop folder and drawn in the source's frame, the
//! zoned fit (semantic regions, else luminance ranges, then spatial tiles);
//! without, the global fit; then the target-geometry note and the terminal
//! re-read at full size. It lived as a closure in each entry until the
//! statement path became the third; one function means the three cannot drift.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::recipe::EditRecipe;

/// The local-areas half of one fit: the photo whose develop folder holds the
/// claimed sky raster, the segmenter, and how many semantic regions it may use.
#[derive(Clone, Copy)]
pub struct ZonedRun<'a> {
    pub photo: &'a Path,
    pub seg: &'a crate::segment::SegmentOpts,
    pub regions: usize,
}

/// One fit's inputs.
#[derive(Clone, Copy)]
pub struct FitRun<'a> {
    /// The fit's source, already in the target's frame (a plate: its frame
    /// and camera registration ride the image).
    pub plate: &'a image::DynamicImage,
    /// The target and what its geometry measured.
    pub target: &'a super::FitTarget,
    /// The calibration the fit composes.
    pub base: &'a EditRecipe,
    pub options: crate::fit::FitOptions<'a>,
    /// `Some` = the zoned fit with local areas; `None` = the global fit.
    pub zoned: Option<ZonedRun<'a>>,
    /// The file the terminal full-size re-read renders (`None` = left as fitted).
    pub reread: Option<&'a Path>,
    pub sink: &'a dyn crate::diag::Sink,
}

/// Run one fit. Returns the report and, for a zoned fit, the raster it
/// CLAIMED (a fresh `mask-zone-sky[-N].png`; a caller that discards the
/// report deletes it). Fails only when the raster cannot be claimed or would
/// be written where the photo library is protected.
///
/// The plug-ins `run.base` carries are not part of the develop the fit solves
/// ([`with_modules`]).
pub fn run_fit(run: &FitRun<'_>) -> Result<(crate::fit::FitReport, Option<PathBuf>)> {
    if run.base.modules.iter().any(|a| a.on) {
        return with_modules(run);
    }
    let bare = EditRecipe { modules: Vec::new(), ..run.base.clone() };
    let (mut report, claimed) = run_develop(&FitRun { base: &bare, ..*run })?;
    report.recipe.modules = run.base.modules.clone();
    Ok((report, claimed))
}

/// A mean difference under half an 8-bit step is no visible difference: what
/// a plug-in must gain to stay on where the two pictures pair by pixel.
const PIXEL_QUANT: f32 = 0.5 / 255.0;

fn mean_abs(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    a.iter().zip(b).map(|(p, q)| (0..3).map(|c| (p[c] - q[c]).abs()).sum::<f32>()).sum::<f32>() / (3 * a.len().max(1)) as f32
}

/// What is left between `a` and `b` once each channel of `a` is put through
/// the best quadratic: the difference no tone or colour move of the whole
/// picture explains, which is where a glow or a beam shows before the develop
/// is solved.
fn shape_err(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    let mut total = 0.0f64;
    for c in 0..3 {
        let mut m = [[0.0f64; 4]; 3];
        for (p, q) in a.iter().zip(b) {
            let (x, y) = (f64::from(p[c]), f64::from(q[c]));
            let basis = [1.0, x, x * x];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += basis[i] * basis[j];
                }
                m[i][3] += basis[i] * y;
            }
        }
        for (i, row) in m.iter_mut().enumerate() {
            row[i] += 1e-6 * a.len() as f64;
        }
        for i in 0..3 {
            for j in i + 1..3 {
                let (pivot, f) = (m[i], m[j][i] / m[i][i]);
                for (v, p) in m[j].iter_mut().zip(pivot).skip(i) {
                    *v -= f * p;
                }
            }
        }
        let mut w = [0.0f64; 3];
        for i in (0..3).rev() {
            w[i] = (m[i][3] - (i + 1..3).map(|j| m[i][j] * w[j]).sum::<f64>()) / m[i][i];
        }
        total += a.iter().zip(b).map(|(p, q)| { let x = f64::from(p[c]); (w[0] + w[1] * x + w[2] * x * x - f64::from(q[c])).abs() }).sum::<f64>();
    }
    (total / (3 * a.len().max(1)) as f64) as f32
}

/// The fit with plug-ins switched on. The plain fit is solved first, and the
/// sliders are searched over its develop. It has already bent its curves to
/// what a plug-in did, though, so where the two pictures pair by pixel a
/// second way is tried: the plug-ins' own part is found on the unsolved
/// photo, taken off the target, the develop solved toward what is left and
/// the sliders searched again. The way that ends closer to the target ships;
/// a plug-in that does not earn its quantum is switched off.
fn with_modules(run: &FitRun<'_>) -> Result<(crate::fit::FitReport, Option<PathBuf>)> {
    use crate::custom::applied::{render, search, Applied};
    use crate::fit::pixels_of;
    let asked = &run.base.modules;
    let bare = EditRecipe { modules: Vec::new(), ..run.base.clone() };
    let plain = FitRun { base: &bare, ..*run };
    let (mut report, mut claimed) = run_develop(&plain)?;
    let paired = report.pairing == crate::fit::PairingScale::Pixel;
    let (small, target_small) = crate::fit::analysis_pair(run.plate, &run.target.image);
    let target = pixels_of(&target_small);
    let evidence = report.evidence.clone();
    let look = |px: &[[f32; 3]]| crate::fit::look_err_with_evidence(px, &target, &evidence);
    let quantum = if paired { PIXEL_QUANT } else { crate::fit::FIT_QUANT };
    let over = |recipe: &EditRecipe| -> (Vec<Applied>, f32) {
        let develop = crate::render::develop_preview(&small, recipe);
        search(asked, quantum, &|list| {
            let px = pixels_of(&render(develop.clone(), list));
            if paired { mean_abs(&px, &target) } else { look(&px) }
        })
    };
    let (mut found, err) = over(&report.recipe);
    if paired {
        let start = crate::render::develop_preview(&small, &bare);
        let (seen, _) = search(asked, PIXEL_QUANT, &|list| shape_err(&pixels_of(&render(start.clone(), list)), &target));
        if seen.iter().any(|a| a.on) {
            let whole = crate::render::develop_preview(run.plate, &bare);
            let (w, h) = (run.target.image.width(), run.target.image.height());
            let at = |img: &image::DynamicImage| crate::render::thumbnail_exact(img, w, h).to_rgb8();
            let (without, with) = (at(&whole), at(&render(whole.clone(), &seen)));
            let mut left = run.target.image.to_rgb8();
            for ((t, a), b) in left.iter_mut().zip(without.iter()).zip(with.iter()) {
                *t = (i16::from(*t) - (i16::from(*b) - i16::from(*a))).clamp(0, 255) as u8;
            }
            let left = super::FitTarget { image: image::DynamicImage::ImageRgb8(left), geometry: run.target.geometry };
            let (second, second_claimed) = run_develop(&FitRun { target: &left, ..plain })?;
            let (second_found, second_err) = over(&second.recipe);
            let loser = if second_err < err {
                let before = report.err_before;
                report = second;
                report.err_before = before;
                found = second_found;
                std::mem::replace(&mut claimed, second_claimed)
            } else {
                second_claimed
            };
            // The way not taken leaves no raster behind: it is this run's own.
            if let Some(p) = loser {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    let develop = crate::render::develop_preview(&small, &report.recipe);
    let (before, after) = (look(&pixels_of(&develop)), look(&pixels_of(&render(develop.clone(), &found))));
    let used: Vec<String> = found.iter().filter(|a| a.on).map(|a| a.module.title.clone()).collect();
    report.recipe.modules = found;
    report.err_after = after;
    use crate::rationale::{keys, Note};
    let note = if used.is_empty() {
        Note::new(keys::FIT_MODULES_UNUSED, vec![])
    } else {
        Note::new(keys::FIT_MODULES_USED, vec![("modules", used.join(", ")), ("before", format!("{before:.4}")), ("after", format!("{after:.4}"))])
    };
    crate::rationale::push_note(&mut report.recipe.rationale, &mut report.notes, note);
    Ok((report, claimed))
}

/// The develop alone.
fn run_develop(run: &FitRun<'_>) -> Result<(crate::fit::FitReport, Option<PathBuf>)> {
    let (mut report, claimed) = match run.zoned {
        Some(z) => {
            // Drawn in the source's frame, and marked so (`render::fit_raster_frame`).
            let mask = crate::store::OwnedRaster::claim(z.photo, "mask-zone-sky")?
                .with_frame(crate::render::fit_raster_frame(run.plate, run.base));
            super::guard_readonly(mask.path(), z.photo)?;
            let report = crate::fit_zoned::fit_recipe_zoned_with_regions(
                run.plate,
                &run.target.image,
                z.seg,
                &mask,
                run.base,
                run.options,
                z.regions.min(crate::fit_zoned::semantic::MAX_SEMANTIC_REGIONS),
            );
            (report, Some(mask.into_path()))
        }
        None => (crate::fit::fit_recipe_from_with(run.plate, &run.target.image, run.base, run.options), None),
    };
    super::note_target_geometry(&mut report, run.target.geometry);
    super::reread_at_full_size(&mut report, run.reread, run.plate, &run.target.image, run.base, run.sink);
    Ok((report, claimed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom::applied::{render, Applied};

    /// A fit toward the photo with a glow on it, the glow plug-in switched on:
    /// the result carries the plug-in and stands closer to the target than the
    /// develop alone; switched off, it stays off and the fit is the plain one.
    /// Catches: plug-ins lost on the way through the fit, or one used that the
    /// photographer had switched off.
    #[test]
    fn a_fit_uses_the_plug_ins_that_are_on_and_only_those() {
        let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            let lamp = [(24i32, 20i32), (60, 36), (80, 16)].iter().any(|(a, b)| (x as i32 - a).pow(2) + (y as i32 - b).pow(2) < 14);
            let v = if lamp { 250 } else { 30 + ((x / 6 + y / 6) % 5) as u8 * 12 };
            image::Rgb([v, v, (f32::from(v) * 0.9) as u8])
        }));
        let mut glow = Applied::new(crate::custom::tests::glow("glow"));
        glow.module.script = "h = blur(src * smoothstep(0.5, 0.8, luma(src)), 40)\nout = src + (1 - src) * clamp(h * strength * 3, 0, 1)".into();
        glow.values[0] = 0.9;
        let target = crate::pipeline::FitTarget { image: render(photo.clone(), std::slice::from_ref(&glow)), geometry: crate::pipeline::TargetGeometry::Unmoved };
        let plate = crate::render::Plate::baked(photo);
        glow.values[0] = 0.3;
        let fit = |on: bool| {
            let base = EditRecipe { modules: vec![Applied { on, ..glow.clone() }], ..Default::default() };
            let options = crate::fit::FitOptions { strength: crate::recipe::GradeStrength::new(1.0), provider: None };
            run_fit(&FitRun { plate: &plate, target: &target, base: &base, options, zoned: None, reread: None, sink: crate::diag::silent() }).unwrap().0
        };
        let (with, without) = (fit(true), fit(false));
        let shown = |r: &EditRecipe| mean_abs(&crate::fit::pixels_of(&render(crate::render::develop_preview(&plate, r), &r.modules)), &crate::fit::pixels_of(&target.image));
        let (near, far) = (shown(&with.recipe), shown(&without.recipe));
        eprintln!("PLUGFIT near {near} far {far} on {} slider {:?} err {} ; off err {}", with.recipe.modules[0].on, with.recipe.modules[0].values, with.err_after, without.err_after);
        assert!(!without.recipe.modules[0].on && without.recipe.modules[0].values == [0.3]);
        assert!(with.recipe.modules[0].on && near < 0.7 * far);
    }
}
