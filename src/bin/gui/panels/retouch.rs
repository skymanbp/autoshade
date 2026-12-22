//! Retouch panel: paint/clone/fill/heal/AI tools.

use crate::*;

/// The picture `recipe` makes of the card, before straighten and crop. Shared
/// by adjust, which hands it the card's live recipe (the picture the canvas
/// shows), and fill, which hands it what the patch is laid on
/// (`AutoShadeApp::base_picture_recipe`: the base layer, before the lens blur);
/// at the source's film edge; downstream crop/straighten stay on the view.
///
/// In the frame the card's base is in (v1.17.0): lens-corrected under Camera
/// Raw's law, so the model is shown the corrected picture the canvas shows.
/// The brush mask paired with it is stored in the SENSOR frame and is mapped
/// onto this one by the fill ([`autoshade::render::Master::rgba_to_frame`]),
/// and the layer or card it makes is stamped with the frame.
fn developed_card_pixels(
    path: &std::path::Path,
    recipe: &EditRecipe,
    full_res: bool,
) -> anyhow::Result<autoshade::render::Master> {
    let raw = autoshade::decode::is_raw(path);
    let frame = autoshade::render::SourceFrame::of(path)?;
    frame.check(recipe)?;
    let part = autoshade::render::BasePart::of(recipe);
    // The card's own base (v1.17.0): the profile and Look table its recipe
    // names are in the pixels the preview develop below is handed; the
    // master keeps `part`.
    let base = autoshade::render::source_pixels_for(
        path,
        &autoshade::render::BasePart::of(recipe),
        (raw && !full_res).then_some(2048),
    )?;
    let geom = autoshade::render::geometry_profile(recipe);
    let corrected = frame.corrected();
    let image = autoshade::render::develop_preview_framed(
        &base,
        recipe,
        &autoshade::diag::pixels(),
        autoshade::render::MaskFrame::sampled(&geom, corrected),
        autoshade::decode::film_short_edge(path),
        &frame,
    );
    autoshade::render::Master::of(image, &frame, &part)
}

/// What cuts the sky or the main subject out of a picture for a fill: the
/// segmentation sidecar the CLI's workshop uses (`segment::segment_file`),
/// or a test's stand-in. Writes a grey mask (white = the area) to `cut`.
pub(crate) type SegmentRunner = fn(what: &str, staged: &std::path::Path, cut: &std::path::Path) -> anyhow::Result<()>;

/// The fill's area as the segmenter cuts `what` ("sky" or "subject") out of
/// `picture` — the card's developed pixels, in the frame a painted fill mask
/// is in — as the fill's RGBA mask, transparent where the area is (the CLI
/// workshop's rule, `workshop::run`). Fails with the segmenter's own reason,
/// or when it found none of the area.
fn segmented_fill_mask(
    cfg: &autoshade::config::Config,
    what: &str,
    picture: &image::DynamicImage,
    runner: Option<SegmentRunner>,
) -> anyhow::Result<image::RgbaImage> {
    let staged = gui_tmp_png("fill-frame");
    let cut = gui_tmp_png("fill-cut");
    picture.to_rgb8().save(&staged)?;
    let ran = match runner {
        Some(run) => run(what, &staged, &cut),
        None => autoshade::segment::segment_file(&autoshade::segment::SegmentOpts::from_config(cfg, what), &staged, &cut).map(|_| ()),
    };
    let _ = std::fs::remove_file(&staged);
    let grey = ran.and_then(|()| Ok(autoshade::render::open_mask_bounded(&cut)?.to_luma8()));
    let _ = std::fs::remove_file(&cut);
    let grey = grey?;
    if !grey.pixels().any(|p| p.0[0] > 127) {
        anyhow::bail!("the segmenter found no {what} in this photo");
    }
    Ok(image::RgbaImage::from_fn(grey.width(), grey.height(), |x, y| image::Rgba([0, 0, 0, 255 - grey.get_pixel(x, y).0[0]])))
}

/// The brush radius range, in After-image display px. The ceiling was 80 —
/// a 160 px disc, too small to paint a sky on a large screen in one pass.
pub(crate) const BRUSH_R_MIN: f32 = 4.0;
pub(crate) const BRUSH_R_MAX: f32 = 200.0;
/// How long the ring stays up, with its size, after the size changes.
const BRUSH_SIZE_FLASH_S: f64 = 1.2;

