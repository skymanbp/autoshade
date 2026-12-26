// One part of render's tests (src/render/tests.rs includes it): the
// generative-fill layers composited over the finished develop (2026-10-01).

/// A frame-sized layer lands texel for texel: opaque texels replace the
/// develop, transparent ones leave it alone, and the opacity scales the
/// file's own alpha. A layer of another size covers the same fraction of the
/// frame (it is sampled at texel centres, the mask rasters' convention).
#[test]
fn a_layer_replaces_where_it_is_opaque_and_leaves_the_rest() {
    let grey = [0.2f32; 3];
    let layer = image::RgbaImage::from_fn(4, 2, |x, _| {
        if x < 2 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 255, 0, 0]) }
    });
    let layer = layers::LayerRaster::from_image(&layer);
    let mut data = vec![grey; 8];
    layers::composite(&mut data, 4, 2, &layer, 1.0, layers::LayerMap::Same);
    for (i, px) in data.iter().enumerate() {
        let want = if i % 4 < 2 { [1.0, 0.0, 0.0] } else { grey };
        assert_eq!(*px, want, "pixel {i}");
    }
    let mut half = vec![grey; 8];
    layers::composite(&mut half, 4, 2, &layer, 0.5, layers::LayerMap::Same);
    assert!((half[0][0] - 0.6).abs() < 1e-6 && (half[0][1] - 0.1).abs() < 1e-6, "{:?}", half[0]);
    assert_eq!(half[3], grey, "a transparent texel stays transparent at any opacity");
    // Twice the size: the left half is still the opaque half.
    let mut big = vec![grey; 32];
    layers::composite(&mut big, 8, 4, &layer, 1.0, layers::LayerMap::Same);
    for y in 0..4 {
        assert_eq!(big[y * 8], [1.0, 0.0, 0.0], "row {y}: the left edge is covered");
        assert_eq!(big[y * 8 + 7], grey, "row {y}: the right edge is not");
    }
}

