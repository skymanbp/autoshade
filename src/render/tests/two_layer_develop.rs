// One part of render's tests (src/render/tests.rs includes it): the two-layer
// develop (v1.19.4) — a base layer, then a manual layer over its finished
// picture, then the lens blur (`develop::develop_layers`).

/// A busy picture: a colour ramp across, another down, and a fine ripple, so
/// every tonal, colour and spatial stage has something to act on. Every
/// channel stays inside (0, 255).
fn two_picture(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
        let (t, s) = (x as f32 / (w - 1) as f32, y as f32 / (h - 1) as f32);
        let ripple = if (x / 2 + y / 2) % 2 == 0 { 14.0 } else { 0.0 };
        Rgb([
            (25.0 + 190.0 * t + ripple) as u8,
            (40.0 + 150.0 * s + ripple) as u8,
            (210.0 - 160.0 * t * s + ripple * 0.5) as u8,
        ])
    }))
}

/// A mask with colour gains — the reverse fit's estimate — over a soft
/// horizontal ramp.
fn two_gains_mask() -> LocalAdjustment {
    LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.1, zero_y: 0.0, full_x: 0.7, full_y: 0.0 },
        color_gains: Some([1.25, 0.95, 0.75]),
        exposure_ev: 0.2,
        ..Default::default()
    }
}

/// A base develop that switches on as many stages as a picture without a
/// photograph can reach: white balance against the card's anchor, tone,
/// the camera's base curve, a master and a channel curve, HSL, the grade,
/// dehaze, clarity, texture, presence, noise reduction, sharpening, a mask
/// with colour gains, the colour field and an opaque fill layer (its file
/// written to `dir`, the frame `w`×`h`).
fn two_busy_base(dir: &Path, w: u32, h: u32) -> EditRecipe {
    use crate::recipe::{ColorGrade, CurvePoint, Hsl};
    let fill = dir.join("fill.png");
    image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(if x < w / 4 && y < h / 3 { [20, 180, 60, 255] } else { [0; 4] }))
        .save(&fill)
        .expect("write the fill layer");
    let point = |input: u8, output: u8| CurvePoint { input, output };
    let mut hsl = Hsl::default();
    (hsl.hue[0], hsl.saturation[4], hsl.luminance[5]) = (12.0, -25.0, 15.0);
    EditRecipe {
        as_shot_k: Some(5200.0),
        temperature_k: Some(4800.0),
        tint: 6.0,
        exposure_ev: 0.25,
        contrast: 18.0,
        highlights: -30.0,
        shadows: 22.0,
        whites: 8.0,
        blacks: -6.0,
        base_curve: vec![[0.0, 0.0], [0.4, 0.5], [1.0, 1.0]],
        tone_curve: vec![point(0, 0), point(128, 140), point(255, 255)],
        red_curve: vec![point(0, 6), point(255, 250)],
        hsl,
        color_grade: ColorGrade { shadow_hue: 220.0, shadow_sat: 30.0, highlight_hue: 40.0, highlight_sat: 25.0, ..Default::default() },
        dehaze: 10.0,
        clarity: 25.0,
        texture: 20.0,
        vibrance: 15.0,
        saturation: 10.0,
        noise_reduction: 20.0,
        sharpening: 30.0,
        masks: vec![two_gains_mask()],
        colour_field: Some(rows_field(4, 3, 4, false)),
        pixel_layers: vec![PixelLayer { path: fill.display().to_string(), ..Default::default() }],
        ..Default::default()
    }
}

/// `r` with its develop pushed under a neutral manual layer, in Manual focus
/// and in Base focus.
fn two_spellings(r: &EditRecipe) -> [EditRecipe; 2] {
    let mut manual = r.clone();
    manual.push_down();
    let mut base = manual.clone();
    base.rotate_layers();
    assert_eq!((manual.layer_focus(), base.layer_focus()), (crate::recipe::LayerFocus::Manual, crate::recipe::LayerFocus::Base));
    [manual, base]
}

