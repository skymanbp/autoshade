//! Raster mask lifecycle: brush, bake, refine, PNG export.

use super::*;

/// Write a preview to a per-process temp PNG a model sidecar reads — the
/// input half every original-frame sidecar run shares (segmentation, depth).
pub(crate) fn stage_preview_png(base: &image::DynamicImage, tag: &str) -> anyhow::Result<PathBuf> {
    let tmp = std::env::temp_dir().join(format!("autoshade_{tag}_{}.png", std::process::id()));
    base.to_rgb8().save(&tmp).map_err(|e| anyhow::anyhow!("write the {tag} input {}: {e}", tmp.display()))?;
    Ok(tmp)
}

impl AutoShadeApp {
    /// Delete one PART of mask `i`: `Some(c)` its component `c`, `None` its
    /// base shape — which promotes the first component when
    /// [`mask_without_base`] allows it. Returns whether anything changed. The
    /// part selection follows the parts that stay, and a redraw armed on this
    /// mask is disarmed: it names a part by its index, which just moved.
    pub(crate) fn delete_mask_part(&mut self, i: usize, part: Option<usize>) -> bool {
        let Some(m) = self.recipe.masks.get(i) else {
            return false;
        };
        match part {
            Some(c) if c < m.components.len() => {
                self.recipe.masks[i].components.remove(c);
                self.sel_component = match self.sel_component {
                    Some(s) if s == c => None,
                    Some(s) if s > c => Some(s - 1),
                    other => other,
                };
            }
            Some(_) => return false,
            None => {
                let Ok(promoted) = mask_without_base(m) else {
                    return false;
                };
                self.recipe.masks[i] = promoted;
                // Part 2 is part 1 now; the base itself stays selected.
                self.sel_component = match self.sel_component {
                    None | Some(0) => None,
                    Some(s) => Some(s - 1),
                };
                // A raster-edit session on this mask was editing the base
                // that just went; baking it would overwrite the promoted one.
                if matches!(self.mask_brush, Some((Some(j), _)) if j == i) {
                    self.end_mask_brush();
                }
            }
        }
        if matches!(self.placing_mask, Some((_, PlaceTarget::Redraw(j, _))) if j == i) {
            self.placing_mask = None;
            self.place_start = None;
        }
        self.overlay_stale = true;
        true
    }

    /// Run the AI segmentation sidecar on the ORIGINAL-frame preview and attach
    /// the resulting raster as a Bitmap local mask (gap batch A②). The AI only
    /// picks WHERE — every actual edit stays a deterministic recipe slider.
    pub(crate) fn start_segment(&mut self, target: &'static str, label: &'static str) {
        if self.busy {
            return;
        }
        let lang = self.lang;
        // The STATUS shows a localised name; the mask's persisted `name` stays
        // the stable English label — recipe.json / XMP are data and must
        // survive a language switch (a translated name baked into the sidecar
        // can never be matched or re-keyed again).
        let disp = tr(lang, label).to_string();
        // The ORIGINAL frame the recipe stores the mask in (v1.17.0: a
        // corrected base is mapped back first).
        let Some(base) = self.original_frame_base() else { return };
        let Some(src) = self.src_path.clone() else { return };
        self.busy = true;
        self.status = trf(
            lang,
            "AI segmenting {what}… (first run auto-downloads the model; failures are reported here)",
            &[("what", &disp)],
        );
        self.spawn_worker(
            move || {
                let res = (|| -> anyhow::Result<(String, PathBuf, String)> {
                    let cfg = autoshade::config::Config::load();
                    let opts = autoshade::segment::SegmentOpts::from_config(&cfg, target);
                    // The sidecar sees the ORIGINAL-frame preview — the space recipe
                    // masks live in. Preview resolution is enough: the engine samples
                    // the raster bilinearly in normalised coords at any render size.
                    let tmp = stage_preview_png(&base, &format!("seg-{target}"))?;
                    // A FRESH claimed name per run (mask-sky.png, -2, …):
                    // rewriting one fixed file replaced bytes a SAVED recipe
                    // still referenced before any save — the same corruption
                    // class the zoned-fit raster had. The Segmented handler
                    // re-points the existing mask entry by name FAMILY, so a
                    // rerun still refreshes instead of stacking.
                    let mask = autoshade::store::claim_raster(&src, &format!("mask-{target}"))?;
                    let run = autoshade::segment::segment_file(&opts, &tmp, &mask);
                    let _ = std::fs::remove_file(&tmp);
                    let report = match run {
                        Ok(r) => r,
                        Err(e) => {
                            // Release the claimed name: a failed run leaves its
                            // create_new 0-byte slot (segment.py publishes
                            // atomically, so an error means nothing real landed).
                            let _ = std::fs::remove_file(&mask);
                            return Err(e);
                        }
                    };
                    // English label into the recipe (stable data), not `disp`.
                    // The BACKEND rides alongside: `--target subject` has two
                    // possible answers and until now the GUI showed the same
                    // sentence for both, so a photographer whose machine had
                    // quietly degraded to U²-Net could not tell (R29 B4's own
                    // registration). It is NOT persisted — it describes the run,
                    // not the mask, and recipe.json is data.
                    Ok((label.to_string(), mask, report.backend))
                })();
                Msg::Segmented(res)
            },
            |e| Msg::Segmented(Err(e)),
        );
    }

