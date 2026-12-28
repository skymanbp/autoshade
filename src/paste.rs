//! The PASTE's recipe shaping, shared by the desktop app's paste (`gui/export.rs`
//! `start_paste_to`) and the workshop's `look` inside an `each`
//! (`workshop/each.rs`): the two payloads of a copied develop, and the recipe a
//! paste writes to one target with that target's own base look.

use crate::recipe::EditRecipe;

/// What a paste CARRIES, decided in one place: the clipboard recipe shaped for
/// the photo it came FROM and for any OTHER photo.
///
/// Pulled out of `start_paste` (R25 P8) because this is a data-safety rule and
/// `start_paste` cannot be exercised without spawning the write worker — the
/// two strips below were live for releases with nothing asserting either.
pub struct PastePayload {
    /// For the clipboard's OWN photo: everything it copied. Pasting back onto
    /// itself used to silently destroy valid AI selections, so this arm keeps
    /// the per-photo state that the foreign arm has to drop.
    pub own: EditRecipe,
    /// For any OTHER photo: the user's EDIT, and nothing that belongs to the
    /// source document.
    pub foreign: EditRecipe,
    /// Masks in the payload whose PIXELS belong to the source photo, for the
    /// caller's toast (they are dropped from `foreign`, and a silent drop is
    /// what the toast exists to prevent).
    pub unpastable_masks: usize,
    /// Whether a colour field was dropped from `foreign`, for the same toast
    /// and the same reason.
    pub colour_field: bool,
    /// Fill layers dropped from `foreign` (2026-10-01): each is pixels of the
    /// source frame, painted where the source's content was.
    pub layers: usize,
    /// Whether a lens blur was dropped from `foreign` (2026-10-13): its depth
    /// map measures the source photo's scene.
    pub lens_blur: bool,
}

/// The two payloads for `src`. `paste_geometry` off strips crop + straighten
/// from BOTH arms — composition rarely transfers between frames, and that
/// includes back onto the source.
pub fn paste_payload(src: EditRecipe, paste_geometry: bool) -> PastePayload {
    let mut own = src;
    if !paste_geometry {
        own.crop = None;
        own.straighten_deg = 0.0;
    }
    let mut foreign = own.clone();
    // Bitmap masks reference per-photo rasters keyed to the SOURCE stem —
    // pasted onto ANOTHER photo they point at the wrong file (and classic XMP
    // cannot carry them, so recipe.json and .xmp would disagree).
    //
    // The reverse-fit's sky/land ZONES travel no better, and they are AI masks
    // now (`recipe::MaskGeometry::select_sky`), so the variant test alone would
    // have carried a stale raster onto a photo it was never segmented for. The
    // distinction is `MaskRole::is_zone`: an IMPORTED Lightroom AI mask carries
    // only intent, and `segment::resolve_ai_masks` re-derives it against
    // whatever photo it lands on, so that one still pastes.
    // Four-gradient tiles carry their complete geometry and can travel; a
    // refined Bitmap anywhere in the composition still belongs to its photo.
    let photo_keyed = |m: &crate::recipe::LocalAdjustment| {
        std::iter::once(&m.mask).chain(m.components.iter().map(|c| &c.geometry))
            .any(|g| matches!(g, crate::recipe::MaskGeometry::Bitmap { .. })
                || (m.role.is_zone() && crate::render::geometry_raster_path(g).is_some()))
    };
    // Both layers of a two-layer develop (v1.19.4): the nested one's masks
    // name the source's rasters as much as the top level's do. Everything
    // stripped below is a card fact, held at the top level only.
    // A plug-in's painted area is a mask of this photo too; the plug-in goes
    // across without it.
    let areas = foreign.modules.iter_mut().filter_map(|a| a.area.take()).count();
    let unpastable_masks = areas + foreign.all_masks().filter(|m| photo_keyed(m)).count();
    foreign.masks.retain(|m| !photo_keyed(m));
    for layer in [&mut foreign.base_layer, &mut foreign.manual_layer].into_iter().flatten() {
        layer.masks.retain(|m| !photo_keyed(m));
    }
    // The R25 B4 PASS-THROUGH map is PER-DOCUMENT state, not a setting (R25
    // P8). Nothing in this app can author it — it is filled by reading one
    // photo's sidecar and by nothing else — so carrying it to another photo
    // copies the SOURCE's Upright solution and camera profile name into a
    // develop that would write them into the TARGET's file beside a RAW they
    // were never solved for, and the read-only Transform / camera-profile
    // section would show the wrong photo's values on the canvas the moment the
    // paste landed. Silent by design, unlike the bitmap masks above: an empty
    // map
    // STRIPS nothing (`xmp::merge_strip_keys`), so every target's own block
    // survives untouched in its own sidecar and there is no loss to report.
    foreign.passthrough.clear();
    // R33 §G. A colour field is PER-PHOTO in the strongest sense a control in
    // this recipe can be: its twelve-by-eight spatial cells are normalised to
    // the frame it was solved on, so cell (3, 1) means "this scene's left-of-
    // centre sky" and nothing at all on another photograph. Pasted across, it
    // would land a measured correction on whatever content happened to sit at
    // the same coordinates. Counted rather than silently dropped, like the
    // bitmap masks above: the two losses are the same kind of loss.
    let colour_field = foreign.colour_field.take().is_some();
    // A fill layer is the source frame's own pixels at the source frame's
    // coordinates — on another photograph it would paste that scene's patch
    // over whatever sits there. Counted, like the two losses above.
    let layers = std::mem::take(&mut foreign.pixel_layers).len();
    // A lens blur's depth map is the source scene's distances — on another
    // photograph it would blur whatever sat where the source's background
    // was. Counted, like the losses above.
    let lens_blur = foreign.lens_blur.take().is_some();
    PastePayload { own, foreign, unpastable_masks, colour_field, layers, lens_blur }
}