/// `picture`'s pixels as the develop's float frame, as the baked develop
/// reads an 8-bit picture.
fn two_float(picture: &DynamicImage) -> Vec<[f32; 3]> {
    picture.to_rgb8().pixels().map(|p| p.0.map(|v| v as f32 / 255.0)).collect()
}

/// `r` through [`develop_layers`] on `picture`'s float frame, validated and
/// with its rasters loaded as the exports load them.
fn two_layers_float(picture: &DynamicImage, r: &EditRecipe, raw_source: bool) -> Vec<u32> {
    two_layers_as_handed(two_float(picture), picture.width(), &crate::recipe::ValidatedRecipe::new(r), raw_source)
        .iter()
        .flatten()
        .map(|v| v.to_bits())
        .collect()
}

/// [`develop_layers`] on the float frame `data`, `w` wide, with `r` exactly as
/// it is spelled: through no `ValidatedRecipe`.
fn two_layers_as_handed(mut data: Vec<[f32; 3]>, w: u32, r: &EditRecipe, raw_source: bool) -> Vec<[f32; 3]> {
    let rasters = load_mask_raster_snapshot(r, &crate::diag::pixels()).expect("the rasters load");
    let (w, h) = (w as usize, data.len() / w as usize);
    develop_layers(&mut data, w, h, r, &rasters, MaskFrame::AsRendered, FilmScale::NATIVE, raw_source, false);
    data
}

/// The RAW export's develop after its camera stage (`source::finish_develop`),
/// on `picture`'s float frame: the 16-bit picture it packs.
fn two_raw_export(picture: &DynamicImage, r: &EditRecipe) -> Vec<u8> {
    let validated = crate::recipe::ValidatedRecipe::new(r);
    let rasters = load_mask_raster_snapshot(&validated, &crate::diag::pixels()).expect("the rasters load");
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    source::finish_develop(two_float(picture), w, h, FilmScale::NATIVE, &validated, &rasters, false)
        .expect("the RAW develop's second half")
        .as_bytes()
        .to_vec()
}

/// The baked export's develop.
fn two_baked_export(picture: &DynamicImage, r: &EditRecipe) -> Vec<u8> {
    render_baked_to_image(picture, r, None, None, None, false, &crate::diag::pixels()).expect("the baked develop").as_bytes().to_vec()
}