/// Through the real develop: a layer named by the recipe draws over the
/// finished picture; switched off it draws nothing, so the frame is the one
/// with no layer at all, byte for byte. An export (the strict loader)
/// refuses a layer it cannot read instead of leaving the patch out; the
/// preview skips it.
#[test]
fn the_develop_draws_its_layers_and_an_export_refuses_a_missing_one() {
    let dir = crate::test_dir("pixel-layers");
    let file = dir.join("fill.png");
    let patch = |x: u32, y: u32| (x, y) == (1, 1);
    image::RgbaImage::from_fn(6, 4, |x, y| image::Rgba(if patch(x, y) { [10, 200, 30, 255] } else { [0; 4] }))
        .save(&file)
        .expect("write the layer fixture");
    let frame = DynamicImage::ImageRgb8(RgbImage::from_pixel(6, 4, Rgb([90, 90, 90])));
    let layer = PixelLayer { path: file.display().to_string(), ..Default::default() };
    let with = EditRecipe { exposure_ev: 0.3, pixel_layers: vec![layer.clone()], ..Default::default() };
    let without = EditRecipe { pixel_layers: Vec::new(), ..with.clone() };
    let off = EditRecipe { pixel_layers: vec![PixelLayer { enabled: false, ..layer.clone() }], ..with.clone() };
    let drawn = develop_preview(&frame, &with).to_rgb8();
    let plain = develop_preview(&frame, &without).to_rgb8();
    assert_eq!(drawn.get_pixel(1, 1).0, [10, 200, 30], "the layer's texel is what shows");
    assert_eq!(drawn.get_pixel(4, 2), plain.get_pixel(4, 2), "outside the layer the develop shows");
    assert_eq!(develop_preview(&frame, &off).as_bytes(), plain.as_raw().as_slice(), "an off layer draws nothing");

    let missing = PixelLayer { path: dir.join("gone.png").display().to_string(), ..Default::default() };
    let gone = EditRecipe { pixel_layers: vec![missing], ..Default::default() };
    match load_mask_raster_snapshot(&gone, &crate::diag::pixels()) {
        Err(why) => assert!(why.to_string().contains("pixel layer"), "the refusal names the layer: {why}"),
        Ok(_) => panic!("an export must refuse a layer it cannot read"),
    }
    let neutral = develop_preview(&frame, &EditRecipe::default());
    assert_eq!(develop_preview(&frame, &gone).as_bytes(), neutral.as_bytes(), "the preview skips an unreadable layer");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Held as tiles, a layer reads texel for texel as its file has it, at a size
/// that is no multiple of the tile: the painted texels, the colour a texel
/// keeps under a zero alpha (the bilinear read mixes it in), and the zeros of
/// every tile left out.
#[test]
fn a_layer_held_as_tiles_reads_as_its_file() {
    const SIZE: (usize, usize) = (300, 270);
    let texel = |x: usize, y: usize| -> [u8; 4] {
        match (x, y) {
            (290.., 260..) => [(x % 251) as u8 + 1, (y % 241) as u8 + 1, 7, 200],
            (3, 259) => [40, 50, 60, 0],
            _ => [0; 4],
        }
    };
    let held = layers::LayerRaster::from_image(&image::RgbaImage::from_fn(SIZE.0 as u32, SIZE.1 as u32, |x, y| {
        image::Rgba(texel(x as usize, y as usize))
    }));
    assert_eq!(held.bytes(), 2 * 256 * 256 * 4, "two of the four tiles have anything in them");
    let grey = [0.25f32; 3];
    let mut sparse = vec![grey; SIZE.0 * SIZE.1];
    layers::composite(&mut sparse, SIZE.0, SIZE.1, &held, 0.7, layers::LayerMap::Same);
    // The whole file read in place, as `composite` read it before the tiles.
    let dense: Vec<[f32; 3]> = (0..SIZE.0 * SIZE.1)
        .map(|i| {
            let p = texel(i % SIZE.0, i / SIZE.0).map(|v| v as f32 / 255.0);
            let a = p[3] * 0.7;
            if a > 0.0 { std::array::from_fn(|k| grey[k] * (1.0 - a) + p[k] * a) } else { grey }
        })
        .collect();
    assert_eq!(sparse, dense, "the same picture as the whole file gives");
    // Half the size: every pixel mixes four texels, the zero-alpha one among them.
    let half = (SIZE.0 / 2, SIZE.1 / 2);
    let mut small = vec![grey; half.0 * half.1];
    layers::composite(&mut small, half.0, half.1, &held, 1.0, layers::LayerMap::Same);
    assert_ne!(small[(half.1 - 1) * half.0 + half.0 - 3], grey, "the painted corner shows at half size");
    assert_eq!(small[60 * half.0 + 60], grey, "and a tile left out draws nothing");
}

/// A card holds as many fills as their PAINTED areas add up to (user report
/// 2026-12-26: on a 60 MP master each fill was charged its whole frame, 241 MB
/// of the 256 MB budget, so a second fill was never drawn and its export was
/// refused). Two frame-sized layers, a small patch in a different corner of
/// each, under a budget HALF of one whole frame: both load and both draw.
/// The budget still holds for what IS painted — of two layers painted all
/// over, a budget of a frame and a quarter takes one: the second is refused
/// on an export and skipped on a preview.
///
/// MUTATION: `load_layers` charging `w * h * 4` per layer, before the decode
/// or after it.
#[test]
fn a_fill_is_charged_its_painted_tiles_so_a_card_holds_several() {
    let dir = crate::test_dir("pixel-layers-sparse");
    let (w, h) = (1024usize, 768usize);
    let save = |name: &str, paint: &dyn Fn(usize, usize) -> Option<[u8; 3]>| {
        let file = dir.join(name);
        image::RgbaImage::from_fn(w as u32, h as u32, |x, y| match paint(x as usize, y as usize) {
            Some([r, g, b]) => image::Rgba([r, g, b, 255]),
            None => image::Rgba([0; 4]),
        })
        .save(&file)
        .expect("write the layer fixture");
        PixelLayer { path: file.display().to_string(), ..Default::default() }
    };
    let a = save("a.png", &|x, y| (x >= 1000 && y < 20).then_some([250, 10, 10]));
    let b = save("b.png", &|x, y| (x < 20 && y >= 740).then_some([10, 10, 250]));
    let both = EditRecipe { pixel_layers: vec![a, b], ..Default::default() };
    let diag = crate::diag::dropped();
    let snapshot = load_mask_raster_snapshot_with_budget(&both, w * h * 2, true, &diag).expect("two small fills fit half a frame's budget");
    let mut data = vec![[0.5f32; 3]; w * h];
    for layer in &both.pixel_layers {
        let (raster, _) = snapshot.layer(&layer.path).expect("each layer is in the snapshot");
        layers::composite(&mut data, w, h, raster, 1.0, layers::LayerMap::Same);
    }
    let unit = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
    assert_eq!(data[10 * w + 1010], unit([250, 10, 10]), "the first fill is drawn");
    assert_eq!(data[750 * w + 10], unit([10, 10, 250]), "and so is the second");
    assert_eq!(data[400 * w + 500], [0.5; 3], "and nothing between them is touched");

    let all = |name: &str| save(name, &|_, _| Some([9, 9, 9]));
    let full = EditRecipe { pixel_layers: vec![all("c.png"), all("d.png")], ..Default::default() };
    let budget = w * h * 5;
    match load_mask_raster_snapshot_with_budget(&full, budget, true, &diag) {
        Err(why) => assert!(why.to_string().contains("raster budget"), "the refusal names the budget: {why}"),
        Ok(_) => panic!("two layers painted all over do not fit a frame and a quarter"),
    }
    let kept = load_mask_raster_snapshot_with_budget(&full, budget, false, &diag).expect("a preview skips, it does not fail");
    let drawn = |l: &PixelLayer| kept.layer(&l.path).is_some();
    assert!(drawn(&full.pixel_layers[0]) && !drawn(&full.pixel_layers[1]), "the preview keeps the first and skips the second");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The layer list survives a recipe.json round trip, and a layer from a
/// future build with a key this one does not know is refused rather than
/// silently half-read (the recipe's own `deny_unknown_fields` rule). The
/// clamp keeps the one number sane.
#[test]
fn layers_round_trip_through_the_recipe_and_refuse_unknown_keys() {
    let r = EditRecipe {
        pixel_layers: vec![PixelLayer { path: "a.png".into(), enabled: false, opacity: 0.4 }],
        ..Default::default()
    };
    let text = serde_json::to_string(&r).expect("a recipe serialises");
    assert_eq!(serde_json::from_str::<EditRecipe>(&text).expect("and reads back"), r);
    let future = r#"{"pixel_layers":[{"path":"a.png","blend":"multiply"}]}"#;
    assert!(serde_json::from_str::<EditRecipe>(future).is_err());
    let odd = |opacity| PixelLayer { opacity, ..Default::default() };
    let mut wild = EditRecipe { pixel_layers: vec![odd(f32::NAN), odd(3.0), odd(-1.0)], ..Default::default() };
    wild.clamp();
    let opacities: Vec<f32> = wild.pixel_layers.iter().map(|l| l.opacity).collect();
    assert_eq!(opacities, [1.0, 1.0, 0.0]);
}
