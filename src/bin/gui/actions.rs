//! App actions: open/variants/versions/history/quit flow.

use super::*;

use autoshade::advisor::{hint_action, FitAction};

/// The persisted develop state belonging to the card that is on the canvas.
///
/// `recipe.json` / `pixels.json` describe whichever card was active at the
/// last save; a different persisted card gets its baseline from the matching
/// `variants.json.others[]` entry. Keeping this pair behind one owner prevents
/// a card switch from being mistaken for an edit by one of the four unsaved
/// consumers.
pub(crate) struct ActiveBaseline<'a> {
    pub(crate) recipe: &'a EditRecipe,
    pub(crate) origin: Option<&'a std::path::Path>,
}

struct PersistedCard<'a> {
    position: usize,
    kind: VariantKind,
    id: Option<&'a str>,
    name: Option<&'a str>,
    recipe: &'a EditRecipe,
    origin: Option<&'a std::path::Path>,
}

impl AutoShadeApp {
    /// The Analysis fold's Strength dial as the typed axis the develop request
    /// reads (R23-3). Nothing else reads it.
    pub(crate) fn analysis_strength(&self) -> autoshade::recipe::GradeStrength {
        autoshade::recipe::GradeStrength::new(self.grade_strength)
    }

    /// The Reverse-fit fold's OWN strength step, as the fit's honesty budget
    /// (F1). Separate from [`Self::analysis_strength`] on purpose — user
    /// decision 2026-09-12: the two functions live in two folds, so each has
    /// its own control and neither reading reaches the other. Through v1.3.1
    /// both read one `panel_strength()`, and the fit's budget was a dial two
    /// folds above the fit's own row.
    pub(crate) fn fit_strength(&self) -> autoshade::recipe::GradeStrength {
        autoshade::recipe::GradeStrength::new(self.fit_level.settings().strength)
    }