/// The owner's guarantee for every card that exists: a develop pushed under a
/// NEUTRAL manual layer renders exactly what it rendered alone, in both
/// spellings, on every path that makes a picture — the preview, the RAW
/// export's develop (reached here after its camera stage, which needs a
/// photograph: `source::finish_develop` on a synthetic float frame, and
/// `develop_layers` itself with `raw_source` on, where the RAW's default
/// capture sharpening lives) and the baked export — bit for bit, on a base
/// that switches on every stage a synthetic picture can reach. No stage of
/// the manual pass is skipped by a test of its own; each one's own gate is
/// what leaves the pixels alone.
///
/// MUTATION: the manual pass developed as a RAW (`raw_source = true`: the
/// neutral layer sharpens at Lightroom's default 40), or a third card fact
/// stamped into its view (`base_curve`: the camera's curve applied twice).
#[test]
fn a_neutral_manual_layer_leaves_every_picture_of_its_base_to_the_bit() {
    let dir = crate::test_dir("two-layer-neutral");
    let picture = two_picture(48, 32);
    let base = two_busy_base(&dir, 48, 32);
    let alone = develop_preview(&picture, &base);
    assert_ne!(alone.as_bytes(), develop_preview(&picture, &EditRecipe::default()).as_bytes(), "premise: the base develops");
    let (raw, baked) = (two_raw_export(&picture, &base), two_baked_export(&picture, &base));
    let float = [false, true].map(|raw_source| two_layers_float(&picture, &base, raw_source));
    for (form, two) in ["Manual focus", "Base focus"].iter().zip(two_spellings(&base)) {
        assert!(two.manual_is_neutral(), "premise: {form} holds a neutral manual layer");
        assert_eq!(develop_preview(&picture, &two).as_bytes(), alone.as_bytes(), "{form}: the preview");
        assert!(two_raw_export(&picture, &two) == raw, "{form}: the RAW export's develop");
        assert!(two_baked_export(&picture, &two) == baked, "{form}: the baked export");
        for (raw_source, want) in [false, true].iter().zip(&float) {
            assert!(two_layers_float(&picture, &two, *raw_source) == *want, "{form}: the float frame, raw_source {raw_source}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same on a FLOAT picture holding light above white, which the preview
/// reads as it is where it reads any other picture at 8 bits
/// (`develop::with_preview_frame`): a neutral manual layer leaves every
/// highlight the base left, above white included. The preview's 8-bit answer
/// is compared, and the float frame `develop_layers` leaves before it is
/// packed, where a cut at white would show.
///
/// MUTATION: the base's finished picture clamped to 0..1 before the manual
/// pass in `develop_layers`.
#[test]
fn a_neutral_manual_layer_keeps_the_light_above_white() {
    let (w, h) = (48u32, 32u32);
    let light = image::Rgb32FImage::from_fn(w, h, |x, y| {
        let (t, s) = (x as f32 / (w - 1) as f32, y as f32 / (h - 1) as f32);
        Rgb([0.1 + 2.4 * t, 0.2 + 1.5 * s, 1.8 - 1.6 * t * s])
    });
    let float: Vec<[f32; 3]> = light.pixels().map(|p| p.0).collect();
    let picture = DynamicImage::ImageRgb32F(light);
    let bits = |data: &[[f32; 3]]| data.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>();
    // A mask alone: the tone and saturation stages end at white themselves, and
    // outside the mask's ramp nothing of the base cuts the light.
    let gains = EditRecipe { masks: vec![two_gains_mask()], ..Default::default() };
    for (what, base) in [("as shot", EditRecipe::default()), ("a base with a mask", gains)] {
        let alone = develop_preview(&picture, &base);
        let want = two_layers_as_handed(float.clone(), w, &base, false);
        assert!(want.iter().flatten().any(|v| *v > 1.0), "premise, {what}: light above white leaves the base pass");
        for (form, two) in ["Manual focus", "Base focus"].iter().zip(two_spellings(&base)) {
            assert_eq!(develop_preview(&picture, &two).as_bytes(), alone.as_bytes(), "{what}, {form}: the preview");
            let got = two_layers_as_handed(float.clone(), w, &two, false);
            assert!(bits(&got) == bits(&want), "{what}, {form}: the float frame");
        }
    }
}

/// Manual focus and Base focus are two spellings of one develop: through the
/// public entries (which validate), a manual layer with tone, presence and a
/// mask of its own renders the same picture in both, and not the base's. And
/// `develop_layers` reads either spelling itself: handed a Manual-focus recipe
/// nothing has validated, it leaves the frame it leaves in Base focus.
///
/// MUTATION: `develop_layers` reading the recipe it is handed without
/// `base_form` (the last assertion: it finds no manual layer, and the base
/// alone is drawn); the public entries are covered twice, by it and by
/// `ValidatedRecipe::new`.
#[test]
fn both_spellings_of_a_two_layer_develop_render_one_picture() {
    let dir = crate::test_dir("two-layer-spellings");
    let picture = two_picture(48, 32);
    let base = two_busy_base(&dir, 48, 32);
    let [mut manual_focus, _] = two_spellings(&base);
    manual_focus.exposure_ev = 0.35;
    manual_focus.contrast = 20.0;
    manual_focus.saturation = -40.0;
    manual_focus.masks = vec![LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.9, zero_y: 0.2, full_x: 0.3, full_y: 0.8 },
        temperature: -30.0,
        tint: 15.0,
        exposure_ev: 0.3,
        ..Default::default()
    }];
    let mut base_focus = manual_focus.clone();
    base_focus.rotate_layers();
    let preview = develop_preview(&picture, &manual_focus);
    assert_ne!(preview.as_bytes(), develop_preview(&picture, &base).as_bytes(), "premise: the manual layer moves the picture");
    assert_eq!(develop_preview(&picture, &base_focus).as_bytes(), preview.as_bytes(), "the preview");
    assert!(two_baked_export(&picture, &base_focus) == two_baked_export(&picture, &manual_focus), "the baked export");
    let as_handed = |r: &EditRecipe| two_layers_as_handed(two_float(&picture), picture.width(), r, false);
    assert!(as_handed(&manual_focus) == as_handed(&base_focus), "develop_layers, on a recipe nothing validated");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The owner's own case (2026-12-21): on a card whose base carries a mask
/// with colour gains and a colour field — what a reverse fit writes —
/// Saturation −100 made by hand leaves NO colour: every pixel is grey, on the
/// preview and on the export. The same slider on the one-layer recipe sits
/// under the mask and the field, which colour the grey picture again: that
/// was the defect, and it is pinned here so a test sees it if the order of
/// the two layers is ever turned round.
///
/// MUTATION: the manual pass run before the base's masks and colour field.
#[test]
fn manual_saturation_minus_100_greys_a_fitted_card_entirely() {
    let picture = two_picture(48, 32);
    let fitted = EditRecipe { masks: vec![two_gains_mask()], colour_field: Some(rows_field(4, 3, 4, false)), ..Default::default() };
    let coloured = |img: &RgbImage| img.pixels().filter(|p| p[0] != p[1] || p[1] != p[2]).count();
    for (form, mut two) in ["Manual focus", "Base focus"].iter().zip(two_spellings(&fitted)) {
        match two.layer_focus() {
            crate::recipe::LayerFocus::Manual => two.saturation = -100.0,
            _ => two.manual_layer.as_mut().expect("the manual layer").saturation = -100.0,
        }
        assert_eq!(coloured(&develop_preview(&picture, &two).to_rgb8()), 0, "{form}: the preview is grey");
        let export = render_baked_to_image(&picture, &two, None, None, None, false, &crate::diag::pixels()).unwrap().to_rgb16();
        assert!(export.pixels().all(|p| p[0] == p[1] && p[1] == p[2]), "{form}: the export is grey");
    }
    let single = EditRecipe { saturation: -100.0, ..fitted };
    let left = coloured(&develop_preview(&picture, &single).to_rgb8());
    assert!(left * 2 > 48 * 32, "the one-layer recipe's slider sits under the fit: {left} of {} pixels keep a colour", 48 * 32);
}

/// Inside a generative fill the user's sliders act (2026-12-21: they moved it
/// 0 %): a manual Exposure moves the fill layer's opaque texel, which the same
/// slider on the one-layer recipe leaves as the file has it (as
/// `the_develop_draws_its_layers_and_an_export_refuses_a_missing_one` pins,
/// unchanged).
///
/// MUTATION: the fill layers drawn after the manual pass.
#[test]
fn a_manual_exposure_moves_the_fill_layers_pixels() {
    let dir = crate::test_dir("two-layer-fill");
    let file = dir.join("fill.png");
    image::RgbaImage::from_fn(6, 4, |x, y| image::Rgba(if (x, y) == (1, 1) { [10, 200, 30, 255] } else { [0; 4] }))
        .save(&file)
        .expect("write the layer fixture");
    let frame = DynamicImage::ImageRgb8(RgbImage::from_pixel(6, 4, Rgb([90, 90, 90])));
    let filled = EditRecipe { pixel_layers: vec![PixelLayer { path: file.display().to_string(), ..Default::default() }], ..Default::default() };
    let single = EditRecipe { exposure_ev: 0.5, ..filled.clone() };
    assert_eq!(develop_preview(&frame, &single).to_rgb8().get_pixel(1, 1).0, [10, 200, 30], "premise: the one-layer slider sits under the fill");
    let [mut two, _] = two_spellings(&filled);
    two.exposure_ev = 0.5;
    let texel = develop_preview(&frame, &two).to_rgb8().get_pixel(1, 1).0;
    assert!(texel[0] > 10 && texel[1] > 200 && texel[2] > 30, "the manual Exposure brightens the fill: {texel:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lens blur stays the last develop stage: it blurs what the manual layer
/// made. The frame is one grey, so a blur run before the manual layer would
/// have nothing to blur, and the manual mask's hard step in the blurred half
/// would land sharp after it; run after, the step is spread.
///
/// MUTATION: the lens blur run at the end of the base pass (where it was
/// before there were two layers) for a two-layer develop too.
#[test]
fn the_lens_blur_blurs_what_the_manual_layer_made() {
    let dir = crate::test_dir("two-layer-blur");
    let (depth, step) = (dir.join("depth.png"), dir.join("step.png"));
    // 256 wide: the blur's largest radius is 2 % of the long edge, 5 pixels.
    let (w, h) = (256u32, 64u32);
    split_depth(w, h, w / 2).save(&depth).expect("write the depth fixture");
    save_mask_raster(&image::GrayImage::from_fn(w, h, |x, _| image::Luma([if x >= 192 { 255 } else { 0 }])), &step, None)
        .expect("write the step");
    let frame = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb([100, 100, 100])));
    let manual = EditRecipe {
        masks: vec![LocalAdjustment { mask: MaskGeometry::Bitmap { path: step.display().to_string() }, exposure_ev: 1.5, ..Default::default() }],
        ..Default::default()
    };
    let lb = LensBlur { depth_map: depth.display().to_string(), ..blur_at([0.25, 0.5]) };
    let sharp = EditRecipe { manual_layer: Some(Box::new(manual)), ..Default::default() };
    let blurred = EditRecipe { lens_blur: Some(lb.clone()), ..sharp.clone() };
    let jump = |img: &RgbImage| (160..230).map(|x| (img.get_pixel(x + 1, h / 2)[1] as i32 - img.get_pixel(x, h / 2)[1] as i32).abs()).max().unwrap();
    let grey = develop_preview(&frame, &EditRecipe { lens_blur: Some(lb), ..Default::default() }).to_rgb8();
    assert!(jump(&grey) <= 1, "premise: the blur alone leaves one grey");
    let hard = jump(&develop_preview(&frame, &sharp).to_rgb8());
    assert!(hard >= 30, "premise: the manual mask draws a hard step ({hard} codes)");
    let soft = jump(&develop_preview(&frame, &blurred).to_rgb8());
    assert!(soft * 3 < hard, "the blur spreads the manual layer's step: {soft} codes a column against {hard}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The develop's one raster snapshot holds the manual layer's mask rasters in
/// both spellings, so the manual mask is drawn; and the two layers' rasters
/// share ONE byte budget — at load (an export refuses the set that does not
/// fit, as it refuses one layer's) and at the writer's precheck.
///
/// MUTATION: `active_bitmap_rasters` walking `recipe.masks` alone.
#[test]
fn the_snapshot_loads_and_budgets_both_layers_rasters() {
    let dir = crate::test_dir("two-layer-rasters");
    let (left, right) = (dir.join("left.png"), dir.join("right.png"));
    save_mask_raster(&image::GrayImage::from_fn(8, 8, |x, _| image::Luma([if x < 4 { 255 } else { 0 }])), &left, None).unwrap();
    save_mask_raster(&image::GrayImage::from_fn(8, 8, |x, _| image::Luma([if x >= 4 { 255 } else { 0 }])), &right, None).unwrap();
    let mask = |path: &Path, exposure_ev: f32| LocalAdjustment {
        mask: MaskGeometry::Bitmap { path: path.display().to_string() },
        exposure_ev,
        ..Default::default()
    };
    let manual_mask = mask(&left, 1.0);
    let base_focus = EditRecipe {
        masks: vec![mask(&right, -0.5)],
        manual_layer: Some(Box::new(EditRecipe { masks: vec![manual_mask.clone()], ..Default::default() })),
        ..Default::default()
    };
    let mut manual_focus = base_focus.clone();
    manual_focus.rotate_layers();
    let frame = DynamicImage::ImageRgb8(RgbImage::from_pixel(16, 8, Rgb([100, 100, 100])));
    let alone = develop_preview(&frame, &base_focus.base_only()).to_rgb8();
    for (form, r) in [("Base focus", &base_focus), ("Manual focus", &manual_focus)] {
        let snapshot = load_mask_raster_snapshot(r, &crate::diag::pixels()).expect("both layers' rasters load");
        assert!(snapshot.held(&manual_mask.mask).is_some(), "{form}: the manual layer's raster is in the snapshot");
        let drawn = develop_preview(&frame, r).to_rgb8();
        assert!(drawn.get_pixel(2, 4)[0] > alone.get_pixel(2, 4)[0] + 20, "{form}: the manual mask is drawn where it covers");
        assert_eq!(drawn.get_pixel(13, 4), alone.get_pixel(13, 4), "{form}: and nowhere else");
        // One budget: 8x8 is charged 256 bytes before its decode and holds
        // 64 after it, so 300 bytes take one layer's raster and not both.
        let budget = |r: &EditRecipe, bytes| load_mask_raster_snapshot_with_budget(r, bytes, true, &crate::diag::dropped()).is_ok();
        assert!(budget(&r.base_only(), 300) && !budget(r, 300) && budget(r, 1000), "{form}: one budget for both layers");
        // The writer's precheck: a raster exactly the budget's size fits a
        // card with no other raster, and not beside the manual layer's.
        let whole = (MASK_RASTER_BUDGET_BYTES / 4) as u32;
        assert!(mask_raster_write_fits_budget(&EditRecipe::default(), None, whole, 1), "premise: the raster alone fits");
        let left_path = left.display().to_string();
        assert!(!mask_raster_write_fits_budget(r, Some(&right.display().to_string()), whole, 1), "{form}: the manual raster is charged");
        assert!(mask_raster_write_fits_budget(&EditRecipe { masks: Vec::new(), ..r.base_only().into_owned() }, None, whole, 1));
        assert!(!mask_raster_write_fits_budget(r, Some(&left_path), whole, 1), "{form}: the base raster is charged too");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A manual slider move costs the base pass none of what its mask pass keeps
/// (`MaskChain`): the base pass is handed the base alone, so its memory's
/// context does not change when only the manual layer does, and from the
/// third develop on every base mask is served — the picture still the one a
/// develop from nothing gives. The manual pass keeps no frame of its own: one
/// frame is remembered, the base's.
///
/// MUTATION: the base pass handed the whole recipe (its kept frames are then
/// lost on every manual move), or the manual masks run under `MaskChain::open`.
#[test]
fn a_manual_slider_move_keeps_the_base_passs_mask_frames() {
    let picture = two_picture(48, 32);
    let base_masks = vec![
        LocalAdjustment { mask: MaskGeometry::Linear { zero_x: 0.8, zero_y: 0.0, full_x: 0.2, full_y: 0.0 }, exposure_ev: 0.4, ..Default::default() },
        LocalAdjustment { mask: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.1, full_x: 0.0, full_y: 0.9 }, contrast: 25.0, saturation: 20.0, ..Default::default() },
    ];
    let two = |exposure_ev: f32| EditRecipe {
        masks: base_masks.clone(),
        manual_layer: Some(Box::new(EditRecipe {
            exposure_ev,
            masks: vec![LocalAdjustment { mask: MaskGeometry::Linear { zero_x: 0.3, zero_y: 0.3, full_x: 0.7, full_y: 0.7 }, shadows: 30.0, ..Default::default() }],
            ..Default::default()
        })),
        ..Default::default()
    };
    forget_kept_frames();
    let mut last = Vec::new();
    for exposure_ev in [0.1, 0.2, 0.3] {
        last = develop_preview(&picture, &two(exposure_ev)).as_bytes().to_vec();
    }
    assert_eq!(mask_memo::chain_trace().resumed, base_masks.len(), "the third develop is served every base mask");
    assert_eq!(mask_memo::kept().1, 1, "one frame is remembered: the base's");
    let fresh = mask_memo::without_chain(|| develop_preview(&picture, &two(0.3)));
    assert!(fresh.as_bytes() == last.as_slice(), "and what is served is what a develop from nothing gives");
    forget_kept_frames();
}

/// The single-pass readers never see a manual layer, in either spelling: a
/// mask's gains as a sidecar's Temp and Tint (`mask_gains::gains_as_white`),
/// the fit plate's bare recipe (`canvas::before_pointwise`) and the frame the
/// colour field's partition is read on (`develop::preview_before_masks`) each
/// give the base alone's answer. And the Point Color eyedropper's reference
/// follows the prefix rule: in Base focus it is the base's own reference (the
/// manual layer dropped); in Manual focus the whole base, colour field and
/// all, stays under the cut.
///
/// MUTATION: any of the three reading the recipe without `base_only`, or the
/// sampling recipe clearing the colour field in Manual focus.
#[test]
fn the_single_pass_readers_and_the_point_colour_reference_follow_the_layers() {
    let picture = two_picture(40, 24);
    let base = EditRecipe {
        exposure_ev: 0.3,
        contrast: 15.0,
        color_nr: 25.0,
        base_curve: vec![[0.0, 0.0], [0.4, 0.5], [1.0, 1.0]],
        masks: vec![two_gains_mask()],
        colour_field: Some(rows_field(4, 3, 4, false)),
        ..Default::default()
    };
    let [mut manual_focus, _] = two_spellings(&base);
    manual_focus.exposure_ev = -0.4;
    manual_focus.saturation = -60.0;
    manual_focus.point_colors = vec![crate::recipe::PointColor { hue_shift: 0.5, ..crate::recipe::PointColor::sampled(1.0, 0.6, 0.5) }];
    manual_focus.masks = vec![LocalAdjustment { contrast: 30.0, ..Default::default() }];
    let mut base_focus = manual_focus.clone();
    base_focus.rotate_layers();
    let forms = [("Base focus", &base_focus), ("Manual focus", &manual_focus)];

    let m = two_gains_mask();
    let white = |r: &EditRecipe| {
        let g = gains_as_white(r, &m).expect("the gains carry");
        [g.temp, g.tint, g.exposure_ev, g.residual].map(f32::to_bits)
    };
    let bare = |r: &EditRecipe| {
        develop::preview_before_masks(&picture, r, |data, _, recipe, _| {
            (data.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(), recipe.manual_layer.is_none())
        })
    };
    let (want_white, want_bare) = (white(&base), bare(&base));
    for (form, r) in forms {
        assert_eq!(white(r), want_white, "{form}: the gains as Temp and Tint");
        assert_eq!(canvas::before_pointwise(r), canvas::before_pointwise(&base), "{form}: the plate's bare recipe");
        assert!(bare(r) == want_bare, "{form}: the frame the partition is read on");
    }

    let sampled = point_color_sampling_recipe(&base_focus);
    assert_eq!(sampled, point_color_sampling_recipe(&base), "Base focus: the base's own reference");
    assert_eq!((sampled.color_nr, &sampled.colour_field), (0.0, &None), "Base focus: the base's later stages are cut");
    let sampled = point_color_sampling_recipe(&manual_focus);
    assert_eq!(
        (&sampled.base_layer, &sampled.colour_field, sampled.color_nr),
        (&manual_focus.base_layer, &base.colour_field, base.color_nr),
        "Manual focus: the whole base stays under the cut, what its pass draws included"
    );
    assert_eq!(
        (sampled.masks.is_empty(), sampled.point_colors.is_empty(), sampled.saturation, sampled.exposure_ev),
        (true, true, 0.0, manual_focus.exposure_ev),
        "Manual focus: the manual layer is cut after its tone"
    );
}

/// The manual pass's white balance is measured from the CARD's as-shot white
/// (a Temperature equal to it is no move, as on the top level; the same
/// Temperature against the legacy 5500 K anchor would be one), and its masks'
/// Temp and Tint are read on the card's `mask_wb_era`, older scale and
/// today's alike, exactly as a one-layer recipe's mask on that card is.
///
/// MUTATION: the manual view built without either stamp.
#[test]
fn the_manual_pass_reads_the_cards_white_and_mask_scale() {
    use crate::recipe::MASK_WB_ERA;
    let picture = two_picture(40, 24);
    let card = |as_shot_k: Option<f32>, manual: EditRecipe| EditRecipe {
        as_shot_k,
        exposure_ev: 0.1,
        manual_layer: Some(Box::new(manual)),
        ..Default::default()
    };
    let at_as_shot = EditRecipe { temperature_k: Some(4300.0), ..Default::default() };
    let stamped = card(Some(4300.0), at_as_shot.clone());
    assert_eq!(develop_preview(&picture, &stamped).as_bytes(), develop_preview(&picture, &stamped.base_only()).as_bytes(), "Temperature at the card's as-shot is no move");
    let legacy = card(None, at_as_shot);
    assert_ne!(develop_preview(&picture, &legacy).as_bytes(), develop_preview(&picture, &legacy.base_only()).as_bytes(), "premise: against 5500 K it is one");

    let m = LocalAdjustment { mask: MaskGeometry::Linear { zero_x: 0.2, zero_y: 0.0, full_x: 0.8, full_y: 0.0 }, temperature: 40.0, tint: -20.0, ..Default::default() };
    let mut pictures = Vec::new();
    for era in [0, MASK_WB_ERA] {
        let two = EditRecipe { mask_wb_era: era, manual_layer: Some(Box::new(EditRecipe { masks: vec![m.clone()], ..Default::default() })), ..Default::default() };
        let single = EditRecipe { mask_wb_era: era, masks: vec![m.clone()], ..Default::default() };
        let drawn = develop_preview(&picture, &two);
        assert_eq!(drawn.as_bytes(), develop_preview(&picture, &single).as_bytes(), "era {era}: the manual mask is read on the card's scale");
        pictures.push(drawn);
    }
    assert_ne!(pictures[0].as_bytes(), pictures[1].as_bytes(), "premise: the two scales draw two pictures");
}

/// The white balance compared with a sidecar's is the base layer's, in either
/// form: the sidecar's `crs:Temperature` describes that layer.
///
/// MUTATION: read the recipe's own top level in `WbLaw::absolute_point_of`.
#[test]
fn the_white_balance_compared_with_a_sidecar_is_the_base_layers() {
    let base = EditRecipe { as_shot_k: Some(5200.0), as_shot_tint: Some(8.0), temperature_k: Some(4300.0), tint: 5.0, ..Default::default() };
    let mut two = base.clone();
    two.push_down();
    (two.temperature_k, two.tint) = (Some(7000.0), -20.0);
    let want = WbLaw::absolute_point_of(&base);
    assert_eq!(want, (4300.0, 13.0), "premise: a one-layer recipe's own");
    assert_eq!(WbLaw::absolute_point_of(&two), want, "Manual focus");
    two.rotate_layers();
    assert_eq!(WbLaw::absolute_point_of(&two), want, "Base focus");
}
