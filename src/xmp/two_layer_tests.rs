//! A two-layer develop (v1.19.4) in a sidecar: the `crs:` settings describe
//! the BASE layer, the payload carries both layers, and which of the two the
//! caller had in focus is not in the file.

use super::*;
use crate::recipe::LayerFocus;

const LABEL: &str = "the manual layer (the adjustments made over the finished picture)";

/// [`rich`] as the base layer under a manual layer with adjustments, a bitmap
/// mask of its own, one that shares the base's zone alpha and an unnamed one —
/// in Manual focus and in Base focus.
fn both_forms(dir: &Path) -> [(&'static str, EditRecipe); 2] {
    let mut manual = rich(dir);
    let zone = manual.masks[0].mask.clone();
    manual.push_down();
    (manual.exposure_ev, manual.saturation) = (0.4, -100.0);
    let bitmap = |name: &str, file: String| LocalAdjustment {
        name: name.into(),
        mask: MaskGeometry::Bitmap { path: file },
        exposure_ev: 0.6,
        ..Default::default()
    };
    manual.masks = vec![
        bitmap("mine", raster_file(dir, "manual-brush.png", 13)),
        LocalAdjustment { name: "sky again".into(), mask: zone, contrast: 9.0, ..Default::default() },
        bitmap("", raster_file(dir, "manual-unnamed.png", 17)),
    ];
    manual.clamp();
    assert_eq!((manual.layer_focus(), manual.all_masks().count()), (LayerFocus::Manual, 9), "premise");
    let mut base = manual.clone();
    base.rotate_layers();
    [("Manual focus", manual), ("Base focus", base)]
}

/// `doc` without the payload: what Lightroom reads.
fn settings(doc: &str) -> String {
    let mut out = strip_attrs(doc, |name| name == "xmlns:asr" || name.starts_with("asr:"));
    if let Some(start) = out.find("\n   <asr:Rasters>") {
        let end = out.find("</asr:Rasters>").expect("the rasters close") + "</asr:Rasters>".len();
        out.replace_range(start..end, "");
    }
    out
}

/// A sidecar Lightroom left beside the photo, for the merge: settings of its
/// own, and a key this app does not model.
fn lightrooms_base() -> String {
    let theirs = EditRecipe {
        exposure_ev: 1.25,
        masks: vec![LocalAdjustment { name: "theirs".into(), mask: radial(), exposure_ev: 0.5, ..Default::default() }],
        ..Default::default()
    };
    bare_document(&theirs, None).replacen(
        "\n    crs:HasSettings=\"True\"",
        "\n    crs:CurveRefineSaturation=\"100\"\n    crs:HasSettings=\"True\"",
        1,
    )
}

/// Both spellings of one develop write the same bytes, fresh and merged into
/// a file that is already there, with the same losses.
///
/// MUTATION: write the recipe as it is given in `crs_description` or in the
/// merge (the Manual-focus document describes the manual layer).
#[test]
fn both_spellings_of_a_two_layer_develop_write_the_same_file() {
    let dir = scratch("two-layer-bytes");
    let [(_, manual), (_, base)] = both_forms(&dir);
    assert_eq!(recipe_to_xmp_with_losses(&manual), recipe_to_xmp_with_losses(&base), "a fresh file");
    let theirs = lightrooms_base();
    let merge = |r: &EditRecipe| merge_recipe_into_xmp(&theirs, r).expect("their file merges");
    let (a, b) = (merge(&manual), merge(&base));
    assert!(a.doc.contains("crs:CurveRefineSaturation=\"100\""), "premise: a merge keeps their key");
    assert_eq!((a.doc, a.notes, a.losses), (b.doc, b.notes, b.losses), "a merged file");
    assert_eq!(mask_export_losses(&manual), mask_export_losses(&base));
    assert_eq!(global_export_losses(&manual), global_export_losses(&base));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What Lightroom reads is the base layer and nothing of the manual one: the
/// `crs:` settings are, to the byte, those of the one-layer develop the base
/// layer was made from, fresh and merged.
///
/// MUTATION: write the recipe as it is given (Exposure reads +0.40 and the
/// mask list is the manual layer's).
#[test]
fn the_crs_settings_describe_the_base_layer_alone() {
    let dir = scratch("two-layer-crs");
    let one = rich(&dir);
    let theirs = lightrooms_base();
    let merged = |r: &EditRecipe| settings(&merge_recipe_into_xmp(&theirs, r).expect("their file merges").doc);
    for (form, r) in both_forms(&dir) {
        assert_eq!(settings(&recipe_to_xmp(&r)), settings(&recipe_to_xmp(&one)), "{form}: a fresh file");
        assert_eq!(merged(&r), merged(&one), "{form}: a merged file");
        assert_eq!(bare_document(&r, None), bare_document(&one, None), "{form}: the projection the reader measures against");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A manual layer that changes the picture is one named loss, in both forms
/// and in the document's own sentence; one nobody has touched is none, so an
/// export that lost nothing says nothing.
///
/// MUTATION: count the layer's presence instead of `!manual_is_neutral()` (the
/// neutral layer is reported), or judge the recipe as it is given (the Manual
/// focus form reports nothing).
#[test]
fn only_a_manual_layer_that_changes_the_picture_is_an_export_loss() {
    let dir = scratch("two-layer-loss");
    let of_the_card = global_export_losses(&rich(&dir));
    assert_eq!(of_the_card, ["colour_field"], "premise: the one-layer develop's own loss");
    for (form, r) in both_forms(&dir) {
        assert_eq!(global_export_losses(&r), ["colour_field", "manual_layer"], "{form}");
        let said = describe_global_losses(&global_export_losses(&r)).expect("a sentence");
        assert!(said.contains(LABEL), "{form}: {said}");
        assert!(recipe_to_xmp(&r).contains(LABEL), "{form}: the document says it itself");
    }
    let mut untouched = rich(&dir);
    untouched.push_down();
    for form in ["Manual focus", "Base focus"] {
        assert_eq!(global_export_losses(&untouched), of_the_card, "{form}: a neutral manual layer loses nothing");
        assert!(!recipe_to_xmp(&untouched).contains(LABEL), "{form}");
        untouched.rotate_layers();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// AutoShade to .xmp to AutoShade, from either form: both layers come back
/// whole, in Base focus, with both layers' rasters beside the develop, byte
/// for byte; and a manual mask whose raster could not be embedded is named.
///
/// MUTATION: walk `r.masks` in `rasters_element` (the manual layer's two files
/// are not in the document and nothing says so), or carry the recipe as it is
/// given in `portable`.
#[test]
fn the_payload_brings_back_both_layers_and_both_layers_rasters() {
    let dir = scratch("two-layer-payload");
    let names = ["mask-zone-sky.png", "tile-r3c3.png", "manual-brush.png", "manual-unnamed.png"];
    for (form, r) in both_forms(&dir) {
        let doc = recipe_to_xmp(&r);
        assert_eq!(doc.matches("<rdf:li asr:Name=").count(), names.len(), "{form}: each raster once, the shared one too");
        let back = load(&doc);
        assert_eq!(back.layer_focus(), LayerFocus::Base, "{form}");
        assert_eq!(back, loaded(&r), "{form}: the develop, exactly");
        assert_eq!(back.all_masks().count(), 9, "{form}");

        let dev = scratch("two-layer-placed");
        let found = payload::find(&doc).expect("a payload").expect("decodes");
        let placed = payload::restore(xmp_to_recipe(&bare_document(&r, None)), found, None, None, Some(&dev), true, None);
        for name in names {
            assert_eq!(std::fs::read(dev.join(name)).unwrap(), std::fs::read(dir.join(name)).unwrap(), "{form}: {name}");
        }
        let mut want = payload::portable(&r);
        crate::store::resolve_mask_paths(&mut want, &dev);
        assert_eq!(placed.clone().raster_paths_mut(), want.raster_paths_mut(), "{form}: both layers name the placed files");
        let _ = std::fs::remove_dir_all(&dev);
    }
    for (form, r) in both_forms(&dir) {
        std::fs::remove_file(dir.join("manual-unnamed.png")).unwrap();
        let lost: Vec<String> = recipe_to_xmp_with_losses(&r)
            .1
            .into_iter()
            .filter(|l| l.reason == MaskLossReason::RasterNotEmbedded)
            .map(|l| l.name)
            .collect();
        assert_eq!(lost, ["manual layer: AutoShade 3"], "{form}: the third mask of its own layer");
        raster_file(&dir, "manual-unnamed.png", 17);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every mask whose raster the document could not take is one loss, under the
/// name its own layer shows it by: masks that share a name, in one layer or
/// across the two, are not one mask, and a mask that names its missing raster
/// twice is not two.
///
/// MUTATION: look the verdict up by the mask's name (one of the base layer's two is
/// silent), or drop the layer from the name (the last reads `Mask 1`).
#[test]
fn every_mask_whose_raster_is_left_out_is_named_once_in_its_own_layer() {
    let dir = scratch("two-layer-same-name");
    let missing = |file: &str| {
        let geometry = MaskGeometry::Bitmap { path: dir.join(file).to_string_lossy().into_owned() };
        LocalAdjustment {
            name: "Mask 1".into(),
            mask: geometry.clone(),
            components: vec![MaskComponent { geometry, mode: MaskCombine::Intersect, inverted: false }],
            exposure_ev: 0.5,
            ..Default::default()
        }
    };
    let mut r = EditRecipe { masks: vec![missing("a.png"), missing("b.png")], ..Default::default() };
    r.push_down();
    r.masks = vec![missing("c.png")];
    for form in ["Manual focus", "Base focus"] {
        let (element, losses) = payload::rasters_element(&r, "asr", None);
        assert_eq!(element, "", "premise: no file is there to embed");
        let lost: Vec<(&str, MaskLossReason)> = losses.iter().map(|l| (l.name.as_str(), l.reason)).collect();
        let out = MaskLossReason::RasterNotEmbedded;
        assert_eq!(lost, [("Mask 1", out), ("Mask 1", out), ("manual layer: Mask 1", out)], "{form}");
        r.rotate_layers();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A payload from another hand that spells the develop in Manual focus is read
/// against the layer the `crs:` settings describe: the exposure Lightroom
/// moved lands in the BASE layer, and the manual layer comes back as it was.
///
/// MUTATION: leave the payload's own focus in `decode` (Lightroom's +0.50
/// replaces the manual layer's exposure).
#[test]
fn a_manual_focus_payload_is_reconciled_against_its_base_layer() {
    let dir = scratch("two-layer-reconcile");
    let [(_, manual), (_, base)] = both_forms(&dir);
    let in_lightroom = EditRecipe { exposure_ev: 0.5, ..base.base_only().into_owned() };
    let doc = lightroom_like(&base, &in_lightroom);
    let mut hand = payload::portable(&manual);
    hand.rotate_layers();
    assert_eq!(hand.layer_focus(), LayerFocus::Manual, "premise: the hand-made spelling");
    let back = load(&with_payload_recipe(&doc, &hand));
    assert_eq!(back, load(&doc), "read as our own spelling is");
    let want = loaded(&base);
    assert_eq!((back.exposure_ev, &back.manual_layer), (0.5, &want.manual_layer), "Lightroom's number, in the layer it describes");
    assert_eq!((back.contrast, want.contrast), (12.0, 12.0), "a setting Lightroom left alone is the base layer's");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A payload that names both nested layers, or nests one inside another, is
/// bounded before a develop leaves the reader: one nested layer, itself layer
/// content and nothing deeper.
///
/// MUTATION: drop the reader's `clamp` (the deeper nesting comes in).
#[test]
fn a_payload_nested_past_two_layers_is_bounded_on_the_way_in() {
    let deep = || {
        let inner = EditRecipe { exposure_ev: 3.0, ..Default::default() };
        let middle = EditRecipe {
            exposure_ev: 2.0,
            base_layer: Some(Box::new(inner.clone())),
            manual_layer: Some(Box::new(inner)),
            ..Default::default()
        };
        Some(Box::new(EditRecipe { exposure_ev: 1.0, straighten_deg: 4.0, manual_layer: Some(Box::new(middle)), ..Default::default() }))
    };
    let top = EditRecipe { exposure_ev: 0.25, contrast: 7.0, ..Default::default() };
    let doc = recipe_to_xmp(&top);
    for (what, r) in [
        ("both named", EditRecipe { base_layer: deep(), manual_layer: deep(), ..top.clone() }),
        ("nested deeper, manual", EditRecipe { manual_layer: deep(), ..top.clone() }),
        ("nested deeper, base", EditRecipe { base_layer: deep(), ..top.clone() }),
    ] {
        let doc = with_payload_recipe(&doc, &r);
        for (door, back) in [("silent", xmp_to_recipe(&doc)), ("clamped", xmp_to_recipe_clamped(&doc).0), ("for a photo", load(&doc))] {
            assert!(back.base_layer.is_none(), "{what}, {door}: one nested layer");
            let nested = back.manual_layer.as_deref().unwrap_or_else(|| panic!("{what}, {door}: the other layer is kept"));
            assert_eq!(*nested, nested.layer_content(), "{what}, {door}: layer content and nothing else");
            assert!(nested.base_layer.is_none() && nested.manual_layer.is_none(), "{what}, {door}: nothing deeper");
        }
    }
}

/// Whether an export has anything for Lightroom is read off what the writer
/// states for the BASE layer against what it states for the untouched photo: a
/// neutral base under a manual layer, a fill or a colour field has nothing,
/// whichever layer is in focus and whatever start the photo develops from; one
/// slider, a curve, a crop, a turn of the horizon, a mask or a switched-off lens
/// correction is something.
///
/// MUTATIONS THIS CATCHES: ask it of the recipe as it is given (the manual
/// layer's sliders are not in the file); ask `is_noop` (a fill, which is not in
/// the file either, counts); leave the start out of the comparison (a photo with
/// a camera profile always has something).
#[test]
fn an_export_is_neutral_when_the_base_layer_gives_lightroom_nothing() {
    let frame = FrameAspect::from_size(6000.0, 4000.0);
    let start = EditRecipe {
        base_curve: vec![[0.0, 0.0], [1.0, 1.0]],
        camera_profile: "Camera Neutral".into(),
        as_shot_k: Some(5200.0),
        lens_profile: crate::recipe::LensProfile { distortion: vec![1.0, 0.98], distortion_on: true, ..Default::default() },
        ..Default::default()
    };
    let over = |base: EditRecipe| {
        let mut r = base;
        r.push_down();
        (r.exposure_ev, r.saturation, r.temperature_k) = (0.4, -100.0, Some(6100.0));
        r.masks = vec![LocalAdjustment { mask: radial(), exposure_ev: 0.6, ..Default::default() }];
        r
    };
    let turned = |r: EditRecipe| {
        let mut r = r;
        r.rotate_layers();
        r
    };
    let field = ColourField { x: 1, y: 1, b: 1, grid: vec![[0.1, 0.0, 0.0, 0.0, 0.0]], ..Default::default() };
    let filled = EditRecipe {
        pixel_layers: vec![crate::render::PixelLayer { path: "fill.png".into(), ..Default::default() }],
        colour_field: Some(field),
        ..start.clone()
    };
    for (what, r) in [
        ("the untouched photo", start.clone()),
        ("a manual layer over it", over(start.clone())),
        ("the same, base in focus", turned(over(start.clone()))),
        ("a fill and a colour field", filled.clone()),
        ("both under a manual layer", over(filled)),
        ("the default", EditRecipe::default()),
        // A turn is declared for the frame, in the `tiff:` block: no setting.
        ("only turned", EditRecipe { quarter_turns: 1, ..start.clone() }),
        ("turned, under a manual layer", over(EditRecipe { quarter_turns: 1, ..start.clone() })),
    ] {
        assert!(export_is_neutral(&r, frame), "{what}");
    }
    let mut told_0 = start.clone();
    told_0.set_resolved("sharpening", 0.0);
    let mut lens_off = start.clone();
    lens_off.lens_profile.distortion_on = false;
    let curve = [(0, 10), (255, 250)].map(|(input, output)| crate::recipe::CurvePoint { input, output }).to_vec();
    for (what, base) in [
        ("a slider", EditRecipe { contrast: 5.0, ..start.clone() }),
        ("no sharpening, said", told_0),
        ("a curve", EditRecipe { tone_curve: curve, ..start.clone() }),
        ("grain", EditRecipe { grain: 20.0, ..start.clone() }),
        ("a crop", EditRecipe { crop: Some(crate::recipe::Crop { left: 0.1, top: 0.1, right: 0.9, bottom: 0.9 }), ..start.clone() }),
        ("the horizon", EditRecipe { straighten_deg: 2.0, ..start.clone() }),
        ("a mask", EditRecipe { masks: vec![LocalAdjustment { mask: radial(), exposure_ev: 0.6, ..Default::default() }], ..start.clone() }),
        ("a lens correction switched off", lens_off),
    ] {
        for (form, r) in [("one layer", base.clone()), ("under a manual layer", over(base.clone())), ("base in focus", turned(over(base)))] {
            assert!(!export_is_neutral(&r, frame), "{what}, {form}");
        }
    }
}
