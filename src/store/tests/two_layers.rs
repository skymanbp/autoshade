//! The store and a two-layer develop (v1.19.4): the nested layer's mask rasters
//! are anchored, refused, frozen, detached and fingerprinted like the top
//! level's, in whichever of the two spellings the save holds; and what the
//! store COMPARES is the develop, never its spelling.

use super::*;

fn mask_on(raster: &str) -> LocalAdjustment {
    LocalAdjustment { mask: MaskGeometry::Bitmap { path: raster.into() }, exposure_ev: 0.4, ..Default::default() }
}

/// One develop whose base layer's mask names `base` and whose manual layer's
/// names `manual`, in Manual focus (the base is the nested layer) and in Base
/// focus (the manual layer is).
fn both_forms(base: &str, manual: &str) -> [(&'static str, EditRecipe); 2] {
    let manual_focus = EditRecipe {
        saturation: -30.0,
        masks: vec![mask_on(manual)],
        base_layer: Some(Box::new(EditRecipe { contrast: 12.0, masks: vec![mask_on(base)], ..Default::default() })),
        ..Default::default()
    };
    let mut base_focus = manual_focus.clone();
    base_focus.rotate_layers();
    [("Manual focus", manual_focus), ("Base focus", base_focus)]
}

/// The two layers' rasters, the base layer's first whatever the form.
fn named(r: &EditRecipe) -> [String; 2] {
    let paths: Vec<String> = r
        .all_masks()
        .map(|m| match &m.mask {
            MaskGeometry::Bitmap { path } => path.clone(),
            other => panic!("a bitmap mask: {other:?}"),
        })
        .collect();
    paths.try_into().expect("one mask in each layer")
}

/// A saved recipe names both layers' rasters by bare file name, so the develop
/// folder can be moved, and a load anchors both to the folder again.
///
/// MUTATION: walk only the top level's masks in `raster_paths_mut` (the nested
/// layer's raster is then stored absolute and never anchored).
#[test]
fn a_nested_layers_raster_is_stored_bare_and_anchored_on_load() {
    let base = crate::test_dir("store-two-layer-relative");
    let abs = |n: &str| base.join(n).to_string_lossy().into_owned();
    for (form, mut r) in both_forms(&abs("mask-base.png"), &abs("mask-manual.png")) {
        let loaded = r.clone();
        relativize_mask_paths(&mut r, &base);
        assert_eq!(named(&r), ["mask-base.png", "mask-manual.png"], "{form}: stored bare");
        resolve_mask_paths(&mut r, &base);
        assert_eq!(r, loaded, "{form}: anchored again on load");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A nested layer's raster named on a network share, or outside the develop
/// folder, is disabled before anything touches it, as a top-level mask's is.
///
/// MUTATION: walk only the top level's masks in `raster_paths_mut` (a crafted
/// save makes the render authenticate to another machine through its nested
/// layer).
#[test]
fn a_nested_layers_network_or_escaping_raster_is_refused() {
    let base = crate::test_dir("store-two-layer-refused");
    let sentinel = base.join(".invalid-mask-reference").to_string_lossy().into_owned();
    for bad in [r"\\host\share\mask.png", "//host/share/mask.png", "../../outside.png"] {
        for (form, mut r) in both_forms(bad, bad) {
            let mut unanchored = r.clone();
            resolve_mask_paths(&mut r, &base);
            assert_eq!(named(&r), [sentinel.clone(), sentinel.clone()], "{form}: {bad}");
            assert_eq!(disable_unanchored_mask_paths(&mut unanchored), 2, "{form}: {bad}, read with no develop folder");
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A version freezes both layers' rasters under its own names: a live raster
/// rewritten later does not change what the version renders.
///
/// MUTATION: walk only the top level's masks in `raster_paths_mut` (the nested
/// reference keeps the live name).
#[test]
fn a_version_freezes_a_nested_layers_raster() {
    for (form, mut r) in both_forms("mask-base.png", "mask-manual.png") {
        let dev = crate::test_dir("store-two-layer-freeze");
        for n in ["mask-base.png", "mask-manual.png"] {
            std::fs::write(dev.join(n), n.as_bytes()).unwrap();
        }
        snapshot_rasters(&mut r, &dev, 7).unwrap();
        assert_eq!(named(&r), ["v7.mask-base.png", "v7.mask-manual.png"], "{form}");
        for n in ["mask-base.png", "mask-manual.png"] {
            assert_eq!(std::fs::read(dev.join(format!("v7.{n}"))).unwrap(), n.as_bytes(), "{form}: {n} frozen");
        }
        let _ = std::fs::remove_dir_all(&dev);
    }
}

/// A version loaded onto the canvas and saved keeps its picture when the
/// version is deleted: both layers' rasters were copied to names of their own,
/// and the delete's sweep of the version's files reaches neither.
///
/// MUTATION: walk only the top level's masks in `raster_paths_mut` (the nested
/// layer still points at the version's file, which the delete removes).
#[test]
fn deleting_a_version_leaves_the_nested_raster_of_the_develop_loaded_from_it() {
    for (form, saved) in both_forms("mask-base.png", "mask-manual.png") {
        let (dir, raw, dev) = commit_fixture("two-layer-detach");
        for n in ["mask-base.png", "mask-manual.png"] {
            std::fs::write(dev.join(n), n.as_bytes()).unwrap();
        }
        crate::pipeline::write_recipe(&raw, &saved, None, crate::diag::stderr()).unwrap();
        assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(1), "{form}");
        let read = |p: PathBuf| -> EditRecipe {
            let mut r = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
            resolve_mask_paths(&mut r, &dev);
            r
        };
        let mut loaded = read(version_target(&raw, 1));
        assert_eq!(loaded.layer_focus(), saved.layer_focus(), "{form}: a version keeps the layer in focus");
        detach_rasters(&raw, &mut loaded, "mask-restored");
        crate::pipeline::write_recipe(&raw, &loaded, None, crate::diag::stderr()).unwrap();
        delete_version(&raw, 1).unwrap();
        assert!(!dev.join("v1.mask-base.png").exists() && !dev.join("v1.mask-manual.png").exists(), "{form}: swept");
        let live = read(recipe_target(&raw));
        assert_eq!(live, loaded, "{form}: the save is what was loaded, in the same focus");
        for (path, bytes) in named(&live).iter().zip(["mask-base.png", "mask-manual.png"]) {
            assert_eq!(std::fs::read(path).unwrap_or_default(), bytes.as_bytes(), "{form}: {path} survives the version");
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }
}

/// The gate's two questions about a two-layer save, in both spellings.
/// "Was this content discarded?" counts the nested raster's BYTES: a save the
/// user deleted the version of is not kept again (which also needs the
/// version's own `v<n>.` names stripped off the nested reference), and the
/// same recipe over other bytes is kept before it is replaced. "Is this the
/// same content?" does not turn on which layer is in focus, for the save about
/// to be written and for the deleted version alike.
///
/// MUTATION: walk only the top level's masks in `raster_set_hash` (the changed
/// bytes read as discarded, and the save is replaced with no copy); compare
/// `existing == *inc` in the gate; or hash the recipe as it is spelled in
/// `recipe_struct_hash`.
#[test]
fn the_backup_gate_sees_a_nested_rasters_bytes_and_not_the_layer_in_focus() {
    let forms = both_forms("mask-base.png", "mask-manual.png");
    for (i, (form, saved)) in forms.iter().enumerate() {
        let other = &forms[1 - i].1;
        let nested = if saved.base_layer.is_some() { "mask-base.png" } else { "mask-manual.png" };
        let (dir, raw, dev) = commit_fixture("two-layer-gate");
        for n in ["mask-base.png", "mask-manual.png"] {
            std::fs::write(dev.join(n), n.as_bytes()).unwrap();
        }
        let write = |r: &EditRecipe| crate::pipeline::write_recipe(&raw, r, None, crate::diag::stderr()).unwrap();
        write(saved);
        for incoming in [saved, other] {
            let mut incoming = incoming.clone();
            resolve_mask_paths(&mut incoming, &dev);
            assert_eq!(
                backup_saved_develop(&raw, Some(&incoming)).unwrap(),
                None,
                "{form}: the same develop, whichever layer is in focus"
            );
        }
        assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(1), "{form}");
        delete_version(&raw, 1).unwrap();
        assert_eq!(backup_saved_develop(&raw, None).unwrap(), None, "{form}: discarded content is not kept again");
        write(other);
        assert_eq!(backup_saved_develop(&raw, None).unwrap(), None, "{form}: nor with the other layer in focus");
        write(saved);
        std::fs::write(dev.join(nested), b"other bytes").unwrap();
        assert_eq!(
            backup_saved_develop(&raw, None).unwrap(),
            Some(2),
            "{form}: the same recipe over a different nested raster is another picture, and is kept"
        );
        assert_eq!(std::fs::read(dev.join(format!("v2.{nested}"))).unwrap(), b"other bytes", "{form}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }
}

/// The deleted-version register fingerprints a one-layer recipe exactly as it
/// did before there were two layers, so what an earlier build recorded still
/// answers.
///
/// MUTATION: hash anything but the recipe's own serialisation in
/// `recipe_struct_hash` for a one-layer recipe.
#[test]
fn a_one_layer_versions_fingerprint_is_the_one_earlier_builds_recorded() {
    let (dir, raw, dev) = commit_fixture("one-layer-fingerprint");
    let single = EditRecipe { contrast: 12.0, saturation: -30.0, masks: vec![mask_on("mask-sky.png")], ..Default::default() };
    std::fs::write(dev.join("mask-sky.png"), b"sky").unwrap();
    crate::pipeline::write_recipe(&raw, &single, None, crate::diag::stderr()).unwrap();
    assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(1));
    delete_version(&raw, 1).unwrap();
    let recorded = read_deleted_versions(&dev).unwrap().deleted.remove(0).recipe_norm;
    assert_eq!(recorded, Some(commit_sum(serde_json::to_string(&single).unwrap().as_bytes())));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dev);
}

/// A background card holding a two-layer develop comes back from the strip
/// record as it was saved: the layer in focus, both layers, and both layers'
/// rasters, which the record names bare.
///
/// MUTATION: spell the card in Base focus in `variants_record_bytes` (the card
/// reopens on the other layer), or walk only the top level's masks in
/// `raster_paths_mut`.
#[test]
fn a_two_layer_card_round_trips_through_the_strip_record() {
    let (dir, raw, dev) = commit_fixture("two-layer-strip");
    let abs = |n: &str| dev.join(n).to_string_lossy().into_owned();
    let mut rec = strip_record("original");
    for (_, recipe) in both_forms(&abs("mask-base.png"), &abs("mask-manual.png")) {
        rec.others.push(VariantEntry {
            kind: "fitted".into(),
            recipe,
            origin: None,
            id: None,
            name: None,
            extra: Default::default(),
        });
    }
    write_variants(&raw, &rec).unwrap();
    let on_disk: VariantsRecord = serde_json::from_slice(&std::fs::read(variants_path(&raw)).unwrap()).unwrap();
    assert_eq!(on_disk.others.len(), 2);
    for e in &on_disk.others {
        assert_eq!(named(&e.recipe), ["mask-base.png", "mask-manual.png"], "the record is relocatable");
    }
    let back = read_variants(&raw).expect("the strip reads back");
    for (read, saved) in back.others.iter().zip(&rec.others) {
        assert_eq!(read.recipe, saved.recipe);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dev);
}