    /// Restore persisted prefs (last folder, view mode, export options) and
    /// re-open the library the user was browsing. Window geometry itself is
    /// restored by eframe's own persistence layer.
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // The REAL event-loop context replaces default()'s headless one:
        // workers wake the loop through this clone (see `spawn_worker`).
        let mut app = Self { egui_ctx: cc.egui_ctx.clone(), ..Self::default() };
        if let Some(prefs) =
            cc.storage.and_then(|s| eframe::get_value::<Prefs>(s, eframe::APP_KEY))
        {
            app.restore_prefs(prefs);
        }
        // Existing CPU/GPU launchers choose the initial setting only.
        if let Some(value) = autoshade::config::live_env_os("AUTOSHADE_FIT_GPU") {
            app.fit_gpu = value == "1";
        }
        // The quit guard's two process-wide hooks (see `quit.rs`): the repaint
        // handle a vetoed quit wakes the UI with, and — on macOS — the
        // delegate method that does the vetoing. Both need a live event loop,
        // and this creation closure is the first moment there is one.
        crate::quit::set_ctx(&cc.egui_ctx);
        #[cfg(target_os = "macos")]
        if let Err(why) = crate::macos::install_quit_guard() {
            // Not fatal, and not silent: without that method ⌘Q behaves the
            // way it did before this batch, and the user is owed the fact.
            eprintln!(
                "warning: ⌘Q and Dock Quit will NOT ask about unsaved work — {why}. \
                 Close the window with its red button instead, which does ask."
            );
        }
        app
    }

    /// Restore the persisted settings through the same path at startup and
    /// in headless tests; no access to the user's actual prefs is needed.
    pub(crate) fn restore_prefs(&mut self, prefs: Prefs) {
        let app = self;
        app.guide = prefs.guide;
        app.style_strength = prefs.style_strength.clamp(0.0, 1.0);
        app.grade_strength = prefs.grade_strength.clamp(0.0, 1.0);
        // The step, or — from a file written before the stepped control —
        // the step its separate switches stand for (`Prefs::fit_level`).
        app.fit_level = prefs.fit_level();
        app.fit_gpu = prefs.fit_gpu;
        app.fit_plug_ins = prefs.fit_plug_ins;
        app.send_style_ref_image = prefs.send_style_ref_image;
        app.deep_think = prefs.deep_think;
        app.style_embed = prefs.style_embed;
        app.style_describe = prefs.style_describe;
        // Only a folder that still EXISTS is prefilled: a picker opened at
        // a deleted path lands wherever the OS decides (the same rule the
        // gallery restore above follows).
        app.style_src_dir = prefs.style_src_dir.clone().filter(|d| d.is_dir());
        app.style_raw_dir = prefs.style_raw_dir.clone().filter(|d| d.is_dir());
        app.direction_adherence = autoshade::recipe::DirectionAdherence::new(prefs.direction_adherence).get();
        app.exp_format = ExportFormat::from_pref(prefs.exp_format, prefs.save_jpeg);
        app.exp_dest = ExportDest::from_pref(prefs.exp_dest);
        app.last_export_dir = prefs.last_export_dir.clone();
        app.save_denoise = prefs.save_denoise;
        app.save_denoise_strength = prefs.save_denoise_strength.clamp(0.0, 1.0);
        app.denoise_strength = prefs.denoise_strength.clamp(0.0, 1.0);
        app.baked_denoise_strength = prefs.baked_denoise_strength.clamp(0.0, 1.0);
        app.baked_save_denoise_strength = prefs.baked_save_denoise_strength.clamp(0.0, 1.0);
        app.reimagine_retry = prefs.reimagine_retry;
        app.ask_fit_after_generate = prefs.ask_fit_after_generate;
        app.adjust_quality = prefs.adjust_quality.min(2);
        app.view_mode = prefs.view_mode;
        app.exp_long_edge = prefs.exp_long_edge;
        app.exp_sharpen = prefs.exp_sharpen.clamp(0.0, 100.0);
        app.exp_quality = prefs.exp_quality.clamp(1.0, 100.0);
        app.show_clipping = prefs.show_clipping;
        // Restore the UI language (an older save without this key decoded to
        // `Lang::En` via `#[serde(default)]`, so this is always valid).
        app.lang = prefs.lang;
        // Restore the theme and re-apply it — main() installed the Dark
        // default before prefs were readable (same shape as the greeting).
        app.theme = prefs.theme;
        app.accent = prefs.accent;
        // Only the highlighted card: the mode page still opens first.
        app.mode = prefs.mode;
        app.update.restore(prefs.update_check.clone());
        app.workshop.view.modules.on = prefs.workshop_modules;
        install_look(&app.egui_ctx, app.theme, app.accent);
        // The greeting was set by default() BEFORE the language was known —
        // re-issue it, or a Chinese install opens with one English line.
        app.status =
            tr(app.lang, "Open a photo, or open a folder to browse your library.").into();
        // Each arm advances one persisted dial law; current/future files
        // keep the choices made under their own law.
        for era in prefs.prefs_era..PREFS_ERA {
            match era {
                0 => {
                    // Era 1's historical RAW law. The final step below emits
                    // one note using the original saved values, not this hop.
                    app.denoise_strength = 1.0;
                    app.save_denoise_strength = 1.0;
                }
                1 => {
                    // The old file cannot tell which source used a shared
                    // dial. Preserve its choice for SCUNet, reset only RAW.
                    app.baked_denoise_strength = prefs.denoise_strength.clamp(0.0, 1.0);
                    app.baked_save_denoise_strength = prefs.save_denoise_strength.clamp(0.0, 1.0);
                    let default = autoshade::denoise::DEFAULT_STRENGTH_RAW;
                    if prefs.denoise_strength != default || prefs.save_denoise_strength != default {
                        app.startup_note = Some(trf(
                            app.lang,
                            "AI denoise strength for RAW files was reset to {new}% (was {a}% in Detail, {b}% in Export). The new default looks like Lightroom's Denoise at 50; higher removes more luminance grain, any positive strength keeps the colour clean, and 0% leaves the input untouched",
                            &[
                                ("new", &format!("{:.0}", default * 100.0)),
                                ("a", &format!("{:.0}", prefs.denoise_strength * 100.0)),
                                ("b", &format!("{:.0}", prefs.save_denoise_strength * 100.0)),
                            ],
                        ));
                    }
                    app.denoise_strength = default;
                    app.save_denoise_strength = default;
                }
                _ => unreachable!("missing preference migration for era {era}"),
            }
        }
        // Only known color spaces — an out-of-range pref falls back to sRGB.
        if prefs.exp_space <= 2 {
            app.exp_space = prefs.exp_space;
        }
        // Only the known steps — a corrupt pref must not produce a 1-px
        // or 100-MP working preview.
        if [1280, 2560, 4096].contains(&prefs.preview_edge) {
            app.preview_edge = prefs.preview_edge;
        }
        if let Some(dir) = prefs.gallery_dir.filter(|d| d.is_dir()) {
            app.open_folder(dir);
        }
        // A restored folder's asynchronous status must not erase the note
        // before the user sees it. Its completion uses the same status line.
        if !app.busy {
            app.show_startup_note();
        }
    }

    /// The active card's actual pixels choose the path, including generated
    /// masters under a RAW original. An unopened app displays the RAW dials.
    pub(crate) fn denoise_uses_raw(&self) -> bool {
        self.active_source_path().is_none_or(|p| autoshade::decode::is_raw(&p))
    }

    pub(crate) fn selected_denoise_strength(&self, on_export: bool) -> f32 {
        match (self.denoise_uses_raw(), on_export) {
            (true, false) => self.denoise_strength,
            (true, true) => self.save_denoise_strength,
            (false, false) => self.baked_denoise_strength,
            (false, true) => self.baked_save_denoise_strength,
        }
    }

    pub(crate) fn show_startup_note(&mut self) {
        if let Some(note) = self.startup_note.take() {
            self.status.push_str(" — ");
            self.status.push_str(&note);
        }
    }

    /// What quitting RIGHT NOW would cost, in the terms `quit.rs` publishes.
    ///
    /// Built from the same predicates as the close guard in `app.rs`, plus the
    /// one thing that guard reaches by MUTATING: a typed but uncommitted mask,
    /// card or version name. The guard may call `commit_pending_names` because
    /// it runs on the way out; a per-frame reading may not write, so it counts
    /// an uncommitted name as unsaved work directly. Leaving that out would be
    /// the U10 loss over again — an otherwise clean recipe whose pending
    /// rename dies with the process.
    ///
    /// The `||` chain is ordered by cost: `inactive_dirty_variants` walks the
    /// strip deep-comparing recipes, so it is asked last.
    pub(crate) fn quit_state(&self) -> crate::quit::QuitState {
        crate::quit::QuitState::from_app(self.busy, self.discard_requested, || {
            self.mask_name_buf.is_some()
                || self.version_name_buf.is_some()
                || self.variant_name_buf.is_some()
                || !self.nav_stash.is_empty()
                || self.quit_guard_open_dirty()
                || self.inactive_dirty_variants() > 0
        })
    }

    /// L12#3: disclose gallery names whose script no installed font can
    /// draw — once per script per session. Runs over the CURRENT gallery
    /// (folder-open granularity); pure classification, no file I/O.
    pub(crate) fn disclose_undrawable_names(&mut self) {
        self.disclose_undrawable_names_given(installed_scripts());
    }

    /// [`Self::disclose_undrawable_names`] against an explicit set of
    /// installed scripts. The session's set is process-wide (filled once by
    /// `install_fonts`), so a test that reads it sees whatever another test
    /// in the same process installed; tests pass their own.
    pub(crate) fn disclose_undrawable_names_given(&mut self, installed: &[&'static str]) {
        let stems: Vec<String> = self
            .gallery
            .iter()
            .map(|p| autoshade::pipeline::stem(p).to_string())
            .collect();
        for stem in &stems {
            for (script, sample) in undrawable_scripts(stem, installed) {
                if self.disclosed_scripts.insert(script) {
                    let t = trf(
                        self.lang,
                        "some file names use characters no installed font can draw ({sample}) — they show as boxes",
                        &[("sample", &sample.to_string())],
                    );
                    self.toast(ToastKind::Error, t.clone());
                    self.status = t;
                }
            }
        }
    }

    pub(crate) fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        let text = text.into();
        // An identical LIVE toast refreshes instead of duplicating: undoing
        // through a washed history region fires the same repair disclosure
        // once per healed step, and five copies evicted still-live ERROR
        // toasts from the ring. The refresh MOVES it to the back — it is
        // the newest content, and refreshing in place left it first in
        // line for eviction, the exact loss the dedup exists to prevent.
        if let Some(i) = self.toasts.iter().position(|t| t.text == text && t.kind == kind) {
            self.toasts.remove(i);
        }
        self.toasts.push(Toast { text, kind, born: Instant::now() });
        if self.toasts.len() > 5 {
            self.toasts.remove(0); // keep the stack readable
        }
    }

    /// A worker finished successfully: status line + a success toast, unbusy.
    pub(crate) fn done(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.status = text.clone();
        self.toast(ToastKind::Success, text);
        self.busy = false;
    }

    /// A worker failed: status line + a lingering error toast, unbusy. A single
    /// status line is too easy to miss for a failed export or API call.
    pub(crate) fn fail(&mut self, what: &str, e: impl std::fmt::Display) {
        // `{e:#}`, not `{e}`: anyhow's alternate Display prints the WHOLE
        // chain ("mask refine failed: open image X: The image format could not
        // be determined" instead of just the outermost line). Every `.context`
        // this app attaches — the file, the stage, the cause — was being
        // dropped exactly where the user needed it, in the toast.
        let text = format!("{what}: {e:#}");
        self.status = text.clone();
        self.toast(ToastKind::Error, text);
        self.busy = false;
    }

    /// Arm the cancellable-worker state for a retouch/generative task: a fresh
    /// cancel flag (this shows the status-bar ✕) and the epoch its result must
    /// present to be applied. Streaming generative workers also hand the flag
    /// to the lib so the download itself stops at the next event; the AI
    /// analysis and the sidecar workers run under it as the library's
    /// `Cancel` (`model_scope`); other local compute is abandon-only (its late
    /// result is discarded by epoch).
    pub(crate) fn arm_cancel(&mut self) -> (u64, Arc<std::sync::atomic::AtomicBool>) {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.gen_cancel = Some(flag.clone());
        (self.gen_epoch, flag)
    }

    /// The status-bar ✕: stop the running retouch/generative task. The UI
    /// unblocks NOW; the worker sees the flag at its next checkpoint and its
    /// late result arrives under a stale epoch — discarded, never applied.
    pub(crate) fn cancel_generative(&mut self) {
        if let Some(flag) = self.gen_cancel.take() {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
            self.gen_epoch = self.gen_epoch.wrapping_add(1);
            self.busy = false;
            // What stops, said as it is. A generative worker polls the flag
            // between stream events; an AI analysis runs under it as the
            // library's `Cancel` (`spawn_analyze`), so no further model call
            // of it starts and a running `claude` child is killed. Until the
            // Workshop (2026-11-28) the analysis took no flag at all and kept
            // running — and billing — after ✕, and this line said so. One
            // request already streaming over HTTP still runs to its end.
            self.status = tr(
                self.lang,
                "cancelled — the app is free again and the late result is discarded; no further AI call starts (one already on its way may still finish)",
            )
            .into();
            // A Workshop step was the running work: its turn ends here too.
            if self.workshop_run.step_running() {
                self.workshop_halt();
            }
        }
    }

    pub(crate) fn open_path(&mut self, path: PathBuf) {
        if self.busy {
            // Defence-in-depth: since the px combo refuses BEFORE arming, no
            // live caller reaches this guard with keep_recipe set — but a
            // stale request here once misclassified a genuine cross-photo
            // open as a same-path keep-flight, and any future caller that
            // arms-then-calls gets the same protection instead of relying on
            // its own busy check. Said so, instead of claiming a live
            // scenario.
            self.keep_recipe = false;
            // Refusal must be visible (the switch_variant rule: a silent
            // no-op reads as a dead UI) — the EMPTY-STATE picker button has
            // no busy gate, so this arm IS user-reachable (L11-4).
            let t = tr(self.lang, "busy — the photo opens when the current task finishes");
            self.toast(ToastKind::Error, t);
            return;
        }
        // Flush every typed-but-uncommitted name before the stash below
        // snapshots the strip — a thumbnail click / Ctrl+O / arrow-key nav
        // with a name box focused silently stashed the OLD name (U10). Each
        // buffer carries the photo it was seeded on, so the commits land on
        // the OUTGOING photo even though `src_path` moves below.
        self.commit_pending_names();
        // …and an edit the frame hook has not moved yet lands on its ✎ card
        // before the strip is snapshotted (the immutability rule's boundary
        // discipline — every persist entry point forks first).
        self.fork_edited_card();
        // …and the buffers themselves die with the photo (M15): carried
        // across, a same-index mask / same-number version / same-card rename
        // box on the NEXT photo skipped the reseed and greeted it pre-filled
        // with the previous photo's text.
        self.mask_name_buf = None;
        self.version_name_buf = None;
        self.variant_name_buf = None;
        // An armed strip ✕ dies with the photo too — the index it named
        // belongs to a strip that is about to be replaced (R24-4).
        self.variant_delete_confirm = None;
        // The mid-open window marker (see confirm_quit_layer): src_path is
        // re-pointed below while recipe/saved_recipe still describe the old
        // photo; cleared in BOTH Msg::Opened arms. `open_same_path` is the
        // FACT the repair gates key on — keep_recipe is only a request, and
        // a stale request must never classify a flight.
        self.open_in_flight = true;
        self.open_same_path = self.src_path.as_ref() == Some(&path);
        // Leaving a photo with unsaved edits: stash the canvas for this
        // session so navigation can never silently destroy work (arrow keys /
        // thumbnail clicks used to drop the whole develop). Ctrl+S still owns
        // disk; returning to the photo restores the stash over the sidecar.
        // "Unsaved" covers PIXELS too: a baked retouch whose master isn't the
        // one recorded in the store's pixels.json would otherwise vanish from
        // the canvas on the way back even though its raster is on disk.
        // SAME-path reopens stash too (no `old != path` gate): clicking the
        // current thumbnail / re-picking the current file takes the fresh
        // branch below, which resets per-photo state and restores stash-then-
        // disk — without the entry, a dirty canvas was silently replaced by
        // the disk state. The stash entry is consumed by that same restore,
        // so a same-path reopen becomes "reload, preserving unsaved work".
        if let Some(old) = self.src_path.clone() {
            let origin = self.active_variant().and_then(|v| v.origin.clone());
            // Background variants count too (H4): their unsaved work has no
            // sidecar to survive in, and the strip used to collapse to the
            // active canvas alone on navigation. THIS photo's strip only:
            // the cross-photo sum (inactive_dirty_variants) belongs to the
            // quit dialog, and using it here chain-stashed clean photos.
            if self.nav_stash_gate_dirty() {
                let others: Vec<StashedVariant> = self
                    .variants
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != self.active)
                    .map(|(_, v)| StashedVariant {
                        kind: v.kind,
                        // Hop 3 of 6 (R24-2): identity + name ride the stash
                        // out; the workers restore is hop 4 back.
                        id: v.id.clone(),
                        name: v.name.clone(),
                        recipe: v.recipe.clone(),
                        base: v.base.clone(),
                        origin: v.origin.clone(),
                    })
                    .collect();
                let active_pos = self.active.min(others.len());
                self.nav_stash.insert(
                    old,
                    StashEntry {
                        recipe: self.recipe.clone(),
                        base: self.active_variant().and_then(|v| v.base.clone()),
                        origin,
                        kind: self.active_variant().map_or(VariantKind::Original, |v| v.kind),
                        // The ACTIVE card's identity + name travel with the
                        // rest of its state (R24-2): a nav round-trip that
                        // re-minted the id would orphan every version taken
                        // from this card.
                        id: self
                            .active_variant()
                            .map_or_else(|| ORIGINAL_VARIANT_ID.to_string(), |v| v.id.clone()),
                        name: self.active_variant().and_then(|v| v.name.clone()),
                        others,
                        active_pos,
                        unread: self.open_unresolved,
                    },
                );
            }
        }
        let lang = self.lang;
        self.busy = true;
        // Every open that READS the saved develop starts resolved until its
        // landing says otherwise. A preview-size change reads no develop: what
        // nobody could read is still unread after it, whether the re-decode
        // lands or fails, and the next save still keeps it as a version.
        if !(self.keep_recipe && self.open_same_path) {
            self.open_unresolved = false;
        }
        self.src_path = Some(path.clone());
        // The version list describes the photo `src_path` NAMES, so it dies
        // with the old value of that field — not later, when the decode lands.
        // `refresh_versions` only runs from the completed `Msg::Opened`, and a
        // RAW decode is seconds; for that whole window the Versions panel
        // showed photo A's v1/v2/v3 with live buttons while every action
        // resolved `self.src_path`, which already pointed at photo B. Clicking
        // 🗑 on the stale list called `store::delete_version(B, n)` and
        // PERMANENTLY removed a snapshot of B — recipe and frozen mask
        // rasters, no backup, no undo — then refreshed the list from B so the
        // rows visibly changed and the status line confirmed a delete, hiding
        // what had happened. "＋ Save as version" was the mirror image: it
        // wrote A's canvas into B's develop as B's next version.
        self.versions.clear();
        // …and so does the armed "overwrite the .xmp beside the photo" confirm
        // (R22-8): it is a claim about THIS photo's neighbouring sidecar, and
        // carrying it across would let one click overwrite the NEXT photo's
        // Lightroom sidecar with no warning at all. Same reasoning as the
        // version list above.
        self.xmp_beside_confirm = false;
        self.status = trf(lang, "decoding {path} …", &[("path", &path.display().to_string())]);
        // Working-preview size is a user choice now (gap batch E): 1280 keeps
        // sliders fluid; 2560/4096 trade tick latency for real 1:1 detail when
        // checking focus / noise.
        let edge = self.preview_edge.clamp(640, 8192);
        // Decoded-base LRU: gallery culling flips between neighbours constantly,
        // and a hit skips the multi-second full demosaic entirely. Delivered
        // through the ordinary Msg::Opened channel so the handler stays the one
        // place that resets per-photo state.
        if let Some(hit) = self.cached_base(&path, edge) {
            let _ = self.tx.send(Msg::Opened(Box::new(Ok(hit))));
            return;
        }
        self.spawn_worker(
            move || {
                // Full-frame commit budget (budget.rs): the demosaic transient
                // pays the corpus peak whatever `edge` caps afterwards.
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path)));
                // Build a CLEAN preview base by developing the RAW sensor data
                // (downscaled), NOT the camera's already-baked 8-bit JPEG preview:
                // re-developing that double-processes it and amplifies its grain when
                // you push tone/clarity. Baked images (PNG/TIFF/JPEG) are their own
                // source. Demosaic is slow, so this runs off the UI thread.
                let res = (|| -> anyhow::Result<OpenedBase> {
                    // The LRU key, captured BEFORE any read (the curve-memo
                    // rule): filing the decode under completion-time state
                    // handed a mid-open replacement the previous content's
                    // pixels and knots under its own key, and a popup-driven
                    // px change mid-flight mislabelled the edge.
                    let src_ident = (edge, file_stamp(&path), pixel_identity(&path));
                    let (thumb, start, lens, as_shot) = if autoshade::decode::is_raw(&path) {
                        // Identity BEFORE the read: the primed answer below
                        // is filed under the content it was computed FROM —
                        // stat'ing after the multi-second develop filed a
                        // mid-open replacement's NEW identity with the OLD
                        // content's answer.
                        let ident = autoshade::pipeline::curve_ident(&path);
                        // The BASE part this photo's develop starts from
                        // (v1.17.0): its saved develop's camera profile and
                        // Look, else the fresh canvas's. Developed under it so
                        // the common open pays ONE develop; a canvas recipe
                        // that settles on another part is re-developed by the
                        // canvas itself (`ensure_source_part`).
                        let part = autoshade::pipeline::photo_base_part(&path);
                        // Developed AT the working edge (the cap runs before
                        // tone/geometry): opening a 61 MP RAW no longer keeps
                        // a full-resolution develop resident just to be
                        // thumbnailed — the knots estimate below is CDF
                        // statistics and reads the same at working res.
                        let full = autoshade::render::base_develop(&path, &part, Some(edge))?;
                        // In-camera lens profile (Sony 0x70xx): one cheap TIFF
                        // parse, stamped all-available-on (the user default).
                        let lens = autoshade::pipeline::fresh_lens_profile(&path);
                        // As-shot WB anchor: one metadata-only decode (no
                        // demosaic) — the Temp slider then speaks absolute
                        // Kelvin for this photo.
                        let as_shot = autoshade::render::as_shot_wb(&path);
                        // The fresh START: the camera-matched base look:
                        // CDF-match the neutral
                        // develop against the camera's own rendition, paired
                        // like with like by the one entry all three open
                        // paths share — the frame the rendition shows, and
                        // the profile's corner lift only when the rendition
                        // shows it (render::camera_base_look).
                        // A RAW with no embedded preview (or a decode hiccup)
                        // just opens without a base look — never a failure.
                        // The decision is the library's one
                        // (`pipeline::fresh_canvas_start_with`); the estimate
                        // below runs only when it is asked for.
                        let estimate = || -> Vec<[f32; 2]> {
                            // The estimate needs the NEUTRAL develop. `full` is
                            // it unless a saved develop names a profile; that
                            // case pays its own neutral develop, and only here.
                            let neutral = if part.is_neutral() {
                                None
                            } else {
                                match autoshade::render::render_to_image(
                                    &path,
                                    &EditRecipe::default(),
                                    None,
                                    Some(edge),
                                ) {
                                    Ok(n) => Some(n),
                                    Err(_) => return Vec::new(),
                                }
                            };
                            match autoshade::decode::embedded_preview(&path) {
                                Ok(Some(cam)) => {
                                    match autoshade::render::camera_base_look(neutral.as_ref().unwrap_or(&full), &lens, &cam) {
                                        // The ANSWER primes the repair memo: the
                                        // open already paid this develop, and
                                        // discarding the result made every later
                                        // repair site (Ctrl+Z, variant switch,
                                        // Ctrl+S) pay a second full decode on
                                        // the UI thread. Answers only — an
                                        // inability stays uncached so the next
                                        // reader retries.
                                        Some(k) => {
                                            autoshade::pipeline::prime_curve_memo(
                                                &path,
                                                ident,
                                                k.clone(),
                                            );
                                            k
                                        }
                                        // None = could not judge. For an OPEN
                                        // that is the same as no base look — the
                                        // repair path is where the distinction
                                        // decides whether a SAVED curve may be
                                        // replaced.
                                        None => Vec::new(),
                                    }
                                }
                                _ => Vec::new(),
                            }
                        };
                        let start = autoshade::pipeline::fresh_canvas_start_with(
                            &path,
                            &autoshade::diag::photo(&path),
                            estimate,
                        );
                        // render_to_image already developed AT the working edge
                        // — `full` IS the thumb. The unconditional
                        // `full.thumbnail(edge, edge)` here duplicated a
                        // ~45 MP frame at the 8192 edge just to copy it; the
                        // resize only runs in the defensive off-spec case.
                        let thumb = if full.width().max(full.height()) > edge {
                            autoshade::render::thumbnail(&full, edge, edge)
                        } else {
                            full
                        };
                        (thumb, (start, part), lens, as_shot)
                    } else {
                        (
                            // baked-by-construction: the !is_raw arm of the open (branch above).
                            autoshade::render::thumbnail(&autoshade::decode::load_image(&path)?, edge, edge),
                            Default::default(),
                            Default::default(),
                            None,
                        )
                    };
                    // The saved develop's baked pixel master (in-place heal /
                    // clone / fill / denoise), when the store records one and
                    // it still resolves — decoded HERE so the UI thread never
                    // loads a 61 MP PNG. A missing/unreadable master degrades
                    // to the plain source open, never a failure.
                    let mut baked_note = None;
                    let baked = autoshade::store::read_pixel_source(&path).and_then(
                        |(origin, generated)| {
                            // baked-by-construction: the store's baked pixel master (a PNG we wrote).
                            let img = match autoshade::decode::load_image(&origin) {
                                Ok(i) => i,
                                Err(e) => {
                                    // Disclosed at LANDING too, not only in a
                                    // log the windowed build cannot show
                                    // (L11-3). Typed detail; on_opened
                                    // localizes.
                                    eprintln!(
                                        "⚠ baked master {} failed to decode ({e}) — opening the un-retouched source",
                                        origin.display()
                                    );
                                    baked_note =
                                        Some(format!("{}: {e:#}", origin.display()));
                                    return None;
                                }
                            };
                            Some((Arc::new(autoshade::render::thumbnail(&img, edge, edge)), origin, generated))
                        },
                    );
                    // Arc once here so every downstream sharer (variants, the
                    // preview worker) is an O(1) refcount bump, not a deep copy.
                    Ok((Arc::new(thumb), start, lens, as_shot, baked, src_ident, baked_note))
                })();
                Msg::Opened(Box::new(res))
            },
            |e| Msg::Opened(Box::new(Err(e))),
        );
    }

    /// Decoded-base LRU lookup (most-recent entry kept last). Missing metadata
    /// (mtime `None`) matches itself, so the cache still works where mtime is
    /// unavailable — it just loses the staleness guard there.
    pub(crate) fn cached_base(&mut self, path: &std::path::Path, edge: u32) -> Option<OpenedBase> {
        let mtime = file_stamp(path);
        let pixels = pixel_identity(path);
        let pos = self.base_cache.iter().position(|((p, e, t, px), _)| {
            p == path && *e == edge && *t == mtime && *px == pixels
        })?;
        let entry = self.base_cache.remove(pos);
        let hit = entry.1.clone();
        self.base_cache.push(entry);
        Some(hit)
    }

    /// Remember a freshly decoded base. The KEY comes from the worker's
    /// pre-read capture (`opened.5`), never from a stat or `preview_edge`
    /// here: the decode takes seconds, an egui dropdown popup outlives
    /// add_enabled_ui(!busy) (so the px combo CAN change mid-flight), and
    /// filing the pixels under completion-time state handed a mid-open
    /// replacement the previous content's pixels AND knots under its own
    /// key — the curve memo's identity-before-read rule, applied to its
    /// missed twin.
    pub(crate) fn remember_base(&mut self, path: &std::path::Path, opened: &OpenedBase) {
        let (edge, mtime, pixels) = opened.5.clone();
        self.base_cache.retain(|((p, e, _, _), _)| !(p == path && *e == edge));
        self.base_cache.push(((path.to_path_buf(), edge, mtime, pixels), opened.clone()));
        if self.base_cache.len() > BASE_CACHE_CAP {
            self.base_cache.remove(0); // least-recent first
        }
    }

    /// Drop the open photo's decoded-base cache entries. Called whenever its
    /// BAKED pixel identity changes (a retouch lands, a save writes/clears
    /// pixels.json) — the source mtime doesn't move then, so the mtime guard
    /// alone would happily serve a hit with stale baked pixels.
    pub(crate) fn forget_open_base(&mut self) {
        if let Some(p) = self.src_path.clone() {
            self.base_cache.retain(|((q, _, _, _), _)| q != &p);
        }
    }

    /// Match a live card to a persisted card. Stable IDs are authoritative
    /// when both sides carry one; an id-less legacy side falls back to kind +
    /// strip position, mirroring [`Self::version_is_from`]'s ID-first rule.
    fn persisted_identity_matches(
        live: &Variant,
        live_position: usize,
        saved_kind: VariantKind,
        saved_position: usize,
        saved_id: Option<&str>,
    ) -> bool {
        if !live.id.is_empty()
            && let Some(id) = saved_id.filter(|id| !id.is_empty())
        {
            return live.id == id;
        }
        live.kind == saved_kind && live_position == saved_position
    }

    fn persisted_card_for(&self, live_position: usize) -> Option<PersistedCard<'_>> {
        let live = self.variants.get(live_position)?;
        let rec = match &self.saved_strip {
            Some(rec) => rec,
            None => {
                let trivial = self.variants.len() == 1
                    && live_position == 0
                    && crate::model::strip_is_trivial(
                        live.kind,
                        &live.id,
                        live.name.as_deref(),
                        0,
                    );
                return trivial.then_some(PersistedCard {
                    position: 0,
                    kind: VariantKind::Original,
                    id: Some(ORIGINAL_VARIANT_ID),
                    name: None,
                    recipe: &self.saved_recipe,
                    origin: self.pixels_on_disk.as_deref(),
                });
            }
        };

        if let Some(kind) = VariantKind::from_store_str(&rec.active_kind)
            && Self::persisted_identity_matches(
                live,
                live_position,
                kind,
                rec.active_pos,
                rec.active_id.as_deref(),
            )
        {
            return Some(PersistedCard {
                position: rec.active_pos,
                kind,
                id: rec.active_id.as_deref(),
                name: rec.active_name.as_deref(),
                recipe: &self.saved_recipe,
                origin: self.pixels_on_disk.as_deref(),
            });
        }

        rec.others.iter().enumerate().find_map(|(i, entry)| {
            let position = if i < rec.active_pos { i } else { i + 1 };
            let kind = VariantKind::from_store_str(&entry.kind)?;
            Self::persisted_identity_matches(
                live,
                live_position,
                kind,
                position,
                entry.id.as_deref(),
            )
            .then_some(PersistedCard {
                position,
                kind,
                id: entry.id.as_deref(),
                name: entry.name.as_deref(),
                recipe: &entry.recipe,
                origin: entry.origin.as_deref(),
            })
        })
    }

    /// The ONE owner for the persisted `(recipe, origin)` of the active card.
    /// A card created after the last save has no baseline and is therefore
    /// unsaved. With no strip record, only the trivial lone Original maps to
    /// `recipe.json` / `pixels.json`.
    pub(crate) fn active_baseline(&self) -> Option<ActiveBaseline<'_>> {
        let saved = self.persisted_card_for(self.active)?;
        Some(ActiveBaseline { recipe: saved.recipe, origin: saved.origin })
    }

    fn active_canvas_dirty(&self) -> bool {
        if self.src_path.is_none() || self.active_variant().is_none() {
            return false;
        }
        self.active_baseline().is_none_or(|saved| {
            dirty_vs(&self.recipe, saved.recipe)
                || !same_master_opt(
                    self.active_variant().and_then(|v| v.origin.as_deref()),
                    saved.origin,
                )
        })
    }

    /// Per-frame status-bar consumer of [`Self::active_baseline`].
    pub(crate) fn unsaved_marker_dirty(&self) -> bool {
        self.active_canvas_dirty()
    }

    /// Window-close consumer of [`Self::active_baseline`].
    pub(crate) fn quit_guard_open_dirty(&self) -> bool {
        self.active_canvas_dirty()
    }

    /// Navigation-stash consumer: active canvas plus this photo's strip work.
    pub(crate) fn nav_stash_gate_dirty(&self) -> bool {
        self.active_canvas_dirty() || self.open_dirty_variants() > 0
    }

    /// Quit-dialog `PendingSave` consumer: the same open-photo state as the
    /// navigation stash, without counting other photos' stash entries.
    pub(crate) fn pending_save_gate_dirty(&self) -> bool {
        self.active_canvas_dirty() || self.open_dirty_variants() > 0
    }

    /// How many persisted-card mismatches hold work that quitting would discard.
    ///
    /// Dirty means: a live card cannot be matched to the union of the saved
    /// active card (`recipe.json` / `pixels.json`) and `variants.json.others`,
    /// or a matched card differs in kind/name/develop, or a persisted card was
    /// deleted. IDs match first; id-less records fall back to kind + position.
    /// Which card is selected is navigation, not an edit. The OPEN photo's
    /// strip only — the per-photo half of
    /// [`Self::inactive_dirty_variants`]; the stash decision in `open_path`
    /// keys on THIS (summing other photos' stashed variants into the gate
    /// chain-stashed every clean photo the user merely visited).
    ///
    /// The pre-v0.22 rule compared each background variant against the
    /// ACTIVE canvas's `saved_recipe`/`pixels_on_disk`. Those describe a
    /// DIFFERENT variant, so any strip whose cards disagree in origin (every
    /// generate→fit flow) counted dirty forever, no save could clear it, and
    /// the quit dialog re-armed until 「Discard」.
    pub(crate) fn open_dirty_variants(&self) -> usize {
        if self.variants.is_empty() {
            return 0;
        }
        let Some(rec) = &self.saved_strip else {
            let active = self.active_variant();
            let trivial = self.variants.len() == 1
                && self.active == 0
                && active.is_some_and(|v| {
                    crate::model::strip_is_trivial(
                        v.kind,
                        &v.id,
                        v.name.as_deref(),
                        0,
                    )
                });
            let background = self.variants.len().saturating_sub(1);
            return if background > 0 {
                background
            } else if trivial {
                0
            } else {
                1
            };
        };

        let mut persisted = Vec::with_capacity(rec.others.len() + 1);
        if let Some(kind) = VariantKind::from_store_str(&rec.active_kind) {
            persisted.push(PersistedCard {
                position: rec.active_pos,
                kind,
                id: rec.active_id.as_deref(),
                name: rec.active_name.as_deref(),
                recipe: &self.saved_recipe,
                origin: self.pixels_on_disk.as_deref(),
            });
        }
        persisted.extend(rec.others.iter().enumerate().filter_map(|(i, entry)| {
            let kind = VariantKind::from_store_str(&entry.kind)?;
            Some(PersistedCard {
                position: if i < rec.active_pos { i } else { i + 1 },
                kind,
                id: entry.id.as_deref(),
                name: entry.name.as_deref(),
                recipe: &entry.recipe,
                origin: entry.origin.as_deref(),
            })
        }));

        let mut dirty = 0usize;
        for (position, live) in self.variants.iter().enumerate() {
            let Some(saved) = persisted.iter().find(|saved| {
                Self::persisted_identity_matches(
                    live,
                    position,
                    saved.kind,
                    saved.position,
                    saved.id,
                )
            }) else {
                dirty += 1;
                continue;
            };
            let develop_dirty = position != self.active
                && (dirty_vs(&live.recipe, saved.recipe)
                    || !same_master_opt(live.origin.as_deref(), saved.origin));
            if live.kind != saved.kind || live.name.as_deref() != saved.name || develop_dirty {
                dirty += 1;
            }
        }

        // Persisted cards with no live identity are deletions. Selection drift
        // never enters this comparison, so merely viewing another card stays
        // clean and reopening still returns to the last SAVED active card.
        dirty
            + persisted
                .iter()
                .filter(|saved| {
                    !self.variants.iter().enumerate().any(|(position, live)| {
                        Self::persisted_identity_matches(
                            live,
                            position,
                            saved.kind,
                            saved.position,
                            saved.id,
                        )
                    })
                })
                .count()
    }

    pub(crate) fn inactive_dirty_variants(&self) -> usize {
        // Photos NAVIGATED AWAY FROM count too. Since batch 47 a photo is
        // stashed when only a BACKGROUND variant is dirty, so the quit dialog
        // lists it. Save-all persists each stashed photo's strip record along
        // with its active canvas (v0.22), so these are savable — the count
        // deliberately stays conservative (every stashed background variant,
        // not only those differing from their photo's on-disk record: that
        // comparison would cost a disk read per stash entry per check).
        let stashed: usize = self.nav_stash.values().map(|st| st.others.len()).sum();
        self.open_dirty_variants() + stashed
    }

    /// The live strip as a persistable [`store::VariantsRecord`]: `None` when
    /// the strip is trivial ([`crate::model::strip_is_trivial`] — recipe.json
    /// plus pixels.json already say everything, and a record would be pure
    /// sidecar noise). Since R24-3 a lone Original card that carries a NAME or
    /// a minted identity is no longer trivial: the record is the only home
    /// either of those has.
    pub(crate) fn current_strip_record(&self) -> Option<autoshade::store::VariantsRecord> {
        let ak = self.active_variant().map_or(VariantKind::Original, |v| v.kind);
        if crate::model::strip_is_trivial(
            ak,
            self.active_variant().map_or("", |v| v.id.as_str()),
            self.active_variant().and_then(|v| v.name.as_deref()),
            self.variants.len().saturating_sub(1),
        ) {
            return None;
        }
        Some(autoshade::store::VariantsRecord {
            extra: Default::default(),
            v: 1,
            active_kind: ak.store_str().to_string(),
            active_pos: self.active,
            others: self
                .variants
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != self.active)
                .map(|(_, v)| autoshade::store::VariantEntry {
                    extra: Default::default(),
                    kind: v.kind.store_str().to_string(),
                    recipe: v.recipe.clone(),
                    origin: v.origin.clone(),
                    // Hop 1 of 6 (R24-2): the live strip's identities + names
                    // to disk. An EMPTY id is written as absent — the record
                    // must not claim an identity the card does not have.
                    id: variant_id_field(&v.id),
                    name: v.name.clone(),
                })
                .collect(),
            active_id: self.active_variant().and_then(|v| variant_id_field(&v.id)),
            active_name: self.active_variant().and_then(|v| v.name.clone()),
        })
    }

    /// Persist the open photo's strip beside recipe.json/pixels.json and
    /// advance the mirror. Trivial strip ⇒ clear (no noise file). An error
    /// leaves the mirror untouched, so the unsaved protection stays armed.
    /// Test-only since the single-generation commit (L03): production saves
    /// stage the strip INTO [`autoshade::store::commit_develop`] and advance
    /// the mirror on the commit's success — this remains the strip-half
    /// primitive the guard tests drive in isolation.
    #[cfg(test)]
    pub(crate) fn persist_strip(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        match self.current_strip_record() {
            Some(rec) => {
                autoshade::store::write_variants(path, &rec)?;
                self.saved_strip = Some(rec);
            }
            None => {
                autoshade::store::clear_variants(path)?;
                self.saved_strip = None;
            }
        }
        Ok(())
    }

    /// The active variant, if a photo is open.
    pub(crate) fn active_variant(&self) -> Option<&Variant> {
        self.variants.get(self.active)
    }

    /// The on-disk PIXEL SOURCE the active variant renders / retouches /
    /// exports FROM. Any variant whose pixels are baked into a ./out raster — a
    /// reimagine or fill (Generated), OR an in-place heal/clone/denoise on ANY variant —
    /// carries that full-resolution artifact in `origin` and renders from it;
    /// a pristine source-based variant (原片 / 反推 with no pixel retouch) has
    /// `origin = None` and renders from `src_path` (the RAW / loaded image)
    /// developed by the recipe. Retouch and export key off THIS — not raw
    /// `src_path` — so what exports matches what's on screen (WYSIWYG), never
    /// the untouched negative underneath a generated / retouched rendition.
    pub(crate) fn active_source_path(&self) -> Option<PathBuf> {
        match self.active_variant() {
            Some(v) => v.origin.clone().or_else(|| self.src_path.clone()),
            None => self.src_path.clone(),
        }
    }

    /// Does the active card develop an AI-generated raster — the pristine
    /// 「✨ AI generated」 card or a 「✎ Edited AI image」 over the same
    /// pixels ([`VariantKind::on_ai_pixels`])? Such a canvas carries no
    /// calibration (the raster already has the camera look, the lens
    /// geometry and a baked white balance), projects to no Lightroom XMP (no
    /// sidecar reproduces AI pixels), and is what the `pixels.json` flag
    /// records. The one place the two kinds part — the ✨ card is immutable,
    /// the ✎ card is where its edits live — asks `== Generated` directly.
    pub(crate) fn active_on_ai_pixels(&self) -> bool {
        self.active_variant().is_some_and(|v| v.kind.on_ai_pixels())
    }

    /// Uniform failure disclosure for a foreground persist compound — the
    /// single mapper the NoWait develop-lock wrappers report through
    /// (arch item b: five hand-rolled copies had already drifted into
    /// wording bugs). TYPED: `WouldBlock` really is "another AutoShade
    /// process owns this develop right now", so it gets the caller's busy
    /// wording with its retry hint; any other error is real I/O and must
    /// not wear the busy costume — a full disk used to read as "another
    /// process is working on this photo".
    pub(crate) fn persist_postponed(
        &mut self,
        e: &std::io::Error,
        busy_key: &'static str,
        args: &[(&str, &str)],
    ) {
        let t = self.postponed_words(e, busy_key, args);
        self.status = t.clone();
        self.toast(ToastKind::Error, t);
    }

    /// [`Self::persist_postponed`]'s line, for a caller that has more to say.
    pub(crate) fn postponed_words(&self, e: &std::io::Error, busy_key: &'static str, args: &[(&str, &str)]) -> String {
        let es = e.to_string();
        let mut a: Vec<(&str, &str)> = args.to_vec();
        a.push(("err", &es));
        if e.kind() == std::io::ErrorKind::WouldBlock {
            trf(self.lang, busy_key, &a)
        } else {
            trf(self.lang, "not saved — a develop-store write failed: {err}", &a)
        }
    }

    /// A save of `photo` went through (`Save all`): what nobody could read
    /// before it is a version now, or gone with a clear, and the store holds
    /// the user's own develop — on the canvas and in the stash alike.
    fn forget_unread(&mut self, photo: &std::path::Path) {
        if self.src_path.as_deref() == Some(photo) {
            self.open_unresolved = false;
        }
        if let Some(st) = self.nav_stash.get_mut(photo) {
            st.unread = false;
        }
    }

    /// Make `self.active`'s recipe + base pixels the live working state and
    /// rebuild the before texture. Per-variant transient state (undo history,
    /// local selection, view) restarts — like a soft re-open; what persists is
    /// each variant's recipe + pixels. Shared by switch / push / delete.
    pub(crate) fn load_active(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let Some(v) = self.variants.get(self.active) else { return };
        self.recipe = v.recipe.clone();
        let vkind = v.kind;
        let vbase = v.base.clone();
        let vorigin = v.origin.clone();
        self.rationale = self.recipe.rationale.clone();
        self.rationale_notes.clear(); // variant recipes carry no typed notes
        // A DISK-restored baked variant (cold strip restore) carries its
        // origin but no decoded base. The master is FULL resolution — a
        // 61 MP TIFF takes seconds — and this runs on the UI thread, so the
        // old inline decode froze the window on the first click into a
        // cold-restored card. Decode on a worker instead: until the pixels
        // land the canvas shows the source develop UNDER A DISCLOSURE (a
        // silent stand-in is the wrong image wearing the right card label),
        // and Msg::MasterLoaded installs by (photo, origin) identity, so a
        // delete/reorder mid-decode discards the late pixels. A re-click
        // while decoding is a no-op — `master_loads` holds the in-flight
        // (photo, origin) pair until the landing clears it — and a re-click
        // after it lands hits `master_cache`: no second decode either way.
        if vbase.is_none()
            && let Some(o) = &vorigin
            && let Some(photo) = self.src_path.clone()
        {
            self.spawn_master_load(ctx, photo, o.clone());
        }
        // The strip's READER joins the repair rule: push_variant and
        // switch_variant sync the OUTGOING canvas into the strip, so a
        // washed Original displaced by an AI push comes back through HERE
        // when its card is clicked — no navigation, no stash, no save
        // involved. Memo-bounded; era-2 recipes short-circuit; a PIXEL-STATE
        // card is skipped like at every other ordering site (its curve is
        // empty by invariant — see `VariantKind::is_source_based`, R24-1).
        // Synchronous first-click cost: the same accepted class as the open
        // gate — one estimate per photo per process when it succeeds, and a
        // transient inability early-exits on the failed probe and retries on
        // the next read.
        if vkind.is_source_based()
            // ...and never while a CROSS-PHOTO open is in flight (src_path
            // already points at the INCOMING photo — the apply_step /
            // live-canvas override hazard); a same-path keep-flight stays
            // admitted. Unreachable today through this fn's callers — the
            // busy interlocks exclude an in-flight open during switch /
            // push / delete — so this is defence-in-depth, like the
            // apply_step gate beside it (whose own callers became
            // busy-gated later), and says so instead of claiming a live
            // scenario.
            && (!self.open_in_flight || (self.open_same_path && self.keep_recipe))
            && let Some(p) = self.src_path.clone()
            && autoshade::pipeline::repair_pre_era_base_curve(&p, &mut self.recipe).is_some()
        {
            // The strip entry follows the healed canvas (the Ctrl+S rule),
            // and the user is told BY TOAST: the dominant callers
            // (switch_variant, push_variant) overwrite self.status in the
            // same frame, so a status write here died before a single paint
            // — the exact defect the load_version site documented.
            if let Some(v) = self.variants.get_mut(self.active) {
                v.recipe = self.recipe.clone();
            }
            self.toast(
                ToastKind::Success,
                tr(
                    lang,
                    "camera base look re-estimated — this photo was saved by an earlier version, whose estimate of the camera's tone this version replaces",
                )
                .to_string(),
            );
        }
        // Base pixels: the variant's own baked raster, else the shared source
        // neutral (Original / Fitted re-develop the same negative).
        let base = vbase.or_else(|| self.source_preview.clone());
        if let Some(base) = base {
            let (mw, mh) = base.dimensions();
            // Before compares under the canvas recipe's own base calibration
            // (empty for legacy recipes — deliberate; a v0.24.0+ fit recipe
            // CARRIES its calibration, so a Fitted variant's Before now shows
            // the camera look instead of the 0.6–1.4 EV dark neutral). Covers
            // BAKED variants too: an InPlace master is a NEUTRAL develop whose
            // recipe keeps its curve (Before must show the camera look on the
            // healed pixels, not the dark neutral), while a Generated
            // variant's recipe carries an empty curve by construction — the
            // same expression serves both.
            let start = self.recipe.start_only();
            self.set_before(ctx, &base, &start);
            self.base_preview = Some(base);
            // A fresh transparent paint mask sized to THIS base (a generated
            // raster and the source neutral can differ in dimensions).
            self.mask_paint = Some(image::RgbaImage::new(mw, mh));
            self.paint_mask_changed(Some(false));
            // Every tool's area is per card, like the canvas itself.
            self.paint_store = Default::default();
            self.mask_tex = None;
            self.mask_dirty = false;
            self.paint_last = None;
        }
        self.reset_history(); // you can't undo across variants
        self.region = None;
        self.region_drag = None;
        self.sel_mask = None;
        self.sel_component = None;
        // Same boundary rule as open_path: the rename buffer belongs to the
        // variant it was typed on (M15). The strip's own rename box is keyed
        // by CARD ID, not by what is on screen, so it deliberately survives
        // a switch — but an armed ✕ does not: it named an index in the strip
        // the user has just moved away from (R24-4).
        self.mask_name_buf = None;
        self.variant_delete_confirm = None;
        self.overlay_ref = None;
        self.overlay_stale = true;
        self.last_rgb = None; // the retained frame belongs to the OLD variant
        autoshade::render::forget_kept_frames(); // and the engine's kept frames of it (the mask pass's memory)
        // …and so does the After texture (L11-2): its only writers are the
        // develop/retouch landings, so until the new variant's first frame
        // lands the canvas showed the OLD variant's pixels under the NEW
        // variant's controls — seconds, on a large photo. The honest
        // "Preparing preview…" placeholder takes over.
        self.after_tex = None;
        self.disarm_tools();
        self.clone_src = None; // unlike a mere disarm, a variant switch drops the sample
        self.zoom = 1.0;
        self.zoom_target = 1.0; // instant — a swap must not glide from the old view
        // The `1` key reads LAST frame's cached 1:1 solve; stale across a
        // switch it jumped the new canvas to the old variant's ratio (L11-5).
        self.zoom_one_to_one = 1.0;
        self.pan = egui::vec2(0.5, 0.5);
        self.verdict = None;
        self.dirty = true; // re-develop the newly active variant
    }

    /// Switch the active variant losslessly (strip click): in-flight slider
    /// edits are saved back into the variant you leave, then the target's
    /// recipe + pixels become current.
    pub(crate) fn switch_variant(&mut self, idx: usize, ctx: &egui::Context) {
        if idx == self.active || idx >= self.variants.len() {
            return;
        }
        if self.busy {
            // Refusal must be visible — the card stays clickable and a silent
            // no-op reads as a dead UI.
            let t = tr(self.lang, "busy — variants unlock when the current task finishes");
            self.toast(ToastKind::Error, t);
            return;
        }
        // Flush every typed-but-uncommitted name INTO the snapshot below
        // (L11-1) — the same boundary rule open_path and Ctrl+C already
        // apply: commit first, then load_active's M15 clear drops the
        // buffer. Clearing without committing silently lost the rename.
        self.commit_pending_names();
        // The card on the canvas changes: the engine gives back the frames it kept of the one before.
        autoshade::render::forget_kept_frames();
        // Read BEFORE the &mut borrow below. `dirty` = an edit awaiting
        // dispatch; `develop_inflight` = a frame the switch is about to make
        // the acceptance gate reject. Either way no completed frame depicts
        // the recipe snapshotted below.
        let no_frame_landed = self.dirty || self.develop_inflight;
        if let Some(cur) = self.variants.get_mut(self.active) {
            cur.recipe = self.recipe.clone(); // don't lose the edits in progress
            // …and don't keep a CARD that predates them: a background
            // variant's thumb has exactly ONE writer (finish_redevelop,
            // active-only), so an edit that has not landed a frame yet never
            // will, and the card would advertise the pre-edit rendition for
            // the rest of the session (L06#6). The strip's honest "…"
            // placeholder takes over — the same remedy as the healed-sibling
            // card drop in export.rs; switching back re-develops and refills.
            if no_frame_landed {
                cur.thumb = None;
            }
        }
        self.active = idx;
        self.load_active(ctx);
        let lang = self.lang;
        let name = tr(lang, self.variants[self.active].kind.label());
        // A baked variant keeps the resolution it was baked at: switching
        // cannot re-decode a master, so the preference and the canvas can
        // legitimately disagree from here on. Said at the moment the
        // disagreement is created — the combo alone would imply the canvas
        // followed it.
        // (Both arms, like every canvas door — see `set_canvas_status`; this
        // one names the variant, so it writes its own pair.)
        self.status = match self.baked_canvas_edge() {
            None => trf(
                lang,
                "Switched to variant「{name}」 — variants are independent, switching is lossless",
                &[("name", name)],
            ),
            Some(px) => trf(
                lang,
                "Switched to variant「{name}」 — its baked pixels stay at {px}px (their own bake); edits and retouches follow that, not the preview preference",
                &[("name", name), ("px", &px.to_string())],
            ),
        };
    }

    /// Append a variant and switch to it (its recipe/pixels become live).
    /// Saves the outgoing variant's edits first so nothing is lost.
    pub(crate) fn push_variant(&mut self, v: Variant, ctx: &egui::Context) {
        // "Nothing is lost" includes a rename still sitting in its TextEdit:
        // both callers are ASYNC completions (reverse-fit, generative edit)
        // that switch variants while the user may be mid-typing, and the
        // switch's M15 boundary clear then discarded the typed name.
        // (switch_variant now flushes the same way — L11-1 — so every
        // variant boundary commits before the M15 clear.)
        self.commit_pending_names();
        // Same guarded card drop as switch_variant (L06#6): the async
        // completion switches away from a variant whose latest edits may
        // never have landed a frame.
        let no_frame_landed = self.dirty || self.develop_inflight;
        if let Some(cur) = self.variants.get_mut(self.active) {
            cur.recipe = self.recipe.clone();
            if no_frame_landed {
                cur.thumb = None;
            }
        }
        self.variants.push(v);
        self.active = self.variants.len() - 1;
        self.load_active(ctx);
    }

    /// Remove variant `idx` (never the last one — the strip stays non-empty).
    /// Only reloads the working state when the ACTIVE variant's identity moves,
    /// so deleting a background variant can't clobber live edits. Refuses while
    /// busy: an in-flight retouch worker resolves its target by `self.active` at
    /// COMPLETION time, so re-anchoring `active` mid-flight would bake its result
    /// onto the wrong variant.
    pub(crate) fn delete_variant(&mut self, idx: usize, ctx: &egui::Context) {
        if self.busy {
            let t = tr(self.lang, "busy — variants unlock when the current task finishes");
            self.toast(ToastKind::Error, t);
            return;
        }
        if self.variants.len() <= 1 || idx >= self.variants.len() {
            return;
        }
        // ARM, then act (R24-4). Deleting a card is IRREVERSIBLE in a way
        // deleting a VERSION is not the mirror of, and the asymmetry was
        // silent: undo history is per-variant by contract (`reset_history`
        // clears it at every strip move, and `UndoStep` holds one recipe +
        // one pixel identity, never the card list), no registry can bring a
        // card back the way `.deleted-versions.json` keeps a deleted version
        // deleted, and the strip is the only home a background variant's
        // recipe has until the next save. So the ✕ asks: the first click
        // arms this index (the button relabels itself and the status says
        // what the second click will do), the second deletes. The arm dies
        // with any other strip move — `load_active` clears it.
        if self.variant_delete_confirm != Some(idx) {
            self.variant_delete_confirm = Some(idx);
            let lang = self.lang;
            let name = self.variant_label(idx);
            let t = trf(
                lang,
                "Delete variant「{name}」? Click ✕ again to confirm — a deleted variant cannot be brought back (Ctrl+Z does not cross variants)",
                &[("name", &name)],
            );
            self.status = t.clone();
            self.toast(ToastKind::Error, t);
            return;
        }
        self.variant_delete_confirm = None;
        // A rename box aimed at the card being deleted dies WITH it — the
        // version rows' rule, on the strip's key.
        if self
            .variant_name_buf
            .as_ref()
            .is_some_and(|(_, id, ..)| Some(id.as_str()) == self.variants.get(idx).map(|v| v.id.as_str()))
        {
            self.variant_name_buf = None;
        }
        let active_removed = idx == self.active;
        self.variants.remove(idx);
        if self.active > idx {
            self.active -= 1; // same variant, shifted left
        }
        if self.active >= self.variants.len() {
            self.active = self.variants.len() - 1; // removed the tail
        }
        if active_removed {
            self.load_active(ctx); // the active variant changed identity
            // …onto a canvas the user did not choose: deleting the active
            // variant can land on a background BAKED one, whose raster the
            // preference cannot re-decode. Silent before — and it carried the
            // deleted canvas's own disclosure forward as if it still applied.
            self.set_canvas_status("variant removed");
        }
    }

    /// The immutability rule's ACTION (2026-09-13; user decision: 「AI 生图
    /// 怎么能在上面继续编辑呢？肯定是新开变体啊」): an edit made while the
    /// pristine 「✨ AI generated」 card is active does not land on that card.
    /// The live recipe — the edit — moves to a new 「✎ Edited AI image」 card
    /// on the same raster, inserted right after the ✨ card, which goes back
    /// to neutral and stays the pristine image. The canvas is untouched:
    /// same pixels, same recipe, same undo history (Ctrl+Z on the new card
    /// returns it to neutral; the ✨ card never held the edit), same view and
    /// tools — only the card under the canvas changed, so this deliberately
    /// does NOT go through `load_active`, which restarts all of that.
    ///
    /// Called every frame between the panels and the develop dispatch (the
    /// sliders, the shortcuts, a landing — every path that writes
    /// `self.recipe`), and at every persist boundary before the strip is
    /// read (Ctrl+S, ＋, the quit-time Save-all, the stash, the Analyze and
    /// version-load installs), so no record ever names the ✨ card as the
    /// holder of an edit. A neutral recipe on the ✨ card forks nothing: a
    /// Reset there is the pristine image again. Returns whether it forked.
    pub(crate) fn fork_edited_card(&mut self) -> bool {
        // The card first: every frame asks, and `is_noop` copies the recipe.
        if self.active_variant().is_none_or(|v| v.kind != VariantKind::Generated) || self.recipe.is_noop() {
            return false;
        }
        self.fork_from_generated()
    }

    /// The fork itself, for the one caller that edits PIXELS rather than the
    /// recipe (the in-place retouch landing — a heal on the ✨ card must bake
    /// into a new ✎ card however neutral the recipe is). Forks only while
    /// the active card is the pristine ✨ card.
    pub(crate) fn fork_from_generated(&mut self) -> bool {
        let Some(cur) = self.variants.get(self.active) else { return false };
        if cur.kind != VariantKind::Generated {
            return false;
        }
        let forked = Variant {
            kind: VariantKind::Edited,
            id: new_variant_id(),
            name: None,
            recipe: self.recipe.clone(),
            base: cur.base.clone(),
            origin: cur.origin.clone(),
            thumb: None,
        };
        if let Some(cur) = self.variants.get_mut(self.active) {
            // Pristine again. Its card keeps the last frame that landed,
            // which is the pristine render: the edit that triggered this
            // fork has not been developed yet (the hook runs before the
            // dispatch). A frame of the neutral recipe that lands late
            // writes to the active card — the ✎ — and the develop already
            // due overwrites it.
            cur.recipe = EditRecipe::default();
        }
        let (from, to) = (self.variants[self.active].id.clone(), forked.id.clone());
        self.variants.insert(self.active + 1, forked);
        self.active += 1;
        // The ✎ card is an edit of this one: it keeps its skin switch.
        self.inherit_keep_skin(&from, &to);
        // A ✕ armed on an index past the insertion now names the wrong card.
        self.variant_delete_confirm = None;
        let lang = self.lang;
        self.toast(
            ToastKind::Success,
            tr(
                lang,
                "✨ AI generated stays as generated — your edit continues on a new ✎ Edited AI image card",
            ),
        );
        true
    }

    /// The AI-card invariant applied to a strip that arrived from disk
    /// (2026-09-13): every 「✨ AI generated」 card is pristine, and every
    /// develop over a generated raster is a 「✎ Edited AI image」 card of its
    /// own. A record can say otherwise in one way — a ✨ card carrying edits,
    /// which is how every build through v1.3.2 stored an edit made on the
    /// generated card. Each such card is split: the edits move to a new ✎
    /// card right after it (the same raster, its own minted identity), the
    /// ✨ card keeps its identity and name and goes neutral, and the active
    /// card follows the edits so the canvas shows what the record described.
    /// Returns whether anything changed; the caller says so ONCE by toast —
    /// the split is unsaved work (the door does not write), and Ctrl+S is
    /// what persists it. (An ✎ card without a ✨ sibling is NOT completed:
    /// the user may have deleted the pristine card, and a door that
    /// resurrected it would undo that at every open.)
    pub(crate) fn normalize_ai_cards(&mut self) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.variants.len() {
            let carries_edits = self.variants[i].kind == VariantKind::Generated
                && !self.variants[i].recipe.is_noop();
            if carries_edits {
                let edits = std::mem::take(&mut self.variants[i].recipe);
                let forked = Variant {
                    kind: VariantKind::Edited,
                    id: new_variant_id(),
                    name: None,
                    recipe: edits,
                    base: self.variants[i].base.clone(),
                    origin: self.variants[i].origin.clone(),
                    thumb: None,
                };
                self.variants.insert(i + 1, forked);
                if self.active == i {
                    self.active = i + 1;
                } else if self.active > i {
                    self.active += 1;
                }
                changed = true;
                i += 1; // past the card just inserted
            }
            i += 1;
        }
        changed
    }

    /// The base-negative invariant applied to a strip that arrived from disk
    /// or from the stash (2026-11-18): a strip has at most ONE base negative
    /// ([`crate::model::base_negative_index`]). Until this date the open
    /// landing re-derived the ACTIVE card's kind instead of restoring it, so a
    /// ◈ / ▦ card — or any card whose master did not load — came back as
    /// 「▣ Original」 and the next save wrote `"original"` under the card's
    /// minted id. Those records are on users' disks. Every Original-kind card
    /// other than the base is a card whose word was lost, and one pass sorts
    /// each into one of three cases:
    ///
    /// (a) its master's own file name says what made it (a denoise or a stack
    ///     master — [`crate::model::kind_named_by_master`]): the word comes
    ///     back; id, name, develop and master are untouched;
    /// (b) no master, no name and no develop of its own (neutral, or the
    ///     base's): an empty duplicate of the base — removed. Nothing is lost
    ///     by construction: it holds no pixels, no name and no edit the base
    ///     does not hold. If it was the active card, the base becomes active;
    /// (c) anything else stays as it is — and the strip's ✕ offers it, since
    ///     the guard asks "is this the base?", not "is this Original-kind?".
    ///
    /// Same contract as [`Self::normalize_ai_cards`], beside which it runs:
    /// the door does not write (the repair is unsaved work, Ctrl+S persists
    /// it) and the caller says once, by toast, what changed. Idempotent: after
    /// one pass every extra Original-kind card is a (c).
    pub(crate) fn repair_lost_card_kinds(&mut self) -> LostKindRepair {
        let mut repair = LostKindRepair::default();
        let Some(mut base) = crate::model::base_negative_index(&self.variants) else { return repair };
        let base_recipe = self.variants[base].recipe.clone();
        let mut i = 0;
        while i < self.variants.len() {
            let v = &self.variants[i];
            if i == base || v.kind != VariantKind::Original {
                i += 1;
                continue;
            }
            if let Some(kind) = v.origin.as_deref().and_then(crate::model::kind_named_by_master) {
                self.variants[i].kind = kind;
                repair.restored.push(kind);
            } else if v.origin.is_none()
                && v.name.is_none()
                && (v.recipe.is_noop() || !dirty_vs(&v.recipe, &base_recipe))
            {
                self.variants.remove(i);
                repair.removed += 1;
                if base > i {
                    base -= 1;
                }
                if self.active == i {
                    repair.active_removed = true;
                    self.active = base;
                } else if self.active > i {
                    self.active -= 1;
                }
                continue; // `i` now names the card after the removed one
            }
            i += 1;
        }
        repair
    }

    /// How card `idx` names itself in a sentence: the user's own name when
    /// it has one, else its localized kind label. Owned, so callers can hand
    /// it to `trf` while `self` is borrowed mutably.
    pub(crate) fn variant_label(&self, idx: usize) -> String {
        match self.variants.get(idx) {
            Some(v) => v.name.clone().unwrap_or_else(|| tr(self.lang, v.kind.label()).to_string()),
            None => String::new(),
        }
    }

    /// Where this photo's base negative sits in the strip — `None` when the
    /// strip has none. Not a hypothetical: a cold restore whose record named
    /// a `fitted` active card and listed no Original entry rebuilds exactly
    /// that, so every caller must say something honest instead of assuming
    /// card 0 is the negative. The BASE negative, not merely the first
    /// Original-kind card: a strip that kept a card whose word was lost has
    /// two, and only one of them is the negative
    /// ([`crate::model::base_negative_index`]).
    pub(crate) fn original_index(&self) -> Option<usize> {
        crate::model::base_negative_index(&self.variants)
    }

    /// The baked master the photo's NEGATIVE carries, if any. Every consumer
    /// that reaches for THE NEGATIVE'S pixels rather than the active card's —
    /// the reimagine input, the reverse-fit's source frame, the ◭ card a fit
    /// lands as and the pixel link it persists — reads this beside `src_path`
    /// (2026-09-13). Each of them used to spell the negative as the file on
    /// disk, so after an AI denoise the fit was solved on, rendered from and
    /// exported from the un-denoised sensor frame while the card beside it
    /// showed the clean one (the user's own store: ▣ `origin = …denoise.png`,
    /// ◭ `origin = None`, no `pixels.json`).
    ///
    /// Since 2026-09-15 an AI denoise lands as its own ◈ card instead of
    /// redefining the ▣ card, so the negative is, in order: the remade card
    /// the user stands on, the first remade card in the strip (one exists
    /// because the user wants to work from it), else the ▣ card's own in-place
    /// master (a heal / clone baked into the source).
    ///
    /// "Remade" is ◈ AND ▦ since v1.5.0 ([`VariantKind::is_remade_negative`]):
    /// a stack's merged master is a new negative of the same scene on exactly
    /// the denoise master's terms, and a reverse-fit solved after it should
    /// read the stacked frame rather than the single frame it was made from.
    pub(crate) fn negative_origin(&self) -> Option<PathBuf> {
        self.negative_index().and_then(|i| self.variants[i].origin.clone())
    }

    /// The card [`Self::negative_origin`] reads — its rule, spelled once so
    /// the reverse-fit fold can NAME the automatic choice (2026-09-30).
    pub(crate) fn negative_index(&self) -> Option<usize> {
        let remade = |v: &Variant| v.kind.is_remade_negative() && v.origin.is_some();
        if self.active_variant().is_some_and(remade) {
            return Some(self.active);
        }
        self.variants.iter().position(remade).or_else(|| self.original_index())
    }

    /// The negative's pixels on disk: its master when it carries one, else
    /// the loaded file — the input a whole-frame reimagine develops from.
    pub(crate) fn negative_path(&self) -> Option<PathBuf> {
        self.negative_origin().or_else(|| self.src_path.clone())
    }

    /// Can card `v` be the reverse-fit's source? The negative in any of its
    /// forms: the ▣ card (its in-place master, else the loaded file's own
    /// frame) or a remade ◈ / ▦ master.
    pub(crate) fn is_fit_source(v: &Variant) -> bool {
        v.kind == VariantKind::Original || (v.kind.is_remade_negative() && v.origin.is_some())
    }

    /// The card the reverse-fit solves FROM: the user's pick in the fit fold
    /// (`fit_from`) while that card still stands and is a source, else the
    /// automatic rule ([`Self::negative_index`]). Until 2026-09-30 only the
    /// rule existed and the fold never said which card it chose: with a ◈
    /// card in the strip, a fit started on a ✨ card silently solved from the
    /// first denoised master.
    pub(crate) fn fit_source_index(&self) -> Option<usize> {
        self.fit_from
            .as_deref()
            .and_then(|id| {
                self.variants.iter().position(|v| !v.id.is_empty() && v.id == id && Self::is_fit_source(v))
            })
            .or_else(|| self.negative_index())
    }

    /// [`Self::fit_source_index`]'s master on disk (`None` = the loaded
    /// file's own frame): what the solve's source frame, the ◭ card's origin
    /// and the persisted pixel link all read.
    pub(crate) fn fit_negative(&self) -> Option<PathBuf> {
        self.fit_source_index().and_then(|i| self.variants[i].origin.clone())
    }

    /// How card `idx` reads in the reverse-fit's rows: its name and its place
    /// in the strip, so two cards of one kind stay apart.
    pub(crate) fn numbered_card_label(&self, idx: usize) -> String {
        format!("{} #{}", self.variant_label(idx), idx + 1)
    }

    /// The reverse-fit's「From:」menu, spelled once for the two places that
    /// offer it — the fit fold and the question a generation landing asks
    /// ([`Self::fit_prompt_layer`]): the Automatic entry's label, which names
    /// the card [`Self::negative_index`] picks, and every card
    /// [`Self::is_fit_source`] accepts, as `(id, label)` in strip order.
    pub(crate) fn fit_source_menu(&self) -> (String, Vec<(String, String)>) {
        let cards = (0..self.variants.len())
            .filter(|&i| Self::is_fit_source(&self.variants[i]))
            .map(|i| (self.variants[i].id.clone(), self.numbered_card_label(i)))
            .collect();
        let auto = self.negative_index().map(|i| self.numbered_card_label(i)).unwrap_or_default();
        (trf(self.lang, "Automatic · {card}", &[("card", &auto)]), cards)
    }

    /// R24-3 (#7): copy card `idx`'s develop onto the ▣ Original CARD.
    ///
    /// Two different things the UI has to keep apart: this overwrites the
    /// Original card's develop PARAMETERS (its baked pixels and its raster
    /// origin stay exactly as they were — the card keeps being the same
    /// negative), and it is Ctrl+S that afterwards makes that card's develop
    /// the photo's saved develop (`recipe.json`). The SOURCE card survives —
    /// Lightroom's 「Set Copy as Original」 rule, and the user decision on
    /// record.
    ///
    /// Undo is ONE step, borrowed from the strip's own machinery: the switch
    /// lands the canvas on the Original first (which syncs the outgoing card
    /// and reseeds history with the Original's OWN develop as the head), the
    /// overwrite happens on that canvas, and `commit_now` pushes exactly one
    /// step — so Ctrl+Z restores the develop the Original had.
    ///
    /// A PIXEL-STATE source is refused: its look lives in its raster, and the
    /// canvas recipe over it is stripped of curve, lens and as-shot anchor by
    /// construction, so "applying" it would hand the negative an almost-empty
    /// develop. Same judgement (and same remedy) as Ctrl+S's XMP refusal and
    /// 「＋ Save as version」's.
    pub(crate) fn apply_to_original(&mut self, idx: usize, ctx: &egui::Context) {
        let lang = self.lang;
        if self.busy {
            let t = tr(lang, "busy — variants unlock when the current task finishes");
            self.toast(ToastKind::Error, t);
            return;
        }
        let Some(src) = self.variants.get(idx) else { return };
        if !src.kind.is_source_based() {
            // Two refusals, one axis: a ✨ card has no parameters at all, an
            // ✎ card's are tuned over AI pixels and mean nothing on the
            // negative (the ▣ button's hover says the same).
            let t = if src.kind == VariantKind::Edited {
                tr(
                    lang,
                    "This ✎ card's develop is tuned over AI-generated pixels — on the ▣ Original card those sliders would land on the source frame; run 「Reverse-fit」 on the ✨ card first",
                )
            } else {
                tr(
                    lang,
                    "A generated variant's look lives in its pixels — there are no develop parameters to copy onto the ▣ Original card; run 「Reverse-fit」 first",
                )
            };
            self.status = t.into();
            self.toast(ToastKind::Error, t);
            return;
        }
        let Some(dst) = self.original_index() else {
            let t = tr(
                lang,
                "this photo's strip holds no ▣ Original card to apply onto",
            );
            self.status = t.into();
            self.toast(ToastKind::Error, t);
            return;
        };
        if dst == idx {
            return; // the negative is already itself
        }
        // A persistence-shaped action: every name box the user has open
        // commits first (U10 / the 10+1 boundary rule).
        self.commit_pending_names();
        // The develop to copy is the LIVE canvas when the source card is the
        // active one — its in-flight slider edits are what the user means by
        // "this look" — and the card's stored recipe otherwise. Captured
        // BEFORE the switch, which writes the canvas back into that card.
        let recipe =
            if idx == self.active { self.recipe.clone() } else { self.variants[idx].recipe.clone() };
        let name = self.variant_label(idx);
        self.switch_variant(dst, ctx);
        if self.active != dst {
            return; // the switch declined (it owns its own refusal message)
        }
        if let Some(o) = self.variants.get_mut(dst) {
            o.recipe = recipe.clone();
            // The card's thumbnail renders the develop we just replaced —
            // the cross-card write rule the strip-healing loop in export.rs
            // already follows. The strip's 「…」 placeholder takes over until
            // the next develop lands.
            o.thumb = None;
        }
        self.recipe = recipe;
        self.resync_recipe_display();
        self.dirty = true;
        self.commit_now();
        self.status = trf(
            lang,
            "「{name}」 copied onto the ▣ Original card (its pixels are untouched) — Ctrl+Z undoes it; Ctrl+S then saves it as this photo's develop",
            &[("name", &name)],
        );
    }

    /// Commit a pending VARIANT rename into the card it was typed on
    /// (R24-3) — the strip half of the `commit_mask_name_buf` rule (U10).
    ///
    /// Keyed by (photo, card id), both captured at seed time: a background
    /// push or delete renumbers strip INDICES while a box is open, so an
    /// index key would cross-commit onto another card (the version buffer's
    /// number key records the same lesson). Memory only — a card's name
    /// reaches disk with the strip record at the next save, which is why
    /// `open_dirty_variants` counts a renamed card as unsaved work.
    pub(crate) fn commit_variant_name_buf(&mut self) {
        let Some((photo, id, seed, buf)) = self.variant_name_buf.clone() else { return };
        if buf == seed {
            return;
        }
        if self.src_path.as_deref() != Some(photo.as_path()) || id.is_empty() {
            // The card belongs to a photo that is no longer open (its strip
            // went with it), or to no identifiable card at all: drop the
            // buffer rather than paint the name onto whatever sits here now.
            self.variant_name_buf = None;
            return;
        }
        // Capped HERE, on the way in, to the same byte limit the store applies
        // on the way out: a longer name would be truncated by
        // `variants_record_bytes` and the live card would then differ from its
        // own saved record for good — a photo permanently counted as unsaved
        // work. Popped char by char so the cut lands on a boundary.
        let mut named = buf.trim().to_string();
        while named.len() > autoshade::store::MAX_STORE_NAME {
            named.pop();
        }
        let named = Some(named).filter(|s| !s.is_empty());
        if let Some(v) = self.variants.iter_mut().find(|v| v.id == id) {
            v.name = named;
        }
        // Re-seed rather than clear (the version rule): the box is very
        // likely still on screen, and a SECOND rename in it has to compare
        // against what was just committed, not against the original.
        self.variant_name_buf = Some((photo, id, buf.clone(), buf));
    }

    /// Perform one deferred variant action — **the one owner** (R24-5).
    ///
    /// The card actions are drawn by two surfaces now (the bottom strip and
    /// the Versions section's edit-state list), and every one of them mutates
    /// `self` while the drawing code still borrows it, so both surfaces defer.
    /// Routing them through a single function is what keeps "what ＋ does"
    /// from being two answers: the strip's own five-way `else if` chain was
    /// already the shape this generalises, and copying it to a second caller
    /// is exactly how the two would drift.
    ///
    /// The arms are mutually exclusive by construction — [`VariantAction`] is
    /// one value — which preserves the chain's guarantee that one frame cannot
    /// switch a card AND delete it.
    pub(crate) fn dispatch_variant_action(&mut self, act: VariantAction, ctx: &egui::Context) {
        match act {
            VariantAction::Switch(i) => self.switch_variant(i, ctx),
            VariantAction::Delete(i) => self.delete_variant(i, ctx),
            VariantAction::Apply(i) => self.apply_to_original(i, ctx),
            VariantAction::Rename(id) => {
                // Opening a box COMMITS whichever one was open first — the
                // mask panel's cross-commit rule, made structural by keying on
                // the card's id (R24-3).
                self.commit_variant_name_buf();
                if let Some(photo) = self.src_path.clone() {
                    let cur = self
                        .variants
                        .iter()
                        .find(|v| v.id == id)
                        .and_then(|v| v.name.clone())
                        .unwrap_or_default();
                    self.variant_name_buf = Some((photo, id, cur.clone(), cur));
                }
            }
            // The buttons are already disabled while busy; the second read is
            // defence in depth against a future caller path, at the cost of
            // one bool. (`save_version` is the only arm that writes a file
            // straight from the live canvas.)
            VariantAction::SaveVersion => {
                if !self.busy {
                    self.save_version();
                }
            }
        }
    }

    /// Flush every typed-but-uncommitted NAME box — masks, versions, variant
    /// cards (U10; the N+1 boundary rule).
    ///
    /// ONE owner on purpose: ELEVEN production boundaries each hand-copying
    /// the growing list is how a box silently stops being flushed the day a
    /// third kind of name appears (R24-2 added the second by copying, R24-3
    /// the third). Every entry point that persists, navigates, snapshots or
    /// quits calls THIS; the "+1" is each box's own lost-focus commit — three
    /// of those, one per box, in `panels/develop.rs`. (Counts re-verified at
    /// the R24 round-end review; the doc had said ten.)
    pub(crate) fn commit_pending_names(&mut self) {
        self.commit_mask_name_buf();
        self.commit_version_name_buf();
        self.commit_variant_name_buf();
    }

    /// Every crop_mode flip goes through here (L13-1): `pan` is stored in
    /// the CURRENT window's coordinates — the committed crop normally, the
    /// full frame while the crop tool is open (`view_uv`) — so the VALUE
    /// must be rebased when the window changes. Left alone, entering the
    /// tool reinterpreted a crop-relative pan as full-frame and the
    /// viewport landed outside the crop box at higher zoom.
    pub(crate) fn set_crop_mode(&mut self, on: bool) {
        if self.crop_mode == on {
            return;
        }
        if let Some(c) = &self.recipe.crop {
            let (l, t) = (c.left.min(c.right), c.top.min(c.bottom));
            let (w, h) =
                ((c.right - c.left).abs().max(1e-6), (c.bottom - c.top).abs().max(1e-6));
            self.pan = if on {
                // crop-window coords → full-frame coords
                egui::vec2(l + self.pan.x * w, t + self.pan.y * h)
            } else {
                // full-frame coords → crop-window coords
                egui::vec2((self.pan.x - l) / w, (self.pan.y - t) / h)
            };
            // view_uv re-clamps against zoom each frame; keep it sane here.
            self.pan = egui::vec2(self.pan.x.clamp(0.0, 1.0), self.pan.y.clamp(0.0, 1.0));
        }
        self.crop_mode = on;
    }

    /// Recipe snapshot path for version `n` — `v<n>.recipe.json` in the photo's
    /// central develop dir (gap batch G, ≈ Lightroom virtual copies: cheap
    /// parametric versions, never touching the library or the working
    /// `recipe.json`).
    pub(crate) fn version_path(src: &std::path::Path, n: u32) -> PathBuf {
        autoshade::store::version_target(src, n)
    }

    /// Re-point every stored mask index (selection, colour-range sampler,
    /// redraw target) after the mask list changed shape — delete, drag-drop
    /// reorder, ⬆/⬇ swap. One place, so an index-carrying tool cannot be
    /// forgotten: a dangling index used to make the range sampler write into
    /// whatever mask slid under it.
    pub(crate) fn remap_mask_indices(&mut self, f: impl Fn(usize) -> Option<usize>) {
        let sel_before = self.sel_mask;
        self.sel_mask = self.sel_mask.and_then(&f);
        // Component selection is meaningful only while the SAME mask stays
        // selected under the same index-space; a moved/vanished mask drops it
        // (its component list travelled with the mask, but every canvas tool
        // re-derives from sel_mask — a stale pair here was the same class of
        // bug as the dangling range sampler).
        if self.sel_mask != sel_before || self.sel_mask.is_none() {
            self.sel_component = None;
        }
        self.range_picking = self.range_picking.and_then(&f);
        self.placing_mask = self.placing_mask.take().and_then(|(k, t)| match t {
            PlaceTarget::NewMask => Some((k, PlaceTarget::NewMask)),
            // A vanished redraw target degrades to a NEW mask placement (the
            // pre-v0.22 `Option<usize>` behaviour, kept); a vanished
            // component target must NOT — appending a component to nothing
            // has no sensible fallback, so the arm disarms.
            // The part index rides along: a mask's components travel with it.
            PlaceTarget::Redraw(i, part) => {
                Some((k, f(i).map_or(PlaceTarget::NewMask, |j| PlaceTarget::Redraw(j, part))))
            }
            PlaceTarget::Component(i, mode) => {
                f(i).map(|j| (k, PlaceTarget::Component(j, mode)))
            }
        });
        // The pending-rename buffer is index-carrying too: after a delete /
        // reorder its seed-guard (name-at-seed must still match) correctly
        // refused to cross-commit — but the SAME mask at its new index then
        // failed the match as well, and the typed rename silently died.
        self.mask_name_buf =
            self.mask_name_buf.take().and_then(|(j, o, b)| Some((f(j)?, o, b)));
        // The mask-brush session carries its TARGET index: 「Apply」 bakes the
        // stroke into `mask_brush.0`, so after a delete/reorder it painted
        // whatever mask slid under the stale slot — the dangling-range-sampler
        // class again, writing pixel weights instead of range bounds. A moved
        // target follows its mask; a vanished one ends the session exactly
        // like Esc (gray buffer AND paint canvas — see disarm_tools: fill/heal
        // would inherit the strokes as a phantom retouch selection). Not a
        // new-mask fallback: that would resurrect a just-deleted mask.
        if let Some((target, erase)) = self.mask_brush {
            match target.map(&f) {
                None => self.mask_brush = Some((None, erase)),
                Some(Some(j)) => self.mask_brush = Some((Some(j), erase)),
                Some(None) => {
                    self.end_mask_brush();
                }
            }
        }
    }

    /// Rescan the photo's develop dir for version snapshots (cached in
    /// `self.versions`; called on photo open and after saving a version — NOT
    /// every frame). The advisory name/provenance sidecar is read in the same
    /// pass and RESTRICTED to numbers that are actually listed: a crash
    /// between a delete's sweep and its metadata drop can leave a record for
    /// a number nothing lists any more, and that record must never surface as
    /// a phantom row (it can never be re-attached either — the number is
    /// burned in the deleted-version registry).
    pub(crate) fn refresh_versions(&mut self) {
        self.versions.clear();
        self.version_meta.clear();
        let Some(src) = self.src_path.as_deref() else { return };
        // ONE store query for the photo's whole edit-state list (R24-4
        // `store::list_edits`), which joins the version family with its
        // advisory metadata — including the listed-numbers-only restriction
        // this used to spell for itself. The VARIANT half is deliberately
        // dropped here: it describes the LAST SAVED strip, while
        // `self.variants` is the live one (pushes, deletes and renames that
        // have not been saved yet), and an editor must never renumber its own
        // cards from a stale record. For every non-GUI surface that half IS
        // the list.
        for e in autoshade::store::list_edits(src) {
            if let autoshade::store::EditStateKind::Version { n, from_kind, from_id, source } =
                e.state
            {
                self.versions.push(n);
                self.version_meta.insert(
                    n,
                    autoshade::store::VersionMetaEntry {
                        n,
                        name: e.name,
                        from_kind,
                        from_id,
                        origin: source,
                    },
                );
            }
        }
    }

    /// Does version metadata `m` name the given variant as its source
    /// (R24-2)? The ID is authoritative when both sides have one — a card
    /// renamed or re-kinded since the snapshot still matches. KIND is the
    /// fallback for a record written before ids existed on this photo (or
    /// for a card whose own id was never recorded). A record with neither —
    /// or no record at all — is UNATTRIBUTED and matches nothing: the filter
    /// is "only this variant", and quietly including everything unknown
    /// would make it a checkbox that does not filter.
    pub(crate) fn version_is_from(
        m: Option<&autoshade::store::VersionMetaEntry>,
        active_id: &str,
        active_kind: Option<VariantKind>,
    ) -> bool {
        let Some(m) = m else { return false };
        if let Some(id) = m.from_id.as_deref()
            && !active_id.is_empty()
        {
            return id == active_id;
        }
        match (m.from_kind.as_deref(), active_kind) {
            (Some(k), Some(ak)) => k == ak.store_str(),
            _ => false,
        }
    }

    /// Commit a pending version rename to ITS OWN photo and number — the
    /// version half of the `commit_mask_name_buf` rule (U10): a name still
    /// sitting in its TextEdit when the user hits Ctrl+S, clicks another
    /// photo or quits must reach the disk, not die with the buffer. Keyed by
    /// (photo, number), both captured at seed time, so a boundary that has
    /// already re-pointed `src_path` cannot rename the incoming photo's v1.
    /// The write is advisory: a failure is disclosed and the buffer is left
    /// alone so the next boundary retries.
    pub(crate) fn commit_version_name_buf(&mut self) {
        let Some((photo, n, seed, buf)) = self.version_name_buf.clone() else { return };
        if buf == seed {
            return;
        }
        // NoWait wrapper around the store's own Wait lock (the delete_version
        // rule): a develop held by another process must report here, never
        // freeze the UI thread on a name.
        match autoshade::store::with_develop_lock(
            &photo,
            autoshade::store::DevelopLockMode::NoWait,
            || autoshade::store::set_version_name(&photo, n, Some(buf.as_str())),
        ) {
            Ok(()) => {
                let named = Some(buf.trim().to_string()).filter(|s| !s.is_empty());
                // Re-seed rather than clear: the row is very likely still on
                // screen, and a SECOND rename in the same row has to compare
                // against what we just wrote, not the original.
                self.version_name_buf = Some((photo.clone(), n, buf.clone(), buf));
                if self.src_path.as_deref() == Some(photo.as_path()) {
                    self.version_meta
                        .entry(n)
                        .or_insert_with(|| autoshade::store::VersionMetaEntry {
                            n,
                            ..Default::default()
                        })
                        .name = named;
                }
            }
            Err(e) => {
                self.persist_postponed(&e, "Renaming v{n} failed: {err}", &[("n", &n.to_string())]);
            }
        }
    }

    /// Save the CURRENT develop as the next numbered version snapshot.
    pub(crate) fn save_version(&mut self) {
        // A typed-but-uncommitted name belongs in the snapshot — every
        // persistence entry point flushes all of them (the U10 rule; L27).
        self.commit_pending_names();
        // The immutability rule's boundary discipline: an edit the frame
        // hook has not moved yet forks NOW, so the snapshot is attributed
        // to the ✎ card that holds it.
        self.fork_edited_card();
        let lang = self.lang;
        // The pristine ✨ card has no develop to snapshot — its recipe is
        // neutral by the immutability rule, so "＋ Save as version" would
        // store an empty recipe that restores to nothing (R24-2). An ✎ card
        // does: its develop over the AI pixels is what the snapshot holds
        // (stripped of calibration like every snapshot taken on AI pixels,
        // and re-stamped if it ever lands on the negative — R24-3).
        if self.active_variant().is_some_and(|v| v.kind == VariantKind::Generated) {
            let t = tr(
                lang,
                "A pristine ✨ AI generated card has no adjustments to save as a version — move a slider to start an ✎ Edited AI image card, or run 「Reverse-fit」",
            );
            self.status = t.into();
            self.toast(ToastKind::Error, t);
            return;
        }
        let Some(src) = self.src_path.clone() else { return };
        // Attribution for the record below, read before the lock closure
        // borrows `self`: which card this snapshot is a picture OF (R24-2).
        let from_kind = self.active_variant().map(|v| v.kind.store_str().to_string());
        let from_id = self.active_variant().and_then(|v| variant_id_field(&v.id));
        // ONE NoWait lock across claim → raster freeze → recipe write:
        // another process's delete_version sweeping the just-claimed slot
        // mid-snapshot is a real interleave — and this is a foreground
        // button, so busy must report, not hang the UI.
        let locked = autoshade::store::with_develop_lock(
            &src,
            autoshade::store::DevelopLockMode::NoWait,
            || -> std::io::Result<()> {
        // ATOMICALLY reserved number (store::claim_version): disk-list+1
        // raced the auto-backup (and the web/CLI) to the same N — the later
        // publish silently replaced the earlier snapshot.
        let (n, vpath) = match autoshade::store::claim_version(&src) {
            Ok(v) => v,
            Err(e) => {
                let t = trf(lang, "Save version failed: {err}", &[("err", &e.to_string())]);
                self.status = t.clone();
                self.toast(ToastKind::Error, t);
                return Ok(());
            }
        };
        // Freeze referenced rasters under THIS version (the backup gate's
        // pair): a version whose recipe pointed at another version's frozen
        // raster (load v3 → save as v4) broke the moment v3 was deleted.
        let dev = autoshade::store::develop_dir(&src);
        let mut snap = self.recipe.clone();
        if let Err(e) = autoshade::store::snapshot_rasters(&mut snap, &dev, n) {
            let _ = std::fs::remove_file(&vpath); // release the claim
            let t = trf(lang, "Save version failed: {err}", &[("err", &e.to_string())]);
            self.status = t.clone();
            self.toast(ToastKind::Error, t);
            return Ok(());
        }
        let res = autoshade::pipeline::write_recipe(&src, &snap, Some(vpath.clone()), autoshade::diag::stderr());
        if res.is_err() {
            // Release the claimed slot AND this call's frozen rasters — an
            // empty version must not pollute the list after a failed write.
            autoshade::store::rollback_frozen_rasters(&dev, n);
            let _ = std::fs::remove_file(&vpath);
        }
        match res {
            Ok(p) => {
                // Provenance BEFORE the rescan, so the fresh row already
                // carries「· 来自 …」. Best-effort by contract (R24-2): the
                // snapshot is on disk and complete — an advisory record that
                // could not be written must not turn a successful save into a
                // failure, it only leaves the version unattributed. The
                // develop lock is already held (reentrant).
                let _ = autoshade::store::record_version_meta(
                    &src,
                    &autoshade::store::VersionMetaEntry {
                        n,
                        name: None,
                        from_kind: from_kind.clone(),
                        from_id: from_id.clone(),
                        origin: Some(autoshade::store::VERSION_ORIGIN_USER.to_string()),
                    },
                );
                self.refresh_versions();
                self.status = trf(
                    lang,
                    "Version v{n} saved → {path}",
                    &[("n", &n.to_string()), ("path", &p.display().to_string())],
                );
            }
            Err(e) => {
                let t = trf(lang, "Save version failed: {err}", &[("err", &e.to_string())]);
                self.status = t.clone();
                self.toast(ToastKind::Error, t);
            }
        }
                Ok(())
            },
        );
        if let Err(e) = locked {
            self.persist_postponed(&e, "Save version failed: {err}", &[]);
        }
    }

    /// Load version `n` as the working recipe (one undo step, like AI Analyze).
    pub(crate) fn load_version(&mut self, n: u32) {
        let lang = self.lang;
        let Some(src) = self.src_path.clone() else { return };
        let p = Self::version_path(&src, n);
        // ONE NoWait lock across the whole snapshot read: the version file,
        // the mask re-anchor probes and the raster detach copies are separate
        // file touches, and delete_version sweeps v<N>.* rasters FIRST and
        // removes the recipe LAST — an unlocked load could parse a recipe
        // whose rasters were already swept and the next Ctrl+S then persists
        // dangling paths. Foreground button ⇒ NoWait (the save_version rule);
        // a busy develop reports and leaves the canvas untouched. The clamp
        // toast and the pre-era repair (a seconds-long RAW decode) run
        // OUTSIDE the lock — the read-under-lock / decide-outside split
        // read_saved_develop already draws.
        let locked = autoshade::store::with_develop_lock(
            &src,
            autoshade::store::DevelopLockMode::NoWait,
            || -> std::io::Result<anyhow::Result<(EditRecipe, autoshade::recipe::ClampSummary)>> {
                Ok((|| {
                    // A stale UI row can still name a half-deleted version:
                    // complete pending recovery (killed deletes included)
                    // under OUR lock before reading — reentrant, so this
                    // costs no second kernel acquisition (L03).
                    let _ = autoshade::store::recover_orphan_baks(&src);
                    let s =
                        autoshade::store::read_text_capped(&p, autoshade::store::MAX_STORE_JSON)?;
                    let mut r = serde_json::from_str::<EditRecipe>(&s)?;
                    // A snapshot an older build took states its masks' Temp
                    // and Tint on that build's scale (2026-11-19): carried
                    // over here, where the file is read, like the working
                    // recipe's on open. The snapshot file is not rewritten.
                    autoshade::pipeline::convert_legacy_masks(&src, &mut r);
                    let dropped = r.clamp();
                    // Snapshots name their rasters by bare file name, like
                    // the working recipe — re-anchor them to the develop dir.
                    if let Some(base) = p.parent() {
                        autoshade::store::resolve_mask_paths(&mut r, base);
                    }
                    // Then DETACH from the snapshot: the frozen v<N>.*.png
                    // files belong to that version and `delete_version`
                    // sweeps them, so a canvas pointing at them lost its
                    // masks the moment the user deleted the version it was
                    // loaded from — and the next save persisted the dangling
                    // path. The loaded state gets its own claimed copies.
                    autoshade::store::detach_rasters(&src, &mut r, "mask-restored");
                    Ok((r, dropped))
                })())
            },
        );
        let outcome = match locked {
            Ok(inner) => inner,
            Err(e) => {
                // The uniform busy/IO mapper every foreground compound uses.
                return self.persist_postponed(
                    &e,
                    "Load v{n} failed: {err}",
                    &[("n", &n.to_string())],
                );
            }
        };
        match outcome {
            Ok((mut r, dropped)) => {
                if !dropped.is_empty() {
                    // Same W20 disclosure as the open restore: a snapshot
                    // past the caps loads minus edits, never silently —
                    // and every loss kind, like the open toast.
                    self.clamp_toasts(lang, false, &dropped);
                }
                // A Generated variant's pixels already carry the camera look
                // AND the lens corrections — a source-based snapshot's
                // calibration would cook both twice (same strip rule as the
                // open-restore and Analyze paths).
                // BOTH directions of the calibration rule, through their one
                // owner (R24-3 `reconcile_snapshot_calibration`): stripped
                // onto a pixel-state card, and — the direction nothing
                // covered — re-stamped when a snapshot taken OFF one lands on
                // the negative with no camera base look at all. The photo's
                // estimate is a RAW decode, so it is paid lazily, inside the
                // branch that needs it.
                let restamped = reconcile_snapshot_calibration(
                    &mut r,
                    self.active_on_ai_pixels(),
                    || {
                        let (k, t) = autoshade::pipeline::fresh_as_shot_wb(&src);
                        (
                            autoshade::pipeline::fresh_canvas_start(&src, &autoshade::diag::photo(&src)),
                            autoshade::pipeline::fresh_lens_profile(&src),
                            k.zip(t),
                        )
                    },
                );
                // A version snapshot is a saved recipe like any other, and
                // it predates the era stamp by definition — loading one put
                // an unrepaired washed curve straight onto the canvas and
                // into everything exported from it. AFTER the generated
                // strip: a generated canvas keeps no base curve, so there is
                // nothing to repair (paying the estimate just to discard it,
                // and disclosing a re-estimate the strip then deleted, were
                // both wrong). The note rides the SAME status write as the
                // load announcement — a separate earlier write was replaced
                // one statement later, so the promised disclosure never
                // survived to a single rendered frame.
                let relook =
                    autoshade::pipeline::repair_pre_era_base_curve(&src, &mut r).is_some();
                // …and the coordinate frame, for the same reason and from the
                // same file: a `v<N>.recipe.json` written before v0.30.0 holds
                // its crop and masks in the SENSOR frame of a rotated RAW.
                // Ungated by the generated strip above (a pixel-state card
                // still has geometry) and toasted rather than folded into the
                // status line, so the raster caveat has room.
                let reframe = autoshade::pipeline::migrate_recipe_coord_frame(&src, &mut r);
                self.recipe = r;
                // Read from disk: "Keep skin natural" is decided afresh for
                // this card (`panels/portrait.rs`) — opening never changes a
                // value.
                self.decide_keep_skin_for_card();
                self.resync_recipe_display();
                self.dirty = true;
                // A snapshot loaded onto the pristine ✨ card is an edit like
                // any other: it lands on a new ✎ card (the immutability rule),
                // and the load announcement below names that card's canvas.
                self.fork_edited_card();
                let loaded = trf(lang, "Loaded version v{n} — Ctrl+Z returns to before the load", &[("n", &n.to_string())]);
                if restamped {
                    // Said out loud, in the same channel the other
                    // calibration correction uses: the snapshot on disk holds
                    // no camera base look, and the canvas now does.
                    self.toast(
                        ToastKind::Success,
                        tr(
                            lang,
                            "this version was saved on a generated variant, whose look lives in its pixels — the photo's own camera base look was applied so it renders on the negative",
                        )
                        .to_string(),
                    );
                }
                match reframe {
                    Ok(Some(c)) => self.toast(ToastKind::Success, coord_migration_sentence(lang, c)),
                    // Said as an error: the snapshot loaded, but its geometry
                    // is off the picture until the raster can be re-written.
                    Err(e) => self.toast(
                        ToastKind::Error,
                        coord_migration_failure_sentence(lang, &e.to_string()),
                    ),
                    Ok(None) => {}
                }
                self.status = if relook {
                    // The GUI's OWN sentence, localized: the engine note is
                    // English prose meant for the CLI/HTTP surfaces, and
                    // embedding it verbatim put raw English into a localized
                    // status line.
                    format!(
                        "{loaded} — {}",
                        tr(
                            lang,
                            "camera base look re-estimated — this photo was saved by an earlier version, whose estimate of the camera's tone this version replaces",
                        )
                    )
                } else {
                    loaded
                };
            }
            Err(e) => {
                let t = trf(
                    lang,
                    "Load v{n} failed: {err}",
                    &[("n", &n.to_string()), ("err", &e.to_string())],
                );
                self.status = t.clone();
                self.toast(ToastKind::Error, t);
            }
        }
    }

    /// Open one of the gallery photos by index (keeps the thumbnail highlighted).
    pub(crate) fn open_gallery_index(&mut self, idx: usize) {
        if self.busy {
            return;
        }
        let Some(path) = self.gallery.get(idx).cloned() else { return };
        self.selected = Some(idx);
        self.open_path(path);
    }

    /// Scan `dir` (recursively) for sources off the UI thread and replace the
    /// gallery — folders can hold thousands of RAWs, so this never blocks paint.
    pub(crate) fn open_folder(&mut self, dir: PathBuf) {
        if self.busy {
            return;
        }
        let lang = self.lang;
        self.busy = true;
        self.status = trf(lang, "scanning {path} …", &[("path", &dir.display().to_string())]);
        self.spawn_worker(
            move || {
                let res = autoshade::pipeline::find_sources_counted(&dir)
                    .map(|(list, skipped)| (dir, list, skipped));
                Msg::Folder(Box::new(res))
            },
            |e| Msg::Folder(Box::new(Err(e))),
        );
    }

    /// The live working state as an [`UndoStep`]: current recipe + the active
    /// variant's pixel identity. Arc/path clones only — never pixel copies.
    pub(crate) fn current_step(&self) -> UndoStep {
        UndoStep {
            recipe: self.recipe.clone(),
            base: self.active_variant().and_then(|v| v.base.clone()),
            origin: self.active_variant().and_then(|v| v.origin.clone()),
            keep_skin: self.skin_switch(),
        }
    }

    /// Reset undo history — call when a brand-new photo opens, when the active
    /// variant changes (you can't undo across either), or when a photo GOES
    /// AWAY: a failed fresh open leaves no canvas for its steps to apply to,
    /// and an undo there restored one that no longer existed. `committed`
    /// becomes the current head — with no photo open that is the empty step,
    /// which is exactly what stops the next settled frame pushing a phantom.
    pub(crate) fn reset_history(&mut self) {
        self.committed = self.current_step();
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Commit the current state as one undo step RIGHT NOW (when it differs
    /// from the head). Used directly by programmatic pixel swaps (the retouch
    /// bake-in): waiting for `commit_if_settled` left a one-frame window where
    /// a same-frame Ctrl+Z saw only the older history and undid a recipe step
    /// while keeping the freshly retouched pixels installed.
    pub(crate) fn commit_now(&mut self) {
        let cur = self.current_step();
        if cur.recipe != self.committed.recipe || !cur.same_pixels(&self.committed) {
            self.undo_stack.push(std::mem::replace(&mut self.committed, cur));
            if self.undo_stack.len() > 100 {
                self.undo_stack.remove(0); // cap history memory
            }
            self.redo_stack.clear();
        } else {
            // A flip of the skin switch that changed no value belongs to the
            // step on screen, so a later undo/redo hands it back as set.
            self.committed.keep_skin = cur.keep_skin;
        }
    }

    /// Commit the current state as ONE undo step once the edit gesture settles
    /// (pointer released) — dragging a slider is one step, not one per frame.
    /// Programmatic edits (Analyze, Reset) land here on the next frame.
    pub(crate) fn commit_if_settled(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.pointer.any_down()) {
            self.commit_now();
        }
    }

    /// Recipe replaced wholesale (undo/redo/Reset/version load/AI apply): the
    /// derived display state must follow, or the panel keeps showing an AI
    /// rationale / verdict that describes a recipe no longer on screen — and
    /// an ARMED index-carrying tool (range sampler, ↻ Redraw) would fire into
    /// whatever mask now happens to sit at its remembered index.
    /// One tool at a time on the canvas — the SINGLE owner of the disarm
    /// list. Ten arming sites used to hand-copy these assignments, and the
    /// comments at two of them record real bugs born from copies drifting;
    /// every arming site now calls this before setting its own flag.
    /// Transient gesture anchors die with the tools: a stale place_start or
    /// crop_drag used to hijack the next drag. clone_src (the sampled source
    /// pin) deliberately survives — samples stay for resuming, like paint.
    pub(crate) fn disarm_tools(&mut self) {
        self.set_crop_mode(false);
        self.paint_mode = false;
        self.clone_mode = false;
        self.wb_picking = false;
        self.range_picking = None;
        self.point_color_picking = false;
        self.lens_focus_picking = false;
        self.plugins.picking = None;
        self.plugins.placing = None;
        self.end_peek();
        self.placing_mask = None;
        self.place_start = None;
        self.crop_drag = None;
        self.mask_drag = None;
        self.paint_last = None;
        self.end_mask_brush();
        // A preset change armed for the crop tool must die with it — the
        // flag survived Esc / Done / a hold-B detour and rewrote the box as
        // a surprise on the next crop entry (CX5-4).
        self.crop_aspect_pending = false;
    }

    /// End a live mask-brush session (the Esc teardown, extracted from
    /// `disarm_tools` so the three former hand-copies stay one owner):
    /// strokes live in the canvas + gray buffer only until 「Apply」 bakes
    /// them into a claimed raster, so dropping both IS the cancel. The
    /// canvas is cleared too — fill/heal would otherwise inherit the
    /// brush-mask strokes as a phantom retouch selection. Returns whether a
    /// session was actually live, so a caller whose teardown is NOT
    /// user-initiated can disclose the discarded strokes.
    pub(crate) fn end_mask_brush(&mut self) -> bool {
        self.plugins.brush = None;
        if self.mask_brush.take().is_some() {
            self.mask_brush_gray = None;
            self.paint_mode = false;
            self.clear_mask();
            // The owner's area the session displaced comes back (2026-09-27).
            self.unstash_owner_area();
            true
        } else {
            false
        }
    }

    /// Selection moved: every INDEX-ARMED tool whose target is no longer
    /// the selected mask dies with it — `remap_mask_indices`' twin (that
    /// one covers list SHAPE changes; this one covers which row is live).
    /// ↻ Redraw / add-component are the silent pair: their arming buttons
    /// live inside the selected-mask block and the canvas hint discards the
    /// PlaceTarget, so an armed Redraw(j) reads exactly like a fresh
    /// gradient and the next drag rewrites mask j while the user is looking
    /// at another row. A `NewMask` placement and the non-mask tools (crop,
    /// WB picker, clone) are deliberately spared — they are not bound to a
    /// selection. Returns whether a BRUSH session died (its strokes are
    /// user paint), for the caller's disclosure.
    pub(crate) fn disarm_selection_bound_tools(&mut self, keep: Option<usize>) -> bool {
        if matches!(
            self.placing_mask,
            Some((_, PlaceTarget::Redraw(j, _) | PlaceTarget::Component(j, _))) if Some(j) != keep
        ) {
            self.placing_mask = None;
            self.place_start = None;
        }
        // The colour sampler drops unconditionally — its 💧 label lives on
        // the row that was just left (the first fix of this class).
        self.range_picking = None;
        if matches!(self.mask_brush, Some((Some(j), _)) if Some(j) != keep) {
            return self.end_mask_brush();
        }
        false
    }

    /// Any canvas tool armed? (the once-hand-written OR list)
    pub(crate) fn tool_armed(&self) -> bool {
        self.crop_mode
            || self.paint_mode
            || self.clone_mode
            || self.wb_picking
            || self.range_picking.is_some()
            || self.point_color_picking
            || self.plugins.picking.is_some()
            || self.plugins.placing.is_some()
            || self.placing_mask.is_some()
    }

    /// Commit a pending mask-rename buffer to its own mask (the same
    /// seed-guard the panel's row-switch commit uses: only while that mask's
    /// name still equals the seed-time snapshot). Focus-independent Ctrl+S
    /// runs while the TextEdit still holds focus — without this it saved the
    /// old name and the advanced baseline dropped the rename.
    pub(crate) fn commit_mask_name_buf(&mut self) {
        if let Some((j, orig, buf)) = self.mask_name_buf.clone()
            && let Some(prev) = self.recipe.masks.get_mut(j)
            && prev.name == orig
            && buf != orig
        {
            prev.name = buf.clone();
            // Re-seed so the panel's own lost-focus commit stays a no-op.
            self.mask_name_buf = Some((j, buf.clone(), buf));
        }
    }

    pub(crate) fn resync_recipe_display(&mut self) {
        self.rationale = self.recipe.rationale.clone();
        // Typed notes described the PREVIOUS rationale — a swap without a
        // clear would render a stale zh text over a different develop. The
        // landings that produce fresh notes install them AFTER this call.
        self.rationale_notes.clear();
        self.verdict = None;
        // A wholesale recipe swap (undo/redo/Reset/version load/AI apply)
        // disarms EVERY canvas tool — an armed index-carrying tool would fire
        // into whatever now sits at its remembered index, and a live
        // crop/rotate drag would re-apply its stale start angle over the
        // freshly restored recipe on the very next drag frame.
        self.disarm_tools();
        self.mask_name_buf = None; // stale (index, text) must not cross-commit
        // A curve-point drag in flight when the recipe is swapped (Ctrl+Z
        // mid-drag) kept mutating point i of the RESTORED curve on the next
        // drag frame (M17).
        self.curve_drag = None;
        // A wholesale recipe swap can shrink the mask list — an out-of-range
        // selection must not linger (every consumer bounds-checks, but the
        // panel would silently deselect anyway; do it deterministically).
        // Same-index-different-mask after undo is a known cosmetic residue —
        // mask identity isn't tracked across history steps.
        self.sel_mask = self.sel_mask.filter(|&i| i < self.recipe.masks.len());
        // The component selection rides on the mask's OWN list, which the
        // swap can also reshape — same deterministic bound.
        self.sel_component = self.sel_component.filter(|&c| {
            self.sel_mask
                .and_then(|i| self.recipe.masks.get(i))
                .is_some_and(|m| c < m.components.len())
        });
        // The develop that landed has ANOTHER layer in focus than the one it
        // replaced (a version, a paste, an import, an analysis): the bounds
        // above are not enough, the indices name another layer's masks. The
        // last committed step holds the outgoing one: a landing commits the
        // canvas it replaces, and a layer never moves without a commit. (A
        // history step is its own case: `apply_step`.)
        if self.recipe.layer_focus() != self.committed.recipe.layer_focus() {
            self.reset_layer_ui();
        }
    }

    /// Apply a history step: recipe always; the active variant's pixels only
    /// when the step's identity differs (so plain slider undos stay pixel-free
    /// and O(1)). A restored `base: None` reverts a retouched source variant
    /// to the shared source neutral.
    pub(crate) fn apply_step(&mut self, step: UndoStep, ctx: &egui::Context) {
        let pixels_differ = !step.same_pixels(&self.committed);
        // A step across a layer switch or a conversion puts another layer
        // under the panels (v1.19.4).
        let layer_moved = step.recipe.layer_focus() != self.recipe.layer_focus();
        let keep_skin = step.keep_skin;
        self.committed = step.clone();
        self.recipe = step.recipe;
        // The history is a READER too: a step recorded while the canvas was
        // washed reinstalls the pre-era pair on undo/redo — and the actor
        // that later promoted the canvas (Reset, Analyze, load_version,
        // Ctrl+S) cannot know which stack entries still hold it (the
        // save-time restamp covers only the pair IT replaced). Repairing on
        // the way back keeps every door to the canvas behind one rule.
        // Cost honesty: when the OPEN succeeded, the worker primed the
        // memo and this is a lookup. But washed steps enter history
        // precisely when the open-time estimate was an INABILITY — uncached
        // by design — so the first traversal here IS the retry point and
        // pays one estimate (the accepted class shared with load_active and
        // the open gate); its answer memoizes and the rest of the washed
        // history heals by lookup. Era-2 installs short-circuit before any
        // I/O; the Generated guard matches every other ordering site; and a
        // CROSS-PHOTO in-flight open is refused — src_path already points
        // at the INCOMING photo while this history belongs to the outgoing
        // one (the live-canvas override records the same hazard), so
        // repairing would estimate the WRONG photo onto this canvas. A
        // same-path preview-resolution re-decode (request AND fact: the
        // keep_recipe request verified against the recorded open_same_path)
        // keeps the pair coherent AND its keep arm preserves history —
        // refusing there made a washed install DURABLE, so it is admitted.
        // A same-path FRESH reopen is NOT: its rebuild discards this repair,
        // so admitting it bought a concurrent decode and a false success
        // toast. `committed` follows the heal, or the next commit_now would
        // push the washed head straight back onto the stack.
        //
        // DEFENCE IN DEPTH since the keyboard undo took the buttons' busy
        // gate: `open_in_flight` implies `busy` (open_path early-returns while
        // busy, sets both, and clears both in one handler), and undo/redo are
        // this fn's only callers — so no live caller reaches here mid-flight
        // any more. The gate stays because ungating the keyboard would
        // resurrect every scenario above, and the test drives it directly.
        if (!self.open_in_flight || (self.open_same_path && self.keep_recipe))
            && self.variants.get(self.active).is_none_or(|v| v.kind.is_source_based())
            && let Some(p) = self.src_path.clone()
            && autoshade::pipeline::repair_pre_era_base_curve(&p, &mut self.recipe).is_some()
        {
            self.committed.recipe = self.recipe.clone();
            if let Some(v) = self.variants.get_mut(self.active) {
                v.recipe = self.recipe.clone();
            }
            let lang = self.lang;
            self.toast(
                ToastKind::Success,
                tr(
                    lang,
                    "camera base look re-estimated — this photo was saved by an earlier version, whose estimate of the camera's tone this version replaces",
                )
                .to_string(),
            );
        }
        if pixels_differ {
            if let Some(v) = self.variants.get_mut(self.active) {
                v.base = step.base;
                v.origin = step.origin;
            }
            self.refresh_active_pixels(ctx);
            // The quietest door: undoing to a SUPERSEDED master installs a
            // raster the preference cannot re-decode (the resolution switch
            // repoints only the Arc the canvas held), and undo/redo wrote no
            // status at all — so the combo was left to imply the canvas had
            // followed it. BOTH directions: the redo back to a reachable
            // canvas has to retract the claim, or it stands there false.
            self.set_canvas_status("restored the canvas pixels");
        }
        self.dirty = true;
        self.resync_recipe_display();
        if layer_moved {
            self.reset_layer_ui();
        }
        // The skin switch comes back as the step had it; a step past the
        // skin limits is then put back as it was (Portraits).
        self.restore_skin_switch(keep_skin);
        self.release_skin_for_history();
    }

    /// Rebuild the pixel-derived per-variant state after the active variant's
    /// base changed under the same variant (retouch undo/redo): before pane,
    /// paint canvas, overlay reference and the retained frame all described
    /// the old raster. History is deliberately NOT touched here.
    pub(crate) fn refresh_active_pixels(&mut self, ctx: &egui::Context) {
        let Some(v) = self.variants.get(self.active) else { return };
        let base = v.base.clone().or_else(|| self.source_preview.clone());
        if let Some(base) = base {
            let (mw, mh) = base.dimensions();
            // Same rule as load_active: the canvas recipe's own curve serves
            // every variant (a Generated recipe's curve is empty by
            // construction; an InPlace master is neutral and needs it).
            let start = self.recipe.start_only();
            self.set_before(ctx, &base, &start);
            self.base_preview = Some(base);
            self.rebind_paint_canvas(mw, mh);
        }
        self.overlay_ref = None;
        self.overlay_stale = true;
        self.last_rgb = None;
    }

    /// The base plate under the canvas was REPLACED (a preview-resolution
    /// re-decode, a cold master landing, a retouch bake, a fresh open): the
    /// paint canvas is resized to it — and any live mask-brush session dies
    /// with the old plate, DISCLOSED. The session's weight buffer is
    /// dimension-locked to the plate it was armed on (`start_mask_brush`
    /// sizes both together), so a stroke stamped after the swap lands at
    /// the wrong coordinates in it — and the always-visible 「✓ Apply」 row
    /// would bake those misplaced weights into a durably-adopted raster. A
    /// variant switch already gets the teardown via `load_active`'s
    /// `disarm_tools`; the async landings never called it (L06#5). The
    /// toast lives HERE so no future plate-replacement door can forget it;
    /// a second rebind in the same landing finds no session and stays
    /// silent.
    pub(crate) fn rebind_paint_canvas(&mut self, w: u32, h: u32) {
        if self.end_mask_brush() {
            let t = tr(
                self.lang,
                "the mask-brush session ended — the canvas pixels underneath were replaced, so its strokes no longer line up",
            );
            self.toast(ToastKind::Error, t.to_string());
        }
        self.mask_paint = Some(image::RgbaImage::new(w, h));
        self.paint_mask_changed(Some(false));
        // The other tools' areas were in the old frame too.
        self.paint_store = Default::default();
        self.mask_tex = None;
        self.mask_dirty = false;
        self.paint_last = None;
    }

    /// May the photographer turn this photo right now? (Drives both the
    /// toolbar buttons' enabled state and the plate reconciler's own gate, so
    /// the two can never disagree about which photos rotate.)
    ///
    /// The one exclusion is BAKED PIXELS. A retouched/generated master is a
    /// raster on disk in the frame it was baked in, and this build has no way
    /// to record that a file was written before a turn — so turning the canvas
    /// under it would put the master back sideways on the next open, which is
    /// the silent-corruption shape the whole orientation chain exists to
    /// prevent. Rotate FIRST, bake after: the master is then written in the
    /// turned frame and everything agrees. The whole strip counts, not just
    /// the active card — an inactive variant's master is on disk exactly the
    /// same way. (Registered limitation, R27 A6.)
    ///
    /// An ARMED tool is excluded for a smaller reason: brush and retouch
    /// gestures bind screen coordinates to plate pixels mid-drag, and the
    /// plate is about to move under them.
    pub(crate) fn can_rotate(&self) -> bool {
        self.src_path.is_some()
            && self.base_preview.is_some()
            && !self.busy
            && !self.open_in_flight
            && !self.paint_mode
            && self.region.is_none()
            && self.variants.iter().all(|v| v.base.is_none() && v.origin.is_none())
            // A fill layer is pixels in the frame it was made in, like a
            // baked master (2026-10-01): the live card and every stored one.
            && self.recipe.pixel_layers.is_empty()
            && self.variants.iter().all(|v| v.recipe.pixel_layers.is_empty())
            // …and so is a lens blur's depth map (2026-10-13): estimated in
            // the frame the photo had, its texels would not follow a turn.
            && self.recipe.lens_blur.is_none()
            && self.variants.iter().all(|v| v.recipe.lens_blur.is_none())
    }

    /// Turn the open photo by `delta` clockwise quarter turns — ONE undo step,
    /// the whole develop moving together ([`autoshade::pipeline::rotate_recipe`]
    /// owns geometry + raster masks + the turn count).
    ///
    /// The plates are NOT turned here: `sync_base_turns` sees the changed
    /// `recipe.quarter_turns` on the next frame and moves them, which is the
    /// same path an UNDO of this action takes. One mover, so the two
    /// directions cannot drift.
    pub(crate) fn rotate_photo(&mut self, delta: u8, ctx: &egui::Context) {
        if !self.can_rotate() {
            return;
        }
        let Some(src) = self.src_path.clone() else { return };
        let lang = self.lang;
        // The step BEFORE the turn, so one Ctrl+Z puts it back (7.7).
        self.commit_now();
        let mut next = self.recipe.clone();
        match autoshade::pipeline::rotate_recipe(&mut next, &src, delta) {
            Ok(_) => {
                self.recipe = next;
                self.dirty = true;
                self.sync_base_turns(ctx);
                self.resync_recipe_display();
                // …and SEAL it, rather than waiting for `commit_if_settled`
                // on the next frame: a click is already a settled gesture, and
                // the one-frame window let a same-frame Ctrl+Z undo the step
                // BEFORE this one (the hazard `commit_now`'s own doc records).
                self.commit_now();
            }
            Err(e) => {
                // All-or-nothing (see `rotate_recipe`): the recipe is the
                // untouched clone, so nothing moved and nothing needs undoing.
                // The sentence below covers the DISK too since R28 Batch-3 3b —
                // a failed turn used to leave one orphan PNG per attempt in the
                // develop dir while this toast said nothing was changed.
                let t = trf(
                    lang,
                    "could not turn this photo: {err} — nothing was changed",
                    &[("err", &e.to_string())],
                );
                self.toast(ToastKind::Error, t);
            }
        }
    }

    /// Bring the base plates into the frame `recipe.quarter_turns` asks for.
    ///
    /// Called once per frame (`app.rs` update) rather than from each of the
    /// eight places that can change the turn — undo, redo, a variant switch, a
    /// version load, a paste, the rotate buttons. `image`'s rotate is
    /// LOSSLESS and the plate is preview-sized, and the common case is a `u8`
    /// comparison that returns immediately.
    ///
    /// Turning the PIXELS rather than teaching the canvas a rotation is
    /// deliberate, and it is the same decision `render_to_image_in` makes:
    /// every screen↔frame mapping downstream (`view_norm_to_orig`, the crop
    /// handles, the paint canvas, the coverage overlay, the retouch region)
    /// is defined against the plate, so one turn here moves all of them and
    /// none of them needs to know.
    pub(crate) fn sync_base_turns(&mut self, ctx: &egui::Context) {
        let want = self.recipe.quarter_turns % 4;
        let delta = (want + 4 - self.base_turns % 4) % 4;
        if delta == 0 {
            return;
        }
        // A baked master is on disk in its own frame; `can_rotate` refuses to
        // create a delta over one, and this is the same gate seen from the
        // other side. Every master is written in the EXIF frame (the pixel
        // doors refuse a turned photo — `refuse_pixel_work_on_a_turned_photo`),
        // so what this branch protects is the per-variant `v.base` plate,
        // whose frame nothing tracks: turning the previews under it would
        // put the canvas and the cards in two frames.
        if self.variants.iter().any(|v| v.base.is_some() || v.origin.is_some()) {
            self.base_turns = want;
            return;
        }
        let turn = |p: &Arc<image::DynamicImage>| {
            Arc::new(autoshade::render::turn_image((**p).clone(), delta))
        };
        self.source_preview = self.source_preview.as_ref().map(&turn);
        self.base_preview = self.base_preview.as_ref().map(&turn);
        self.base_turns = want;
        // Everything derived from the plate's frame. The Before texture is
        // rebuilt here rather than invalidated: `set_before` is the only
        // writer, and leaving a stale one on screen for a frame is the
        // sideways-preview bug in miniature. The paint canvas is REBOUND
        // (`refresh_active_pixels`'s rule for a replaced plate): its buffer
        // is dimension-locked to the plate and an odd turn transposes the
        // plate, so a canvas left W×H under an H×W plate put every later
        // brush stroke — and the fill/heal mask exported from it — at the
        // wrong coordinates. A live brush session dies with the old frame,
        // disclosed, exactly as at every other replacement door.
        if let Some(b) = self.base_preview.clone() {
            let start = self.recipe.start_only();
            self.set_before(ctx, &b, &start);
            let (mw, mh) = b.dimensions();
            self.rebind_paint_canvas(mw, mh);
        }
        self.overlay_ref = None;
        self.overlay_stale = true;
        self.last_rgb = None;
        self.mask_tex = None;
        self.mask_overlay_tex = None;
        self.overlay_key = None;
        self.dirty = true;
    }

    /// Go back one step; `false` when there is none to go to.
    pub(crate) fn undo(&mut self, ctx: &egui::Context) -> bool {
        self.walk_history(true, ctx)
    }

    /// Take back one undo; `false` when there is none to take back.
    pub(crate) fn redo(&mut self, ctx: &egui::Context) -> bool {
        self.walk_history(false, ctx)
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.entries_to_a_change(true).is_some()
    }

    pub(crate) fn can_redo(&self) -> bool {
        self.entries_to_a_change(false).is_some()
    }

    /// How many entries one undo (`back`) or redo walks; `None` when it has
    /// nowhere to go. One in a mode with the layer row, where a layer switch is
    /// a step like any other. In a mode without it (`Shell::draws_layer_row`)
    /// a switch made in another mode is nothing the user can see there, so the
    /// entries that show what the head shows are walked through with the one
    /// change behind them: one undo undoes one change.
    fn entries_to_a_change(&self, back: bool) -> Option<usize> {
        let stack = if back { &self.undo_stack } else { &self.redo_stack };
        if self.mode.shell().draws_layer_row() {
            return (!stack.is_empty()).then_some(1);
        }
        stack.iter().rev().position(|s| !s.shows_the_same(&self.committed)).map(|i| i + 1)
    }

    /// How many undos (`back`) or redos there are to make in this mode, by
    /// [`Self::entries_to_a_change`]'s rule.
    pub(crate) fn history_steps(&self, back: bool) -> usize {
        let stack = if back { &self.undo_stack } else { &self.redo_stack };
        if self.mode.shell().draws_layer_row() {
            return stack.len();
        }
        let (mut at, mut n) = (&self.committed, 0);
        for s in stack.iter().rev() {
            if !s.shows_the_same(at) {
                n += 1;
            }
            at = s;
        }
        n
    }

    fn walk_history(&mut self, back: bool, ctx: &egui::Context) -> bool {
        let Some(n) = self.entries_to_a_change(back) else { return false };
        for left in (0..n).rev() {
            let (from, to) = if back { (&mut self.undo_stack, &mut self.redo_stack) } else { (&mut self.redo_stack, &mut self.undo_stack) };
            let Some(step) = from.pop() else { return false };
            // The head itself, spelled the same (what turning the card to its
            // manual layer leaves under it): no step in any mode, so it is not
            // carried over. The head in its other spelling is the workspace's
            // layer switch, and stays one.
            if left > 0 && step.same_pixels(&self.committed) && step.recipe == self.committed.recipe {
                continue;
            }
            to.push(self.committed.clone());
            if left > 0 {
                self.committed = step;
            } else {
                self.apply_step(step, ctx);
            }
        }
        true
    }

    /// Reset = back to this photo's fresh-open look — the toolbar's Reset:
    /// sliders neutral on the photo's camera-matched base, the box cleared.
    /// One undo brings it back.
    ///
    /// On a two-layer card it resets the layer in FOCUS and the button says
    /// which (`reset_words`, v1.19.4): the manual layer goes neutral with the
    /// base and the card's own facts untouched, or the base layer takes the
    /// fresh-open look and the manual layer stays over it.
    pub(crate) fn reset_develop(&mut self) {
        if self.recipe.layer_focus() == autoshade::recipe::LayerFocus::Manual {
            self.recipe.clear_layer();
            self.reset_layer_ui();
            self.dirty = true;
            return;
        }
        let mut fresh = self.fresh_open_recipe();
        // Base focus: the manual layer is not what is being reset, so what its
        // numbers are measured from stays with it: the turn and the stamps its
        // masks' places and Temp are stated in, and the white its own Temp
        // moves from (a card saved before the anchor has none, and today's
        // under that Temp would be another colour).
        if let Some(manual) = self.recipe.manual_layer.take() {
            let was = &self.recipe;
            (fresh.quarter_turns, fresh.coord_era, fresh.mask_wb_era) = (was.quarter_turns, was.coord_era, was.mask_wb_era);
            if manual.temperature_k.is_some() {
                (fresh.as_shot_k, fresh.as_shot_tint) = (was.as_shot_k, was.as_shot_tint);
            }
            fresh.manual_layer = Some(manual);
        }
        self.install_reset(fresh);
    }

    /// The whole card back to the photo as it opened, both layers of a
    /// two-layer card with it: the Workshop's `reset`, whose planner promises
    /// just that and whose user has no layer to name. One undo brings it back.
    pub(crate) fn reset_whole_develop(&mut self) {
        let fresh = self.fresh_open_recipe();
        self.install_reset(fresh);
    }

    fn install_reset(&mut self, fresh: EditRecipe) {
        self.recipe = fresh;
        self.region = None;
        self.dirty = true;
        // The old AI rationale/verdict describe the recipe Reset
        // just discarded — showing them under neutral sliders lies.
        self.resync_recipe_display();
    }

    /// The develop this photo opens with when nothing is saved for it, for the
    /// kind of card on the canvas.
    fn fresh_open_recipe(&self) -> EditRecipe {
        // Reset = the fresh-open look: sliders neutral on this
        // photo's camera-matched base. RE-STAMP the open knots
        // rather than keeping the canvas curve — a legacy save
        // deliberately carries none, and preserving that emptiness
        // made Reset stay dark on every previously-edited photo.
        // Only a GENERATED variant keeps no curve (its pixels
        // carry the look); an InPlace retouch master is a NEUTRAL
        // develop that still needs the calibration on top —
        // stripping there turned Reset into "go dark".
        let generated = self.active_on_ai_pixels();
        // The fresh START (v1.17.0): the canvas profile and
        // Look, or the camera curve where they cannot render.
        let start =
            if generated { Default::default() } else { self.photo_start.clone() };
        // The lens profile is the same kind of calibration: Reset
        // re-stamps the photo's own (a Generated master's pixels
        // already carry the corrections — none re-applied).
        let lens_profile =
            if generated { Default::default() } else { self.photo_lens.clone() };
        // The as-shot anchor follows the SAME generated strip:
        // baked pixels carry their WB, so an absolute-Kelvin
        // claim over them would be false.
        let (as_shot_k, as_shot_tint) = match self.photo_as_shot {
            Some((k, t)) if !generated => (Some(k), Some(t)),
            _ => (None, None),
        };
        let mut fresh = EditRecipe {
            lens_profile,
            as_shot_k,
            as_shot_tint,
            ..EditRecipe::default()
        };
        let start: autoshade::pipeline::CanvasStart = start;
        start.stamp(&mut fresh);
        fresh
    }

    /// A modal layer is up — the quit confirm, the fit prompt or the .xmp
    /// question — and owns the keyboard and the pointer (D13).
    pub(crate) fn modal_up(&self) -> bool {
        self.confirm_quit || self.fit_prompt.is_some() || self.xmp_prompt.is_some()
    }

    /// Raise the fit prompt after a whole-frame reimagine landed and the strip
    /// switched to its ✨ card. Not over a running job (the answer could not
    /// start), not once the user said not to ask, not in a workspace without
    /// the fold the fit lives in (Normal's one-click sidebar), and not without
    /// the negative's preview [`Self::start_fit`] reads.
    pub(crate) fn offer_fit_prompt(&mut self, ctx: &egui::Context, divergence: f32) {
        if self.busy
            || !self.ask_fit_after_generate
            || self.mode.shell().one_click_sidebar
            // The Workshop asks through its own plan, and its planner decides
            // whether a fit follows a generation.
            || self.mode.shell().bench
            || self.source_preview.is_none()
        {
            return;
        }
        let Some(target) = self
            .active_variant()
            .filter(|v| v.kind == VariantKind::Generated && v.origin.is_some())
            .map(|v| v.id.clone())
        else {
            return;
        };
        // One question at a time: a newer generation takes the open one over
        // — the strip already stands on its card — and keeps what the user
        // picked in it.
        if let Some(p) = &mut self.fit_prompt {
            p.target = target;
            p.divergence = divergence;
            return;
        }
        // The ▣ original first (the user's wording: 默认原图), not Automatic,
        // which solves from a ◈ / ▦ master whenever the strip holds one.
        let from = self.original_index().map(|i| self.variants[i].id.clone()).filter(|id| !id.is_empty());
        self.fit_prompt = Some(FitPrompt { target, divergence, from, dont_ask: false });
        // The layer's Enter waits for "no widget focused" — surrendered now,
        // as the quit layer does when it opens.
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    /// The fit prompt (v1.17.0, user directive): after「AI generate」, ask
    /// whether to reverse-fit the new ✨ card, and from which negative. It
    /// only hands over to the fold's own verb — 「Reverse-fit」 sets the
    /// fold's source and calls [`Self::start_fit`] — so the fit it starts IS
    /// the panel button's; the strength step stays the fold's control (its
    /// paid step names its cost there), and the layer only states it.
    pub(crate) fn fit_prompt_layer(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let Some(mut prompt) = self.fit_prompt.take() else {
            return;
        };
        let (automatic, sources) = self.fit_source_menu();
        let to = self
            .variants
            .iter()
            .position(|v| v.id == prompt.target)
            .map(|i| trf(lang, "To: {card}", &[("card", &self.numbered_card_label(i))]));
        let fidelity = Self::reimagine_fidelity(lang, prompt.divergence);
        let in_force = trf(
            lang,
            "Reverse-fit strength {step}: {what} — set in the AI panel's reverse-fit fold",
            &[
                ("step", crate::panels::fit_level::fit_level_name(lang, self.fit_level)),
                ("what", &crate::panels::fit_level::fit_level_summary(lang, self.fit_level)),
            ],
        );
        let mut open = true;
        let mut fit = false;
        let mut later = false;
        // The quit layer's keyboard grammar: Esc = the safe escape (nothing
        // changes), Enter = the primary — unless a control holds focus, which
        // then owns its own Enter.
        let widget_focused = ctx.memory(|m| m.focused()).is_some();
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                later = true;
            }
            if !widget_focused && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                fit = true;
            }
        });
        // And the pointer (D13): the strip and the sliders behind it must not
        // change the card the answer is about.
        egui::Area::new(egui::Id::new("fit_prompt_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.allocate_response(r.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(r, 0.0, egui::Color32::from_black_alpha(96));
            });
        egui::Window::new(tr(lang, "Reverse-fit this AI result?"))
            .id(egui::Id::new("fit_prompt"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(Self::fit_explainer(lang));
                // The landing's own reading, without its ` · ` joint.
                ui.label(egui::RichText::new(fidelity.trim_start_matches(" · ")).small().weak());
                if let Some(to) = &to {
                    ui.label(egui::RichText::new(to).small().weak());
                }
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "From:"));
                    let shown = match prompt.from.as_deref() {
                        Some(id) => sources.iter().find(|(s, _)| s == id).map(|(_, l)| l.clone()),
                        None => None,
                    }
                    .unwrap_or_else(|| automatic.clone());
                    // The fold's menu, the ▣ original first: Automatic stays
                    // offered, after the cards it chooses among.
                    egui::ComboBox::from_id_salt("fit_prompt_from").selected_text(shown).show_ui(ui, |ui| {
                        for (id, label) in &sources {
                            let on = prompt.from.as_deref() == Some(id.as_str());
                            if ui.selectable_label(on, label).clicked() {
                                prompt.from = Some(id.clone());
                            }
                        }
                        if ui.selectable_label(prompt.from.is_none(), &automatic).clicked() {
                            prompt.from = None;
                        }
                    });
                });
                ui.label(egui::RichText::new(&in_force).small().weak());
                check(ui, &mut prompt.dont_ask, tr(lang, "Don't ask again after generating"))
                    .on_hover_text(tr(lang, "Turn it back on at the foot of the AI panel's 「Generate whole image」 fold: 「Ask after each AI generation」"));
                ui.add_space(SPACE_MD);
                // The safe answer first, the primary tinted and last — the
                // quit layer's order.
                ui.horizontal(|ui| {
                    later |= action(ui, true, tr(lang, "Not now")).on_hover_text("Esc").clicked();
                    fit |= primary(ui, true, tr(lang, "Reverse-fit")).on_hover_text("Enter").clicked();
                });
            });
        if !open {
            later = true;
        }
        if !(fit || later) {
            self.fit_prompt = Some(prompt);
            return;
        }
        if prompt.dont_ask {
            self.ask_fit_after_generate = false;
        }
        // The answer is about the card it asked about; the strip stands on it
        // (the scrim kept every other click away) unless a landing moved it.
        if fit && self.active_variant().is_some_and(|v| v.id == prompt.target) {
            self.fit_from = prompt.from;
            // A reference file picked in the fold earlier wins `fit_target`
            // over the active card — the fit would solve toward it, not
            // toward the result the question named.
            self.fit_ref = None;
            // …and so does a card picked under「To:」: the question means
            // the card it stands on.
            self.fit_to = None;
            self.start_fit();
        }
    }

    /// Raise the .xmp question for the photo that just opened, or drop a
    /// question still standing for another photo. Asked only in the
    /// workspaces with the full editor (Normal's one-click sidebar has no
    /// undo history to land an import in, and never asks — nor stamps), and
    /// only for a file the store reports as not dealt with yet
    /// ([`autoshade::store::external_xmp`]): once per version of the file.
    pub(crate) fn offer_xmp_prompt(&mut self, ctx: &egui::Context, external: autoshade::store::ExternalXmp) {
        self.xmp_prompt = None;
        if self.mode.shell().one_click_sidebar {
            return;
        }
        let Some(photo) = self.src_path.clone() else { return };
        let (beside, text, tag) = match external {
            autoshade::store::ExternalXmp::None => return,
            autoshade::store::ExternalXmp::Beside { path, text, tag } => (Some(path), text, tag),
            autoshade::store::ExternalXmp::Embedded { text, tag } => (None, text, tag),
        };
        self.xmp_prompt = Some(XmpPrompt { photo, beside, text, tag });
        // The layer's Enter waits for "no widget focused" — surrendered now,
        // as the fit prompt does when it opens.
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    /// How a sentence names an .xmp: the file NAME (the full path is the
    /// hover's), or the photo's own name for a packet inside the RAW.
    pub(crate) fn xmp_file_label(beside: Option<&std::path::Path>, photo: &std::path::Path) -> String {
        beside
            .unwrap_or(photo)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The .xmp question (2026-11-18): the fit prompt's idiom — a scrim that
    /// keeps the canvas out of reach, Esc = the safe answer (don't read),
    /// Enter = the primary (read them in), centred. Either answer is recorded
    /// for this version of the file, so it is asked once.
    pub(crate) fn xmp_prompt_layer(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let Some(prompt) = self.xmp_prompt.take() else {
            return;
        };
        // An answer belongs to the photo it was asked about: once another
        // photo is open the question has nothing to land on.
        if self.src_path.as_deref() != Some(prompt.photo.as_path()) {
            return;
        }
        let file = Self::xmp_file_label(prompt.beside.as_deref(), &prompt.photo);
        let mut open = true;
        let mut read = false;
        let mut skip = false;
        let widget_focused = ctx.memory(|m| m.focused()).is_some();
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                skip = true;
            }
            if !widget_focused && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                read = true;
            }
        });
        egui::Area::new(egui::Id::new("xmp_prompt_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.allocate_response(r.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(r, 0.0, egui::Color32::from_black_alpha(96));
            });
        let title = match prompt.beside {
            Some(_) => tr(lang, "An .xmp file sits beside this photo"),
            None => tr(lang, "This photo carries adjustments from another program"),
        };
        egui::Window::new(title)
            .id(egui::Id::new("xmp_prompt"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                // A dialog as wide as its longest sentence would not fit a
                // laptop screen, so the lines wrap at 420 px — or at the
                // title bar's width when a long title makes the window wider
                // than that (egui sizes the bar as the title plus room for a
                // button on each side): a body wrapped narrower than its own
                // dialog leaves a blank band down the right edge.
                let title_w = ui
                    .painter()
                    .layout_no_wrap(
                        title.to_owned(),
                        egui::TextStyle::Heading.resolve(ui.style()),
                        ui.visuals().text_color(),
                    )
                    .size()
                    .x;
                let bar_w = title_w + ui.spacing().interact_size.y + ui.spacing().icon_width;
                ui.set_max_width(bar_w.max(420.0));
                match &prompt.beside {
                    Some(path) => {
                        ui.label(egui::RichText::new(&file).monospace().weak())
                            .on_hover_text(abs_display(path));
                        ui.label(tr(
                            lang,
                            "It holds adjustments saved by another program (Lightroom, for example). Read them in?",
                        ));
                    }
                    None => {
                        ui.label(tr(lang, "They were written into the file itself. Read them in?"));
                    }
                }
                ui.label(tr(
                    lang,
                    "Reading them in is one step you can undo. Nothing is saved until you press Ctrl+S.",
                ));
                ui.label(
                    egui::RichText::new(tr(lang, "You will not be asked again unless the file changes."))
                        .small()
                        .weak(),
                );
                ui.add_space(SPACE_MD);
                // The safe answer first, the primary tinted and last — the
                // quit layer's order.
                ui.horizontal(|ui| {
                    skip |= action(ui, true, tr(lang, "Don't read")).on_hover_text("Esc").clicked();
                    read |= primary(ui, true, tr(lang, "Read them in")).on_hover_text("Enter").clicked();
                });
            });
        if !open {
            skip = true;
        }
        if !(read || skip) {
            self.xmp_prompt = Some(prompt);
            return;
        }
        if read {
            // The stamp is written by the landing, once the import is on the
            // canvas — an import that could not land is still a question.
            self.read_xmp_in(ctx, &file, &prompt.text, Some(&prompt.tag));
            return;
        }
        // "Don't read": recorded at once, so this version is not asked again.
        let t = trf(lang, "{file} was not read", &[("file", &file)]);
        self.status = t;
        self.record_xmp_answer(&prompt.photo, &prompt.tag);
    }

    /// Remember that the external .xmp with `tag` was dealt with for `photo`.
    /// A stamp that cannot be written is said — the worst outcome is one
    /// question too many, never a lost edit.
    fn record_xmp_answer(&mut self, photo: &std::path::Path, tag: &str) {
        if let Err(e) =
            autoshade::store::answer_external_xmp(photo, tag, autoshade::store::DevelopLockMode::NoWait)
        {
            let t = trf(
                self.lang,
                "your answer could not be recorded ({err}) — you may be asked about this file again",
                &[("err", &e.to_string())],
            );
            self.toast(ToastKind::Error, t);
        }
    }

    /// THE landing of an .xmp's adjustments, shared by the question's "Read
    /// them in" and the Export section's manual import. `label` names the
    /// file in sentences; `tag` (the question's) is recorded as answered once
    /// the import has landed.
    ///
    /// Where it lands (Q1): an .xmp describes the photo itself, so the active
    /// variant takes it when it is source-based (▣ ◭ ◈ ▦ — where the user is
    /// looking); otherwise the strip switches first to the base negative
    /// ([`crate::model::base_negative_index`]), else to the first
    /// source-based variant, and with none at all nothing happens and the
    /// sentence says why. The import is ONE undo step: the recipe is
    /// replaced wholesale and `commit_if_settled` commits it on the next
    /// frame, the way a version load or an Analyze landing is. Nothing is
    /// written but the answered stamp; ● lights, and Ctrl+S saves it. A file of
    /// this app's that holds two layers lands with the manual one in focus.
    pub(crate) fn read_xmp_in(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        text: &str,
        tag: Option<&str>,
    ) -> bool {
        let lang = self.lang;
        let Some(photo) = self.src_path.clone() else { return false };
        if !self.active_variant().is_some_and(|v| v.kind.is_source_based()) {
            let target = self
                .original_index()
                .or_else(|| self.variants.iter().position(|v| v.kind.is_source_based()));
            let Some(target) = target else {
                let t = tr(lang, "This photo has no variant on its own pixels to read the .xmp into");
                self.status = t.to_string();
                self.toast(ToastKind::Error, t);
                return false;
            };
            self.switch_variant(target, ctx);
            if self.active != target {
                // `switch_variant` said why (a running task holds the strip).
                return false;
            }
            if Some(target) == self.original_index() {
                self.toast(
                    ToastKind::Success,
                    tr(
                        lang,
                        "Switched to the ▣ Original variant first — an .xmp describes the photo itself, not an AI-generated image",
                    ),
                );
            }
        }
        let imp = autoshade::pipeline::import_xmp_onto(&photo, text, &self.photo_start, autoshade::diag::stderr());
        if imp.recipe.is_noop() {
            let t = trf(lang, "{file} holds no adjustments AutoShade can read", &[("file", label)]);
            self.status = t.clone();
            self.toast(ToastKind::Error, t);
            return false;
        }
        // Any edit still in flight is its own step, so one Ctrl+Z after the
        // import returns to exactly the canvas the user had.
        self.commit_now();
        self.xmp_import_toasts(
            lang,
            imp.imported_masks,
            &imp.mask_losses,
            &imp.carried,
            &imp.bad_numbers,
            &imp.clamp,
        );
        // What placing the file's crop in this photo's frame cost — the
        // library's own sentence, as every surface says it.
        if let Some(note) = imp.crop_note {
            self.toast(ToastKind::Error, note);
        }
        self.recipe = imp.recipe;
        crate::layers::open_on_the_manual_layer(&mut self.recipe);
        self.rationale = self.recipe.rationale.clone();
        self.decide_keep_skin_for_card();
        self.resync_recipe_display();
        self.dirty = true;
        self.fork_edited_card();
        self.status = trf(
            lang,
            "Adjustments read in from {file} — not saved yet (Ctrl+S saves, Ctrl+Z undoes)",
            &[("file", label)],
        );
        if let Some(tag) = tag {
            self.record_xmp_answer(&photo, tag);
        }
        true
    }

    /// What reading an .xmp cost, said once per import (and by the open path
    /// for an older build's stored XMP): the masks that did not come, the
    /// settings carried but not rendered, the numbers read as neutral, and
    /// what the recipe's limits cut.
    pub(crate) fn xmp_import_toasts(
        &mut self,
        lang: Lang,
        imported_masks: usize,
        mask_losses: &[autoshade::xmp::MaskImportLoss],
        carried: &[String],
        bad: &[String],
        clamp: &autoshade::recipe::ClampSummary,
    ) {
        if let Some(t) = crate::util::xmp_import_line(lang, imported_masks, mask_losses) {
            self.toast(ToastKind::Error, t);
        }
        if !carried.is_empty() {
            // Named, not counted, and capped like the mask line.
            let shown = carried.len().min(4);
            let more = carried.len() - shown;
            let mut list = carried[..shown].join(", ");
            if more > 0 {
                list.push_str(&format!(", {}", trf(lang, "+{n} more", &[("n", &more.to_string())])));
            }
            let t = trf(
                lang,
                "this .xmp carries {n} setting(s) AutoShade does not render: {list}",
                &[("n", &carried.len().to_string()), ("list", &list)],
            );
            self.toast(ToastKind::Error, t);
        }
        if !bad.is_empty() {
            let t = trf(
                lang,
                "{n} XMP numeric setting(s) unreadable ({list}) — read as neutral",
                &[("n", &bad.len().to_string()), ("list", &bad.join(", "))],
            );
            self.toast(ToastKind::Error, t);
        }
        self.clamp_toasts(lang, false, clamp);
    }

    /// The quit-confirm layer (in-app egui window). Lists what quitting would
    /// lose; 「Save all & quit」 writes each pending develop exactly like
    /// Ctrl+S (explicit user save → no backup gate, except over a develop that
    /// could not be read: `keep_unread_develop`), 「Discard & quit」 makes
    /// the state clean so the close guard lets the next close through.
    pub(crate) fn confirm_quit_layer(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        // Everything quitting would lose: the stash + the open photo's canvas
        // (the live canvas outranks its own stale stash entry). Each entry
        // carries its pixel identity so 「Save all」 persists a baked retouch's
        // master link exactly like Ctrl+S would. (The bool is the
        // `pixels.json` flag — `VariantKind::on_ai_pixels`, the axis the
        // flag records: a ✨ card and its ✎ cards sit on the same raster.)
        let mut pending: Vec<PendingSave> = self
            .nav_stash
            .iter()
            .map(|(p, st)| PendingSave {
                photo: p.clone(),
                recipe: st.recipe.clone(),
                pixels: st.origin.clone().map(|o| (o, st.kind.on_ai_pixels())),
                strip: stash_strip_record(st),
                unread: st.unread,
            })
            .collect();
        // Live-canvas override — skipped while a photo OPEN is in flight:
        // src_path already points at the new photo but recipe/saved_recipe
        // still describe the old one, so acting on the pair would either drop
        // the new photo's stash entry or save the old recipe under the new
        // path. The stash (written by open_path just before the flight) is
        // the correct authority for that window. ONLY the open transition —
        // gating on plain `busy` let any background worker (Export…) empty
        // `pending`, and the empty-pending branch below then CLOSED the app,
        // losing a sole live unsaved canvas (background work still lands
        // under the dialog — the scrim below blocks only pointer input).
        if !self.open_in_flight && let Some(p) = self.src_path.clone() {
            let origin = self.active_variant().and_then(|v| v.origin.clone());
            // The live canvas outranks its own stash entry WHOLESALE: displace
            // it even when the canvas is clean (the user reverted) — the loop
            // below would otherwise write the stale stashed edits to disk.
            pending.retain(|e| e.photo != p);
            // The strip counts as unsaved work of the OPEN photo too — a
            // clean canvas over an unpersisted strip must still be listed,
            // or Save-all had nothing to write and the guard's re-check
            // bounced the close forever (the v0.21 dead-button livelock).
            if self.pending_save_gate_dirty() {
                let pix = origin.map(|o| (o, self.active_on_ai_pixels()));
                pending.push(PendingSave {
                    photo: p,
                    recipe: self.recipe.clone(),
                    pixels: pix,
                    strip: self.current_strip_record(),
                    unread: self.open_unresolved,
                });
            }
        }
        // Background variants ride IN `pending` since v0.22: each entry
        // carries its photo's strip record, and Save-all persists it to
        // variants.json beside the develop. The count still gates the
        // empty-pending close below (defence-in-depth — a strip-dirty photo
        // is also pushed into `pending` above).
        let orphan_variants = self.inactive_dirty_variants();
        if pending.is_empty() && orphan_variants == 0 {
            // Saved (or discarded) since the guard fired — nothing to protect.
            self.confirm_quit = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let mut open = true;
        let mut save_quit = false;
        let mut discard_quit = false;
        let mut cancel = false;
        // The global shortcut block is gated off while this layer is up, so
        // the promised keyboard grammar is honoured HERE: Esc = the safe
        // escape (always), Enter = the safe default (save everything) — but
        // only while NO button holds keyboard focus, or Enter on a focused
        // Cancel/Discard would fire Save instead of the focused control.
        let widget_focused = ctx.memory(|m| m.focused()).is_some();
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                cancel = true;
            }
            if !widget_focused && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                save_quit = true;
            }
        });
        // A modal owns the pointer as well as the keyboard (D13): the scrim
        // swallows every click behind the dialog — sliders were still live
        // during the save-or-discard decision — and dims the stakes into
        // view. Background workers are unaffected (see open_in_flight above).
        egui::Area::new(egui::Id::new("confirm_quit_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.allocate_response(r.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(r, 0.0, egui::Color32::from_black_alpha(96));
            });
        egui::Window::new(tr(lang, "● Unsaved edits"))
            .id(egui::Id::new("confirm_quit"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                if !pending.is_empty() {
                    ui.label(trf(
                        lang,
                        "{n} photo(s) have edits that were never saved:",
                        &[("n", &pending.len().to_string())],
                    ));
                }
                // Parent folder + stem: two DSC_0431 from two shoots must be
                // distinguishable in the one dialog where the stakes are real.
                egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                    for PendingSave { photo: p, .. } in &pending {
                        let folder = p
                            .parent()
                            .and_then(|d| d.file_name())
                            .and_then(|s| s.to_str())
                            .unwrap_or("");
                        ui.label(
                            egui::RichText::new(format!(
                                "{folder}/{}",
                                autoshade::pipeline::stem(p)
                            ))
                            .small()
                            .weak(),
                        );
                    }
                });
                if orphan_variants > 0 {
                    // Informational since v0.22: Save-all persists each
                    // photo's whole variant strip (variants.json), so these
                    // are rescued WITH their photo, not lost.
                    ui.add_space(SPACE_MD);
                    ui.label(
                        egui::RichText::new(trf(
                            lang,
                            "{n} other variant(s) hold edits — 「Save all」 saves each photo's whole variant strip along with its develop.",
                            &[("n", &orphan_variants.to_string())],
                        ))
                        .small()
                        .weak(),
                    );
                }
                ui.add_space(SPACE_MD);
                // Safe escape far left, the destructive action fenced off by
                // space, the primary (save) tinted and last — a 4px slip from
                // Save must not land on an unrecoverable Discard.
                ui.horizontal(|ui| {
                    cancel |= action(ui, true, tr(lang, "Cancel")).on_hover_text("Esc").clicked();
                    ui.add_space(18.0);
                    let warn = ui.visuals().warn_fg_color;
                    discard_quit = action(ui, true, egui::RichText::new(tr(lang, "Discard & quit")).color(warn))
                        .on_hover_text(tr(lang, "Quit WITHOUT saving — these edits are gone for good"))
                        .clicked();
                    save_quit |= primary(ui, true, tr(lang, "Save all & quit"))
                        .on_hover_text(tr(lang, "Enter · save every listed develop, then quit"))
                        .clicked();
                });
            });
        if save_quit {
            let mut failed: Option<String> = None;
            // Collected, not fatal — reported on the way out (see below).
            let mut clear_warns: Vec<String> = Vec::new();
            for PendingSave { photo: p, recipe: r, pixels: pix, strip, unread } in &pending {
                // ONE NoWait lock per photo across its whole persist compound
                // (the Ctrl+S pairing). A develop busy in another process
                // fails THIS photo — the quit bounces and reports below —
                // instead of freezing the dialog behind an unbounded Wait.
                let locked: std::io::Result<()> = autoshade::store::with_develop_lock(
                    p,
                    autoshade::store::DevelopLockMode::NoWait,
                    || {
                // Cards nobody could read refuse the photo's save, whether it
                // would replace the strip or clear it with the develop, and
                // before a version is made for a save that will not happen.
                if let Err(e) = autoshade::store::refuse_unresolved_strip(p) {
                    failed = Some(format!("{}: {e}", autoshade::pipeline::stem(p)));
                    return Ok(());
                }
                // Ctrl+S's rule for a develop nobody read: a version first,
                // whether the save below replaces it or clears it. Unread at
                // the open, or still.
                let unread = *unread || matches!(read_saved_develop_locked(p).saved, SavedDevelop::Unreadable { .. });
                if unread && let Err(e) = keep_unread_develop(p, r) {
                    failed = Some(format!("{}: {e}", autoshade::pipeline::stem(p)));
                    return Ok(());
                }
                // Neutral + no pixel identity + trivial strip = Ctrl+S's
                // "clear my edits": WRITING neutral files here pinned the
                // existence-keyed ● badge that a direct Ctrl+S removes. A
                // non-trivial strip takes the save path below instead —
                // clear_develop would destroy the OTHER cards' work.
                if r.is_noop() && pix.is_none() && strip.is_none() {
                    // The store's ONE clear primitive (both surfaces): it takes
                    // the retired pixels.json.bak with it, which a bare unlink
                    // left behind for the next open to republish.
                    match autoshade::store::clear_develop(p) {
                        Ok(o) => {
                            self.forget_unread(p);
                            // clear_develop took variants.json with it — the
                            // open photo's mirror must follow, or the guard's
                            // way-out re-check compares live-trivial against
                            // a stale record and bounces the close.
                            if self.src_path.as_deref() == Some(p.as_path()) {
                                self.saved_strip = None;
                            }
                            // Cleared, but not RECORDED: quitting silently
                            // would let an .xmp beside the photo be asked about
                            // again with no word of why.
                            if let Some(w) = o.marker_warning {
                                clear_warns.push(format!("{}: {w}", autoshade::pipeline::stem(p)));
                            }
                        }
                        Err(e) => {
                            failed = Some(format!("{}: {e}", autoshade::pipeline::stem(p)));
                        }
                    }
                    return Ok(());
                }
                // A GENERATED entry's recipe is the STRIPPED canvas form —
                // persisting it verbatim erased the RAW's calibration from
                // disk (the Analyze saver writes the calibrated form; a
                // master that later fails to decode then falls back to a
                // dark, uncorrected develop). Re-stamp from the same
                // saved-first source produce_recipe uses.
                let mut disk = r.clone();
                if pix.as_ref().is_some_and(|(_, g)| *g) {
                    // ONE snapshot for every half — independent reads could
                    // pair an OLD curve with a NEW profile if another surface
                    // published between them. The era stamp rides WITH the
                    // curve (the paste rule): this WRITES recipe.json, and a
                    // canvas-era stamp over a saved era-1 curve would launder
                    // it past every repair.
                    // Every calibration half, the start (v1.17.0) included,
                    // through the one stamper.
                    let cal = autoshade::pipeline::photo_calibration(p);
                    autoshade::pipeline::stamp_fit_calibration(&mut disk, cal);
                }
                // The WRITER's rule (Ctrl+S, api_save): a stashed canvas whose
                // open-time estimate failed still carries the washed pre-era
                // curve — repaired before it is persisted. Memo-cheap when
                // already repaired, and it also covers the generated arm
                // above, whose calibration snapshot may itself have adopted
                // an unrepaired curve when the store read hit an inability.
                // SAID on the loop's existing quitting-time channel — gated
                // on the RECIPE write, not the compound result below: the
                // pixel-link half can fail AFTER recipe.json already
                // published the re-estimated curve, and dropping the note
                // then hid a mutation that IS on disk (the Ctrl+S rule: the
                // disclosure travels with the mutation).
                let relook_note = autoshade::pipeline::repair_pre_era_base_curve(p, &mut disk);
                // ONE single-generation commit per photo (the Ctrl+S rule,
                // L03): recipe + baked-pixels link + strip record land whole
                // or not at all — the background variants this dialog just
                // listed cannot outlive a save that tore between members.
                let res: anyhow::Result<()> = (|| {
                    let recipe_bytes = autoshade::pipeline::recipe_store_bytes(p, &disk, autoshade::diag::stderr())?;
                    let pixels = match pix {
                        Some((o, g)) => autoshade::store::CommitMember::Write(
                            autoshade::store::pixel_source_record_bytes(p, o, *g)?,
                        ),
                        None => autoshade::store::CommitMember::Clear,
                    };
                    let variants = match strip {
                        Some(rec) => autoshade::store::CommitMember::Write(
                            autoshade::store::variants_record_bytes(p, rec)?,
                        ),
                        None => autoshade::store::CommitMember::Clear,
                    };
                    autoshade::store::commit_develop(
                        p,
                        autoshade::store::DevelopCommit {
                            recipe: Some(recipe_bytes),
                            pixels,
                            variants,
                        },
                    )?;
                    Ok(())
                })();
                match res {
                    Ok(()) => {
                        self.forget_unread(p);
                        // The disclosure travels with the mutation (the
                        // Ctrl+S rule): the commit landed whole, so the
                        // re-estimated curve IS on disk.
                        if let Some(note) = relook_note.as_deref() {
                            eprintln!("⚠ {}: {note}", autoshade::pipeline::stem(p));
                        }
                        if self.src_path.as_deref() == Some(p.as_path()) {
                            self.saved_strip = strip.clone();
                            // The FOURTH mirror of the single-save set
                            // (export.rs): pixels.json for the ACTIVE photo
                            // just committed, and without this the ● badge
                            // and the exit re-check compared against a stale
                            // master link — a just-saved retouch was
                            // re-reported as unsaved (L11-6).
                            self.pixels_on_disk = pix.as_ref().map(|(o, _)| o.clone());
                        }
                    }
                    Err(e) => {
                        failed = Some(format!("{}: {e}", autoshade::pipeline::stem(p)));
                        return Ok(());
                    }
                }
                        Ok(())
                    },
                );
                if let Err(e) = locked {
                    failed = Some(format!(
                        "{}: the photo is being changed by another AutoShade process ({e})",
                        autoshade::pipeline::stem(p)
                    ));
                }
                if failed.is_some() {
                    break;
                }
            }
            // ALL said regardless of a later photo's failure (the
            // travels-with-the-mutation rule the repair note above follows),
            // COUNTED (a single-slot accumulator reported only the last of
            // several same-kind failures), and worded per-photo so the
            // sentence stays true on the abort path — the old "develops
            // saved" claimed a completed batch even after a break.
            // stderr keeps the full list for logs; the USER-facing copy is
            // below — an eprintln alone vanished with the closing window,
            // which is exactly the silence W3 exists to end.
            if !clear_warns.is_empty() {
                eprintln!(
                    "⚠ {} clear(s) succeeded but could not be recorded: {}",
                    clear_warns.len(),
                    clear_warns.join("; ")
                );
            }
            let mut quit_warns: Vec<String> = Vec::new();
            if !clear_warns.is_empty() {
                quit_warns.push(trf(
                    lang,
                    "{n} clear(s) could not be recorded: {detail} — AutoShade may ask again about an .xmp beside those photos",
                    &[("n", &clear_warns.len().to_string()), ("detail", &brief_list(&clear_warns))],
                ));
            }
            match failed {
                None => {
                    self.nav_stash.clear();
                    self.saved_recipe = self.recipe.clone();
                    self.confirm_quit = false;
                    // The close guard re-checks on the way out. Everything
                    // above just persisted, so the re-check passes — but if
                    // anything is STILL dirty (logic drift, a future writer
                    // this loop misses), the bounce must be SAID: a silently
                    // re-armed dialog is the v0.21 dead-button livelock.
                    let residue = self.inactive_dirty_variants();
                    if residue > 0 {
                        let t = trf(
                            lang,
                            "saved, but {n} variant(s) still count as unsaved — the window stays open; please report this",
                            &[("n", &residue.to_string())],
                        );
                        self.toast(ToastKind::Error, t);
                    } else if !quit_warns.is_empty() {
                        // Everything IS saved (recipe-write-decides), so
                        // refusing to quit would be wrong — but a toast on a
                        // closing window dies unread. Bounce ONCE with the
                        // warnings visible; nothing is dirty any more, so the
                        // next quit passes straight through without this
                        // dialog. One extra click, only in the failure case.
                        let t = trf(
                            lang,
                            "saved with warnings — the window stays open so they can be read; quit again to close: {detail}",
                            &[("detail", &quit_warns.join(" · "))],
                        );
                        self.status = t.clone();
                        self.toast(ToastKind::Error, t);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Some(e) => {
                    // Stay open: a failed save on quit must never quietly quit.
                    let t = trf(lang, "save failed: {err}", &[("err", &e)]);
                    self.status = t.clone();
                    self.toast(ToastKind::Error, t);
                    self.confirm_quit = false;
                }
            }
        } else if discard_quit {
            self.nav_stash.clear();
            self.saved_recipe = self.recipe.clone();
            // The answer to the guard's question, recorded: these two lines
            // clean the ACTIVE canvas, but a background variant's edits have
            // nowhere to be saved, so nothing can make them "clean" — only
            // the user's decision can end the question.
            self.discard_requested = true;
            self.confirm_quit = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if cancel || !open {
            self.confirm_quit = false;
        }
    }

    /// Migrate every gallery photo's sidecars from a user-picked pre-store
    /// ./out folder (Settings button). Worker-side: one read_dir per photo
    /// over a possibly huge folder is I/O the UI thread must not pay.
    pub(crate) fn start_import_legacy(&mut self, dir: PathBuf) {
        if self.busy {
            return;
        }
        let lang = self.lang;
        let photos = self.gallery.clone();
        if photos.is_empty() {
            self.status = tr(
                lang,
                "Open a folder first — import migrates the photos currently in the gallery",
            )
            .into();
            return;
        }
        self.busy = true;
        self.status = trf(
            lang,
            "Importing develops from {path} …",
            &[("path", &dir.display().to_string())],
        );
        self.spawn_worker(
            move || {
                // One directory scan for the whole gallery — the per-photo
                // migrate_legacy_from re-scanned the (possibly huge) legacy
                // folder once per photo, making import O(photos × entries).
                // FACTS out (L12#4): the landing renders the summary.
                let n = autoshade::store::migrate_legacy_from_many(&dir, &photos);
                Msg::LegacyImported(Ok((n, dir)))
            },
            |e| Msg::LegacyImported(Err(e)),
        );
    }

    /// Read the reference library's status onto a worker thread (R23-2).
    ///
    /// Off the UI thread because the file it parses can reach tens of MB, and
    /// CACHED in `style_info` because the panel that shows it draws every
    /// frame. Re-run after a build; nothing else invalidates it (another
    /// process rebuilding the shared library mid-session is the one staleness
    /// this accepts — the alternative is a stat per frame forever).
    pub(crate) fn start_style_info(&mut self) {
        if self.style_info_loading {
            return;
        }
        self.style_info_loading = true;
        self.spawn_worker(
            || Msg::StyleInfo(Box::new(autoshade::library::summary())),
            // A read that PANICS must still clear the flag, or the status line
            // says "reading…" for the rest of the session.
            |e| Msg::StyleInfo(Box::new(autoshade::library::Summary::Unusable(e.to_string()))),
        );
    }

    /// Build (or rebuild) the reference library from a folder of finished
    /// photos (R23-2, feedback #6: the desktop app's own entry point).
    ///
    /// Background, with progress, and NOT `busy`-gated — freezing the whole
    /// app for minutes would be its own defect — so only this button gates on
    /// `style_build_inflight`. No cancel: the build has no cancellation
    /// checkpoints, and closing the window mid-build is safe because the
    /// library is published atomically (`Library::save`), so a killed process
    /// leaves the previous library intact.
    pub(crate) fn start_style_build(&mut self, dir: PathBuf) {
        if self.style_build_inflight {
            return;
        }
        self.style_build_inflight = true;
        self.style_build_progress = None;
        self.status = trf(
            self.lang,
            "Building the reference library from {path} … the first build measures every photo, so a big folder takes minutes",
            &[("path", &abs_display(&dir))],
        );
        // The progress channel is the app's own sender: `spawn_worker` delivers
        // ONE terminal message, and this build has to report while it runs.
        let tx = self.tx.clone();
        let ctx = self.egui_ctx.clone();
        // Resolved HERE, on the UI thread: a preference flipped mid-build must
        // not change what this build is doing.
        let describe = autoshade::library::DescribeSwitch::resolve(None, self.style_describe);
        let raw_root = self.style_raw_dir.clone().filter(|d| d.is_dir());
        self.spawn_worker(
            move || {
                let progress = |p: autoshade::library::BuildProgress| {
                    let _ = tx.send(Msg::StyleBuildProgress { stage: p.stage, done: p.done, total: p.total });
                    // An mpsc send does not wake egui (see `spawn_worker`).
                    ctx.request_repaint();
                };
                let sidecars = autoshade::library::Sidecars::from_config(&autoshade::config::Config::load());
                match autoshade::library::rebuild(&dir, &sidecars, describe, raw_root.as_deref(), &progress) {
                    Ok(lib) => Msg::StyleBuilt(Box::new(StyleBuildOutcome::Saved {
                        total: lib.entries.len(),
                        phrased: lib.entries.iter().filter(|e| e.phrases.is_some()).count(),
                        dir,
                    })),
                    Err(e) => Msg::StyleBuilt(Box::new(StyleBuildOutcome::Failed { err: format!("{e:#}") })),
                }
            },
            |e| Msg::StyleBuilt(Box::new(StyleBuildOutcome::Failed { err: e.to_string() })),
        );
    }

    /// `adjust`: `None` is a fresh analysis (「AI Analyze」); `Some(request)`
    /// adjusts the SELECTED card's develop as the request says (「AI adjust」,
    /// 2026-10-21): the current recipe is the base, the request guides alone
    /// (the library is not read), and a card on AI-generated pixels sends its
    /// own raster as the frame — the old Refine sent the RAW's preview under
    /// a generated card, so the model answered about a picture nobody was
    /// looking at.
    pub(crate) fn start_analyze(&mut self, adjust: Option<String>) {
        let Some(path) = self.src_path.clone() else { return };
        // `busy` alone stopped guarding this the moment Analyze became
        // cancellable: ✕ clears it while a request it had sent may still be
        // on the wire. See `analyze_inflight`.
        if self.busy || self.analyze_inflight {
            return;
        }
        let lang = self.lang;
        self.busy = true;
        let adjusting = adjust.is_some();
        // ONE mechanism answers every analysis and every adjust — the AI edit
        // of the controls; a box-selected REGION rides the guidance below and
        // becomes a mask over it. The busy line names the most calls it makes,
        // up front.
        let calls = autoshade::pipeline::EDIT_MAX_CALLS.to_string();
        self.status = if adjusting {
            trf(lang, "adjusting the selected variant with AI: control edits, measured and dosed on this computer — at most {n} analysis-model calls", &[("n", &calls)])
        } else {
            trf(lang, "analyzing with AI: control edits, measured and dosed on this computer, checked against your instruction — at most {n} analysis-model calls", &[("n", &calls)])
        };
        // Both style inputs travel as one request (R23-2): the strength, and
        // whether the reference photos go along as images. Read
        // HERE, on the UI thread, so the worker cannot pick up a toggle the
        // user flipped after starting the call.
        // A box-selected region is a local DIRECTION, so it guides by the
        // direction whatever the switch says (the web page does the same);
        // an adjust is guided by its request alone.
        let guide = if adjusting || self.region.is_some() {
            autoshade::pipeline::Guide::Direction
        } else {
            self.guide
        };
        let req = self.grade_request(guide);
        let typed: String = match &adjust {
            Some(request) => request.trim().to_string(),
            None => self.guidance.trim().to_string(),
        };
        let guidance = self.analysis_guidance(&typed, guide);
        let base = adjusting.then(|| {
            // UNSTRIPPED: produce_recipe strips the base look + lens profile
            // from its PROMPT copy itself now, and carry_over_unrepresentable
            // needs the user's REAL profile to preserve unsaved lens toggles
            // — the pre-strip here made Refine revert them to the saved
            // profile (the same defect the web caller had, fixed in B48).
            self.recipe.clone()
        });
        // The frame the model sees and the render uses: a card on
        // AI-generated pixels adjusts ITS raster (the look is baked into it),
        // every other card the photo itself (`None`).
        let pixels: Option<PathBuf> = (adjusting && self.active_on_ai_pixels())
            .then(|| self.active_variant().and_then(|v| v.origin.clone()))
            .flatten();
        // Interactive single-photo analyze: the visual closed loop IS the R20
        // strengthening (cost disclosed in the button's hover text; batch
        // surfaces pass false).
        self.spawn_analyze(path, pixels, guidance, base, req, autoshade::library::DEFAULT_NAME, true);
    }

    /// The request every analysis starter sends under `guide`: the style
    /// inputs, the strength and the switches, read HERE, on the UI thread,
    /// so the worker cannot pick up a toggle flipped after the call started.
    pub(crate) fn grade_request(&self, guide: autoshade::pipeline::Guide) -> autoshade::pipeline::GradeRequest {
        autoshade::pipeline::GradeRequest {
            guide,
            style: self.style_strength,
            send_reference_image: self.send_style_ref_image,
            // R23-3: the OTHER axis — how committed the grade should be. Read
            // here for the same reason, and separate from `style` on purpose
            // (「像不像我」 vs 「下手多重」).
            strength: self.analysis_strength(),
            // R23-4: read on the UI thread with the rest of the request, for
            // the same reason — a checkbox flipped mid-call must not change
            // what this call is paying for.
            think: self.deep_think,
            adherence: autoshade::recipe::DirectionAdherence::new(self.direction_adherence),
            // The GUI's own 「search the library」 preference, read on the UI
            // thread like every other field above.
            embed: autoshade::library::EmbeddingSwitch::resolve(None, self.style_embed),
        }
    }

    /// Free-text direction ("warmer, moodier") steers the proposal — only
    /// when the direction guides (library OR direction); an adjust's request
    /// is the direction, and the AI ADJUSTS the current recipe instead of
    /// starting from scratch. A box-selected region (if any) folds into the
    /// text so the AI masks exactly there — same prompt the web UI sends.
    pub(crate) fn analysis_guidance(&self, typed: &str, guide: autoshade::pipeline::Guide) -> Option<String> {
        match self.region {
            Some([l, t, r, b]) => Some(format!(
                "The user SELECTED a target region (normalized 0..1 frame coords): \
                 left={l:.3} top={t:.3} right={r:.3} bottom={b:.3}. Apply the direction ONLY to \
                 that region — emit a mask covering it (a radial mask with those exact \
                 left/top/right/bottom bounds and feather ~0.4 is ideal, or a linear gradient \
                 for a thin edge band). Direction: {}",
                if typed.is_empty() { "make a tasteful local improvement" } else { typed }
            )),
            None => (guide == autoshade::pipeline::Guide::Direction && !typed.is_empty()).then(|| typed.to_string()),
        }
    }

    /// The analyze worker every analysis starter shares — 「AI Analyze」,
    /// 「AI adjust」 and Normal's one-click looks (`panels/normal.rs`): arms
    /// the cancel, marks the wire busy and runs `produce_recipe` on a worker
    /// thread inside `library`'s scope (`library::with_library`), landing as
    /// `Msg::Analyzed` under the returned epoch. The caller has already set
    /// `busy` and its status line. `judge` is `produce_develop`'s own switch:
    /// the judged closed loop, or ONE pass with no instruction check — the
    /// Workshop's adjust before its Refine.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_analyze(
        &mut self,
        path: PathBuf,
        pixels: Option<PathBuf>,
        guidance: Option<String>,
        base: Option<EditRecipe>,
        req: autoshade::pipeline::GradeRequest,
        library: &'static str,
        judge: bool,
    ) -> u64 {
        #[cfg(test)]
        {
            self.normal.last_request = Some((req, guidance.clone(), library));
        }
        #[cfg(test)]
        let runner = self.normal.runner;
        // Every other network starter arms this; Analyze — the one a stalled
        // endpoint holds the longest — did not, so a hung stream left no ✕
        // and only killing the process recovered. ✕ frees the UI at once and
        // the stale-epoch result is discarded on arrival; and since the
        // Workshop (2026-11-28) the flag is the library's `Cancel` too
        // (`model_scope`): every model call of the analysis checks it before
        // it starts and a running `claude` child is killed, so no further
        // paid call starts after ✕. (A request already streaming over HTTP
        // runs to its end; its answer is thrown away.)
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let cfg = self.worker_config();
        self.analyze_inflight = true;
        // A fresh analysis starts over from the photo; its plug-ins stay on.
        let plugins = self.recipe.modules.clone();
        self.spawn_worker(
            move || {
                // Test seam: a headless test stands in for the paid chain.
                #[cfg(test)]
                if let Some(run) = runner {
                    return Msg::Analyzed(epoch, Box::new(run(&path, &req)));
                }
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&path))); // full-frame commit budget (budget.rs)
                // Config is reloaded in-thread (cheap).
                let cfg = cfg();
                let res = scope.run(|| {
                    autoshade::library::with_library(library, || {
                        autoshade::custom::applied::with_photo_modules(plugins, || {
                            autoshade::pipeline::produce_develop(
                                &path,
                                pixels.as_deref(),
                                &cfg,
                                false,
                                guidance.as_deref(),
                                base.as_ref(),
                                req,
                                judge,
                                autoshade::diag::stderr(),
                            )
                        })
                    })
                });
                Msg::Analyzed(epoch, Box::new(res))
            },
            move |e| Msg::Analyzed(epoch, Box::new(Err(e))),
        );
        epoch
    }

    /// Reverse-fit ("match"): statistically solve the develop parameters that
    /// map the SOURCE neutral onto a finished rendition of this frame — any
    /// card in the strip, or (R23-6) any reference file the user chose
    /// ([`Self::fit_target`]).
    /// The result lands as a new「反推」variant (base = source neutral, look in
    /// the recipe's BASE layer with an empty manual layer in focus over it). The
    /// fit itself is deterministic and local; only the optional review calls
    /// out.
    ///
    /// The base is `source_preview`, NOT `base_preview`: after a reimagine the
    /// active variant's base IS the generated raster, and fitting a rendition
    /// onto itself would recover ~neutral. Fit must map the negative → the look.
    pub(crate) fn start_fit(&mut self) {
        let (Some(base), Some(tgt)) = (self.source_preview.clone(), self.fit_target())
        else {
            return;
        };
        if self.busy {
            return;
        }
        let src_path = self.src_path.clone();
        let ai_masks = self.ai_mask_runner();
        #[cfg(test)]
        let solved = self.fit_stub.clone();
        // The source the fold names (`fit_source_index`: the user's pick, else
        // the automatic negative): the source frame below, the ◭ card's origin
        // and the persisted pixel link all read this ONE capture, so the three
        // cannot disagree.
        let negative = self.fit_negative();
        let fit_gpu = self.fit_gpu;
        // The ONE source of the five values: the fold's strength step.
        let fit = self.fit_level.settings();
        let fit_strength = self.fit_strength();
        let zoned = fit.zoned;
        let zoned_regions = fit.regions;
        let ai_judge = fit.ai_judge;
        // The deep path IS the review, iterated — it cannot run without it.
        // The table never pairs them otherwise, but the worker must not
        // depend on a table row for a spending decision.
        let deep = fit.deep && ai_judge;
        let lang = self.lang;
        self.busy = true;
        let mut running = if zoned {
            tr(lang, "Reverse-fitting… (global + semantic/ranges + spatial tiles)").to_string()
        } else {
            tr(lang, "Reverse-fitting… (statistical fit, local compute)").to_string()
        };
        if deep {
            running.push_str(tr(lang, " · retry: AI review BEFORE saving, up to one guided retry"));
        } else if ai_judge {
            // The review runs AFTER the local fit and is a network call — the
            // busy line must own that extra wait up front.
            running.push_str(tr(lang, " · then AI review (vision call)"));
        }
        self.status = running;
        // The fit's AI review answers to a Workshop turn's Stop and counts
        // on its ledger (`model_scope`); the fit itself is local.
        let scope = self.model_scope(None);
        // The plug-ins on the photo now: the fit uses those switched on and
        // leaves one switched off alone.
        let plugins = self.recipe.modules.clone();
        // Those it may switch on by itself, none unless the box is ticked.
        let offered = self.fit_offered();
        self.spawn_worker(
            move || {
                // Full-frame commit budget (budget.rs); the target's own
                // file raises the floor when it is the bigger one.
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(tgt.path())));
                let res = scope.run(|| -> anyhow::Result<FitOutcome> {
                    // The target's pixels (`FitTarget::pixels`): a file
                    // through THE raw-vs-baked dispatch, a card rendered as
                    // it exports — one helper, shared with the style prompt.
                    let target = tgt.pixels(ai_masks)?;
                    // The gate runs at PERSIST time (below), not up front:
                    // a pre-fit snapshot left the whole multi-minute
                    // segmentation as a race window — an explicit save
                    // landing during the fit was then overwritten
                    // unversioned. (Claimed unique rasters already made the
                    // fit itself harmless to the saved develop.)
                    // Automatic local pass only when enabled AND the photo
                    // has a real path (the semantic raster needs a home).
                    // Segmentation success produces semantic sky/land; an
                    // unavailable sidecar falls through to native luminance
                    // ranges inside fit_recipe_zoned_with_regions. The raster
                    // gets a FRESH unique name per fit (mask-zone-sky.png,
                    // -2, -3, …, create_new-claimed like every master name):
                    // the old fixed name was rewritten IN PLACE before the
                    // recipe landed, so a crash or a failed recipe write left
                    // the still-live saved recipe pointing at the NEW bytes —
                    // the same shared-file corruption class that once made
                    // the fit's cleanup delete 「AI select sky」's raster.
                    // With unique names the saved develop's raster is never
                    // touched, so the pass no longer needs the backup gate;
                    // superseded rasters stay on disk (tiny greyscale PNGs —
                    // v<N> snapshots freeze their own copies regardless).
                    // R15/R16: the photo's calibration composes INTO the
                    // solve — the recipe starts from the calibration-only
                    // base, every closed-loop candidate render is the
                    // canvas's own one-pass user(base(x)), and the
                    // deliverable carries the calibration by construction
                    // (no separate stamp, no two-pass seed render). Fitting
                    // from the raw neutral burned the bounded model on
                    // re-deriving the 0.6–1.4 EV camera look (real pair:
                    // saturation pegged, cast curves vetoed, a helpful sky
                    // zone dropped); the v0.24.0 pre-rendered seed then
                    // clipped saturated channels at the pass boundary —
                    // both retired by pipeline::calibration_recipe +
                    // fit_recipe_from.
                    // …and since R33 §A the SOURCE FRAME comes from the same
                    // one function the CLI uses: a 2048-px neutral develop of
                    // the sensor frame. The panel's 1280-px `source_preview`
                    // is a different image of the same capture — different
                    // resampling, different sharpening — and the structural
                    // reading that picks Full vs Atmosphere is measured on
                    // whichever image the entry chose. A non-RAW source has no
                    // sensor frame, so it keeps the preview it already has.
                    // …and when the ▣ card hangs off an in-place master
                    // (2026-09-13), THAT is the source frame: a neutral
                    // develop already, loaded as-is through the same dispatch
                    // (a full-res master is capped to the fit's working edge
                    // by the same area average the RAW arm downscales with),
                    // with the photo's calibration composing on top exactly
                    // as the ▣ card renders it — the master carries none.
                    // The fit source is a `render::Plate` held while this fit
                    // runs (`plate`): a RAW's keeps its camera frame, so the
                    // candidates that move the white are rendered with it in
                    // the profile stage, and every plate says which frame its
                    // pixels are in (a master's marker, v1.17.0).
                    let (mut plate, fit_base, raw_source) = match (src_path.as_deref(), negative.as_deref()) {
                        (Some(p), Some(master)) => {
                            let cal = autoshade::pipeline::calibration_recipe(
                                autoshade::pipeline::fit_calibration(p),
                            );
                            let pixels = autoshade::render::source_pixels(
                                master,
                                Some(autoshade::pipeline::FIT_SOURCE_EDGE),
                            )?;
                            (autoshade::pipeline::fit_source_baked(master, pixels, &cal)?, cal, None)
                        }
                        (Some(p), None) if autoshade::decode::is_raw(p) => {
                            let (frame, cal) = autoshade::pipeline::fit_source(p)?;
                            (frame, cal, Some(p))
                        }
                        (Some(p), _) => {
                            let cal = autoshade::pipeline::calibration_recipe(
                                autoshade::pipeline::fit_calibration(p),
                            );
                            (autoshade::pipeline::fit_source_baked(p, (*base).clone(), &cal)?, cal, None)
                        }
                        (None, _) => (autoshade::render::Plate::baked((*base).clone()), Default::default(), None),
                    };
                    // The source in the target's frame — the CLI's rule
                    // (`pipeline::fit_target`). The target is paired and
                    // judged as it was exported.
                    let mut fit_base = fit_base;
                    let fitted_target =
                        autoshade::pipeline::fit_target(&mut plate, raw_source, &target, &mut fit_base)?;
                    fit_base.modules = plugins;
                    // The file the terminal full-size reading renders: the
                    // master when one was named, else the source, RAW or
                    // baked alike (review D D-5).
                    let reread_source = negative.as_deref().or(src_path.as_deref());
                    let base = plate.shared();
                    let fit_target = &fitted_target.image;
                    // ONE judge call site for both orderings (R23-6): the
                    // default path reviews AFTER the persist, the deep path
                    // reviews BEFORE it and again after its retry, and a
                    // second hand-written copy of "encode both frames at
                    // detail:high tile size and ask FitMatch" is exactly how
                    // the two would drift into judging different pixels.
                    // Domain: `rep.recipe` renders from the source NEUTRAL
                    // (`base` — the room the composed fit solved in), so that
                    // render against the target is the pair the fit's own
                    // residual measures.
                    const JUDGE_EDGE: u32 = 1024; // detail:high tiles at 512 px — 4 tiles read a grade
                    let judge_of = |recipe: &autoshade::recipe::EditRecipe|
                     -> anyhow::Result<autoshade::advisor::Judgement> {
                        let cfg = autoshade::config::Config::load();
                        let enc = |img: &image::DynamicImage| -> anyhow::Result<Vec<u8>> {
                            let mut j = Vec::new();
                            img.write_to(
                                &mut std::io::Cursor::new(&mut j),
                                image::ImageFormat::Jpeg,
                            )?;
                            Ok(j)
                        };
                        let fitted = autoshade::render::develop_preview(
                            &autoshade::render::Plate::thumbnail_of(&base, JUDGE_EDGE),
                            recipe,
                        );
                        let fitted = autoshade::custom::applied::render(fitted, &recipe.modules);
                        let t_jpeg = enc(&autoshade::render::thumbnail(&target, JUDGE_EDGE, JUDGE_EDGE))?;
                        let f_jpeg = enc(&fitted)?;
                        Ok(autoshade::advisor::judge_pair(
                            &cfg,
                            autoshade::advisor::JudgeImages {
                                reference: &t_jpeg,
                                candidate: &f_jpeg,
                            },
                            autoshade::advisor::JudgeTask::FitMatch,
                            None,
                            // FitMatch scores a MATCH between two renders —
                            // the strength axis has no bearing on it (R23-3).
                            None,
                        )?)
                    };
                    // Returns the raster this run CLAIMED alongside the report:
                    // `claim_raster` hands out a fresh `mask-zone-sky[-N].png`
                    // and only the recipe that keeps the solve ever references
                    // it, so a discarded candidate would leave a zero-reference
                    // file behind (R23 review LOW-5). The claimed PATH, never a
                    // rebuilt name — the claim may be the `-2` / `-3` suffix.
                    // 完全自动 (user ruling 2026-08-26): the fit's D gate may
                    // consult the local DIFT sidecar on content-divergent
                    // pairs; failures degrade into the rationale.
                    let corr = autoshade::correspond::fit_provider(
                        autoshade::correspond::CorrespondOpts::from_config(
                            &autoshade::config::Config::load(),
                        ),
                    );
                    // ONE fit, the shared sequence (`pipeline::run_fit`): the
                    // zoned pass needs the photo's real path (the semantic
                    // raster's home); the target-geometry note and the
                    // terminal full-size reading ride every run.
                    let run_zoned = |seg_on: bool|
                     -> anyhow::Result<(autoshade::fit::FitReport, Option<std::path::PathBuf>)> {
                        #[cfg(test)]
                        if let Some(r) = &solved {
                            return Ok((autoshade::fit::rescore_report(&base, fit_target, r, &fit_base, 1.0, &[]), None));
                        }
                        let seg = autoshade::segment::SegmentOpts::from_config(
                            &autoshade::config::Config::load(),
                            "sky",
                        );
                        let run = autoshade::pipeline::FitRun {
                            plate: &base,
                            target: &fitted_target,
                            base: &fit_base,
                            options: autoshade::fit::FitOptions { strength: fit_strength, provider: Some(&corr) },
                            offered: &offered,
                            zoned: src_path.as_deref().filter(|_| seg_on).map(|p| autoshade::pipeline::ZonedRun {
                                photo: p,
                                seg: &seg,
                                regions: zoned_regions,
                            }),
                            reread: reread_source,
                            sink: autoshade::diag::silent(),
                        };
                        autoshade::render::with_fit_gpu(fit_gpu, || autoshade::pipeline::run_fit(&run))
                    };
                    // The FIRST solve's claim is deliberately not swept: this
                    // report is the one that ships unless a candidate beats it,
                    // and a candidate can only be the zoned pass when this solve
                    // was NOT zoned (`hint_action`'s `zoned_used` fact), i.e.
                    // when it claimed nothing at all.
                    let (mut rep, _first_claim) = run_zoned(zoned)?;
                    // FACTS, not prose (L12#4): the landing renders these
                    // with the language live when the result LANDS — the old
                    // trf calls here used the language captured at spawn,
                    // minutes stale after a segmentation run.
                    let mut status: Vec<FitNote> = Vec::new();
                    // FIRST, before every other landing fact: which solver ran
                    // and at which pairing scale. Everything else on this line
                    // is a consequence of those two.
                    let reading = |r: Option<autoshade::fit::Divergence>| {
                        r.map_or_else(|| "unmeasured".to_string(), |r| format!("{:.3}", r.d))
                    };
                    status.push(FitNote::SolverMode {
                        atmosphere: rep.mode == autoshade::fit::FitMode::Atmosphere,
                    });
                    status.push(FitNote::SolverPairing {
                        pixel: rep.pairing == autoshade::fit::PairingScale::Pixel,
                        fine: reading(rep.divergence),
                        coarse: reading(rep.divergence_coarse),
                    });
                    // ── the DEEP path (R23-6 D). Everything here happens
                    // BEFORE the persist below, which is the whole point and
                    // the deliberate revision of R20's ordering — recorded at
                    // the persist site.
                    //
                    // Discipline, copied wholesale from `visual_review_round`
                    // (pipeline.rs) because it is the shape that already
                    // survived review: the retry must re-score AT LEAST as
                    // high to be kept, an action that changes nothing
                    // short-circuits before spending a second call, and every
                    // failure keeps the plain solve and degrades to a note.
                    //
                    // `judged` is THREE-state, the same shape the CLI's
                    // `--deep` path uses: `None` = the deep path never ran,
                    // `Some(Ok(_))` = a verdict describing what ships,
                    // `Some(Err(_))` = the deep review ran and FAILED. The last
                    // one used to be indistinguishable from "never ran", so the
                    // informational block below bought a THIRD network attempt
                    // after two had already failed — past the two-paid-calls
                    // ceiling its own tooltip states (R23 review LOW-6).
                    let mut judged: Option<anyhow::Result<autoshade::advisor::Judgement>> = None;
                    if deep {
                        match judge_of(&rep.recipe) {
                            Ok(first) => {
                                let action = hint_action(
                                    first.hint.as_deref().unwrap_or(""),
                                    !rep.recipe.masks.is_empty(),
                                    !zoned && src_path.is_some(),
                                );
                                let candidate = match action {
                                    // The one action that needs the solver
                                    // again. A claim/segmentation failure is
                                    // not an error here: the plain solve in
                                    // hand is already a valid result.
                                    FitAction::Zoned => run_zoned(true).ok(),
                                    FitAction::Saturation(d) => {
                                        let mut r = rep.recipe.clone();
                                        r.saturation += d;
                                        r.clamp();
                                        // Identical settings ⇒ nothing to
                                        // judge, and no second call bought.
                                        (r.saturation != rep.recipe.saturation).then(|| {
                                            // RE-DERIVED, never cloned off the
                                            // solve (R23 review MED-3): every
                                            // outcome note — the residual pair,
                                            // the joint numbers, the
                                            // unrepresented-controls diagnosis,
                                            // the terminal-reset verdict the
                                            // FitReset check below reads — is a
                                            // statement about the recipe, and
                                            // this recipe is not the one the
                                            // solver reported on.
                                            let mut cand = autoshade::fit::rescore_report(
                                                &base,
                                                fit_target,
                                                &r,
                                                &fit_base,
                                                rep.err_before,
                                                &rep.notes,
                                            );
                                            // The same terminal reading the
                                            // plain solve took (review D D-4).
                                            autoshade::pipeline::reread_at_full_size(&mut cand, reread_source, &plate, fit_target, &fit_base, autoshade::diag::silent());
                                            (cand, None)
                                        })
                                    }
                                    FitAction::None => None,
                                };
                                let outcome = match candidate {
                                    Some((mut cand, claimed)) => {
                                        let verdict = judge_of(&cand.recipe);
                                        let keep = matches!(
                                            &verdict,
                                            Ok(second) if second.score >= first.score
                                        );
                                        if !keep {
                                            // The candidate is gone, so its
                                            // claimed raster is now referenced
                                            // by nothing (R23 review LOW-5).
                                            // ONLY this run's claim is touched,
                                            // by the path `claim_raster`
                                            // returned. Best effort by design:
                                            // a failure leaves an inert
                                            // greyscale PNG the user can delete,
                                            // and reporting it would be noise on
                                            // a fit that succeeded.
                                            if let Some(p) = &claimed {
                                                let _ = std::fs::remove_file(p);
                                            }
                                        }
                                        match verdict {
                                            Ok(second) if keep => {
                                                autoshade::rationale::push_note(
                                                    &mut cand.recipe.rationale,
                                                    &mut cand.notes,
                                                    autoshade::rationale::Note::new(
                                                        autoshade::rationale::keys::FIT_NOTE_DEEP_ADOPTED,
                                                        vec![
                                                            ("score1", format!("{:.0}", first.score)),
                                                            ("score2", format!("{:.0}", second.score)),
                                                            ("action", action.tag().to_string()),
                                                        ],
                                                    ),
                                                );
                                                rep = cand;
                                                judged = Some(Ok(second));
                                                DeepFitOutcome::Adopted
                                            }
                                            // Lower, or un-judgeable: the
                                            // plain solve stands, and the
                                            // FIRST verdict is the one that
                                            // describes what ships.
                                            Ok(_) => {
                                                judged = Some(Ok(first));
                                                DeepFitOutcome::Discarded
                                            }
                                            Err(e) => {
                                                status.push(FitNote::AiReviewFailed(e.to_string()));
                                                judged = Some(Ok(first));
                                                DeepFitOutcome::Discarded
                                            }
                                        }
                                    }
                                    // No candidate, and WHY differs (R23
                                    // review LOW-4): `FitAction::None` is the
                                    // reviewer having named nothing this app
                                    // can do, while a selected action that
                                    // produced no candidate is the app failing
                                    // to carry out a move it did choose — the
                                    // zoned re-solve errored, or the saturation
                                    // step clamped back to the value in hand.
                                    None => {
                                        judged = Some(Ok(first));
                                        match action {
                                            FitAction::None => DeepFitOutcome::NothingActionable,
                                            _ => DeepFitOutcome::ActionDidNotRun,
                                        }
                                    }
                                };
                                status.push(FitNote::DeepFit { action: action.tag(), outcome });
                            }
                            Err(e) => {
                                status.push(FitNote::AiReviewFailed(e.to_string()));
                                judged = Some(Err(e));
                            }
                        }
                    }
                    status.extend(fit_mask_notes(&rep.recipe, &rep.notes));
                    // R23-6 A-3: the terminal do-no-harm reset is "the
                    // reverse-fit did nothing", and a line inside a rationale
                    // block is not where a user finds that out.
                    // …and the terminal full-size reading's reset is the same
                    // outcome by another route (review D D-3).
                    if rep.notes.iter().any(|n| {
                        n.key == autoshade::rationale::keys::FIT_NOTE_REGRESSED
                            || n.key == autoshade::rationale::keys::FIT_TERMINAL_FULL_SIZE_BASE
                    }) {
                        status.push(FitNote::FitReset);
                    }
                    if rep
                        .notes
                        .iter()
                        .any(|n| n.key == autoshade::rationale::keys::FIT_NOTE_NOT_SAME_FRAME)
                    {
                        status.push(FitNote::ReferenceNotSameFrame);
                    }
                    // What the solver made is the card's BASE layer, under an
                    // empty manual one (owner's ruling 2026-12-21): the
                    // photographer's sliders work on the finished look. Once,
                    // HERE, so the store, the saved mark and the card hold one
                    // recipe and the card opens as saved. The picture is the
                    // same; the solver above only ever saw its own one layer.
                    // A fit that found no look has nothing to put there and
                    // stays one layer, whatever calibration it carries: an
                    // empty base under an empty layer would be a second develop
                    // to keep, and to lose, with no picture of its own.
                    if rep.recipe.fills_a_base_layer() {
                        rep.recipe.push_down();
                    }
                    let mut persisted = false;
                    if let Some(p) = &src_path {
                        // Worker thread ⇒ Wait, ONE lock across gate →
                        // recipe → pixel-link clear → XMP: still the
                        // narrowest gate window, now with no other process
                        // interleaving between the halves. The
                        // identical-content skip keeps the gate from
                        // spamming versions on repeated fits.
                        let persist = autoshade::store::with_develop_lock(
                            p,
                            autoshade::store::DevelopLockMode::Wait,
                            || -> std::io::Result<()> {
                        let backed = autoshade::store::backup_saved_develop(p, Some(&rep.recipe));
                        // Persist the fit losslessly: recipe.json carries the
                        // bitmap zone masks + exact recolour gains the XMP cannot,
                        // so reopening the photo restores the whole fit. The
                        // snapshot above is the gate — if it FAILED, skip the
                        // persist entirely (the fit stays on the canvas with
                        // ● unsaved; Ctrl+S overwrites explicitly).
                        match &backed {
                            Ok(backed) => {
                              // ONE single-generation commit (the Ctrl+S
                              // rule, L03): the fit's recipe and the
                              // pixel link land together. The fit is a
                              // SOURCE-based develop by construction (it maps
                              // the source neutral onto the rendition), and a
                              // stale pixels.json link surviving the recipe
                              // write made a reopen render the fit on baked
                              // pixels it was never computed against — so the
                              // link is CLEARED, unless the negative itself
                              // hangs off an in-place master (2026-09-13):
                              // then the fit WAS computed against those
                              // pixels, the ◭ card lands on them, and the
                              // link records them as the ▣ card's own Ctrl+S
                              // would (`inplace`, never `generated`).
                              let commit_res: anyhow::Result<()> = (|| {
                                  autoshade::store::commit_develop(
                                      p,
                                      autoshade::store::DevelopCommit {
                                          recipe: Some(autoshade::pipeline::recipe_store_bytes(
                                              p,
                                              &rep.recipe,
                                              autoshade::diag::stderr(),
                                          )?),
                                          pixels: match negative.as_deref() {
                                              Some(m) => autoshade::store::CommitMember::Write(
                                                  autoshade::store::pixel_source_record_bytes(
                                                      p, m, false,
                                                  )?,
                                              ),
                                              None => autoshade::store::CommitMember::Clear,
                                          },
                                          // R24-4: this worker publishes a
                                          // REVERSE-FIT into the active slot,
                                          // and the strip record's active
                                          // half has to say so — left `Keep`,
                                          // a photo whose record read
                                          // 「original」 reopened as 「▣ 原片」
                                          // holding the fit. Worker thread:
                                          // no live strip to hand over, so
                                          // the shared primitive restates the
                                          // one fact this writer owns (the
                                          // card's id/name/position stand).
                                          variants: autoshade::store::variants_member(
                                              p,
                                              autoshade::store::ActiveWrite::Kind("fitted"),
                                          )?,
                                      },
                                  )?;
                                  Ok(())
                              })();
                              match commit_res {
                              Err(e) => {
                                // A failed store write must NOT discard the
                                // minutes of segmentation + fitting that
                                // already succeeded — same degrade shape as
                                // the backup-gate branch below: the fit lands
                                // on the canvas unsaved.
                                status.push(FitNote::NotPersistedCommit(e.to_string()));
                              }
                              Ok(()) => {
                                persisted = true;
                                if let Some(n) = backed {
                                    status.push(FitNote::BackedUpAs(*n));
                                }
                              }
                              }
                            }
                            Err(e) => {
                                status.push(FitNote::NotPersistedBackup(e.to_string()));
                            }
                        }
                                Ok(())
                            },
                        );
                        if let Err(e) = persist {
                            status.push(FitNote::NotPersistedLock(e.to_string()));
                        }
                    }
                    // Opt-in AI review (LLM-as-a-judge): the vision model
                    // scores how faithfully the fitted render matches the
                    // target look.
                    //
                    // ORDERING, and its history. R20 decided this review runs
                    // AFTER the persist on purpose — informational, never
                    // gating, delaying or failing the fit's landing, every
                    // failure degrading to a status note (docs/ROADMAP.md's
                    // R20 entry; Opus S5 定案). That is still the DEFAULT
                    // path below, unchanged to the byte.
                    //
                    // R23-6 revises it for one explicitly-chosen case: with
                    // 「deep」 ticked the user has asked the reviewer to act,
                    // which it cannot do after the recipe is on disk. The deep
                    // block above therefore reviews BEFORE the persist and may
                    // buy ONE bounded guided retry (user decision 2026-08-17
                    // ⑥). The R20 rule is not repealed — it is now the
                    // behaviour of the unticked box, which is also the
                    // default, and the historical entry stays as written.
                    //
                    // Domain: rep.recipe renders from the source NEUTRAL
                    // (source_preview — the room the composed fit solved in),
                    // so that render vs the target is exactly the pair the
                    // fit's own residual measures.
                    if ai_judge {
                        // The two-paid-calls ceiling, decided by a pure
                        // function so it is a pinned property and not a shape
                        // one has to re-read this closure to check
                        // (R23 review LOW-6).
                        let verdict = match FitReviewPlan::of(&judged) {
                            FitReviewPlan::Reuse => judged,
                            FitReviewPlan::Skip => None,
                            FitReviewPlan::Call => Some(judge_of(&rep.recipe)),
                        };
                        match verdict {
                            Some(Ok(j)) => status.push(FitNote::AiReview {
                                score: j.score,
                                critique: j.critique,
                                // R23-6: SHOWN, never executed on this path.
                                // R20 dropped it silently and the user paid
                                // for it.
                                hint: j.hint,
                            }),
                            Some(Err(e)) => status.push(FitNote::AiReviewFailed(e.to_string())),
                            None => {}
                        }
                    }
                    Ok(FitOutcome {
                        err_before: rep.err_before,
                        err_after: rep.err_after,
                        rationale_notes: rep.notes,
                        recipe: rep.recipe,
                        status,
                        persisted,
                        negative,
                    })
                });
                Msg::Fitted(Box::new(res))
            },
            |e| Msg::Fitted(Box::new(Err(e))),
        );
    }
}