impl AutoShadeApp {
    /// Brush-paint into the mask while dragging on the After image. The canvas
    /// is full-frame at preview resolution; pointer→canvas goes through the
    /// view transform so painting stays accurate at any zoom, and the brush
    /// radius converts display px → canvas px by the current pixel scale.
    pub(crate) fn handle_paint(&mut self, resp: &egui::Response, xf: ViewXform) {
        let brush = self.brush;
        let tip = self.brush_tip();
        let (dims, deg, dist) = self.geom_ctx();
        // Mask-brush session: strokes write the display canvas AND the
        // greyscale weight buffer; erase clears both.
        let erase = self.mask_brush.is_some_and(|(_, e)| e);
        let display_px = if erase {
            image::Rgba([0, 0, 0, 0])
        } else {
            image::Rgba([255, 64, 64, 160])
        };
        let gray_v: u8 = if erase { 0 } else { 255 };
        let mut gray = self.mask_brush_gray.take();
        let Some(m) = self.mask_paint.as_mut() else {
            self.mask_brush_gray = gray;
            return;
        };
        let (mw, mh) = (m.width() as f32, m.height() as f32);
        // The canvas lives in the ORIGINAL frame (fill/heal edit source
        // pixels), so pointer positions map out of the transformed view.
        let to_mask = |p: egui::Pos2| {
            let (nx, ny) = xf.to_norm(p);
            let (ox, oy) = view_norm_to_orig(nx, ny, dims, deg, &dist);
            (ox * mw, oy * mh)
        };
        // Brush radius in MASK pixels, measured through the SAME nonlinear
        // view→original chain the centers use: map the pointer and a point one
        // display-radius to its right, take their mask-space distance. Under
        // straighten/distortion a fixed display brush covers a position-
        // dependent original-frame extent — the old constant horizontal-UV
        // conversion mismatched the painted footprint there. Neutral geometry
        // degenerates to exactly the old constant.
        let brush_at = |p: egui::Pos2| {
            let a = to_mask(p);
            // Probe BOTH directions and keep the larger. `ViewXform::to_norm`
            // CLAMPS to the viewport, so a rightward-only probe mapped to the
            // same point as the centre once the pointer reached the right
            // edge: the distance went to zero, the `.max(1.0)` floor took
            // over, and a 30 px brush stamped a single mask pixel exactly
            // where the user was painting along that edge. The chain is
            // smooth, so the direction with room measures the same radius.
            let probe = |dx: f32| {
                let b = to_mask(p + egui::vec2(dx, 0.0));
                ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
            };
            probe(brush).max(probe(-brush)).max(1.0)
        };
        // Union a brush segment's bounding box (± radius, canvas px) into the
        // pending dirty rect — ensure_mask_tex's partial-upload path.
        let grow = |rect: &mut Option<[u32; 4]>, a: (f32, f32), b: (f32, f32), r: f32| {
            let r = r + 1.0;
            let n = [
                (a.0.min(b.0) - r).floor().clamp(0.0, mw) as u32,
                (a.1.min(b.1) - r).floor().clamp(0.0, mh) as u32,
                (a.0.max(b.0) + r).ceil().clamp(0.0, mw) as u32,
                (a.1.max(b.1) + r).ceil().clamp(0.0, mh) as u32,
            ];
            *rect = Some(match rect {
                Some(o) => [o[0].min(n[0]), o[1].min(n[1]), o[2].max(n[2]), o[3].max(n[3])],
                None => n,
            });
        };
        let mut stamped = false;
        // Ink from the moment the PRIMARY button goes down on the canvas
        // (2026-10-13, user: 「操作感觉也不连贯」): egui reports a drag only
        // once the pointer has travelled ~6 px, and a press that stayed put
        // only as a click on RELEASE, so a stroke used to start late and a dab
        // appeared only when the button came up. Primary only — a secondary
        // or middle drag is the caller's pan — and never with Space held, the
        // pan chord, whose press frame comes before the caller sees a drag.
        let down = resp.is_pointer_button_down_on()
            && resp.ctx.input(|i| i.pointer.primary_down() && !i.key_down(egui::Key::Space));
        if down {
            if let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                let cur = to_mask(p);
                let r = brush_at(p);
                match self.paint_last {
                    Some(prev) => {
                        stamped = stamp_line_px(m, prev, cur, r, display_px, tip);
                        if let Some(g) = gray.as_mut() {
                            stamp_line_gray(g, prev, cur, r, gray_v, tip);
                        }
                    }
                    // First stroke frame: from the PRESS ORIGIN (on the press
                    // frame itself that is the pointer, so a still press
                    // stamps one dab at once).
                    None => {
                        let start = ui_press_origin(resp).map(&to_mask).unwrap_or(cur);
                        stamped = stamp_line_px(m, start, cur, r, display_px, tip);
                        if let Some(g) = gray.as_mut() {
                            stamp_line_gray(g, start, cur, r, gray_v, tip);
                        }
                        grow(&mut self.mask_dirty_rect, start, cur, r);
                    }
                }
                grow(&mut self.mask_dirty_rect, self.paint_last.unwrap_or(cur), cur, r);
                self.paint_last = Some(cur);
            }
        } else {
            // No stroke is in flight while the button is up — clearing here
            // (not just on drag_stopped) also covers strokes interrupted by
            // Esc / hold-B / an Alt source-pick, whose drag_stopped frame
            // never reaches this handler and used to leave a stale anchor
            // that drew a full-width connecting streak into the next stroke.
            self.paint_last = None;
        }
        self.mask_brush_gray = gray;
        if stamped {
            if erase {
                self.paint_mask_changed(None);
            } else {
                self.paint_mask_changed(Some(true));
            }
        }
    }

    /// Clone-stamp interaction: Alt+click picks the SOURCE point (stored in
    /// the original frame like every pixel-path coordinate); plain drags paint
    /// the target into the Stamp's own area. The picked source stays marked
    /// with a crosshair ring so the offset is always visible.
    pub(crate) fn handle_clone(&mut self, ui: &egui::Ui, resp: &egui::Response, xf: ViewXform) {
        let alt = ui.input(|i| i.modifiers.alt);
        if alt {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if resp.clicked()
                && let Some(q) = resp.interact_pointer_pos()
            {
                let (dims, deg, dist) = self.geom_ctx();
                let (nx, ny) = xf.to_norm(q);
                self.clone_src = Some(view_norm_to_orig(nx, ny, dims, deg, &dist));
                self.status = tr(
                    self.lang,
                    "Clone source sampled — brush the area to cover, then 「⎘ Clone painted area」",
                )
                .into();
            }
        } else {
            self.handle_paint(resp, xf);
        }
        if let Some((sx, sy)) = self.clone_src {
            let (dims, deg, dist) = self.geom_ctx();
            let (vx, vy) = orig_norm_to_view(sx, sy, dims, deg, &dist);
            let q = xf.to_screen(vx, vy);
            let p = ui.painter_at(xf.rect);
            // ACCENT, per the two-tier colour rule: on-canvas tool overlays
            // never wear the PILL chrome gold — a source pin sampled on skin,
            // sand or a sunset sky simply vanished in gold.
            p.circle_stroke(q, 9.0, egui::Stroke::new(2.0, ACCENT));
            p.line_segment(
                [q - egui::vec2(13.0, 0.0), q + egui::vec2(13.0, 0.0)],
                egui::Stroke::new(1.0, ACCENT),
            );
            p.line_segment(
                [q - egui::vec2(0.0, 13.0), q + egui::vec2(0.0, 13.0)],
                egui::Stroke::new(1.0, ACCENT),
            );
        }
    }

    /// R27 — every pixel worker takes this gate: heal, fill, adjust, clone,
    /// AI denoise, stack and reimagine. They take the PHOTO PATH and
    /// re-develop it through `render::source_pixels`, which applies the EXIF
    /// orientation and NOTHING else, while the canvas is in the frame
    /// `recipe.quarter_turns` produces. On a turned photo those are different
    /// frames, and each door suffers it in its own way:
    ///   * the masked four (heal, fill, adjust, clone) export their mask from
    ///     the turned canvas, so the repair lands on the wrong pixels — BAKED,
    ///     into a master no slider can undo;
    ///   * the mask-free three (AI denoise, stack, reimagine) land their
    ///     master as a ◈/▦/✨ card whose raster is in the EXIF frame:
    ///     `load_active` installs it as the plate, and `sync_base_turns`
    ///     cannot turn a baked card — the canvas shows it sideways.
    ///
    /// Refused with a reason rather than approximated. Threading the turn
    /// through `source_pixels` is its own change: that function is THE
    /// raw-vs-baked dispatch and denoise / match / reverse-fit share it.
    /// Registered limitation (ROADMAP, R27 Batch-2 ②).
    ///
    /// The AI mask refine (`masks.rs`) takes it too, since 2026-09-24: its
    /// guide is decoded in the EXIF frame and the raster it refines was
    /// turned into the plate frame.
    ///
    /// Returns `true` when the caller must stop.
    pub(crate) fn refuse_pixel_work_on_a_turned_photo(&mut self) -> bool {
        if self.recipe.quarter_turns.is_multiple_of(4) {
            return false;
        }
        self.status = tr(
            self.lang,
            "this photo is turned, and pixel repairs still work on the un-turned frame — turn it back to 0 first",
        )
        .into();
        true
    }

    /// Generative fill: the model is shown THIS card's developed picture —
    /// the card's own pixel source under its live recipe, in the original
    /// frame the mask is painted in (geometry is a view, not a pixel) — the
    /// painted area is regenerated from the prompt (blank = remove), and the
    /// result lands as a layer of this card's base (`RetouchKind::Layer`). Of
    /// a two-layer card (v1.19.4) the picture is the BASE layer's, never the
    /// manual one's: the patch is laid in the base, under the manual layer,
    /// which would otherwise reach it twice. Heal / clone / denoise
    /// stay in-place touch-ups of the neutral master: they are pixel
    /// arithmetic, not a model that has to see the picture. Through v1.3.4
    /// this too was in-place on the neutral base, so the model was shown a
    /// develop 0.6–1.4 EV under the card's Before with none of its sliders
    /// or masks, and the card's content-keyed corrections then landed on
    /// content they were never solved for (user, 2026-09-15: 「不是基于当前
    /// 变体生成的，而是原图」). Runs on a worker thread.
    pub(crate) fn start_fill(&mut self) {
        self.start_fill_on(None);
    }

    /// [`Self::start_fill`] with the area named instead of painted: `Some`
    /// ("sky" / "subject") cuts it out of the card's picture inside the
    /// worker (`segmented_fill_mask`), under the same cancel; `None` is the
    /// painted area, or the words alone.
    pub(crate) fn start_fill_on(&mut self, area: Option<&'static str>) {
        // The photo names the artifact (as a reimagine's is named); the
        // card's OWN pixel source (a ✨/✎ card → its raster, ▣/◭ → the
        // negative) is what its recipe develops in the worker below.
        let Some(src) = self.src_path.clone() else { return };
        let Some(path) = self.active_source_path() else { return };
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang; // pre-spawn UI statuses only; results land as FACTS (L12#4)
        // Blank = remove: the library substitutes its removal instruction
        // (`generative::fill_prompt`), so an empty box is a verb, not an
        // error — the mask already says what should go.
        let prompt = self.fill_prompt.trim().to_string();
        // No painted area: the words alone say what to change, and the model
        // finds where (`generative::auto_fill_onto`; user request 2026-10-12,
        // 「跟原先的涂抹后ai生成一个道理，只不过省去了涂抹这一步骤」). Only an empty
        // box over an empty canvas has nothing to go on.
        let mask_png = if area.is_some() { None } else { self.export_area_png(BrushOwner::Fill) };
        if area.is_none() && mask_png.is_none() && prompt.is_empty() {
            self.status = tr(lang, "write what to change (e.g. remove the wires on the left), or paint the area to remove (🖌 Paint area, in this section)").into();
            return;
        }
        let Some(out) = unique_out(&src, "fill") else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        self.busy = true;
        self.status = if self.fill_fullres {
            tr(lang, "generative fill (full-res render)… (slow, minutes)").into()
        } else {
            tr(lang, "generative fill via gpt-image… (high quality can run minutes — progress in the status bar; ✕ Cancel to stop)").into()
        };
        let quality = ["high", "medium", "low"][self.fill_quality.min(2)].to_string();
        let full_res = self.fill_fullres;
        // The card's live develop, captured at the click like every other
        // input the worker reads — the layer the patch is laid in, without the
        // manual one and the lens blur over it; the source kind decides the
        // working size.
        let recipe = self.base_picture_recipe();
        let edge = self.canvas_edge(); // show at the CANVAS's res (canvas_edge)
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let cfg = self.worker_config();
        #[cfg(test)]
        let runner = self.workshop_run.segment;
        #[cfg(not(test))]
        let runner: Option<SegmentRunner> = None;
        let ptx = self.tx.clone();
        self.spawn_worker(
            move || {
                // Progress heartbeats → status bar; the cancel flag stops the
                // stream between events. Installed on THIS worker thread only.
                autoshade::generative::set_worker_hooks(Some(autoshade::generative::WorkerHooks {
                    progress: Box::new(move |m| {
                        let _ = ptx.send(Msg::Progress(epoch, m));
                    }),
                    cancel: flag,
                }));
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path))); // full-frame commit budget (budget.rs)
                let res = scope.run(|| -> RetouchDone {
                    let cfg = cfg();
                    let base = || developed_card_pixels(&path, &recipe, full_res);
                    let note = if let Some(what) = area {
                        // The named area, cut from the very picture the model
                        // is shown — one develop for both.
                        let master = base()?;
                        let mask = segmented_fill_mask(&cfg, what, &master.image, runner)?;
                        let mask_tmp = gui_tmp_png("fill");
                        mask.save(&mask_tmp)?;
                        let r = autoshade::generative::retouch_onto(
                            &cfg,
                            &src,
                            move || Ok(master),
                            "this card's look",
                            &autoshade::generative::FillJob {
                                mask_path: &mask_tmp,
                                prompt: &prompt,
                                quality: &quality,
                                out: &out,
                                layer: true,
                            },
                        );
                        let _ = std::fs::remove_file(&mask_tmp);
                        r?;
                        RetouchNote::Filled(out.clone())
                    } else if let Some(mask_png) = mask_png {
                        let mask_tmp = gui_tmp_png("fill");
                        std::fs::write(&mask_tmp, &mask_png)?;
                        let r = autoshade::generative::retouch_onto(
                            &cfg,
                            &src,
                            base,
                            "this card's look",
                            &autoshade::generative::FillJob {
                                mask_path: &mask_tmp,
                                prompt: &prompt,
                                quality: &quality,
                                out: &out,
                                layer: true,
                            },
                        );
                        let _ = std::fs::remove_file(&mask_tmp);
                        r?;
                        RetouchNote::Filled(out.clone())
                    } else {
                        let report = autoshade::generative::auto_fill_onto(
                            &cfg,
                            &src,
                            base,
                            "this card's look",
                            &autoshade::generative::AutoFillJob { prompt: &prompt, quality: &quality, out: &out },
                        )?;
                        RetouchNote::FoundFilled { out: out.clone(), coverage: report.coverage }
                    };
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    // Layer (2026-10-01, user decision): the patch joins this
                    // card's develop (`RetouchKind::Layer`); through v1.6.7 it
                    // landed as a new ✨ card. FACTS, not prose (L12#4): the
                    // landing renders these with the language live when the
                    // result lands.
                    Ok((img, note, out, RetouchKind::Layer))
                });
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Edit the active generated card's live picture. The fold's own painted
    /// area (`BrushOwner::Adjust`) chooses the region path at the click; blank
    /// means remove there.
    /// Every answer is a new ✨ card, so the source stays immutable and the
    /// result can be adjusted again or reverse-fit like any generated card.
    pub(crate) fn start_adjust(&mut self) {
        let Some(src) = self.src_path.clone() else { return };
        let Some(path) = self.active_source_path() else { return };
        if !self.can_adjust() || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang;
        let prompt = self.adjust_prompt.trim().to_string();
        let mask_png = self.export_area_png(BrushOwner::Adjust);
        let region = mask_png.is_some();
        let Some(out) = unique_out(&src, "adjust") else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        self.busy = true;
        self.status = tr(lang, "adjusting generated image via gpt-image… (high quality can run minutes — progress in the status bar; ✕ Cancel to stop)").into();
        let quality = ["high", "medium", "low"][self.adjust_quality.min(2)].to_string();
        let recipe = self.recipe.clone();
        let edge = self.canvas_edge();
        let out_claim = out.clone();
        let out_panic = out.clone();
        let (epoch, flag) = self.arm_cancel();
        let ptx = self.tx.clone();
        self.spawn_worker(
            move || {
                autoshade::generative::set_worker_hooks(Some(autoshade::generative::WorkerHooks {
                    progress: Box::new(move |m| {
                        let _ = ptx.send(Msg::Progress(epoch, m));
                    }),
                    cancel: flag,
                }));
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path)));
                let res = (|| -> RetouchDone {
                    let cfg = autoshade::config::Config::load();
                    let base = || developed_card_pixels(&path, &recipe, false);
                    let divergence = if let Some(mask_png) = mask_png {
                        let mask_tmp = gui_tmp_png("adjust");
                        std::fs::write(&mask_tmp, &mask_png)?;
                        let r = autoshade::generative::retouch_onto(
                            &cfg, &src, base, "this card's look",
                            &autoshade::generative::FillJob {
                                mask_path: &mask_tmp, prompt: &prompt, quality: &quality, out: &out, layer: false,
                            },
                        );
                        let _ = std::fs::remove_file(&mask_tmp);
                        r?;
                        None
                    } else {
                        let report = autoshade::generative::adjust_onto(
                            &cfg, &src, base, "this card's look",
                            &autoshade::generative::AdjustJob {
                                prompt: &prompt, quality: &quality, out: &out,
                            },
                        )?;
                        Some(report.divergence)
                    };
                    // baked-by-construction: the ./out PNG master this adjust just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    Ok((img, RetouchNote::Adjusted { out: out.clone(), region, divergence }, out, RetouchKind::NewGenerated))
                })();
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // A panic skips the normal tail; return its empty claim too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Heal: AI auto-detect (use_mask=false) or the painted mask (use_mask=true).
    /// Pixel retouch from surrounding real pixels; saves to ./out. `limit` is
    /// a mask raster the heal is held to (`retouch::heal`'s limit): the
    /// Portraits panel's 🤖 Remove blemishes passes the face mask's; the
    /// Retouch panel passes none.
    pub(crate) fn start_heal(&mut self, use_mask: bool, limit: Option<PathBuf>) {
        // Heal the ACTIVE variant's pixels (Generated → its origin PNG).
        let Some(path) = self.active_source_path() else { return };
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang; // pre-spawn UI statuses only; results land as FACTS (L12#4)
        let mask_png = if use_mask {
            match self.export_area_png(BrushOwner::Heal) {
                Some(b) => Some(b),
                None => {
                    self.status =
                        tr(lang, "paint the spots first (🖌 Paint area, in this section), then Heal area").into();
                    return;
                }
            }
        } else {
            None
        };
        let Some(out) = unique_out(&path, "heal") else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        self.busy = true;
        self.status = if use_mask {
            tr(lang, "healing painted area…").into()
        } else if limit.is_some() {
            tr(lang, "Removing blemishes on the face… (~10-30s)").into()
        } else {
            tr(lang, "AI healing… (~10-30s)").into()
        };
        #[cfg(test)]
        {
            self.portrait.heal_asked = Some((use_mask, limit.clone()));
        }
        #[cfg(test)]
        let runner = self.portrait.heal_runner;
        #[cfg(not(test))]
        let runner: Option<crate::panels::portrait::HealRunner> = None;
        let in_face = limit.is_some();
        let full_res = self.heal_fullres;
        let edge = self.canvas_edge(); // bake at the CANVAS's res (canvas_edge)
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        // The master is baked over the canvas's own base (v1.17.0): its
        // recipe's camera profile and Look table, which the card's preview
        // develop cannot add afterwards.
        let part = autoshade::render::BasePart::of(&self.recipe);
        // Local compute: Cancel = abandon (epoch discard); the spot finder's
        // model call answers to the flag (`model_scope`).
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        self.spawn_worker(
            move || {
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path))); // full-frame commit budget (budget.rs)
                let res = scope.run(|| -> RetouchDone {
                    let cfg = autoshade::config::Config::load();
                    let mask_tmp = match mask_png {
                        Some(bytes) => {
                            let t = gui_tmp_png("heal");
                            std::fs::write(&t, &bytes)?;
                            Some(t)
                        }
                        None => None,
                    };
                    // Test seam (`PortraitState::heal_runner`): a headless
                    // test stands in for the billed detect + heal.
                    let rep = match runner {
                        Some(run) => run(&path, limit.as_deref(), &out),
                        None => autoshade::retouch::heal(&cfg, &path, &part, mask_tmp.as_deref(), !use_mask, full_res, limit.as_deref(), &out),
                    };
                    if let Some(t) = &mask_tmp {
                        let _ = std::fs::remove_file(t);
                    }
                    let rep = rep?;
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    // The report's rationale (AI-detect fallback, budget
                    // skips) must reach the status — stderr is invisible in
                    // the windowed GUI (L08 rule). Split per the L12#2B
                    // suffix contract: typed notes render localized at the
                    // landing; on a mismatch the whole string rides as prose.
                    let det = autoshade::rationale::render_en(&rep.notes);
                    let (ai_prose, notes) = match rep.rationale.strip_suffix(det.as_str()) {
                        Some(p) => (p.to_string(), rep.notes),
                        None => (rep.rationale.clone(), Vec::new()),
                    };
                    // InPlace: bake into the active variant's base + repoint origin.
                    Ok((
                        img,
                        RetouchNote::Healed { n: rep.spots, out: out.clone(), ai_prose, notes, in_face },
                        out,
                        RetouchKind::InPlace,
                    ))
                });
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// AI denoise as an ACTIVE canvas operation (2026-09-15): denoise the
    /// current card's pixel source at full resolution — a RAW on its sensor
    /// mosaic before demosaic, a baked source through SCUNet — and land the
    /// master as a NEW ◈ Denoised card (`RetouchKind::NewDenoised`) that
    /// carries this card's develop. The card you started from, the ▣
    /// negative included, keeps its pixels; the ◈ card is deleted, not
    /// undone. The ≤2048 px working-copy tier retired with the in-place
    /// landing: a master baked from it capped every later export at 2048 px.
    pub(crate) fn start_ai_denoise(&mut self) {
        // Denoise the ACTIVE variant's pixels (a Generated variant → its
        // origin PNG), same source rule as heal/clone.
        let Some(path) = self.active_source_path() else { return };
        // R27 gate (`refuse_pixel_work_on_a_turned_photo`): the ◈ master
        // would land in the EXIF frame, and a baked card cannot be turned.
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang; // pre-spawn UI statuses only; results land as FACTS (L12#4)
        let Some(out) = unique_out(&path, autoshade::store::DENOISE_MASTER_TAG) else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        self.busy = true;
        self.status = tr(lang, "AI denoise (full frame)… (GPU sidecar, can take minutes; first run downloads the model)").into();
        // Which model the source takes — a FACT for the landing line (L12#4),
        // decided by the same rule the library applies (`decode::is_raw`).
        let on_mosaic = autoshade::decode::is_raw(&path);
        // This fold's OWN dial (the Export fold's 「on export」 has its own):
        // captured at the click, like every other input the worker reads.
        let strength = self.selected_denoise_strength(false);
        let edge = self.canvas_edge(); // show at the CANVAS's res (canvas_edge)
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        // The master is baked over the canvas's own base (v1.17.0): its
        // recipe's camera profile and Look table, which the card's preview
        // develop cannot add afterwards.
        let part = autoshade::render::BasePart::of(&self.recipe);
        // Sidecar compute: Cancel discards the late result by epoch, and the
        // sidecar child is killed at its next poll (`model_scope`).
        let (epoch, flag) = self.arm_cancel();
        let (scope, cfg) = (self.model_scope(Some(&flag)), self.worker_config());
        self.spawn_worker(
            move || {
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path))); // full-frame commit budget (budget.rs)
                let res = scope.run(|| -> RetouchDone {
                    let cfg = cfg();
                    let opts =
                        autoshade::denoise::DenoiseOpts::from_config(&cfg, None, strength);
                    autoshade::denoise::denoise_active(&opts, &path, &part, &out)?;
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    // NewDenoised: a new ◈ card hangs off the master.
                    Ok((img, RetouchNote::Denoised { out: out.clone(), on_mosaic }, out, RetouchKind::NewDenoised))
                });
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Stack this card's frame with others (v1.5.0 Track S).
    ///
    /// The ACTIVE card's source is frame 0 — the reference, whose framing and
    /// whose exposure the merge keeps (`stack::merge::merge`) — and `extra`
    /// are the frames the user picked beside it. The merged master lands as a
    /// NEW ▦ card carrying this card's develop, on exactly the ◈ denoise
    /// card's terms: the frame you started from keeps its own pixels.
    ///
    /// Full resolution, always, for the denoise landing's reason: a master
    /// baked from a working copy caps every later export at that size.
    pub(crate) fn start_stack(&mut self, extra: Vec<PathBuf>) {
        let Some(path) = self.active_source_path() else { return };
        // R27 gate (`refuse_pixel_work_on_a_turned_photo`): the ▦ master
        // would land in the EXIF frame, and a baked card cannot be turned.
        if self.busy || extra.is_empty() || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang; // pre-spawn UI statuses only; results land as FACTS (L12#4)
        let Some(out) = unique_out(&path, autoshade::store::STACK_MASTER_TAG) else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        // This fold's OWN dials, captured at the click like every other input
        // a worker reads.
        let (kind, tripod) = (self.stack_kind, self.stack_tripod);
        let mut inputs = vec![path.clone()];
        inputs.extend(extra);
        let frames = inputs.len();
        self.busy = true;
        self.status = trf(
            lang,
            "Stacking {n} frames… (local pixel compute, minutes at full resolution)",
            &[("n", &frames.to_string())],
        );
        let edge = self.canvas_edge(); // show at the CANVAS's res (canvas_edge)
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        // The master is baked over the canvas's own base (v1.17.0): its
        // recipe's camera profile and Look table, which the card's preview
        // develop cannot add afterwards.
        let part = autoshade::render::BasePart::of(&self.recipe);
        let (epoch, _flag) = self.arm_cancel(); // local compute: Cancel = abandon (epoch discard)
        let scope = self.model_scope(None);
        self.spawn_worker(
            move || {
                // Every frame is held decoded at once, so the commit is the
                // one-frame estimate times the number of them.
                let each = crate::budget::estimate_mb(Some(&path));
                let _mem = crate::budget::heavy_permit(each.saturating_mul(frames as u64));
                let res = scope.run(|| -> RetouchDone {
                    let opts = autoshade::stack::merge::MergeOptions {
                        kind,
                        // A tripod's frames are registered already, and on
                        // frames that really are registered the aligner has
                        // nothing to find and costs a little (`MergeOptions`).
                        align: (!tripod).then_some(autoshade::stack::align::AlignParams::DEFAULT),
                    };
                    let done = autoshade::stack::stack_files(&inputs, &part, &opts, None, &out)?;
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    let m = &done.merged;
                    Ok((
                        img,
                        RetouchNote::Stacked {
                            out: out.clone(),
                            kind,
                            frames,
                            // The WORST frame's travel: one badly-registered
                            // frame is what makes a stack worth looking at
                            // before trusting it, and an average would hide it.
                            travel: m.travel.iter().copied().fold(0.0f32, f32::max),
                            uncovered: m.uncovered,
                            headroom_ev: m.headroom_ev,
                        },
                        out,
                        RetouchKind::NewStacked,
                    ))
                });
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Run the clone stamp on a worker: painted target mask + the Alt+picked
    /// source point → `retouch::clone_stamp` (deterministic, no AI) → ./out
    /// pixel master shown in the After pane, exactly like heal.
    pub(crate) fn start_clone(&mut self) {
        // Clone within the ACTIVE variant's pixels (Generated → its origin PNG).
        let Some(path) = self.active_source_path() else { return };
        // The R27 gate heal and fill take (`refuse_pixel_work_on_a_turned_photo`):
        // `retouch::clone_stamp` re-develops the photo through `render::source_pixels`
        // (the un-turned frame) while the mask comes from the turned canvas, so
        // a clone on a turned photo landed transposed — and baked in place.
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        let lang = self.lang; // pre-spawn UI statuses only; results land as FACTS (L12#4)
        let Some(src_pt) = self.clone_src else {
            self.status = tr(lang, "Alt+click to set the clone source first").into();
            return;
        };
        let Some(mask_png) = self.export_area_png(BrushOwner::Stamp) else {
            self.status = tr(lang, "Brush the area to clone over first").into();
            return;
        };
        let Some(out) = unique_out(&path, "clone") else {
            self.status = tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into();
            return;
        };
        self.busy = true;
        self.status = tr(lang, "Cloning… (local pixel compute)").into();
        let full_res = self.clone_fullres;
        let edge = self.canvas_edge(); // bake at the CANVAS's res (canvas_edge)
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        // The master is baked over the canvas's own base (v1.17.0): its
        // recipe's camera profile and Look table, which the card's preview
        // develop cannot add afterwards.
        let part = autoshade::render::BasePart::of(&self.recipe);
        let (epoch, _flag) = self.arm_cancel(); // local compute: Cancel = abandon (epoch discard)
        self.spawn_worker(
            move || {
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path))); // full-frame commit budget (budget.rs)
                let res = (|| -> RetouchDone {
                    let mask_tmp = gui_tmp_png("clone");
                    std::fs::write(&mask_tmp, &mask_png)?;
                    let rep = autoshade::retouch::clone_stamp(&path, &part, &mask_tmp, src_pt, full_res, &out);
                    let _ = std::fs::remove_file(&mask_tmp);
                    let rep = rep?;
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    // InPlace: a pixel transplant of the current rendition — bake it
                    // into the active variant's base + repoint origin at the artifact.
                    Ok((
                        img,
                        RetouchNote::Cloned { n: rep.spots, out: out.clone() },
                        out,
                        RetouchKind::InPlace,
                    ))
                })();
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Full-frame generative re-render via gpt-image — the OPTIONAL "let GPT
    /// directly make the picture" path. Uses the Direction text as the look
    /// prompt. Unlike Analyze (a faithful parametric recipe), this REGENERATES
    /// pixels — a creative restyle (up to ~8 MP on flexible-size models, ~1.5K
    /// on older ones). The result enters the strip as a new「AI 生成」variant
    /// (`origin = Some(out)`); its saved path is the reverse-fit ("反推配方")
    /// target that turns the look back into sliders + XMP at full resolution.
    pub(crate) fn start_reimagine(&mut self) {
        // Always reimagine the NEGATIVE, never a generated variant's pixels —
        // regenerating a rendition is the double-cook path the variant model
        // exists to avoid. The negative is the ▣ card's pixel source: the
        // loaded file, or the in-place master it hangs off after a denoise /
        // heal (2026-09-13 — the model used to be sent the un-retouched file
        // while every card beside it showed the retouched one). Names still
        // key on the photo: each call gets a UNIQUE ./out PNG so two
        // Generated variants never alias the same origin (which would
        // cross-wire their export / reverse-fit).
        let Some(path) = self.src_path.clone() else { return };
        let Some(negative) = self.negative_path() else { return };
        // R27 gate (`refuse_pixel_work_on_a_turned_photo`): the ✨ card's
        // raster would land in the EXIF frame, and a baked card cannot be turned.
        if self.busy || self.refuse_pixel_work_on_a_turned_photo() {
            return;
        }
        // First FREE ./out name (shared `unique_out` probe) so
        // delete-then-reimagine can't reuse a number whose PNG a surviving
        // variant still points at. Refuse past the cap rather than alias:
        // reusing an existing origin would cross-wire two variants'
        // export / reverse-fit.
        let Some(out) = unique_out(&path, "reimagine") else {
            self.status = tr(self.lang, "over 999 generated variants for this photo — clean up the masters folder first").into();
            return;
        };
        let prompt = {
            // The Reimagine section's OWN prompt field (no longer the shared
            // Direction — each prompt entry pairs with its own trigger).
            let g = self.reimagine_prompt.trim();
            if g.is_empty() {
                "Develop this photo into a finished, natural-looking edit: balanced exposure and \
                 contrast, pleasing realistic colour; keep the scene true to the original."
                    .to_string()
            } else {
                g.to_string()
            }
        };
        self.busy = true;
        let lang = self.lang;
        self.status =
            tr(lang, "AI generating… (gpt-image; high quality can run minutes — progress in the status bar; ✕ Cancel to stop; hi-res input needs a full-frame develop first)").into();
        // The PREFERENCE here, not `canvas_edge`: this is the one bake that
        // renders from src_path (never the canvas — see above) and lands as a
        // NEW variant, so nothing is composited under it and there is no
        // raster to match. Following a stale canvas — a background 1280 bake
        // clicked while the preference sat at 4096 — pinned the new variant
        // below the resolution the user asked for, behind a refusal whose own
        // remedy (save) Ctrl+S REFUSES for a generated variant.
        let edge = self.preview_edge.clamp(640, 8192);
        let retry = self.reimagine_retry; // paid opt-in, captured at click time
        let out_claim = out.clone(); // release the claim on failure (worker tail)
        let out_panic = out.clone(); // …and on a worker panic (see the error closure)
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let ptx = self.tx.clone();
        self.spawn_worker(
            move || {
                // Progress heartbeats → status bar; the cancel flag stops the
                // stream between events. Installed on THIS worker thread only.
                autoshade::generative::set_worker_hooks(Some(autoshade::generative::WorkerHooks {
                    progress: Box::new(move |m| {
                        let _ = ptx.send(Msg::Progress(epoch, m));
                    }),
                    cancel: flag,
                }));
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&negative))); // full-frame commit budget (budget.rs)
                let res = scope.run(|| -> RetouchDone {
                    let cfg = autoshade::config::Config::load();
                    // fidelity "high": the library composes the faithfulness
                    // scaffold onto the prompt and measures D afterwards.
                    let report = autoshade::generative::reimagine(
                        &cfg, &negative, &prompt, "high", &cfg.openai_image_quality, retry, &out,
                    )?;
                    // baked-by-construction: the pixel master this job just wrote.
                    let img = autoshade::render::thumbnail(&autoshade::decode::load_image(&out)?, edge, edge);
                    // NewGenerated: a whole-frame rendition → a new Generated variant.
                    Ok((
                        img,
                        RetouchNote::Reimagined {
                            out: out.clone(),
                            divergence: report.divergence.d,
                            discarded: report.first_divergence,
                        },
                        out,
                        RetouchKind::NewGenerated,
                    ))
                });
                if res.is_err() {
                    release_empty_claim(&out_claim);
                }
                Msg::Retouched(epoch, Box::new(res))
            },
            move |e| {
                // The worker PANICKED (caught by spawn_worker), so the tail
                // above never ran — release here too.
                release_empty_claim(&out_panic);
                Msg::Retouched(epoch, Box::new(Err(e)))
            },
        );
    }

    /// Extract a reusable STYLE PROMPT from the before/after pair via the vision
    /// model. The result lands in the Direction box (ready to reimagine OTHER
    /// photos with the same look) and is saved to ./out/<stem>.style.txt.
    pub(crate) fn start_style_prompt(&mut self) {
        let (Some(base), Some(tgt)) = (self.source_preview.clone(), self.fit_target())
        else {
            return;
        };
        if self.busy {
            return;
        }
        let src_path = self.src_path.clone();
        let ai_masks = self.ai_mask_runner();
        // No lang capture: the worker returns FACTS; the landing localises
        // them with the language live at landing time (L12#4).
        self.busy = true;
        self.status = tr(self.lang, "Extracting style prompt… (vision, ~5-20s)").into();
        self.spawn_worker(
            move || {
                let res = (|| -> anyhow::Result<(String, StyleNote)> {
                    let cfg = autoshade::config::Config::load();
                    let jpg = |img: &image::DynamicImage| -> anyhow::Result<Vec<u8>> {
                        let mut buf = Vec::new();
                        image::DynamicImage::ImageRgb8(autoshade::render::thumbnail(img, 768, 768).to_rgb8())
                            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg)?;
                        Ok(buf)
                    };
                    // The fit's own target reader (`FitTarget::pixels`).
                    let target = tgt.pixels(ai_masks)?;
                    let prompt = autoshade::advisor::describe_style(&cfg, &jpg(&base)?, &jpg(&target)?)?;
                    // The side-file is a convenience copy — its write failing
                    // must not discard the vision result the user paid for.
                    // The note tells the truth either way (the old fixed
                    // message claimed the file was saved unconditionally).
                    let note = match &src_path {
                        Some(p) => {
                            let out = autoshade::pipeline::default_out(p, "style", "txt");
                            // Same protocol as every deliverable (W33): the
                            // library guard, then stage + rename — a direct
                            // fs::write truncated the previous prompt in
                            // place and followed a leaf symlink.
                            match autoshade::pipeline::guard_readonly(&out, p)
                                .and_then(|()| autoshade::pipeline::ensure_parent(&out))
                                .and_then(|()| {
                                    autoshade::render::stage_and_publish(&out, |staged| {
                                        Ok(std::fs::write(staged, &prompt)?)
                                    })
                                })
                            {
                                Ok(()) => StyleNote::SavedCopy,
                                Err(e) => StyleNote::SaveFailed(e.to_string()),
                            }
                        }
                        None => StyleNote::NotSaved,
                    };
                    Ok((prompt, note))
                })();
                Msg::Styled(Box::new(res))
            },
            |e| Msg::Styled(Box::new(Err(e))),
        );
    }

    /// The brush-radius slider, rendered wherever a brush is actually IN USE
    /// (#9). There is exactly ONE radius in the app — `self.brush`, also
    /// driven by the `[` / `]` keys (see the shortcut in app.rs) — and until
    /// R22 its only slider lived in the Retouch panel, beside Fill / Heal /
    /// Stamp. The mask brush, which starts from Develop → Local Masks and
    /// paints in its own session, had no size control at its own site at all:
    /// the widget stayed with its historical host instead of following the
    /// tool. Both renders bind this same field on purpose (two live sliders
    /// over one value is house precedent — global and per-mask Exposure), so
    /// the tooltip discloses the sharing rather than pretending there are two
    /// brushes.
    /// The brush's footprint where it will land (2026-10-13, user: 「点了之后
    /// 不知道大小」): a ring of the brush's radius under the pointer — dark
    /// outside, light inside, so it reads on sky and on shadow alike — with
    /// a centre dot, in place of the OS cursor. For a second after the size
    /// changes ([ / ] or the slider) the ring also shows with the size beside
    /// it, at the canvas centre when the pointer is off the canvas. Erasing
    /// marks the centre with a minus.
    pub(crate) fn draw_brush_cursor(&self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        let now = ui.input(|i| i.time);
        let resized = self.brush_resized_at.is_some_and(|t| now - t < BRUSH_SIZE_FLASH_S);
        let Some(c) = resp.hover_pos().or_else(|| resized.then(|| rect.center())) else { return };
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
        let p = ui.painter_at(rect);
        let r = self.brush;
        p.circle_stroke(c, r, egui::Stroke::new(3.0, egui::Color32::from_black_alpha(150)));
        p.circle_stroke(c, r, egui::Stroke::new(1.25, egui::Color32::from_white_alpha(235)));
        // Lightroom's second ring: where the feather starts to fade.
        let inner = r * (1.0 - self.brush_feather);
        if self.brush_feather > 0.005 && inner > 2.0 {
            p.circle_stroke(c, inner, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(140)));
        }
        if self.mask_brush.is_some_and(|(_, erase)| erase) {
            let s = (r * 0.35).clamp(3.0, 8.0);
            p.line_segment([c - egui::vec2(s, 0.0), c + egui::vec2(s, 0.0)], egui::Stroke::new(1.5, egui::Color32::WHITE));
        } else {
            p.circle_filled(c, 1.5, egui::Color32::WHITE);
        }
        if resized {
            let label = format!("{} {:.0}", tr(self.lang, "Brush size"), r);
            let at = c + egui::vec2(0.0, r + 8.0);
            let font = egui::TextStyle::Small.resolve(ui.style());
            p.text(at + egui::vec2(1.0, 1.0), egui::Align2::CENTER_TOP, &label, font.clone(), egui::Color32::from_black_alpha(200));
            p.text(at, egui::Align2::CENTER_TOP, &label, font, egui::Color32::WHITE);
            // Keep frames coming until the flash has run out.
            ui.ctx().request_repaint();
        }
    }

    /// The tip every brush paints with: the Feather and Flow dials beside
    /// Brush size (both shared by every brush, as the radius is).
    pub(crate) fn brush_tip(&self) -> BrushTip {
        BrushTip { feather: self.brush_feather, flow: self.brush_flow }
    }

    /// Set the one brush radius, clamped to its range, and flash the ring.
    pub(crate) fn set_brush(&mut self, radius: f32, now: f64) {
        self.brush = radius.clamp(BRUSH_R_MIN, BRUSH_R_MAX);
        self.brush_resized_at = Some(now);
    }

    pub(crate) fn brush_size_slider(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        // The band the slider occupies, read off the layout cursor before and
        // after — a wrapper (scope/horizontal) would be one more thing that
        // can move the geometry the width tests pin. Test seam only.
        #[cfg(test)]
        let before = ui.cursor();
        // The radius is live tool state, never a recipe field: no dirty flag,
        // no redevelop — a change only flashes the ring on the canvas.
        let mut radius = self.brush;
        if Self::slider_hinted(
            ui,
            lang,
            tr(lang, "Brush size"),
            &mut radius,
            BRUSH_R_MIN,
            BRUSH_R_MAX,
            30.0,
            tr(lang, "One radius for every brush: the mask brush and the Fill / Heal / Stamp brush are the same size ([ / ] move it too)"),
        ) {
            let now = ui.input(|i| i.time);
            self.set_brush(radius, now);
        }
        // Feather and Flow (2026-10-13): Lightroom's two brush dials, shared
        // by every brush like the radius. Feather fades the disc's outer part
        // (the inner ring on the canvas marks where the fade starts); Flow is
        // how much one pass lays down, so a low flow builds up stroke by
        // stroke. The defaults are the hard full-strength brush of before.
        Self::slider_pct_hinted(
            ui,
            lang,
            tr(lang, "Feather"),
            &mut self.brush_feather,
            1.0,
            0.0,
            tr(lang, "How soft the brush edge is: 0 = a hard edge, 100 = fading from the centre. The inner ring on the image marks where the fade starts."),
        );
        Self::slider_pct_hinted(
            ui,
            lang,
            tr(lang, "Flow"),
            &mut self.brush_flow,
            1.0,
            1.0,
            tr(lang, "How much one pass lays down: 100 = full strength at once; lower builds up gradually as you paint over the same place."),
        );
        #[cfg(test)]
        {
            // x from the Ui's USED region (cursor().max.x can be infinite in an
            // unbounded layout), y from the cursor the slider just advanced.
            let used = ui.min_rect();
            self.brush_slider_rect = Some(egui::Rect::from_min_max(
                egui::pos2(used.left(), before.top()),
                egui::pos2(used.right(), ui.cursor().top()),
            ));
        }
    }

    /// ONE tool's brush controls, drawn inside that tool's fold (user
    /// decision 2026-09-27: the brush a fold's verb reads sits in that fold,
    /// and each fold has a painted area of its own — `BrushOwner`). The arm
    /// toggle and the clear verb share a two-cell row; the radius slider
    /// follows while this tool's brush is armed. The Clone Stamp arms through
    /// its own 「⎘ Enter stamp」 toggle and lays its row itself.
    pub(crate) fn brush_row(&mut self, ui: &mut egui::Ui, owner: BrushOwner) {
        let lang = self.lang;
        let armed = self.brush_armed(owner);
        ui.horizontal(|ui| {
            let cell = columns(ui, 2);
            if toggle_in(ui, cell, armed, tr(lang, "🖌 Paint area"))
                .on_hover_text(tr(lang, "Brush over the area this tool works on (box-select pauses while the brush is armed); click again or press Esc to put the brush away. Each tool keeps its own painted area."))
                .clicked()
            {
                if armed {
                    self.disarm_brush();
                } else {
                    self.arm_brush(owner);
                }
            }
            if action_in(ui, cell, true, tr(lang, "Clear area"))
                .on_hover_text(tr(lang, "Wipe this tool's painted area (the other tools' areas stay)"))
                .clicked()
            {
                self.clear_area(owner);
            }
        });
        if armed {
            self.brush_size_slider(ui);
        }
    }

    /// The card's fill layers (2026-10-01): one row each — 👁 shows or hides
    /// it (a hidden layer is kept and saved), its name, ✕ removes it from the
    /// card — and its opacity under it. Every change is a recipe edit like a
    /// slider's, so Ctrl+Z covers it; the file in `./out` is never deleted,
    /// so an undone removal has its pixels to come back to.
    fn layer_rows(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        if self.recipe.pixel_layers.is_empty() {
            return;
        }
        sub_caption(ui, tr(lang, "Fill layers on this card"));
        let mut remove = None;
        let mut changed = false;
        for i in 0..self.recipe.pixel_layers.len() {
            ui.horizontal(|ui| {
                let layer = &mut self.recipe.pixel_layers[i];
                if glyph_toggle(ui, layer.enabled, "👁")
                    .on_hover_text(tr(lang, "Show or hide this fill layer — a hidden one is kept and saved with the card"))
                    .clicked()
                {
                    layer.enabled = !layer.enabled;
                    changed = true;
                }
                ui.label(trf(lang, "Fill layer {n}", &[("n", &(i + 1).to_string())]))
                    .on_hover_text(layer.path.as_str());
                if glyph(ui, true, "✕")
                    .on_hover_text(tr(lang, "Remove this fill layer from the card (Ctrl+Z brings it back)"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            changed |= Self::slider_pct_hinted(
                ui,
                lang,
                tr(lang, "Fill opacity"),
                &mut self.recipe.pixel_layers[i].opacity,
                1.0,
                1.0,
                tr(lang, "How strongly this fill layer covers the develop under it; 100% is the fill as it was made."),
            );
        }
        if let Some(i) = remove {
            self.recipe.pixel_layers.remove(i);
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
    }

    pub(crate) fn retouch_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang; // Copy — never borrows self, safe inside egui closures.
        ui.add_space(SPACE_LG);
        panel_heading(ui, tr(lang, "Retouch"), false, |_| {});

        // Whole-image Reimagine + reverse-fit MOVED to the AI panel (R22 #4,
        // panels/ai.rs): they are AI develop verbs, and living here put them
        // between the brush tools — a generative re-render of the whole frame
        // sitting in the middle of dust-spot healing. Everything below is
        // PIXEL work on the current rendition.
        //
        // v1.5.0 F9 — what arrived WITH the photograph, above every tool the
        // photographer might reach for, because it is not a tool at all: it is
        // a statement about what is already on this canvas. Its own group, per
        // the user's 2026-09-12 directive that a control belongs to its own
        // section rather than borrowing a neighbour's.
        //
        // Silent on the photographs that carry none, which is 150 of the
        // reference library's 175.
        if !self.recipe.retouch.is_empty() {
            let total = self.recipe.retouch.len();
            let synth =
                self.recipe.retouch.iter().filter(|a| a.origin.is_synthesised()).count();
            sub_caption(ui, tr(lang, "Imported removal"));
            // Both sentences are `steady_note`s, as every note of the column
            // is (2026-11-19): as plain labels they wrapped at the real
            // width, so a drag of the panel's edge changed their line count
            // and moved everything under them.
            steady_note(
                ui,
                trf(
                    lang,
                    "Lightroom removed {n} area(s) here; re-solved from this photo's own pixels.",
                    &[("n", &total.to_string())],
                ),
            );
            if synth > 0 {
                // The sentence that keeps the panel honest: for these areas
                // the picture on screen is THIS app's repair, and Adobe's own
                // result is not in the sidecar to be shown.
                steady_note(
                    ui,
                    trf(
                        lang,
                        "{n} of them were synthesised by Adobe — those pixels are not in the sidecar, so what you see is this app's repair.",
                        &[("n", &synth.to_string())],
                    ),
                );
                ui.add_enabled_ui(!self.busy, |ui| {
                    if action_row(ui, true, tr(lang, "✨ Regenerate those areas"))
                        .on_hover_text(tr(lang, "Paint the synthesised areas into Generative Fill's painted area and run the generative model over exactly them — an empty prompt removes, and the result lands as a fill layer over this card (gpt-image API call — costs per image)"))
                        .clicked()
                    {
                        // Paint first, and only spawn if something landed —
                        // `start_fill` over a blank mask would refuse with a
                        // status line that reads like the button is broken.
                        if self.paint_imported_removals() > 0 {
                            self.start_fill();
                        }
                    }
                });
            }
        }

        // Every brush lives in the fold whose verb reads it, with a painted
        // area of its own (user decision 2026-09-27; `brush_row`, `BrushOwner`)
        // — the one 「Brush (shared)」 group that hung bare above these three
        // folds, and that the AI panel's Adjust fold read without a control of
        // its own, is gone.
        ui.add_space(SPACE_XS);
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Generative Fill"))
            .id_salt("sec_fill")
            .default_open(false)
            // Test-only force-open: this fold hides a width-pinned prompt row
            // (see util::fold_open_in_tests).
            .open(fold_open_in_tests())
            , |ui| {
                // #14a: was `desired_width(f32::INFINITY)`.
                let _field = prompt_field(
                    ui,
                    &mut self.fill_prompt,
                    tr(lang, "what to change — e.g. remove the wires on the left, make the sky bluer; or paint an area (empty then removes it)"),
                );
                #[cfg(test)]
                {
                    self.prompt_rects.push(_field.rect);
                }
                self.brush_row(ui, BrushOwner::Fill);
                // Quality and the full-res switch share a row; the verb fills
                // the row under them (2026-09-27: a row's one verb takes the
                // whole row). The dropdown is one cell of the two-column grid
                // and the switch stands in the other half (2026-11-17): as a
                // wrapped row of two own-width items it could change its
                // number of lines with the panel's width, and the bare
                // 「high ▾」 named no setting — it now reads 「Quality · …」,
                // the Normal panel's spelling of the same dropdown.
                ui.horizontal(|ui| {
                    let cell = columns(ui, 2);
                    egui::ComboBox::from_id_salt("fill_quality")
                        .selected_text(format!("{} · {}", tr(lang, "Quality"), tr(lang, ["high", "medium", "low"][self.fill_quality.min(2)])))
                        .width(cell.x)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.fill_quality, 0, tr(lang, "high"));
                            ui.selectable_value(&mut self.fill_quality, 1, tr(lang, "medium"));
                            ui.selectable_value(&mut self.fill_quality, 2, tr(lang, "low"));
                        })
                        .response
                        .on_hover_text(tr(lang, "gpt-image render quality — higher looks better and costs more per image"));
                    let src_is_raw = self
                        .active_source_path()
                        .is_some_and(|p| autoshade::decode::is_raw(&p));
                    // Each 「Full-res」 names its verb (R22 #16): fill / heal /
                    // clone / denoise had four identically-labelled checkboxes
                    // across three panels, and this is the only one still gated
                    // RAW-only — a distinction its label could not carry while it
                    // was a twin of the other three.
                    check_if(ui, src_is_raw, &mut self.fill_fullres, tr(lang, "Full-res fill"))
                        .on_hover_text(tr(lang, "Composite onto the full-sensor develop (slow, RAW only)"));
                });
                // One verb, two ways in (2026-10-12): a painted area is
                // regenerated as before; with none, the words alone go to the
                // model and it chooses where (`start_fill`).
                let painted = self.area_painted(BrushOwner::Fill);
                let (verb, hint) = if painted {
                    (
                        tr(lang, "Remove / Fill"),
                        tr(lang, "Regenerate ONLY the painted area — from your prompt, or as a removal when the prompt is empty (gpt-image API call — costs per image); the model sees this card's picture without its manual layer and its lens blur, and the result is a fill layer over the base layer — the card's own pixels stay as they are"),
                    )
                } else {
                    (
                        tr(lang, "✨ AI edit"),
                        tr(lang, "Send this card's picture, without its manual layer and its lens blur, with your words and no painted area: the model decides where to change it, and only what it changed lands as a fill layer over the base layer (gpt-image API call — costs per image)"),
                    )
                };
                let ready = !self.busy && (painted || !self.fill_prompt.trim().is_empty());
                if primary_row(ui, ready, verb).on_hover_text(hint).clicked() {
                    self.start_fill();
                }
                explainer(ui, lang, tr(lang, "Write what to change and press ✨ AI edit — the model finds where. Or paint an area first: an empty prompt then removes it, words fill it. Either way the result is a fill layer over this card (its own pixels never change), levelled to the colours around it. Later slider changes on the manual layer reach it too; after a large change to the base layer, run it again. Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings)."));
                self.layer_rows(ui);
            });

        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Heal (pixel)"))
            .id_salt("sec_heal")
            .default_open(false)
            , |ui| {
                self.brush_row(ui, BrushOwner::Heal);
                // R38: the two heal verbs share one aligned row and the
                // full-res switch sits under them — three free-width controls
                // in a non-wrapping row overran the default panel width.
                ui.horizontal(|ui| {
                    let cell = columns(ui, 2);
                    ui.add_enabled_ui(!self.busy, |ui| {
                        // 🤖, the one AI prefix app-wide (#4): ✦ was this
                        // verb's private glyph. The tooltip carries the
                        // AI-panel cross-reference — this stays HERE, at
                        // the pixels it heals.
                        if action_in(ui, cell, true, tr(lang, "🤖 AI heal (auto)"))
                            .on_hover_text(ai_xref(lang, tr(lang, "The analysis model finds small dust spots / blemishes (an AI call), then each is healed from surrounding REAL pixels — never generated")))
                            .clicked()
                        {
                            self.start_heal(false, None);
                        }
                        if action_in(ui, cell, true, tr(lang, "Heal area"))
                            .on_hover_text(tr(lang, "Heal the brushed area from surrounding real pixels — local compute, no API"))
                            .clicked()
                        {
                            self.start_heal(true, None);
                        }
                    });
                });
                // Enabled for BAKED sources too (L09#4, user decision
                // 2026-08-11): heal honours the flag on both source
                // types since b4c6c30, but the RAW-only gate left a
                // 61 MP baked TIFF no way to opt out of the 2048px
                // downsample the unchecked path bakes into the master.
                check(ui, &mut self.heal_fullres, tr(lang, "Full-res heal"))
                    .on_hover_text(tr(lang, "Heal at full resolution (slow; without it the retouched image is saved at 2048px)"));
                explainer(ui, lang, tr(lang, "AI auto-detects dust / blemishes, or paint a mask and Heal it. Pixel retouch from surrounding pixels; saved to the delivery folder."));
            });

        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Clone Stamp"))
            .id_salt("sec_clone")
            .default_open(false)
            , |ui| {
                // The stamp's arm toggle IS its brush toggle (Alt+click samples
                // a source, plain drags paint the Stamp's own area), so the
                // clear verb sits beside it, the radius follows while armed,
                // and the stamp's one verb fills the row under them.
                let armed = self.brush_armed(BrushOwner::Stamp);
                ui.horizontal(|ui| {
                    let cell = columns(ui, 2);
                    let label = if armed { tr(lang, "✓ Done") } else { tr(lang, "⎘ Enter stamp") };
                    if action_in(ui, cell, true, label)
                        .on_hover_text(tr(lang, "Arm the stamp: Alt+click samples a source, the brush paints the target; your painted mask survives"))
                        .clicked()
                    {
                        if armed {
                            self.disarm_brush();
                        } else {
                            // Arming brings the Stamp's own area onto the
                            // canvas; what was painted for Fill / Heal stays
                            // theirs. Only 「Clear area」 wipes.
                            self.arm_brush(BrushOwner::Stamp);
                            self.status =
                                tr(lang, "Stamp: Alt+click to set the source → brush the target area → 「⎘ Clone painted area」").into();
                        }
                    }
                    if action_in(ui, cell, true, tr(lang, "Clear area"))
                        .on_hover_text(tr(lang, "Wipe this tool's painted area (the other tools' areas stay)"))
                        .clicked()
                    {
                        self.clear_area(BrushOwner::Stamp);
                    }
                });
                if armed {
                    self.brush_size_slider(ui);
                }
                if primary_row(ui, !self.busy && self.clone_mode, tr(lang, "⎘ Clone area"))
                    .on_hover_text(tr(lang, "Copy the sampled source over the brushed area verbatim (feathered edges, no tone matching) — local compute"))
                    .clicked()
                {
                    self.start_clone();
                }
                // Enabled for BAKED sources too — clone_stamp honours
                // the flag on both source types (retouch.rs), the same
                // rule as Heal beside it (L15-7).
                check(ui, &mut self.clone_fullres, tr(lang, "Full-res clone"))
                    .on_hover_text(tr(lang, "Clone at full resolution (slow; without it the retouched image is saved at 2048px)"));
                explainer(ui, lang, tr(lang, "Photoshop-style clone stamp: Alt+click to sample a source (cross marker), brush the area to \
                         cover, and pixels are carried over as-is from the source (feathered edges, no tone matching). \
                         Local compute, saves a pixel master in the delivery folder."));
            });
    }
}
