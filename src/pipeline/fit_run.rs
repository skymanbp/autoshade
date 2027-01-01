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
    /// The plug-ins the fit may switch on by itself
    /// ([`crate::custom::plug_ins`]), tried where `base` carries none of that
    /// name: one it carries switched off is the photographer's choice, and
    /// stays off. Empty = only those switched on are used.
    pub offered: &'a [crate::custom::Module],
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
    if !run.offered.is_empty() || run.base.modules.iter().any(|a| a.on) {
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

/// The long edge the plug-ins' sliders are searched at where the pictures pair
/// by pixel: a search draws them about a thousand times, and their lengths are
/// shares of the frame.
const SEARCH_EDGE: u32 = 192;

fn at_search_size(img: &image::DynamicImage) -> image::DynamicImage {
    let long = img.width().max(img.height());
    if long <= SEARCH_EDGE {
        return img.clone();
    }
    let side = |v: u32| (v * SEARCH_EDGE / long).max(1);
    crate::render::thumbnail_exact(img, side(img.width()), side(img.height()))
}

/// How far each pixel of `a` is from its own in `b`.
fn apart(a: &[[f32; 3]], b: &[[f32; 3]]) -> Vec<f32> {
    a.iter().zip(b).map(|(p, q)| (0..3).map(|c| (p[c] - q[c]).abs()).sum::<f32>() / 3.0).collect()
}

fn mean(v: &[f32]) -> f32 {
    (v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len().max(1) as f64) as f32
}

/// What a plug-in brings, read on ITS OWN pixels, those it changes by a step
/// of 8 bits: how much closer to the target they are with it. Read on the
/// whole frame a light in one corner earns its gain times its share, and
/// nothing local would ever stay on; the frame is the guard only, no further
/// from the target than without (the local corrections' own ship law,
/// `fit::look`). `left` is what each pixel of a picture still lacks.
fn own_gain(with: &[[f32; 3]], without: &[[f32; 3]], left: &dyn Fn(&[[f32; 3]]) -> Vec<f32>) -> f32 {
    let (after, before) = (left(with), left(without));
    if mean(&after) > mean(&before) {
        return 0.0;
    }
    let own = (0..with.len()).filter(|&i| (0..3).any(|c| (with[i][c] - without[i][c]).abs() > PIXEL_QUANT));
    mean(&own.map(|i| before[i] - after[i]).collect::<Vec<_>>())
}

/// What is left at each pixel between `a` and `b` once each channel of `a` is put through
/// the best quadratic: the difference no tone or colour move of the whole
/// picture explains, which is where a glow or a beam shows before the develop
/// is solved.
fn shape_left(a: &[[f32; 3]], b: &[[f32; 3]]) -> Vec<f32> {
    let mut left = vec![0.0f32; a.len().min(b.len())];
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
        for ((l, p), q) in left.iter_mut().zip(a).zip(b) {
            let x = f64::from(p[c]);
            *l += (w[0] + w[1] * x + w[2] * x * x - f64::from(q[c])).abs() as f32 / 3.0;
        }
    }
    left
}