    /// Paint the imported removals ADOBE SYNTHESISED into Generative Fill's
    /// painted area, so the generative verb can be run over exactly them and
    /// nothing else (v1.5.0 F9, the second half of the user's ruling: local repair at
    /// import, generative re-solve on request).
    ///
    /// Returns how many areas were painted, so the caller can stay silent when
    /// there is nothing to do rather than spawn a worker over a blank mask.
    ///
    /// Writes the DUAL PAIR — the red display canvas and the greyscale weight
    /// buffer — because that is the session contract `clear_mask` documents:
    /// the brush writes both, Apply bakes the grey, and a surface that wrote
    /// only the canvas would show strokes that bake to nothing.
    ///
    /// The exact painted SHAPE is used wherever the area has one. A brush area
    /// arrives as `SpotCoverage` (its dabs, rasterised), and asking a model to
    /// regenerate the enclosing disk of a long thin stroke would rewrite a
    /// circle of content the photographer never touched.
    pub(crate) fn paint_imported_removals(&mut self) -> usize {
        let Some(base) = self.base_preview.as_ref() else { return 0 };
        let (mw, mh) = base.dimensions();
        if mw == 0 || mh == 0 {
            return 0;
        }
        let wanted: Vec<_> =
            autoshade::render::retouch_spots(&self.recipe, mw as usize, mh as usize)
                .into_iter()
                .filter(|s| s.origin.is_synthesised())
                .collect();
        if wanted.is_empty() {
            return 0;
        }
        // Fill's own area — the verb these shapes are painted for.
        self.select_brush_owner(BrushOwner::Fill);
        // At the PREVIEW's dimensions, which is the frame the brush paints in
        // and the frame `export_mask_png` hands on.
        if self.mask_paint.as_ref().is_none_or(|m| m.dimensions() != (mw, mh)) {
            self.mask_paint = Some(image::RgbaImage::new(mw, mh));
            self.paint_mask_changed(Some(false));
        }
        if self.mask_brush_gray.as_ref().is_none_or(|g| g.dimensions() != (mw, mh)) {
            self.mask_brush_gray = Some(image::GrayImage::new(mw, mh));
        }
        let canvas = self.mask_paint.as_mut().expect("just ensured");
        let gray = self.mask_brush_gray.as_mut().expect("just ensured");
        let short = mw.min(mh) as f32;
        for s in &wanted {
            let c = (s.cx * mw as f32, s.cy * mh as f32);
            let r = (s.radius * short).max(1.0);
            match &s.coverage {
                Some(cov) => {
                    // Walk the enclosing disk's box and keep only what the
                    // stroke actually covers.
                    let x0 = (c.0 - r).floor().max(0.0) as u32;
                    let y0 = (c.1 - r).floor().max(0.0) as u32;
                    let x1 = ((c.0 + r).ceil().max(0.0) as u32).min(mw - 1);
                    let y1 = ((c.1 + r).ceil().max(0.0) as u32).min(mh - 1);
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            let nx = (x as f32 + 0.5) / mw as f32;
                            let ny = (y as f32 + 0.5) / mh as f32;
                            if cov.weight_at(nx, ny) > 0.5 {
                                canvas.put_pixel(x, y, image::Rgba([255, 64, 64, 160]));
                                gray.put_pixel(x, y, image::Luma([255]));
                            }
                        }
                    }
                }
                // An ellipse IS its disk — 84 of the library's 121 areas.
                None => {
                    stamp_dot_px(canvas, c, r, image::Rgba([255, 64, 64, 160]), BrushTip::HARD);
                    stamp_dot_gray(gray, c, r, 255, BrushTip::HARD);
                }
            }
        }
        self.paint_mask_changed(None);
        // The whole canvas changed, so a pending sub-rect from an earlier
        // stroke must not turn this into a partial GPU upload (see clear_mask).
        self.mask_dirty_rect = None;
        wanted.len()
    }

    /// The one notification door for every paint-buffer replacement/write.
    /// Callers may supply a known answer only from the pixels they just wrote:
    /// fresh/cleared = false, an actual red brush stamp = true. Import/erase
    /// leave it unknown. Texture uploads clear mask_dirty, never this memo.
    pub(crate) fn paint_mask_changed(&mut self, painted: Option<bool>) {
        self.mask_painted.set(painted);
        self.mask_dirty = true;
    }

    /// Same alpha threshold as export. Scan at most once per unknown change,
    /// then both the adjust note and verb read the memo in O(1) every frame.
    pub(crate) fn has_painted_mask(&self) -> bool {
        if let Some(painted) = self.mask_painted.get() {
            return painted;
        }
        let painted = self.mask_paint.as_ref().is_some_and(|m| {
            #[cfg(test)]
            self.mask_presence_scans.set(self.mask_presence_scans.get() + 1);
            m.pixels().any(|p| p[3] > 10)
        });
        self.mask_painted.set(Some(painted));
        painted
    }

    /// PNG bytes of the EXPORT mask: painted → transparent (regenerate / heal
    /// here), unpainted → opaque. None if nothing is painted — mirrors the web.
    pub(crate) fn export_mask_png(&self) -> Option<Vec<u8>> {
        if !self.has_painted_mask() {
            return None;
        }
        export_png_of(self.mask_paint.as_ref()?)
    }

    pub(crate) fn clear_mask(&mut self) {
        if let Some(m) = &mut self.mask_paint {
            for p in m.pixels_mut() {
                *p = image::Rgba([0, 0, 0, 0]);
            }
            self.paint_mask_changed(Some(false));
            // The WHOLE canvas changed: a pending brush sub-rect from an
            // uncommitted stroke would make ensure_mask_tex's partial-upload
            // fast path re-upload only that rectangle, leaving previously
            // painted pixels alive in the GPU texture indefinitely.
            self.mask_dirty_rect = None;
        }
        // The display canvas and the greyscale weight buffer are a
        // DUAL-WRITE pair (the brush writes both; Apply bakes the GRAY) —
        // clearing only the display broke the session's own "bakes exactly
        // what it shows" contract: Apply after Clear still committed the
        // cleared strokes (L15-8). end_mask_brush clears the pair too.
        if let Some(g) = &mut self.mask_brush_gray {
            for p in g.pixels_mut() {
                *p = image::Luma([0]);
            }
        }
        self.paint_last = None;
    }

    /// Bring `owner`'s area onto the canvas. The owner that was there goes to
    /// the store with its presence memo; the requested one comes back the
    /// same way, or blank at the canvas' size when it has none. A live
    /// mask-brush session ends first (its strokes belong to no tool, and
    /// `end_mask_brush` puts the stashed area back before the swap).
    pub(crate) fn select_brush_owner(&mut self, owner: BrushOwner) {
        self.end_mask_brush();
        if owner == self.paint_owner {
            return;
        }
        let Some(cur) = self.mask_paint.take() else {
            // No canvas yet (no photo open): only the label moves.
            self.paint_owner = owner;
            return;
        };
        let (w, h) = cur.dimensions();
        self.paint_store[self.paint_owner.slot()] =
            Some(PaintArea { canvas: cur, painted: std::cell::Cell::new(self.mask_painted.get()) });
        let (canvas, painted) = match self.paint_store[owner.slot()].take() {
            Some(a) => (a.canvas, a.painted.get()),
            None => (image::RgbaImage::new(w, h), Some(false)),
        };
        self.mask_paint = Some(canvas);
        self.paint_mask_changed(painted);
        // The whole canvas changed (see clear_mask on the pending sub-rect).
        self.mask_dirty_rect = None;
        self.paint_last = None;
        self.paint_owner = owner;
    }

    /// Stash the live owner's area for a mask-brush session, which takes the
    /// canvas; `end_mask_brush` puts it back through `unstash_owner_area`.
    fn stash_owner_area(&mut self) {
        if let Some(cur) = self.mask_paint.take() {
            self.paint_store[self.paint_owner.slot()] =
                Some(PaintArea { canvas: cur, painted: std::cell::Cell::new(self.mask_painted.get()) });
        }
    }

    /// The twin of `stash_owner_area`, once the session's canvas is gone: the
    /// owner's area returns unscanned; with nothing stashed the canvas stays
    /// as the caller left it (blank).
    pub(crate) fn unstash_owner_area(&mut self) {
        if let Some(a) = self.paint_store[self.paint_owner.slot()].take() {
            let painted = a.painted.get();
            self.mask_paint = Some(a.canvas);
            self.paint_mask_changed(painted);
            self.mask_dirty_rect = None;
            self.paint_last = None;
        }
    }

    /// Whether `owner`'s brush is the armed canvas tool: the Stamp paints
    /// through `clone_mode`, the other three through `paint_mode`, and a
    /// live mask-brush session belongs to none of them.
    pub(crate) fn brush_armed(&self, owner: BrushOwner) -> bool {
        self.mask_brush.is_none()
            && self.paint_owner == owner
            && if owner == BrushOwner::Stamp { self.clone_mode } else { self.paint_mode }
    }

    /// Arm `owner`'s brush: its area comes onto the canvas, every other
    /// canvas tool is swept (the one exclusion, `disarm_tools`), then the
    /// brush flag goes up — the Stamp's `clone_mode`, the others' `paint_mode`.
    pub(crate) fn arm_brush(&mut self, owner: BrushOwner) {
        self.select_brush_owner(owner);
        self.disarm_tools();
        if owner == BrushOwner::Stamp {
            self.clone_mode = true;
        } else {
            self.paint_mode = true;
        }
    }

    /// Put the brush away — the arm toggle's second click. A live mask-brush
    /// session is a cancel too (R22-3: an orphaned session's Apply row would
    /// bake stale weights), and `end_mask_brush` restores the owner's area.
    pub(crate) fn disarm_brush(&mut self) {
        self.paint_mode = false;
        self.clone_mode = false;
        self.paint_last = None;
        self.end_mask_brush();
    }

    /// The K key: toggle the brush of the tool whose area is on the canvas;
    /// during a mask-brush session it is that session's Esc, as before.
    pub(crate) fn toggle_brush_key(&mut self) {
        if self.mask_brush.is_some() {
            self.disarm_tools();
        } else if self.brush_armed(self.paint_owner) {
            self.disarm_brush();
        } else {
            self.arm_brush(self.paint_owner);
        }
    }

    /// Wipe `owner`'s area, on the canvas or in the store; the other tools'
    /// areas stay.
    pub(crate) fn clear_area(&mut self, owner: BrushOwner) {
        if owner == self.paint_owner && self.mask_brush.is_none() {
            self.clear_mask();
        } else {
            self.paint_store[owner.slot()] = None;
        }
    }

    /// Whether `owner`'s area has strokes (the export's alpha > 10 predicate),
    /// memoised per area exactly as `has_painted_mask` memoises the canvas'.
    pub(crate) fn area_painted(&self, owner: BrushOwner) -> bool {
        if owner == self.paint_owner && self.mask_brush.is_none() {
            return self.has_painted_mask();
        }
        self.paint_store[owner.slot()].as_ref().is_some_and(|a| {
            if let Some(p) = a.painted.get() {
                return p;
            }
            #[cfg(test)]
            self.mask_presence_scans.set(self.mask_presence_scans.get() + 1);
            let p = a.canvas.pixels().any(|px| px[3] > 10);
            a.painted.set(Some(p));
            p
        })
    }

    /// PNG bytes of `owner`'s EXPORT mask (see `export_mask_png`); None when
    /// nothing is painted there.
    pub(crate) fn export_area_png(&self, owner: BrushOwner) -> Option<Vec<u8>> {
        if owner == self.paint_owner && self.mask_brush.is_none() {
            return self.export_mask_png();
        }
        if !self.area_painted(owner) {
            return None;
        }
        export_png_of(&self.paint_store[owner.slot()].as_ref()?.canvas)
    }

    /// Arm a mask-brush session: `target = None` paints a NEW Bitmap mask on
    /// Apply; `Some(i)` edits mask `i`'s raster — seeded into the canvas (as
    /// the red display wash) and the greyscale weight buffer, at canvas
    /// resolution, so the session bakes exactly what it shows.
    pub(crate) fn start_mask_brush(&mut self, target: Option<usize>) {
        self.begin_mask_brush(target, None);
    }

    /// [`Self::start_mask_brush`] over `have`, the weights the session starts
    /// from when they are no mask's (a plug-in's area).
    pub(crate) fn begin_mask_brush(&mut self, target: Option<usize>, have: Option<image::GrayImage>) {
        self.disarm_tools();
        let Some(base) = self.base_preview.as_ref() else { return };
        let (mw, mh) = base.dimensions();
        // The session takes the canvas; the owner's area waits in the store.
        self.stash_owner_area();
        let mut gray = image::GrayImage::new(mw, mh);
        let mut canvas = image::RgbaImage::new(mw, mh);
        let mut seed = |img: &image::GrayImage| {
            let g = image::imageops::resize(img, mw, mh, image::imageops::FilterType::Triangle);
            for (x, y, p) in g.enumerate_pixels() {
                if p[0] > 0 {
                    let a = (p[0] as u16 * 160 / 255) as u8;
                    canvas.put_pixel(x, y, image::Rgba([255, 64, 64, a]));
                }
            }
            gray = g;
        };
        if let Some(have) = &have {
            seed(have);
        }
        // The raster this session SEEDS from, asked by file and not by variant
        // (`render::geometry_raster_path`): a reverse-fit zone rides Lightroom's
        // Select Sky component now, and a `Bitmap`-only test would have made
        // 「🖌 Edit raster」 open an empty canvas over a mask that has pixels.
        if let Some(i) = target
            && let Some(path) =
                self.recipe.masks.get(i).and_then(|m| autoshade::render::geometry_raster_path(&m.mask))
        {
            // Through THE raster entry, in the sensor frame this canvas
            // paints in (a reverse-fit zone may be drawn lens-corrected).
            let at = std::path::Path::new(path);
            match autoshade::render::open_mask_raster(at).and_then(|r| r.into_sensor_gray(&self.recipe, at)) {
                Ok(img) => seed(&img),
                Err(e) => {
                    let t = trf(
                        self.lang,
                        "could not load this mask's raster ({err}) — starting from an empty brush canvas",
                        &[("err", &e.to_string())],
                    );
                    self.toast(ToastKind::Error, t);
                }
            }
        }
        self.mask_paint = Some(canvas);
        self.paint_mask_changed(None);
        self.mask_dirty_rect = None;
        self.mask_brush_gray = Some(gray);
        self.mask_brush = Some((target, false));
        self.paint_mode = true;
        self.status = tr(
            self.lang,
            "Brush mask — paint to select; 「Erase」 removes; 「Apply」 bakes it · Esc cancels",
        )
        .into();
    }

    /// Bake the brush session: the greyscale weight buffer becomes a freshly
    /// CLAIMED raster (the input file is never mutated — saved recipes and
    /// version snapshots keep rendering what they rendered), then the target
    /// mask repoints at it, or a new Bitmap mask is pushed.
    pub(crate) fn commit_mask_brush(&mut self) {
        if let Some(name) = self.plugins.brush.clone() {
            return self.commit_plugin_brush(&name);
        }
        let Some((target, _)) = self.mask_brush else { return };
        let Some(gray) = self.mask_brush_gray.clone() else { return };
        let Some(src) = self.src_path.clone() else { return };
        let lang = self.lang;
        if target.is_none() {
            if gray.pixels().all(|p| p[0] == 0) {
                let t = tr(lang, "nothing painted yet — drag on the image first");
                self.toast(ToastKind::Error, t.to_string());
                return;
            }
            if self.recipe.masks.len() >= 64 {
                let t = tr(lang, "mask limit reached (64) — delete one first");
                self.toast(ToastKind::Error, t.to_string());
                return;
            }
        }
        let written = autoshade::store::claim_raster(&src, "mask-brush")
            .map_err(anyhow::Error::from)
            .and_then(|p| {
                gray.save(&p)?;
                // Durable BEFORE the recipe references it (L03): the JSON
                // commits through fsync, and a raster still in the page
                // cache leaves a saved develop pointing at pixels a power
                // cut never wrote.
                autoshade::store::durable_adopt(&p)?;
                Ok(p)
            });
        match written {
            Ok(path) => {
                let path_s = path.to_string_lossy().into_owned();
                match target {
                    Some(i) if i < self.recipe.masks.len() => {
                        // REPOINT, never re-shape. A zone's geometry is the
                        // Select Sky component the sidecar carries; rewriting
                        // it as a `Bitmap` here would silently take the mask
                        // back OUT of the Lightroom sidecar it now rides in,
                        // as the reward for feathering it. A geometry with no
                        // raster at all has nothing to repoint, so for that one
                        // the bake still MAKES the raster.
                        match autoshade::render::geometry_raster_path_mut(
                            &mut self.recipe.masks[i].mask,
                        ) {
                            Some(slot) => *slot = path_s,
                            None => {
                                self.recipe.masks[i].mask = MaskGeometry::Bitmap { path: path_s }
                            }
                        }
                        self.sel_mask = Some(i);
                        self.status = tr(lang, "mask raster updated — its adjustments now apply to the edited area").into();
                    }
                    _ => {
                        let n = self.recipe.masks.len();
                        self.recipe.masks.push(autoshade::recipe::LocalAdjustment {
                            mask: MaskGeometry::Bitmap { path: path_s },
                            name: trf(lang, "Brush {n}", &[("n", &(n + 1).to_string())]),
                            ..Default::default()
                        });
                        self.sel_mask = Some(n);
                        self.status = tr(lang, "brush mask created — pull its sliders in 「Local Masks」 (all 0 now, no visible effect yet)").into();
                    }
                }
                self.sel_component = None;
                self.dirty = true;
                self.overlay_stale = true;
                self.disarm_tools(); // ends the session and clears the canvas
            }
            Err(e) => {
                let t = trf(
                    lang,
                    "could not save the brush mask ({err})",
                    &[("err", &e.to_string())],
                );
                self.toast(ToastKind::Error, t);
            }
        }
    }

    /// Bake one raster op (feather / expand / contract) on mask `i`'s bitmap:
    /// load → transform → claim a fresh raster → repoint (immutability rule —
    /// see commit_mask_brush). Synchronous at the raster's own resolution.
    pub(crate) fn bake_mask_raster(
        &mut self,
        i: usize,
        op: impl FnOnce(&image::GrayImage) -> image::GrayImage,
        tag: &str,
    ) {
        let Some(src) = self.src_path.clone() else { return };
        let Some(path) = self
            .recipe
            .masks
            .get(i)
            .and_then(|m| autoshade::render::geometry_raster_path(&m.mask))
            .map(str::to_string)
        else {
            return;
        };
        let lang = self.lang;
        // Through THE raster entry, baked in the sensor frame the result is
        // written in (unmarked).
        let at = std::path::Path::new(&path);
        let done = autoshade::render::open_mask_raster(at)
            .and_then(|r| r.into_sensor_gray(&self.recipe, at))
            .map(|img| op(&img))
            .and_then(|g| {
                let p = autoshade::store::claim_raster(&src, tag).map_err(anyhow::Error::from)?;
                g.save(&p).map_err(anyhow::Error::from)?;
                // Same L03 rule as the brush writer: payload durable first.
                autoshade::store::durable_adopt(&p)?;
                Ok(p)
            });
        match done {
            Ok(p) => {
                // Repoint in place — same rule, same reason as
                // `commit_mask_brush`. The read above already proved this
                // geometry carries a raster, so the slot is there.
                if let Some(slot) =
                    autoshade::render::geometry_raster_path_mut(&mut self.recipe.masks[i].mask)
                {
                    *slot = p.to_string_lossy().into_owned();
                }
                self.dirty = true;
                self.overlay_stale = true;
                self.status =
                    tr(lang, "mask raster updated — its adjustments now apply to the edited area")
                        .into();
            }
            Err(e) => {
                let t = trf(
                    lang,
                    "could not edit this mask's raster ({err})",
                    &[("err", &e.to_string())],
                );
                self.toast(ToastKind::Error, t);
            }
        }
    }

    /// Refine mask `i`'s raster to FULL resolution: build the full-res GUIDE
    /// pixels in a worker, guided-filter the raster against them
    /// (render::refine_mask_guided), save under a fresh claim. The result is
    /// matched back by the stored raster reference — the strip may have
    /// changed while the worker ran.
    ///
    /// TWO paths, deliberately not one: the guide is the ACTIVE VARIANT's
    /// pixel source (`active_source_path` — a retouched/generated variant
    /// refines against the pixels on screen, not the negative underneath),
    /// while the output raster is claimed against `src_path` so it lands in
    /// THIS photo's develop directory (`store::raster_target` homes a claim by
    /// source; a variant-homed claim would split this photo's rasters away
    /// from its version snapshots and its deleted-version registry).
    /// The guide goes through `render::source_pixels`, the one raw-vs-baked
    /// dispatch — this worker fed a .ARW straight to `decode::load_image`
    /// since v0.22, which is the "AI mask refine failed" report.
    pub(crate) fn start_mask_refine(&mut self, i: usize) {
        // The frame gate the seven pixel doors take (panels/retouch.rs):
        // the guide is read through `source_pixels` in the EXIF frame while
        // the raster being refined was turned into the plate frame by
        // `rotate_recipe`, and a guided filter handed a turned mask and an
        // unturned guide writes a refined raster that fits neither.
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let Some(src) = self.src_path.clone() else { return };
        let Some(guide_src) = self.active_source_path() else { return };
        let Some(path) = self
            .recipe
            .masks
            .get(i)
            .and_then(|m| autoshade::render::geometry_raster_path(&m.mask))
            .map(str::to_string)
        else {
            return;
        };
        self.busy = true;
        self.status =
            tr(self.lang, "Refining the mask to full resolution (decoding the full-size source) …")
                .into();
        let stored_ref = path.clone();
        // The budget precheck below is an AGGREGATE question ("would the refined
        // raster still be loadable next to this recipe's other active
        // rasters?"), so the recipe travels with the job. Spawn-time snapshot by
        // design: it is the same recipe the landing re-validates `stored_ref`
        // against, and the alternative — reading `self.recipe` from the worker —
        // is not available on a background thread anyway.
        let recipe_at_spawn = self.recipe.clone();
        self.spawn_worker(
            move || {
                // Budget permit BEFORE the big-decode mutex — the one ordering
                // every taker of both follows (budget.rs).
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&guide_src)));
                let res = (|| -> anyhow::Result<MaskRefineOutcome> {
                    // Through THE raster entry, refined in the sensor frame
                    // the full-resolution guide is in (written unmarked).
                    let at = std::path::Path::new(&path);
                    let mask = autoshade::render::open_mask_raster(at)
                        .and_then(|r| r.into_sensor_gray(&recipe_at_spawn, at))
                        .map_err(|e| anyhow::anyhow!("load mask raster {path}: {e:#}"))?;
                    // The same process-wide permit the master/thumb decodes
                    // take: this arm is a FULL-resolution develop or decode by
                    // definition (no cap — full-resolution edges are the whole
                    // point of refining), so it always counts as a big one.
                    let _big_permit = big_decode_gate().lock().unwrap_or_else(|p| p.into_inner());
                    let full = autoshade::render::source_pixels(&guide_src, None)?;
                    // BEFORE the filter and before any claim: a refined raster
                    // is written at the GUIDE's resolution, and one past the
                    // mask budget could never be read back — the mask would go
                    // silently inert at the next open and at export. Refuse
                    // here, with nothing written, instead of at delivery time.
                    // A typed fact, not a sentence: the landing does the
                    // wording (L12#4).
                    //
                    // The question is the AGGREGATE one the loader actually
                    // asks (R22 H1): this raster PLUS the recipe's other active
                    // rasters, minus the one this write replaces. Asking only
                    // "does this raster fit alone?" passed a second 61 MP
                    // refine and then blew the 256 MB aggregate — hard bail at
                    // export, silent skip in the preview.
                    if !autoshade::render::mask_raster_write_fits_budget(
                        &recipe_at_spawn,
                        Some(stored_ref.as_str()),
                        full.width(),
                        full.height(),
                    ) {
                        return Ok(MaskRefineOutcome::OverBudget {
                            w: full.width(),
                            h: full.height(),
                        });
                    }
                    let long = full.width().max(full.height());
                    let refined = autoshade::render::refine_mask_guided(
                        &mask,
                        &full,
                        (long / 500).max(4) as usize,
                        1e-4,
                    );
                    let out = autoshade::store::claim_raster(&src, "mask-refined")?;
                    refined.save(&out)?;
                    // Same L03 rule as the brush writer: durable first.
                    autoshade::store::durable_adopt(&out)?;
                    Ok(MaskRefineOutcome::Refined(i, stored_ref, out))
                })();
                Msg::MaskRefined(res)
            },
            |e| Msg::MaskRefined(Err(e)),
        );
    }
}

/// PNG bytes of one canvas' EXPORT mask: painted → transparent (regenerate /
/// heal here), unpainted → opaque — the alpha > 10 predicate of `has_painted_mask`.
fn export_png_of(m: &image::RgbaImage) -> Option<Vec<u8>> {
    let (w, h) = (m.width(), m.height());
    let mut out = image::RgbaImage::new(w, h);
    for (x, y, p) in m.enumerate_pixels() {
        let painted = p.0[3] > 10;
        out.put_pixel(x, y, image::Rgba([0, 0, 0, if painted { 0 } else { 255 }]));
    }
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(out)
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .ok()?;
    Some(buf)
}