/// The recipe a paste actually writes to `target`: the copied USER EDIT with
/// the base-look calibration resolved per target. `base_curve` is per-photo
/// (camera-matched at open), so:
///   * a BAKED target (PNG/JPEG/TIFF) gets NO curve — its pixels already
///     carry the camera look, and pasting a RAW's curve would apply the
///     camera tone twice;
///   * a target with a saved recipe (central store OR a not-yet-migrated
///     legacy ./out file) keeps its own curve — including the legacy empty
///     curve, which must keep rendering exactly as it was tuned;
///   * a RAW with no saved develop inherits the source's curve (same-camera
///     S curves — far closer than the dark base).
///
/// `as_shot_k`/`as_shot_tint` follow the lens-profile rule: per-photo
/// calibration (auto-WB varies shot to shot), re-resolved for the target —
/// never inherited from the source photo.
///
/// `passthrough` is per-photo too, but it is resolved BEFORE this function
/// rather than in it (`start_paste`, R25 P8): the map is Lightroom's own
/// Transform block and camera profile name read off ONE document, and the
/// answer for a
/// foreign target is "we know nothing", not "look up what the target's last
/// save happened to record". An empty map is what makes that literal — the
/// merge strips only keys the recipe carries, so the target's own block stays
/// in the target's own sidecar, byte for byte. Reading the target's saved
/// recipe.json instead would have been strictly worse: that copy can be STALE
/// against the sidecar the photographer has edited in Lightroom since, and a
/// paste would then rewrite the old values back over the new ones.
pub fn paste_recipe_for(target: &std::path::Path, pasted: &EditRecipe) -> EditRecipe {
    let mut r = pasted.clone();
    if !crate::decode::is_raw(target) {
        r.strip_baked_start();
        // A baked image carries no camera WB metadata to anchor on.
        r.as_shot_k = None;
        r.as_shot_tint = None;
        return r;
    }
    for p in [
        crate::store::recipe_target(target),
        crate::store::legacy_recipe(target),
    ] {
        match crate::store::read_text_capped(&p, crate::store::MAX_STORE_JSON) {
            Ok(text) => {
                if let Ok(mut saved) = serde_json::from_str::<EditRecipe>(&text) {
                    // Repair BEFORE adopting, and carry the era stamp WITH the
                    // curve. The stamp describes the curve's provenance, and
                    // the curve comes from the target — keeping the pasted
                    // recipe's version 2 on top of the target's era-1 washed
                    // curve laundered it into a file every repair then
                    // declines forever (the version gate short-circuits), so
                    // the photo rendered several stops dark on every surface,
                    // permanently, with nothing left to detect it by. Pasting
                    // onto the OPEN photo did it immediately: the canvas had
                    // been repaired, this re-read the still-washed file and
                    // overwrote it, and the save baselined that as correct.
                    // Synchronous on the UI thread, accepted: the memo
                    // bounds it to one estimate per photo per process, paste
                    // is an explicit and infrequent action, and the
                    // mask-list hover's reference develop set the precedent
                    // for paying a bounded develop where correctness needs
                    // it.
                    let _ = crate::pipeline::repair_pre_era_base_curve(target, &mut saved);
                    r.version = saved.version;
                    r.base_curve = saved.base_curve;
                    // …and the camera profile and Look the curve stands for
                    // (v1.17.0): the target's start, never the source's.
                    r.camera_profile = saved.camera_profile;
                    r.look = saved.look;
                    // A saved develop owns its profile verbatim — including any
                    // user toggle and the legacy default-off.
                    r.lens_profile = saved.lens_profile;
                    // …and its as-shot anchor (or its legacy None) verbatim:
                    // the SOURCE photo's anchor is a different exposure.
                    r.as_shot_k = saved.as_shot_k;
                    r.as_shot_tint = saved.as_shot_tint;
                    return r;
                }
                // The file that answered is DAMAGED: stop here and fall to the
                // fresh-derive path below — consulting a stale legacy file
                // would violate the central-first precedence, exactly like
                // read_saved_develop's rule.
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => break, // unreadable ≠ absent — same precedence rule
        }
    }
    // No saved develop: the SOURCE photo's correction data is meaningless on
    // a different lens/focal — re-derive the target's own, stamped default-on
    // (paste transfers EDITS; the profile is per-photo calibration).
    r.lens_profile = crate::pipeline::fresh_lens_profile(target);
    let (ask, ast) = crate::pipeline::fresh_as_shot_wb(target);
    r.as_shot_k = ask;
    r.as_shot_tint = ast;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::{LocalAdjustment, MaskGeometry, MaskRole};

    /// Pasted onto ANOTHER photo, a two-layer develop leaves behind the masks
    /// of BOTH layers whose pixels are the source photo's (a painted raster, a
    /// reverse fit's zone alpha) and the card's own per-photo carriers, and the
    /// count the user is told covers both layers; the masks drawn by geometry
    /// and both layers' sliders travel, in the spelling copied. Pasted back
    /// onto its own photo it is whole.
    ///
    /// MUTATION: strip or count `foreign.masks` alone in `paste_payload` (the
    /// source photo's selection is rendered on another photo through the
    /// nested layer, or the loss is under-reported).
    #[test]
    fn a_two_layer_paste_strips_and_counts_both_layers_photo_bound_masks() {
        let mask = |name: &str, mask: MaskGeometry, role: MaskRole| LocalAdjustment {
            name: name.into(),
            mask,
            role,
            ..Default::default()
        };
        let linear = MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.0, full_x: 1.0, full_y: 0.0 };
        let sky = MaskGeometry::select_sky(0.5, 0.2, false, "mask-zone.png".into());
        let mut manual_focus = EditRecipe {
            contrast: 14.0,
            masks: vec![mask("base zone", sky, MaskRole::ZoneSky), mask("base gradient", linear.clone(), MaskRole::Custom)],
            colour_field: Some(Default::default()),
            pixel_layers: vec![crate::render::PixelLayer { path: "fill.png".into(), ..Default::default() }],
            lens_blur: Some(crate::render::LensBlur { depth_map: "depth.png".into(), ..Default::default() }),
            ..Default::default()
        };
        manual_focus.push_down();
        manual_focus.saturation = -20.0;
        manual_focus.masks = vec![
            mask("manual gradient", linear, MaskRole::Custom),
            mask("manual brush", MaskGeometry::Bitmap { path: "mask-brush.png".into() }, MaskRole::Custom),
        ];
        let mut base_focus = manual_focus.clone();
        base_focus.rotate_layers();
        for (form, src) in [("Manual focus", manual_focus), ("Base focus", base_focus)] {
            let p = paste_payload(src.clone(), true);
            assert_eq!(p.own, src, "{form}: whole on its own photo");
            assert_eq!(p.unpastable_masks, 2, "{form}: one in each layer");
            assert_eq!((p.colour_field, p.layers, p.lens_blur), (true, 1, true), "{form}: told");
            let f = &p.foreign;
            assert!(f.colour_field.is_none() && f.pixel_layers.is_empty() && f.lens_blur.is_none(), "{form}: and dropped");
            let kept: Vec<&str> = f.all_masks().map(|m| m.name.as_str()).collect();
            assert_eq!(kept, ["base gradient", "manual gradient"], "{form}");
            assert_eq!(f.layer_focus(), src.layer_focus(), "{form}: the spelling copied is the spelling pasted");
            let two = f.base_form();
            let manual = two.manual_layer.as_ref().map(|m| m.saturation);
            assert_eq!((two.contrast, manual), (14.0, Some(-20.0)), "{form}: both layers' sliders");
        }
    }
}