/// The fit with plug-ins. The plain fit is solved first, and the
/// sliders are searched over its develop. That develop has already brightened
/// and painted the frame to stand in for what a plug-in did, though, so a
/// second way is tried: the plug-ins' own part is found over the whole-frame
/// develop alone, taken off the target, the develop solved toward what is left
/// and the sliders searched again. The way that ends closer to the target
/// ships, both read as the first one's pairing says. That pairing is no reason
/// to leave the second out: a strong light blurs the frame enough to be taken
/// for another picture. A plug-in that does not earn its quantum on its own
/// pixels is switched off.
///
/// An offered plug-in, one the photo does not carry, has to show that its
/// light is there: the photo plus a light is the target only if, without that
/// light, the two are one picture. Each is read ALONE, at its defaults, on its
/// own part as above, and its light is taken off the target. One that earns
/// its quantum and leaves the two closer to one picture (the reading that
/// decides the pairing, [`crate::fit::divergence_pair_for`]) is a candidate.
/// The one that leaves them closest joins first, and each next one only if its
/// light brings them closer still: a second plug-in can stand in for a part of
/// the first one's light and earn by it, but it leaves marks of its own. With
/// all their light off the two must pair by pixel, or none of them joins. The
/// reading over the solved develop has no say: it compares colours where the
/// pictures do not pair, and there a plug-in stands in for a colour move.
///
/// Those that joined are then the photo's own for all of the above, and leave
/// the list again when they end off. With none on the photo, and none joined or
/// none of those left on, the plain fit is the answer, untouched.
fn with_modules(run: &FitRun<'_>) -> Result<(crate::fit::FitReport, Option<PathBuf>)> {
    use crate::custom::applied::{render, search, Applied, Ruler, APPLIED_MAX};
    use crate::fit::pixels_of;
    let carried = &run.base.modules;
    let bare = EditRecipe { modules: Vec::new(), ..run.base.clone() };
    let plain = FitRun { base: &bare, ..*run };
    let (mut report, mut claimed) = run_develop(&plain)?;
    let paired = report.pairing == crate::fit::PairingScale::Pixel;
    let had_on = carried.iter().any(|a| a.on);
    let (small, target_small) = crate::fit::analysis_pair(run.plate, &run.target.image);
    let target = pixels_of(&target_small);
    let near = pixels_of(&at_search_size(&target_small));
    let evidence = report.evidence.clone();
    let look = |px: &[[f32; 3]]| crate::fit::look_err_with_evidence(px, &target, &evidence);
    let over = |recipe: &EditRecipe, from: &[Applied]| -> (Vec<Applied>, f32) {
        let develop = crate::render::develop_preview(&small, recipe);
        let develop = if paired { at_search_size(&develop) } else { develop };
        let draw = |list: &[Applied]| pixels_of(&render(develop.clone(), list));
        if paired {
            let left = |px: &[[f32; 3]]| apart(px, &near);
            search(from, &Ruler { draw: &draw, err: &|px| mean(&left(px)), gain: &|a, b| own_gain(a, b, &left), quantum: PIXEL_QUANT })
        } else {
            search(from, &Ruler { draw: &draw, err: &look, gain: &|a, b| look(b) - look(a), quantum: crate::fit::FIT_QUANT })
        }
    };
    // In the look's own light: over the unsolved photo a light is
    // measured in the photo's brightness, not the target's. And with the
    // tone free to give way ([`shape_left`]): this develop has already
    // brightened the frame to stand in for the light.
    let frame = EditRecipe { masks: bare.masks.clone(), colour_field: bare.colour_field.clone(), ..report.recipe.clone() };
    let start = at_search_size(&crate::render::develop_preview(&small, &frame));
    let left = |px: &[[f32; 3]]| shape_left(px, &near);
    let draw = |list: &[Applied]| pixels_of(&render(start.clone(), list));
    let over_frame = |from: &[Applied]| search(from, &Ruler { draw: &draw, err: &|px| mean(&left(px)), gain: &|a, b| own_gain(a, b, &left), quantum: PIXEL_QUANT }).0;
    // The target without the light `list` puts on the photo.
    let without_light = |list: &[Applied]| -> super::FitTarget {
        let whole = crate::render::develop_preview(run.plate, &frame);
        let (w, h) = (run.target.image.width(), run.target.image.height());
        let at = |img: &image::DynamicImage| crate::render::thumbnail_exact(img, w, h).to_rgb8();
        let (without, with) = (at(&whole), at(&render(whole.clone(), list)));
        let mut left = run.target.image.to_rgb8();
        for ((t, a), b) in left.iter_mut().zip(without.iter()).zip(with.iter()) {
            *t = (i16::from(*t) - (i16::from(*b) - i16::from(*a))).clamp(0, 255) as u8;
        }
        super::FitTarget { image: image::DynamicImage::ImageRgb8(left), geometry: run.target.geometry }
    };
    // How far the photo and the target are from one picture without that
    // light, and whether they pair by pixel.
    let one_picture = |list: &[Applied]| -> (f32, bool) {
        let read = crate::fit::divergence_pair_for(run.plate, &without_light(list).image, &bare);
        (read.fine.map_or(f32::INFINITY, |r| r.d), read.scale() == crate::fit::PairingScale::Pixel)
    };
    let mut asked = carried.clone();
    let mut seen = if had_on { over_frame(&asked) } else { asked.clone() };
    let new = run.offered.iter().filter(|m| carried.iter().all(|a| a.module.name != m.name)).map(|m| Applied::new(m.clone()));
    let bar = report.divergence.map_or(f32::INFINITY, |r| r.d);
    let mut earned: Vec<(f32, Applied)> = new
        .filter_map(|one| {
            let found = over_frame(std::slice::from_ref(&one));
            let far = if found[0].on { one_picture(&found).0 } else { f32::INFINITY };
            (far < bar).then_some((far, one))
        })
        .collect();
    if !earned.is_empty() {
        earned.sort_by(|a, b| a.0.total_cmp(&b.0));
        let own = (asked.clone(), seen.clone());
        let mut now = if seen.iter().any(|a| a.on) { one_picture(&seen) } else { (bar, paired) };
        for (_, one) in earned {
            if asked.len() >= APPLIED_MAX {
                break;
            }
            let more = [asked.clone(), vec![one]].concat();
            let found = over_frame(&more);
            let read = if found[asked.len()].on { one_picture(&found) } else { continue };
            if read.0 < now.0 {
                (asked, seen, now) = (more, found, read);
            }
        }
        if !now.1 {
            (asked, seen) = own;
        }
    }
    if !asked.iter().any(|a| a.on) {
        report.recipe.modules = asked;
        return Ok((report, claimed));
    }
    let (mut found, err) = over(&report.recipe, &asked);
    if seen.iter().any(|a| a.on) {
        let left = without_light(&seen);
        let (second, second_claimed) = run_develop(&FitRun { target: &left, ..plain })?;
        let (second_found, second_err) = over(&second.recipe, &seen);
        // A develop solved toward less light is no answer without the light.
        let loser = if second_err < err && (had_on || second_found.iter().any(|a| a.on)) {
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
    // One the photo never had, and that ended off, leaves no row behind.
    let joined = found.split_off(carried.len());
    found.extend(joined.into_iter().filter(|a| a.on));
    if !had_on && !found.iter().any(|a| a.on) {
        report.recipe.modules = found;
        return Ok((report, claimed));
    }
    let develop = crate::render::develop_preview(&small, &report.recipe);
    let (before, after) = (look(&pixels_of(&develop)), look(&pixels_of(&render(develop.clone(), &found))));
    let used: Vec<String> = found.iter().filter(|a| a.on).map(|a| a.module.title.clone()).collect();
    report.recipe.modules = found;
    report.err_after = after;
    use crate::rationale::{keys, Note};
    let note = if !used.is_empty() {
        Some(Note::new(keys::FIT_MODULES_USED, vec![("modules", used.join(", ")), ("before", format!("{before:.4}")), ("after", format!("{after:.4}"))]))
    } else {
        // Said of those the photographer had on, never of one only offered.
        had_on.then(|| Note::new(keys::FIT_MODULES_UNUSED, vec![]))
    };
    if let Some(note) = note {
        crate::rationale::push_note(&mut report.recipe.rationale, &mut report.notes, note);
    }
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

    /// A dark patterned photo with three lamps, and a glow plug-in that shows on it.
    fn lamps() -> (image::DynamicImage, Applied) {
        let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            let lamp = [(24i32, 20i32), (60, 36), (80, 16)].iter().any(|(a, b)| (x as i32 - a).pow(2) + (y as i32 - b).pow(2) < 14);
            let v = if lamp { 250 } else { 30 + ((x / 6 + y / 6) % 5) as u8 * 12 };
            image::Rgb([v, v, (f32::from(v) * 0.9) as u8])
        }));
        let mut glow = Applied::new(crate::custom::tests::glow("glow"));
        glow.module.script = "h = blur(src * smoothstep(0.5, 0.8, luma(src)), 40)\nout = src + (1 - src) * clamp(h * strength * 3, 0, 1)".into();
        (photo, glow)
    }

    fn fit(photo: &image::DynamicImage, target: &image::DynamicImage, modules: Vec<Applied>, offered: &[crate::custom::Module]) -> crate::fit::FitReport {
        let target = crate::pipeline::FitTarget { image: target.clone(), geometry: crate::pipeline::TargetGeometry::Unmoved };
        let base = EditRecipe { modules, ..Default::default() };
        let options = crate::fit::FitOptions { strength: crate::recipe::GradeStrength::new(1.0), provider: None };
        let plate = crate::render::Plate::baked(photo.clone());
        run_fit(&FitRun { plate: &plate, target: &target, base: &base, options, offered, zoned: None, reread: None, sink: crate::diag::silent() }).unwrap().0
    }

    /// How far the photo under `r` is from `target`, plug-ins drawn.
    fn shown(photo: &image::DynamicImage, r: &EditRecipe, target: &image::DynamicImage) -> f32 {
        let plate = crate::render::Plate::baked(photo.clone());
        mean(&apart(&crate::fit::pixels_of(&render(crate::render::develop_preview(&plate, r), &r.modules)), &crate::fit::pixels_of(target)))
    }

    /// Two fits with one result: the whole recipe, the notes and the readings.
    fn assert_same(a: &crate::fit::FitReport, b: &crate::fit::FitReport) {
        assert_eq!(a.recipe, b.recipe);
        assert_eq!(a.notes, b.notes);
        assert_eq!((a.err_before.to_bits(), a.err_after.to_bits()), (b.err_before.to_bits(), b.err_after.to_bits()));
    }

    /// A fit toward the photo with a glow on it, the glow plug-in switched on:
    /// the result carries the plug-in and stands closer to the target than the
    /// develop alone; switched off, it stays off and the fit is the plain one.
    /// Catches: plug-ins lost on the way through the fit, or one used that the
    /// photographer had switched off.
    #[test]
    fn a_fit_uses_the_plug_ins_that_are_on_and_only_those() {
        let (photo, mut glow) = lamps();
        glow.values[0] = 0.9;
        let target = render(photo.clone(), std::slice::from_ref(&glow));
        glow.values[0] = 0.3;
        let (with, without) = (fit(&photo, &target, vec![glow.clone()], &[]), fit(&photo, &target, vec![Applied { on: false, ..glow }], &[]));
        let (near, far) = (shown(&photo, &with.recipe, &target), shown(&photo, &without.recipe, &target));
        eprintln!("PLUGFIT near {near} far {far} on {} slider {:?} err {} ; off err {}", with.recipe.modules[0].on, with.recipe.modules[0].values, with.err_after, without.err_after);
        assert!(!without.recipe.modules[0].on && without.recipe.modules[0].values == [0.3]);
        assert!(with.recipe.modules[0].on && near < 0.7 * far);
    }

    /// The same pair with the glow only offered: a photo that carries none
    /// gets it switched on and ends closer than the plain fit; a photo that
    /// carries it switched off keeps it off, as it was, and the plain fit.
    /// Catches: an offered plug-in never tried, or the photographer's own
    /// "off" overruled.
    #[test]
    fn a_fit_switches_on_an_offered_plug_in_but_not_one_switched_off() {
        let (photo, mut glow) = lamps();
        glow.values[0] = 0.9;
        let target = render(photo.clone(), std::slice::from_ref(&glow));
        let offered = [glow.module.clone()];
        let (with, plain) = (fit(&photo, &target, Vec::new(), &offered), fit(&photo, &target, Vec::new(), &[]));
        let (near, far) = (shown(&photo, &with.recipe, &target), shown(&photo, &plain.recipe, &target));
        eprintln!("OFFERED near {near} far {far} modules {:?}", with.recipe.modules.iter().map(|a| (a.on, &a.values)).collect::<Vec<_>>());
        assert!(plain.recipe.modules.is_empty());
        assert!(with.recipe.modules.len() == 1 && with.recipe.modules[0].on && near < 0.7 * far);
        assert!(with.notes.iter().any(|n| n.key == crate::rationale::keys::FIT_MODULES_USED));

        glow.values[0] = 0.3;
        glow.on = false;
        let vetoed = fit(&photo, &target, vec![glow.clone()], &offered);
        assert_eq!(vetoed.recipe.modules, [glow.clone()]);
        let mut same = plain;
        same.recipe.modules = vec![glow];
        assert_same(&vetoed, &same);
    }

    /// Plug-ins offered for a target that is only the photo in another tone
    /// and colour: the plain fit, to the last bit, and no row added.
    /// Catches: a plug-in that stands in for a tone move, or a fit that
    /// changes because one was merely tried.
    #[test]
    fn an_offered_plug_in_that_brings_nothing_leaves_the_plain_fit_untouched() {
        let (photo, glow) = lamps();
        let look = EditRecipe { exposure_ev: 0.4, contrast: 12.0, saturation: 15.0, ..Default::default() };
        let target = crate::render::develop_preview(&crate::render::Plate::baked(photo.clone()), &look);
        let offered: Vec<_> = std::iter::once(glow.module).chain(crate::custom::shipped::all().cloned()).collect();
        let tried = fit(&photo, &target, Vec::new(), &offered);
        assert!(tried.recipe.modules.is_empty(), "{:?}", tried.recipe.modules);
        assert_same(&tried, &fit(&photo, &target, Vec::new(), &[]));
    }

    /// A target that is another picture, with a glow on it: with any light
    /// taken off the two are still not one picture, so no plug-in joins and the
    /// plain fit stands.
    /// Catches: a plug-in switched on for the colours of a frame it has no
    /// place in.
    #[test]
    fn a_target_that_is_another_picture_switches_no_offered_plug_in_on() {
        let (photo, glow) = lamps();
        let other = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            let lamp = (x as i32 - 30).pow(2) + (y as i32 - 44).pow(2) < 60;
            let v = if lamp { 250 } else { 20 + (x / 2) as u8 + if y > 30 + x / 8 { 60 } else { 0 } };
            image::Rgb([v, (f32::from(v) * 0.8) as u8, (f32::from(v) * 0.5) as u8])
        }));
        let target = render(other, std::slice::from_ref(&glow));
        let offered: Vec<_> = std::iter::once(glow.module).chain(crate::custom::shipped::all().cloned()).collect();
        let (tried, plain) = (fit(&photo, &target, Vec::new(), &offered), fit(&photo, &target, Vec::new(), &[]));
        assert!(plain.pairing != crate::fit::PairingScale::Pixel, "the two pictures pair");
        assert_same(&tried, &plain);
    }
}
