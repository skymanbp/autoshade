# AutoShade — Architecture

> Status: **implemented** (v1.19.10 — the reverse fit can pick plug-ins by itself (a checkbox, off by default: one is switched on
> when the target is the photo with that light on it), and the layer switch is one slim control;
> v1.19.9 — a custom image request can say where the provider lists its
> models, so Fetch models offers the ones that call takes, and can send the picture's shape;
> v1.19.8 — three light effects come with the app as plug-ins, a
> plug-in picks a range of brightness or of hues on a strip and has its light placed on the
> photo, and the reverse fit searches its sliders better;
> v1.19.7 — a tool the Workshop writes is a control of every photo,
> with its own switch, presets, painted area and place in the reverse fit and the AI edit, and
> the panels keep their explanations on hover;
> v1.19.6 — a card draws and exports every fill layer it holds, each
> charged to the raster budget as the tiles its painted area covers and not as a whole frame, and
> a whole-image adjust of a generated card tells the model to change nothing its words do not name;
> v1.19.5 — the desktop reverse fit can draw its previews on the
> graphics card, lens vignette included, with the processor as the default and the fallback and
> the same result either way;
> v1.19.4 — a card's develop can hold two layers, a base layer for what
> an AI made (a reverse fit's look, a generative fill) and a manual layer applied to the base
> layer's finished picture, each adjustable in the window;
> v1.19.3 — the desktop reverse fit solves toward any card of the strip,
> each rendered as it exports, or toward a picked reference file;
> v1.19.2 — a second export to the destination folder takes the next free
> -2, -3 instead of replacing the first, a mask's shapes are one list of editable parts, and a
> radial's angle turns it rigidly in pixels, older turned radials restated once on their photo's frame;
> v1.19.1 — a Workshop adjust, fill or reimagine takes bench photos the
> photographer names as its references, the planner is told which bench photos it has no picture
> of, and on Windows the desktop app runs one priority class down with its window's thread level;
> v1.19.0 — the Workshop, a fourth mode: a conversation that plans and
> runs the app's own tools, measures and composites two photos, runs steps over every photo and
> carries built-in and custom modules, with the headless `workshop`, `pair` and `module` commands;
> AI Analyze and AI adjust edit the controls with no reverse fit, a reference shares the photo's
> scene and light, the analysis model answers every AI call but image generation, and the models
> folder is a setting;
> v1.18.5 — the shape half of a raster mask's band read is kept between
> develops and the colour field is read on all cores, the picture the same bytes; the desktop app
> asks GitHub for the latest version, once a day at most, and downloads nothing;
> v1.18.4 — a mask's Temp and Tint reach about twice as far and a
> develop saved before draws as it was saved; a slow photo follows a slider in drafts and a
> change to one mask draws from that mask on; an older build's .xmp is read on that build's scale;
> v1.18.3 — an .xmp is an external source: read only on an import
> the user asks for and written only on an export the user asks for, on every surface;
> a save writes the develop alone; a variant keeps the kind it was saved with;
> v1.18.2 — the desktop window: Settings in five pages, a language
> switch on the mode page, one toolbar in two zones, side columns whose width only the
> drag sets, and the Lightroom loss line said at the export hand-off only;
> v1.18.1 — the reverse fit takes the readings of its solve that
> do not depend on each other side by side and uses them in the order it always did:
> the same recipe in less time; a brightness run widened by a merge is read again;
> v1.18.0 — the reverse fit minimises one objective, the
> perceptual distance to the target plus a price for every control off neutral, taken
> on the part of the frame the control reaches; one law admits a control class: it may
> move no brightness-and-hue cell against that cell's own evidence; a local correction
> is judged on its own pixels; the finished recipe is read again as the export renders
> it; colour noise leaves the RAW on the mosaic, at the photograph's own measured
> noise; the sidecar states the lens-correction switch the develop rendered under;
> how far the reverse fit goes is one control with five steps; the AI analysis can
> state the look for the reverse fit to find, kept only when its own review prefers it;
> v1.17.1 — the cast curves close their loop on the finished
> frame; colour bands replace a zone only if the finished frame is no worse; the
> colour-grade wheels obey the strength budget; a channel at the clip in both frames
> testifies to the colour field (since v1.18.0 a channel at the clip on either side); the zone confidence is read on the render that ships;
> our own sidecar is read against the document it was written as; the analyzer and
> the engine render the colour field in one arithmetic;
> v1.17.0 — one develop law for every recipe, a
> camera profile colour data only; dark sensor values signed; lens distortion
> and chromatic aberration by their own knots and the installed profile's
> vignetting; a mask's Color tint; the white balance takes only the colour
> change every brightness range shares and a colour-grade stage carries the
> rest, the mixer solves band hue; the sidecar carries a zone's colour gains as
> that mask's Temp / Tint and names the colour field it cannot carry;
> v1.16.0 — the reverse fit measures the target's geometry
> and pairs in the sensor frame: a lens-corrected export is brought back through
> the profile's own map and its ring outside the field is absent evidence, an
> uncorrected one keeps its geometry, and `apply` with a sidecar stamps the
> lens profile the desktop app stamps;
> v1.15.1 — the six leftovers v1.15.0 recorded are closed:
> both mixer loops bounded, the store allowance held to the folders the store
> owns, a photo-less sidecar read never keeps a loose raster path, redo puts
> the skin guard back with the values, the refusal hints name the configured
> delivery folder, the handover's white-balance gates have an end-to-end
> sample; and the face finder searches small faces in tiles;
> v1.15.0 — the Portraits panel removes blemishes on the
> face only, the face model has a byte-exact copy of ours, a read-through of
> the whole program fixed what it found (stash, guardrail and frame defects,
> three untrusted raster paths, the three faces agreeing), and the cast
> handover keeps step 4b's saturation and passes the white-balance gates;
> v1.14.0 — the Portraits mode adds a panel of face,
> eyes, skin and background tools, the faces found on this computer by
> MediaPipe, and the lens blur can keep the person sharp; Normal numbers a
> second save and previews its AI denoise;
> v1.13.0 — the desktop app opens on a mode page
> (Landscape, Portraits, Normal), Normal being a one-click panel for phone and
> jpg photos; the reverse fit reads white balance and tone from every pixel and
> hands a hue-twisting colour cast to the white balance;
> v1.12.0 — pixel masters live in the store's masters
> folder, not the delivery folder, so cleaning exports never breaks a card;
> v1.11.0 — generative edits through any provider's
> edit call, described as a JSON template in Settings, with the painted area
> shown as a red-marked copy to a provider that takes no mask;
> v1.10.0 — the image role speaks Chat Completions too,
> the request shape detected per endpoint or pinned in Settings; the reasoning
> tiers and the vision flag a `/models` listing names reach the pickers; the
> desktop app's reviewed strings, and a long toast wraps;
> v1.9.0 — a reference library of finished photos
> replaces the style index, and a develop follows it or the typed direction,
> never both; a reference carries its RAW's settings when its sidecar develops
> to it; an AI lens blur from a local depth map; colour themes, one icon set,
> motion and a quieter side panel in the desktop app;
> v1.8.1 — rustls 0.23.45, a dependency update only;
> v1.8.0 — a painted fill is levelled onto its
> surroundings before it is pasted, and with nothing painted the same fold
> edits from words alone, layering only the area the answer changed; the side
> panel keeps a gutter under its scroll bar and draws open folds as cards;
> v1.7.0 — a generative fill lands as a pixel layer over
> the card it was made on (`recipe.pixel_layers`, composited last in the develop
> chain; switch it off or delete it and the photograph is back) and the side
> panel gains three heading levels with no separator lines;
> v1.6.7 — the AI denoise sidecar for baked sources works
> one row of tiles at a time (19 bytes per pixel instead of 83–86, output
> byte-identical) and the reverse-fit fold names and offers its source card;
> v1.6.6 — the six source files over ten thousand lines
> (the develop engine, the sidecar layer, the reverse fit, the zoned fit, the style
> library, the develop store) and the three test files that size are split into
> files, code moved and not edited, every render and sidecar byte-identical;
> v1.6.5 — capture sharpening became a measured law:
> one 61 MP star-field frame at Sharpness 0 / 40 / 80,
> the law's constants fitted per pixel, the dark halo bounded by the pixel's own
> luminance;
> v1.6.4 — the desktop app's side panels lay every text
> verb in a grid cell, the Develop histogram keeps the readable ceiling, and
> each brush tool keeps its own painted area behind its own 「🖌 Paint area」 /
> 「Clear area」 row;
> v1.6.3 — the app's own files read back as the pixels
> it wrote: the engine's sRGB profile reads as the working space, the 16-bit
> profile lattice sits on exact codes, and the stack, heal and clone masters and
> a 16-bit denoise master carry the profile wherever the format holds one; a
> baked `match` source is fitted under the calibration its own saved develop
> carries;
> v1.6.2 — `match --negative <RAW>`: a denoised or
> stacked master is reverse-fitted under its photo's calibration on the command
> line, as the desktop app already did; v1.6.1 — the colour field reads a paired region's
> cells on the pairing where the pixel evidence cannot read them (R42), and the
> 2026-09-24 audit's findings closed: the reverse fit's joint veto, rescore base
> and tone ladder, Upright's keystone row after the turn, the vignette's half
> pixel, orientation-only sidecars read in the photograph's frame, and the
> advisor, style, store, decode, GUI, script and workflow fixes of issues
> #6–#14;
> v1.6.0 — the RAW denoiser is told the true noise,
> place by place, gives back only luminance grain, keeps faint stars with v2 of
> its fine-tune and maps hot pixels in every develop; the camera base look is
> paired like with like and read on block means, and every saved photo gets it;
> sharpening defaults to Lightroom's 40 on a RAW; the develop window sits on the
> declared crop and every saved recipe moves with it; the reverse fit's boundary
> ruler, its re-judgement of shrunk corrections and its colour field at the
> default strength were reworked on the reference pair;
> v1.5.1 — every Lightroom control this app could
> already carry now moves pixels: sharpening and both noise reductions,
> de-fringing and the lateral-CA instruction, Transform and Upright, the
> camera profile, HDR edit mode and imported spot removal; `src/stack/`
> merges a burst of one scene over a single alignment four ways; and the RAW
> denoiser runs weights trained for this pipeline's own stabilised mosaic;
> v1.4.1 — the sensor plane is measured from the
> container before the decoder is asked to allocate it, so a frame past that
> decoder's own ceiling is a named refusal naming the frame and the workflow
> that works instead of an abort, and a CONTAINED panic no longer raises a modal
> saying the app must close; v1.2.4 was the clearing batch: a Linux x64 command-line
> archive and a Metal path the release run measures, a colour-range family beside
> the luminance ranges, the mask pack's measured laws, a sidecar's declared
> orientation choosing the delivered frame, the cast projection's best-paying
> shrink, and a release battery partitioned against the release machine's
> endpoint sensor; v1.2.3 was the hue-fan veto and the cast projection,
> the direction-led Style voice, the range boundary budget measured and kept,
> four rationale notes reaching the Chinese UI; v1.2.2 was the contextual
> boundary budget, the embedded-preview-is-not-the-frame class, the style
> index's one band table, `--xmp-dir` and incremental index builds). The
> reverse-fit's
> in-range estimator is now a PAIRED ROBUST REGRESSION (2026-08-26): on
> same-frame pairs the tone map is estimated from corresponding pixels
> (per-bin Tukey-IRLS means, median start, robust weight × evidence weight),
> candidates are model-selected through the engine's own spline at the map
> points, knots and residual-curve levels outside the measured luma span
> carry no weight, and every hue-damage guard consults a per-pixel voucher
> (robust weight + hue coherence + movement toward the pixel's own paired
> target) so undoing a cast is no longer vetoed by the bands the cast
> invented, while incoherent content divergence keeps every veto. What the
> estimator rejects, and what vouched convergence carried through one-sided
> bands, are both typed disclosure notes. Since v0.35.0, R30 adds
> guarded modern `MaskBrushTable` import, gesture-aware SAM point prompts with
> a scoped cache re-key, and stronger eval/error disclosures. D1 changes angled
> LINEAR masks to the pixel/aspect metric (`ecb6505`). D2 establishes the
> `(i+1)/16` camera-knot law, the Lightroom radial centre and exact-once
> transport (`706ac84`), then splits LINEAR onto the measured H2
> handle-transport topology (`ad6de62`); the two new persisted frame facts are
> deliberate forward schema breaks. This is atop R29's measured radial
> falloff, negative Texture, `.lcp` reader, pixel-centre mask sampling and
> BiRefNet subject path, plus R28/R27's input and safety work. The accepted
> input set remains **24 RAW extensions + 8 baked formats**
> (`decode::RAW_EXTS` / `pipeline::BAKED_EXTS`, one predicate app-wide), with
> nine cameras — one per format — run end to end from CC0 sample files.
> `batch` and `eval` gained **memory-budgeted `--jobs N` parallelism**
> ([`src/jobs.rs`](../src/jobs.rs)): one 61 MP photo's pipeline pass peaks at
> ~1.77 GB of commit charge, so the worker count is capped by free memory and
> DISCLOSES when the cap overrules the flag — the 147-photo eval went from
> ~2.3 h serial to a measured 38 min at `--jobs 3`. The GUI applies the same
> discipline (`src/bin/gui/budget.rs`): a worker paying a full-frame peak
> reserves its bytes first and QUEUES — never refuses, never downscales — while
> free memory cannot carry it beside a 2 GB reserve; a tight machine's rayon
> pool starts at 8 workers; and on Windows the app runs one priority class
> down, only the window's thread level with other programs. Lightroom **brush and AI
> masks are carried first-class** (dab streams and mask intent round-trip
> byte-exact), and an AI mask's alpha is **recomputed locally** by our own
> segmenter, disclosed as a recomputation in both directions and never passed
> off as Adobe's raster. The style index can additionally rank by a **SigLIP 2
> embedding**. The photographer's own **90° quarter turns** compose into the
> EXIF orientation rather than adding a second rotation stage (§4.4). And the
> radial frame constant `xmp::LR_MASK_FRAME_SCALE` fell from 1.032 to **1.0**:
> the measured 1.032 turned out to be ONE frame's Adobe lens-profile warp
> mistaken for a universal affine, so an imported radial now renders at the
> geometry the sidecar actually stores instead of 3.2 % dilated (§「The radial
> ellipse, measured」). v0.27.0 — R21: deleted version snapshots STAY
> deleted. One root cause, three resurrection arms: the backup gate's only
> "already preserved" dedup witness was the deletable snapshot itself,
> `claim_version` re-issued a freed number (max+1) so the reborn snapshot
> wore the deleted label, and the legacy `./out` migration re-published a
> deleted `v<N>` from the retained legacy file on every open. One
> mechanism closes all three: a delete registers its number + content
> fingerprints (raw bytes / structure + raster bytes / xmp) in the
> develop's permanent `.deleted-versions.json` — numbers are never
> re-issued, the gate stops AUTO-preserving explicitly discarded content
> (a discard record, not a recovery copy; explicit 「＋ Save as version」
> stays ungated), and the migration skips burned numbers (§4.4/store).
> v0.26.2 — R20: the VISUAL JUDGE role closes the
> first pixel-level loop on AI output (`advisor::judge`, §3): interactive
> analyze renders the verified proposal and has the vision model score it
> — a low score buys ONE guided revision, adopted only if it re-judges at
> least as high (do-no-harm; batch/eval skip the paid loop); the
> reverse-fit gains an opt-in AI review (GUI checkbox / `match
> --ai-judge`) scoring target-vs-fitted match 0-100; the judge sits at
> the END of the look-mutation chain (post style-distillation, WB anchor
> from the one hoisted calibration snapshot, refine masks carried into
> the render clone) so the judged render IS the delivered look; the
> histogram evidence now carries luma quantiles + per-channel means.
> v0.26.1 — R19: every remaining recorded item
> closed — the zone skip line and acceptance floor are split so nothing
> fixable is declined untried, the misprediction gate's anchors are
> measured in BOTH solve domains for all five real pairs, and the
> Generate button's row math is exact (measured label + owned margins,
> one-line by fixture). v0.26.0 — R17+R18: the reverse-fit's tone
> evidence polices its own identification (a misprediction gate falls the
> solve back to full-pixel CDFs when "grey" stops naming the same pixels
> on both sides, with real-pair anchors on both flanks of its ceiling),
> residual-curve knots follow the LUT's output spacing, the rotation
> census exempts sub-visible cast-inversion pass-through, and the zoned
> gate gains an absolute matched floor with an EV companion — an
> already-matched zone is left alone and says so (§4.8). v0.25.0 composed
> the photo's calibration into the closed-loop solve: every candidate
> render is the canvas's one-pass `user(base(x))`, the residual numbers
> describe exactly what the user sees (pinned to 1e-6 by a unit test)).
> The full decode →
> advise → verify → render
> pipeline ships across three front ends — a native desktop GUI (`autoshade-gui`,
> egui/eframe, which links this library in-process), the local web UI (`serve`),
> and the CLI — plus AI denoise (a DRUNet sidecar on the RAW sensor mosaic,
> SCUNet on baked sources), the PNG/TIFF
> baked-source mode, style retrieval, XMP sidecars (global + local masks),
> experimental generative edits, an optional pixel-**heal** retouch mode (§4.7)
> the deterministic look **reverse-fit** (§4.8) and the local server's refusal
> model (§4.9).
> Every plain `cargo test` compiles the tests at opt-level 2 (`[profile.test]` in
> Cargo.toml, since 2026-09-11) with debug assertions and overflow checks kept on;
> unoptimised the library suite took 4014 s on the 16-thread release machine,
> optimised 325 s (`scripts/release_battery.sh` already ran `--release`, so the
> slow trips were the lane, merge and CI debug-asserts ones).
> The battery is one command, `scripts/release_battery.sh`: a **default** lane
> (`cargo test`, the corpus variable unset), a **gui** lane (the
> `autoshade-gui` bin under the `gui` feature) and a **calib** lane (the
> library a second time with `AUTOSHADE_FIT_CALIBRATION_DIR` at the p36-p39
> corpus and `--nocapture`, which is the only way a skipped test's own line
> reaches the transcript at all), each in its own target and data directory
> and all three in parallel — or one after another under `BATTERY_SERIAL=1`,
> for a card that cannot hold two lanes' models at once (a process keeps one
> model resident at a time, `with_model_slot`; the lanes are separate
> processes). Both library lanes run the suite as ONE PROCESS
> PER TOP-LEVEL MODULE (`lib_by_module`): an endpoint-security sensor on the
> release machine (CrowdStrike Falcon) terminates a single process that runs
> the whole suite — its own event channel says so, ID 9 "terminated because
> malicious behavior was detected", at the second of every one of eleven
> deaths on 2026-09-02 (exit status `0xE0000027`; the suite writes and runs
> sidecar stubs, spawns copies of itself, kills job objects and hard-links
> files, a malware-shaped chain to a behavioural model) — while any module
> alone stays under its threshold (37 of 37 measured). The module list is
> the harness's own `--list`, every name runs exactly once, and the counts
> are summed by suite into the one `test result:` line the gate reads; the
> CLI, contract and doc-test suites run as cargo runs them. It refuses to
> start at all when the corpus is
> absent, because a battery whose corpus-gated tests skip is green for the
> wrong reason; it writes a `=== name ===` transcript that
> `scripts/check_docs.py --gates` reads the counts and the lane set back out
> of, and it prints the by-name test-set difference against a saved baseline.
> After the lanes it runs three script gates — `audit_i18n.py`, the font
> subset check and, since 2026-10-02, `check_doc_drift.py` (every path, code
> symbol, link and tier count the living documents name exists in the tree;
> CI's `docs` job runs it on every push) — and a gate that exits non-zero
> fails the battery like a lane.
> `scripts/roundtrip_gate.py` is an optional developer instrument (Photoshop
> with Camera Raw, driven through `scripts/acr_render.ps1`), not part of the
> release battery.
> 2437 library + 37 CLI + 538 GUI + 2+2+1 contract tests are enumerated in the GUI
> build; the library result is 2413 pass + 24 `#[ignore]`d forensic probes and
> the GUI result is 521 pass + seventeen ignored (an explicit scratch-recipe export
> probe, a table of a selected mask's row widths and the offline panel, window, mode-workspace, Settings, controls-width, library, Versions-section, .xmp-question, selected-mask, Updates-row, Workshop, two-photo, modules-fold, mask-parts and Plug-ins screenshots) in the ordinary battery. One of the
> ignored library names was not a probe: the production reverse fit end to end on a small
> synthetic stated-look pair, ignored for its duration (most of an hour) and run by name for a
> release (retired with the stated look in 2026-11). The one CLI name added for v1.6.2 is the `--negative`
> refusal pair (a RAW source, a baked negative); the library and GUI lists are
> v1.6.1's. For v1.6.3, four library names (decode: the 16-bit profile lattice
> hands an identity transform its pixels back, a file tagged with the engine's
> own sRGB profile reads back bit for bit; pipeline: a pixel master carries the
> working space's tag and reads back exactly; denoise: a deep baked denoise
> master carries the working space's tag) and one CLI name (a baked `match`
> source is fitted under the calibration its own saved develop carries); the
> GUI list is v1.6.1's. For v1.6.4, three GUI names (every side-panel text verb
> is laid in a cell and the three sections align; each tool keeps its own
> painted area; arming a brush sweeps the other tools and putting it away ends
> a mask session — this last replacing the R22-3 pin on the retired 「Paint
> mask」 checkbox, so +3 / −1 by name against v1.6.3). For v1.6.5, one library
> name (the dark halo digs with the pixel's own luminance — the measured
> sharpening law's luminance-bound dark cap); the CLI list is v1.6.3's. For
> v1.6.7, one GUI name (the reverse-fit solves from the picked source card —
> automatic, the ▣ card, another ◈ card, and a pick that is not a source or
> is gone falling back); the library and CLI lists are v1.6.6's. For v1.7.0,
> three library names (a fill layer's composite at its own size and resampled,
> the develop drawing a layer / skipping an off or unreadable one while an
> export refuses it, and the layer list's round trip and clamp) and three GUI
> names (the From menu ending on the verb row's edge, the AI title out-ranking
> its folds under two group heads with no separators left in the side panels,
> and a fill landing as a layer on its own card), one GUI name retired (the
> fill landing as a new ✨ card). For v1.8.0, one CLI name (the manual's CLI
> synopsis matches every subcommand's clap flags — the doc-drift gate's half
> that needs the clap tree), six library names (a fill levelled onto its
> surroundings, pull-push keeping known cells and filling holes from their
> rim, the found area being the changed block and not the drift, a sky-sized
> edit read as the edit, a maskless edit sending no mask and layering only
> what changed, and the ignored tuning bench on real answers) and two GUI names
> (no side-panel text runs under the scrollbar, and the ignored offline panel
> screenshots). For v1.19.4, by name against the v1.19.3 battery: library +74 / −1 — added by
> module: recipe:: +20, render:: +12, pipeline:: +11, xmp:: +9, store:: +8, workshop:: +5,
> face:: +3, fit_zoned:: +2, library:: +1, paste:: +1, segment:: +1, serve:: +1; the CLI list is
> v1.19.3's; GUI +51 / −0 (the layer row and its switch, where a fit, a fill, a mask job and an
> AI adjustment land, what a save keeps of a develop it could not read, the Workshop on a
> two-layer card, and the .xmp export of one); one recipe test was renamed
> (absorb_folds_all_four_fields… is now absorb_folds_every_field…).
> For v1.19.2, by name against the v1.19.1 battery: library
> +9 / −0 — added by module: render:: +8, pipeline:: +1; the CLI list is v1.19.1's; GUI +8 / −0 (a second export, the
> side panel's drag, the mask overlay, a mask's parts and the turned radial on the canvas). For v1.19.1, by name against the v1.19.0 battery: library
> +15 / −0 — added by module: workshop:: +6, generative:: +5, pipeline:: +3, advisor:: +1; the CLI list is v1.19.0's; GUI +5 / −0 (four on the Workshop's
> reference photos, one on the window thread's priority). For v1.19.0, by name against the v1.18.5 battery: library
> +280 / −47 — added by module: pipeline:: +95, pair:: +67, workshop:: +47, advisor:: +40, custom:: +13, formula:: +7, library:: +6, config:: +5;
> removed: the nine tests that read the Lightroom export pack and the
> sidecars Lightroom rewrote, which are no longer on the project's machine, and 38 of the three-way analysis method and the scene-only reference ranking this release takes out (pipeline:: 21, advisor:: 16, library:: 1);
> CLI +7 / −1; GUI +70 / −2, three of the added
> ignored (the offline cameras for the Workshop, its two-photo steps and its
> modules fold). For v1.18.5, by name against the v1.18.4 battery: library
> +27 / −0 — sixteen in the renderer (fourteen on the planes the band read
> keeps: a develop with them kept is the develop from nothing bit for bit,
> each input a kept plane is kept under, the second sight, the bound on what
> is held and its giving back; two on the colour field and its guide read
> side by side being the serial read bit for bit) and eleven on the update
> check (the version compared number by number, a tag or a reply that is
> refused, the size bound, the timeout, the page kept inside the repository,
> the request's two headers); the CLI list is v1.18.4's; GUI +9 / −0 — eight
> on the update check's rules (the switch and the environment variable, once
> a day, one notice, a skipped version, each outcome of Check now, an older
> settings file, a late answer) and one ignored (the offline camera for the
> Updates row). For v1.18.4, by name against the v1.18.3 battery: library
> +37 / −0 — fourteen in the renderer (ten on the frames a mask resumes
> from: a pass resumed from one is the pass from nothing bit for bit, what a
> frame is kept with, the bound on what is held; four on a mask's Temp and
> Tint read on the scale the recipe states, one of them an ignored measurement
> over many masks), fourteen on the .xmp (an older build's sidecar imports to
> the picture it had, a number set in Lightroom stands, a recoloured mask's
> three numbers by its writer and by whether the file carries the document as
> written, the store's own .xmp carried over once), two each in the recipe
> (the stamp, the one carry-over), the store and the web server, and one each
> on the AI reply, the Portraits warmth limit and the pipeline's doors; CLI +1
> (`apply` reads an older build's recipe on this build's mask scale); GUI
> +18 / −0 — ten on the draft a slow photo is drawn in while a slider moves
> and the full frame that settles it, four on an older build's develop
> opening unedited on this build's scale and the slider showing the number it
> holds, two on a selected mask's rows fitting their column, and two ignored
> (the offline camera for a selected mask's rows and a table of their
> widths). For v1.18.3, by name against the v1.18.2 battery: library
> +26 / −16 — thirteen in the store (an .xmp beside a photo is reported and
> asked about once per version of the file, never adopted; a develop commit
> has no .xmp member; a clear with nothing stored writes nothing; a test
> build never resolves the per-user store), nine in the pipeline (the import
> and export doors, a save retiring the stale stored .xmp) and four in the
> web server (a save writes no .xmp, the export download), against nine store
> and seven pipeline names of the automatic sidecar readers and writers,
> removed with them; CLI +1 (`export-xmp` writes the saved develop and
> refuses AI pixels); GUI +39 / −6 — sixteen on the .xmp (opening never
> adopts one, the question and its one landing, the export from the canvas,
> the import, no save path leaving an .xmp in the store, the badge), fifteen
> on a card keeping its kind and the one-time repair of a second Original,
> four on the Versions section, one on the face Chinese punctuation is drawn
> from, one on the test program's own store, and two ignored offline cameras
> (the Versions section, the .xmp question); the six removed read the
> adoption of a sidecar or an embedded packet on open, the projection a save
> published, and the card list the Versions section used to repeat. For
> v1.18.2, by name against the v1.18.1 battery: GUI
> +24 / −2 — four on the Settings window's five pages, three on the mode
> page's language switch, six on the toolbar and the library line under it,
> three on the controls column (every row in place at any width, one look
> per kind of input, a disabled button's plate), one on the library column
> (one layout in every state), four on the Lightroom loss line (said only
> at the hand-off; two of these replace the two names removed, which read
> “save” where they now read “hand-off” and “loss line”) and three ignored
> offline cameras (the Settings pages, the controls column across its
> widths, the library column); library and CLI unchanged. For v1.18.1, by
> name against the v1.18.0 battery: library
> +6 / −0 — four in `fit` (a solve read side by side is the solve read in
> turn: the elimination, a solve from the base, and a whole fit in both modes;
> and what is read ahead is found by the recipe it was read for),
> one in `fit_zoned` (a run widened by a merge is read again on the bins it
> holds) and one in `panic_guard` (work handed to another thread runs under
> its caller's containment); GUI and CLI unchanged; the names read as for
> v1.18.0 (below). For v1.18.0, by name against the v1.17.1 battery: library
> +243 / −83 — the 243 added: 56 in `fit` (28 on the joint solve and the
> validity law, 13 self-consistency cases and measurements, 6 on the asks
> curve, 4 on the mixer's paired solve, 3 on the strength steps, one each on
> the report and the solver), 43 in `denoise` (38 on the colour-noise stage
> in linear light, 5 on its noise model), 41 in `render` (a raster mask's
> soft edge read by what lies under it, and the colour-noise stage's place in
> the develop), 36 in `pipeline` and 20 in `advisor` (the AI analysis: the
> stated look, its judge, and the review that keeps today's develop or takes
> the stated one), 31 in `fit_zoned` (local corrections judged on their own
> pixels, the colour field's pairing rule, a mask's colour found again, a
> zone's account kept beside the band that ships its correction), 10
> in `fit_field`, 2 each in `xmp` and `fit_cells`, one each in `recipe` and
> `correspond`; the 83 removed are the tests of the gates the law replaced —
> 61 in `fit` (the cast vetoes and their projection, the
> cast-to-white-balance hand-off walk, the rotation and foreign-hue checks,
> the stage and terminal do-no-harm checks) and 21 in `fit_zoned` (the
> acceptance arms and the composed-frame regression checks) — and one in
> `pipeline` (the AI review's earlier rule for replacing a recipe);
> GUI +4 / −0 (the reverse fit's step and the analysis method in the saved
> settings); CLI 26 → 28 (`match --level`, `analyze --approach`). For this
> release no local three-lane battery was run: the names are those the
> Windows test program lists, the suite ran on the online runners (Linux and
> macOS), and the names that exist on Windows only were run here by name. For
> v1.17.1, by name against the v1.17.0 battery: library
> +8 / −0 — the 8 added: 3 in `xmp` (our own sidecar over a Lightroom base
> reads back as the develop it carries, a later Lightroom edit to a
> base-carried key still wins, a written record that does not verify is
> disclosed and dropped), 2 in `fit_field` (a channel clipped in both frames
> testifies and keeps its colour, the engine renders the analyzer's field bit
> for bit), 2 in `fit_zoned` (the bands replace the single zone's account too,
> a zoned fit's confidence is read on the render that ships), 1 in `fit` (the
> grade wheels obey the strength budget); nothing removed; GUI +0 / −0;
> CLI 26 → 26. For
> v1.17.0, by name against the v1.16.0 battery: library
> +92 / −22 — the 92 added: 44 in `render` (the one develop law and the
> profile stage as colour data, the base curve as every recipe's start, the
> point curve as one law, chromatic aberration by its own knots, the linear
> and radial mask handles under lens geometry, the Color tint), 13 in `fit`
> (the white balance that takes only the colour change every tonal region
> shares and the split tone that goes to the grade wheels, the cast-to-white-
> balance hand-off walk, the two-temperature pair, the mixer's band hue and
> its withdrawals, the p41 pin under the brightness-common white balance),
> 7 in `dcp`, 6 in `xmp` (profile strengths named with their profile, the
> tint keys), 6 in `fit_zoned`, 5 in `lensmeta`, 5 in `lcp`, 4 in `pipeline`
> (the target paired in the corrected frame), 1 each in `recipe` and
> `fit_field`; the 22 removed: 15 in `render` (the profile's own tone stage
> and baked Look halves, the composite chromatic-aberration zoom, and the
> mask-handle tests the lens-geometry rewrite replaced), 5 in `fit` (two
> hand-off premises re-derived as the walk tests, the mixer-bound tests
> re-derived as withdrawals, and the test that the mixer never rotates a
> band — it now does), and 2 in `pipeline` (pairing in the sensor frame,
> replaced by pairing in the corrected frame); GUI +5 / −0 (the prompt after
> 「AI generate」); CLI 26 → 26. For
> v1.16.0, by name against the v1.15.1 battery: library
> +5 / −0 — all 5 in `pipeline` (a lens-corrected target is paired in the
> sensor frame; an uncorrected target keeps its evidence and drops the
> profile geometry; the ring outside a moved target is absent, not a
> refuser; a calibration with no geometry leaves the pair as it was; no zone
> pair weight survives where the target is absent); GUI +0 / −0; CLI 25 → 26
> (`apply` with a sidecar stamps the lens profile the desktop app stamps). For
> v1.15.1, by name against the v1.15.0 battery: library
> +7 / −0 — 3 in `fit` (the mixer stage's do-no-harm loop and the
> mixer-against-its-absence loop stop at the 16-round bound when nothing
> descends; a handover white-balance candidate refused by the stage's gates
> from the public fit entry), 2 in `pipeline` (a store root above the
> photo's folder does not open the library; the refusal hints name the
> configured delivery folder) and 2 in `xmp` (a read without a photo never
> keeps an unanchored raster path; a photo-less merge still preserves an
> untouched import with a bare raster); GUI +3 / −0 (redo after switching
> the skin guard on turns it back on; undo and redo of a value edit keep the
> switch the user set; a new edit after undoing the switch-on drops its
> redo); CLI unchanged. For
> v1.15.0, by name against the v1.14.0 battery: library
> +21 / −0 — 3 in `fit` (the do-no-harm loop descends when the handover
> would re-raise saturation, stops at its bound when nothing descends, and a
> handover white balance the stage would shrink is refused above default
> strength), 3 in `retouch` (the limit mask keeps the spots whose centres it
> holds, heals the spot inside it and leaves the one outside, and without a
> limit the heal is byte-identical), 3 in `store` (depth, protect and layer
> paths refused at load like a mask path, round-tripping relative, frozen by a
> version snapshot), 3 in `pipeline` (a relative out inside the photo's own
> folder refused, an analyzed develop over a generated master clearing the
> projection, the write path naming the global controls the sidecar cannot
> carry), 2 in `segment` (a RAW source's mask frame is its sensor develop and
> its cache key names that frame), 2 in `serve` (an already-denoised card not
> denoised again on export; the web develop path resolving AI masks before it
> renders), 1 each in `denoise` (both denoise bridges wait for the model
> slot), `embed` (the face bundle has a copy of ours), `face` (the skin seed
> taken from the developed frame it is matched on), `segment` again
> (`segment_file` waits for the model slot) and `xmp` (the payload carries
> depth, protect and layer paths bare and refuses a share); GUI +13 / −0 (the
> blemish remover greyed without a face and healing held to the face with the
> landing counting the spots; apply-to-every-photo replacing unsaved work left
> on another photo; the AI portrait look, a paste and entering Portraits all
> holding the skin limits on disk and never changing a value pushed in
> Landscape; undo to an edit past the limits keeping redo; reading the
> reference folder locking the work and landing on its own photo; the noise
> switch keeping the look's undo history; a search that finds no face taking
> the old face masks away; a Normal save remembering its folder; a Lightroom
> AI mask and a face intent without a raster re-derived on open and on export;
> the skin seed sampled from the frame the recipe develops before the Skin
> mask); CLI unchanged. For
> v1.14.0, by name against the v1.13.0 battery: library
> +24 / −0 — 14 in `face` (a sidecar result parses and a malformed one is
> refused whole, the face and eyes masks fill, feather and union every face
> and land in the same place at any size, a concave outline keeps its notch,
> the skin seed and the four portrait masks, the skin guardrail's limits and
> which masks it holds, face intents outlined once and cached or taken out
> and named when there is no face, a face intent surviving the recipe file's
> path anchoring, a missing sidecar named with its override, the run going
> through the shared model sidecar), 4 in `render` (a blur without protection
> draws the pixels it drew before, a protect mask keeps its white sharp, the
> develop reads the protect mask and never blurs past a missing one, the
> field is absent unless used), 2 in `recipe` (every mask role round-trips;
> an older reader refuses a portrait role by name), 2 in `advisor` (portrait
> mask intents resolve locally by role; the portrait look asks for the
> portrait masks under the guardrail), 1 in `pipeline` (a numbered claim
> counts up beside the name and never replaces) and 1 in `xmp` (portrait
> roles round-trip and an unknown role tag reads as custom); GUI +13 / −2
> (the Portraits panel's four groups, its place at the top of the sidebar,
> the greyed groups without a face, every control writing its field on its
> role, the found masks landing and refreshing in place, the guardrail on
> user and AI writes and a saved edit beyond the limits opening unchanged,
> the AI portrait look; Normal's second save numbered and never replacing,
> a save into the photo's own folder refused plainly, the noise switch being
> the Retouch denoise and round-tripping, the marker following the card on
> screen, the noise lines saying it takes a moment — the last two replacing
> the refusal-to-replace and applied-at-save names); CLI unchanged. For
> v1.13.0, by name against the v1.12.0 battery: library
> +49 / −3 — 29 in `fit_zoned` (the local-contrast stage's band readings and
> refusals, the shaped ramp bands and their partitions, the boundary judged on
> its mean, the distribution-matched tone arm, the footed cell share, the
> one-code colour step, an alpha dip that is not a boundary; three subzone
> names retired for the ones that replaced them), 9 in `fit` (the hand-off of
> a hue fan to the white balance and its tie-break, the chromaticity vouch, a
> sliver that does not veto, the share a refused white balance ships, the
> spline refinement), 5 in `advisor` (the unlocked nullable controls, the
> mask intents, the six presets), 2 in `library` (a second library file by
> name), 2 in `pipeline` (the adjust envelope, the carried unlocked controls),
> 1 each in `fit_field` and `render`; GUI +20 / −1 (the mode page, the Normal
> mode's four groups and their plain words, the AI area's five folds replacing
> the four); CLI unchanged. For
> v1.12.0, by name against the v1.11.0 battery: library
> +1 / −0 (`pipeline`: every pixel master is claimed in the store's masters
> folder, never the delivery folder) and GUI +2 / −0 (a ▣ card whose master
> was deleted works from the photo file again; no grid button reaches past
> the narrowest panel, laid out in the app's real fonts); CLI unchanged. For
> v1.11.0, by name against the v1.10.0 battery: library
> +7 / −0 — six in `image_endpoint` for the custom image-edit template (the
> settings example parses, the painted area reaches a provider with no mask
> parameter as a red-marked copy only when there is one, placeholders expand
> once, templates that could misroute the key are refused, replies read by
> pointer or as the body, the answer resized only at the same aspect) and one
> in `generative` (one JSON POST with the template filled in, and the
> subscription bridge still sent OpenAI's call); GUI and CLI unchanged. For
> v1.10.0, by name against the v1.9.0 battery: library
> +5 / −0 — four in the OpenAI provider for the image role over Chat
> Completions (the fallback from a missing `/responses`, the learned family
> not probed again, an explicit Chat family that drops a refused contract,
> the extractors reading the Chat shape) and one in `openai_models` for the
> tiers and the vision flag a listing names; GUI +1 / −0 (the listing's
> capabilities reaching the pickers); CLI 25 unchanged. For v1.9.0, by name
> against the v1.8.0 battery: library
> +26 / −160 — 143 names retired with the modules the reference library
> replaced (style 106, mask_habit 29, style_cache 5, content_cache 3) and 17
> with the style index's callers (pipeline 8, describe 4, embed 2, and one
> each in serve, the judge and the OpenAI provider); the 26 added are the
> reference library's 11, the lens blur's 7 (render 5, depth 2), pipeline's 4
> (the either/or guide among them) and one each in serve, describe, the judge
> and the OpenAI provider. GUI +20 / −7 (the seven renamed or replaced with the
> reference library, the colour themes and the controls panel's width), CLI
> +1 / −4 (the four `style-query` names retired with the command, one for
> `library-search`'s notes). Counts
> refreshed 2026-09-24 for v1.6.1 (the
> 2026-09-24 audit's findings closed, issues #6–#14): +81 / −1 by name against
> the v1.6.0 tag (`00d3d09`), listed by the test harness itself on both trees
> (the v1.6.0 list saved on its release day) — eighty-one library names: the
> audit sessions' fifty-five (advisor: a refine echoing a base mask name keeps
> it byte for byte, in the client and through projection, a refusal part is the
> model's own failure and not a shape mismatch, a JSON body past the cap is
> reported as over the cap, a non-UTF-8 status body still reaches the
> negotiation; config: a non-UTF-8 settings file is handed to the rescue with
> its bytes intact; correspond: two fits in one process stage under distinct
> names; dcp: table dimensions that overflow usize are refused as such; decode:
> decoder and baked-reader construction each have one door; describe: an
> unusable batch is refused and its scratch removed, the description bound holds
> at the cap with a gap pending, the water fill fills the cap when the own group
> is the largest; embed: a vocabulary score that is not a number is refused by
> name, an unusable answer is refused and its scratch removed at every door;
> fit: a luma-range label names the bins actually folded, the Atmosphere luma
> veto withdraws the white-balance clamp fact with the white balance; zoned:
> every typed free-mask refusal reaches the ledger under its label, a plane of
> another geometry is skipped instead of indexing past the partition;
> generative: the flex size never exceeds the ratio bound; pipeline: a
> directory first met past the depth cap is still scanned from a shallower
> path, the domain note describes the recipe after the carry-over; rationale: a
> URL scheme is not a drive letter, exit codes are read from the word exit;
> recipe: a colour field that lies about its shape neither renders nor survives
> clamp, clamp bounds the camera profile and the creative look like everything
> else; render: the LR pack lists only the spelling its readers open, a
> smallest eigenvalue a hair below zero is rounding and not a refusal, Level on
> a 3:2 frame keeps right angles right, Vertical with no vertical point is
> refused and not answered sideways, the tone lookup passes white through and
> starts where the curve does, a RAW without a colour matrix names the missing
> matrix, the engine's active flag reads the render's own noise gate; retouch:
> a spot with no room for a donor is left untouched and not counted; serve: a
> corrupt central recipe outranked by a legacy copy is disclosed, a non-UTF-8
> request body is the client's error; stack: the residual field is read from
> split planes bit for bit; store: a gallery import restores the .bak survivor
> before publishing legacy bytes, a resume that lost the race copies nothing
> over the finished adoption, a wait-mode touch queues behind a held adoption
> lock, deleting a version that does not exist leaves no marker and burns
> nothing; style: a build without the description pass carries the previous
> prose forward, a build without vectors keeps the stamp of the looks it merges
> over, a look build that fails early leaves no vocabulary scratch, a manifest
> that cannot be written still closes the describe stage, a stale vocabulary
> strips the RAW half of its scores and tags, a vector from another checkpoint
> is refused at the digest door too, no hubness is named for a pair with no
> cosine, only a build that staged frames rewrites the exemplar cache; xmp: a
> claimed name whose write fails is released and not left half-written, a
> recipe that inflates past the ceiling is refused as too large and not as
> corrupt, a shared raster that cannot be embedded is a loss for every mask that
> names it, a conflicting crs binding discloses no mask or global losses, a
> rotated left-over-right crop the reader accepts is not disclosed, an
> unmodelled key is named whatever XML whitespace precedes its equals sign, the
> crop-overshoot note counts pixels of the straightened frame) and the
> close-out's twenty-six (advisor: a judge reads "too weak" as a push and not
> a pull-back, a chat refusal is named as a refusal; decode: a TIFF profile tag
> of the wrong type is a hard error and not an untagged file; fit: a flat side
> reads through the energy term alone, a rescore measures against the base the
> caller names, an HSL move is not a detail-only companion, the joint veto is
> wired at both terminal sites, a withheld colour channel is exactly unity
> under every shrink; the colour field: an unsolvable field is
> disclosed and not silent, the do-no-harm judges a custom region mask too, a
> cell the pixel evidence cannot read is read on its region pairing; cells:
> the layout reading raises weight only inside the pairing and only upward;
> recipe: Transform Scale is clamped to Lightroom's band, Upright matrices past
> the sixth are dropped; render: the vignette is sampled at the pixel centre,
> Full squares a turned keystone with no residual convergence, the keystone row
> converges the turned points and not the unturned ones, an inverted component
> without its raster covers nothing; store: a gallery import leaves a cleared
> develop alone, a pristine card without a pixel record hands its identity to
> the fresh master card; style: a merge across two embedding models drops the
> other model's vectors, RAW exemplar tags are bounded at the door, the walk
> steps over a dangling link; xmp: a mask naming one missing raster twice loses
> it once, an orientation-only sidecar is read in the photograph's frame, the
> census has no false rotation loss beside a readable RAW) — and eight GUI
> names (the audit sessions' seven: a clone on a turned photo is refused before
> it asks for a source point, a turn rebinds the paint canvas to the transposed
> plate, an unreadable central XMP is reported and not folded into a no-op,
> every pixel worker refuses a turned photo, every window in the app carries a
> fixed egui id, the strip restored from the record clamps each recipe, the
> range reference is one builder with every geometry field stripped; and the
> close-out's one: a mask refine on a turned photo is refused before it spawns).
> One library name left since v1.6.0, replaced by the test named beside it: the
> style build's carry-forward of the previous embedding pass (now the
> description pass carrying the previous prose forward). At v1.6.0 (2026-09-23)
> the battery was 1683
> library + 25 CLI + 215 GUI + 2+2 contract tests, 1668 and 214 of them
> passing beside the same ignored probes: +39 / −5
> by name against the v1.5.1 tag
> (`1a122c0`), listed by the test harness itself on both trees on release day — thirty-nine library
> names (the four laws of the luminance return: a full clean is bit-exact and
> never develops the original, grey noise returns at the exact share while
> pure chroma returns nothing, the return keeps chroma and obeys the luminance
> law, sRGB and wide exports carry the same linear grain; the thirteen hot-site
> tests: strong isolated sites on every phase are mapped while border and
> faint ones are not, a star with bright edge neighbours is left alone, the
> mapping is unconditional and precedes every reader of the mosaic, a Bayer
> frame is mapped without being asked while other sensors are left alone, the
> network median equals the sorted middle pair everywhere, the local spread is
> the MAD of the neighbourhood that can move, a rough neighbourhood raises the
> bar and a flat one does not, flat ground is judged by its tile, a part-blown
> tile is measured on the samples that can move, a site on clipped ground is
> not judged, a bright structure in dark tiles is judged by its own
> brightness, a witness at white cannot vouch and a lit diagonal speaks, a
> witness is heard at its tile's sigma; the five of the base look's pairing:
> the estimation base is the picture the camera drew, a corner lift the camera
> never made does not become tone, the lift is made on the sensor frame and cut
> to the camera's afterwards, a pair that cannot say keeps the picture the
> sensor saw, the three open paths share one base-look entry; the extra plane reserved
> before the RAW ceiling; and the cleaner receiving the whole output with the
> container's floor kept; and, since that refresh, the fifteen of the closeout
> lane: a curve saved under an earlier calibration era is re-estimated and an
> empty one is not; the sharpening amount defaults to Lightroom's RAW forty and
> to nothing on a baked raster, and an absent amount leaves the sidecar to
> Lightroom while a real zero is stated; the seven of coordinate era 2 — an
> era-zero recipe on a rotated RAW turns and translates in one pass, the era-two
> migration translates geometry and rewrites rasters once, a raster shift reads
> the picture where it came from, raster masks are left for their owner to
> rewrite, a recipe shift moves every carrier and round-trips, `orient_vector` is
> the linear part of `orient_point`, and the legacy window shift is the declared
> origin only where rawler cut from the corner; R39's two — a shrunk correction
> is held to do no harm, not to the arms, and the refusal of shrunk zones judges
> each zone against the shipped set without it; R40's two — a scene gradient
> under a hard raster buys no budget, and neither a collar nor a persistent ramp
> funds a step at the contour; and R41's — the colour field ships from the
> default strength and not below) and one GUI name (preference era one resets
> the raw dials and keeps baked choices). Five library names left since v1.5.1,
> each replaced by the test named beside it: R40's two (a ramp earning budget
> only past the collar; a scene gradient earning its own slope budget), R41's
> (the colour field shipping only past the default strength), era 3's (the
> pre-era fingerprint separating washed from tuned) and era 2's (raster masks
> reported, not turned). At v1.5.1 (2026-09-20) the battery was 1649
> library + 25 CLI + 214 GUI + 2+2 contract tests, 1634 and 213 of them
> passing beside the same ignored probes: +23 / −1 by
> name against the v1.5.0 tag (`dfd9fa4`), listed by the test harness itself on
> both trees — nine library names (four pins that hold every pinned download to
> a copy of ours, a full-length mirror coordinate and ours-before-upstream; the
> three whole-image adjust tests: no mask and the whole frame kept, a blank
> prompt refused before anything is bought, the divergence measured against the
> image that was sent; the lens profile's as-opened truth table; and Lightroom's
> own HDR sidecar read back as the mode and headroom it states) and fourteen GUI
> names (the button-row width ceiling, the Lens / Export / AI header rules, the
> five preference-era tests, the adjust fold's landing, enablement and region
> hint, and the paint-presence scan count with the census of its write sites);
> the one removed name is the test that pinned a saved strength dial lighting
> the AI dot, replaced by the user's ruling that the dot reads this photo only.
> Before that, counts were refreshed 2026-09-18 for v1.5.0: +249 / −11 by
> name against the v1.4.1 tag (`af7f25e`), taken statically between the tag's
> source and the v1.5.0 tree (1718 → 1728 `#[test]` functions) — seven library pins
> in `denoise` (the mosaic facts read off a sensor's CFA and levels, the four
> refusals for a sensor that carries no 2×2 Bayer mosaic, a zero strength
> spawning nothing, the product replacing the samples in place or being
> refused with them untouched, the hook running before demosaic, and the RAW
> sidecar's pins and shared default) and four GUI pins (a denoise landing as a
> new ◈ card with the source card and the ▣ negative untouched, the negative
> master preferring the ◈ card, a ◈ card round-tripping through the strip
> record, and the export-time denoise sitting out on it); the one removed name
> is the in-place denoise test the ◈ card replaced.
> Before that, counts were refreshed 2026-09-15 for v1.3.5: +4 / −0 by
> name against the v1.3.4 tag (`14a2a4b`), taken statically between the tag's
> source and this tree (1714 → 1718 `#[test]` functions) — three library pins
> in `generative` (a blank fill prompt is the removal instruction, that
> instruction reaching the wire with the mask part on a loopback fill, and
> `retouch_onto` compositing onto the base its caller produced, never the
> file) and one GUI pin (a fill landing as a new ✨ card with the filled
> card's recipe, base and origin untouched, the verb's develop-the-picture
> and new-card choices pinned in its source).
> Before that, counts were refreshed 2026-09-13 for v1.3.4: +4 / −0 by
> name against the v1.3.3 tag (`f5046c9`), taken statically between the tag's
> source and this tree (1710 → 1714 `#[test]` functions) — one library pin
> (`the_sidecar_blends_luma_by_strength_and_takes_chroma_first` in `denoise`:
> the sidecar's split blend law and its default) and three GUI pins (the ◭
> card landing on the negative's master with the ● mirror following the
> persisted link, `negative_origin` following an in-place denoise on the ▣
> card with the worker halves pinned on their sources, and the two denoise
> dials — defaults, prefs keys, both drawn, each verb reading its own).
> Before that, counts were refreshed 2026-09-13 for v1.3.3: +15 / −1 by
> name against the v1.3.2 tag (`d0f7dd4`), taken statically between the tag's
> source and this tree (1696 → 1710 `#[test]` functions) — the commit pin
> `a_develop_commit_lands_all_three_or_nothing` rewritten as
> `a_develop_commit_lands_all_four_or_nothing` for the projection member,
> three library pins (`the_projection_member_stages_what_write_xmp_publishes`
> in `pipeline`, `the_projection_replays_with_its_generation` and
> `a_develop_over_ai_pixels_forks_the_record_and_keeps_the_pristine_card` in
> `store`) and eleven GUI pins: the reported open-path repro
> (`a_stale_projection_never_cooks_a_pristine_generated_card_on_open`), Ctrl+S
> publishing the projection in the recipe's generation, and the nine
> immutable-card pins (the fork on a slider with the frame hook's position
> pinned in the source, a version load, the Analyze landing forking before it
> saves, the in-place retouch baking into the edited card, the door split of a
> pre-1.3.3 record, Ctrl+S on both AI-pixel kinds retiring a stale projection,
> `fit_target` on an edited card, Save as version refused on the pristine card
> and taken on the edited one, both apply-to-Original refusals). Before that,
> counts were refreshed 2026-09-12 for v1.3.2: +1 / −1 by
> name against the v1.3.1 tag (`91df8f0`), taken statically between the tag's
> source and this tree — the shared-reading pin
> `gui_reverse_fit_uses_the_panel_strength` rewritten as
> `gui_reverse_fit_has_its_own_strength_dial` (the reverse-fit's own dial:
> one default in three places, the two dials kept apart, drawn in the fold,
> the prefs round trip, the worker pins); the third Lightroom fixture pair
> extended an existing test rather than adding one. The calibration lane ran
> after the release, the corpus having been in the fixtures directory all
> along: 1480 + 15 library tests with the corpus in reach, two stale pins
> re-pinned in `6ce45a3`, then green. Before that, counts were refreshed
> 2026-09-12 for v1.3.1: +10 / −1 by
> name against the v1.3.0 tag (`5446012`), taken statically between the tag's
> source and this tree — the nine payload pins in `xmp::payload_tests` (the
> fresh-document round trip, the replayed Lightroom rewrite, raster placement
> on a disclosing read only, the refused payload, the merge over a foreign
> prefix, the raster budget, the zone role from the name, the inversion pair,
> and the real Lightroom 9.4 rewrites under `AUTOSHADE_LR_PAYLOAD_FIXTURES`)
> plus one rename, `bitmap_masks_do_not_come_back_from_xmp` →
> `bitmap_masks_come_back_only_through_the_payload`, re-pinned on both the
> projection and the whole document. The calibration lane did not run for
> this release either. Before that, counts were refreshed 2026-09-12 for
> v1.3.0: +103 / −8 by name against the v1.2.6 tag (`24a467f`), taken
> statically between the tag's source and that tree; the eight old names are
> renames (three in R34, four in R35, one in R36), each re-pinned under its new
> name as the lane notes below record. Lane by
> lane, newest first: R37–R38 added +8 / −0 against `ccbd919` — the
> target-referenced seam pins
> `fit_zoned::tests::a_step_the_target_itself_carries_is_not_charged_as_a_seam`,
> `fit_zoned::spatial::tests::a_tile_edge_the_target_itself_carries_is_not_charged_as_a_seam`,
> `fit_zoned::tests::the_unasked_part_of_a_step_is_its_excess_over_what_the_target_carries`,
> `fit_zoned::tests::a_cell_share_needs_a_quorum_a_mean_its_noise_cannot_hide_and_a_code`,
> `fit_zoned::tests::a_target_referenced_cell_gap_reads_the_band_shape_not_the_texture`
> and `fit_zoned::subzones::tests::the_regression_disclosure_names_the_rim_cell_component_and_the_mean`,
> the preview-frame pins
> `render::tests::preview_mask_coverage_is_the_frame_the_preview_develops_in` and
> `fit_zoned::spatial::tests::the_native_trial_gate_reads_the_edge_the_preview_paints`
> — plus one GUI pin, `tests::every_button_stands_one_row_tall_at_the_default_widths`.
> R35 added native-composition, geometry-tile and residual-band pins: +34 / −8
> against `816a457`; all eight old names are re-pinned, with unchanged numeric
> limits, in the R35 ledger. Before that, counts were refreshed 2026-09-11
> after the R34 merge (released with v1.3.0): +57 / −3 by
> name against `5ffa275` — the four R33 lanes' tests, R34's and the deep-thinking
> box's, listed in the ROADMAP's v1.3.0 ledger; the −3 are renames:
> `the_local_field_never_reaches_the_engine_or_the_recipe_schema` →
> `the_engine_renders_the_field_from_the_recipe_and_never_calls_the_analyzer`
> when the field became a shipped control, and R34's two re-pins
> `zoned_color_gains_cannot_move_a_zero_evidence_hue_band` →
> `…_only_where_the_regions_cells_vouch_it` and
> `a_divergent_zone_is_still_attached_in_atmosphere_mode` →
> `…_and_its_colour_follows_its_cells`; taken statically between the tag's
> source and this tree. The calibration lane has not run since v1.2.6. Before
> that, refreshed 2026-09-08 for v1.2.6: +1 / −0 by name against `616f795` —
> `denoise::the_sidecar_downloader_asks_for_an_unencoded_body`, which pins the
> `identity` request the sidecar downloader now makes; the saved name baseline
> was gone with `target/` in the 2026-09-03 clean-up, so the difference was
> taken directly between the tag's source and this tree. The calibration lane
> did not run for this release either, for the same reason as v1.2.5. Before
> that, refreshed 2026-09-06 for v1.2.5: +4 / −0 by name against `af8fae8` —
> the two plane-guard tests and the four-door source sweep in `decode::tests`,
> and the nesting-and-unwind test in `panic_guard::tests`; the calibration lane
> did not run for this release and is not counted — its p36-p39 corpus is not on
> the release machine, so `scripts/release_battery.sh` refused to start rather
> than report corpus-gated tests that skip and pass. Before that, refreshed
> 2026-09-02 for v1.2.4: +70 / −7 by name against `f3885b2` —
> the twelve colour-range tests in `fit_zoned::range`, the eight Lightroom-pack
> measurements in `render::lr_pack`, eight cast/fit tests in `fit::tests`, seven
> style-index tests, five zoned-fit tests, the orientation law's four
> `xmp::tests`, the four full-resolution-slot tests and 22 more across thirteen
> modules; the seven removed are the six `config::` tests of the retired
> `AUTOSHOP_*` alias door and one `segment::` test replaced by its
> kept-when-this-machine-cannot-replace-it successor; before that, v1.2.3 was
> +24 / −0 against `8e631f7` —
> the five hue-fan gate tests and the nine projection tests in `fit::tests`
> (one of which replaces `cast_curves_must_not_fan_a_coherent_sky_across_luminance`),
> the range-rim budget window test, and the seven direction-led Style tests
> (`StyleVoice`, the judge's brief, the blend-site guard, the web `adherence`
> field); before that, v1.2.2 was +29 / −1 against `d628c80` — 22 from the
> style-index batch, the two contextual-budget boundary arms, the size-plan
> and base-look frame tests, the two band-table tests, and the same-content
> diagnosis test re-pointed to the Cornwall panel; the GUI
> battery is +1, the sidecar-folder preference; before that, v1.2.1's release
> run of disclosure fixes was net +5 —
> `a_truncated_rationale_says_how_much_it_lost` and
> the look-weight ratio test of the retired style index (`13cebf9`), the
> neutral-solution exit's own note and the post-stamp domain disclosure
> (`693917b`), and `a_build_that_does_not_adopt_leaves_the_old_folder_strictly_alone`,
> the store adoption's refusal branch, which the macOS opt-out had until then
> left executed on no platform at all (`410993e`) — so library 1263→1268;
> before it, step 9 is net +10 — it added 11 named tests
> (2 `fit` for the per-pixel white-balance statistic and for a readable
> correspondence field choosing the PAIRING as well as the population, 7
> `fit_zoned` for the introduced-rim boundary arms and the k=0 render
> invariant, 2 for the inert-attachment refusal on each of the two boundary
> gates) and RENAMED one, `a_rim_that_cannot_be_shrunk_is_dropped_with_its_own_note`
> becoming `a_zero_dialled_mask_that_is_not_a_render_no_op_is_dropped_with_its_own_note`
> because the differential rim makes the old premise (a scene rim the
> correction did not make) a case the gate must now KEEP; before it, R30 R2
> added 8 named tests for the
> shared-content reference population and adjudication added a ninth, closing
> the two-sided retention floor and the target mask's provenance, so library
> 1256→1265; before it, the clearing dedup batch was net +1 — it added
> the adherence-tier prompt pin and moved the SHA-256 known-answer test into
> the hash's own module, retiring `eval`'s duplicate vector test and narrowing
> what stays there to the avalanche property its stale-sidecar guard rests on,
> so library 1255→1256; before it, the C2 storage-name migration added 3 named
> tests — 1 `serve` for the export-registry adoption, 2 GUI for the prefs
> adoption and the per-platform key decision — so library 1254→1255 and
> GUI 157→159; before it, R30 batch 3 added 9 named tests against
> `2a415a5` — 5 `advisor` for the colour guardrail pair, the templated
> neutral hatch, the numeric curve/mask freedoms, the three-band snapshot
> and the judge's palette item, 1 `advisor::mod` for the verifier checklist,
> 3 for the retired mask-habit hue dimension — so library 1245→1254;
> before it, R30 batch 2 added 18 named tests against
> `a31eb2f` — 15 `style` for the vocabulary-complete distillation (one of
> them the env-gated `#[ignore]` calibration harness) and 3
> `advisor::catalogue` for the mutable accessors — and renamed one whose
> promise the batch narrowed (`retrieval_and_style_targets_do_not_read_
> mask_habits` → `retrieval_does_not_read_mask_habits`), so library
> 1228→1245; before it, the macOS port M1-M3 added 18 named tests by
> name against `df62554` — 12 library (8 `config` for the interpreter, the
> bundle boundary and the weight cache, 3 `store` for the per-platform store
> name and the off-Windows device-path refusal, 1 `lib` for the source-cut
> rule those platform assertions depend on) and 6 GUI (5 `quit` for the ⌘Q
> state machine, 1 `i18n` for the platform modifier label) — so library
> 1216→1228 and GUI 151→157 at the merge, with CLI and contract unchanged;
> before it, R30 batch 1 added 8 named tests against `52fb38c` — 5
> `fit_zoned` for the strictly-better arm, 3 `fit` for the R2-lite
> reference-population disclosure — and the supervising merge added its
> Atmosphere do-no-harm pin, so library 1207→1216 with CLI, GUI and
> contract unchanged; before it, the AutoShade rename added 14 named tests by
> name against `e33206b` — 6 for the environment alias door, 5 for the
> pre-rename develop-store adoption, 3 for the pre-rename on-disk XMP tokens —
> and renamed one (`xmp::tests::legacy_autoshop_sidecar_…` →
> `legacy_autoshade_sidecar_…`), so library 1193→1207 with CLI, GUI and
> contract unchanged; before it, the tile-boundary root fix added its two named
> gate tests — library 1191→1193; before it, the style-retrieval expansion
> `style-s2` (+55 by name against the `32b0fe4` merge transcript: 46 library —
> 26 `style`, 9 `describe`, 4 `pipeline`, 3 `embed`, 3 `advisor`, 1 `recipe` —
> 4 CLI and 5 GUI; the gui trip now runs the GUI bin only, the `gui` feature
> adding dependencies alone): library 1091→1137→1191→1193, CLI 16→20→22, GUI 146→151;
> before it the multi-region batch `a2173c9`
> (+24 by name against `6323f4c`: the 11 `fit_zoned::semantic` tests, the 7
> `fit_zoned` routing / arbitration / raster-release tests and the 6 `segment`
> multi-class manifest tests) onto the linear-falloff merge: library 1067→1091;
> before it the linear-falloff line `817fa13`
> (+10 by name against `662b688`: the C¹ ramp harness `56dd690` and the `Eased`
> flip — `linear_mask_renders_the_eased_ramp`, `shipped_linear_ramp_is_eased_end_to_end`,
> the radial/bitmap split of the clamped-baseline test) and the step-17 cleanup
> batch `9097319` (+2 by name = `rationale::tests::sidecar_failure_disclosure_has_no_traceback_or_home_path`
> and `fixture_dir_tests::test_fixture_dirs_are_process_unique`) merged onto the F1
> strength-axis batch `302efb1` took the library 1034→1067; F1 alone went
> 1034→1055, set diff +22/−0 default and +23/−0 GUI by name against `662b688`
> = the strength-budget, WB-manifold, rescoring-disclosure and Style-wording
> tests in `src/fit.rs`, `src/style.rs`, `src/main.rs` and the GUI panel pin; the free-mask batch
> `662b688` before it went 1017→1034, +17/−0 against `d21304a` = the 17 tests in
> [`src/fit_zoned/freemask/tests.rs`](../src/fit_zoned/freemask/tests.rs); the
> local-field batch `d21304a` before it went 991→1017, +26/−0 against `10e02bb`,
> no status change — added,
> in [`src/fit_field.rs`](../src/fit_field.rs),
> `field_splat_is_a_partition_of_unity`, `field_adjoint_matches_forward`,
> `field_infinite_tikhonov_reproduces_the_global_render`,
> `field_identity_pair_is_all_zero`, `field_solve_is_deterministic`,
> `field_refuses_without_evidence`,
> `field_recovers_a_planted_two_band_exposure`,
> `field_band_dispersion_flags_spatially_structured_bins`,
> `calibration_field_ceiling_matches_the_numpy_solver`,
> `the_local_field_never_reaches_the_engine_or_the_recipe_schema` (renamed by
> R33 §G to `the_engine_renders_the_field_from_the_recipe_and_never_calls_the_analyzer`
> when the field became a shipped control),
> `calibration_local_support_is_not_constant` and the two new
> `#[ignore]`d probes `export_calibration_field_inputs_for_numpy` and
> `compare_calibration_field_with_numpy`; in
> [`src/fit_zoned/field.rs`](../src/fit_zoned/field.rs),
> `field_band_proposal_matches_a_two_band_remap`,
> `field_band_proposal_skips_a_spatially_structured_bin`,
> `field_shape_reads_a_bright_quadrant_as_tile_shaped`,
> `field_shape_ignores_unmeasured_pixels`,
> `field_shape_reads_a_diagonal_ramp_as_linear`,
> `field_stop_and_realized_helpers_are_well_conditioned`; in
> `src/fit_zoned/range.rs`, `field_proposals_enter_before_range_sort_and_cap`,
> `field_proposal_union_merges_same_sign_and_refuses_opposite_overlap` and
> `field_proposal_spans_are_mapped_through_the_pixels_that_occupy_them`; in
> `src/fit_zoned/spatial.rs`, `tile_attachment_cap_is_parameterized`; and in
> `src/fit_zoned.rs`, `field_disabled_layer_is_byte_identical`,
> `field_stop_rule_skips_the_tile_producer_and_names_it` (renamed
> `a_stale_field_ceiling_stops_no_tile_and_only_a_reread_one_stops_the_free_masks`
> in v1.18.0, when the stop rule stopped skipping the tiles) and
> `calibration_local_field_discloses_ceiling_and_realized_share`; nothing
> removed. THREE suites are ADDITIONAL and env-gated, so a bare `cargo test`
> does not include them. The F1 release reproof adds +22 default test names
> and +23 GUI names with no removals or status changes against the B3
> transcript `target/b3-main/gates-final.txt`.
> `AUTOSHADE_LR_PROBE_FIXTURES` (16 real Lightroom radial sidecars, byte
> round-trip), `AUTOSHADE_MB_FIXTURES` (the 7-file M-B forensic set — 42 of its
> 42 corrections imported, 0 refused) and, since R27, `AUTOSHADE_RAW_ZOO` (the
> CC0 nine-camera zoo, one RAW per format —
> `every_make_in_the_raw_zoo_decodes_and_agrees_with_itself` in
> [`src/decode.rs`](../src/decode.rs), 9/9 at the last release). Every release
> runs all three and records their own counts, rather than carrying the previous
> release's forward — see ROADMAP「完成每项后的例行动作」.
> v0.23.3 (round 13): the XMP xmlns conflict gate resolves namespace bindings
> through an element SCOPE STACK and refuses only where a binding would
> actually corrupt this document's reading (a nested rebound island nobody
> resolves through no longer rejects the whole file); the merge-target finder
> requires the `xmlns:crs` declaration VALUE to be canonical, not just the
> attribute name; frame pops are name-matched (malformed closes degrade toward
> refusal) and a 256-live-declaration budget keeps adversarial documents from
> going quadratic. Also: the "As" parody app icon, three easter eggs (en/zh),
> and vertical-spacing fixes in the GUI toolbar and Library chips.
> v0.23.2 (round 12) split the single-file GUI into the `src/bin/gui/*`
> module tree, normalised export (save dialog + format/depth settings),
> rebuilt the settings trust model around one capability table (§3), cleared
> the 16-lane scan's entire confirmed backlog (72 findings) and closed its
> Codex review (billing-safe SSE prefix rule, adoption fenced at the develop
> lock, one sidecar read feeding both a GET's body and its ETag, full-decode
> product acceptance for denoise/segment).
> v0.23.1 (16-lane parallel scan round) landed the deferred quartet and the
> scan's verified fixes: restore-time clamp disclosure travels ALL FOUR
> `ClampSummary` fields (masks/components/curve points/string bytes) to every
> consumer; `persist_postponed` types its failures (Busy vs Io); render entry
> points construct one `ValidatedRecipe` token; the guided mask refine runs
> tiled (1024-edge tiles + 6r halo — a 61 MP refine's ~3.4 GiB of derived
> planes became ~42 MiB peak, seam-tested to ±1 grey level); bundled Python
> sidecar scripts and the weight cache resolve against the PROGRAM's own tree
> (never the cwd — an unzipped photo pack could plant `python/denoise.py`),
> `.env` cannot supply `PYTHONPATH`/`PYTHONHOME`/the weight cache (and the
> sidecars pass `-E`); every Responses-API body sends `store: false` so no
> photo persists in the key owner's account; UNC/device paths in develop-store
> sidecars are refused LEXICALLY before any filesystem probe (since 2026-10-26
> for every raster a recipe references — masks, the lens blur's depth map and
> protect matte, pixel layers: `EditRecipe::raster_paths_mut` is the one walk
> resolve, relativize, the version freeze and the sidecar payload share); the local web
> server requires the session token on every POST and marks all `/api/*`
> responses `no-store`; an unreadable `variants.json` is a typed
> `Unresolved` state that the strip save primitives refuse to overwrite or
> clear (an ordinary Ctrl+S used to delete it silently); XMP import rejects
> out-of-domain curve points as a group and zeroes a colour-grade wheel's
> saturation when its hue is present but unreadable. The GUI also had its
> first-ever real-window run (user-permitted), captured in the E2E harness.
> v0.23.0 (adversarial-review round) hardened the whole crate: a per-photo
> OS develop lock (`store::with_develop_lock`, Wait/NoWait + thread-local
> reentrancy) now wraps every persistence compound across GUI, CLI and serve;
> recipe publishes are power-safe (retire-to-`.bak` + recovery at every read
> boundary); decode normalises embedded ICC profiles into sRGB (qcms — 8-bit
> direct, 16-bit via a 33³ lattice + trilinear interpolation that preserves
> bit depth); renders clamp at every public entry and load their mask rasters
> through one budgeted per-render snapshot (gate and pixels observe the same
> bytes); sidecar subprocesses are deadline-killed with bounded pipe drains;
> the GUI embeds five Noto font subsets (symbols + the Chinese UI's own
> hanzi) with a coverage gate, ships light/dark themes checked against the
> COMPOSITED colours the screen shows, and `scripts/audit_i18n.py` is a
> release gate (dynamic keys extracted from source, `tr()` bypasses flagged).
> v0.20.0 added the first RUNTIME end-to-end pass (real CLI processes over a
> real 61 MP ARW, a live `serve` hit with 25 HTTP assertions, the ambient
> `.env`/settings guards exercised as real processes against a recording mock
> endpoint, all sandboxed via `AUTOSHADE_DATA_DIR`); v0.21.0 extended it to the
> paid and sidecar paths — batch/eval/heal live, the whole serve API surface,
> and real SCUNet GPU inference. v0.22.0 (user-feedback round) persisted the
> GUI's variant strip (`variants.json` — fixes the quit-dialog livelock and
> variant-kind loss) and grew the mask system: shape composition
> (add/subtract/intersect), rotatable radials, a per-mask eye toggle,
> duplicate, a free-form brush mask, editable AI rasters
> (brush/feather/expand/contract + full-resolution guided refine) and
> LR-aligned 0-100 display scales.
> This document describes the design; a few historical **[verify]** notes are
> left in place for provenance.
>
> **Three engine rules worth knowing before reading further** (all added after
> measurement rather than review):
>
> * **A tone slider saturates; it never annihilates.** The five region sliders
>   add offsets to eight fixed knots, and past a threshold an offset overran
>   the gap to the next knot; the old repair — snap to `prev + 1e-4` — made
>   the whole interval flat, so every input tone in that band rendered to ONE
>   output value (`whites: -50` cut the top decade from 411 distinct codes to
>   75; `highlights: +60` blew 18 % of the range to pure white). Three layers
>   now hold the rule, each measured in:
>   `render::limit_tone_sliders` (v0.18.0) saturates the sliders — per slider
>   since v0.21.0: only the sliders whose contribution CLOSES the worst
>   violated interval shrink, so pinning shadows +50 while dragging whites
>   −100 keeps the rendered shadows at 50 (one λ used to pull them to 22.5),
>   with a single-λ pass kept as the unconditional backstop.
>   `render::tone_knot_weights` (v0.21.0) closes what the limiter rightly
>   skips: where EXPOSURE has already saturated both base intervals around a
>   knot (`base_gap ≤ 1e-6` — its prerogative), the basis used to add slider
>   offsets anyway, and the monotone backstop flattened the dip into an
>   interior grey band — `contrast: -100` at `+1.5 EV` flattened 197 inputs
>   at code 56304. Knot authority now follows the base curve's own local
>   separation (exactly 1 at ev = 0, so those renders are bit-for-bit
>   unchanged); a slider aimed at a clipped region yields honest clipping.
>   Measured on the 18-recipe × 15-exposure grid, counting only INTERIOR
>   plateaus (a run at 0 or 65535 is clipping, which a strong slider on a
>   bright frame is meant to produce): v0.19.0 shipped 13 of 270 cells over
>   96 with worst 197; v0.21.0 measures 6 cells with worst 100 — the same
>   level the ev = 0 design holds, three of the six one code below pure
>   white (65534, the quantisation edge of clipping). The old `ev > 1`
>   carve-out in the grid test is gone; one 128 bound covers the whole grid.
> * **Trust is a property of each SETTING, declared once** (`config::SETTINGS`,
>   v0.23.2). Each setting is `Secret` (authenticates and bills the user),
>   `Destination` (names where bytes go, which account pays, or what program
>   runs), or `Preference` (which model / provider / tuning number). Each
>   source is `Trusted` (the live environment; the settings file under a
>   per-user store root), `DotEnv`, or `WorkingDirFile`. One match states the
>   whole policy: `Trusted` may supply anything, a `.env` loses only
>   `Destination`, an ambient file keeps only `Preference`. Which `.env` names
>   are refused, which settings-file fields an ambient file loses, and which
>   warnings fire are all derived from that table.
>
>   **A child process's environment is the one thing NOT derived from it**, and
>   that distinction is the point. `Trust` classifies AutoShade's own settings —
>   a CLOSED set, where "not in the table" means "not a setting of ours", so
>   defaulting an unlisted name to `Preference` is safe. A child's environment
>   is an OPEN set, where "not in the table" includes every loader and
>   interpreter hook the platform defines. Reusing one predicate for both
>   answered the second question with the first one's default, and a photo
>   pack's `.env` saying `LD_PRELOAD=./evil.so` rode into both Python sidecars
>   — `ld.so` acts before `-E`, which only filters `PYTHON*`, has any say.
>   (Pre-existing; the 17-name denylist this table replaced did not list it
>   either. Codex named the shared cause during the v0.23.2 review.)
>   `config::CHILD_ENV_PASSTHROUGH` is therefore an ALLOWLIST, admitting only
>   names that select COMPUTE BEHAVIOUR — no path, no endpoint, no credential,
>   nothing that loads code — which deliberately excludes the cache knobs
>   (`HF_HOME`, `TORCH_HOME`: a redirected cache is a poisoned-model path, the
>   same reason `AUTOSHADE_WEIGHTS_DIR` is `Destination`) and the proxy
>   variables (a proxy decides where bytes go). The reach this costs is small
>   and recoverable: a child INHERITS the parent's environment — nothing calls
>   `env_clear` — so a user's own `HF_HOME` or `HTTPS_PROXY` still arrives
>   untouched. Only a `.env`'s attempt to add or override one is refused, and
>   it says so.
>
>   It replaced three hand-kept lists that had provably drifted: the guard's
>   own test carried a copied 14-name array while the constant had grown to
>   17, and `Config::load` read that array BY INDEX (`pre(11)` meant
>   `AUTOSHADE_OPENAI_MODEL`), so adding or removing one name silently
>   repointed unrelated config fields at the wrong variable. The `Destination`
>   half is the one that matters most: `AUTOSHADE_CLAUDE_BIN` and
>   `AUTOSHADE_PYTHON` reach `Command::new` verbatim and the script variables
>   become that command's argv, so guarding only the base URLs left the
>   strictly worse outcome open on the same file. `ANTHROPIC_API_KEY` /
>   `_AUTH_TOKEN` / `_BASE_URL` are `Destination` too — for the `claude` child
>   the credential IS the routing decision.
>
>   Resolution is per FIELD, so a planted `autoshade.local.json` carrying only
>   `image_base_url` used to redirect the endpoint while the real key still
>   came from the environment — the filesystem twin of the cross-origin hole
>   §4.9 describes, and it needed nothing but running AutoShade inside an
>   extracted archive. Four routes to that outcome are closed: the read path
>   (v0.18.0), the settings-SAVE path — which read-merge-wrote ambient values
>   into the trusted central file, where nothing strips them again — `.env`,
>   which `dotenvy` searches for from the working directory upward, and the
>   STORE ROOT itself (v0.23.2): the per-user directory used to be
>   `%LOCALAPPDATA%` on every platform, a variable Unix does not set, so every
>   Linux/macOS build fell through to `/tmp/autoshade` and granted the settings
>   file found there full central authority. Each platform now names its own
>   per-account directory (`$XDG_DATA_HOME`, `$HOME/.local/share`), and a
>   shared-temp fallback is LABELLED (`store::RootTrust::SharedFallback`) so
>   the loader downgrades it to ambient rather than trusting it.
>
>   A `.env` keeps `Secret` on purpose — it is where this project's own key
>   lives, a documented contract — which is also why a `.env` picking
>   `AUTOSHADE_ANALYSIS_PROVIDER` is not an escalation: supplying
>   `OPENAI_API_KEY` already routes the image proposer, and that call carries
>   the PHOTO.
> * **A key that cannot ride an HTTP header is refused at the boundary**
>   (`config::header_safe_key`, v0.23.2). ureq builds the `Authorization`
>   header eagerly and quotes the whole rejected line back — key included —
>   into a `Transport` error, which then travels into rationale text, the
>   Settings status line, and any log pasted into a bug report. A trailing
>   newline from a copy/paste was enough. The value is trimmed and then
>   refused if any byte cannot appear in a header; both transport arms
>   (`post_ai_json`, `openai_models::list_models`) redact as the second layer,
>   matching what their status arms already did.
> * **A degraded save is disclosed, and the disclosure must be TRUE.** When an
>   existing sidecar cannot be merged, the note names the file whose properties
>   are lost (not the output), says whether that file was modified, and fires
>   only for a real loss — never for a blank sidecar, a baked photo's
>   neighbouring `.xmp`, or a foreign ratings/keywords file, which is now
>   spliced into rather than regenerated over (`xmp::insert_crs_description`).
>   A sidecar too large to read is itself disclosed: silently falling back to
>   AutoShade's own earlier projection made a REAL loss produce no note at all.
>
> Confirmed by the user (2026-06-25): Sony `.ARW`; output = XMP sidecar **and**
> rendered file (XMP-first); two AI roles behind one unified provider framework —
> **vision model (GPT) does image processing**, **Claude does non-image analysis
> + acceptance verification**.
>
> **Widened in R27 (2026-08-19).** The RAW scope is no longer one make: 24
> extensions, every rawler 0.7.2 decoder with a filename (see
> `decode::RAW_EXTS` — `.x3f` is permanently excluded because rawler's
> metadata reader for it is a `todo!()`). Nine cameras — one per format — have
> now actually been run end to end from CC0 sample files: Canon CR2 + CR3,
> Nikon NEF, Fuji RAF, Olympus ORF, Panasonic RW2, Pentax PEF, Ricoh DNG and
> Sony ARW, where until that batch no non-Sony file ever had been. **The DNG
> on-ramp is the stated answer for anything else**: rawler builds a DNG's whole
> camera profile from the file's own tags (`decoders/dng.rs:270-289`), so an
> Adobe DNG Converter output works for any body without a camera-database
> entry. That sentence lives in exactly one place in the code,
> `decode::DNG_ONRAMP`, so the CLI, the GUI toast and the web error body cannot
> offer three different remedies.
>
> Since shipped, two *opt-in* pixel-level features were added alongside the
> parametric core: **AI denoise** (two Python GPU sidecars. Since 2026-09-15 a
> RAW is denoised on its SENSOR MOSAIC before demosaic — `python/denoise_raw.py`,
> hooked in `render::render_to_image_in` ahead of `develop_intermediate`
> (`denoise::denoise_mosaic`): a non-blind DRUNet-colour over the packed
> (R,G1,B)/(R,G2,B) triplets under a generalized Anscombe transform whose
> noise model `var = a·x + b` the sidecar measures on the frame itself
> (32-px blocks, Haar-diagonal vs box-5 variance to keep only textureless
> blocks, least squares with outlier rejection, then `physical_model`, which
> refuses the negative slope least squares returns when the admitted blocks
> share one signal level — an `a <= 0` sends `gat`'s radicand negative for the
> BRIGHT samples and inverts every highlight), with the exact unbiased
> inverse. The affine that carries the stabilised planes into the model's
> `[0,1]` is read off that noise model and never off the frame's data
> (`denoise_raw.model_affine`: `0` to `max gat(1)`, which brackets every
> sample any plane can hold). Built from the data's 0.05 / 99.95 percentiles
> instead — as it was through v1.4.0 — it put a hard ceiling at `igat(top)`:
> on a 15 s ISO-3200 star field that ceiling sat at 7.6-14.7 % of full scale
> per plane and every star came back as the same grey dot, keeping 9.7 % of
> its excess over the sky (2026-09-17). The sigma
> handed to the model is now the affine's slope itself (sigma = 1.0 / span),
> the condition AutoShade's fine-tuned weights were trained for. Since
> 2026-09-21 that one sigma is true by POSITION as well as by level
> (`denoise_raw.noise_field`, the sidecar's step 3b). `var = a·x + b` knows
> nothing of where a sample sits, and per 256-sample cell the stabilised noise
> of four real frames ran 0.74-1.19 of the promised 1.0 (1.34 in a star
> frame's edge cells); the network's residual follows the sigma it is told, so
> that frame came back flattened at its centre and half-cleaned at its sides
> (a median 0.29 of the input's white noise left in its two outer columns of
> cells, up to 0.51, against 0.04 inside).
> Each stabilised plane is now measured per cell in the finest Haar diagonal
> band — its samples CHOSEN by the three bands white noise leaves independent
> of that one (LL for point sources, LH / HL for texture, MAD against MAD), so
> the choice cannot bias the measure: step 2's own rule reads +5 % on a field
> of 3 stars per block and admits nothing at 6 — fitted to a smooth field
> (local LINEAR per cell, because a weighted mean under-tells a star frame's
> outer ring by 3-4 %; 1.0 where nothing can be measured; held to 0.5-2.0),
> divided out before the network and multiplied back before the inverse. The
> affine's span widens by the field's smallest value, so `model_affine`'s
> bracket still holds; the network is bias-free and ReLU-only, hence positively
> homogeneous, so the wider span costs nothing (c = 0.43 moves its output by
> under 0.003 z-units). Afterwards the same cells read 0.93-1.08 and that
> frame's residual is at most 0.070 anywhere. The level fit itself lost a gate
> the same day: `textureless` had kept out every block whose mean sat under
> 0.002 — a rule from when samples below black were clamped — which hid the
> only blocks that pin the floor `b` on a night frame (45 % of one B plane's
> flat blocks; its `b` came out 2.5x its neighbours' and the dark foreground
> was told 2.3x its noise). With them the four planes' floors agree. The historical
> four-measurement scale table remains in python/denoise_raw.py; the old 0.78
> operating point left 0.42 / 0.25 / 0.11 of the full-frame astro input grain
> across ISO 2500 / 3200 / 8000. The renderer always requests the whole clean
> mosaic at strength 1, then develops and calibrates it. Before anything reads
> the mosaic — the original capture, the cleaner or the develop itself —
> `denoise/hot_pixels.rs` maps isolated hot
> sites above 20 local sigma to their eight same-phase neighbours' median.
> Sigma is 1.4826 times the MAD of site-minus-median8 in 64×64 plane tiles.
> Decisions use the unchanged mosaic, with a three-sensor-pixel border left
> alone. EVERY develop of a supported Bayer mosaic enters this step, whether
> or not AI denoise was asked for (user ruling 2026-09-21; until then only a
> positive-strength AI render did, so one photograph kept its hot pixels in an
> ordinary develop and lost them in a denoised one). The gate is the AI path's
> own `mosaic_args_for`, so the two cannot disagree; a sensor without a 2×2
> integer mosaic is left alone.
> The rule is a test against a null model — flat ground, unclipped, lit like
> the rest of its tile — and until that ruling it had only met night sky. On
> six ordinary frames (1/50 to 1/1000 s, where no dark-current defect reaches
> twenty sigmas) the rule as it arrived mapped 1 / 3866 / 1213 / 1246 / 4003 /
> 308 sites inside the picture, none at a photosite another frame shared:
> out-of-focus lights, sunlit walls, blown signs, a red LED board. On the three
> 15–20 s night frames it mapped 103 / 51 / 97, and of the 17 / 31 / 20 the
> rule now declines, 17 / 29 / 20 sit INSIDE STARS: read from the mosaics, 41
> to 48 of the 48 photosites around each, of every colour, stand more than ten
> sigmas above their colour's local level (4 to 14 around four faint stars) —
> thirteen in the blown cores of nine of the star frame's brightest, twenty
> punched out of three trailed stars. The other two are photosites of a
> four-photosite green cluster that only that exposure holds (the same place
> is flat sky in the other two night frames), left because same-colour
> diagonals beside them are lit as well. So each piece of evidence is asked
> whether it CAN testify where it stands, and every doubt is read for the scene:
> (1) twenty sigmas are counted WHERE THE SITE STANDS. The tile's sigma is the
> noise of the tile's majority; a bright structure in a mostly dark tile
> carries many times that in photon noise, and texture in one colour plane
> makes every bright sample of it an outlier of the same-colour median. One
> measurement answers both: the MAD-sigma of the 24 same-colour samples within
> four pixels of the site joins its scale at a half. Left out, four of the
> ordinary frames map 10 / 43 / 46 / 32 sites more; joined whole, the night
> frames lose 23 / 7 / 24 of theirs; at a third one more LED dot is mapped and
> nothing else moves. Flat Gaussian ground exceeds its tile's sigma at a half
> once in 133,000 sites (301 of 4·10⁷ simulated neighbourhoods) and then by a
> hair, so flat ground is judged by its tile as before.
> (2) Clipped samples measure no noise. A sample, or a background, within a
> tenth of white joins no tile's statistics — counted in, the sigma of a
> part-blown tile collapsed to zero where the samples that can move read 93 to
> 143 counts (the five worst of 480 such tiles on one frame) — and no site's
> neighbourhood; a site whose background is clipped, or most of whose
> neighbourhood is, is not judged. On these ten frames each of the three
> covers for the others: two sites on blown ground return only when the last
> two are both gone.
> (3) A witness within three of its sigmas of white cannot show an excess and
> so cannot vouch (allowed to, one ordinary frame maps a site more); and all
> EIGHT photosites around the site are asked, not the four edge ones — for a
> green site the diagonal four are the same colour, so no colour of light hides
> from them (asked of the edge four only, the night frames map three sites
> more). A witness is heard at its tile's sigma, never a larger one: in the
> first version, heard at the sigma its own brightness earned, the lit
> neighbours of a trailed star's tip passed as quiet and the tip lost a
> photosite. One loud diagonal is
> forgiven: the camera's long-exposure filter levels a sample to its brightest
> same-colour neighbour, so what survives it comes in same-colour pairs equal
> to the count (3649 beside 3649, 5469 beside 5468), none at a photosite the
> other night frame shares and none with a lit neighbour of another colour —
> particle hits. For green the partner is a diagonal neighbour, and a diagonal
> within one count of the site is that; unforgiven, the night frames lose six
> sites.
> What stood here first, the same day: a line through the frame's tiles
> (variance against level, per CFA phase) carried the tile's sigma to the
> site's brightness, beside the spread of the ring of eight at a third. Taken
> out of that rule, the line changed three sites on the ten frames, two of them
> lone photosites on a night sky that the present rule maps, and it had needed
> the median's own noise taken out of every background first or it declined
> 24 sites on the flat sky of two high-ISO night frames. The neighbourhood
> measures at the site what the line inferred from the frame, so the line went,
> and its six constants with it.
> Measured on the same ten frames: the rule maps a SUBSET of what the rule as
> it arrived mapped on every one of them (nothing gained), 86 / 20 / 77 in the
> night pictures — all nine photosites that two of the night frames share, a
> defect's signature, are kept — and 0 / 0 / 0 / 6 / 0 / 4 in the ordinary
> ones. The four are single photosites of one colour plane, alone on flat dark
> ground, 130 to 3183 counts up, with nothing around them lit: defects. The six
> are dots of the red LED board, and they are the rule's known limit: a point
> of saturated-colour light no wider than a photosite, on flat dark ground,
> reaches no witness of another colour and cannot be told from a defect in one
> frame. An ordinary develop of the night frames now differs from an unmapped
> one in 6,239 / 1,329 / 4,656 of 60,217,344 pixels, and a frame with nothing
> to map renders byte for byte as it did.
> The scan costs about a tenth of a second of such a develop — read in process
> three times on each of six frames, the fastest reading of a frame is
> 0.086–0.120 s and all eighteen span 0.086–0.175 s with a median of 0.115 s:
> the eight-neighbour median is a fixed sorting network on the integer samples
> — eighteen comparators, the optimal nineteen less the one that only orders
> the middle pair, which is summed — and only the residuals and backgrounds are
> kept per tile, because the scan as first written — a general selection per
> sample and a record held for every sample — cost 0.75–0.78 s once the step
> ran on every develop.
> The transient is one small tile per Rayon worker, not a full-frame map.
> At 0 < s < 1 it also
> develops the original through that identical path, retains only its f32
> luminance plane and drops the original RGB. Both buffers use the sRGB transfer,
> including wide working primaries: decode, add (1-s)*(Y_original-Y_clean)
> equally to R/G/B, then encode again. Y is the working space's XYZ luminance
> row, from the existing primaries matrix. Grain therefore returns after
> demosaic and calibration, before recipe white balance, tone and geometry.
> Linear channel differences cannot change; every positive strength retains
> clean chroma, while exactly 0 leaves the input untouched and spawns nothing.
> Strength 1 never develops the original. Non-Bayer SCUNet fallback and baked
> sources do not enter this return. The sidecar's standalone per-plane strength
> API remains intact; its output floor is container 0 instead of black.
> DEFAULT_STRENGTH_RAW = 0.71 controls CLI, web and both GUI RAW dials.
> Strength 0 preserves input bytes without spawning; 1 returns the complete
> network output. PREFS_ERA = 2: step 0→1 retains its historical 1.0 law;
> step 1→2 resets the RAW dials and reports original values once. Separate baked
> slots retain the old shared choices, so SCUNet users keep their settings;
> new baked choices start at the unchanged 0.5. Current-era choices persist.
> The original's extra develop cost on the 60.2 MP CPU replay was 231 MiB
> peak commit and 5.116 s: strength 1 measured 1765 MiB / 5.131 s, default
> 0.71 measured 1996 MiB / 10.247 s, fresh processes through the existing
> peak probe and a captured-mosaic stub. Python/model memory is excluded.
> Ordinary RAW admission stays 31 B/px; 0 < s < 1 reserves an extra 18 B/px
> before decode (49 B/px conservative total, first refused size 87,652,394 px).
> Batch rendering requests no AI denoise and keeps its existing budget.
> The cleaner's acceptance standard is a fixed set of readings on one star
> frame (`scripts/denoise_star_standard.py`), read since 2026-09-21 in TWO
> GROUPS.
> The CLEANER group decides the exit status: lines 1 and 2 on a pair of renders
> whose `base_curve` is emptied and nothing else changed (1c, 2c), faint-star
> retention on the sites that pass a true-star test in the mosaic the cleaner
> received (5c), per-CFA-plane aperture flux in the cleaner's own two mosaics
> plus aperture colour (7c), and lines 3, 4, 6 and 8 as they
> were. The FRONT-END group — lines 1 and 2 on the ordinary renders, base curve
> kept — is reported and never decides: those two read the camera-matched
> curve, not the cleaner. On the v1.5.1 build, with the v1 weights and one
> real GPU capture replayed into every render, the cleaner group read 1c, 2c,
> 3, 4, 8 PASS and 5c, 6, 7c FAIL: 5c by 0.40 of a point and 6 by 0.005, two
> lines that sit on their limits and whose verdict turns with the star sites
> the input render's curve selects (they passed by 0.08 and 0.007 on the curve
> estimated before 2026-09-21, the cleaner and its mosaics byte-identical),
> and 7c on a plane-flux spread of 0.045 against 0.02 that read the same on
> both curves (R +3.3 %, G +1.0 %, B −1.1 %) and was the cleaner's own: on a
> synthetic star field with known fluxes the v1 network kept 10 % of a star
> whose G-plane peak stands 4 sigma over the sky's noise, 73 % at 10 sigma and
> 97 % at 40, while the transform pair with a perfect smoother in the
> network's place moves star-free sky by +0.07…+0.22 DN against the network's
> −0.22…−1.87 — the network was trained to remove isolated positive spikes and
> never shown a point source. The v2 weights (v1.6.0: point sources injected
> on the clean side, a loss that seeks the mean in the units light adds in)
> keep 54 % of that 4-sigma star; on the v1.6.0 release build they read 1c,
> 2c, 3, 4, 5c, 8 PASS (5c 98.70 %) and 6, 7c FAIL (6: bright-star peak
> 0.939 of the input; 7c: plane-flux spread 0.0385 against 0.02) — the same effect, in the network: the single-sample
> peak on the plane a star lands on reads 0.82–0.92 of the input's while the
> 5×5 aperture reads 1.00–1.03; two further fine-tunes (v3; v4, ten
> candidates on a rented H200) failed their pre-written lines and did not
> ship. The front-end width (2f) fell 0.096 → 0.039, limit 0.031, when the
> base look's estimate was paired like with like, and to 0.014 (1f 0.2922,
> limit 0.3001) when it was read on block means — both lines inside on the
> v1.6.0 release build (see **The base look is estimated against the
> picture the camera drew**).
> Why the mosaic: on the user's ILCE-7RM4A frames
> the noise is white per CFA plane there and spatially correlated after demosaic,
> where neither the blind SCUNet nor a non-blind sRGB-domain model separated it from
> texture — against ground truth (an ISO-100 frame plus synthetic noise at
> the ISO-640 model the shipped estimator measured on a real frame, injected
> into the whole 61 MP frame; `scripts/denoise_bench.py`) the mosaic path
> scored +3.2 / +4.9 dB PSNR over SCUNet 1.0 on two 2048² windows and
> +3.1 / +5.9 dB on their 20 % most-detailed blocks, where SCUNet 1.0 fell
> below the noisy input; at an extrapolated ISO-3200 level (the darktable
> profile's 640→3200 ratios) the lead narrows to +1.1 / +2.0 dB whole-frame
> and +1.1 / +2.6 dB on the detail blocks, still ahead on every metric. The
> bench's acceptance line — the RAW path ≥ 1.5 dB above SCUNet 1.0 on the
> detail blocks in every window — is defined at the measured level, where it
> passes with room; the extrapolated level's town window sits under it
> (+1.1 dB) and is reported, not gated. Re-run 2026-09-17 on the affine fix
> and `SIGMA_SCALE = 0.85` (a different ISO-100 truth frame and a different
> ISO-640 model frame, so the numbers are a before/after pair on THOSE frames,
> not a continuation of the v1.4.0 series): the measured level went +4.31 /
> +5.89 → +4.40 / +5.88 dB, so the affine fix and the operating point cost it
> nothing, while the ×5 extrapolated level went +1.57 / +2.12 → +0.53 / +1.60.
> Isolating the two halves at `SIGMA_SCALE = 1.0` gave +4.36 / +5.92 and
> +1.58 / +2.13 — within 0.05 dB of the baseline in all four windows, which
> puts the whole of that narrowing on the operating point and none of it on
> the fix. The narrowing is the perception-distortion trade this metric
> cannot see: dPSNR pays for smoothing, and the operating point was chosen
> on real astro frames rather than on dPSNR at a synthetic level. A baked PNG/TIFF/JPEG source
> keeps `python/denoise.py`'s SCUNet, whose strength has been a luma/chroma
> split since 2026-09-13 — `blend_luma_chroma`: luminance blended by the
> value, the model's chroma taken at `min(1, 2·s)` — with its own default
> `denoise::DEFAULT_STRENGTH = 0.5`; 1.0 kept 1–7 % of a 61 MP ISO-640
> frame's high-frequency energy across every SCUNet tier, measured. In the
> GUI the result is a new **◈ Denoised negative** card — source-based over
> its own 16-bit master, the strip's negative while it exists, the card it
> was run from untouched; the ≤2048 px working-copy tier and its checkbox
> retired the same day, because a master baked from it capped every later
> export of that card) and a **baked-source mode** (edit an already-exported PNG/TIFF,
> e.g. one denoised in Lightroom — auto-detected by file type). Every sidecar
> bridge shares one success contract (`lib.rs::sidecar_wrote`): *exit 0 alone
> is not success* — THIS run must have produced the artifact, refusing a
> missing file, an empty file (the callers that pre-claim the output name
> create a 0-byte file first, which defeated a bare `exists()` check), and an
> untouched pre-existing file (the CLI's deterministic deliverable names mean
> a stale earlier export can sit at the path). A v0.20.0 end-to-end canary
> caught the CLI printing `denoised -> path` for a file that was never
> written; the adversarial review then broke the first fix twice more (stale
> deliverable passes; segment's `exists()` guard never fired for pre-claimed
> names), which is why the contract lives in one place with all three arms.
>
> ### The ML sidecar family (R27 Batch-5; S2 added the fifth, the RAW-mosaic denoiser the sixth, the lens blur's depth estimator the seventh, the face finder the eighth)
>
> There are now **eight** Python sidecars, and they share one discipline rather
> than eight copies of it. `python/denoise.py` owns the download-and-refuse
> implementation — `_download` with an in-stream byte cap, `_sha256`,
> `_reclaim_stale_parts`, `_fetch_verified` — and the other seven reach it
> instead of reimplementing it, which is why their progress lines announce
> themselves as `[denoise]`. `python/denoise_raw.py` (2026-09-15) fetches its
> own DRUNet weights (`autoshade-raw-denoise-v2.pth` since v1.6.0, a release
> asset with a copy of ours on Hugging Face tried first; v1.5.0–v1.5.1 fetched
> the v1 fine-tune) and the two KAIR network files through the same
> `_fetch_verified`, each sha256- and byte-pinned, and builds the model from a
> synthetic `models` package so the pinned files import as they do upstream.
>
> `_download` asks for `Accept-Encoding: identity`, and that is load-bearing
> rather than tidy. `Content-Length` counts the bytes on the WIRE while
> `iter_content` hands back the DECODED body, so on a compressing endpoint
> the two are different numbers: raw.githubusercontent.com gzips the pinned
> `network_scunet.py` (2908 on the wire, 11445 decoded) and v0.23.2 through
> v1.2.5 refused that perfect download as "stopped at 11445 of 2908 bytes" --
> the .py could not be fetched onto a cold cache at all, so AI denoise never
> ran on a machine without one. huggingface.co gzips the pinned JSON files
> too but sends no `Content-Length`, which is the only reason the other four
> sidecars were unaffected: their short-download check had nothing to compare
> and skipped. Asking for `identity` makes the header comparable again on
> both hosts (huggingface.co then answers `Content-Length: 47164` for the
> pinned tokenizer config, which is its pinned byte count), and a response
> that arrives encoded anyway is treated as sizeless rather than truncated.
> `_fetch_verified`'s sha256 stays the authority in every case.
>
> That discipline lives in **three** shared modules, not in each script.
> [`python/_device.py`](../python/_device.py) is the one `cuda` -> `mps` ->
> `cpu` ladder (M2). [`python/_sidecar.py`](../python/_sidecar.py) is what the
> three single-artifact sidecars — `describe.py`, `embed.py`, `correspond.py` —
> had each written out for themselves: the progress line, the refusing exit
> (always 2, so a refusal is distinguishable from a crash), the
> pinned-revision directory, the fetch across the pin table, and the
> `tmp`+`fsync`+`replace` publish. It imports `_fetch_verified` from
> `denoise.py` on their behalf, so the paragraph above still says where that
> implementation is. What stays per-script is which MODEL and which name to
> say, which is all each one now binds — every call site kept its spelling.
> Two copies deliberately remain outside: `denoise.log`, because `_sidecar`
> imports denoise and the reverse would be a cycle, and `segment.die`, because
> segment.py loads no heavy module at import time and `_sidecar` pulls in
> numpy — a two-line saving is not worth putting that on every
> `segment.py --help`.
>
> | sidecar | bridge | model(s) | licence | size |
> |---|---|---|---|---|
> | `denoise.py` | `denoise.rs` | SCUNet ×5 | Apache-2.0 (KAIR) | ~72 MB each |
> | `denoise_raw.py` | `denoise.rs` (`denoise_mosaic`, the RAW path before demosaic) | **`autoshade-raw-denoise-v2.pth`** — DPIR's DRUNet-colour fine-tuned here (v2: continued with point sources on the clean side), sha256-pinned with its two KAIR network files | MIT (this project's weights; KAIR code MIT); fine-tuned on RawNIND, CC BY-SA 4.0 | 130,590,559 B |
> | `segment.py --target subject` | `segment.rs` | **BiRefNet** (general checkpoint), sha256-pinned | MIT | 444,473,596 B |
> | `segment.py --target subject` (fallback) | `segment.rs` | U²-Net via a NAMED rembg session | Apache-2.0 | small |
> | `segment.py --target sky` | `segment.rs` | **OneFormer ADE20K Swin-L**, sha256-pinned | MIT (weights) | 881,196,376 B |
> | `segment.py --target sky` (class table) | `segment.rs` | ADE20K label table the processor requires — **ours, rebuilt from the model's own MIT metadata**, ships in `python/`, not downloaded | MIT (sources) | 7,085 B |
> | `segment.py --target object` | `segment.rs` | **SAM 2.1 Hiera-Large**, point-prompted | Apache-2.0 | 897,897,416 B |
> | `embed.py` | `embed.rs` | **SigLIP 2 base/16 @384**, 768-dim | Apache-2.0 | 1,501,968,264 B |
> | `correspond.py` | `correspond.rs` | **Stable Diffusion 2.1** as a DIFT featurizer (unet+vae+text encoder, fp16), sha256-pinned | CreativeML Open RAIL++-M | 2,580,061,174 B |
> | `describe.py` | `describe.rs` | **Qwen3-VL-2B-Instruct**, one grade sentence per photo, sha256-pinned | Apache-2.0 | 4,255,140,312 B |
> | `depth.py` | `depth.rs` | **MoGe-2 ViT-L + normal head**, the AI lens blur's depth map, sha256-pinned; its inference code is vendored in `python/_moge/` (see `VENDORED.md`) because the upstream package pulls a web UI, a mesh library and a CUDA extension that must compile | MIT (DINOv2 backbone code Apache-2.0) | 1,323,815,904 B |
> | `face.py` | `face.rs` | **MediaPipe Face Landmarker** bundle (`face_landmarker.task`, float16, version 1: BlazeFace short-range detector, Face Mesh V2, blendshapes), sha256-pinned; run by the `mediapipe` package; the Portraits mode's face and eye outlines. When the whole-frame pass finds fewer faces than asked, the same models search again on overlapping 2×2, 3×3 then 4×4 tiles, so a face down to 1/25 of the frame's long edge is found | Apache-2.0 (all three model cards) | 3,758,596 B |
>
> **Faces, portrait masks and the protected blur (v1.14.0).** `face.py` writes
> JSON rather than a mask: every face's box, the detector's score, the face
> outline and both eye outlines, in the input picture's pixels. `face.rs`
> validates it, fills each outline and feathers it, and unions all faces into
> one face mask and one eyes mask; the skin mask is the face mask narrowed by a
> colour range seeded from the face's median colour — sampled on the frame
> DEVELOPED with the recipe up to that mask (`face::skin_seed_reference`, the
> eyedropper's convention), because that is the pixel the range is matched on —
> and the background mask is
> the subject matte inverted. Each is an ordinary bitmap mask carrying one of
> four new `MaskRole` values — `Face`, `Eyes`, `Skin`, `Background` — so every
> existing mask slider applies to it. The lens blur gains `LensBlur::protect`, a
> soft mask raster (in practice the subject matte) that multiplies the blur
> radius by `1 − alpha`: white stays sharp, the mask's own soft edge is the
> transition, and a protected pixel also stays out of the blur levels around
> it, so the person does not bleed into the background. A blur that names a
> protect mask which cannot be read is not drawn rather than drawn unprotected.
> Without `protect` the blur is pixel-identical to v1.13.0 (pinned by a
> checksum test). Neither reaches a Lightroom sidecar: the lens blur never did,
> and the portrait masks are bitmap masks, which the writer skips and the save
> line names.
>
> **Every pinned model has a copy of ours, and it is tried first (2026-09-20).**
> Each row above is fetched from somebody else's server at a pinned revision,
> and the pin cuts both ways: it is what makes a download verifiable, and it is
> what makes a vanished upstream unrecoverable, because nothing else on the
> internet is that revision. A renamed account or a deleted repo would not be a
> slow download, it would be a feature that cannot start on any machine whose
> cache is cold — which is every new installation. So all 52 pinned files (and,
> since 2026-10-13, MoGe-2's checkpoint, verified the same way) live
> in mirror repositories of ours as well (`Azng0/autoshade-mirror-*`), copied
> from the pins themselves and accepted only after the same sha256 matched,
> then read back and re-verified anonymously, which is the only access a user's
> machine has. The Face Landmarker bundle `face.py` pins (v1.14.0), the one
> download served from Google's `mediapipe-models` bucket rather than a Hub
> repository, joined them on 2026-10-26: its mirror's LFS digest equals the
> pin, and the repo carries MediaPipe's Apache-2.0 licence text verbatim,
> both verified anonymously. [`python/_mirror.py`](../python/_mirror.py) is the one table
> that says where, and `_fetch_verified` walks `sources(url)` — ours, then the
> upstream, which keeps the one re-try it always had. **The order is a
> preference, never a trust decision**: a source decides WHERE bytes come from
> and the digest decides whether they are kept, so a stale or wrong mirror is
> refused by exactly the gate a wrong upstream would be, and the next source is
> tried. The cache identity is deliberately unchanged — `_sidecar.model_dir`
> still names a directory after the UPSTREAM repo and revision, because that is
> what the files are, so no existing installation re-downloads a byte for this.
> Three source invariants hold the table to the sidecars: every pinned model tree
> must have an entry (`embed::tests::every_pinned_model_tree_has_a_copy_of_ours`),
> so must the face bundle's directory (`embed::tests::the_face_bundle_has_a_copy_of_ours`),
> and every executed upstream source must too
> (`denoise::tests::every_executed_upstream_source_has_a_copy_of_ours`), so a
> re-pin that is not mirrored fails in CI rather than on a user's cold cache.
> **Mirroring makes this project a redistributor**, which is why each mirror
> carries the upstream licence: the verbatim text where upstream publishes one
> (BiRefNet MIT, KAIR MIT, SCUNet Apache-2.0) and otherwise the same card
> declaration upstream itself relies on — none of the six Hugging Face
> repositories ships a licence file, all six declare it in card metadata
> (verified 2026-09-20 against the Hub API). Every licence in the table permits
> redistribution; SD 2.1's RAIL++-M use-based restrictions travel with the
> copy, which is what its mirror's card states.
>
> **Licence is a selection criterion, not a footnote.** This is a public
> repository whose product is being copyright registered, and a licence that
> restricts *use* is not cured by not redistributing the weights. SegFormer was
> removed in Batch-4 for exactly that (「for research or evaluation purposes
> only」); CLIP and OpenCLIP were passed over in Batch-5 because their model
> cards say deployment is out of scope and the OpenAI HF mirror carries no
> licence tag at all. In both cases the licence-clean option was also the
> stronger model. `describe.py`'s Qwen3-VL-2B (S2) was chosen on the same
> criterion twice over: it is Apache-2.0 and ungated, and — unlike Florence-2,
> the obvious MIT alternative — its repository ships **no `auto_map`**, so it
> loads through NAMED transformers classes instead of `trust_remote_code`,
> which downloads and executes upstream Python through HF's cache where this
> family's digest gate cannot see it. BLIP-family captioners were passed over
> on fitness rather than licence: they are subject captioners, and a subject is
> the one thing this sidecar must never emit. A paid vision API was rejected by
> the user's own ruling — a library rebuild that is otherwise free and offline
> must not acquire a per-photograph bill, and the photographs must not leave
> the machine to produce a field that lives in a local index.
>
> stronger model. `correspond.py`'s SD 2.1 (step 7a) is the checkpoint the
> DIFT paper measured; its RAIL++-M licence **allows commercial use** — the
> restrictions it carries are conduct-based (unlawful-use clauses that travel
> with the weights), not field-of-use, which is the line SegFormer fell on.
> The official `stabilityai` repo being **delisted upstream** (verified
> 2026-08-26: anonymous 401, authenticated 404) is why the pin names a
> community mirror — adopted only after its fp32 tower digests proved
> byte-identical to an independent uploader's, and the sha256 gate below is
> the only door at run time either way. BiRefNet (R29 B4) is MIT, unmodified and ungated on both the
> weight repo and the code repository it points at — and the checkpoint chosen
> is the GENERAL one, not the `_HR-matting` variant the R27 design document
> named: measured on the photographer's own library, HR-matting returns an
> empty alpha on 4 of 9 real frames, so adopting it as designed would have
> deleted masks rather than approximated them.
>
> **Pinning is now ONE tier, and closing the last gap found a second one
> (R29 C3/C4).** `denoise.py`, `embed.py`, `correspond.py`, `describe.py` and every `segment.py` backend fetch
> every file themselves, gate it on sha256 + an exact byte count, and load from
> a local directory with `local_files_only=True` — the digest is the only door.
> For BiRefNet that gate covers a file that is **executed**: `birefnet.py` is
> the model's own source, loaded through `importlib`, so the digest is what
> stands between upstream and `exec_module`. `trust_remote_code` is never used
> anywhere: it downloads and executes upstream Python through HF's cache, which
> our gate never sees.
>
> Sky was the last holdout — an HF *revision* pin alone, which fixes WHICH tree
> is fetched but not the BYTES — and the reason it was not a four-line copy of
> the BiRefNet gate turned out to be worse than the tokenizer tree it was
> registered as. `OneFormerImageProcessor.__init__` (and the Fast variant alike)
> ends in `load_metadata(repo_path, class_info_file)`, which falls through to
> the hub downloader against **`shi-labs/oneformer_demo`, a different repository,
> a DATASET repo, at its moving `main`** — on every single sky mask.
> `SKY_REVISION` never reached it, `local_files_only` does not stop it (it is a
> separate call with its own kwargs), and the `metadata` key sitting in the
> pinned `preprocessor_config.json` is filtered out and recomputed from the
> download. Proved by running the load under `HF_HUB_OFFLINE=1`, which died on
> exactly that URL. All seven weight/tokenizer files are now fetched and
> digest-gated here, and `repo_path` points at the verified directory so the
> metadata load takes its local branch; the same probe now completes offline.
>
> **And then the class table stopped being fetched at all (R29 收口, ruling
> 11).** `shi-labs/oneformer_demo` declares NO licence (`cardData: null`, tags
> `["region:us"]`), so of every asset this tree pulled it was the only one that
> had never been through the criterion above — pinning its revision fixed which
> bytes arrived, not the terms they arrived under. The user's ruling was to
> replace it with a table of our own, so `python/ade20k_class_table.json` is
> **built from licence-clean facts and shipped in the repo**: class names and
> ids from the MIT model repo's own `config.json` `id2label`, the thing/stuff
> split from that same repo's `preprocessor_config.json` `metadata.thing_ids`
> (the field transformers filters out of the kwargs and recomputes — its
> *content* was never the problem), cross-checked row by row against SHI-Labs/
> OneFormer's MIT `ADE20K_150_CATEGORIES`. All three sources agree on all 150
> rows. It is not a byte copy of the file it replaces — different key order,
> different formatting, 7,085 B against 7,084 — but it is **equivalent where it
> counts, proved at the pixel level**: one frame, two full sky runs, old table
> against ours, byte-identical mask PNGs. So `AI_BACKEND_GENERATION` does **not**
> move and no cached alpha needs re-deriving. The digest gate stays — it now
> pins a file in this repository rather than a download, because a half-written
> checkout is exactly as bad as a moving branch, and `python/*.json` is pinned
> to `eol=lf` in `.gitattributes` so a Windows checkout cannot fail that digest
> on a tree git considers identical.
>
> **The sidecars' budget is not the host's budget (v0.34.0).** Every resource
> bound in this tree is shaped like main memory — `decode::MAX_CONCURRENT_DECODES`
> counts 181 MB previews, `jobs` divides `GlobalMemoryStatusEx` — and a model
> loaded into a GPU is in none of them. So the embedder was fanning out
> unchecked: up to four index workers each spawned their own sidecar, four
> resident SigLIP copies at 1.50 GB of fp32 weights apiece, against consumer
> cards that commonly have 4 GB total. Two rules, both in
> [`src/embed.rs`](../src/embed.rs): the sidecar is asked for `--fp16` (which it
> has implemented since R27 and nothing ever passed — CUDA-only by its own
> construction, and it re-casts to fp32 before normalising, so no invariant the
> Rust side checks moves; measured against an fp32 twin of the same
> 169-exemplar library, `1 - cos` is at most 2.235e-5, the top-5 is identical
> for 168 of 169 leave-one-out queries and no retrieved SET moves at all — the
> one place the drift is visible is the tag argmax, which flips a phrase for 6
> of the 169), and calls are SINGLE-FLIGHTED behind a process-wide
> gate, so at most one model is resident whatever the caller's concurrency.
> 4 × 1.50 GB becomes 1 × 0.75 GB. The gate was chosen over wiring `embed.py`'s
> (already implemented) manifest batching because it also covers the
> develop-time query, which no manifest can merge: `batch --jobs 3` is three
> concurrent single-image calls. What it costs is stated rather than hidden —
> the embedding arm of an index build is now serial, while the decode that
> dominates it still runs four-wide, and the decode PERMIT is released before
> the sidecar rather than held across it.
>
> **What the sidecars are FOR** is the part that matters architecturally. The
> segmenter picks *where* — its output is an 8-bit grey raster the deterministic
> engine samples bilinearly — and the embedder picks *which past edits to show
> the advisor*. Neither one decides a slider. And when a sidecar cannot run, the
> feature degrades with a named reason: the style index keeps its 14-dim
> feature, and an AI mask stays carried-but-unrendered with its adjustment
> SKIPPED rather than applied at weight 0 (a zero under `inverted` would apply
> the edit to the whole frame).
>
> **AI masks are a RECOMPUTATION, and every surface says so.** Lightroom's
> `crs:What="Mask/Image"` carries no raster and no geometry — 105 real
> instances, 21 attribute names, longest value 55 characters — only the intent
> (`MaskSubType` + `ReferencePoint` + `MaskName`) and provenance digests. So
> `segment::resolve_ai_masks` runs OUR segmenter at develop time and caches the
> alpha beside the develop, keyed by photo + subtype + click + frame
> (quarter turns, v0.34.0) + backend generation — staged from the render
> source's pixels in the recipe's own frame, so the alpha is segmented in the
> frame it will be sampled in. For a camera RAW those pixels are its SENSOR
> develop (`segment::mask_source_frame`, 2026-10-26; the face finder draws on
> the same frame), never the embedded preview: a body set to an in-camera 4:3
> aspect stores a centred crop of the 3:2 sensor there, and an alpha cut on it
> landed stretched on the render (the v1.2.2 lesson). A RAW's key carries that
> frame, so an alpha cut on the old one is not served. The result is an approximation of the photographer's intent, never
> a reproduction of Adobe's mask, and `MaskImportReason::AiMaskRecomputed` /
> `MaskLossReason::AiMaskRecomputed` say that in both languages and in both
> directions.

## 1. The core idea

The expensive, judgement-heavy part of developing a RAW photo is *deciding what
to change* (this sky is blown, those shadows are crushed, the white balance is
2°°too cool, straighten the horizon). The mechanical part is *applying* those
decisions. So we split exactly there:

```
  RAW ─► decode + features ─► [vision advisor] ─► EditRecipe ─► [Claude verify] ─► render engine
   .ARW    preview+EXIF+hist     GPT (image)        JSON          QA / accept       │
                                                                                    ▼
                                                            XMP sidecar  +  rendered image
```

**The AI never touches a single pixel.** The vision advisor receives a small
preview image + metadata and returns an [`EditRecipe`](../src/recipe.rs) — a
bounded set of Lightroom/ACR-style develop controls. A deterministic Rust engine
renders from the original RAW using that recipe. Key benefits:

- **Reproducibility** — same recipe + same RAW + the same build ⇒
  byte-identical output, on every run. Across builds the dial layer is stable
  but the pixels are not promised: the compiler is pinned (`rust-toolchain.toml`,
  §5), yet a raised pin or another platform may round differently.
- **Non-destructiveness** — the recipe is a tiny JSON; originals are never modified.
- **Auditability** — every recipe carries a `rationale` + `confidence`.
- **Lightroom interop** — the recipe serialises to an XMP sidecar, so the edit
  shows up as adjustable sliders in your catalog.
- **No hallucinated pixels** — the AI can only turn the same knobs a human would.

## 2. The `EditRecipe` contract

Defined and unit-tested in [`src/recipe.rs`](../src/recipe.rs). Adobe-convention
ranges (sliders −100..=100, exposure in stops, temperature in Kelvin). Every
field is `#[serde(default)]`, so an advisor emits only the controls it moves.
`EditRecipe::clamp()` defends the render engine. `confidence` is **advisory**,
not a gate: it is carried in the XMP comment and shown to the user, while what
actually gates auto-save is the verifier's `Verdict` — a non-Accept verdict
never writes a develop (see §4.3).

Run `cargo run -- recipe-schema` to print a default `EditRecipe` **instance**
(useful for seeing the field set and defaults). It is not the advisor's output
contract: that is a JSON Schema **generated from the control registry**
(`advisor::catalogue`, §3), and it deliberately excludes the engine-only fields
the recipe carries for calibration (`base_curve`, `as_shot_k`/`as_shot_tint`,
the lens-profile block) — an advisor must never emit those.

Local masks (`LocalAdjustment`, v0.22): base geometry (linear / rotatable
radial / bitmap raster) + optional extra **shape components** composed in
order with Lightroom's Add / Subtract / Intersect grammar
(`MaskComponent`/`MaskCombine`, rendered by `render::combined_mask_weight`),
an `enabled` eye toggle (a lossless mute — engine, coverage overlay, export
gate and XMP writer all skip a disabled mask consistently), and an optional
Range Mask refinement. Its sliders mirror the global ones plus two that
exist only per mask: a SIGNED `sharpness` (positive sharpens, negative softens
— ACR's local band, R23-1b) and `hue`, a rotation of every colour under the
mask (R23-1b; the global mixer moves one band across the whole frame instead).
`texture` was a third until R25 gave it a global twin — the two now share one
operator and one radius model (`render::texture_pass`, one function since
v0.34.0), which is what lets the engine assert that a full-coverage masked
Texture is bit-identical to the global one at BOTH signs. Since R25 a
mask also carries **four point curves** of its own (`main_curve` /
`red_curve` / `green_curve` / `blue_curve`, LR's bare `crs:MainCurve` … with
no `PV2012` suffix and no space after the comma — deliberately NOT the global
curve's formatter), each independently sparse: 19 of the 160 reference
sidecars use them, mostly one or two channels. Components, `color_gains` and
`role` are **engine-only**; the radial `angle` is rendered, GUI-editable,
AI-settable and — since v0.32.0 — carried in BOTH XMP directions. It is not
`crs:Angle` verbatim: Lightroom's is a tilt in PIXEL space and ours is a
rotation applied in the normalised frame, and the two differ by up to
11.2° of rendered tilt over the ±44° range real sidecars use, so the
boundary folds one into the other (`xmp::lr_to_engine` / `engine_to_lr`,
an SVD of the aspect-corrected ellipse matrix). The fold needs the frame's
ASPECT, which a Lightroom sidecar declares as `tiff:ImageWidth/ImageLength`
and a photo can be asked for; a document that declares none still exports the
unrotated ellipse and discloses the angle it could not write — that is all
`MaskLossReason::Rotation` covers now. The radial's
`crs:Midpoint` and `crs:Version` are read and written back unchanged — carried,
never interpreted. Bitmap rasters are immutable once referenced: every raster
edit (brush add/erase, feather, expand/contract, the full-resolution guided
refine) bakes a freshly claimed file and repoints the recipe. Deletable rasters
are typed: the zoned reverse-fit's cleanup sites take `store::OwnedRaster`,
constructible only from a fresh claim (or an explicit test scratch that refuses
the calibration corpus), so a borrowed user path handed to a deleting call site
fails to compile — the contract that used to live in a doc comment and, on
2026-08-25, let a test hand the user's calibration mask to the cleanup path.

## 3. The unified AI provider framework (统一 API 框架)

A Rust trait abstracts the two RECIPE-producing calls — `propose` and `verify` —
so providers are interchangeable and transport-agnostic (an HTTP API, or
shelling out to the `claude` CLI). Two roles, each independently configurable in
the in-app **Settings (⚙)** panel. (The later pixel-side AI calls — generative
reimagine/retouch/adjust, heal spot-detection, style-prompt extraction, the denoise and
segmentation sidecars — talk to their endpoints directly rather than through
this trait.)

> **Two AI paths, two panel sections (user ruling 2026-10-20, shipped
> 2026-10-21).** The desktop's single 「AI」 heading became two first-level
> sections: 「AI generation & reverse-fit」 (Reimagine, Adjust generated image,
> Reverse-fit — an image model paints, the fit recovers) and 「AI analysis &
> auto develop」 (Analysis, Adjust the selected variant, Reference library — a
> vision model proposes or adjusts the recipe). 「AI Refine」 is retired; its
> replacement, 「AI adjust」, has its own request box and goes through
> `start_analyze(Some(request))`: the request is the only guidance, the
> current recipe is the base, and a card on AI-generated pixels passes its own
> raster as `produce_recipe`'s `pixels` so the model answers about the picture
> on screen. The proposer may ask for a `kind=ai` mask (sky / subject / object
> under a point); `openai::expand_ai_mask_intents` turns it into the engine's
> `ai_mask` geometry and `segment::resolve_ai_masks` cuts it locally after
> each proposal — the schema does not carry rasters, so the selection is never
> the model's to draw.

Settings keep exactly TWO AI roles (owner ruling 2026-11-21): **analysis**
answers every large-model call except image generation, and **image** only
generates and edits images (`generative.rs`). Every analysis vision call goes
through ONE entry, `advisor::analysis::AnalysisRole`, which reads the
provider, model, key, base URL, tier and API style from the analysis settings
— no caller picks a model or a credential. `api` sends
`advisor::post_vision` (the Responses API, or Chat Completions when the
endpoint has no `/responses` — the analysis role's **API style**); `oauth`
runs the `claude` CLI with `--input-format stream-json --output-format
stream-json --verbose` and the pictures as base64 image blocks on stdin, a
strict schema as `--json-schema`, the answer read from the final `result`
event's `structured_output` (else `result`) — `advisor/claude_vision.rs`,
with the verifier's isolation flags and run mechanics. Through a `.cmd` / `.bat`
shim the schema never rides the command line: it goes into the system-prompt
file after the system text, under a one-line reply rule, without
`--json-schema`, and the strict parser is the gate; a direct launch keeps it on
argv while the line's upper bound stays under 32,767 characters
(`claude_vision::schema_route`). A call with a standing
SYSTEM text (`VisionRequest::system`: the AI edit's role and rules,
`advisor::edits_words::system_text`) sends it on every path as the same text
— the Responses `instructions`, a Chat system message, the CLI's
`--system-prompt-file` (which replaces the CLI's own; a file, not argv,
because a `claude.cmd` shim runs through cmd.exe and its 8191-character
line) — and its request text
beside it; the edit request's own text is short titled sections: THE START,
THE BRIEF, STRENGTH, THE STATE NOW (controls, areas, masks, the references,
the response card), a REVISION's material, THE SCALE, WHAT TO ANSWER.

| Step (all on the analysis role unless marked) | Provider options | Sees pixels? | Job |
|------|------------------|--------------|-----|
| **Proposer** (`advisor::openai`, the historical name) | the analysis role: **OAuth** (`claude` CLI, default model `opus`) or **API** (OpenAI-compatible vision; a model id that takes images) | **yes** (preview) | Look at the photo → emit an `EditRecipe`. |
| **Verifier** (分析) | the analysis role: OAuth (`claude` CLI) **or** API (OpenAI-compatible chat, `/chat/completions`) | **no** (data only) | Reason over EXIF/histogram; **acceptance-verify** the recipe (ranges sane? consistent with metadata & intent? confidence adequate?) and flag/veto bad recipes. |
| **Image generation** (图像 — the image role) | OpenAI's `/images/edits` or a custom endpoint template over an OpenAI-compatible key, or a local Codex bridge fronting a ChatGPT subscription | **yes** | Reimagine, Generative Fill, AI edit. |
| **Visual judge** (R20, `advisor::judge`) | the analysis role, like the proposer | **yes** (reference + candidate renders) | Score a RESULT against a reference (strict-schema `{score, decision, critique, hint}`). Two consumers: the analyze closed loop (proposal rendered → judged → guided revisions, each adopted only when the judge, shown the starting frame, the held render and the candidate render in ONE call (`judge_choice`), prefers the candidate; a tie keeps the held develop) and the reverse-fit's opt-in AI review (target vs fitted render). Since R23-6 the fit review's `hint` is SHOWN (R20 dropped it silently) and, with the opt-in retry (`match --deep`; the GUI's reviewed strength step), is read by `advisor::hint_action` as a CHOICE among the app's own bounded moves (`FitAction`) — never as a parameter value, which is why the closed list lives beside the reply it reads. |

> The verifier judges at the **data level** — recipe + histogram/clipping stats +
> the advisor's rationale — *without* re-doing vision. The R20 judge is the
> complementary eye: it sees only PIXELS (two JPEG renders), runs at the END
> of the look-mutation chain (post style-distillation, WB-anchored by the one
> hoisted calibration snapshot, refine masks carried into the render clone),
> and every adopt/keep/failure branch discloses through the rationale. It is
> one more analysis call with images, so it is an explicit caller decision: interactive
> analyze surfaces pass `judge = true`; `batch` and `eval` pass `false`.

**The AI edit answers; the controls chain is the fallback** (`pipeline::produce_develop`;
owner's ruling 2026-11-22: AI analysis does NOT use the reverse fit, and AI
Analyze and AI adjust are ONE mechanism that edits controls). The chain above
answers a COMPLETE recipe and still serves batch, eval and the fallback.
Every interactive surface — the desktop's AI Analyze and AI adjust, the web
UI's analyze and refine, `analyze`/`auto`/`refine`, Normal's one-click looks,
a box-selected region (its guidance asks for a mask over the box) — goes
through `pipeline::edit::EditSession`:

1. the START: for an analysis the photo's initial develop
   (`pipeline::fit_source`'s calibration-only recipe on its plate); for an
   ADJUST the variant's current recipe on a plate built under its own
   calibration (`pipeline::fit_source_under`) — hand-edited, reverse-fitted
   or AI-analysed alike. The start is rendered (framing off, in the frame the
   deliverable renders, `plate_in_rendered_frame`) and measured at
   `dose::DOSE_EDGE` (640 px);
2. the local segmenter cuts its sky and its main subject;
   `advisor::look::areas_with_subject` makes sky and ground (or one area
   `frame` when either is under 3% of it), with the subject its own area when
   it covers at least `look::SMALLEST_SUBJECT` (5%) and less than
   `look::LARGEST_SUBJECT` (half) of the frame; `advisor::look::measure` reads
   each in CIELAB (L* at the 2/25/50/75/98% weighted quantiles, the mean
   (a*, b*) of its three L* terciles);
3. the library's hits, when it guides, are measured in the same areas (cached
   per entry in the store's `look-cache/`) and become TARGETS
   (`edit::reference_targets`): the references' areas averaged by their scene
   similarity and mixed with the start by the strength;
4. ONE analysis-role call (`advisor::edits::ask_edits`, strict schema
   `control_edits`) shows the start render, the start's controls compact
   (`advisor::controls_text::describe` — values away from their defaults,
   each mask by name, kind and adjustments; a reverse fit's colour field and
   zones, pixel layers, retouching and framing as one "present, kept as is"
   line each, never as data), the areas' numbers, the instruction, the
   references' words, numbers and targets (pictures with the opt-in), and
   gets back EDITS relative to the start — global sliders, HSL cells,
   colour-grading fields, point curves, masks to add / change / remove in the
   controls proposer's own selection vocabulary (`ai` sky / subject / object
   at a point / face / eyes / background, linear, radial, a range, and an
   area to EXCLUDE — the sky or the subject as a Subtract component, which
   keeps a land mask off a sky that a luminance range would take in once it
   is darkened) — the look each touched area or mask should have, and any
   departure from a reference target with its reason (written to the
   rationale only for an area that had a target). Each control the model may
   set goes with its catalogue purpose (`catalogue::Control::purpose`; the
   vignette and grain, the calibration and the black-and-white mix one
   grouped line each). Each mask the start already has is listed with what
   it measures over its coverage as the render applies it — its share, its
   span and its eleven numbers (`edit::session::mask_lines`) — like an area.
   A RESPONSE CARD (`pipeline::edit::card`) shows what ONE STEP of each tone
   and colour control moves in those numbers, measured on this photograph
   from its start: each global control over each area, each mask control
   over a probe mask covering each area (a bitmap of the area's weight) and
   over each mask the start has, in that scope's own units. A mask whose
   coverage reads as an area's in the request (its share and eleven numbers
   the same at the printed precision — an adjust's mask made for that area)
   shares the area's line, named for both and stepped as the mask
   (`card::regions`). The controls are
   the tone and colour kinds of `control_kind::KINDS` that have a probe step
   — the unit the dose moves an engine tool by (`edit_apply::MASK_TOOLS`),
   stepped down at the end of a control's band; the others are named with
   their reason (`card::NOT_MEASURED`: curves, Kelvin, vibrance, the HSL and
   colour-grade fields, the swatch, which has no move without its hue). Each
   line is one control on one region with all eleven numbers in the order
   "expect" answers them, one decimal, a number that rounds away printed 0;
   a line goes only when all eleven round to 0.0 (a display precision,
   nothing decides on it); one render per global control and one per mask
   control per region. The system text tells the model to set every
   control its intent needs, at the strength it means — globals, mixer,
   grading, curves and as many masks as the brief has places — since the
   engine only strengthens what is still short (round 23: round 21's advice
   to "leave the rest free" for the engine took the replies on eight
   photographs from 187 controls to 131, and the blind comparisons followed
   the replies, not the dose rule). It says how the engine uses the answer,
   as it does: it keeps or raises the controls the model set
   (`KNOB_MIN`..`KNOB_MAX` of the change, never down to meet a number; a
   number carried past its look is the check's to name where the picture
   shows the brief over-done or a defect, and then the revision's to pull
   back; only a technical-damage guard holds a control back); the
   tools it may bring where the model left a control unset (a mask it adds
   or changes, the globals' tone-region controls where the start leaves
   them neutral, its own sky mask), as one neutral clause; and that a
   stated number its own edits push the other way leaves, that number
   alone — and so does a number stated as it is now that they move by one
   visible step or more (`edit::against_own`); otherwise the engine holds it
   there.
   The request gives each
   area's span in the frame and the scale of the numbers
   (`advisor::edits_words::scale`: the chroma a grey, a tint, a named colour
   and paint read at, and the chroma a named colour needs at the strength). A clause bound to a place or an object
   is a mask, never a global move; the colour mixer's line says a band moves
   that colour everywhere in the frame, so a clause bound to a place takes a
   mask. A single unusable edit is dropped with its
   reason (`EDIT_DROPPED`), the rest stands;
5. `pipeline::edit_apply::apply` lays the edits on the start's JSON (an
   adjust's base with its rasters anchored to the photo's develop dir first,
   `edit::anchored_base`: a base as the store and `/api/recipe` serve it names
   them by bare file name) —
   every control the edits do not mention is the start's byte for byte, at
   every dose — and new selections are cut locally
   (`pipeline::resolve_develop_masks`). An `ai object` takes up to
   `AI_OBJECT_ALSO_MAX` (4) more points across it (`also`), sent with the
   first as one segmenter prompt (the object's gesture dabs,
   `segment::gesture_prompt_points`): one point on a sign's letter selects
   the letter, points across the panel select the panel. Its cut keeps the
   BODY under its points (`keep_body`, one body per point kept together:
   everything thinner than `BODY_NECK` of the
   cut's thickness at the point is eroded, the part still joined to the
   point grown back within the cut — the segmenter's object is a sign WITH
   its poles) and is CLEAR OF THE SKY seen through it
   (`edit_haze::clear_of_sky`: a pixel the cut holds only in part, within
   `SKY_MATCH` (10, CIE76) of a pixel the sky's cut holds for sure within
   `SKY_REACH` (1 %) of the width, falls with that distance — the gaps of a
   sign's railing; `-clear-` rasters, carried to the raster's size as a
   lowering only), and every new cut's hard edge is widened where the frame is
   featureless (`edit_feather::feather_smooth`: along the contour, in the
   seam guard's own tiles (`dose::Crossings`), where the frame's two rings a
   hundredth of the width apart differ by less than `dose::SEAM_SMOOTH`, the
   alpha is replaced by its blur over `FEATHER_SHARE` (4 %) of the width —
   smoothness read at the dose's size, where the guard reads it — for new
   cuts and for masks the reply changes alike, always from the cut as the
   segmenter left it and written under a name of its own content; carried
   to the raster's own size as a change only; an EXCLUSION's raster only
   grows — the widened edge falls on the side the mask keeps, never back
   into the sky it leaves out). A reply SHAPE (gradient, ellipse) that
   changes colour is kept off each object or subject the reply cut and
   colours ANOTHER way itself (`Applied::keep_shapes_off_cuts`: a Subtract
   of that cut, when `colours_disagree` — saturations of opposite signs, or
   Temp/Tint/swatch pushes in a* b* more than 60° apart; a shape warming a
   warm cut is meant for it; a sky cut is left alone). A colour range's reference written in 0..255
   is read on the recipe's 0..1 scale (`parse_edits`); clamped, it read
   white. The HAZE (`edit_haze::haze_of`, read on the photograph as it came
   — an adjust's base had moved the colours it is read by —
   read per column from the sky cut's bottom down: through photograph with
   no line in it, of the sky's own hue and colourfulness (`HAZE_COLOUR` in
   a* b*) and no more than `HAZE_DARKER` (6 L*) darker than the sky's bottom
   — air brightens toward the horizon, distant land is darker — ending hard
   on a line and fading over `HAZE_RAMP` where it ends on colour, no column
   ending more than the seam guard's ring width below either neighbour (cut
   back, it fades), smoothed sideways; at most `HAZE_MAX_SHARE` (5 %) of the
   frame; joined to the sky's soft selection with no dip between the two,
   `edit_haze::join_band`, whose plain union fell to half along the sky's
   contour and drew a bright line around fogged peaks) belongs to the
   sky: every AI sky cut is joined by it (`-air-` rasters, not feathered),
   so a darkened sky runs on to the land's edge, and every reply mask whose
   coverage lies below it, or that already subtracts a haze (the model's, or
   an earlier session's in an adjust's base, read on another render)
   (`edit_haze::land_groups`), has this session's air subtracted; the haze
   itself is never feathered (an `-soft` haze of an older build goes back to
   its original), as a 4 % feather washed out its 1 % band,
   so light meant for far land does not land in the air behind it, whether
   or not the model names it (`exclude: "haze"` stays for the model to say
   so itself);
6. `pipeline::dose::dose` renders, measures each GOAL (a base area: the
   references' target unless the model named a departure, else its stated
   look, in absolute numbers beside the area's measured start the request
   shows; a mask: its stated CHANGE — five dL*, three (da*, db*) — laid on
   its measured start over its coverage (`edit::changed`; `Expect::change`):
   a new mask's region is measured only once it is cut, and absolute
   guesses ran against the model's own controls; an existing mask's numbers
   are in the request. A stated NUMBER — any of the eleven alike
   — that the stating group's OWN edits, as answered and measured by
   themselves (every other group's knobs at 0), move AWAY from it by one
   visible step or more LEAVES the dose (`edit::against_own`;
   `dose::Goal::left`, read through `dose::seen`) and is named among the
   edits not applied — the controls stand there; the measured response
   itself, never the controls' kinds (a white balance and an orange swatch
   redden a grass whose Tint greens it a little). Only that number leaves:
   the goal's others stay and are dosed, and a goal leaves only when none
   is left (a darkened sky keeps its darkening when the colour its
   darkening fades leaves). A number the look HOLDS (moves by less than
   `OWN_MIN`) is read the same way since round 22: its own edits moving it a
   visible step take it out of the look, and the controls stand. Another
   group's edits on the same pixels are spill, which the own-edits reading
   leaves out, so a hold still guards against spill. An area under the
   globals is read so only when no other stated area moves with its own
   region there; a check's hint binds BEFORE this rule is read, so a number
   it holds that the region's own controls move a visible step leaves too)
   and doses every edited
   control — each one a KNOB with its own factor on its delta from the start
   (`edit_apply::Applied::knobs`) — by a bounded, damped Gauss-Newton solve:
   each knob's response is measured by rendering it a step further, the
   least-squares step toward all the goals is taken within the knobs'
   bounds (`KNOB_MIN`..`KNOB_MAX`, 1..4, and each control's legal range: a
   control the reply set is never scaled below what it answered for a stated
   number — the model edits the controls, the engine adds force, the judge
   checks; only a technical-damage guard takes one lower, below),
   damped (`DAMPING`), each knob pulled toward the reply's own value at
   `MODEL_RIDGE` of its response's energy and moved at most `TRUST` (0.5)
   per round, a step that reads worse is halved — the dose finishes the
   reply's mix rather than replacing it. A number the look moves that the
   edits AS ANSWERED already carry past its stated value, away from the
   start, STANDS where they carried it (`dose::stand_past`, `Goal::stand`):
   the dose aims there (`dose::aim`), so no knob is cut and no tool pushes
   it back for it, while the reading still compares it with the stated
   value and says "past it" for the judge and the revision; the judge names
   a number past the editor's own stated look as a fault only where the
   picture itself shows the instruction over-done or a technical defect
   (past the editor's estimate is not past the brief). The judge's SIZE and
   SCOPE rules (`judge::instruction::SIZE_RULE`, `SCOPE_RULE`), told to the
   editor in the same words (`edits::SIZE_WORDS`, `SCOPE_WORDS`): where the
   instruction's own words give a clause a size (a little, a bit, much, far
   more), those words set how far it goes and the strength scales within
   them; a clause carried visibly further is OVER-DONE — judged from the
   picture, never from the numbers alone. On an adjust, what the request
   keeps or does not name stays as IMAGE 1, and a visible change outside what
   it names is a SPILL, its area held in `hint_points`. Both lower
   `carried_out` as an under-done clause does and make the decision
   'revise'; an analysis gets the size rule and not the scope rule. The
   revision is told what to do with each finding: under-done, further;
   over-done, back toward the start by about what the reviewer says; a
   spill, the mask's selection tightened (its footprint shows it) rather
   than the edit weakened. Instructions without size words keep the bold
   default (round 24's adjusts were accepted at 82-88 with "a bit warmer"
   carried to a flat orange that spilled onto a grey roof). ONE VISIBLE STEP
   (`dose::GOAL_MIN_DISTANCE`, 2 in L* or a*/b*) is the one unit every
   decision reads. A goal's READING (`dose::misses`, `dose::Reading::line`)
   is what it still visibly misses: each of its eleven numbers a step or more
   from its stated value, SHORT of it in the way asked, PAST it, or OFF it (a
   number the look leaves alone, moved), named at the check's own points in
   L* and a*/b* ("people against its stated look: still short: midtones 3 L*
   brighter; past it: white point 9 L* too bright"); a goal with nothing
   left beyond a step is ON TARGET. The share of the start-to-goal distance
   closed (`dose::progress`) rides along in brackets and decides nothing —
   relative to the asked distance, it read a small ask a step from its look
   as 60 % and the check took it for under-done. The solve goes on while a
   goal is not on target and a round still lowers the mean miss, within a
   safety bound of `DOSE_ROUNDS` (14: the rounds `TRUST` needs to carry a
   knob across 1..4 and back); a fixed four rounds stopped the fogged lake
   with its miss still falling. In every stage ONE progress guard holds: a
   step may not leave any goal farther from its look by a visible step or
   more than it stood where the stage started, a goal the step's tools serve
   included — no goal is bought at another's expense, a goal carried past its
   look is as far from it as any other miss, and a change a goal does not
   show is not refused. An area whose weight the
   reply's stated masks cover by `GOVERNED_SHARE` (half) or more is governed
   by them (`dose::masks_govern`): its own goal leaves the dose, so a look
   stated for the whole sky does not pull against the masks inside it; an
   area they cover less is read on the REST of it, so a mask's own change is
   not counted to the area it sits in. Only a mask no more than
   `WIDER_THAN_AREA` (1.25) times the area's weight governs it: a wider mask
   is the less specific region, and its goal is read without the area's
   pixels (`dose::areas_govern`) — a grass gradient over a road stated grey
   was half road, and the dose drove the grass far past its look to bring
   the mean there. A goal read on such a remaining region has its start
   measured again there and, as its goal, that start plus the CHANGE the
   model stated (its look minus the start it was stated against), number
   by number (`dose::rebased`) — never the absolute look laid on a
   different region (a snowy subject asked +27 L* at its L75 where the
   model had stated +6, the snow mask's own lift). The request says so: an
   area's look speaks only for the part of it outside the masks, measured
   from the start numbers shown. An area whose stated look repeats a mask's
   (every number within half a unit) is that mask's statement and leaves.
   Round 22 restored the floor at what the reply answered for every knob,
   global and mask alike: from round 18 the floor was a quarter, and on
   eight analyses of round 21 the dose cut 64 % of the reply's knobs below
   x1, 42 % to x0.25, for numbers the model had anchored on the start it was
   shown (the overcast photograph: contrast, highlights, shadows, blacks and
   saturation set for "faded blacks, rolled-off highlights", nine knobs cut
   to a quarter, the picture "barely changed"). A revision starts from the
   first round's dosed develop (`EditSession::continued`): the masks that
   round made, the engine's own among them, are in its start, and its dose
   measures from that state; the engine's own mask of an area is reused
   there, its tools moved from its values, never added a second time
   (`Applied::add_engine_mask`). The
   DETAIL controls (clarity, texture, dehaze, sharpening, noise reduction)
   are never dosed: area tone numbers see their edge contrast only as a side
   effect, and dosing them by those numbers left clouds rimmed. So
   two global knobs that move the sky and the ground differently are set
   apart, and a knob held at its range's end stops responding while the
   others take over. A step a guard refuses at every length holds a knob
   and solves the rest again: the clipping and the range guards hold the
   knob whose own measured response (its probe that round, along its part
   of the step) does most of what the guard refused — none doing any of it,
   the solve ends — and the progress guard the knob that moved the picture
   most;
7. a goal the reply's own knobs leave with a number still a visible step
   or more from where the dose aims it (`Dosed::open`; a number that stands
   past its look does not count) gets the engine's TOOLS, brought only
   toward what is still short and never to undo what the reply's own
   controls did (`edit_apply::MASK_TOOLS`: exposure,
   contrast, the highlights, shadows, whites and blacks, saturation, Temp,
   Tint and the Color swatch, its hue set toward
   the colour the region lacks — the one control that turns a near-neutral
   surface toward a colour, at the reply's own swatch hue when it set one):
   inside a mask the reply added or changed (from the mask's own values), or
   in a mask of the engine's own for the
   SKY when the globals cannot move it apart from the land ("AI dose: sky",
   no swatch). A ground, a subject or a background is many surfaces, and one
   mask pushing all of it toward the area's mean washes its parts out, so
   the engine makes no mask for them; an area the globals dose gets the
   global stage's tone-region tools the reply left unset instead (contrast,
   the highlights to the blacks: `edit_apply::is_global_tool`), solved
   against every area. What belongs to the reply is read per CONTROL: a
   control the reply set is dosed through its own factor and is never a
   tool, so no tool reverses the reply on the same control; every control it
   left unset is the engine's to use toward the stated numbers. The tools
   are free variables of the SAME solve as the reply's own knobs (those a
   guard held stay held), so a highlights tool holding L95 lets the reply's
   lift go back up where its own dose had cut it — the people of 2026-11-24,
   stated mids up and L95 +3, had their exposure cut to x0.79 because the
   lift raised L95 by 11. Each tool is solved against the goal it was
   brought for alone, costing `TOOL_RIDGE` per unit squared so the engine
   adds the least change that gets a region there, under the one progress
   guard. Every control and tool has one KIND (`advisor::control_kind`:
   tone — exposure, contrast, the highlights to the blacks, a tone curve;
   colour — white balance, saturation, the Color swatch, the colour curves,
   HSL and colour grading; detail — never dosed), and a tool answers only
   the numbers of its kind (a tone tool the L* anchors, a colour tool the
   a* b*: `dose::tool_answers`). No mask carries a curve the dose could solve
   point by point, so no curve is a tool; an engine mask
   whose tools all stay at 0 is not written, and no control the start had or
   a mask the reply only changed ever gains a tool. A step that loses more
   than `CLIP_GROWTH_MAX` of a region's detail to clipping beyond the
   model's own edit is refused — a pixel already at that end in the start of
   this edit, or inside a region whose look asks for that end (its black or
   white point within one visible step of `CLIP_BLACK` / `CLIP_WHITE`), loses
   nothing (`dose::clip_exempt`; the aurora of round 23 read the trees going
   black, as asked, as damage) — so is one that lets a reply mask's luminance or colour range
   take in more than `SPILL_MAX` (10 %) beyond what it selected as answered
   (the range reads the developed pixels, so darkening the globals moves
   it), and `dose::hold_haloes` halves a mask's knobs — the one way a
   reply's knob ends below what it answered, named first for that knob in
   the held list, before any hold a step guard made earlier; the
   clipping, spill and progress guards only hold a knob where it stands —
   while its edits
   change the ring just outside it by more than `HALO_RING_DE_MAX` (1.0 ΔE)
   or leave a SEAM (`dose::seam_step`: its edit differing by more than
   `SEAM_MAX` (6 ΔE), averaged over its whole contour, between the two sides
   of its boundary where the PHOTOGRAPH has no edge there (a crossing the
   photograph hides counting 0, so one short stretch does not hold a mask) — a sky cut through featureless haze; read on
   the start, not on the picture without the mask, where another mask's step
   on the same line would hide it; a crossing whose sides agree but with a
   line between them, the 95th percentile of the L* range over a ring-wide
   window at `SEAM_EDGE` (17) or more, is an edge: a sign's rim against a
   cloud of its own brightness). A
   tool moves only to the side where it helps its own goal by itself, read
   every round, and may cross 0 toward it; the others never push it further
   to the side where it does not help, so tools do not cancel each other's
   side effects with colours nobody asked for.
   The factors (`EDIT_DOSE`), the tools (`EDIT_TOOLS`), where each goal
   stands (`EDIT_READING`, "sky against the references' sky: on target,
   within one visible step (91% of the distance closed)") and what is still
   visibly short (`EDIT_SHORT`: the numbers each region lacks, the knobs at
   their end) ride the rationale. The instruction check reads the same
   reading as evidence it can check by eye: an area still visibly short in
   the way asked is under-done and its hint names it, one within a visible
   step is on target, one past or off its look is a different fault named as
   such; it decides from the picture against the instruction. The check is
   the one authority for the verdict: an accepted develop is delivered as it
   is, whatever the reading; only one it sends back gets the revision round,
   and the check that sees both develops decides which is delivered.

The INSTRUCTION is the brief (`advisor::edits::brief_paragraph`): the typed
direction or the adjust request, else the library's look, else "commit to a
look"; the strength line says how far, never whether. The answer is checked
by `advisor::judge_instruction` (schema `instruction_judgement`), which
carries the WHOLE instruction — the words, the references' words, numbers
and targets, their pictures with the opt-in — and the engine's reading:
FIRST whether the develop carried out the instruction, visibly and far
enough for the strength, SECOND a separate technical gate. A develop not
accepted buys up to `EDIT_REVISION_ROUNDS` (3, the owner's ruling of
2026-11-25) revision rounds, each the same edit started from the BEST develop
so far (`EditSession::continued`; the first round from the first result) —
IMAGE 1 is that result, THE CONTROLS NOW
its controls and masks (the engine's own among them), its areas and masks
measured as they stand, and the masks' FOOTPRINTS as one more image — with, one labelled line each, what the reviewer
found, what is missing (the hint with the measured shortfall), where each
stated look stands and any hint part the engine could not keep with why — all
from the check of THAT develop
(`advisor::edits::EditRevision`). It answers only the edits that change that
state — further where the reviewer says under-done, back or repaired where it
names over-doing or a defect, nothing it did not name — and is dosed the same
way, from that state (analysis and adjust are one function that differ only
in their start; the revision is that function again: answered from the
neutral start, four of eight live revisions were judged no better than the
first and thrown away). The judge returns its hint in words and in
parts (`hint_points`: per area, which tone point or colour must hold as the
start has it and which must move, and which way), and the parts bind the
revision's goals by the rule that binds a stated look to its controls
(`edit::bound_by_hint`, `AGAINST_MIN`): a number a part names that the
revision's look, or its edits as answered, move against it goes back to the
start — the revision's reply knobs keep their floor like any other:
pulling a control back is the revision's act, never the dose's; a region
the hint names with no look stated gets a goal where the
edits as answered break it. A part goes through the same contradiction rule
as a stated look: a colour HOLD on one band of a region whose look moves the
colour of its other bands the way the edits move this one does not bind
(`edit::colour_hold_conflicts`) — no control the edit can bring moves one
band's colour apart, and the instruction outranks the check's side note; the
revision is told, in words, that what inside the mask should keep its colour
belongs outside its selection (a brick building's "keep the roof and the
trims neutral" had cut every warm control of the brick to hold its
highlight colour).
A revision's check sees the develop it revises — the best so far — beside
it (IMAGE 3) and says whether the revision is the better of the two against
the instruction (`better_than_first`); `InstructionJudgement::beats_first`
makes the revision the best only on that verdict — the scores are reported,
not compared (the bridge's milky revision scored 55 against 42). A
revision judged no better is thrown away and the next round starts again
from the best, told what that attempt changed (`edits::reply_words`, its
edits as answered) and the reviewer's reason (`edits::Discarded`), so it
tries another way. The rounds stop when a check accepts, when one cannot be
made, or when they are used up (a round that ended the loop left a city
night at round 2 with a timid teal, round 24). The develop delivered is the best,
with the verdict of the check that saw it: one that accepts a revision and
finds it no better than the best delivers the best as accepted.
`EDIT_REVISED` / `EDIT_REVISION_DEFECT` / `EDIT_REVISION_NOT_KEPT` /
`EDIT_REVISION_FAILED` say, round by round, which stood, and
`AUTOSHADE_EDIT_DUMP` saves every check (`round-<n>/edit-check.json`). At most
`EDIT_MAX_CALLS` (8: the edits and their check, and two calls per revision
round) analysis-model calls; no reverse fit. Whenever the start of a request
has masks — every revision's start that holds the reply's or the engine's
masks, and an adjust from a develop that has some — the request carries one
more image after IMAGE 1 and the references: the masks' FOOTPRINTS
(`edit::footprints`), one sheet whatever their number, a panel per mask in
the order the request lists them, numbered (the names are in the text), each
the start dimmed with what that mask selects lit and tinted at its real
per-pixel weight (`edit::coverage_of`, the range read where the mask runs),
so a feather or a range shows as a fade. The panels are the dose plate's size
(`DOSE_EDGE`, 640 px on the long side) in a near-square grid; the sheet is
scaled down to IMAGE 1's edge (`ADVISOR_PREVIEW_EDGE`, 1568 px) when the grid
is wider — for a landscape frame four masks fit unscaled, nine are about
520 px a panel, sixteen about 390 — and sent as one JPEG. The model places a mask by coordinates and
ranges and otherwise never sees what it selected (a radial's edge on flat
sky, a selection spilling onto poles, a cut through featureless air); the
text says a footprint that takes in the wrong thing is repaired by changing
or replacing that mask's selection. `AUTOSHADE_EDIT_DUMP` keeps it as sent
(`round-<n>/edit-footprints.jpg`). The develop is delivered whatever the verdict
(`pipeline::lands_whatever_the_verdict`). Generated pixels, an analysis model
that is not set up, or a first round that fails run the controls chain with
an `EDIT_UNAVAILABLE` / `EDIT_FAILED` note. `AUTOSHADE_EDIT_DUMP` writes each
round's start, masks, result and parsed reply with its dose into
`round-<n>/`; `AUTOSHADE_DOSE_TRACE` prints every dose tried. The pipeline
tests reach the segmenter, the mask cutter, the references and the renders
through `pipeline::edit::EditTools`.
>
> **Ordering, and its one revision.** R20 decided the REVERSE-FIT's review
> runs AFTER the persist — informational, never gating, every failure a
> status note. That is still the default path and is unchanged. R23-6 revises
> it for one explicitly-chosen case (user decision 2026-08-17 ⑥): with 「deep」
> ticked, the review runs BEFORE the persist and may buy ONE guided retry,
> because a reviewer cannot act on a recipe that is already on disk. The
> analyze loop's ordering is untouched, and the CLI needed none — `match` has
> always evaluated before it writes.

> **The control registry is the single source of the AI contract** (R23-1,
> [`src/advisor/catalogue.rs`](../src/advisor/catalogue.rs)): `RECIPE_CONTROLS` /
> `LOCAL_CONTROLS` list every develop control with its range, neutral value,
> engine-only flag, `crs` key and one-line purpose, and everything downstream is
> DERIVED from them — the strict response schema (both mirrors), the proposer
> prompt's control catalogue, the eval ruler and the style index's reference key
> set. `EditRecipe` is still the data contract; the registry is what keeps the AI
> side and the measuring side from silently falling behind it (a field added to
> the recipe without a registry row does not compile).
>
> R23-1b emptied the registry's engine-only column of everything that was merely
> *staged*: the three manual lens controls entered the schema as
> `["number","null"]`, where **null means "no opinion"** and 0 means "clear the
> photographer's correction" — a distinction `pipeline::carry_over_unrepresentable`
> now honours (it used to overwrite all three unconditionally, which would have
> made the schema addition a no-op on the Refine path). 2026-10-21 (user ruling:
> the AI gets every develop tool it can judge from the preview) widened the same
> mechanism to twenty-five more rows — the post-crop vignette and grain, the
> Black & White treatment with its grey mix (the switch as `["boolean","null"]`),
> and the Calibration panel: `advisor::Opinions` is the set of nullable controls a
> response stated, `openai::take_opinions` strips the nulls before the parse, and
> `carry_over_unrepresentable` copies the base's value only where the model said
> nothing. Still engine-only, each for a stated reason: the engine's own per-photo
> measurement (`as_shot_k`/`as_shot_tint`, `base_curve`, the lens-profile block),
> mask state with no ACR spelling (`components`, `color_gains`, `role`, plus the
> `enabled` eye toggle), the eight detail axes and the CA pair (1–3 px structure
> the preview cannot show), the parametric curve (the point curve says the same),
> the point-colour swatches (picked off the photo), the lens profile scales,
> Transform, de-fringe, HDR and the profile names.

### 3.1 The grade-strength axis — one dial, six gates (R23-3)

How hard the AI pushes is a first-class user input: `recipe::GradeStrength`
(0..1) — the GUI's Analysis-fold **Strength** slider, the CLI's `--strength`,
the web body's `grade_strength`. The reverse-fit's honesty budget (F1) is the
same TYPE read from a second dial: since 2026-09-12 the Reverse-fit fold has
its own **Reverse-fit strength** control — since 2026-11-10 five steps from one
library table (`fit::FitLevel`, also `match --level`), each step naming the
budget, the local areas, their region count and the paid review; persisted as
`Prefs.fit_level` — and neither control reaches the other's function — user decision: a control
belongs to the section whose function it serves, and a function two sections
need gets two controls. It has two NAMED points: `0.50` is the point every restraint
NUMBER in the app was tuned at (the 147-photo eval of `f944ef3` plus
`bd3f9d4`'s highlight-integrity cases) — the ±50/±35 guardrail pair and
`temper`'s knees are bit-for-bit what shipped up to v0.28.0. It is **not** a
"behave like the old release" switch: `0.50` lands in the *balanced* band, while
the verbatim restraint wording those releases sent is now the *restrained*
(`≤ 0.40`) prose, whose soft-cap factor is already 0.93 — so no single strength
reproduces a pre-R23 request in its entirety. `0.65` is the shipped default
(user decision 2026-08-17 — "a bit braver than today, with one click back to the
calibration point").

The value is **deliberately not an `EditRecipe` field**. It is intent for one
analysis, not a develop parameter: in the recipe it would have to be projected
into a Lightroom XMP contract that has no such notion, and it would change
`store::recipe_norm`'s structural fingerprint — the R21 deleted-version registry
documents that a schema drift there fails *open*, so every already-recorded
deletion would lose its structure arm.

Why it is an axis and not a patch: **six** independent places decided "how hard
to push", each a hard-coded constant, and five of them getting braver while one
stays fixed produces a develop exactly as timid as before (the verifier revises it
back, or `temper` compresses it back). All six read the dial.

| # | Gate | Where | What the dial changes |
|---|------|-------|-----------------------|
| 1 | Proposer prompt | `advisor::openai::{strength_clause, guardrail_pair, colour_guardrail_pair, curve_guardrail, look_coverage_clause, colour_neutral_clause, mixer_restraint_clause}` | Three banded restraint templates; the quoted ±Highlights/Shadows and ±Whites/Blacks pair opens from the measured ±50/±35 up to ±75/±55; since G2/G3 **colour carries numbers on the same axis** — an `hsl` band ±10–20 → ±20–40, the four colour-grade wheels' saturation TOTAL 20–40 → 40–80, the tone curve 3–5 → 7–9 points at a depth of 8–15 → 15–30 of 255 and a per-channel curve 4–8 → 8–15 — and the colour-neutral escape hatch stops being unconditional above the restrained band; "most photos need only a couple of HSL bands" becomes an explicit per-control decision |
| 2 | `EditRecipe::temper` | [`src/recipe.rs`](../src/recipe.rs) | The four soft-cap knees/ceilings scale by `1 + (s − 0.5)·0.7` — 0.5 is the shipped 50→70 / 30→45 exactly, and full strength asymptotes at 94.5, still inside the ±100 hard `clamp` |
| 3 | Verifier prompt | `advisor::{verify_flat_clause, verify_cooked_clause}` | The too-FLAT band tightens, the OVER-COOKED band relaxes; the target and the photographer's DIRECTION are stated ABOVE the checklist they modify |
| 4 | Visual judge rubric | `advisor::judge::intent_rubric` | The Develop rubric gains the target and the direction. FitMatch gains neither — a look MATCH has no strength |
| 5 | Style reference wording | `style::render_reference` (+ gate 1's reference clause) | Below Style 0.85 the retrieved habit is a CEILING ("not stronger", "do not exceed it"); at or above it, a FLOOR headed "TARGET style to reproduce". Since v1.2.3 a THIRD voice, `StyleVoice::Background`, is chosen instead whenever a non-empty direction is present at adherence `Direct`/`Brief` — header "STYLE BACKGROUND … The DIRECTION LEADS", and every aim clause hands the decision to the direction (§4.6). This gate is templated on the STYLE axis, not on this dial: strength above 0.70 with Style below 0.85 no longer receives the old committed-tier FLOOR wording. The measured NUMBERS never change in any voice — a dial must not restate what the photographer actually did |
| 6 | No-AI fallback | `advisor::heuristic` | The baseline's histogram-driven recovery goes through the same `temper` dial, so the fallback cannot taste different from the AI path at one setting |

Bands are coarse (≤ 0.4 restrained / ≤ 0.7 balanced / above committed) because
prose cannot be interpolated; every NUMBER on the axis is continuous. One
consequence worth knowing: 0.50 and 0.65 share the balanced band, so they differ
in the guardrail numbers and `temper`'s knees, not in the adjectives.

Two colour changes from the same round are deliberately **not** on the dial,
because neither is a question of how hard to push. The visual judge's BASE
`Develop` rubric gained a POSITIVE colour item beside its existing `colour
health` fault item ("a deliberately designed palette is a strength; judge
whether the colour decisions are coherent, never whether they are small") — the
one-sided rubric asked 30 guided revisions for less colour 17 times and for more
0 times, and a rubric where the only rewardable colour move is not making one is
broken at every strength. The data-only verifier's checklist gained a colour
COMPLETENESS item and a curve MONOTONICITY item for the same reason: its four
measured revisions all pushed in the right direction ("commit harder") through a
checklist that was 100 % tonal. The monotonicity item is a CHECK, not a clamp —
the `MAX_CURVE_POINTS = 256` clamp local to `EditRecipe::clamp` is unchanged
and `temper` gains nothing, exactly as
the fit side's `project_curve_slopes` shapes a proposal rather than bounding the
renderer.

Two things the axis must never touch, both measured defects rather than taste:
`temper`'s **white-point coupling** (`whites ← −highlights·0.3`, global and per
mask — `bd3f9d4` fixed a recipe that dragged sea foam to grey), and the prompt's
matching "recovering highlights must NOT grey out specular whites" rule, which
stays unconditional at every strength. `clamp`'s hard ranges are a safety bound
and are not on the axis either. The **Style** slider is off the strength axis
on purpose too: it says how closely to follow the reference library's looks (a
ceiling below 0.85, a target at or above it), and coupling it to strength would
turn "push harder" into "look more like my references" — the other axis. When a
direction leads at adherence `Direct`/`Brief` the references become background
(`library::StyleVoice`, §4.6); that is not a strength decision either.

This also closes a gap this document had already declared: the verifier row above
has always promised "consistent with metadata **& intent**", while
`build_verify_prompt` took `(recipe, meta, hist)` and could not see the intent at
all. It now takes an `advisor::GradeIntent` — strength plus the photographer's
own direction (the RAW one, never the Refine envelope, which embeds a whole
recipe the reviewer is already reading).

Sketch (final shape):

```rust
trait Advisor {                      // one trait, many providers
    // `ProposeContext` / `GradeIntent` carry the per-call intent (style
    // reference, direction, revision hint, WB anchor, grade strength) so a new
    // input cannot be silently dropped by a call site that still compiles.
    fn propose(&self, img: &Preview, meta: &Meta, hist: &Histogram,
               ctx: &ProposeContext) -> Result<EditRecipe>;                // analysis role (vision)
    fn verify(&self, recipe: &EditRecipe, meta: &Meta, hist: &Histogram,
              intent: &GradeIntent) -> Result<Verdict>;                    // analyst role
}
// propose: OpenAiProvider (analysis::AnalysisRole: HTTP vision | claude CLI stream-json)
//          |  HeuristicProposer (no-AI baseline)
// verify:  ClaudeProvider (claude CLI -p OAuth) |  OpenAiVerifier (HTTP chat, OpenAI-compatible)
```

Provider/model/key selection lives in `autoshade.local.json` (written by the
Settings panel) and/or `.env` — both gitignored; the local file overrides env.
That file lives in the per-user store root, not beside the checkout, so settings
do not depend on which directory the app was launched from (a cwd-relative
`autoshade.local.json` is still read as a legacy fallback).
The OAuth analysis path reuses Claude Code OAuth — **no API key needed**; the
image path and the API analysis path each need an OpenAI-compatible key.

## 4. Components & milestones

| ID | Component | Crate/tool (actual) | Status |
|----|-----------|---------------------|--------|
| M0 | Data model + CLI scaffold | `clap`, `serde`, `serde_json`, `anyhow`, `thiserror` | **done** |
| M1 | RAW decode + features (24 formats; Sony ARW only until R27) | **`rawler` 0.7.2** (preview + EXIF + WB; 725 camera models). Missing-preview formats degrade to a neutral develop and say so; third-party parser panics are caught on the CLI as they already were in the GUI | **done** |
| M1 | Baked-source EXIF (ISO/shutter/aperture/focal/date/make/model from JPEG APP1 + TIFF IFD) | rawler's own `Exif::new` + `GenericTiffReader` — no new dependency, and the SAME extraction the RAW arm uses | **done (R27)** |
| M1 | Unified provider framework + GPT advisor + Claude verifier | `ureq` (HTTP) + `claude` CLI | **done** |
| M2 | Deterministic render engine | `image`, custom tone/colour/WB/clarity/NR/sharpen ops | **done** |
| M2 | XMP sidecar writer (ACR `crs:`, global + local masks) | hand-rolled XML | **done** |
| M3 | `auto` end-to-end + batch | batch fixes its work list up front, then runs it through a bounded pool — `--jobs N` since R27, default 3 for `batch` and 1 for `eval` (their pre-R27 concurrency), capped by the memory budget in [`src/jobs.rs`](../src/jobs.rs) and index-ordered on output; since v0.34.0 that budget is per-FILE where the header is free to read (`jobs::survey_peak_mb` — a native-resolution 16-bit TIFF from LR's "Edit in…" can need more than the corpus constant on its own, and says so before the run starts); "pending" = no develop in the store (recipe.json or `<stem>.xmp`, central or legacy) | **done** |
| M4 | Style retrieval + eval harness (your edits as ground truth) | k-NN over EXIF+histogram, plus an optional SigLIP 2 cosine term (`AUTOSHADE_STYLE_EMBED`, off by default); per-field MAE/bias | **done** |
| M5 | Local web UI | `tiny_http` + vanilla JS (gallery, live before/after) | **done** |
| V2 | AI denoise (high-ISO/astro) | two Python sidecars called from Rust → a non-blind **DRUNet** on the RAW sensor mosaic before demosaic (2026-09-15; the frame's own noise model, GAT + exact unbiased inverse), **SCUNet** on baked sources; the GUI lands the result as a ◈ Denoised negative card | **done** |
| V2 | Baked-source mode (edit exported PNG/TIFF) | extension dispatch; develop runs on loaded pixels | **done** |
| V2 | Generative reimagine / retouch / GUI adjust | OpenAI Images (`gpt-image-*`); reimagine composes a faithfulness scaffold onto the prompt under `high` (the `input_fidelity` parameter is negotiated away on gpt-image-2), measures the result's structural divergence D with the reverse-fit's own statistic (`fit::structure_divergence_for`, threshold `fit::DIVERGENCE_GLOBAL`), disclosures it, and offers a bounded opt-in retry that keeps the closer of two results; `retouch_onto`, `auto_fill_onto` and `adjust_onto` share the private `edit_onto` request core (`Keep::Painted` / `Found` / `Whole`): a painted mask or the area the answer changed is levelled onto the base and composited, a whole-frame edit keeps the answer and its sent-input D | **done (experimental)** |
| V2 | Pixel retouch / heal (spot removal) | deterministic heal engine + vision spot-detect ([`src/retouch.rs`](../src/retouch.rs)) | **done (experimental)** |
| V2 | Look matching / reverse-fit (`match`) | solve for the recipe that reproduces a target rendition, judged per pixel where the two frames correspond and by Lab distribution where they do not ([`src/fit.rs`](../src/fit.rs); zoned variant [`src/fit_zoned.rs`](../src/fit_zoned.rs), range layer [`src/fit_zoned/range.rs`](../src/fit_zoned/range.rs)) | **done** |
| V2 | Cross-image correspondence (content-divergent pairs) | DIFT (SD 2.1) sidecar → 48×48 field of target coordinates + cyclic×smoothness confidences ([`src/correspond.rs`](../src/correspond.rs), [`python/correspond.py`](../python/correspond.py)); CLI `correspond` diagnostic; the reverse-fit consults it automatically on content-divergent pairs (the fit's own D gate, single-sourced) and FULL zone fits weight pairs by confidence + read shifted content at its corresponded position — share gates and Atmosphere zones keep pre-field semantics, and identity/zero fields are conservation-tested to change nothing | **done (7a instrument + 7b estimator wiring)** |

### 4.1 RAW decode (M1)

Backed by **`rawler` 0.7.2** (chosen over the now-frozen `rawloader` for current
Sony body coverage + embedded preview + full EXIF; see [`src/decode.rs`](../src/decode.rs)).
It extracts the embedded JPEG preview (for the vision advisor + UI), a downscaled
histogram with clipping stats, and EXIF (camera/lens/ISO/shutter/aperture/
as-shot WB). Baked sources skip the sensor path and load via the `image` crate —
with their OWN EXIF since R27, read through rawler's `Exif::new` over the JPEG
APP1 / TIFF IFD block, so the same extraction serves both arms.

**Two lists, one definition each (R27).** `decode::RAW_EXTS` (24) and
`pipeline::BAKED_EXTS` (8) are the only extension lists in the tree. Every gate
derives from them — `is_raw`, `is_source`, `is_baked`, the CLI scanners, the
web server's upload gate, the GUI file dialog. The one copy that cannot be
derived, the static `<input accept>` in `src/web/index.html`, is pinned by a test
that prints the exact replacement string when it drifts. Before this there were
four hand-typed copies and the web one had already lost `.orf`, `.rw2` and
`.raw`.

**What the input path refuses, and what it merely discloses.** The dividing
line is whether the NUMBERS are wrong or only the fine detail:

| Situation | Response | Why |
|---|---|---|
| Unknown make / unknown model / no decoder | **Refuse**, each named separately, each offering `DNG_ONRAMP` | Three different failures wanting three different actions |
| Monochrome or 4-colour (CYGM/RGBE) sensor | **Refuse**, before the develop (`render::refuse_unsupported_sensor`) | The engine emits three-channel colour only; deciding after the demosaic spent a full-frame buffer to learn what the metadata already said |
| A camera RAW named `.tif` | **Refuse**, naming the marker that gave it away | The `image` crate would decode a DNG's first IFD — the *thumbnail* — so the photo would open, look right, and develop at a few hundred pixels. Opening wrong is worse than not opening |
| Third-party parser panics | **Named error**, process survives (`decode::guard_parser_panic`) — and the crash modal knows the difference (`panic_guard`) | The GUI has wrapped workers in `catch_unwind` since v0.22; the CLI had nothing, so one malformed file killed a whole `batch` run. The GUI panic HOOK then ran INSIDE both guards and could not tell contained from fatal, so a single unreadable photo raised "AutoShade hit an internal error and must close" over an app that kept running and went on to report that file's own error. `panic_guard`'s thread-local depth — entered by both guards, restored on the unwinding path — is what the hook now reads to keep its own claim-matches-outcome rule; the report is still written either way, headlined "recovered from" instead of "crashed" |
| Embedded preview at an **in-camera aspect crop** (a 4:3 preview over a 3:2 sensor) | **Treat it as the crop it is** (v1.2.2): `reimagine` sizes and sends the sensor frame, `match` fits on a neutral develop of the sensor frame with the calibration composed, the base-look estimator pairs the develop's centred crop | The preview is a display artefact; every consumer that took it for the frame paired two different frames (`fit::same_frame_plausible_dims` is the one rule) |
| No embedded preview (ORF class) | **Degrade** to a neutral develop + say so | rawler overrides no rendition method for 12 of the 24 formats; that is a fact about the format, not a broken file. `embedded_preview` keeps the strict "camera pixels or nothing" contract, because the base-look estimator's method depends on it |
| Non-Bayer CFA (X-Trans) | **Demosaic in-tree over the array's own geometry** (v0.34.0, `render::demosaic_over_cfa_geometry`) + disclose per render | rawler's `PPGDemosaic` is Bayer-only and its guard (`CFA::is_rgb`) checks the pattern's NAME, not its geometry; through v0.33.0 its chroma pass left R unwritten at 8 of the 36 photosites per tile and B at a different 8 — the measured green-dark cast. Now every channel interpolates only from photosites that measured it: colour/tone/framing correct, fine detail approximate and disclosed |
| An ordinary RAW develop whose peak would exceed **4 GiB** — 138,547,333 px and up, at the measured 31 B/px (a 150 MP back; a 102 MP GFX is well clear) | **Refuse**, naming the estimate and its per-pixel basis (v0.34.0, `decode::refuse_raw_develop_over_ceiling`, charged in `render::render_to_image_in` before the sensor is decompressed) | The baked door has refused an over-ceiling file since L02 while the RAW door had NO per-file limit at all, so a ~150 MP back on the default `batch --jobs 3` was the worse instance of the same defect with nothing opt-in about it. The ceiling is the SAME 4 GiB, and the message says outright that `--jobs 1` is not the answer — a single file's peak is not a concurrency budget. This IS a behaviour change: such a file used to be attempted, and would page |
| A RAW whose **sensor plane is over the decoder's OWN allocator ceiling** — after the tile round-up, `width × cpp > 50 000`, `height > 50 000`, or `width × cpp × height > 500 M` | **Refuse**, naming the frame the file declares, the allocation it becomes and the workflow that does work (`decode::guard_raw_plane_extent`, at all four `raw_image` doors; `every_raw_image_door_measures_the_plane_first` is the sweep) | rawler's `alloc_image_plain!` (`pixarray.rs:546-556`) PANICS at that ceiling and checks it BEFORE the `dummy` short-circuit, so the 4 GiB refusal above — charged against a pixel count only the dummy probe can produce — was UNREACHABLE for every frame between the two ceilings, and a third-party panic escaped in its place, reported as "a defect in the third-party decoder" when nothing was defective. `plain_image_from_ifd` (`decoders/mod.rs:598`) charges the ceiling with `decode_width * cpp` as the WIDTH, so a three-sample LinearRaw frame reaches it at a third of the pixel count a Bayer frame would: an upscaler's 19008×12672 DNG in 416×416 tiles asks for 57408 × 12896 and trips both limits at once, while the same run's un-upscaled 9504×6336 pass computes 28704 × 6400 and still opens. Rejects ONLY on proof, like the cyclic-chain guard — an IFD that does not declare itself CFA or LinearRaw is a preview and passes through, so no file that decodes today changes |
| Sensor values below the black level (read noise on a dark frame) | **Keep them signed** through the demosaic and the white balance (v1.17.0, `render::develop_cfa_signed`); the first clamp is rawler's calibrate rule after its matrix on the plain sRGB develop, the profile stage's guard before its hue/sat tables on a profiled one | rawler 0.7.2's rescale clips them to 0 before the demosaic (`correct_blacklevel_cfa`), a positive bias on zero-mean noise: on the night pair (noise sd ≈ 40 DN on a 10–50 DN signal) the darkest band read u/v +1.606/−0.288 clamped and +1.486/−0.405 signed. Done from rawler's public pieces in its own step order (a value above the black is bit-identical) rather than by handing rawler a pre-scaled mosaic, which it clones: that cost 3.9 B/px of peak commit, and this form measures 24.3 B/px against 30.4 before on a 60 MP frame |
| DefaultCrop rectangle off the sensor | **Disclose** and develop un-aligned | Was a silent `None` until R27 — any diagnosis of a misplaced mask started with zero telemetry |
| Untagged **16-bit** baked input | **Disclose** | It is read as sRGB. Right for 8-bit JPEG (web convention); often wrong for 16-bit, which is what an editor produces — LR's "Edit in…" exports ProPhoto. Warning on every untagged JPEG would be a warning nobody reads |

**Which way is up comes from EXIF, not from `RawImage` (v0.30.0).** rawler
0.7.2 hard-codes `RawImage.orientation` to `Normal` for every decoder except
DNG and QTK (`rawimage.rs:389` and `:478`, verbatim `orientation:
Orientation::Normal, //cam.orientation, // TODO fixme`), so until v0.30.0 a
portrait ARW was displayed, developed and exported sideways even though the
orientation stage had been at the head of the chain since 55e7e07. The real
value rides in `RawMetadata.exif` (IFD0 tag `0x0112`), and
`decode::raw_orientation_of` is now the single accessor all ~~three~~ **five**
consumers read — the render/export hook in `render_to_image_in`, `decode_raw`'s
display dimensions and preview transpose, `camera_rendition`, `frame_size`
(added v0.32.0, and the one that feeds the LR radial projection's aspect) and
`pipeline::migrate_recipe_coord_frame`'s path-based twin. A missing tag answers
`Normal` where rawler's own `from_tiff` answers `Unknown`; the two are the same
no-op on the pixel, coordinate and dimension chains, which is asserted rather
than assumed (`unknown_and_normal_are_the_same_no_op`).

**…and the photographer's own quarter turns compose with it into ONE
orientation (v0.33 / R27).** `EditRecipe.quarter_turns` (0..3, clockwise) is
what the toolbar's ⭯/⭮ write, and `render::compose_orientation` folds it into
the EXIF state before any consumer sees either. This works because the eight
EXIF states ARE the dihedral group of the square and are closed under
composition: a user turn on top of a `Transpose` file lands on a state
`oriented` / `orient_point` / `orient_recipe_coords` already handle, so the
engine gains **no second rotation stage** — the property
`compose_orientation_is_the_composition_of_the_two_coordinate_maps` checks
exhaustively over all 9 × 4 pairs. `quarter_turns` is a separate field from
`coord_era` on the same argument `coord_era` is separate from `version`, one
step further: `coord_era` is which frame the stored numbers are IN (a storage
epoch, migrated once), `quarter_turns` is what the photographer ASKED FOR (a
live edit, undone as easily as a slider). It is written `skip_serializing_if`
zero — the rule every recipe field follows whose absent key means its neutral
value (some fifty do), and the one the era stamps `version`, `coord_era` and
`schema_era` cannot follow: an absent era stamp means something different from
the value a fresh recipe stamps, so those three are always written, whereas an
absent turn means exactly zero, so skipping is
lossless AND keeps an un-rotated recipe byte-identical to what v0.32 wrote (R21's
structure fingerprint therefore needs no re-archive pass, unlike v0.31.0's).
`pipeline::rotate_recipe` is the one mover: geometry through
`orient_recipe_coords` **by the delta, never the running total**, raster masks
really turned (`image::rotate90` is lossless and these are our own PNGs; the
`coord_era` migration could only disclose them until v1.6.0, and now re-writes
them the same way under operation-derived names) into freshly claimed names with the originals left
in place, and the turn count last; a raster that cannot be turned refuses the
whole operation rather than leaving a half-turned develop. **Which rasters** is
`LocalAdjustment::turnable_raster_paths_mut`, and the rule is ownership, not
geometry variant: an `AiMask`'s alpha is normally a CACHE of a re-derivation,
which `orient_recipe_coords` drops so the next develop re-segments at the turned
reference point — except on a reverse-fit ZONE (`MaskRole::is_zone`), whose
alpha the fit rendered and solved its dials against. That one is kept and turned
with the bitmaps; dropping it would leave both zone corrections inert until a
model run, and inert forever on a machine with no segmentation sidecar. The XMP sidecar
turns with it since R27 Batch-3 (A8): a document THIS build writes declares its
frame — `tiff:ImageWidth/ImageLength` in the SOURCE frame plus a
`tiff:Orientation` carrying the COMPOSED state (`xmp::frame_declaration`, fed
by `pipeline::photo_frame_aspect`) — which closed the 「the sidecar describes
the unturned frame」 gap Batch-2 registered. Since v1.2.4 the declaration goes
out wherever the merge target does not already carry it, and the target's own
`tiff:Orientation` is CORRECTED when the composed turn has moved away from it —
that is how a turn made here reaches Lightroom. It is a no-op for a recipe
imported from the very sidecar it is saved back into, so a real Lightroom
sidecar still round-trips byte for byte. The turn IS recoverable from a classic
ACR sidecar now (§4.5, the sidecar orientation law); `recipe.json` remains the
authoritative restore path for everything a `crs:` document cannot carry. Not
turned: a photo carrying BAKED pixels — a retouch/AI master is a raster on disk
in the frame it was baked in, so the GUI refuses the turn with that reason on
the button rather than turning the canvas out from under it.

**And WHERE the frame starts comes from the DefaultCrop rectangle, not from the
sensor corner (v0.32.0).** Eight AutoShade renders sat a pure translation of
about **(+31, +20)** full-resolution pixels from where their sidecars'
coordinates put things, with no scale component. The
ARWs carry `DefaultCropOrigin = (32, 20)`, `DefaultCropSize = (9504, 6336)`
inside a `9600 × 6376` raw frame: AutoShade emitted the right SIZE from the
wrong ORIGIN, so recipe coordinates and sidecar coordinates disagreed by
0.34 % of the width at the frame edge. Two facts in the dependency compose to
produce it. rawler measures the default crop against the window its demosaic
read, and TWO shapes of `(active_area, crop_area)` defeat that. The one
v0.32.0 fixed is a size-equal pair at different origins: `decoders/arw.rs:707`
builds `active_area` from the `SonyRawImageSize` tag, which carries a SIZE, so
the origin is pinned at `(0, 0)`, and `imgop/develop.rs:216` applies the
default crop only `if crop.d != intermediate.dim()`, which a pure TRANSLATION
never satisfies. The one it MISSED is no active area at all — and that is the
shape the body it was written for actually has. `AUTOSHADE_RAW_ZOO` over four
ILCE-7RM4A files (2026-09-21) prints `sensor 9600x6376 active none crop
9504x6336@32,20` for every one: no `SonyRawImageSize` tag, no camera-database
borders (`arw.rs:191-196`). rawler then adapts the crop to
`active_area.unwrap_or(crop)` — to itself — so its origin collapses to
`(0, 0)` (`imgop/develop.rs:204-209`) and the crop's SIZE is cut from the
sensor's corner. `decode::aligned_demosaic_roi` answered "nothing to move"
there, so the v0.32.0 fix never fired on the files it was written for; since
2026-09-21 it asks where rawler will cut from instead, and moves the demosaic
ROI onto the declared rectangle in both shapes. That costs nothing (the buffer
is the same size, read from the right place) where a post-hoc crop would pay a
second full-frame copy. Still narrow: a rectangle that would run off the
sensor is refused, and every size-reducing crop is left to rawler's own step.
**A render of this body therefore shifts by (32, 20) from 2026-09-21 on** —
stored crops and mask coordinates now mean what the sidecar means by them,
and the renders before and after are the same picture translated: 0.10 % of the
overlap differs and all of it within 3 px of the overlap's own border.
The frame keeps its SIZE through all of this — only its origin moves — and
crop and mask geometry is stored normalised to the frame (`recipe.rs:1634`),
so **a recipe saved before this date keeps its numbers while the picture
under them moves by (32, 20)**: 0.337 % of the width, 0.316 % of the height.
**Era 2 of `coord_era` (v1.6.0) migrates that.** A recipe stamped era ≤ 1 was
drawn against the window every release up to v1.5.1 cut, and
`decode::source_window` reports, from the same metadata read that answers the
frame and its turn, how far this build's window sits from it
(`SourceWindow::legacy_shift`: the declared origin on the shape rawler cut from
the corner, zero on every other — the v0.32.0 shape has been developed from the
declared origin since v0.32.0, so its era-1 recipes are already in this frame).
`pipeline::migrate_recipe_coord_frame` translates every stored coordinate by
that vector — turned into the display frame by `render::orient_vector`, the
linear part of `orient_point` — through `render::shift_recipe_coords`: the crop
(clamped to the frame: the strip the old window held past the declared crop is
not in this frame to keep), every mask geometry, every brush and gesture dab
token by token, the Range-Mask sample point, retouch centres and donors, and
the colour field resampled at its cell centres. Raster masks are re-written as
translated files (below), and the recipe is stamped era 2. One pass, once, per
recipe file; a recipe this build writes is era 2 from birth, so the two batches
are told apart by the stamp the first era did not have to carry.

Because the frame finally turns, **recipes saved before v0.30.0 hold their crop
and mask coordinates in the SENSOR frame**. `EditRecipe.coord_era` records
which frame a recipe's geometry is drawn in (0 = sensor, 1 = display, 2 =
display measured from the declared crop origin — v1.6.0, above), and
`pipeline::migrate_recipe_coord_frame` turns an era-0 recipe exactly once at
load through `render::orient_point` — the coordinate twin of the pixel
transform, a bijection per orientation state, so the migration is lossless and
reversible. It is deliberately a NEW field rather than a `version` bump:
`version` is the base curve's provenance and is *transplanted* between recipes
on purpose (paste, the Analyze writer, `photo_calibration`, the quit-time
re-stamp), so folding a coordinate frame into it would let a target photo's
era-2 stamp land on geometry that is already display-frame and get it turned a
second time. The migration hooks only the paths that read a recipe FILE (GUI
open, the variant strip, version snapshots, batch export, `api_recipe`, CLI
`apply`); recipes arriving from the browser or from the model are stamped
current-frame at their boundary instead. Raster (`MaskGeometry::Bitmap`) masks
are image files, not coordinates: until v1.6.0 they were left alone and the user
was told so; the migration now re-writes them — turned for an era-0 recipe on a
rotated RAW, translated for era 2, edge samples clamped, an integer move an
exact copy — into a file named after the operation
(`<stem>-e2-o<orientation>[t]-<dx>x<dy>.png`, `pipeline::migrate_raster_file`),
so every recipe that points at the same raster and every pass nothing re-saves
(a CLI render, an `api_recipe` read, an export) lands on ONE file instead of
claiming a fresh one per pass; the original is kept for the snapshots and saved
recipes that still point at it. Under a turn the walk is
`turnable_raster_paths_mut` (the AI caches are dropped and re-segmented, as for
a rotate); under a translation alone it is `bitmap_paths_mut`, caches included,
because a translated alpha is the alpha of the translated picture and keeping it
is what leaves the mask working where no segmentation sidecar can re-derive it.
A raster that cannot be read or written refuses the whole migration — nothing
moves, nothing is stamped, the next reader retries — and the refusal is said
(`LoadMigration::reframe_error`, its own sentence on every surface). Imported
BRUSH groups used to join them on that side of the line for a different reason —
their dab coordinates were carried verbatim so the sidecar round-tripped
byte-faithfully — and R29 C1 moved them off it: the brush RENDERS since R29
Batch-6b, so a verbatim carry meant a mask drawn a quarter turn away from every
parametric shape beside it. The migration now rewrites the stream numerically
(`d` through `orient_point`, `r` and `crs:Radius` rescaled by W/H, because a dab
is a circle in PIXELS while the radius is in width units — that aspect is
`render::CoordFrame`, the input the function had to be given). The accepted cost
is stated where it is paid: a rotated — or portrait — photo's republished dab
stream is no longer byte-identical to Lightroom's, only numerically equal on
Lightroom's own six-decimal grid. An unrotated landscape photo is untouched.
v0.31.0 adds a second stamp built field-for-field on this precedent —
`schema_era` (0 = written before the R25 control set existed; 1 = before
v1.5.0's parametric curve; 2 = before its colour keys — the Calibration panel,
the B&W treatment and the point colours) — for the same
class of reason: see 「the merge treats ignorance as ignorance」 in §4.5.

A third stamp follows the same precedent for the MASK WHITE BALANCE
(v1.18.4): `mask_wb_era` says which scale the masks'
`temperature` and `tint` are stated in. The mask Temp and Tint sliders were
too weak to see — measured on a photograph, Temp +48 moved the mask centre's
blue from 76 to 73 of 255 — so their reach grew: `render::local_temp_to_kelvin`
now moves ∓150 mired at ±100 around its fixed 5500 K anchor (∓80 until
v1.18.3; +100 is about 31 400 K and −100 about 3 000 K, both inside the
Kelvin model's 1 000–40 000 K band, which a 160-mired scale would leave), and
`render::local_tint_to_engine` hands the shared `wb_gains` model twice the
mask's number (green gain 1.4 … 0.6, where it was 1.2 … 0.8). The model's own
Tint constant is untouched, so the global Tint slider and the reverse fit's
white-balance inversion do not move. Both laws are linear in the stored
number, so a saved pair is carried over exactly — Temp × 80/150, Tint × 1/2
(`EditRecipe::convert_legacy_mask_wb`, the one owner; pinned at the gains by
`a_legacy_mask_white_balance_renders_the_same_gains_once_converted` and at
the picture by `a_legacy_recipes_mask_white_balance_renders_as_it_did`) — and
every photo saved before the change renders as it did, with sliders that
read about half.

An absent key is the legacy scale (0); a fresh recipe is stamped 1. The
current stamp is always written and the legacy one never is, so an older
build's recipe that is only passed along — a version snapshot the backup
gate takes, the deleted-version fingerprint — re-serialises exactly as that
build wrote it. The conversion is not in the deserialiser: each door that
reads a SAVED recipe calls it — the desktop app's open, its batch twin and
its version loader, the variant strip's reader, the pipeline's calibration
snapshot, load funnel and export door, the CLI's `apply`, and the web's
`/api/recipe` before the page gets a copy — and none of them rewrites the
file by reading it; the file states the new scale once a save writes it. The
store's own .xmp, where an older build saved only that, is carried over
once as well (`xmp::carry_over_store_xmp`, the step each of its five readers
takes after the read): by the sidecar reader where the document carries
that build's develop in its payload, as the next paragraph describes, and by
that step where it holds `crs:` settings alone. What is NOT a saved recipe is
stamped and left alone: the model's reply, a request body that states no
scale, and the `crs:` settings of a sidecar the user imports —
`crs:LocalTemperature` and `crs:LocalTint` carry the slider's number as it
stands in both directions.

**A sidecar's payload is a saved develop too, and an older build's is carried
over leaf by leaf (2026-11-20).** The payload is the develop a build exported;
one that names no `mask_wb_era` was written by v1.18.3 or earlier, and both
its masks' Temp and Tint and the `crs:` numbers that build wrote beside them
are on the weaker scale. It cannot be converted whole, because its reader
mixes it with the numbers Lightroom left in the document, and those are the
slider's. So `payload::restore` keeps that build's scale all the way through
the reconcile — the payload, the document as written and the document as
found are compared in the numbers that build wrote — and restates each mask
Temp and Tint afterwards, leaf by leaf, by whose number it is: one that build
wrote (Lightroom handed it back as written, or the mask was never written —
muted, a bitmap, past a cap) is carried over with the same
`render::local_wb_from_legacy` a `recipe.json` goes through, and one Lightroom
moved stands. The
result is stamped once. An .xmp AutoShade wrote therefore imports to the
picture it was exported with, whichever version since v1.3.1 wrote it
(`an_older_sidecars_plain_mask_imports_to_the_picture_it_had` and its
siblings, each built from that build's law kept in the test rather than from
today's writer), and a mask Temp or Tint SET IN LIGHTROOM is read at the
number it states and reaches about twice as far. A sidecar written before
v1.3.1 carries no payload: the reader takes its `crs:` numbers as they stand,
as it does a Lightroom document's, so that sidecar's mask Temp and Tint reach
about twice as far as the build that wrote it drew them. The reader has no
rule that carries those over.

**What a mask's colour gains were written as depends on the writer
(2026-11-20).** From v1.17.0 the writer spells a mask's gains as its Temp,
Tint and Exposure (`render::gains_as_white`). Every writer from v1.3.1 to
v1.16.x wrote the mask's OWN three and kept the gains in the payload alone,
naming the recolour as a loss. The document the reader measures against is
today's projection, so every such mask read as moved in Lightroom and lost
its gains — on a sidecar nobody had touched, from v1.17.0 on. The payload's
root names its writer (`Writer="AutoShade X.Y.Z"`, read by
`payload::decode`), and the reader goes by it.

**How the three numbers of a mask with colour gains are read, in a payload
that names no `mask_wb_era` (`payload::paired_mask`, 2026-11-20).** What
decides is how far the written document can be trusted for them. They came
back as the written document has them: untouched — the gains stay and the
mask's own Temp and Tint are carried over. Otherwise:
1. The sidecar carries the record of the document as written. The written
   document is exact, so the three were edited: the gains go, as for any
   sidecar, and the three are read leaf by leaf like a plain mask's — the
   number Lightroom moved stands as the document states it, a Temp or Tint
   that came back as written is still that build's number and is carried
   over, and the Exposure, which has one scale, is the document's.
2. No record, and a writer that projects the gains (v1.17.0 on, or a writer
   the reader cannot name). The written document is a projection made again
   by this build, and an edit cannot be told from a projection this build's
   search does not land on — the likelier by far, since it is every gains
   mask of such a file. No leaf is taken for Lightroom's: the gains go, the
   document's three are taken, and BOTH its Temp and Tint are carried over,
   read as the build that wrote them read them. That is the picture v1.18.3
   drew for the file; taking the leaves that differ as Lightroom's would draw
   them about twice too strong.
3. No record, and a writer older than v1.17.0. The projection form is tried
   first — builds of the weeks before v1.17.0 projected under the older
   version's name — and a document that matches it is untouched. Otherwise
   the three are that writer's own form: the written mask is restated as the
   payload mask's own three (`payload::written_before_the_projection`), the
   same principle as the scale, and the mask is read leaf by leaf WITH its
   gains — that document never carried their colour, so there is nothing to
   remove.
A payload that states today's scale is read as it always was. One test per
row: `an_older_sidecars_gains_edited_in_lightroom_are_read_leaf_by_leaf_beside_the_written_record`,
`an_older_sidecars_gains_that_do_not_retrace_are_read_as_their_writer_read_them`,
`a_projected_sidecar_under_an_older_writers_name_is_untouched`,
`a_sidecar_written_before_the_gains_projection_keeps_its_masks_gains` and
`a_sidecar_written_before_the_gains_projection_keeps_them_through_a_lightroom_edit`.

**The develop reads the stamp as well (2026-11-20).** The mask stage takes a
mask's Temp and Tint through `render::mask_wb_gains`, which reads them on the
scale the recipe states: today's law for a stamped recipe, and for a recipe
that states none the law of v1.18.3 written out as that build computed it
(∓80 mired, the Tint into the model as it stood). A recipe is therefore the
same picture before and after its numbers are carried over — pinned by
`a_legacy_recipes_mask_white_balance_renders_as_it_did` — and what the doors'
carry-over changes is the number a slider shows and how far it reaches from
then on. A reader that missed the carry-over shows stale numbers; it cannot
draw a mask about twice too strong.

It is written out, and not derived from the carry-over, for one reader that
needs the older law to the bit. A sidecar with no record of the document as
written (a fresh export has none) is re-projected from its payload to learn
what that document said (`render::gains_as_white`), and the three numbers
have to be the ones THAT build wrote, within the reader's 2e-4 of a slider
unit. The projection's search does not converge to that: it stops within half
its probe of the optimum, so its answer belongs to its path, and anything
that moves one candidate by one bit can send it elsewhere. Measured over 240
masks (`an_older_builds_projection_is_found_again_measured_over_many_masks`):
today's search restated on the old scale missed for 48 of the 70 whose gains
fit that build's range (by up to 0.36 of a slider unit) and for 169 of the
170 at the end of it (by up to 80 — that build's Temp stopped at its ±100,
today's runs on); that build's numbers carried over candidate by candidate
and rendered by today's law, the same law a last bit apart now and then,
missed for 27 (by up to 0.16); that build's own arithmetic misses none. A
miss costs the mask its gains, and the document's three are then read as
their writer read them (rule 2 above). One consequence follows and is
accepted: a develop saved before the change and exported after it writes the
smaller, converted numbers.
Like `coord_era`, the stamp is a forward break: builds up to v1.18.3 refuse a
recipe that carries the key (`deny_unknown_fields`), and read a sidecar this
build wrote from its `crs:` settings alone.

The migration's crop arm has one subtlety worth naming, because a reader will
otherwise look for the hole R24 registered and not find it (R27 L-16c). A crop
rectangle is normalised against the STRAIGHTENED frame — `render_pipeline`
straightens before it crops — not against the sensor rectangle. That turns out
to cost nothing for a quarter or half turn: `render::inscribed_dims` is exactly
swap-equivariant in `w`/`h`, and rotations commute with each other, so the
inscribed frame of the turned photo IS the turn of the inscribed frame and
`orient_point` maps into it with no residue. What the registration was really
pointing at is a SIGN: `rot(θ) ∘ mirror == mirror ∘ rot(−θ)`, so under the four
mirroring orientation states the straighten was being applied backwards by
`2·θ`, and every crop coordinate then indexed content that had rotated out from
under it. `orient_recipe_coords` now negates `straighten_deg` on exactly those
four states — the same rule it already applied to an ellipse's `angle` — and
all eight states are exact.

**Lightroom's crop is the same rotated-corner encoding the mask box uses**
(R27 Batch-3, `P3-cropangle-model.md`). `crs:Crop{Left,Top,Right,Bottom}` are
not an axis-aligned rectangle: they are two opposite ROTATED corners of the
crop rect as fractions of the un-rotated source frame — `X = (R−L)/2·W`,
`Y = (B−T)/2·H` signed, `p = X cosθ + Y sinθ`, `q = −X sinθ + Y cosθ`, exported
size `round(2p) × round(2q)` — which is bit for bit the decode
`xmp::lr_to_engine` runs for `Mask/CircularGradient`. One family, two consumers,
and the ONE difference is measured rather than assumed: there is no `k = 1.032`
magnification on the crop (global best-fit scale 1.000006). The sign is
`rot(source → export) = −CropAngle`, so `straighten_deg = −CropAngle`, and like
`k` that negation lives only at the XMP boundary — the engine's clockwise
convention does not move. `xmp::lr_to_engine_crop` folds Lightroom's
(corners, angle) into this engine's (inscribed-frame rectangle, straighten) so
the render pipeline is untouched; the conversion is exact except where a
Lightroom rectangle pushed against the edge of the rotated frame reaches
outside the CENTRED inscribed rectangle, which is clamped and DISCLOSED
(`xmp::crop_import_note`) rather than silently trimmed by `EditRecipe::clamp` at
the next save. Measured on the seven library specimens the model rests on, that
clamp costs 0, 0.2, 1.2, 1.3, 6.9, 30.3 and 5.9 px.

**Forward compatibility across all four persisted shapes** (R27 L-17 completes
the set). `EditRecipe` and every plain struct in it carry `deny_unknown_fields`,
so a build meeting a recipe from a NEWER build refuses it loudly and by name
rather than reading a truncated version of it. From R27 that is true of the two
internally tagged enums as well: `MaskGeometry` and `RangeMask` now carry the
attribute on the CONTAINER (which covers every variant and exempts the `kind`
tag). Until then they were the one silent hole — v0.31.0's two new `Radial`
fields were dropped without a word by a v0.30 binary, which then wrote the
truncated geometry back, editing the user's file on their behalf. The old
comment claiming serde cannot deny unknown fields on an internally tagged enum
was simply wrong, and was checked against serde 1.0.228 before it was removed.
The v1.14.0 additions follow the same rule and are disclosed as what they
cost: a recipe that uses a portrait mask role (`face`, `eyes`, `skin`,
`background`) or a protected lens blur is refused by a v1.13.0 or older build,
by name, rather than read with the role demoted to `custom` or the protection
dropped. `MaskRole` has no catch-all variant because one would only help
readers built after it. Recipes that use neither read in older builds as
before, since the new blur field is not written when absent. A Lightroom
sidecar is unaffected: an older build reads a role tag it does not know as
`custom`.
`variants.json` is the deliberate exception in the other direction (see the
strip's `#[serde(flatten)]` capture-all above): it is a LIST the two builds
share, so tolerating and carrying unknown members is the correct behaviour
there, while a recipe is a complete statement and a partial reading of one is
never safe.
The two-layer develop of v1.19.4 follows the recipe's rule: a recipe
that holds two layers is refused by v1.19.3 and older, by the name of the key,
and one that holds one layer is written without either key, byte for byte as
before.

**A develop can hold two layers (v1.19.4, owner's ruling 2026-12-21: the
photographer's own develop always has the last word).** What an AI made — a
reverse fit's look, a generative fill — is the BASE layer; the photographer's
develop is the MANUAL layer, applied to the base's finished picture. The recipe
holds the second layer nested in one of two fields, both an optional boxed
`EditRecipe`, and which field is set says which layer the top level is
(`EditRecipe::layer_focus`):

| `LayerFocus` | the top level holds | nested in |
|---|---|---|
| `Single` | the one develop, as in every earlier recipe | — |
| `Manual` | the manual layer | `base_layer` holds the base layer |
| `Base` | the base layer | `manual_layer` holds the manual layer |

`Manual` and `Base` are two spellings of one develop and draw the same picture
bit for bit (`EditRecipe::rotate_layers` turns one into the other). The
desktop's panels edit top-level fields, so the spelling IS the layer being
edited and nothing else records it. `EditRecipe::push_down` makes two layers of
one: the develop becomes the base under a neutral manual layer, the picture
unchanged.

Every field is classified in one place, the `layer_classification!` table in
[`src/recipe.rs`](../src/recipe.rs). LAYER CONTENT is swapped by a rotation and
means something inside a nested recipe: tone, white balance, presence, the
colour controls, sharpening and luminance noise reduction, the Calibration
sliders, the curves and the masks. A CARD FACT is top-level in every form and
belongs to both layers: the era stamps, the as-shot anchor, the camera start,
the lens, colour noise reduction, the geometry, the post-crop vignette and
grain, the HDR fields, the spot removals, the colour field, the fill layers and
the lens blur. The table expands to a destructure with no rest pattern, so a
new field does not compile until it is put in one of the two lists;
`explicit_zero` is split entry by entry (`LAYER_COMPANIONS`).

`EditRecipe::clamp` holds the shape: never both nested fields (the base is
kept), one level deep, card facts at their defaults inside a nested recipe, the
same value bands and the 64-mask cap for each layer. A nested layer it drops is
counted (`ClampSummary::dropped_layers`) and said. The engine reads one form
only: `ValidatedRecipe::new` clamps and turns the recipe to `Base`, so every
stage below it finds the base layer at the top level, as it always did.

What walks a card's masks or rasters walks both layers, the base layer's first
whatever the form (`EditRecipe::mask_lists`, `all_masks`, `raster_paths_mut`):
the store's path resolve, version freeze and detach, the quarter turn and the
frame migrations, the mask-scale conversions (under the top level's one stamp),
the AI and face mask resolves, the raster snapshot under its one byte budget,
and a paste's strip of photo-bound masks. What is judged on the picture before
it — a range mask (`EditRecipe::before_mask`), a point-colour sample
(`render::point_color_sampling_recipe`) — is cut in the layer in focus: over the
whole base layer when that is the manual one, without the manual layer when it
is the base. (The window's range reference, `range_reference_recipe`, also
leaves out what that layer draws after its masks.) Whether two recipes are the
same develop — the unsaved mark, the backup gate, a deleted version's
fingerprint — is asked without regard to the spelling
(`EditRecipe::same_develop`, `EditRecipe::base_form`).

A model is told one layer: a prompt spells the layer in focus and never the
nested one (`pipeline::advise::prompt_json`) beside the picture of both, and
`pipeline::carry_over_unrepresentable` puts the nested layer back on the answer
untouched. The CLI's `match` and `analyze` write one-layer recipes; `apply`
renders either.

**One dispatch, enforced at the gate (R22).** "A RAW" has a single definition
app-wide (`decode::is_raw`), and the two ways into pixels are separate by
construction: a RAW must be demosaiced by the develop engine, a baked raster is
decoded by the `image` crate. `decode::load_image` therefore **refuses a RAW by
name** instead of failing later as an unrecognised format, and any consumer that
may hold either kind asks `render::source_pixels(path, cap)` — the one two-armed
branch (RAW → neutral `render_to_image` at `cap`; baked → `load_image`,
thumbnailed to `cap` and only ever DOWN). A lib test patrols the remaining
`load_image` call sites so a new consumer cannot re-copy the branch: hand-copying
it is what silently broke full-resolution AI mask refine in v0.22. The patrol is
per CALL SITE — every line naming the gate carries `// baked-by-construction:
<why>` (or `// not-a-consumer-call:` for the gate's own declaration and tests),
and an unmarked line fails the build. It used to assert a FILE allow-list, which
let an already-listed file — including the v0.22 accident site itself — grow a new
hand-rolled decode unnoticed. R23-6 moved two more consumers onto the gate: both
reverse-fit entries (`match`'s `--target` and the desktop reference picker) now
accept a RAW reference through `source_pixels` rather than refusing it by name —
the CLI prints the one thing that makes it honest, that a RAW reference is
developed NEUTRALLY and its own develop settings are not read.

### 4.2 Vision advisor — image processing (M1)

A vision-capable OpenAI model receives the preview + metadata and returns an
`EditRecipe`. What M1 left as **[verify]** is settled by the shipped code
([`src/advisor/openai.rs`](../src/advisor/openai.rs)): the Responses API with a
strict `json_schema` for structured output, the preview sent as a base64
`input_image` data URL, and the model id read from config (default `gpt-5.5`) —
never hardcoded from memory.

### 4.3 Claude analyst / verifier (M1)

The verifier runs on the analysis role — the same role as the proposer, the
judge and every other AI call except image generation — with one of two
providers (set in Settings):
**OAuth** — the `claude` CLI for non-image reasoning + acceptance verification via
`claude -p --setting-sources "" --strict-mcp-config --disable-slash-commands
--output-format json --model <opus>` (default `opus`), reusing Claude Code
OAuth — no API key. `--bare` is deliberately NOT used: since CLI ≥ 2.1.210 it
never reads the stored OAuth login ("OAuth and keychain are never read"), which
is exactly the v0.11.2 auth failure — see `src/advisor/claude.rs`; or
**API** — an OpenAI-compatible chat endpoint (`OpenAiVerifier`, `/chat/completions`)
sharing the same data-only prompt. Either returns a `Verdict` (accept / revise /
reject + reasons). A non-Accept verdict that carries a revision hint buys up to
two revision rounds with the vision advisor. A revision round shows the model
its own previous answer rendered, with that recipe's JSON and the render's
histogram beside the source's, and asks it to edit that answer (a key it leaves
out, or answers null, keeps the previous value). The revision replaces the held
recipe only when its verdict ranks strictly higher (accept > revise > reject);
otherwise the held recipe stands and the visual judge, which sees pixels, takes
over. A verifier that cannot answer at all keeps the proposal, unverified, under
a non-Accept verdict, so it is never saved automatically.

### 4.4 Render engine (M2)

Applies the recipe deterministically, in a pixel stage, a frame stage and a
finish — in that order, which v1.5.0 had to state out loud because the Effects
panel depends on it. Decode → EXIF orientation → working-resolution cap comes
first, then the **auto lateral-CA solve** (`render::lens::solve_lateral_ca`,
which is what rendering Lightroom's 「Remove chromatic aberration」 INSTRUCTION
means: least-squares `R − G` against the radial lever `r·∂G/∂r`, answered in
the manual pair's own integral slider units so a preview and the export decide
the same thing), then the PIXEL stage below, then the FRAME stage (lens geometry
(distortion + CA) → **Transform** → straighten → crop), and finally the FINISHING pass
(`render::frame_and_finish` → `render/finish.rs`): the post-crop vignette and
film grain, which are defined on the cropped rectangle and can therefore live
nowhere else. The pixel stage runs before the geometry because every mask's
geometry is stored in the ORIGINAL frame's coordinates (`MaskFrame`), and the
four surfaces that reach a viewable frame — the RAW render, the baked render,
the GUI canvas and the web preview — now share one function for the tail, so
they cannot drift; the two previews pass `CropPolicy::Keep`, which positions
the finishing pass on the crop rectangle while leaving the frame whole for
slider feedback.

**v1.17.0: each chromatic-aberration channel moves by its own knots alone**
(L04-2). Until v1.16.0 a knot above 1 zoomed all three channels by one
composite fill scale, up to 0.9 px at p42's corners where only blue moves
(`docs/TECH_STACK.md`). The lens geometry stays in the tail for every recipe.

The engine's source is `src/render.rs` and the files under `src/render/`.
Through v1.6.5 the root was one file of 21,842 lines holding everything that was
not already a named sub-module; it is now the module doc, the imports, the `mod`
declarations, two constants and a re-export of every moved item in the
visibility it had (no `render::` path changed), and the code sits where its
stage sits: `source.rs` (RAW decode over the sensor's CFA geometry, the
baked-image door, the develop-to-image entry), `camera.rs` (the camera's colour
matrix, calibration and profile), `as_shot.rs` (the as-shot white balance as
Camera Raw reads it, Sony's SR2 Daylight preset), `wb.rs` (white balance
and the transfer curves), `develop.rs` (the pipeline proper: previews, the
per-pixel and spatial passes, the colour field, vignettes, dehaze), `tone.rs`
(the tone model and its LUTs), `colour.rs` (saturation and vibrance, HSL,
colour grading, Calibration, the B&W mix, Point Color), `luma.rs` (the luma
writes, clarity and texture, the blurs), `masks.rs` (the mask pass and the
frame a mask is sampled in), `mask_weight.rs` / `mask_falloff.rs` /
`mask_raster.rs` / `mask_warp.rs` / `brush.rs` (coverage and range masks, the
measured falloffs, rasters, Lightroom's stored mask frame, the brush),
`mask_owed.rs` / `mask_band.rs` (what a raster mask's band on a content edge
is owed and the layer fold; the read that finds it, v1.18.0),
`mask_memo.rs` (what the mask pass keeps from one develop of a frame to the
next: the lens map, and the frame the first changed mask finds),
`mask_band_memo.rs` (the shape half of the band read, kept from one develop
to the next, v1.18.5),
`geometry.rs` (lens geometry), `orient.rs` (orientation and coordinate frames),
`resample.rs` (flips, downscale, straightening, the bilinear fetches),
`base_look.rs` (the camera-matched base look), `export.rs` (delivery colour
spaces, ICC tagging, the file writers) and `tests.rs` (the module's own tests).
The sub-modules that were already files — `denoise_grain.rs`, `detail.rs`,
`finish.rs`, `hdr.rs`, `lens.rs`, `perspective.rs`, `profile.rs` — are as they
were. The split moved code and did not edit it: beyond visibility and include
paths, every non-blank line of the old file lands once in the new ones. The
tests sit in parts under `tests/`, spliced into `tests.rs` by `include!`, so
every test keeps its name and its path.

The pixel stage, in this order: anchored white balance →
**camera calibration** (the Calibration panel's three primaries and shadow
tint, first because they belong to the camera profile every later stage reads
through) → **de-fringing** (`render/lens.rs`: the two hue windows, on
high-contrast edges only, before anything moves a pixel radially) →
lens-profile vignette → manual vignette → **dehaze in linear light**
(before any tonal work, so the airlight estimate cannot move when Exposure is
dragged) →
tone LUT (exposure/contrast/whites/blacks/highlights/shadows, the parametric
curve, the tone curve and the per-photo camera base curve composed into one
table) → **the B&W treatment's grey mix** when the photo is black and white
(before the channel curves, so a red-channel curve meets the grey the
photographer mixed) → per-channel RGB
curves → 8-band HSL and the **point colours**, both skipped in black and white,
where Lightroom's panel offers the grey mix in their place → colour grading →
clarity → **texture** →
saturation/vibrance (also skipped in black and white) → the Detail panel
(colour noise reduction → luminance noise reduction → sharpening) → local
adjustments (linear/radial/bitmap masks). This is the one develop law for
every recipe (v1.17.0): a camera profile or creative Look the recipe names
adds colour tables in the base develop and changes no stage here. A camera
profile is colour data read from the user's own Camera Raw install, like a
lens profile; it never changes how a control behaves.

The pixel stage does not end at the masks: the colour field reads the frame
they leave, then the SDR rendition when the photo is in HDR edit mode, then the
generative fill's layers are drawn, and the lens blur is last.

**A two-layer develop runs a base pass and a manual pass** (v1.19.4,
`render::develop::develop_layers`, the one function at the three develops that
make a picture: the preview's, the RAW export's and the baked one's):

1. the BASE pass: the stages above on the base layer alone
   (`EditRecipe::base_only`), through the masks, the colour field and the SDR
   rendition to the fill layers;
2. the MANUAL pass (`develop_manual_layer`) on the float frame the base left,
   before anything is packed: the manual layer's white balance, its develop up
   to its masks, and its masks. It develops a finished picture, as a baked
   source's develop does: no capture sharpening by default, no second colour
   noise reduction, and no camera start, lens vignette or spot removal, which
   are card facts and have run. Two card facts are stamped into it: `as_shot_k`,
   the anchor its Temperature is measured from, and `mask_wb_era`;
3. the lens blur, over what both made; then the frame stage and the finish, as
   for any develop.

A one-layer recipe takes the path it always took, nothing cloned. A neutral
manual layer changes no bit of the base's picture, light above white included:
each stage it runs is a no-op at rest, which `src/render/tests/two_layer_develop.rs`
pins. What the base pass clipped is gone before the manual pass starts, so a
manual slider cannot recover it. The readers of a single pass —
`apply_develop_with_rasters`, `preview_before_masks`, the source plate — are
handed or take the base layer alone.

**The writer always pairs channel curves with a composite curve since
v1.17.0** (`xmp::write`). Camera Raw IGNORES `crs:ToneCurvePV2012Red` /
`Green` / `Blue` in a sidecar with no `crs:ToneCurvePV2012` element (a fitted
recipe's three channel curves rendered as if absent), and Lightroom always
writes the composite, so a recipe
with channel curves and no composite one now writes the identity
`0,0 / 255,255`, which reads back as no composite curve
(`channel_curves_always_travel_with_a_composite_curve`).

**The Effects panel renders since v1.5.0** (`render/finish.rs`), for the same
revoked policy as the Detail panel below — and for a second reason of its own:
its two operators are *post-crop*, and until v1.5.0 this engine had no stage
after the crop at all. Both are AutoShade's own first-principles
operators, every constant named (`PCV-*`, `GRAIN-*`).

- **The post-crop vignette** is an exposure-domain gain on a contour centred on
  the CROP: Midpoint places the falloff between 0.40 and 1.00 of the way to the
  crop's corner, Feather sets its half-width, Roundness runs from a rounded
  rectangle (superellipse exponent 6 at −100) through the inscribed ellipse (2)
  to a circle inscribed in the short edge (+100), and Amount is ±4 stops where
  the falloff completes. The three **Styles** differ in
  how they spare highlights: Highlight Priority computes the Highlights recovery
  per channel (which is what shifts colour), Colour Priority computes it from
  the pixel's luminance (which cannot), and Paint Overlay is a flat mix toward
  black or white in the encoded domain with no recovery at all. Highlights acts
  only where the vignette darkens. The contour is sampled at
  the pixel CENTRE, like every other spatial read in the engine
  (`MASK_SAMPLE_CENTRE`); until 2026-09-24 it was sampled at the pixel corner,
  half a pixel up-left of the rectangle it belongs to.
- **Film grain** is two octaves of value noise on a lattice sized in FILM
  pixels (`FilmScale`, the Detail panel's rule), Roughness mixing the coarser
  octave in as an amplitude modulation so the grain clumps rather than merely
  growing, one offset for all three channels (grain is a luminance texture),
  faded out of pure black and pure white. It is a pure function of the lattice
  coordinate measured from the crop's own corner — never an RNG — so a preview,
  its export, and that export repeated tomorrow carry the same grain.

Two R25 additions ride existing stages rather than adding one. **Texture**
(`render::texture_pass`) is a small-radius detail operator placed between
clarity and saturation in the Basic-panel order and called by the global
stage and the mask arm alike — so 「Texture +30」 means the same structure
globally and inside a mask. **Its two halves are not the same operator.**
Positive is the plain `unsharp_luma` of clarity at 0.005·min(w,h) (floor 2),
unchanged since R27. Negative is **a fitted two-arm law since R29
Batch-8-2** (`render::texture_negative_pass` — two
controlled ladders, the second on a clean base after the first turned out to
have been shot with capture sharpening at maximum):

```text
l' = l − w(t)·[ A₁·(l − G_σ₁∗l) + A₂·(l − G_σ₂∗l) ],  t = |slider|/100
A₁ = 0.172443  σ₁ = 0.0031235·min(w,h)      w(t) = t(1+d)/(1+d·t)
A₂ = 0.304888  σ₂ = 0.0002822·min(w,h)      d    = 0.558583
```

Two low-passes mixed in **parallel** (not cascaded), scaled by a hyperbolic
depth law. The shape is a monotone **high shelf** — at −100 a 256 px tone keeps
0.992 and the finest scales settle on the plateau 1 − (A₁+A₂) = 0.523 — and the
transfer at nine periods × five ladder steps is pinned as a test. σ binds to
the **render raster's** short edge, adjudicated at 16× separation by a
two-resolution export pair; this engine develops at full resolution and resizes
last (`main.rs:891-894`), so that is already what `texture_pass` is handed. The
fit only holds in the sRGB-gamma domain, which is where the develop buffer
already lives. **This IS a rendering change for every negative texture value,
global and per mask** — the second such change on this branch: v0.34.0 replaced
the pre-R28 full Gaussian blur (whose endpoint erased fine detail, σ −92 % in
the visual-inspection package) with a band-limited **notch**, and R29 B8-2
replaced the notch's shape outright — the law takes MOST out of the finest
scales, where the notch kept nearly all of a 4 px pattern.
Two honest limits stay registered rather than papered over: the kernel is
fixed (LTI), so it is fitted to the *ensemble* of amplitudes; and
on the 1280 px GUI preview σ₂ falls to 0.241 px, so that arm is **clamped off**
and the preview's negative texture is weaker than the export's by up to 0.076 in
transfer (user ruling: clamp and disclose). The XMP still carries the raw slider
so Lightroom re-renders it with its own model. **Manual CA** (`ca_r`/`ca_b`) folds into the
per-channel radial factor the lens-profile CA correction already builds
(`MANUAL_CA_PER_UNIT = 2e-5` per slider unit, i.e. ±0.2 % of the half-diagonal
at the ends — derived beside the constant), so it is a scaling of an existing
LUT, not a new operator; every geometry consumer reads the one
`geometry_profile` funnel so preview, canvas, export and the web surface can
never disagree about whether the frame moved.

**The Detail panel renders since v1.5.0** (`render/detail.rs`). R25 carried
eight of its eleven controls to Lightroom without drawing them (policy SF4-C:
Adobe-only operators are not approximated); the user revoked that policy on
2026-09-17 ("slight deviation from Lightroom is allowed, compatibility is the
aim"), so all eleven move pixels, as three passes in the order that matters —
colour noise, then luminance noise, then sharpening, so the sharpener never
amplifies what the smoothers were asked to remove:

- **Sharpening** is an unsharp mask on luma whose law was **measured on 2026-09-27**
  (v1.6.5, `render/detail.rs::SHARPEN`): one 61 MP star-field frame at
  Sharpness 0 / 40 / 80 with Radius 1.0, Detail 25, Masking 0, and the
  constants fitted per pixel to what moved between the renders in their
  gamma-encoded luma. Radius
  1.0 is a 0.75 px Gaussian (the limiters broaden the apparent kernel to the
  1.17 px a plain fit reads off the renders). The gain on the unsharp signal
  is about linear in the slider on both sides of an edge (1.9 per unit on the
  bright side, 2.5 on the dark side at Amount 40) and rolls off in the
  shadows (half at a local luminance of 0.014 in gamma 2.2, Hill slope 2.8:
  the frame's dark ground took 0.03 of the sky's gain, so shadow noise is left
  alone). Each side is soft-limited, `f / √(1 + (f / cap)²)` on the free move
  `f`: the bright side at a constant 0.145 (∝ (Amount/40)^0.21), the dark side
  at `1.1 × Y₀ − 0.07 × f` with `Y₀` the pixel's own luminance — a pixel may
  lose about its own luminance and no more, so the ring around a star dips
  with the star and a ring below encoded ~0.15 does not dip
  at all. The move is added to R, G and B alike (`write_luma_additive`), as
  the measured renders moved. **Detail** carries the two caps across its band (no cap
  at 100, a little tighter than 25 at 0; only Detail 25 was measured).
  **Masking** gates the move by the blurred luma's gradient (unmeasured: every
  measured render was at Masking 0), so a flat sky stays untouched at high Masking. A
  mask's signed local Sharpness runs the same operator on the global
  Radius/Detail/Masking; its negative half is still the plain blur toward the
  Gaussian.
- **Luminance noise reduction** is a self-guided filter (He et al. 2010) on
  luma: where a neighbourhood's variance is far above the threshold ε a pixel
  keeps its value, far below it takes the neighbourhood mean. Luminance sets
  the neighbourhood and ε, **Detail** lowers ε (more kept), **Contrast** adds
  back the low-frequency part of what the filter removed. A mask's local Noise
  is the same pass inside the mask.
- **Colour noise reduction** rebuilds the colour-difference planes `R − Y` and
  `B − Y` from a luma-guided fast guided filter (He & Sun 2015) on a subsampled
  grid, assembled against full-resolution luma so colour stops at the edges
  luma draws; **Detail** tightens that edge threshold, **Smoothness** widens
  the offset term that carries low-frequency mottling. Luma is untouched,
  exactly: a rebuilt pixel outside `[0, 1]` has its colour difference scaled
  toward its luma rather than each channel clamped, so a pure black stays 0.

Every radius is in **film pixels** — the sidecar states them at full
resolution — and converts through `render::FilmScale`, the full-resolution short edge over
the working raster's. An export develops at scale 1; the GUI canvas, its
Range-mask references, the fill's picture of a card and the web preview pass
the source's own edge (`decode::film_short_edge`), so they show what the export
looks like downscaled to them — a 1 px radius on a 61 MP frame barely registers
at 1280 px, which is Lightroom's "zoom to 100 %" advice in reverse. The
analysis surfaces (reverse fit, judge) treat their own raster as the film and
compare like with like. A σ below 0.6 raster px runs at 0.6 with its amount
faded by the ratio of the two transfers at Nyquist, and the noise thresholds
divide by the film factor squared, because averaging k × k film pixels already
cut the noise variance by k². The noise-reduction constants are named `Ramp`s
over their sliders: AutoShade's own first-principles values; the sharpening law was fitted on
purpose-shot frames on 2026-09-27, as the bullet above records.

Eleven controls have a non-zero Lightroom default — the Sharpening amount
(v1.6.0), Radius 1.0, Sharpen Detail 25, the three noise-reduction companions
50, and the grain and post-crop vignette companions
(`recipe::LR_COMPANION_DEFAULTS`). A recipe has stored 0 for "the sidecar said
nothing" since R25, so `EditRecipe::resolved` reads a stored 0 as Lightroom's
default and `explicit_zero` names the companions whose 0 is a real value:
written back as `"0"`, read from a sidecar that states `"0"`, carried through
a refine, the era gate and the payload reconcile, and costing no byte until
something is in it — `recipe.json` and `store::recipe_struct_hash` of every
earlier recipe are unchanged. Radius and the vignette's Style have no 0 to
state (`recipe::COMPANIONS_WITHOUT_A_ZERO`). The Sharpening amount is the one
companion whose
default is the SOURCE KIND's — Lightroom sharpens a RAW at 40 (radius 1.0,
detail 25, masking 0) and a baked raster not at all — so it is read through
`EditRecipe::capture_sharpening(raw_source)`: `resolved` on a RAW, the stored
field on a baked raster. The kind is a parameter of the develop
(`render::apply_develop_with_rasters` and every preview entry above it): the
RAW export arm passes `true`, the baked arm `false`; the GUI canvas, its Range
and Point Color references, the retouch models' picture of a card and
`serve`'s preview pass `decode::is_raw` of the source
(`AutoShadeApp::source_is_raw`; a two-layer develop's manual pass is always the
baked kind, so its Sharpening row asks `AutoShadeApp::layer_source_is_raw` and
shows 0 there); the analysis forms (`develop_preview`,
`develop_preview_with` — the reverse fit and the judge) develop as baked, which
is what they did before the default existed. The sidecar writer emits
`crs:Sharpness` only when the amount states something, so an absent amount
lets Lightroom apply its own default for the file, and the payload reconcile
treats the 40 Lightroom materialises into a RAW's sidecar as a
materialisation, not an edit. Before v1.6.0 the default was 0 on both kinds
and the writer always wrote `Sharpness="0"`: a fresh RAW rendered
unsharpened, 40 short of the RAW default, and
its saved sidecar switched Lightroom's default off.

**The parametric tone curve renders since v1.5.0** (`render::parametric_lut`).
Lightroom's Tone Curve panel has a second mode beside the point curve — four
region sliders (Shadows, Darks, Lights, Highlights, ±100) over three movable
splits (25/50/75 % by default) — and the sidecars Lightroom writes carry all
seven `crs:Parametric*` keys (165 fixture sidecars, every one at those
defaults, counted 2026-09-17). The model is a quadratic
B-spline whose interior knots ARE the splits, so each region is one polynomial
piece. Its six control values sit at the Greville abscissae — the two ends and
the four region centres — which makes the spline the identity at rest wherever
the splits sit. A region slider moves its centre's control value by
`PARAMETRIC_REACH` (½) × slider/100 × the region's width: the response is C¹
and reaches into both neighbouring regions, and it is monotone by construction —
two consecutive abscissae lie half the two regions' widths apart, so no reach up
to ½ can reorder the control values, and a B-spline whose control values never
decrease cannot decrease. `build_tone_lut` composes it between the Basic-panel
model and the point curve (sliders → parametric → point curve, all over the
camera base curve), the order the Tone Curve panel lists them in. The splits are clamped
field by field to their own bands (10–70, 20–80, 30–90) and ordered only where
they are used (`EditRecipe::parametric_splits`, a 10-point gap), so a
hand-edited file's crossed splits cannot hand the curve an empty region. The
seven fields serialise only when moved, so an untouched recipe's bytes and hash
are unchanged; the writer emits the block all or none, Lightroom's shape. The
reach is AutoShade's own first-principles choice.

### Transform (v1.5.0 F6) — `render/perspective.rs`

Lightroom's Transform panel, as ONE projective map between the lens resample
and the straighten. Seven manual sliders (two keystones, rotate, scale, aspect,
two offsets), the Upright MODE, and `crs:CropConstrainToWarp`.

The coordinate system is **Adobe's own, measured rather than assumed**. Adobe
does not publish its Upright solver, but it publishes that solver's RESULT: one
3×3 matrix per mode in `crs:UprightTransform_0…5`. Over the 125 matrices in the
operator's library (21 sidecars, 13 with a mode actually selected):

* they are full projective maps — 30 of 125 carry a non-trivial bottom row,
  strongest `h20 = −0.9458` — not affine;
* the frame centre in **[0,1] coordinates** is a fixed point to 8.6e-4 on the
  64 near-identity ones (many to 5e-10), against 2.6e-2 at the sidecar's own
  `UprightCenterNorm` and 3.6e-1 at a [−1,1] centre;
* the normalisation is per axis, not aspect-aware: a 0.9786° rotation carries
  scale 1.017110, the UNIT SQUARE's `cos+sin = 1.016934`, not a 3:2 frame's
  1.011237;
* Adobe has already folded the fill scale in — inverting each of the 13
  selected matrices and mapping the destination corners back, the worst
  excursion outside the source frame is **+0.000000**, 13 of 13.

So a photograph whose sidecar stores an Upright matrix renders that matrix
digit for digit and needs no fill of ours. `render/perspective/upright.rs` is this engine's own
solver, reached only by this app's dropdown on a photograph Lightroom never
solved: no Hough transform, because every edge pixel already states a line
(`l = (gx, gy, −(gx·x + gy·y))`) and the family's vanishing point is the
smallest eigenvector of `Σ w lᵀl`, taken by Jacobi rotations with one robust
re-weighting pass. The families' angles are measured in the per-axis box the
solver works in, so the levelling turn is written back to PIXELS before it is
composed (`atan2(sin a, aspect·cos a)`, rotation `[c, −s/aspect; s·aspect, c]`)
— the same correction the manual Rotate slider received on 2026-09-19; until
2026-09-24 the solver rotated in the box itself, which on a 3:2 frame
over-corrected a horizontal-family tilt about 1.5× and sheared the frame
(Adobe's own `UprightTransform` matrices carry `h10/h01 = −aspect²`, the rigid
pixel rotation written in that box). The keystone row is built from the
families' points AFTER that turn has moved them (`rotate.then(warp)`: the row
runs second, so it must send the points to infinity where the turn has put
them); until 2026-09-24 it was built from the unturned points, and a levelled
Vertical or Full render kept a residual convergence of the turn's own angle.
Guided is a named refusal — it needs guides no sidecar carries in a form this
engine models.

`crs:CropConstrainToWarp` is OBEYED (user ruling, 2026-09-17): at 0 — which is
what all 52 sidecars in the library that carry it say — the empty corners a
manual slider leaves are visible and the photographer's own crop removes them,
exactly as those sidecars show; at 1 the crop shrinks about its own centre, at
its own aspect, until it lies inside the warped frame.

The stage's PLACE in the frame pass — lens geometry, then Transform, then the
straighten — is pinned by
`render::finish::tests::the_frame_stage_runs_the_lens_then_the_transform_then_the_straighten`,
which composes the three orders from the engine's own operators and asserts
byte equality against the one `frame_and_finish` uses and inequality against
its two neighbours. None of the three commutes: a keystone applied before a
straighten has its axis turned with the horizon, and a radial distortion
applied after a translation pulls on a radius the photograph never had.

#### The seven sliders, measured (2026-09-19)

The v1.5.0 kit's fifteen `PERSP-*` cases were each fitted to a homography: a
grid of phase-correlated blocks, coarse to fine, the reference pre-warped by
the running estimate each round so a keystone's local scale change cannot blunt
the correlation, each fit taken within one renderer so demosaic, camera profile
and working space cancel.

The instrument was checked before it was believed, against the two cases whose
answer is known analytically: `PERSP-X+20` must be a pure translation and
`PERSP-SCALE120` a pure scale. It failed both on the first attempt — a white
void along the slid edge produced confident, meaningless correlation peaks, and
an underdetermined coarse seed read a 1.2 scale as a keystone. Void rejection,
an affine seed and a whole-frame first rung fixed it; the same three cases then
fitted exactly.

Five of the seven sliders changed:

| slider | before | the law |
|---|---|---|
| Scale | `s/100`, isotropic | unchanged |
| X/Y Offset | 0.25 of the frame per full slider | **0.8121** per full slider, and the **y sign is opposite** |
| Keystone | +1.0 per full slider, both axes alike | **−0.65** per full slider per SHORT EDGE — sign inverted, and the two axes differ by the frame's aspect, because the offset is divided by one length for both |
| Rotate | a rotation in the per-axis [0,1] box | a RIGID rotation in PIXELS, the slider in degrees |
| Aspect | `ln(1.5)` per full slider | `ln(1.1)` |

The Upright path needed nothing: it renders the sidecar's own matrix. In the
real library that is the path that matters — of 348 sidecars, 13 use Upright
and 3 move a manual slider.

`perspective::VOID` is no longer the one unmeasured value. A vacated part of
the frame fills with pure WHITE, and the fill follows the warp and not the
scene — `PERSP-V+50` whitens the TOP corners of the same frame where
`PERSP-V−50` whitens the bottom. It was black, on the stated reasoning that
black is what every other "no data here" in this engine is. That was a sound
argument for a wrong answer, which is what the kit was for.

#### Two deviations that remain, both measured and both named

**The keystone's same-axis stretch is not applied** (user ruling, 2026-09-19).
A keystone in the kit also carries a scale along its own axis, and that scale
follows the LENS, not the slider: the same slider of 50 stretches one way on a
51 mm frame and the other way on a 15.5 mm one, which no `1/cos φ` can
produce, so it is not a physical tilt term either. Six readings over two
photographs do not identify a law. Settling it needs one photograph at
V = 25/50/75/100 plus V = 50 on two or three further focal lengths.

**Two keystones at once induce no roll here.** The kit's one case with both
keystones moved (`PERSP-MIX`) validates the keystone coefficient at
intermediate slider values, and also shows a roll that a fixed-focal-length
3D tilt does not explain; with one observation there is nothing to fit a cross
term against. No sidecar in the library moves both.

One choice the kit could NOT make: every frame it exported is 3:2, so the length
the keystone divides by is indistinguishable between the short edge, the long
edge and the diagonal. The short edge is taken, because it is
orientation-independent and because a keystone is physically `offset / focal
length`. A portrait or square export would tell it apart.
Everything else in this section is a first-party measurement.

### Spot removal, imported (v1.5.0 F9) — `EditRecipe::retouch`, `retouch::heal_planar`

`crs:RetouchAreas` is Lightroom's spot removal: the dust, the power line, the
stranger on the beach. Until F9 this engine did not read it — and not reading
it did not leave the objects out of the photograph, it put every one of them
back. Measured on the reference library: **25 of 175 sidecars, 121 areas**, all
of them returning to a canvas that said nothing about it.

**What the sidecar states, and what it does not.** Two independent facts live
in one area, and conflating them is what made this reader's first census wrong:

* the **fill** — what made the pixels Lightroom showed. `crs:SpotType="heal"`
  (5 areas) is a plain donor copy. `"heal_patchmatch"` with no
  `crs:fill_method` (99) is Adobe's CLASSICAL content-aware fill — PatchMatch
  synthesising from the frame's own texture, no model involved. The same with
  `fill_method="firefly"` (17) is a generative model's output, stamped with
  `crs:pm_clio_model_version`. `retouch::SpotOrigin` carries this axis.
* the **geometry** — where. `Mask/Ellipse` (84 areas, written as an
  attribute-only `<rdf:li/>`) or `Mask/Paint` (37 areas, a nested
  `rdf:Description` with its own `<crs:Dabs>`). `retouch::RetouchShape` carries
  this one, and a brush reuses the mask side's `BrushStroke` verbatim so that
  one dab grammar, one rasteriser and one sensor-frame rotation serve both.

For **116 of the 121** the pixels are NOT in the sidecar — Adobe keeps its own
result in its own store and records only where. So this engine re-solves each
area from the frame's own pixels and says which areas those are: the Retouch
panel names the count, names how many Adobe synthesised, and offers
「✨ Regenerate those areas」, which paints exactly those shapes into the shared
brush mask and runs the generative verb over them (the result lands as a
pixel layer on the card, like every other fill since 2026-10-01).

**Units, at exactly one place** (`render::retouch_spots`). `crs:SizeX`/`SizeY`
are a half-extent in WIDTH units on both axes — the convention `BrushDab::r`
already records for `crs:Radius`, and the one the library's ellipses measure to
(161.5 px / 9504 = 0.016994 against a stored 0.016938) — while a `HealSpot`
radius is a fraction of the SHORT side. `crs:SourceX`/`crs:OffsetY` are
ABSOLUTE normalised coordinates of the donor centre despite the second name;
read as a relative offset, one of the five that state them lands at 1.76, off
the image. `HealSpot::source` is an offset, so the centre is subtracted there.

**Where it runs, and why no unwarp.** First in `develop_before_masks` (the base
pass of a two-layer develop: the areas are card facts), before every spatial stage, so nothing sharpens a patch seam and no removed
object votes in the local contrast around it. At STORED coordinates, with none
of the `MaskFrame` transport a RADIAL mask needs — because `crs:pm_whole_image_*`
is stated in pixels and its extent is exactly the native sensor rectangle every
time (9504x6336 on 114 areas, 6240x4160 on 6), never a lens-corrected one. These
coordinates live pre-correction, the same frame this engine measured brush dabs
in, so the repaired pixels ride the geometry resample with the rest of the
photograph; unwarping here would apply the field twice. The sensor→display TURN
is a different matter and is real — 7 of the 25 retouched photographs are
`tiff:Orientation="8"` — so `orient_recipe_coords` carries a retouch arm beside
its mask arm.

The heal operator itself moved to a float-native pair of traits
(`retouch::HealRead` / `HealWrite`) for this. Quantising a develop-chain rect to
16 bits to reuse the image path would clip every value above 1.0, so a spot
healed beside a specular highlight would come back with the highlight crushed.

### Stacking and merging (v1.5.0 Track S) — `src/stack/`

Four merges photographers actually shoot for, over ONE alignment:

| kind | what a weight means | what comes out |
|---|---|---|
| `Hdr` | how trustworthy a sample is as a MEASUREMENT of light | a radiance, plus the stops of headroom it recovered |
| `Fuse` | how good a pixel LOOKS | a finished frame, no radiance anywhere in it |
| `Focus` | how sharp a NEIGHBOURHOOD is | one frame sharp throughout |
| `Noise` | every frame alike, minus the readings that disagree | one frame with the grain averaged away |

`Hdr` and `Fuse` are two answers to the same question and both are offered
deliberately: the HDR merge hands the develop pipeline a frame with recovered
highlights and a recorded headroom, which F8's SDR rendition then shapes; the
fusion hands it a finished-looking frame that no amount of headroom can be read
back out of. Neither is a worse version of the other.

**One alignment for all four** (`stack/align.rs`), because the exposure bracket
is the hard case and an aligner that survives it is more than good enough for
the three same-exposure stacks. It is inverse-compositional Lucas–Kanade over a
Gaussian pyramid, in LOG LUMINANCE: a change of exposure is a constant offset
there, and a gradient cannot see a constant. That is the whole reason a bracket
aligns at all. The coarse levels solve TRANSLATION ONLY (2-dof) and the fine
ones the full affine — at 24×18 px a six-parameter fit invents a shear that the
next level down doubles, which measured as `a = 0.979, b = 0.160, d = 0.785`
against a truth of a pure 48 px shift. Measured reach: about 2–4 px at the
coarsest level times 2^(levels−1) — 12 px on a 192×144 frame, 48 px on
384×288, 64 px on 768×576. A per-block refinement pass then answers the thing
one affine cannot: a subject that moved on its own. A block with too little
texture, or too few usable samples at one level, is skipped rather than killed
— it still has the levels above it.

**A step is a guess, and the first version believed it — twice.** A Gauss–
Newton step says where the LINEARISATION expects the cost to fall, not where
the cost was measured to fall. Taken on trust, with every pixel voting equally,
the global fit read a subject that walked across the frame as evidence about
the CAMERA: measured on a five-frame fixture whose frames are registered
exactly and one of which carries a moving rectangle, it answered 539.7 px of
corner travel and pushed 69.42 % of the frame out of view. Two changes, both
of them about trusting only what was measured — samples are weighted
Geman–McClure against a scale of three times the MEDIAN absolute residual (a
median, so the very region that disagrees cannot inflate the number meant to
detect it), and the loop keeps the parameters whose cost it actually measured
on the following pass rather than the last untested step. The same frame then
answers 0.0 px.

The block pass needed the other half of that lesson. It must NOT be robustly
weighted: a frame-wide scale is the GROUND's residual, which after the global
fit is nothing, so weighting here rejects the subject's own motion as an
outlier — driven that way the parallax test read −0.36 px of a −6 px truth.
What it does need is the measured-step rule and a floor under it. A
near-periodic texture matches itself again one period over, so on frames that
had not moved at all the blocks invented 7.5 to 23.3 px of local field, and the
noise stack built on that came out at rms 0.05862 against 0.01472 for no
alignment whatsoever — the aligner doing four times more damage than the noise
it was there to average away. A block's answer therefore survives only if it
beats DOING NOTHING by a clear margin (`BLOCK_MARGIN`, 10 %), which is the
prior the physics offers: consecutive frames of a burst moved a little, not a
lot.

That margin is a test each block takes alone, and alone is not enough. Where
the ambiguity is near-exact the wrong answer beats doing nothing HONESTLY, by
fitting the grain: with the margin in place, six of 96 blocks still answered on
frames that differed only by a painted rectangle, five of them nowhere near it,
every one at ±(4.8, −5.7) px — one period of the fixture's own texture, along
the diagonal its slow structure moves a fifth of the grain in. What separates
motion from ambiguity is not the block but the FIELD: a subject that moved is
several blocks wide and its blocks agree with each other, while a period
re-lock is one block disagreeing with everything around it. So a block's answer
survives only if one of its four neighbours corroborates it to within half its
own length (`FIELD_AGREEMENT`) — one neighbour and not a majority, because the
smallest moving subject this module's tests draw is two blocks by two, where
each block has two neighbours inside the subject and five outside. The invented
field then goes to nothing, and the cost of aligning a registered burst falls
from 8 % of the noise reduction to 3 %.

**The blend is a Laplacian pyramid** (`stack/pyramid.rs`) for `Fuse` and
`Focus`: each band picked from wherever it is best, so a seam lands in a band
where it is invisible. The weights are normalised per level and per pixel;
`expand` samples at `(x − 0.5) · 0.5`, the half-pixel that keeps a level's
grid on the one below it.

**The HDR merge** (`stack/merge/radiance.rs`) measures each frame's exposure
from the PIXELS — the median of the log₂ luma ratio over samples both frames
still record — because metadata is wrong twice over: a bracket shot in aperture
priority records shutter speeds that do not describe the light which reached
the sensor, and a stack assembled from developed files has no shutter speed
left to read. Samples are weighted by Debevec's hat in the form that does not
taper the whole middle away (`1 − (2v−1)¹²`), taken as the MINIMUM over the
three channels so a pixel is withdrawn whole and its hue survives, and by
2^ev so the frame that collected more light carries more of the answer. The
headroom is the 99.9th percentile rather than the maximum — one hot pixel is
not a photograph's dynamic range — and a soft shoulder in STOP space, applied
as a uniform scale on the pixel's brightest channel, brings the recovered range
back under white without moving any hue.

**The three composites** (`stack/merge/composite.rs`) judge in the space the
picture is displayed in, not in linear luminance, because they are judgements
about how a picture LOOKS: a linear luma would weight a shadow's detail at a
fraction of an identical highlight's. The fusion multiplies detail, saturation
and well-exposedness (Mertens); the focus stack blurs its sharpness measure
before it decides anything — a raw Laplacian is a stencil of edges, and beside
a hard edge a defocused frame has a halo where the sharp frame has nothing at
all, so the blend would take the halo — and cubes it, so a resolved region goes
entirely to the frame that resolved it. The noise stack averages in LINEAR
light, where photons add, and withdraws a reading more than three robust
spreads from that pixel's own median, which is how somebody who walked through
one frame disappears.

**Coverage is not optional**: a warped frame keeps its own pixels in the border
wedge (black would be worse — it is a lie the blend would then spread), and
those pixels describe a different part of the scene, so every merge multiplies
its weights by the coverage mask rather than averaging the wedge in.

One entry point loads, merges and writes — `stack::stack_files` — so the CLI's
`stack` command, the GUI's ▦ card worker and the web's `/api/stack` cannot
drift on the rules a merge depends on (sixteen bits in, one framing, the first
frame as the reference).

### HDR edit mode and its SDR rendition (v1.5.0 F8) — `render/hdr.rs`

Lightroom's HDR mode does not change the capture. It changes where DIFFUSE
WHITE sits in it: the brightest stops stop being clipped and become HEADROOM
above white, `crs:HDRMaxValue` says how many, and every Basic slider then acts
on that extended range. Every file this engine writes is SDR, so an HDR
photograph cannot be published as one — but rendering it as if the mode had
never been set is not the alternative, because Lightroom has its own answer to
exactly this problem and writes it into the same sidecar: the SDR RENDITION,
tuned by the seven-control panel Lightroom shows only in HDR mode
(`crs:SDRBlend`, `…Brightness`, `…Contrast`, `…Highlights`, `…Shadows`,
`…Whites`, `…Clarity`). Rendering that rendition is rendering the photograph
the photographer approved for SDR output.

It is the develop's last EDIT stage, after the colour field, because that is
what it is: not another edit but the mapping of the finished edit into the
range this engine can publish. A control that ran before the masks would be one
they could then undo. Only the generative fill's layers (v1.7.0) are drawn
after it: they are pictures of that finished develop, not edits of it. Since
v1.19.4 a card's manual layer develops the picture those leave.

The model is one tone pass plus Clarity, and the headroom gets its OWN curve:

```text
W        = 2 ^ (HDRMaxValue · (1 + SDRBlend/100))     the headroom, linear
shoulder = Reinhard against W, in linear light
lut      = tone_model_knots(SDRBrightness·EV_PER_100,
                            [SDRContrast, SDRHighlights,
                             SDRShadows, SDRWhites, 0]) ∘ shoulder
```

The stops `crs:HDRMaxValue` states enter as a tone mapper's WHITE POINT — the
thing a white point already means — so the shoulder has no free parameter to
fit. It runs first and the seven SDR controls tune what it produced, which is
both what the panel is for and what keeps `tone_model_knots` inside the
SDR-ranged domain it was calibrated in. `SDRBlend` scales the headroom rather
than the shoulder's output, so the curve stays Reinhard — and therefore
monotone — at every blend value, and at −100 the white point falls to 1, for
which the expression collapses to the identity exactly. Blacks is absent because
Lightroom's SDR panel has none; Brightness stands where an Exposure slider
would, because that panel has no Exposure either.

Until 2026-09-19 the headroom reached the picture as a NEGATIVE HIGHLIGHTS push
instead, on the reasoning that a shoulder IS a highlight give-back and that
borrowing the already-calibrated slider beat inventing a private curve. The kit
falsified it. Folding the shoulder into a slider made it inherit
`render::limit_tone_sliders`, whose rule is that a slider must SATURATE and
never annihilate a tonal band — correct for a slider a photographer drags, wrong
for a rendering transform. The shoulder saturated and stopped: at an input of
0.90 the old model could not get past 0.104 below the diagonal, whatever
headroom the sidecar stated; the Reinhard shoulder has no such ceiling.

`hdr_edit` is a HARD GATE on all seven: the sidecar's SDR controls describe
an HDR edit and nothing else. A sidecar can easily carry `crs:SDRBrightness`
from an HDR session the photographer later left; honouring it on an SDR
photograph would re-tone a picture whose owner can no longer see the control
that did it. The values are still stored, still round-tripped, and still light
the develop panel's ● — a value a file holds and no pixel reflects is exactly
the kind a collapsed section hides.

**What is measured here and what is not.** The key spellings and value forms
are first-party: `crs:HDREditMode="0"` on 114 of the reference library's 175
sidecars and `crs:HDRMaxValue="+1.00"` on one, with the seven `crs:SDR*`
spellings read out of the settings key table inside the installed Camera Raw
18.4 build (located by sibling density around `Exposure2012`, not by string
search — the first scan found `SDRBrightnessSlider`, a UI element path, and
`fHDREditMode`, a shader constant, neither of which proves an XMP spelling).
**Not one sidecar in the library has `HDREditMode="1"`**, which is why this
needed a kit at all. The kit's `HDR-ON` settles the shoulder: it is the same
frame with the mode switched on, every SDR control at 0 and
`crs:HDRMaxValue="+2.30"`, so the transfer from the mode-off export of that
frame to this one is the headroom's curve and nothing else. Reinhard on the
stated headroom describes it, and letting the white point float instead of
trusting the sidecar gains nothing worth a fitted parameter — the sidecar's own
number is already the right one. The mid-tones are the least certain part of
the shoulder.

What is still NOT measured: linearity in the headroom, since all three HDR cases
carry `+2.30`, so one white point is pinned and the curve's behaviour at other
headrooms rests on Reinhard's own form; `SDRBlend`, which is 0 in all three; and
`BRIGHTNESS_EV_PER_100` (1), which stays a first-principles value because
`HDR-EXP+1-SDR` moves four SDR controls at once and constrains them JOINTLY —
no kit case moves Brightness by itself. Each is named in `render/hdr.rs` with
the experiment that would replace it.

### The camera profile (v1.5.0 F7) — `render/profile.rs`, `src/dcp.rs`

WHICH rendering a photograph starts from. Three things arrive together because
Lightroom writes them together: `crs:CameraProfile` (the name of a `.dcp` on
this machine), the `<crs:Look>` element (Adobe's creative profile, with a baked
half and a colour table), and the monochrome treatment a Look can carry
instead of the Description's own switch.

**It is nearly universal, so the render had to notice it.** Of the 175 sidecars
in the operator's library, **161 carry a `crs:Look`** — 152 of them Lightroom's
default `Adobe Color`, 5 `Adobe Landscape`, 4 `Adobe Monochrome`. Every one of
the 161 bakes `Amount=1`, three identity per-channel curves, and a master
`ToneCurvePV2012`; `Adobe Color`'s is the gentle S
`0,0 | 22,16 | 40,35 | 127,127 | 224,230 | 240,246 | 255,255`. That curve is a
large part of why a Lightroom rendering looks like a Lightroom rendering, and
until F7 this engine applied its own base curve instead.

`src/dcp.rs` parses the `.dcp` files Adobe installed (a plain TIFF/IFD; every
offset is bounds-checked, because these are files the USER installed and not
files we shipped). `src/adobe.rs` holds the root discovery both it and
`src/lcp.rs` use. **Nothing Adobe ships is bundled or redistributed** — the
profiles are read where they already are, and a machine without them gets a
named refusal rather than a different picture.

Two table facts were MEASURED rather than recalled, because the obvious reading
is wrong:

* an entry is three floats — **hue shift in DEGREES, saturation SCALE, value
  SCALE** — and the storage order is
  `index = (val * hueDivisions + hue) * satDivisions + sat`. Settled on the 60
  genuinely three-dimensional tables in the installed pool by the
  achromatic-plane rule: at saturation index 0 the saturation scale is exactly
  1.0 on 60 of 60 under this reading and 0 of 60 under either alternative. The
  two-dimensional tables (`valDivisions == 1`) — which is every
  `ProfileHueSatMap` Adobe ships — cannot tell the readings apart, which is
  exactly how the first probe got it backwards.
* the pipeline ORDER is RawTherapee's (`rtengine/dcp.cc`), fetched and read
  rather than remembered: reference matrix → HSV → `HueSatMap` → RGB → HSV →
  `LookTable` → RGB.

**A camera profile is colour data (v1.17.0).** A camera profile is colour
data read from the user's own Camera Raw install, like a lens profile; it
never changes how a control behaves. The stage applies the profile's colour
matrices and tables and nothing else: its `ProfileToneCurve` and
`BaselineExposureOffset` are parsed and not rendered, and every stage after it
— white balance, tone, curves, colour, detail, masks — is the one develop law
of a recipe that names no profile, the photo's camera base curve included. A
profile with no tables and no `ForwardMatrix` builds no stage
(`render::profile::tests::a_profile_with_no_tables_is_not_a_stage_whatever_tone_it_states`).

**The colour matrix comes from the profile (v1.17.0).** A profile that carries a
`ForwardMatrix` owns the camera → working transform of its render, built by the
DNG specification's colour model: the white is solved from the
frame's as-shot camera neutral by iterating the profile's two `ColorMatrix`es
interpolated at the white's own temperature (`NeutralToXY`; the temperature by
Robertson's method, `dng_temperature`), the two calibrations are weighted by
reciprocal temperature between their illuminants — one weight for the
matrices and the hue/sat maps — and the white-balanced camera triple goes
through the interpolated, normalised `ForwardMatrix` to XYZ D50, into ProPhoto,
and out through the SDK's Bradford adaptation (`MapWhiteMatrix`) to the working
space (`profile::Stage::build_for`, `develop_camera`). For a Sony ARW the
body's `CameraCalibration` diagonal (its reference Daylight multipliers over
the file's own preset, `as_shot::camera_calibration`, what Camera Raw writes
into its DNG) sits in front of the `ColorMatrix` in that neutral. The
recipe's own white balance is the pixel stage's, after the profile stage, as
for every recipe.

**The base develop (v1.17.0, `render/canvas.rs`).** The profile stage runs
inside the RAW develop, so a surface that hands pixels to the preview develop
hands it the BASE develop of the recipe's `render::BasePart` — the camera
profile and the Look's colour table, never the Look's baked tone curve or
sliders: `render::base_develop` / `source_pixels_for` for the GUI and web
canvases (re-developed in the background when the recipe's part changes,
`ensure_source_part`), the Before view, the fill's card pixels and the reverse
fit's source (`pipeline::fit_source`, a `Plate` in the sensor frame,
`render::source_plate`) — since v1.18.0 not the base develop itself but the
export's own develop of the base with the lens geometry left for later
(capture sharpening included, where the export applies it), decoded back
through the base's pointwise stages (`BaseEncoding`) so that every resample
of it runs where the export's does, and an untouched recipe reads as
identical to its own export — with the light those stages' white clamps cut
put back (J151, below), so a channel the base curve lifts past white is
there for a candidate to pull down, as it is for the export. A recipe that
names no profile — every fresh
develop — has the neutral part, which is the v1.16.0 develop. The base is
UNSHARPENED (the display and the export sharpen once, over it); the heal /
clone / denoise / stack / generative MASTERS bake through
`render::master_develop` / `master_pixels_for` instead, the same part with
the RAW default sharpening, 16-bit, in the sensor frame. A plate also says
which frame its pixels are in (`render::plate_corrected`): the reverse fit
moves its source into the lens-corrected frame when the target was exported
that way (`pipeline`'s target geometry, v1.16.0), and the preview develop and
the fit's rulers then read masks in that frame (`MaskFrame::Corrected`). Every
surface that shrinks a frame goes through `render::thumbnail` /
`thumbnail_exact`: `image`'s own block average is `(sum + n/2) / n`, which on
an f32 frame is the mean + 0.5. A profile without a `ForwardMatrix`, and
every render with no profile, keep the engine's own D65-only matrix; the
no-profile render is byte-identical to v1.16.0 up to the signed black level.

**The creative colour table renders (v1.17.0).** A Look's `crs:LookTable` is
the id of a `crs:Table_<id>` payload in a Camera Raw settings file, and the
payload is the DNG SDK's own "big table" text encoding (`dng_big_table.cpp`): a
Z85-like base85 whose alphabet swaps out the three XML-unsafe characters, five
digits per little-endian `u32` with the least significant digit first, then a
little-endian uncompressed size and a zlib stream; inside, a
`dng_look_table` — kind, version, divisions, the `(hue °, sat ×, val ×)`
entries in the order above, the value encoding. The id is the MD5 of those
bytes, and `dcp::find_look_table` refuses a payload whose digest differs.
Measured on the install: 330 of 330 tables decode and match their id; 24 are
look tables (「Adobe Color」: 36 × 16 × 16, linear value) and 306 are RGB tables,
which stay unrendered and are named as such. The table is read from the
user's Camera Raw install, never bundled. It goes on AFTER the camera
profile's own `ProfileLookTableData`, which stays (a Look names its base
profile, whose maps remain in force). The order was settled on a synthetic
linear-ProPhoto bench whose profile carries 「Adobe Standard」's own
36 × 8 × 16 look table under the 「Adobe Color」 Look: the creative table goes
after the profile's own, not before it and not in its place. (Until v1.17.0 this payload was recorded as
undecodable: zlib had been tried behind a most-significant-digit-first base85.)
A Look whose `crs:Amount` is not 1, a table that is not installed, and an RGB
table are each disclosed by name in `diag.warn` and the develop panel.

The lens-corrected geometry reads the Sony distortion knots by the law
`lensmeta::sony_render_distortion` implements (v1.17.0), worked out from
causal probes — knot sets written into a copy of a raw and read back through
the LensDistortInfo polynomial Adobe DNG Converter 18.7 writes: the knots are
read from the copy in the encrypted SR2 block (editing the plain IFD0 copy
changes nothing), knot i sits at i/(n−1) of the SENSOR half-diagonal, the
camera's radius map t·K(t) is replaced by its least-squares odd polynomial
through the knots i ≥ 1, and that polynomial is evaluated at the ZOOMED
output radius — output u samples Z·u·Q(Z·u), with Z making the frame edge's
maximum exactly 1. Until then the engine evaluated K at the unzoomed radius
and divided afterwards, indexing every knot about 5 % too far out on a lens
whose map reaches 1.054; a magnification that followed the focal length (and
vanished with the lens profile off) was that misreading. The brightest
highlights are clipped, not rolled off.

**Known limit: the map's centre.** The engine centres the distortion map on
the default crop; on this body the sensor's centre sits 16 px right of it
(sensor 9600 wide, crop 9504 from x = 32). A map centred on the sensor would
differ by a sideways translation of 16·(1 − f) px, f the map's radial factor —
largest at the frame centre and near zero in the corners, under 1 px full size
on the lenses measured. It moves no radius. Carrying it means giving the
geometry stage and every map that mirrors it (the mask unwarp, the
sensor-frame raster) a centre other than the frame's, which is outside the
lens metadata reader; it is left, and disclosed here.

**Chromatic aberration and vignetting, read the same way (v1.17.0).** The
Sony CA pair (tag 0x7035, sixteen red and sixteen blue knots) follows the
distortion knots' convention: the red and blue planes are the least-squares
odd polynomial through t·C(t) at the knots i ≥ 1, knot i at i/(n−1) of the
sensor half-diagonal, with no zoom and green the identity. Its radius is the green sample's raw-frame
radius, so `lensmeta::sony_render_ca` evaluates the polynomial at the radius
the distortion map sends each canonical output radius to (a CA spline read
with the distortion toggled off is then a few per cent of radius off, under
10⁻⁵ of a factor on these lenses). Two sidecar switches decide it and the
engine obeys both (`pipeline::obey_sidecar_lens_switches`): with the profile
switched off (LensProfileEnable 0) the camera's CA still applies, so the
engine turns off only the profile's vignetting and distortion; with the setup
Custom the camera's CA does not apply (under LensDefaults, the setup Lightroom
writes, it does), so a sidecar that says Custom turns the camera's CA off. One
limit is kept: the engine warps the rendered RGB rather than the camera's
colour space, so a channel's shift does not leak into the others — on real
knots at most about 2 × 10⁻⁴ of radius, a fraction of a pixel at the frame
edge.

The Sony vignette knots (0x7032, and their SR2 copy) are not the vignetting
the lens setup applies: knot sets rewritten to constants change nothing under
the setups Custom and LensDefaults or with the profile off. With the
profile on, the gain is the Adobe
profile's VignetteModel, 1/(1 + a₁x² + a₂x⁴ + a₃x⁶), x the RAW-frame radius
(before the distortion map) over the node's focal length in pixels
(FocalLength/36 of the sensor width), the bracketing focal nodes blended in EV;
the focus distance is the file's ApproximateFocusDistance when it has one
(written into a test sidecar it moves the gain onto that node's), and the
closest-focus node when it has none, as these Sony files do. Between nodes the
gain is blended in EV, linearly in focal length, in APEX aperture value
2·log₂N and in 1/distance, each chosen over its alternative (1/f, the
f-number, metres) on flat fields written with off-node focal, aperture and
distance values. For a sidecar that names no profile the reader picks the
newest RAW profile for the lens (`lcp::open`). `lcp::LensProfileFile::vignette_gains` implements all of it and
keeps every node — the close-focus nodes the distortion reader drops as
duplicates included; a dimension a lens's nodes vary in and the shot leaves
open is refused, not guessed. The engine applies that gain at the pixel
stage's lens-profile vignette (`render::develop::profile_vignette_lut`), for
every recipe.

The two profile strengths, measured the same way (flat fields for the
vignetting, tile phase correlation on a real 14–24 mm frame for the
distortion). Lightroom honours crs:LensProfileVignettingScale and
crs:LensProfileDistortionScale only for a profile the sidecar NAMES: a
strength of 50 renders at 100 with no crs:LensProfileName under LensDefaults,
Auto or no setup, and at 50 once a setup and the name are there; the digest
and the file name are not needed. The name resolves the way `lcp::open_named`
records: a file name beside a name wins, then the name (not checked against
the lens: a 24–105 mm name renders that profile on a 14–24 mm frame), and no
name resolves nothing — under Custom that is no profile correction at all,
under the other setups Lightroom's own choice. The export therefore writes the setup, the
name and the file name whenever a strength is off 100 on a rendering
component (`EditRecipe::lightroom_named_lens_profile`), and owns the three
keys only while it writes them. The setup is LensDefaults, which keeps the
camera's CA as the render does (ruling 2026-10-29), and Custom only when the
recipe has the camera's CA switched off — the one setup Camera Raw draws none
under (`EditRecipe::lightroom_lens_setup`). The import reads a strength only
when the document names a profile. The vignetting strength `s` is not a
scaling of the gain's departure: the gain at s = 0, 1, 2 is 1, g and
1 + 2(g − 1), and between those the gain is interpolated in EV, where the
old `1 + (g − 1)·s` scaled the departure linearly. The distortion strength
scales the map's departure, as the engine already did. The engine subtracts the sensor's black level
(512 on this body) and no further render black: a 0.005 render black, tried on
p39, overshoots the shadows, so none is applied.

**Every develop starts on the camera base curve (v1.17.0).** A fresh open
stamps the camera-matched curve estimate (`render::camera_base_look`) through
one function, `pipeline::fresh_canvas_start_with` (`CanvasStart`), which every
fresh-recipe entry calls: the GUI open worker, `serve`'s fresh open, the CLI
(`produce_recipe`) and the batch export with no saved develop. A develop
imported from a Lightroom document — the library and backup import, the
lr_pack import, an opened sidecar — gets the same start
(`pipeline::stamp_import_start`); a camera profile or Look the document names
stays on the recipe as colour data. A develop saved before v1.17.0 renders its
stamped curve as it was saved
(`render::tests::an_old_recipe_with_a_stamped_base_curve_renders_as_it_did`).

**A file that says it carries lens geometry is refused** (v1.17.0,
`render::BakedGeometry`, `render::SourceFrame::of`). The key
`autoshade:baked-geometry` — a PNG `iTXt` chunk, TIFF tag 65117 or a JPEG
comment segment — names a lens profile, which of distortion, CA and
vignetting are in the pixels, the manual Distortion amount and an FNV-1a
digest of the composed knots. No develop bakes lens geometry into a master,
so a master carrying the key is refused at the export, the canvases and the
master read (`SourceFrame::check`) with a line asking for the master to be
baked again from the RAW; a file with no key is in the sensor frame.

**A mask raster carries the frame it is drawn in, the same way** (v1.17.0,
`render::MaskRaster`). The reverse fit draws its zone rasters (the Select Sky
anchor, the semantic regions, the tiles, the field masks) on its source, which
is in the lens-corrected frame when the fit moved it there to meet a target
exported that way; such a raster carries the same key in its PNG
(`autoshade:baked-geometry`), naming the geometry that moves a MASK — the
composed profile distortion and the manual amount, digested; CA and
vignetting move no mask and are not in it (`BakedGeometry::frame_of`). One
write (`render::save_mask_raster`; `store::OwnedRaster::save_mask` /
`stamp`, which every fit raster and every sibling claimed beside it goes
through with the frame `render::fit_raster_frame` names) and one read
(`render::open_mask_raster`, which returns the frame). A raster with no marker
is in the sensor frame — every brush, segmentation, GUI bake and raster
written before v1.17.0 — and reads exactly as before. Sampling honours the
frame and resamples nothing: a corrected raster is read where a LINEAR's
handles are, through the engine's own map (`MaskUnwarp::engine_at`, the
`Bmp::corrected` arm of `mask_weight_in`), so on a corrected base and on a
sensor-frame one the tail resamples it covers what its sensor-frame twin
covers. A marked raster read under another lens geometry is refused, both
geometries named (`baked::check_mask_frame`): the export's strict loader
bails, the preview leaves the mask inert and says why. Surfaces that draw in
the sensor frame take the raster through the same entry: the GUI's raster
edits read it back into the sensor frame (`MaskRaster::into_sensor_gray`) and
write the result unmarked; a heal, clone or fill reads its painted mask
through `Master::rgba_mask_to_frame` / `gray_mask_to_frame`, which take a
marked raster as it is when it is the master's frame and refuse it when it is
not; the coordinate-era shift and the photo turn carry the marker to the
rewritten file. The sidecar does not change with the frame: the `crs:` mask
XML never reads the raster, and the Select Sky reference point keeps the
sensor-frame convention (`RasterFrame::sensor_point`), so one mask exports
one sidecar whatever frame its raster is in; the payload carries the raster
bytes, marker and all.

A GENERATED master (reimagine, the whole-image adjust) is made from an
unmarked picture: its card strips the start it carries
(`strip_baked_start`). A baked file — a master, an embedded preview, a
finished image — already carries its start, so `strip_baked_start` clears the
curve, profile, Look and lens profile before it renders. A profile-naming
develop shows the same picture on every surface: the canvas, a master and the
fit source against the export, within ΔE76 0.5
(`render::tests::every_surface_shows_a_profile_naming_develop_as_the_export_renders_it`).

The invariant that keeps F7 from changing any existing picture is that a
recipe with no camera profile builds no stage at all, and a named profile
with no tables and no `ForwardMatrix` builds none either.

**Lightroom's remaining colour panels render since v1.5.0** — the Calibration
panel, the Black & White treatment with its eight-band mixer, and Point Color.
All three carry their own `crs:` properties, which is why they are `Rendered`
and not carried; the first two are nullable advisor rows since 2026-10-21 and
Point Color stays engine-only (a swatch is picked off the photo, not stated):

- **Calibration** (`render::Calibration`, the develop's first stage). Lightroom
  writes `crs:ShadowTint`, `crs:RedHue` … `crs:BlueSaturation` — UNPREFIXED and
  signed — on 162 of the operator's 175 sidecars (census 2026-09-17), and uses
  them (`BlueSaturation="+83"`). R25 had listed seven `CameraCalibration*` keys
  in the pass-through map instead; no Lightroom file in the library carries
  such a key, so that row never held one and the map lost seven of its sixteen
  there — and the remaining nine lost the eight `crs:Perspective*` keys to F6's
  own sliders, leaving seven.
  The operator is one linear-light pass built from the primaries: each hue
  slider rotates the chroma of pixels near its primary (`CAL_HUE_REACH_RAD`,
  30° at ±100), each saturation slider scales the same neighbourhood's chroma
  (`CAL_SAT_REACH`), and the shadow tint moves the dark end along
  green–magenta under a luminance knee (`CAL_SHADOW_TINT_REACH`). A neutral
  grey stays grey under every primary slider — a grey has no hue to rotate, and
  that is the property the test pins.
- **Black & White** (`crs:ConvertToGrayscale` + `crs:GrayMixerRed` …
  `crs:GrayMixerMagenta`). The frame develops to grey through the eight-band
  mixer, each band lightening or darkening the greys that came from its colour
  by up to `GRAY_MIX_STOPS` (1.5 EV at ±100) with the HSL mixer's own band
  membership. It runs IN PLACE OF the colour mixer,
  and before the per-channel curves; saturation and vibrance are skipped under
  it, while colour grading still tints the grey — which is how a split-toned
  black and white is made. The top-level switch is the photograph's; the one a
  monochrome creative profile carries inside `crs:Look` belongs to the Look and
  is read as the Look's (F7's subject, not this one's).
- **Point Color** (`crs:PointColors`, an `rdf:Seq` of nineteen-number records).
  Each swatch stores the colour it was sampled from, three shifts, and three
  windows — hue relative to the sampled hue, saturation and luminance absolute,
  each a four-number trapezoid. Membership is the PRODUCT of the three, so a
  swatch moves only what matches it in all three; the engine reads the STORED
  windows, and the Range slider rebuilds them (`PointColor::set_range`), which
  is why the GUI's Range goes through that call instead of storing a number the
  render never reads. The GUI's eyedropper samples the develop as it stands
  where the point colours run (`render::point_color_sampling_recipe`), so a
  swatch is keyed to the pixel the engine will test rather than to the finished
  look, and a near-grey spot makes no swatch at all. 113 of the operator's 175
  sidecars carry the block as Lightroom's no-swatch placeholder (nineteen
  `-1`s): the merge keeps a placeholder, keeps — and NAMES — a block it cannot
  parse, and replaces the block only when this recipe holds swatches or is new
  enough to have seen the key (`schema_era` 2).

Every constant above is AutoShade's own first-principles choice.

Each mask runs its own sub-chain, in this order: **dehaze** → the fused
**WB + tone + curves + saturation (+ local hue)** blend → **clarity** →
**texture** → **sharpness** (signed ±100, R23-1b; since v1.5.0 the global
capture-sharpening operator on the recipe's Radius/Detail/Masking) → **noise
reduction** (the global luminance operator on its Detail/Contrast). The mask's own **point curves** (R25) live inside that fused pass
and cost no extra one: `main_curve` is handed to the same `build_tone_lut` that
already composes the mask's synthesized tone recipe, and the three RGB curves
are compiled once per mask and applied right after it — the global chain's
1 → 1b → 3 order mirrored locally. Splitting them out into a pass of their own
would have changed the output of every existing partial-weight mask, the same
reason R22 gave for not splitting the blend.
Clarity/dehaze/texture became engine-rendered in R22 (feedback
#15a/#10B — until then they were carried, exported to XMP and drawn only by
Lightroom, so a mask that moved only those three did nothing in-app; recipes
saved before R22 re-render with the local effect, which the user signed off on).
Local dehaze shares the global haze model, with the airlight estimated once per
frame so mask order cannot change it; clarity is a mask-weighted unsharp at a
large midtone-masked radius, and texture is `texture_pass` at a small one —
the same function the global stage calls, negative branch included. Two deliberate residues vs the global order are documented at
`render::apply_masks`: local Temp/Tint lands after local dehaze, and local
saturation before local clarity/texture — splitting the fused WB/tone/saturation
blend to fix either would change the output of every existing partial-weight
mask.

**A raster mask's band on a content edge (v1.18.0, J149;
`render/mask_owed.rs`, `render/mask_band.rs`).** A mask pass blends a pixel
toward its adjusted self by the mask's coverage, and across a raster's step
the coverage is the AREA of the pixel the raster covers. Along a silhouette
that step is wider than the content's own edge, so pure pixels of either side
wear a fractional weight: a sky pixel under 30 % of a land layer takes 30 % of
the land's lift and lands brighter than both sides — a white rim, which the
owner saw on the night pair (2026-11-12), where the fit lifts the land 2.5 EV.
On that pair, both starts rendered at 4096 px and read with no threshold on
the raster (the render's luma across every crossing of the raster's half
weight, averaged in groups of 32 crossings; the profile's peak within 7 px
against the two sides 9 to 14 px out), a rim of more than six codes stood on
72.3 % and 70.6 % of the silhouette under the area weight, stands on 13.4 %
and 28.5 % under the law below, and on 11.9 % and 13.6 % of the same frames
with no mask at all (stars, and lamps on the horizon). The weakness is as old
as the mask pass: v1.17.1's program draws this recipe with the rim on 70.3 %
of the master start's silhouette. Its own fit lifted the land 0.9 EV there,
and its own render reads 13.4 %.

The two per-pixel passes (dehaze, and the fused tone and colour pass with its
Color tint) now weigh such a pixel by the law the reverse fit's boundary ruler
already held the render to (R21 (2), `ContentShare`): each content's light
through its own treatment. For each RASTER layer of the mask — a bitmap, a
recomputed AI alpha, a brush's stamped dabs; read before the layers are
composed, because a zone the fit split in bands is its raster intersected
with a ramp — the frame is read in blocks of the raster's own pixels. A
raster has sides, where it is flat, and a band, where it steps between them.
A band block walks the raster's 3 x 3 mean up and down its steepest slope to
the two plateaus it lies between; each is a side, with its own coverage —
whatever that is: the fit's sky raster stands below 0.95 on the sky's side
along 83.2 % and 89.0 % of this silhouette — and its own level in linear
light. A band pixel's light places it between the two levels, a pixel within
two of a side's own spreads of that side's level being that side, and it is
owed each side's coverage for the share of it that is that side's content
(`render::BandShares`). The frame says where the edge is; the raster only
says it is near. The pixel is then rendered as each of its two contents is,
and the two renderings are mixed in linear light, each channel in the share
of the pixel's light that is that content's. Where a third level stands
beside the block, the pixel is read along the chain of the three. Where the
frame's noise leaves a mixture no room between the two levels (twice the two
sides' grain against half the step), a pixel's own light cannot say what it
is and the median of its window does, up to three pixels each way; a side's
grain is bounded by the other's under the photon law, so a lamp's glare
beside a clean sky is not taken for noise. The answer is trusted on a product
of ramps — the block's own steepness, both sides in sight, the band crossed
within the walk's reach (a wider feather is its author's), the two levels a
code apart and clear of their own spread or far apart in light — and every
other pixel keeps its coverage to the bit: off the band, inside a drawn
feather, over content of one level. So does every pixel in the spatial passes
(clarity, texture, sharpness, noise), which weigh a neighbourhood's detail.

The colour field's sky / land partition reads its zone raster by the same
law, on the frame as the masks find it, in the develop and in the fit that
solves the field: read by the raster's coverage, the land's correction ramped
into the sky's last rows above every silhouette.

The owed weights are a sparse list of 32-byte entries, capped at an eighth of
the frame (never under 2^20 entries, so a thumbnail's band is read whole) and
dropped before the spatial passes allocate; the blocks are read in strips of
a fixed 64 MiB. The field's band, 8 bytes an entry, is read before the mask
pass and taken after it, and is the one byte a pixel the baked develop's peak
grew by (`decode::PIPELINE_BYTES_PER_PIXEL`, 24 to 25). Modelled in numpy
before it was written. The fit renders every candidate through this pass, so
the law is its forward model as well; the ruler is unchanged. Lightroom
renders an exported mask by its own law.

**What the mask pass keeps from one develop to the next** (2026-11-19;
`render/mask_memo.rs`). The editor develops the frame again on every move of
a slider, and a move changes one thing. Two things are kept, each under every
input it is computed from, compared exactly — a kept value is the value a
fresh computation gives, or it is not served — so a develop is the same
bytes with them as without, and the rendered result of every caller is
unchanged.

The lens map a frame's masks are read through (`MaskUnwarp`: a 256-step scan
and 40 bisection steps at each of 4096 nodes, about 11 ms whatever the
frame's size). One develop of a lens-corrected source asked for it once for
its own position passes, once for the mask pass, once for every mask and
four times for the colour field's partition — 17 builds on a card of eleven
masks — and now it is built once for a profile, an amount, a frame size and
a builder (`mask_memo::unwarp_of`, the last eight kept).

And the frame as the first mask that differs from the last develop's finds
it (`MaskChain`). A later develop of the same frame whose earlier masks are
the same takes that frame and starts at that mask; the colour field's band,
read on the frame the masks find before any of them runs, is handed out with
it. It is served only when the frame the masks found is the last develop's
bit for bit (compared with a kept copy), the frame's size is the same, the
recipe less its masks, the lens frame and the film scale are the same by
their exact `Debug` text (a value holding a NaN has no text and is never
served), and every earlier mask is the same by that text and by each of its
rasters being the same decoded object — the object's allocation, held
weakly, so a file repainted under its path, which the loader decodes anew,
is another. A range mask needs no entry of its own: its weight is read from
the pixels the mask finds, and those are the kept frame's. A slider of the
whole photo, or of the first mask, leaves nothing before it unchanged, and
the pass runs whole. Of a two-layer develop the memory is the base pass's: its
key is the base layer alone, so a manual slider leaves every kept frame of the
base good, and the manual pass runs its own masks with no memory
(`MaskChain::off`), since the byte limit below is sized for one chain.

A frame is copied from its second sight on (a 64-bit hint of 4096 of its
pixels says it was seen before, and never says two frames are one), so a
develop that does not come again copies no pixel — a canvas-sized preview
rendered once among them. The kept frames hold 416 MiB together at most:
what one canvas and one draft of it need at their largest (a square photo,
4096 px and 1024 px a side), each in its two copies at 12 bytes a pixel —
384 MiB and 24 MiB — and 8 MiB for their keys; a 3:2 photo's canvas and
draft take 272 MiB of it. The least recently developed is dropped first. A
frame with a side over 4096 px is no canvas but an export of a larger
photo, and is turned away before any text is made of it. The editor gives
the kept frames back when the photo, the card or the resolution on its
canvas changes (`render::forget_kept_frames`), and not when later frames
have pushed them out. The memory is one lock, held for
a lookup or a put and never for a build or a develop; a develop takes its
frame's entry out and puts its own back, and one that finds it taken runs as
a first sight.

A raster is the same to the chain while the loader hands out the same
decoded object, and the loader's cache (`mask_raster::load_mask_bitmap`) is
emptied whole when a file is added to seventeen already held or its byte
budget is passed. The develop after such a reset decodes its rasters anew
and is a first sight for the chain from its first raster-backed mask on —
correct, only slower. A card whose masks read eighteen or more raster
files empties the cache within every develop: it decodes its rasters anew
on every develop, as it did before the chain existed, and the chain serves
it nothing past the masks before its first raster. Under test the loader's
cache is one per test thread, as the chain's own memory is, so a test that
develops twice does not depend on the rasters its neighbours load.

**What the band read keeps** (v1.18.5; `render/mask_band_memo.rs`). Before
it reads a pixel, the read of a raster layer's band (`mask_band::layer_band`)
works out three planes for each strip of block rows: each block's mean
coverage, that plane's 3 x 3 mean, and the mean's largest step to a
neighbour. They read the layer's coverage and the strip's place and nothing
of the picture, so every develop of a frame worked them out again to the
same values. They are now kept, a strip at a time, under every input they
are computed from, compared exactly: the layer's geometry by its exact
`Debug` text; its raster as the kept frames know one — the decoded object's
allocation, held weakly (a brush's raster is stamped from the geometry and
the frame's size, both in the key); the lens map by every number of its
tables; and the frame's size, the block edge and the strip's first block
row, which with constants fix the strip's layout. A layer with an input the
key does not know — a raster that is neither the snapshot's nor a brush's, a
geometry holding a NaN — is read as it was before anything was kept. So a
kept plane is the plane a fresh computation gives or it is not served, and a
develop is the same bytes with the planes as without.

A strip's planes are kept from the second time they are computed, the rule
the kept frames follow, so a develop that does not come again keeps none;
the third develop of a card is the first one served. They hold 256 MiB
together at most, their keys counted in — a 3:2 photo's canvas and its
draft, ten raster layers each with rasters at half the canvas's size, take
233 MB of it — the least recently read dropped first, and the planes of a
raster object that is gone dropped at the next put. They are kept only for a
frame whose longer side is 4096 px at most (a
larger frame is an export, developed once), and the editor gives them back
with the kept frames (`render::forget_kept_frames`). The memory is one lock,
held for a lookup or a put and never while a plane is computed; under test
it is one per test thread. The rest of the read — the walks to each plateau
and the statistics of the pixels there — is computed as before, on the same
planes.

**The colour field is read on all cores** (v1.18.5). The read
(`render::apply_colour_field`) builds its guide and then, for each pixel,
reads that pixel's place, its guide value, its partition value and the
grid's eight corners, and writes that pixel alone. Both were one loop on one
thread; the guide's three planes and the pixels' rows are now read side by
side, every value by the same expressions in the same order, so the result
is the serial read's bit for bit
(`the_field_guide_read_side_by_side_is_the_serial_guide_bit_for_bit`,
`the_colour_field_read_side_by_side_is_the_serial_read_bit_for_bit`).

**The mask Color tint** (v1.17.0; `toning_amount` / `toning_hue`, Lightroom's
mask 「颜色」 swatch, `crs:LocalToningSaturation` / `LocalToningHue`) is the last
step of that fused pass and sits outside its blend (`render::tint_px`): once
WB and gains → tone → curves → saturation → hue have been blended by the mask
weight, the pixel's Oklab (a, b) moves by `push(h) · amount · weight · w(L′)`,
Oklab L untouched, `w` a Gaussian (centre 0.469, σ 0.283) in the
gamma-encoded Rec.709 luma of the pixel it receives. `push(h)`
(`render::tint_push`) is the measured wheel: at hues 0, 60, 120, 180, 210,
240 and 300 of the sidecar's 0–360 wheel it is the push measured there — Oklab 12.0°, 100.0°,
155.3°, 190.5°, 217.7°, 276.6°, 336.1°, at 0.128, 0.093, 0.158, 0.142, 0.100,
0.086 and 0.153 per unit amount — and between them the step from linear
ProPhoto mid grey toward the saturated ProPhoto colour of the hue, turned and
scaled by the neighbouring nodes' corrections interpolated in hue. The model
was fitted on purpose-made frames (flat, and one whole-frame mask carrying
only the swatch at two amounts): the shift points the same way on neutral,
mid-chroma and warm pixels (additive, not a blend toward a colour), the two
amounts' shifts stand 2 : 1 in every bin, and it peaks in the midtones.
Neither the direction nor the strength is uniform in Oklab; the ProPhoto step
points close to every measured push and its length tracks the measured
strength, which is why it is the base between the nodes. The map it replaced
was one strength at Oklab hue = hue + 8.1°. Hues between the nodes are not
measured.
Outside the blend because its strength is linear in the mask weight, as the
2 : 1 says; last because the swatch names an absolute hue that the
Hue slider and the gains must not turn. Amount 0 skips it and renders to the
bit; the hue alone is inert.

Export adds the colour-space encode (sRGB / Adobe RGB / Display P3 / ProPhoto,
with a wide-gamut develop path), an optional long-edge resize (Lanczos3, never
upscales) and resolution-aware sharpening, then writes JPEG, TIFF or **PNG** —
PNG is a first-class 16-bit master here, since every heal / clone / denoise /
reimagine master is one.

### 4.5 XMP sidecar (M2) — primary deliverable

The recipe written as an ACR/Lightroom `.xmp` sidecar (`crs:` keys like
`Exposure2012`, `Contrast2012`, `Temperature`, `ToneCurvePV2012`), so the AI's
edit appears as fully-adjustable sliders in Lightroom — the "AI does 90%, I
nudge the last 10%" workflow.

An .xmp is an EXTERNAL source: AutoShade reads one only when the user asks
(an import) and writes one only when the user asks (an export). Nothing is
ever written next to the photo by a save — the source library is read-only —
and a save writes no .xmp anywhere. The develop lives in the per-user develop
store (`<AUTOSHADE_DATA_DIR | %LOCALAPPDATA%/autoshade |
$HOME/Library/Application Support/AutoShade | $XDG_DATA_HOME/autoshade |
$HOME/.local/share/autoshade>/develops/<stem>-<hash of the absolute
path>/` — see `store::store_root_with_trust` (a test executable, any
program cargo starts from a `deps` folder, takes `<target>/<profile>/test-store`
in place of the per-user root when the variable is unset, so no test run
reaches the user's store), and the trust bullet in
§3 for why the shared-temp last resort is labelled rather than
trusted; and `store::adopt_pre_rename_root` for the one-time adoption of a
pre-rename `autoshop` store — a single same-volume `rename`, never a copy,
because a copy that dies half-way through gigabytes of mask rasters leaves two
divergent stores with no way to tell which is real. Both names present means
the current one is used and the old one is left untouched: merging two stores
decides which of two develops of the same photo the user meant to keep. A
failed rename keeps the OLD folder in use, so the edits stay reachable):
`recipe.json` (the authoritative develop
state), version snapshots (a deleted snapshot registers its number + content
fingerprints in the develop's permanent `.deleted-versions.json`: the number
is never re-issued and the backup gate stops auto-preserving the discarded
content — a discard record, not a recovery copy), version NAMES + provenance
(v0.30.0: `.version-meta.json`, an ADVISORY sidecar recording per number the
user's own name plus which variant the snapshot came from and whether it was
taken explicitly or by the backup gate; it follows the same non-generational
discipline as `.deleted-versions.json` — no `.bak`, no commit membership, not
swept by a develop clear, carried by adoption — and a name dies with its
number, which is never re-issued), mask rasters, `pixels.json`
(the baked pixel-master
link) and, since v0.22.0, `variants.json` — the GUI's variant strip
(background variants' kind/recipe/raster origin + the active card's
four-valued kind, each card since v0.30.0 also carrying an opaque stable
`id` and an optional `name`, both additive at `v=1` in BOTH directions: the
record is not `deny_unknown_fields`, so an older build reads a newer strip
without refusing it, and a `#[serde(flatten)]` capture-all on `VariantsRecord`
/ `VariantEntry` carries members it does not know back out again — which is
what makes the read-modify-write arm of `store::variants_member`
(`ActiveWrite::Kind`, used by the CLI `match` and the reverse-fit worker) safe
to run against a strip a newer build wrote. Read tolerance alone would have
had that arm publish a truncated record over the newer file. A writer that
OWNS the whole strip (`ActiveWrite::Strip`, the GUI) authors the record from
its live cards and replaces it wholesale, by contract; an empty capture-all
serialises to nothing, so files that use no future member are byte-identical
to what earlier builds wrote), which is what lets a 「反推 Reverse-fit」 or 「AI 生成」
card survive a reopen and lets the quit dialog's Save-all genuinely save
background variants instead of livelocking.

The store's source is `src/store.rs` and the files under `src/store/`. Through
v1.6.5 the root was one file of 10,248 lines; it is now the module doc, the
imports, the `mod` declarations, a re-export of every moved item in the
visibility it had (no `store::` path changed) and the one inline test module
that pins raster ownership, and the code sits where its stage sits: `lock.rs`
(the develop and settings locks: the lock mode, the guard, the per-path lock,
the OS lock primitives), `root.rs` (the store root: trust, the store directory
names, the pre-rename adoption, the per-user data directory, the FNV hash),
`key.rs` (the photo key: the stem and the hash, case folding read off the
volume, path identity, alias notes, key resolution, orphan adoption), `paths.rs`
(develop paths and sidecars: the develop directory, the recipe and sidecar
targets, export beside the photo, raster claims and ownership, the pixel-source
record), `variants.rs` (the variants record and its entries, reading and writing
it, the commit member and the active write), `commit.rs` (the develop commit:
the manifest, the staged members, resolving a pending commit), `snapshot.rs`
(reading a develop: the render source, revisions, the snapshot, orphan recovery,
the pixel source), `sidecar.rs` (sidecars and legacy files: the capped readers,
the stamped sidecar read, the Lightroom sidecar ranking, the legacy out roots),
`clear.rs` (clearing a develop, listing versions, contained joins, mask-path
resolution), `backup.rs` (version backups: claiming a version, the frozen
rasters, deletion and its register), `versions.rs` (version metadata: entries
and origins, the edit states, naming, deletion and recovery), `durable.rs`
(durable writes: staging and syncing, the durable replace and rename, the OS
primitives, no-clobber publishing), `migrate.rs` (migrating legacy stores) and
`tests.rs` (the module's own tests). The split moved code and did not edit it:
beyond visibility and the lines of the tests that read the file as text, every
non-blank line of the old file lands once in the new ones.

The strip record's ACTIVE half (`active_kind` / `active_pos` / `active_id` /
`active_name`) describes the card whose develop `recipe.json` mirrors, so
v0.30.0 gives every writer of a develop ONE way to keep it truthful:
`store::variants_member(src, ActiveWrite)` produces the commit's `variants`
member and nothing else decides it. The GUI (Ctrl+S, the Analyze landing)
OWNS the strip and hands the whole record over — `Strip(Some(rec))`, or
`Strip(None)` when the strip went trivial, which clears the file; a writer
that only knows the KIND of develop it published says so (`Kind("fitted")` —
the CLI `match`, the GUI reverse-fit worker; never `"original"`, because a
photo has exactly one base negative and a second Original card could never be
deleted again); a writer that learned nothing about the card leaves the record
standing (`Unknown` — the web save, the batch paste). Before this, five
production writers published a new active develop with `variants: Keep` and a
CLI `match` over a photo whose record said `original` reopened as 「▣ 原片」
holding a reverse-fit; the batch paste was the fifth and did not go through
`commit_develop` at all (it now does, so its recipe write is a single
generation like every other). A "trivial" strip is one card, kind Original,
with no name and no minted identity (`model::strip_is_trivial`, shared by the
live strip and the navigation stash) — since the cards became renameable in
v0.30.0, a name or an id IS a reason for the record to exist, because nothing
else stores either.

One GUI `Ctrl+S` saves every variant card: the active card's develop and pixel
origin go to `recipe.json` / `pixels.json`, and every other card goes to the
same generation's `variants.json.others`. Unsaved-state checks resolve each
live card against that persisted union by stable ID first, with kind + strip
position only for an id-less legacy side. Changing `active_kind`, `active_pos`,
or `active_id` merely by viewing another card is navigation, not an edit; the
selection is persisted only by the next save, so reopening lands on the last
SAVED active card rather than the last viewed one. Card names remain saved
strip state and therefore remain unsaved work when changed.

On the strip itself the ACTIVE card carries the actions that act on the live
canvas: 「＋」 snapshots THIS card's develop only as a numbered version
(`v<n>.recipe.json` + frozen mask rasters + `.version-meta.json`; v0.30.0), the
card's name is editable in place (the rename buffer is keyed by the card's own id, so
an async push that renumbers the strip cannot land the text on another card),
and 「▣」 copies this card's develop onto the ▣ Original card. That last one
keeps two things apart on purpose: it overwrites the Original CARD's develop
PARAMETERS — its baked pixels and raster origin stay, and the source card
survives (Lightroom's 「Set Copy as Original」) — while Ctrl+S is what
afterwards makes that card's develop the photo's saved develop in
`recipe.json`. It is one Ctrl+Z, because it lands the canvas on the Original
first (which reseeds history with that card's own develop) and commits exactly
one step; a pixel-state card shows the button DISABLED with the reverse-fit
remedy, the same judgement Ctrl+S's XMP refusal and 「＋」 apply. The 「✕」
ARMS before it fires: deleting a card is irreversible in a way deleting a
version is not the mirror of — undo history is per-variant by contract and no
registry can bring a card back the way `.deleted-versions.json` keeps a
deleted number burned — so the first click asks and the second deletes.

Those three buttons are drawn by ONE owner (`variant_card_buttons`) and their
clicks are performed by one more (`dispatch_variant_action`, taking a single
`VariantAction` so the arms stay mutually exclusive by construction rather than
by an `else if` chain's shape). The strip is the one surface that draws the
cards (2026-11-18): the Versions section used to open with a second list of
them, which repeated the strip, and now lists versions only. 「✕」 is offered on
every card but the photo's BASE negative, which one owner picks
(`model::base_negative_index`: the Original-kind card with the fixed id
`original`, else the first one with no master, else the first one) — not on
"every card but the Original-kind ones", because a strip can hold a second
Original-kind card (below) and that one must stay deletable.

A card's kind is written once, when the card is made, and never re-derived:
the open landing restores the active card's kind verbatim from the session
stash or from `variants.json`'s `active_kind`, and derives it only when no
record exists (the pixel record's `generated` flag then names ✨, else ▣) or
when the record's word and the pixel record disagree about which side of the
taxonomy the card is on (the pixels win). A card whose master did not load
keeps its kind and its recorded master link, exactly as a background card does
when its own decode fails, so a save writes the same link back — except a ▣
card whose in-place master was deleted, which works from the photo file again
(the 2026-10-18 rule). Until 2026-11-18 the landing rebuilt the kind from two
booleans, every ◈ / ▦ card (and every card whose master did not load) came
back as 「▣ Original」, and the next save wrote that down: the door now repairs
such strips (`repair_lost_card_kinds`, beside `normalize_ai_cards` and on its
terms — in memory, said once, saved by Ctrl+S). A second Original-kind card
whose master's file name says `denoise` or `stack` gets that word back; one
with no master, no name and no develop of its own is an empty copy of the base
and is removed; anything else stays and can be deleted. The words a strip
record may hold have one home, the store's `CARD_KIND_WORDS`, which the GUI's
kinds are tested against in both directions: until 2026-11-18 the store kept
its own copy without `stacked`, so every saved strip holding a ▦ card read
back as unresolved. The master-name tags those two kinds are told by
(`DENOISE_MASTER_TAG`, `STACK_MASTER_TAG`) live beside them.

`store::list_edits(src)` is the read side: a photo's whole edit-state list in
one query — the strip's cards in strip order, then its version snapshots
ascending with their advisory metadata attached (restricted to numbers that
are actually listed, so a kill between a delete's sweep and its metadata drop
can never surface a phantom row). It is a synthesized VIEW, never a stored
one: the two halves live in different files under deliberately different
lifecycle rules (`variants.json` is a generation member a develop clear
sweeps; the `v<n>` family is kept). A live editor's in-memory strip outranks
the variant half, so the GUI consumes the version half and keeps rendering its
own cards; for every non-GUI surface this IS the list.

**An .xmp beside the photo is asked about, never adopted.** Opening a photo
restores exactly what this app saved. `store::external_xmp` reports an .xmp
beside the RAW (or, with nothing beside it and nothing saved, the packet baked
into the RAW) that holds adjustments, is NEWER than every file this app wrote
about the photo — the recipe, an older build's projection, the legacy pair,
the explicit-clear markers — and has not been answered; the surface then asks
whether to read it. It is side-effect free (no lock, the silent reader that
never places a payload's rasters), so looking cannot create or change a develop
dir. The answer — read, declined, or a file this app's own export wrote
(`store::deliver_xmp_beside`) — is recorded by content tag
(`store::xmp_tag`) in `external-xmp.answered`, so each version of the file is
asked about once. That stamp is not a develop: `has_develop` (the badge, the web
list, the CLI batch filter) ignores it, and a clear keeps it. An older build's
export, copied beside the RAW with no stamp, is recognised by its bytes. The
import (`pipeline::import_xmp`) is the disclosing read plus the steps an
adopting open used to take — the import's start, the sidecar-aware lens
profile, the as-shot anchor; the export (`pipeline::export_xmp_beside`, or the
CLI's `export-xmp -o` through `pipeline::write_xmp_at`) builds the file at the
moment it is asked for, merged over the file it replaces
(`pipeline::xmp_export_bytes`), and is refused for a develop on AI-generated
pixels or a non-RAW (`pipeline::xmp_export_refusal`).

**Every recipe commit retires the projection, and a present `recipe.json`
ends the read.** `<stem>.xmp` in the store is the Lightroom projection earlier
builds wrote beside `recipe.json` on every save. It is DERIVED from the recipe
and can only ever be stale, never newer, so no save writes one any more and
the commit that writes a recipe retires it in the same single-generation
commit (`store::commit_develop`: a `DevelopCommit` has no .xmp member, and a
generation that writes the recipe unlinks the file — recorded as the
manifest's `xmp` word and replayed by `resolve_pending_commit_unlocked`; an
older manifest without the word replays as `Keep`, and an older build's
crashed stage that still carries a staged `projection.xmp` lands beside its
recipe, is never read, and goes with the next commit). Every saver goes
through that commit: the CLI `analyze` / `auto` / `match`, the batch
(`pipeline::write_recipe`), the web save and the web Analyze
(`pipeline::commit_analyzed_develop`), and the desktop app's Ctrl+S, Save all,
Analyze landing, reverse-fit landing and paste. The
rule that a stale projection never answers comes from a measured case
(2026-09-13): a 「◭ Reverse-fit」 card was deleted, its +90-saturation
projection stayed, and the pristine 「✨ AI generated」 card that remained
reopened cooked in the deleted card's grade with no user action. The four
readers — the GUI open path
(`persist::read_saved_develop_locked`), the web `api_recipe`, the GUI batch
resolver and `store::read_develop_snapshot` — consult the projection only
when the develop has NO `recipe.json`: a neutral recipe is a saved fact (the
pristine ✨ card), not an absence, and the projection is a fallback for the
pre-v0.13 stores that had nothing else. The backup gate no longer preserves a
projection on a neutral recipe's behalf for the same reason. A saved file it
cannot parse, or that is no text at all, it keeps byte for byte, once; the
window asks it when the open could not read the develop (a photo left with
unsaved work remembers that) and the web save when
`store::saved_develop_is_unread` says so, before a save that replaces the
develop and before one that clears it. Over an unresolved `variants.json` a
save in the window and a clear on either surface are refused first
(`store::refuse_unresolved_strip`), so they leave no version behind.
`store::recorded_pixel_source` — the record-level half of
`read_pixel_source`, which does not ask whether the master still exists —
answers the question the writers that hold no live card ask (the web save
without a session master, the batch paste): what the photo's saved develop
sits on, read from `pixels.json` alone.

**A generated card is immutable (2026-09-13, user decision: 「AI 生图怎么能
在上面继续编辑呢？肯定是新开变体啊」).** The same report showed the second
half of the problem: an edit made while the 「✨ AI generated」 card was
active landed on that card, so the generated image and the user's develop
over it were one thing — a slider changed "the AI image", the projection
question above had no clean answer, and the pristine rendition was gone the
moment it was touched. The taxonomy grew its fourth kind,
`VariantKind::Edited` (「✎ Edited AI image」, store word `"edited"`), and one
rule: a ✨ card's recipe is neutral by invariant, and every develop over a
generated raster is an ✎ card of its own. `AutoShadeApp::fork_edited_card`
is the rule's action — the live recipe moves to a new ✎ card inserted right
after the ✨ card (same base `Arc`, same origin, a minted id, no name), the
✨ card goes back to `EditRecipe::default()` keeping its identity and name,
`active` follows, and the canvas, its undo history, view and tools are
untouched (deliberately not `load_active`, which restarts all of that). It
runs every frame between the side panels and the develop dispatch, so a
slider, a shortcut or a landing that wrote the recipe forks before the frame
is developed or committed to history; and at every persist boundary before
the strip is read (Ctrl+S, ＋, the quit-time Save-all, the navigation stash,
the Analyze landing's install, a version load, the paste's live arm), so no
record ever names the ✨ card as an edit's holder. The in-place retouch
landing asks `fork_from_generated` directly — a heal is an edit of the
PIXELS, however neutral the recipe — so the retouched raster bakes into the
✎ card and the ✨ card keeps its own. A generative fill is not an in-place
retouch (2026-09-15): the model is shown the active card's developed picture —
since v1.19.4 the base layer's alone and before the lens blur
(`AutoShadeApp::base_picture_recipe`), because the patch is laid under both,
which would otherwise reach it twice.
Since 2026-10-01 its answer lands as a LAYER on that card
(`RetouchKind::Layer`): `FillJob::layer` makes `generative::edit_onto` paste
the generated pixels onto a transparent frame instead of the base, so the
published RGBA file is the patch with the feathered painted area as its
alpha; the landing pushes a `render::PixelLayer` (absolute path, switch,
opacity) onto `recipe.pixel_layers` as one undo step (forking a pristine ✨
card to ✎ first, and since v1.19.4 pushing a one-layer develop down under an
empty manual layer), and `render/layers.rs` composites the drawing fill layers
after the SDR rendition (`develop_from_masks`), at
stored (pre-geometry) coordinates; of the develop stages only the manual pass
and the lens blur follow, so the photographer's later sliders reach the patch. The layer files load through the mask
raster snapshot under the same aggregate budget — strict (an export bails on an unreadable one), best-effort in the preview — each
held as the 256 px tiles with anything in them (`layers::LayerRaster`) and charged for those alone. The catalogue row is
`EngineCarrier` / `RenderedNotExported`, so the advisor never states it and
the export-beside loss line names it; `paste_payload` drops it from a foreign
paste and `can_rotate` is off while any card holds one. Until then the fill landed as a
new ✨ card, `RetouchKind::NewGenerated`. Since 2026-10-12 every composited
answer is LEVELLED first: the model redraws the whole frame shifted from the
one it was sent (+42 / +40 / +24 levels in R/G/B at a user's fill edge, the
seam reported that day), so `level_field` takes the mean of sent − answer per
cell over the texels the region keeps, fills the regenerated cells by
`pull_push`, and `LevelField::apply` adds it to the model's pixels before
`composite_in_place`. With no painted area the GUI's fill verb becomes
**✨ AI edit**: `generative::auto_fill_onto` (`Keep::Found`) sends no mask, and
`found_region` reads the changed area off the answer — the drift is one shift
per channel (the median over the half of the cells that moved least) plus a
smooth field learnt only from the cells it leaves unchanged, since a freer
model (per-level tone curves) absorbed a real "make the sky bluer" as drift;
seeds pass median + 8·MAD of the drift cells (floor 14 levels) AND 0.4 of the
frame's strongest change, growth passes median + 4·MAD (floor 7), specks of
≤ 2 cells drop, holes fill, one cell of growth — and that area is levelled and
published as the same layer (on the real answers: the removed tree 2.6 % of
the frame, the bluer sky 51 %). **Adjust generated image**
(2026-09-20) keeps that new-card landing for an active Generated or Edited
card. Its own prompt and quality
live in `ai_adjust`, directly after `ai_generate`; `can_adjust` requires
`!busy && active_on_ai_pixels() && (has_painted_mask() || !adjust_prompt.trim().is_empty())`.
The prompt stays transient like Reimagine's; `Prefs::adjust_quality` persists
with a default of high for older files. Each brush tool keeps its own painted
area (`BrushOwner`, 2026-09-27): the canvas holds the selected owner's, the
others wait in `paint_store`, `select_brush_owner` swaps them with their
presence memos, and each fold's `brush_row` arms and clears its own. A Local
Masks brush session stashes the owner's area and `end_mask_brush` restores it.
`can_adjust` reads `area_painted(BrushOwner::Adjust)` — the export's alpha > 10
predicate, memoised per area; a landing clears only the area its note consumed.
`has_painted_mask` memoizes that answer beside the buffer, independently of the
texture-upload flag: at most one scan after an unknown change, O(1) on unchanged
frames. All buffer replacements and writes notify `paint_mask_changed`, the
single owner of presence invalidation and `mask_dirty = true`. Fresh/cleared
canvases supply false; actual red brush stamps supply true without a scan;
erase, imported removals and seeded rasters leave the answer unknown. Both
stroke kernels report whether they wrote pixels, so an off-canvas stamp cannot
claim paint. A recursive source census pins every replacement/mutable borrow
and the sole dirty setter; pointer-event tests count scans on a 1024×768 canvas
through repeated frames, taps/drags, erasure, card switches and rebinding.

`start_adjust` snapshots the live recipe and `active_source_path()` at the
click. `developed_card_pixels`, extracted from `start_fill`, develops that
raster at its film edge with `MaskFrame::AsRendered`; both verbs call
the same helper, an adjust with the whole live recipe and a fill with its base
layer. A painted mask takes `generative::retouch_onto` with `FillJob`
(blank = `fill_prompt`'s removal instruction); no mask takes the new
`generative::adjust_onto` with `AdjustJob { prompt, quality, out }`, which refuses blank words before decoding or calling the model
and sends the rest under `instruction_prompt`'s keep-the-rest clause, the maskless fill's (v1.19.6). Both preflight output first.
Their private `edit_onto` core shares the sized input pairs, optional mask,
size ladder through `call_images_edit`, decode, cancellation and durable write.
Local base production and output run under `full_res_slot`; the model call does
not. A whole-image answer keeps the entire returned frame, resizes with
Lanczos3 to the base dimensions, and writes the same RGBA8 master as fill.
`AdjustReport::divergence` measures the successful request's **sent** input with
`generation_divergence`; it does not buy a retry. Reimagine still reads the
negative, and the CLI/browser retain their region retouch entry.

| Adjust result | Worker fact | Landing |
|---|---|---|
| Painted area | `RetouchNote::Adjusted { out, region: true, divergence: None }` | New ✨ card; the current-language note says painted area only |
| Whole image | `RetouchNote::Adjusted { out, region: false, divergence: Some(d) }` | New ✨ card; the current-language note reports whole image and D |

Both use `RetouchKind::NewGenerated`: neutral recipe, `origin = out`, switch to
the new card, preserve the source card, and permit another adjust or reverse-fit.
`pipeline::unique_out` atomically claims `.adjust.png`, `.adjust-2.png`, …,
using the same `tag`, `tag-2`, … law as every output family. No new variant
kind or store flag is needed.

A whole-frame reimagine (`RetouchNote::Reimagined`) lands the same way and,
since v1.17.0, then asks whether to reverse-fit it. `offer_fit_prompt` opens
a `FitPrompt` (the new card's id, its D, the「From:」pick, the「Don't ask
again」box) unless a job is running, `Prefs::ask_fit_after_generate` is off,
or the shell has no reverse-fit fold (`Shell::one_click_sidebar`); an adjust
does not ask. The pick starts on the ▣ card, not on `negative_index`, which
would choose a ◈ / ▦ master. `fit_prompt_layer` is the quit layer's shape — a
scrim and a centred `egui::Window`, with `modal_up` gating the shortcut tiers
and drops — and owns nothing of the fit: its source list is the fold's
(`fit_source_menu`), its fidelity line is the status line's
(`reimagine_fidelity`), and「Reverse-fit」sets `fit_from`, clears `fit_ref`
(which would otherwise win `fit_target`) and calls `start_fit`. A second
landing while it is up re-targets it rather than stacking a second one.

**The layer row (v1.19.4, [`src/bin/gui/layers.rs`](../src/bin/gui/layers.rs)).**
The window's reverse fit pushes its finished recipe down once, in the worker and
before the persist, so the saved develop and the card hold the same two layers
with the manual one in focus and empty; a fit that found no look stays one
layer, whatever calibration it carries (`EditRecipe::fills_a_base_layer`, which
the Workshop's line about the fit asks too). The row stands first under the title of the first panel that edits a
layer, Portraits' in that mode and Develop's elsewhere
(`AutoShadeApp::layer_row_first`, `layer_row`): on a two-layer card the switch, Manual layer /
Base layer, with a line saying what the sliders act on; on a one-layer card that
carries AI-made content (a ◭ card with something for a base layer to hold,
`fills_a_base_layer`: a layer control or a mask off its default; or any card with a
colour field or a fill layer) one verb, Edit on top of this look, which is
`push_down`; on any other card nothing. A switch or a conversion is one undo
step, refused while `busy` (a segmentation, a mask refine and a people search
each land in the focused mask list), and `reset_layer_ui` drops whatever names a
mask or a curve point by its place in the layer that left the panels. The
toolbar's Reset names and resets the layer in focus: the manual layer goes
neutral with every card fact kept, or the base layer takes the fresh-open look,
card facts included, with the manual layer kept — and with it the quarter turn,
the stamps its masks are stated in and the white its own Temp moves from.
Normal and the Workshop draw no row (`Shell::draws_layer_row`), so they work on
the manual layer (`keep_the_manual_layer_in_focus`, a spelling and no undo
step), and the library's `Session`, behind the command line and every `each`,
turns its card the same way before each step. While a job runs the card cannot
be turned, and with the base in focus Normal's fine-tune sliders are off
(`held_on_the_base`). An undo or redo there walks past a step that only switched
layers (`entries_to_a_change`), and the Workshop counts the same steps. The
Workshop's `reset` takes the whole card back to the opened photo; its `set`
names what the base layer still applies of the controls it moved
(`workshop::kept_by_the_base`). The colour
field's row is drawn with the base layer in focus only, and the white-balance
eyedropper of a manual layer reads the base's finished picture before the lens
blur (`base_picture_recipe`). A develop reopens in the form it was
saved in; one read from an `.xmp` is turned to its manual layer
(`open_on_the_manual_layer`).

The fifth kind, `VariantKind::Denoised` (「◈ Denoised
negative」, store word `"denoised"`, 2026-09-15), is what an AI denoise lands
as — source-based over its own denoised master (`origin`), the develop copied
from the card it was run from, `RetouchKind::NewDenoised`; the card it was
run from keeps its pixels and the ▣ card is never redefined. The axis
predicate is `VariantKind::is_source_based` (Original, Fitted, Denoised) /
`on_ai_pixels` (Generated, Edited): calibration is stripped from the canvas, the
`pixels.json` flag is written for BOTH AI-pixel kinds — the flag records
what the master is, which the ✎ card
shares with the ✨ card it forked from — while `fit_target` stays a policy
about the ✨ card's raster alone (an ✎ card's edits are sliders the user
already has, and the AI panel's empty-state line says which card to select).
Ctrl+S no longer refuses a card on AI pixels: it saves the develop (the disk
form re-stamped with the RAW's calibration from `pipeline::photo_calibration`,
the canvas stripped, exactly the Save-all's and the Analyze saver's rule),
the strip and the pixel link, and its status line says only that the develop
was saved. 「＋」 snapshots an ✎ card and refuses the pristine ✨
card (nothing to snapshot); 「▣ apply to Original」 refuses both, each with its
own reason. At the door, `normalize_ai_cards` splits every ✨ card found
carrying edits — the shape every build through v1.3.2 saved — into ✨ + ✎ as
UNSAVED work, said once by toast (the door does not write; an ✎ card without
a ✨ sibling is left alone, since the user may have deleted the pristine
card). The cross-surface half is `ActiveWrite::DevelopOnAiPixels { recipe,
master }` in `store::variants_member`: the writers without a live strip (the
web save, the batch paste) publish their develop over a generated master
through it, and the record's word follows the develop — neutral is the
pristine card (or an ✎ card back at neutral over its own master), anything
else takes the active slot as `"edited"` with the displaced ✨ card moved into
`others` (identity, name and raster intact) and a pristine card minted for a
master that had none. `known_variant_kind` accepts `"edited"`; the CLI
`match` still states `Kind("fitted")`.

**The negative has one definition (2026-09-13).** `origin.is_some()` is the
orthogonal attribute — a card hangs off a baked master — and the ▣ Original
card's master is the photo's NEGATIVE: `AutoShadeApp::negative_origin`
(since 2026-09-15 the ◈ Denoised card's master while one exists — the active
◈ card first, then the first on the strip — because an AI denoise lands as
that card and never redefines the ▣ card; else the ▣ card's `origin`, a heal
or clone in place) and `negative_path` (it, else `src_path`). Three
consumers used to spell the negative as the file on disk and read past an
in-place denoise / heal on the ▣ card: the reimagine input (now
`negative_path`), the reverse-fit's source frame (the master loaded through
`render::source_pixels` at `FIT_SOURCE_EDGE` — a neutral develop already,
with the photo's calibration composing on top exactly as the ▣ card renders
it) and the ◭ card the fit lands as (`origin` = the master, `base` shared
with the ▣ card's decoded pixels), with the fit worker's `pixels` member
written as that master (`inplace`) instead of `Clear`, so a reopen restores
the pixels the fit was solved on. The user's own store showed the defect
(▣ `origin = …denoise.png`, the active ◭ card `origin = None`, no
`pixels.json`). A ◭ card is therefore source-based AND may carry a master —
the strip reader already handled the pair (kind from the record, master from
the pixels arm) and nothing in the persisted formats changed.

**Import (R25).** Until v0.31.0 that read imported *no* Lightroom mask at all.
Two gates each dropped a whole correction on sight: the presence of `crs:Angle`
(LR writes it on every radial, `"0"` included) and a `crs:MaskBlendMode` on a
file we did not author (all 1081 mask components in the 177-sidecar reference
library carry one). Both were the same root as five more 「don't recognise it →
discard the correction, keep an integer count」 gates, while the EXPORT side had
had a named `MaskLoss{name, reason}` since R22 — the asymmetry WAS the defect.
The import side now mirrors it: `MaskImportReason` names eleven LOSSY-but-
imported cases (rotation / blend mode / inert local slider / unknown local key /
extra shapes / brush carried-not-rendered / AI mask recomputed / AI mask
unresolved / foreign range mask / unreadable local curve / curve-refine
saturation) — the geometry still arrives — and two
DROPS kept deliberately distinct from them, `Unrepresentable` (no parametric geometry to stand on) and
`OutOfModel` (values that read fine but land outside the model), so a sentence
saying 「imported with N features unmodelled」 cannot be told about a correction
that was not imported at all. The banner names what it could not model instead
of counting it. Measured on the reference library: 0 masks imported before, 31 of
its 42 corrections after, with `imported + refused == corrections` holding file
by file. (Re-measured through the `AUTOSHADE_MB_FIXTURES` probe as the round went
on: **33 of 42** once v0.31.2's multi-component base-geometry fix stopped a
Correction whose base shape sat behind a Subtract component from being read as
the subtracted shape, then **42 of 42 with 0 refused** at the v0.33.0 release
battery — the nine that were still refused were all `Mask/Image`, which R27
Batch-5's recomputation arm took. The per-photo refusal rate over the 147-pair
eval corpus fell the same way, 2.35 → 0.05 masks per photo.)

`crs:CorrectionActive="false"` — the mask eye — lands on `OutOfModel`, and
me6-2026-09 group E measured that it should. Three exports of the same two
corrections: `E-BOTH` with both active, `E-EYE-OFF` with the key written into
the sidecar by hand, and `E-CLICK` where the user hid the mask in Lightroom and
Lightroom wrote the key itself. Lightroom renders the last two IDENTICALLY —
`max|Δ| = 0` over the whole 6240 × 4160 frame — and both 73 DN away from
`E-BOTH`, so the key is the entire difference and hand-writing it is a faithful
edit. This engine drops the correction on import and names it, which is the
same picture, and the sidecar's own mask group survives a merge byte for byte,
so an eye set in Lightroom is still set after a round trip through this app.

**The sidecar orientation law (v1.2.4).** Lightroom keeps a photograph's current
orientation in the sidecar's `tiff:Orientation`, and THAT value — not the RAW's
own EXIF tag — is the frame it delivers. me6-2026-09 measured it: the pack's
capture carries IFD0 `Orientation = 8` (`Rotate270`), all 46 sidecars declare
`tiff:Orientation="1"`, and Lightroom exported **6240 × 4160 landscape** from
every one of them; `E-CLICK.xmp` — the one sidecar Lightroom 9.4 rewrote itself
— wrote that same `"1"` back beside corrected 6240 × 4160 dimensions, so the
value Lightroom honours is also the value Lightroom writes. This engine's
delivered frame is `compose_orientation(EXIF, quarter_turns)`, so the two agree
exactly when

```text
compose_orientation(the RAW's EXIF, quarter_turns) == the sidecar's tiff:Orientation
```

— one equation, solved for the turn on the way in
(`render::quarter_turns_between`) and run forwards on the way out
(`pipeline::photo_frame_aspect` feeding `xmp::frame_declaration`). Before it all
46 rendered **4160 × 6240 portrait** against Lightroom's landscape, and a
rotation made in Lightroom did not survive import at all. A MIRRORED
declaration (`tiff:Orientation` 2/4/5/7) over an un-mirrored capture has no
solution — the four quarter turns are the rotation subgroup, of index two in the
eight EXIF states — so that tag is refused BY NAME through the diagnostics
channel and the photograph's own EXIF decides, rather than being mapped to the
nearest rotation, which would mirror every mask in the file. Over the
174-sidecar reference library the law changes nothing at all: 169 sidecars pair
with a readable capture and all 169 declare exactly its EXIF state (145 × `1`,
23 × `8`, 1 × `6`), 2 declare no orientation, 3 have no capture beside them.
The population it moves is the one Lightroom itself rotated.

The same law fixed WHERE those coordinates land. 154 of those 174 sidecars
declare an orientation and NO `tiff:ImageWidth`/`tiff:ImageLength` at all, 17 of
them over a portrait capture and carrying mask geometry — and the declaration
alone is enough to place the geometry, because `render::orient_point` is
aspect-free and only a brush's radii need the rectangle. The reader used to
require both, so those 17 files' masks stayed in the sensor frame while the
render delivered the turned one, and the merge wrote DISPLAY-frame numbers back
under a declaration saying they were sensor-frame. Both halves now fall back to
the photograph's own rectangle when the document declares none, which is the
reading `xmp::merge_frame`'s no-`tiff:` arm already took. Since 2026-09-24 the
READER takes it too (`xmp::frame_fallback`: the photograph's rectangle under
the honoured turn): the recipe reader and the two photo-aware disclosure doors
(`crop_import_note_for_photo`, `import_losses_for_photo`) decode such a
document in the frame it was folded through, so a rotated radial comes back
rotated and a tilted crop placed instead of a rotation loss being disclosed
that never happened. Census of the library through both doors
(`xmp::tests::the_census_has_no_false_rotation_loss_beside_a_readable_raw`,
2026-09-24): 154 of 175 sidecars are orientation-only, 151 of them beside a
readable RAW; on those the document-only door reports 37 rotation losses and
8 unplaceable crops, the photo-aware door 0 and 0.

Every me6-2026-09 number in this document came from one producer and one
script: a test that rendered all 46 sidecars through the production import +
develop path, and a parity script that subtracted each group's no-mask
reference and divided by a tone coordinate recovered from the pack itself, so
the comparison was in coverage rather than in exposed pixels. The producer,
the script and the tests that pinned the verdicts from the pack were removed
on 2026-11-30 with the pack, which is no longer on the project's machine; the
numbers stand as measured, and the shipped LINEAR warp is still held to the
pack's half-coverage line by `render::lr_pack`'s one test, which needs no
fixture.

**R27 Batch-4 (L-08) took the brush half of the remaining refusal.** A
`Mask/Aggregate` and its `Mask/Paint` children are now a first-class geometry,
`MaskGeometry::Brush` — the group's `(MaskBlendMode, MaskValue, MaskInverted)`
and each stroke's `Radius`/`Flow`/`CenterWeight`/`MaskSyncID` plus its `crs:Dabs`
token stream, the stream carried VERBATIM as a string (verbatim until a TURN
touches it — R29 C1 rewrites the numbers so the mask renders in the right place;
see §「the `coord_era` migration」). It is parsed, kept in
`recipe.json`, and written back into the sidecar as the same `Mask/Aggregate`
element it arrived as. **And it is RENDERED, since R29 Batch-6b** — from a
measured model rather than from Adobe's code. The one input a rasterizer needs
that no sidecar contains is the alpha kernel (the falloff versus hardness and
the per-dab accumulation law — the file stores the STROKE, never the alpha), so
it was MEASURED on 29 purpose-made exports:
`k(ρ;h) = (1 − ρ^m(h))^n(h)` with `ln m`/`ln n` cubic in the hardness, a
one-parameter flow odds law `D(f) = κf/(1−f+κf)` at κ = 0.1284,
SCREEN accumulation, and the stroke's `MaskValue` scaling each dab before the
screen. `render::brush_raster` stamps the dab stream into an 8-bit grey alpha at
develop time (a render-time artefact — no schema field, no `schema_era` gate)
and `render::mask_weight` samples it exactly as it samples a `Bitmap` mask.
⚠ **Render-behaviour hard change:** from R27 Batch-4 until then that arm was the
literal `=> 0.0`, so every recipe holding a brush mask renders differently now.
Both disclosure channels moved with it and are named
`MaskImportReason::BrushRendered` / `MaskLossReason::BrushRendered`
(「brush mask(s) drawn from AutoShade's measured model of Lightroom's brush -
not Adobe's own rasteriser」), because the edges are ours and not Adobe's — the
same shape of statement the AI-mask arm makes, one notch weaker because ours
came from a measurement of Adobe's own output. Measured on the specimen
folder that has brush work in it: `P12` went from 8 of 11 corrections
imported to 10 of 11, and the one still refused is refused for
`CorrectionAmount="1.1"`, not for its brush.

**How the model was reached (R27 Batches 8-10, R29 B6).** Purpose-made
exports and synthesized sidecars settled the alpha model's structure:
accumulation is **screen**, within a stroke and across components; **density
(`MaskValue`) scales each dab BEFORE the screen** rather than capping it;
**flow** obeys a one-parameter odds law, `D/(1−D) = κ·f/(1−f)`, with `D(1) = 1`
exactly and no free parameter (which killed the earlier 「flow 1.0 takes a
different code path」 hypothesis); the brush **Size is the α = 0.5 diameter**
while `crs:Radius` is the OUTER support; and `CenterWeight ≠ 1 − Feather/100`.
The arm still rendered at weight 0 through R27, for two reasons that R29
closed. The kernel had no closed form until R29 B6 found
`k(ρ;h) = (1 − ρ^m(h))^n(h)` with `ln m` and `ln n` cubic in the hardness —
8 numbers, which predict a held-out hardness better than interpolating the
measured table — and re-measured κ out of sample as the shipped
`κ = 0.1284` (`render::KAPPA`); the odds law carries a per-rung κ drift across
flow, registered rather than fitted away. And the mask frame turned out to
need nothing for BRUSHES: this engine evaluates masks BEFORE its own geometry
stage, which is the frame a sidecar's dabs are stored in, so a dab stream is
already in the right place and gets no warp (the parametric shapes needed the
`.lcp` reader; see the mask-frame block below). The disclosure was renamed with
the behaviour: `BrushCarried` no longer exists in the tree — it is
`BrushRendered` in both directions.

Reading a Paint required three parser fixes in the same batch, all of them
latent-until-now: `classify_correction` walked the component list FLAT (so a
stroke inside a group read as a sibling of it), `base_geometry_at` searched the
whole correction segment nesting-blind (so a gradient nested in a group could
have been promoted to the correction's base shape), and `parse_one_correction`
read its geometry keys from a slice running to the END of the correction (so a
later component's `MaskValue` could answer for a base that omitted its own).
All three are nesting-aware now, through one shared `components_in` walk.

`Mask/Image` — the AI subject/sky/object masks — was the other half, and R27
Batch-5 took it. Those files carry no raster: only the INTENT (`MaskSubType`,
`MaskName`, `ReferencePoint`), optional gesture region hints, the provenance
digests, and the proxy geometry the model ran in. So reproducing one was never
a parser question: it needs a segmenter of our own producing our own alpha,
which is a DIFFERENT feature — `MaskGeometry::AiMask` carries the intent and
the 11 whitelisted provenance attributes verbatim, `segment::resolve_ai_masks`
recomputes the alpha at develop time and caches it, and subtype-0 gestures add
their ordered positive dab points after the ReferencePoint. The desktop app
calls it twice: once an open has landed, on a worker for the open card's
alpha-less AI masks (`persist::start_ai_mask_resolve`; the landing fills the
alphas into the canvas, its saved mark and its undo history by geometry, for
the same photo and card only), and on every export's own copy of the recipe,
single and batch, so a card or photo never opened this session exports with
its masks too. The browser's develop, export and download paths, and the
CLI's `apply` / `auto`, resolve through `pipeline::resolve_develop_masks`
(2026-10-26 for the browser, which rendered an imported AI mask inert until
then), which outlines face intents in the same step. Every surface calls
the result a re-derivation (see 「AI masks are a RECOMPUTATION」 above). With that arm the
7-file M-B set imports 42 of 42 corrections and refuses none.

**Every front-end hears it, the CLI included (R27).** `xmp::import_losses` →
`xmp::describe_import_losses` is the one producer; the GUI localises it into the
open banner (`bin/gui/export.rs`, `bin/gui/persist.rs`), and the CLI prints the
English sentence on stderr when `apply` imports an .xmp the user named
(`main::xmp_import_note`). Until R27 that producer had GUI callers only, so a
headless run over a photo whose sidecar held a brush mask said nothing at all
about it. `analyze` / `auto` / `match` / `batch` import nothing, so they say
nothing: an .xmp beside the photo is not read by them, and `batch`'s work list
is filtered by `store::has_develop` alone. `eval.rs` stays narrower on purpose — it
counts `unsupported_corrections`, i.e. DROPS only, because its ruler needs
「imported + refused」 to equal the size of the user's local work.

**And the merge treats ignorance as ignorance, not as an instruction** — the
one law behind the round-end fix. A recipe holding a default for something it
has never read is not a photographer clearing it: a recipe with no masks does
not delete the sidecar's mask block (the test is 「does the BASE have one」, not
「was the import lossy」), a recipe older than a control set (`schema_era`,
`coord_era`'s twin: 0 = written before v0.31.0's 27 R25 scalar keys, 1 = before
v1.5.0's seven parametric-curve keys, 2 = before its 24 colour keys — the
Calibration panel's seven, the B&W switch and its eight bands, and
`PointColors`, whose own era decides whether the merge may strip it) neither
strips nor emits any key of a
newer era still sitting at its untouched default, and the pass-through map's
absence is likewise not a clear. All three are per KEY, not per file: drag one
of those sliders on a legacy photo and it writes, because THAT is a statement.
Since v1.5.0 two surfaces no longer launder the stamp: a Refine is no more
current than its base (`pipeline::carry_over_unrepresentable` takes the older
era, because every engine-only value it copies is the base's), and a browser
body keeps the era it states — the server stamps only a silent one
(`serve::body_recipe`), and the page states a legacy file's silence as 0.
The accepted cost is stated where the rule lives — deleting every mask inside
AutoShade no longer propagates the deletion to the sidecar (delete them on the
Lightroom side), and republishing a mask block you HAVE edited recasts
`MaskName`/`MaskSyncID` deterministically from our writer. The user re-examined
both on 2026-08-19 and confirmed them as settled (the L-19 ruling, kept in
`docs/ROADMAP-archive.md`), so they are a documented trade, not an open
question.

The **export** direction is disclosed the same way (M6a). Classic ACR XMP
cannot express everything the engine renders, so the writer names what it left
behind while it emits: raster (bitmap) and muted masks are skipped whole,
Bitmap components are omitted, and Linear/Radial/Brush/AI components export
their ordered Add/Subtract/Intersect composition. A rotated radial
exports unrotated **when and only when the document declares no frame** (v0.32.0
narrowed it from every rotated radial; the note says by how many degrees and
why). Per-channel recolour gains have no `crs:` key; the writer carries them
on the mask's `LocalTemperature`/`LocalTint` (v1.17.0,
`render::gains_as_white`): the Temp, Tint and Exposure offset whose render
comes nearest, in Oklab, to the mask as the app renders it, read on the
develop's own output of the recipe for a strip of input greys under the mask
at full weight — so the move goes through the develop's own mask white
balance and every global stage after it, while the gains act in the mask
stage. A coarse grid over the law's whole Temp/Tint range
seeds a damped Gauss-Newton on all three; about 0.1–0.2 s a mask. Gains
whose best Temp or Tint sits at the end of its range are the one remaining
`Recolour` loss. On a re-open the payload reconciles the three keys as ONE
value (`payload::recolour_carrier`): handed back as written, the exact gains
and the mask's own Temp, Tint and Exposure are restored; moved (a Lightroom
edit, or a build whose develop projects the gains differently), the
document's three are taken and the gains go, so the recolour is never applied
twice (how the three are then read in a sidecar v1.18.3 or an earlier build
wrote, and the writers older than v1.17.0 whose three were never the gains'
spelling, are §4.1's three rules). The projection reads the mask white balance the develop renders, so
it followed that law when the law's reach grew (v1.18.4,
`mask_wb_era` in §4.1): the same gains are carried by a Temp and Tint of
about half the size, and gains further from neutral fit inside the range
before the `Recolour` loss is named. The payload of a sidecar v1.18.3 or an
earlier build wrote is projected on THAT build's scale, so its untouched
file still reads as handed back as written and keeps its gains (§4.1,
"a sidecar's payload is a saved develop too"). The verdicts are
the writer's own, produced by the ONE loop that emits the mask block (so the claim
cannot drift from the file) and handed back with the document itself —
`xmp::recipe_to_xmp_with_losses` / `MergeOutcome::losses`, one pass per save;
`xmp::mask_export_losses` is the same list for a surface that only wants the
disclosure and writes nothing. It rides `pipeline::xmp_export_bytes`'s return
value to every export: stderr gets one line from `build_xmp_doc` for the CLI's
`export-xmp`, and the web's export download carries the lines in an
`X-Export-Warning` header. The GUI says it at ONE moment only — **Export .xmp
beside the photo** (`export_xmp_beside`), the click that hands the file to
Lightroom — and never on Save or an Analyze landing, which write no .xmp (the
owner's ruling of 2026-11-17: an independent program does not warn about
Lightroom unasked). The verdicts are the export's own, from the very document
it delivers, so a photo saved in an earlier session gets the same sentence;
`gui::util::xmp_loss_interrupts`
decides between a toast plus ⚠ and the quiet status note. `recipe.json`
remains the lossless sidecar, which is what the disclosure says. Since v0.30.0 the GUI's line NAMES the masks
rather than counting them (the CLI's has since M6a; 「which of my twelve?」 was
the half a count could not answer).

#### The radial ellipse, measured (v0.32.0)

Both XMP directions used to read `crs:Top/Left/Bottom/Right` as a bounding box.
**It is not one.** It is the pair of ROTATED CORNERS of the ellipse's own box,
written in the frame's PIXEL coordinates, so the decode is

```
X = (R−L)/2·W          Y = (B−T)/2·H          SIGNED, never abs()
a =  X·cos θ + Y·sin θ    b = −X·sin θ + Y·cos θ      guard: a ≠ 0 ∧ b ≠ 0
```

with `θ = crs:Angle`. The naive reading gets the axis RATIO wrong by a median
factor of 1.84 over the user's rotated components (p90 4.86, max 40.7), often
assigns the major axis to the wrong axis, and leaves 16 of 195 components
literally unreadable (a negative semi-axis). The corner model is not a fit: with
no free parameters it predicts that `Left > Right` forces `Angle > 0` and
`Top > Bottom` forces `Angle < 0` and that both at once is impossible — the
library agrees 16/16, p = 2.5 × 10⁻⁵ — and the two rendered subjects land on
it at the pixel (`P24` 8.3 : 1 at +24.35°; `P22` decoded tilt
−60.486°).

That sign law is a true statement about what Lightroom WRITES. Until v1.2.4 it
was also wired up as a readability GATE — `a > 0 ∧ b > 0`, refuse otherwise —
and me6-2026-09 group D refuted that half. Its nine exports hand Lightroom a
plain box (`Left < Right`, `Top < Bottom`) at `crs:Angle="30"`, whose fold is
`b = −0.020096`, and the ellipse the sidecar means is the one of the
MAGNITUDES: imported that way the nine render it; refused, they rendered
nothing at all. An ellipse metric is
`(u/a)² + (v/b)²` and cannot see the sign, and `mask_weight` already takes
`.abs()` of both semi-axes, so the guard is DEGENERACY-only from v1.2.4: a zero
or non-finite fold is refused and NAMED, a negative one imports. The `θ = 0`
fast path carries the same law, because it is that fold's own limit.

Three more constants ride with it, each measured on the same twelve-export
experiment:

* ~~**the frame affine `k = 1.032`**~~ — real as a MEASUREMENT, wrong as a
  CONSTANT; `xmp::LR_MASK_FRAME_SCALE` is **`1.0`** since 2026-08-19 (R27
  Batches 8+10, user ruling). The 1.032 was one frame's lens-profile
  distortion read as a scale: further controlled frames read other values,
  toggling `LensProfileEnable` on the identical capture moves it, and brush dabs
  on such a frame are displaced PURELY RADIALLY by a distortion polynomial —
  over one mask's narrow annulus locally indistinguishable from a scale. So the
  sidecar's geometry lives in the PLAIN frame, and a mask is drawn BEFORE the
  lens correction. The `k` plumbing stays (it is the shape a warp model slots
  into) and is now the identity everywhere. **What this costs and what it does
  not:** the byte round-trips were `k`-invariant by construction, so the
  real-sidecar suites pass unchanged; what moves is the RENDER — an imported
  radial is no longer dilated 3.2 %.
* **The mask frame is a per-mask-TYPE and per-topology decision — R29 Batch-3,
  D2 `706ac84`, and D2 LINEAR `ad6de62`.** The `.lcp` reader
  ([`src/lcp.rs`](../src/lcp.rs)) and camera metadata solve the Lightroom map;
  `MaskWarpSource` names which of seven provenance/refusal states applies.
  Sony's 16 private distortion samples are interpreted on their measured native
  radii `(i+1)/16`, resampled to 2048 canonical nodes for the mask solve, and
  emitted as a 64-knot `mask_warp`. Camera-metadata profiles also persist
  `mask_warp_center = raw_full_dims/2 − DefaultCropOrigin`, rather than assuming
  the stored-frame centre. The ordinary render spline keeps its established
  calibration because the image-registration gate rejected changing it.

  The resulting frame table is exact about topology:

  | Mask | Downstream geometry | Frame operation |
  |---|---|---|
  | Brush / bitmap / AI | either | identity |
  | RADIAL | active | sample at `T_engine(p) − (T_engine(c) − c)`, `c` the stored centre (v1.17.0) |
  | RADIAL | inactive | identity at stored coordinates |
  | LINEAR | active | carry Zero/Full once to `T_engine(Zero)`/`T_engine(Full)`, sample at `T_engine(p)`: the straight line between the carried handles in the corrected frame (v1.17.0) |
  | LINEAR | inactive | identity at stored coordinates (v1.17.0; H2 mapped Zero/Full through `D_fwd`) |

  `MaskFrame` makes the caller's downstream fact explicit with three states:
  `WarpedDownstream`, `AsRendered`, and (v1.17.0)
  `Corrected` — pixels already lens-corrected (a fit plate moved into its
  target's frame), where each
  pixel first finds its original-frame point through the resample's own green
  map (`MaskUnwarp::source_point`) and is then evaluated as `WarpedDownstream`
  evaluates it. The disabled-
  sidecar case keeps RADIAL identity in `mask_warp` while retaining LINEAR's
  handle map separately in `linear_handle_warp`; every other solved state uses
  `mask_warp` as the handle source. Pixel loops never call the handle map.

  **v1.17.0: a radial is translated, not warped.** Feather-0 ellipses on
  four frames (24–105 mm at 45 / 73 / 105 mm, 14–24 mm at 20 mm), with the
  lens correction on and off, show a centred ellipse keeping close to its
  stored radius and an off-centre one keeping its size while its centre moves
  exactly as the frame's content moves there, where the 2026-08 pointwise
  `m_lr⁻¹ ∘ T_engine` sampler stretched it. `MaskUnwarp::radial_at` therefore
  shifts the corrected-frame sample by the centre's displacement under the
  engine's own map. `lr_mask_warp_norm` keeps the 2026-08 fixture below; it no
  longer routes a radial.

  **The radial boundary is the stored ellipse; there is no dilation law.**
  me6-2026-09 group A (one centred feather-0 radial at three sizes, the lens
  correction OFF) settled it as a pure scale independent of mask size — the
  2026-08-19 `LR_MASK_FRAME_SCALE = 1.0` ruling re-measured on a second frame
  rather than a new fact, and the ruling stands. With the correction ON the
  boundary follows the lens map sampled at the mask's own radius; the
  in-camera knots are the map used, and the `.lcp` pool (`lcp::solve`) is the
  alternative, not a better one. LINEAR follows the photograph (v1.17.0):
  correction ON carries both handles by the engine's own map and draws the
  line straight between them in the corrected frame; correction OFF keeps the
  stored handles. The 2026-08 H2 rule is superseded.

  Linear coverage has one engine law, `linear_coverage(t, profile)`, applied
  after the handle carry and pixel/aspect projection. The
  shipped `LINEAR_FALLOFF` is `Measured`: the C1 Hermite smoothstep on the
  abscissa `t^1.124`. `Eased` — the same smoothstep unwarped — held that slot
  until me6-2026-09 group B, and the reason it looked right is that the fit
  which chose it (`scripts/linear_falloff_probe.py --fit`) scored candidates
  against exported row LUMA, which is the tone curve composed with the mask.
  The pack's parity script inverted the tone chain first, and the coverage
  turned out skewed: the α = ½ contour sits at t = 0.5436 of the handle
  axis on twelve isolated gradients (three positions × two orientations × lens
  ON/OFF), the same at every position and in both lens states. The warped
  smoothstep reproduces that skew; the unwarped smoothstep, a raised cosine and
  a linear ramp do not. Vertical gradients prefer an exponent of 1.1215 and
  horizontal ones 1.1293, and one exponent sits between them. This is a render hard change for
  LINEAR masks only; radial and bitmap masks remain byte-identical.

  ⚠ `mask_warp_center` and `linear_handle_warp` are two deliberate v1.0.0
  **hard forward schema breaks** inside `LensProfile`: older `deny_unknown_fields`
  readers refuse a recipe carrying either fact instead of silently dropping a
  coordinate map. Old recipes default both fields and remain readable.

  Four families of ALREADY-SAVED content may rerender under a build that carries
  these frame facts, and they are the list README's status section points at:
  angled LINEAR masks on non-square frames, RADIAL and LINEAR masks whose lens
  profile came from camera metadata, modern table-backed Lightroom brushes, and
  subtype-0 object masks that carry gesture points. v1.2.4 adds two more:
  every LINEAR mask, because the falloff abscissa is now the measured
  `t^1.124`, and a radial whose stored corners fold to a negative semi-axis,
  which imports as the magnitude ellipse instead of being refused.
* **A mask is sampled at PIXEL CENTRES — R29 C2, v0.35.0.** `render::
  MASK_SAMPLE_CENTRE` is the one constant behind five sites that must agree
  (`apply_masks`' frame producer, `mask_coverage`'s overlay, `sample_gray_norm`'s
  texel lookup, `rasterise_brush_group`'s stamp grid, and `fit_zoned`'s analysis
  moments). Measured on two different negatives: a hard-edged radial whose
  nominal centre is the continuous `(3120.0, 2080.0)` fits at `(3119.46,
  2079.50)` and `(3119.49, 2079.51)` in PIXEL-INDEX space, and an ellipse fitted
  over indices returns `p − 0.5` — so Lightroom maps a stored fraction `u` to
  `u·W` and pixel `i` carries the value at `u = (i + 0.5)/W`. The old `x/w` gave
  pixel `x` the value belonging to its own top-left CORNER. ⚠ Every mask of
  every family therefore lands half a pixel up and to the left of where this
  engine used to put it — exactly 0.5 px on each axis, with no dependence on
  feather, geometry or frame size. No calibration needed compensating: the
  falloff table's ρ is normalised against a fitted centre and semi-axes
  (convention-neutral), the brush kernel's radial profile moves by O((δ/r)²),
  and the texture anchors are a spatial filter with no mask coordinate in them.
* **the falloff** — three successive closed forms, all refuted, now replaced by
  the measurement itself. Since **v0.35.0** the `MaskGeometry::Radial` arm of
  `mask_weight` calls `render::radial_falloff`, which interpolates the
  measured α(ρ) of a stored radial out of a table: rows are the measurement's own ρ bins
  (`0.0025 + 0.005 i`, 290 of them), columns are `Feather` 1 / 5 / 10 / 15 / 25
  / 35 / 50 / 65 / 75 / 90 / 100, and `Feather = 0` is an analytic hard edge
  rather than a measured column. That table and the reasoning behind every
  choice in it live in `radial_falloff`'s own doc comment; this is the summary
  of how it was arrived at.

  v0.32.0 landed `ramp(1 − f, 1 + f/2, d)`: a cubic smoothstep from
  `d_in = 1−f` to `d_out = 1+f/2`, fitted on an 11-rung exposure ladder across
  five frames (aspect 1.03 … 7.46, one rotated, one corner-placed). The engine's
  outer edge had been at `d = 1`; the measured one at `Feather = 50` is 1.25,
  i.e. **the mask was 29 % under-sized** and no amount of correct geometry
  upstream could recover it. That much survives — the outer boundary does move
  with feather. **R27 Batch-10 then refuted both endpoints**: an untouched
  reference export unlocked the inner branch and `d_in` read 0.558 / 0.348 /
  0.041 / **−0.144** at `Feather` 25/50/75/100 against the law's
  0.75/0.50/0.25/0.00, while `d_out` appeared to SATURATE near 1.41 instead of
  climbing to 1.5.

  **R29 Batch-7 found out why, and Batch-7-2 closed it.** Both readings were
  artefacts of forcing ONE smoothstep across a profile that is not one: with the
  nomask reference the earlier batches lacked, `d_out` is CONSTANT in feather
  and α(0) = 1 at EVERY feather (mask centres pixel-identical to the feather-0
  frame on all eight rungs), so there is no inner knee to fit. No two-parameter
  closed form reaches the 0.003 measurement floor — the best of five families is
  3.1× it, the shipped smoothstep 4.5× — and the one candidate law the four-rung
  batch had spotted, `a ≈ 1.9/f`, misses by 58× at `Feather = 1`. So the table
  IS the model. Scored on the batch's own grid it reads rms(α) ≤ 0.0009 on every
  rung against the old law's 0.0093 … 0.1557, and puts the α ≥ 0.5 area ratio at
  1.000 against 1.105 … 2.077.

  Better on every rung was the requirement, not a bonus: the old law was already
  CORRECT for `Feather ≤ 5`, so the table degenerates to an exact hard edge as
  feather → 0 rather than to a table row, and the narrow rungs are pinned as
  absolute numbers in `the_radial_falloff_beats_the_refuted_ramp_on_every_feather`.

  **R29 me3 then tightened it twice over.** Three more controlled exports
  measured `Feather` 15 / 35 / 65 — the gaps the eight-column table had to
  interpolate across — and it was reading 14.8 px and 24.9 px wide on the
  α = 0.5 contour at 15 and 35. Those three columns are INSERTED (the eight
  earlier ones carry over bit for bit, max |Δ| = 0.000000), because changing the
  interpolation family instead buys 1.5× where carrying the measurement buys the
  whole residual. Two registered residuals close with them: `d_out` is **√2**,
  with 1.43 and B7's 1.4335 excluded by four shape-free instruments and by a
  forward check that puts their predicted endpoints past what the pixels show
  (the table never states `d_out`, so this costs zero pixels), and aspect
  invariance was sampled once — the shipped table scores rms(α) 0.0009 on a
  held-out aspect 1.2 export against 0.0004 on the fitted 2.5, with the best
  single radial rescale between the two at k = 1.00076, i.e. nothing in the
  falloff is anchored in pixels. me6-2026-09 group C closed all three of the
  caveats this paragraph used to carry, and closed them with no change to the
  table. Aspect invariance is now two HELD-OUT aspects at three feathers each —
  box 0.4×0.5 (pixel aspect 1.20) and 0.8×0.3 (4.00) at `Feather` 10 / 25 / 75 —
  scoring pooled rms(α) 0.0061 and 0.0064 against 0.0103 on the fitted 2.5
  geometry, so the unfamiliar aspect is if anything the easier case. The
  `Feather = 1` far tail is measured at rms(α) 0.0097. And BETWEEN columns is
  measured at the narrow end: `Feather` 1 / 2 / 3 / 7 score 0.0097 / 0.0115 /
  0.0115 / 0.0083, where `Feather` 1 is one of the table's own columns and 2, 3
  and 7 are interpolated between columns — and the four score alike, so no
  column is inserted. Adding rungs to a table that already fits its
  measurement to 1.2 % of α would be fitting the instrument, and the exports
  that would have paid for them do not exist: me6-2026-09 is the last
  measurement set this project collected.
  (the R29 reports b7-analysis, its part 2, me3-a and me3-b, kept privately;
  M1_PLAN and V2_PLAN are development ledgers kept
  outside the public tree since 2026-08-20, the same standing as the probe
  reports these sections cite.)
* **`crs:LocalHue`'s scale is 180, not 100.** A controlled export with the mask
  Hue slider at +50 wrote `crs:LocalHue="0.277778"`; 0.277778 × 180 = 50.00004.
  Its range is the file's ±1.0, a half turn (v1.17.0), and the engine turns a
  mask's hue by the value × 180 degrees in the profile stage's reference
  primaries. The importer admits ±1.0 (`LOCAL_HUE_MAX_DEG`);
  the user's own sidecars never wrote past 0.264.
* **`crs:LocalToningHue` is degrees, unscaled; `LocalToningSaturation` is
  0..1** (v1.17.0). The reference sidecar's sky mask reads `231` / `0.73`, its
  street `43` / `0.24`; the recipe stores the hue as written and the amount
  ×100, and both keys left `INERT_LOCAL` when the engine began rendering the
  tint, so a correction carrying them imports without a loss and the writer
  emits the recipe's own values.

~~`W, H` are the exported pixel dimensions (= `DefaultCropSize`)~~ **ERRATUM,
R27 Batch-3:** `W, H` are the **un-rotated SOURCE frame** — `DefaultCropSize`,
which equals the exported dimensions only while `HasCrop="False"` and the
capture is landscape. The two readings diverge the moment a crop exists
(`P5-cropped-mask-frame.md` §1: reading a cropped export's own dimensions
displaces `P32_16.9.JPG`'s five radials by 834–1384 px) and again on a
portrait capture (`P1-portrait-mask-frame.md` §1: an `Orientation=8` export is
already upright and carries no `tiff:` at all, while its `crs:` numbers are
still fractions of the 9504 × 6336 sensor array). Only the RATIO survives the
ellipse algebra, but the boundary now carries the SIZE and the source→display
TURN as well (`xmp::FrameAspect`): the size because the writer declares it
(`tiff:ImageWidth/ImageLength`, so a document we wrote can be read back), and
the turn because the reader moves the whole recipe through
`render::orient_recipe_coords` once it has decoded in the source frame. The whole projection is `xmp::
lr_to_engine` / `engine_to_lr`, an exact algebraic inverse: 16 real Lightroom
radial sidecars round-trip their four corners **byte for byte** (the angle to
10⁻⁴ °, bounded by the `f32` the recipe stores it in), including the rows where
Lightroom itself writes `Left > Right`.

**What this costs.** `recipe.json` is unchanged — no new field, so no older
build refuses a v0.32.0 recipe over its masks — but the RENDER of a stored
radial moves: the falloff's outer edge is wider, so a recipe saved before
v0.32.0 draws a slightly larger, softer radial than it did. That is a
deliberate, disclosed change (version snapshots keep the earlier render), and
re-importing the original Lightroom sidecar is what recovers the intent for a
mask that came from one. (v0.33.0 moves a stored radial a SECOND time, in the
other direction and for the frame constant rather than the falloff — the first
bullet above. **v0.35.0 moves it a THIRD time**, back to the falloff and this
time to the measured table: every radial carrying `Feather ≥ 10` re-renders,
`Feather ≤ 5` moves by the old law's own residual there, and `Feather = 0` is
byte-identical because it takes the analytic branch.)

#### The five-tier control registry (v0.30.0; populated in v0.31.0)

Two independent facts decide what a develop control IS — does the ENGINE render
it, and does it reach the SIDECAR — and until R24 nothing wrote them down
together, so 「the GUI offers a slider the engine ignores」 and 「the save
silently drops what you are looking at」 were both unrepresentable claims.
`advisor::catalogue::Tier` names one (renders x exports) combination each:

| tier | engine renders | own `crs:` property | members today | disclosed by |
|---|---|---|---|---|
| `Rendered` | yes | yes | the ordinary controls — **99 global, 26 local** (counted from the registry for v1.19.4; R25 added global `texture` and the manual CA pair `ca_r`/`ca_b`; per mask, the four point curves, and v1.17.0 the Color tint pair `toning_amount`/`toning_hue`; v1.5.0 the Detail panel's eight shaping axes, the parametric curve's seven keys, the Calibration panel's seven, the B&W switch with its eight mixer bands, the Point Color swatch list, F6's Transform panel — seven sliders, its Upright mode and `crop_constrain_to_warp` — F7's `camera_profile`, which arrived by LEAVING `PassThrough` rather than by being invented, and F8's HDR edit mode with its headroom and the seven SDR-rendition controls) | — nothing to disclose |
| `CarriedOnly` | no | yes | **1**: the mask `name`, a label rather than an operator — the one member that never had an engine stage to wait for. R25 ruled 24 globals into this tier under policy SF4-C; v1.5.0 rendered all of them, batch by batch (the eight Detail axes → `render/detail.rs`, the nine Effects → `render/finish.rs`, the auto-CA switch and the six de-fringe keys → `render/lens.rs`), so **`CARRIED_ONLY_GLOBAL` is now empty**. The list and its gates stay: emptiness is a measurement, and the next carried row discloses itself the day it is added | `xmp::global_render_gaps` → 「carried to Lightroom, not rendered here」, on the control and in the export-beside note |
| `PassThrough` | no | verbatim | **1 row, 6 keys**: `passthrough`, a `BTreeMap<String,String>` over the named `xmp::PASSTHROUGH_CRS` block — what is left is exactly Lightroom's own Upright SOLVER bookkeeping (`UprightVersion`, `UprightCenterMode`, `UprightCenterNormX/Y`, `UprightFocalMode`, `UprightFocalLength35mm`). (R25 counted 16, the seven `CameraCalibration*` keys included; Lightroom writes no such key, and its Calibration panel renders since v1.5.0. It counted 9 until v1.5.0 F6, when the eight `crs:Perspective*` keys became owned controls, and 7 until F7, when `CameraProfile` became one — the tier shrinking by itself twice, which is what its own note hoped for.) A NAMED key set, deliberately not 「everything unknown」: the merge's strip universe is a static list, so a free-form map would desynchronise from what is actually written. `unmodelled_global_crs` keeps naming the rest — that is the feature, not the omission | the Transform section's read-only tail: values shown, no slider offered, because a slider on something never interpreted would be a lie. The section's own sliders above it are a different matter — those keys render |
| `RenderedNotExported` | yes | no | **9 global** in registry order: `upright_transform` (F6), `base_curve`, `lens_profile`, `retouch` (F9), `pixel_layers` (v1.7.0), `lens_blur` (2026-10-13), `colour_field`, `modules` (the plug-ins on the photo), `manual_layer` (v1.19.4: the manual layer of a two-layer develop — the `crs:` block describes the base layer — and only when it changes the picture); per mask `enabled`, `color_gains`. F7's `look` left the tier in v1.17.0, when the writer began emitting `<crs:Look>` (it is `Rendered` now). The first three are quiet at the export-beside hand-off (`catalogue::STAMPED_CALIBRATION`) — nothing the photographer can act on, and for Adobe's Upright the merge preserves the document's own copy anyway — while `retouch`, `pixel_layers`, `lens_blur`, `colour_field`, `modules` and `manual_layer` say so out loud. `retouch` is the sharpest illustration of the split: a MERGE keeps the photographer's `crs:RetouchAreas` byte for byte (this writer does not own the element, so it never strips it), and a FRESH `recipe_to_xmp` emits nothing at all for it. The tier names the worse half, because that is the half a disclosure is for | `xmp::global_export_losses` + the mask loss list |
| `DerivedWriteOnly` | (yes) | no — only a derived value | `as_shot_k`/`as_shot_tint`, which reach the sidecar as `crs:Temperature`/`Tint` | — |

`Control.tier` is `Option<Tier>`; `None` is not "unclassified" but "not a
develop control" (the base curve's `version` stamp, the three era stamps, the
AI's own `rationale`/`confidence`, the solver's mask `role`, since v0.33.0
the photographer's `quarter_turns`, since v1.5.0 `explicit_zero`, the
bookkeeping of which companion zeros are real, and since v1.19.4 `base_layer`,
which the sidecar carries as its own top level — ten rows), and such a row
may never own a `crs:` property. The registry is enforced from three sides: adding a field to `EditRecipe` /
`LocalAdjustment` already fails the build until it has a row (the `global_value`
/ `local_value` destructures, R23-1), the row cannot be written without a tier
(a struct literal has no optional fields), and the tests re-derive both halves
of the claim — the EXPORT half from `Control::crs`, itself pinned against the
XMP writer's `owned_attr_keys`, and the locals' RENDER half from the renderer's
own activity gate, probed one-hot and by zeroing (which is what tells a
multiplier like `amount` from an inert field).

Two **inclusion laws** ride on it, one per surface, both read off the registry
rather than transcribed from it: a control the AI is ASKED for
(`!engine_only`), and a control the GUI can MUTATE (extracted from the GUI's own
source at test time), must be one the engine renders — or a `CarriedOnly` entry
on an explicit allow-list carrying its reason. A slider that moves a number and
no pixel is the worst kind of bug here: it looks like it works, it survives a
save, it reloads, and the photo never changes.

The registry also generates the three disclosures the mask-side story was
missing. Outbound, `xmp::global_export_losses` names the active
`RenderedNotExported` controls — a photo whose look depends on its camera base
curve or its lens-profile correction used to export a sidecar that renders
visibly differently in Lightroom, silently — and they join the mask losses in
the one loss sentence: the GUI's (said at **Export .xmp beside the photo**
only, since 2026-11-17), and since 2026-10-26 the CLI's stderr line and the
browser's reply when they write the sidecar (`pipeline::xmp_loss_lines`; until
then those two named only the masks, so a lens blur saved there left the
sidecar in silence). The other direction of the same honesty is
`xmp::global_render_gaps` (R25), the symmetric list for `CarriedOnly`: what
LIGHTROOM will render and this canvas will not. The GUI says it, quietly, at
**Export .xmp beside the photo** only — beside the loss sentence, never on
Save or an Analyze landing (the same ruling of 2026-11-17). It is the precondition for the
whole carried tier existing — sliders that move a number and no pixel (24 at
R25, **0 since v1.5.0**) would otherwise be exactly the bug the inclusion laws
above forbid. It answers empty on every recipe now, which is the point rather
than a defect, so the derivation itself moved into `render_gaps_in(controls,
r)`: a test feeds it a synthetic carried row, because the real registry can no
longer exercise it and a live disclosure with no evidence behind it is worse
than none. It compares
against `EditRecipe::default()` rather than zero, because de-fringe's Adobe
defaults are non-zero (`0/30/70/0/40/60`, this repo's first non-zero-default
`crs:` fields), and it excludes `PassThrough` on purpose: a block with no
knowable neutral cannot be judged 「active」, so keys Lightroom stamps on every
file would cry wolf forever.

Inbound, `xmp::unmodelled_global_crs` names the `crs:` properties an imported
sidecar carries on its own `rdf:Description` that this engine does not model at
all. The merge PRESERVES every one of them; what was missing was the sentence
saying they are there, so a canvas that rendered differently from Lightroom had no
explanation on screen. Its universe is the COMPLEMENT of `owned_attr_keys`, so
it needs no catalogue of Adobe property names to keep up to date — and R25 is
the prediction coming true: the day the batches taught the engine `crs:Texture`,
the Grain block and the Transform block, those keys joined the owned set and
left this list by themselves, with no edit to the list at all.
The cost was paid in TEST FIXTURES, which had used exactly those keys as their
「unmodelled」 samples and have been re-based five times across the round — the
fifth in v1.5.0, when `PointColors` became a modelled key and the fixtures
moved to `crs:CurveRefineSaturation`, `Look` and `CameraProfileDigest`; what
remains named is what remains unmodelled.

#### The payload: the whole develop under this app's own namespace (v1.3.1)

Everything above is a PROJECTION: the `crs:` settings Lightroom can read,
which is not the develop. A colour field, a bitmap tile, a muted mask, a
zone's role, the calibration anchor, the exact slider value behind a
two-decimal `Exposure2012` — none of it has a `crs:` spelling, and until
v1.3.1 `recipe.json` in the store was the only exact record. The sidecar is
also Lightroom's document: the first Lightroom check of the v1.3.0 sidecars
(2026-09-12, Lightroom 9.4 cloud desktop, "local" mode) showed that ANY
edit rewrites the file in place from Lightroom's own model — the
`crs:MaskGroupBasedCorrections` block came back structurally intact, every
`ash:` intent attribute inside it was gone (0 of 12, six names), `crs:Version`
moved from 15.5.1 to 18.4, and twenty-three root attributes this writer
omits at rest
were materialised at Camera Raw's own defaults (`ColorNoiseReduction="25"`
among them, which is where the two smaller v1.3.1 changes come from).

One rewrite of a PROBE sidecar answered which spellings survive
([`src/xmp/payload.rs`](../src/xmp/payload.rs) module docs; the real round
trips — the probe, the v1.3.0 band sidecar and, recorded after the release,
a v1.3.1 sidecar itself — were a test's material until 2026-11-30, when the
fixture was no longer on the project's machine). Root-level
properties in a foreign namespace survive BYTE-EXACT — a 15 KB attribute, an
`rdf:Bag`, a struct, an `rdf:Seq` of structs totalling 250 KB — re-serialised
into XMP's compact form (simple properties become attributes on the root
`rdf:Description`, struct fields become attributes on the struct element,
`xmlns:` declarations are hoisted to the root). Unknown `crs:` attributes and
elements are dropped. So the writer puts the develop THERE: `asr:Recipe` (the
recipe as the app holds it, display frame, raster paths reduced to bare
names; zlib level 9, base64) with `asr:RecipeCrc32`, `asr:Payload="1"` and
`asr:Writer`, on a merge (v1.17.1) `asr:Written` — the merged document as
written, without the payload itself, zlib + base64 — with
`asr:WrittenCrc32` over its bytes (left out when it would push the document
past the 16 MiB cap), plus `<asr:Rasters>` — every raster nothing can re-derive
(`LocalAdjustment::turnable_raster_paths_mut`: bitmap tiles and zone alphas,
never an AI mask's cached re-derivation), each once, as `{Name, Crc32, Data}`
in the compact struct form, under a 6 MiB raw budget with the overflow named
as `MaskLossReason::RasterNotEmbedded`. The namespace is
`https://autoshade.dev/ns/recipe/1.0/`; the prefix is `asr` unless a merge
base binds that prefix to something else, in which case the next free one is
taken and the reader — which looks the prefix up by URI, never by name —
finds it regardless. The merge strips the previous payload (attributes and
the `Rasters` element, by the prefix the base bound) and appends the new one,
the strip-then-append discipline the `crs:` keys already follow.

A two-layer develop (v1.19.4) is written with the base layer at the top level,
whichever is in focus (`EditRecipe::base_form`), so the layer being edited
changes no byte of the file. The `crs:` settings and masks are the base layer's
— of a base nobody touched they are neutral, and Lightroom shows the photo
unedited — while the payload carries both layers and `<asr:Rasters>` both layers'
mask files, the base's first, under the one budget; a manual layer's mask left
out is named "manual layer: " and its name (`xmp::MANUAL_LAYER_MASK`). The
export names the manual layer itself as a loss when it changes the picture
(`EditRecipe::manual_is_neutral`), and says nothing of an empty one.

The reader decodes the `crs:` settings exactly as before, then RECONCILES
(`payload::restore`). Three recipes meet: **P**, the payload; **C**, the crs
reading of the document, where Lightroom's edits live; **W**, the crs reading
of the document P was written into (`payload::written_document`: the
verified `asr:Written` record when the payload carries one, else P projected
through this writer with no payload (`xmp::bare_document`), which IS the
written document of a fresh sidecar and the best a payload from before the
record can offer) with no `ash:` intent — what Lightroom would have handed back had it
rewritten the file without touching anything: rounding included, and the
intent gone, which is the measured half of the rewrite. Leaf by leaf over
the JSON trees:
`W ≈ C` (2e-4) means Lightroom did not edit this leaf, so P's exact value is
restored — which is automatically every leaf the projection cannot carry at
all, since W and C are then silent on it in the same way; otherwise the
document says something different from what was written into it, which is
what an edit looks like, and C wins. The one measured exception is a leaf
Lightroom MATERIALISES rather than edits (Camera Raw's default for a key this
writer omits at rest: `ColorNoiseReductionDetail="50"` and its kin), and a
mask's `role`, the rationale and the confidence are P's outright — intent and
provenance with no `crs:` spelling. A mask's inversion is one bit in two
homes — the correction's flag and the geometry's own bit — whose XOR is all
the `crs:` spelling carries, and which home holds it is intent Lightroom
drops; so the pair is reconciled as a unit by its net: the net that was
written came back → the payload's pair, authored home and all; a different
net → the document's pair, in Lightroom's home (`payload::reconcile_mask`).
Masks are matched, not zipped: payload masks the projection never wrote
(muted, bitmap-based) come back as they were; a written mask is paired with
its read-back by order and name and then with the document's by name; a
pair Lightroom removed is dropped, a correction Lightroom added is
appended. A payload this build cannot trust — a
format version it does not know, bytes that do not inflate, a CRC mismatch,
an unknown recipe field — is disclosed and the crs reading stands alone. A
two-layer payload is reconciled on its base layer, the one the document
describes; the nested manual layer comes back as it was written. The reader ends
in `EditRecipe::clamp`, so an imported payload is bounded like any recipe, nested
layer included, and the count of imported masks is the base layer's.

Why W is the record (v1.17.1): a merge keeps every key of its base this
writer does not own — the camera profile, the creative Look and the
lens-profile switch of the Lightroom file an export replaces (since v1.18.0
the writer states `LensProfileEnable` itself whenever the develop carries a
lens profile, `EditRecipe::lightroom_lens_profile_enable`) — and the bare
projection never had them, so on AutoShade's own unedited sidecar every
base-carried key read as a Lightroom edit and replaced the develop's value,
and the re-import rendered through the base's Look. A record that does not
verify (not base64, does not inflate, past the recipe ceiling, a CRC
mismatch, not UTF-8) is disclosed and W falls back to the bare projection. P
is the authority only for the fields its recipe CARRIES: a control the
recipe's schema era predates holds serde's default and is neither written
nor stripped (`merge::unspoken_era_controls`), so the document's value stands
there. The lens stamp reads the same record (`xmp::written_lens_profile`):
while the document's `LensProfileEnable` / `LensProfileSetup` /
`LensProfileName` / `LensProfileFilename` are as written,
`pipeline::fresh_lens_profile_for_sidecar` returns the payload's own lens
profile, exactly as the develop rendered it; when Lightroom changed them, or
the document is not AutoShade's, the switches are obeyed as before. On three
reference pairs the sidecar re-import is byte-identical to the export
render.

Rasters are placed beside the develop only on a DISCLOSING read (the
`_with_diag` doors: the GUI's restore, the CLI, the web server, the store's
snapshot); the silent probe readers (`xmp_to_recipe_for_photo`, the merge's
own equality check) compare and never write. A raster already there byte for
byte is kept; a DIFFERENT file under the name is left alone and the sidecar's
copy takes a fresh `-2` name that the restored recipe follows; the bare names
are then anchored to the develop dir exactly as a loaded `recipe.json` is.
Names are one path component or refused on both sides.

Two smaller consequences of the same measurement. `ColorNoiseReduction` goes
out even at ZERO (`amount_carries`): the recipe's 0 is the truth of the render
— colour noise reduction off, the only state this engine drew before v1.5.0
and one position of a rendered slider since — and the absent key was letting
Lightroom apply its RAW default of 25 to a photo the app showed without it.
And an unnamed zone goes out under its role tag (`written_name`: `sky` /
`land`), which the reader — `payload::zone_name_role`, together with the
sub-zone fit's own `sky · band 2/3` labels — reads back as the role when no
intent survives, the last resort for a v1.3.0 sidecar Lightroom rewrote
before the payload existed (the real band sidecar is the fixture that pins
it). Intent, when present, still rules, `custom` included.

### 4.6 Style / eval harness (M4)

The user's **finished edits** are ground truth. If they're Lightroom XMP/develop
settings, diff the AI recipe against them; if they're exported JPEGs, compare the
AI render perceptually. Lets us measure "does the AI match *how the user*
develops a shot?" and tune the advisor prompt accordingly.

**One row changed meaning in v0.34.0** (`eval::hue_carries_colour`). The four
`color_grade.*_hue` rows now count a photo only when BOTH sides put saturation
on that wheel, above the ruler's own movement deadband. A toning wheel's hue is
an angle, and the wheel paints nothing at zero saturation, so a hue delta
between two colourless wheels was arithmetic on noise: the R27 147-photo
baseline read `shadow_hue mean|Δ| = 141`, an artifact of two neutral wheels
parked at opposite ends of a circle. The real finding it was burying is one row
down and unchanged — `shadow_sat` bias **+9.02**, the AI tinting shadows the
photographer leaves neutral. Consequences, stated: those four rows' `n` /
`mean|Δ|` / `AI-omit` are **not comparable** with any pre-v0.34.0 run (the eval
report prints that line itself), and a photo where only one side toned no
longer reaches the hue row at all — its omission is recorded on the `*_sat` row,
which is the control that carries the decision. Every other row is untouched.

**The reference library (2026-10-13 redesign).** One kind of entry, one file,
one question. The library ([`src/library.rs`](../src/library.rs) and
[`src/library/`](../src/library/)) holds FINISHED photographs only — JPEG, TIFF
or PNG exports whose look the photographer wants to follow — and reads no
`.xmp`: a finished photo may carry work no sidecar records (a Photoshop pass),
and a sidecar may be stale or one of several. It replaced the RAW+XMP style
index and its separate look library, whose recipe blend and distillation pull
had no place once the entries carry no settings.

| Part | File | Job |
|---|---|---|
| Entry, file, loader | `library.rs` | `Library { version, dir, model, entries }`; each `Entry` holds the frame digest, the path and its size+mtime `Stamp`, the image vector and optional look phrases. `load()` answers `Absent` / `Unusable(reason)` / `Ready`; every vector is checked at the door. |
| Build | `library/build.rs` | `rebuild(dir, sidecars, describe, raw_root, progress)` loads the current file, keeps what it already measured (same path+stamp, or same frame digest), measures the rest — decode and stage 512-px frames, then one SigLIP image pass and one Qwen3-VL phrase pass — and publishes atomically. An empty build is refused, never saved. |
| Frames and sidecars | `library/frames.rs` | Staging, the finished-photo walk, and the sidecar batches; `query_vector` embeds a develop's own preview through the same staging, so a query and a stored vector are comparable. |
| Search | `library/search.rs` | Scene (image↔image cosine) AND light: an entry needs scene ≥ `SCENE_FLOOR` (0.70) and light overlap ≥ `LIGHT_FLOOR` (0.5), ranked by their product; a version of the same frame (scene ≥ 0.97) is exempt from the light floor and ranks by scene; the photo being developed is excluded; versions of one shot (image cosine ≥ 0.97 between two candidates) take one slot; up to 3, possibly none. |
| Light | `library/light.rs` | Zero-shot light from the stored image vector: softmax (the model's logit scale) of its cosine to five bundled SigLIP 2 text vectors — daylight, golden hour, dusk, night, overcast (`light_classes.json`, regenerated by `scripts/light_classes.py`, pinned to the checkpoint by a test). Two pictures agree by Σ min(pᵢ, qᵢ). Nothing is stored per entry, so older library files search with it unchanged. |
| Voice and block | `library/voice.rs` | `StyleVoice` (ceiling / target, by Style) and the `REFERENCE LOOKS` block the proposer reads, one line per reference, numbered against the images that went with it. |
| Settings | `library/settings.rs` | The optional RAW settings check: a finished photo names its RAW by file-stem prefix under the `--raw-root` folder; the RAW's sidecar is developed at the frame size (camera base look, lens profile and as-shot WB as on open; AI masks inert) and kept only within `MATCH_DE_MAX` = 11 mean ΔE76 of the finished photo. A kept `Settings` carries the non-neutral global controls as one `name=value` line, which the reference block prints under its reference; a develop whose manual layer changes the picture gives no line, since no one layer's numbers describe it. Re-checked only when a candidate sidecar changes. |
| Switches | `library/switches.rs` | The embed and describe switches as values (flag > environment > preference) and the model stamp. |

Three surfaces build it through the same `rebuild` call: `autoshade
library-build <dir>`, the web info panel (`POST /api/library-build`), and the
GUI's **AI panel › Reference library** (folder picker → background worker with
per-stage progress; no cancel, and a killed process leaves the previous file
intact). `autoshade library-search <photo>` prints what a develop would get —
the photo's light, the closest-scene entries with their scene and light scores
and floor verdicts, each hit's phrases, the fenced block, and the rationale
notes — through the pipeline's own helpers, with no paid call.

**In a develop** (`pipeline::produce_recipe`), the library is opened only when
the library guides it and Style is above 0 (`GradeRequest::library_style`). Every gap degrades to no references and says why in the
rationale: no library, an unusable file, the search switch off, a failed query,
or a search in which no finished photo shares this photo's scene and light.
The block goes behind `FENCE_STYLE_REFERENCE`; with the opt-in reference images
each loaded reference becomes the next image after the develop target, and one
that will not load goes as words while the others still go. The reviewers get
the first reference's phrases as the look summary (`library::look_summary`), so
a judge cannot punish a develop for following the library.

**Library or direction.** `pipeline::Guide` (user ruling 2026-10-14) picks ONE
aim per develop: `Library` sends no direction, `Direction` reads no library.
`Guide::resolve(explicit, direction)` is the one resolution the CLI
(`--guide`) and the web body (`guide`) share — unsaid, a direction picks
`Direction`; `library` beside a direction is refused — and the desktop app's
**Guided by** switch greys the side it did not choose. `produce_recipe` applies
it at the top, so the proposer, verifier and judge are never told two aims.

**ONE RAW/XMP pairing rule ([`src/xmp_pair.rs`](../src/xmp_pair.rs)).** The rule
used to be open-coded as `raw.with_extension("xmp")` at six sites — the
style-index pair scan and its sidecar read, `eval`'s pair scan, its per-photo
read and its resume hash, and the CLI's Lightroom import note — with two
consequences. Sidecars kept in a SEPARATE tree could not enter the index at
all; and `with_extension` writes a lowercase `.xmp`, which `Path::exists` folds
on Windows but not on macOS or Linux, so the same library produced different
pair counts on the Windows and Mac builds and said nothing about it.
`XmpPairing::find` is now the only definition: given the library root and an
optional `--xmp-dir`, it looks in the mirror of the library tree
(`<xmp-dir>/<relative folder>/<stem>.xmp`), then the flat mirror
(`<xmp-dir>/<stem>.xmp`), then beside the RAW, and it matches the EXTENSION
case-insensitively on every platform by LISTING the folder rather than probing
spellings. The STEM is matched exactly: every writer of a sidecar reproduces the
photograph's name byte for byte, and folding it would let one RAW claim
another's edit on a case-sensitive volume. Listings are memoised per folder, so
a 2,000-photograph library pays one `read_dir` per folder rather than per
photograph. The module is READ-ONLY by contract — nothing is ever written to a
path it returns — which is why the develop chain's own beside-the-RAW sites that
are also a WRITE target (`store::xmp_beside_target`, and `store::external_xmp`,
which must recognise this app's own export under the very name it was written
to) deliberately stay on the old spelling. An export's merge base is the file
it replaces, so it needs no pairing of its own; when the export states nothing
an untouched photo's would not (`xmp::export_is_neutral`), it says that the
settings in that file go back to neutral. The build now
also discloses the RAWs it could not pair (count, first ten stems), so "you
pointed me at the wrong folder" no longer reads as "you have edited 40
photographs".

### 4.7 Pixel retouch / heal (optional) — V2

A third, opt-in editing mode (`autoshade heal`, or the UI's **修图 · 去瑕疵** panel),
distinct from BOTH the parametric path (which never touches pixels) and the
generative path (which *synthesises* them). It does traditional **spot-healing**:
small defects (dust, sensor spots, blemishes, specks) are removed by sampling
SURROUNDING REAL pixels and blending them over the defect with a mean-corrected,
feathered patch (the "heal" vs "clone" distinction). By construction the engine
only ever copies / shifts / averages pixels that ALREADY exist — it never invents
content, so this stays *retouching, not generation* (the hard design constraint).

Targeting is hybrid: a vision model auto-detects small spots
([`detect_spots`](../src/retouch.rs), constrained by prompt + schema to small
spot-removals) and/or the user paints regions in the UI
([`plan_from_mask`](../src/retouch.rs) → connected components → circular targets);
both feed the deterministic [`heal_image`](../src/retouch.rs) engine. Donors are
auto-searched (the in-bounds neighbour whose surroundings best match the spot's
border) unless an explicit source offset is given; a spot so large that no donor
disk of its own size fits inside the frame is left untouched and COUNTED as
such (`HealReport::skipped`, and since 2026-09-24 one typed note in the report,
`HEAL_SKIPPED_NO_DONOR`, which the CLI prints, the GUI renders localized and
the web page reads through the rationale header — the `X-Heal-Skipped` header
and the GUI's own sentence were a second and a third channel for one fact), so
"healed N" never stands for "asked N". Output is a pixel master in
the delivery root (see below) — **non-XMP** (pixel edits don't serialise to ACR)
— and the develop
records it as its pixel source in `<store>/develops/<key>/pixels.json`, so every
later render, export and reopen applies the parametric recipe ON TOP of the
healed pixels instead of silently reverting to the untouched source. It runs on
the engine's own neutral develop for a RAW (a ≤2048px cap by default) or the
source thumbnailed to 2048px for a baked image — never the camera's baked
preview, so the healed master stays on the same tone chain as the canvas
develop; `--full-res` works at full resolution on either source type (slow).
A full-resolution heal is the largest allocation this process makes, so it
takes the same one-at-a-time admission slot (`lib::full_res_slot`) the local
server's full-resolution requests take: the ticket is process-wide, not the
server's private static, because two full-frame buffers on one machine is the
shape that runs it out of memory no matter which surface asked for them.

### 4.8 Look matching / reverse-fit (`match`) — V2

The inverse of the advisor path: given the same frame twice — the untouched
source and a *target rendition* of it (a `reimagine` output, an exported JPEG,
any finished reference of that shot) — solve for the `EditRecipe` that
reproduces the target through our own engine ([`src/fit.rs`](../src/fit.rs)).
No target pixels are copied: the answer is global sliders + curves and,
optionally, semantic region adjustments or native luminance- and
colour-range adjustments. It applies at full sensor resolution; classic XMP
carries the representable global controls, the native ranges, and the sky/land
zones — those ride out as Lightroom's own Select Sky mask
(`crs:MaskSubType="2"`, the land zone inverted), with Lightroom rebuilding its
own sky alpha from the component while the raster this engine renders from
stays ours (`MaskLossReason::AiMaskRecomputed` says so on every save). The
opt-in four-class region bitmaps, retained refined tiles and free-form field
masks stay engine-only with the named bitmap loss; native gradient tiles and
semantic bands export their complete composition. Deterministic and key-free.

The reverse fit's source is `src/fit.rs` and the files under `src/fit/`. Through
v1.6.5 the root was one file of 16,910 lines; it is now the module doc, the
imports, the `mod` declarations and a re-export of every moved item in the
visibility it had (no `fit::` path changed), and the code sits where its stage
sits: `budget.rs` (the strength-scaled budget, the veto policy, the white-balance
search, the global cast detector), `evidence.rs` (the evidence model: fit modes,
divergence, the luma and hue ranges, their aggregation and withholding, the
atmosphere white-balance pairing), `structure.rs` (structural divergence and the
pairing scale), `gates.rs` (the calibration constants: neutral misprediction,
the zoned vetoes' region share, the reported-confidence family),
`validity.rs` (the one control-validity law: the cells, their asks, the
per-class judge, the blind cells), `pairing.rs` (same-frame plausibility, the analysis pair, the report
type, correspondence, the shared population), `solve.rs` (the `fit_recipe` entry
points and the promoted solve), `joint.rs` (the joint objective: the
coordinate descent, the elimination, the base candidate), `atmosphere.rs`
(white balance and the atmosphere fit), `asks_curve.rs` (the law's brightness
asks as one master curve, v1.18.0), `hsl.rs` (the HSL stage), `report.rs` (the measured facts, the
composed report, re-scoring), `cast_outcome.rs` (the ship law and the control
catalogue), `tone.rs` (the paired robust tone solve, the
tone sliders, the residual tone curve), `curves.rs` (band statistics, residual
channel curves, their refinement on the finished frame), `hue_gates.rs` (the zoned solve's
unsupported-range vetoes and the per-pixel voucher), `pixels.rs` (pixel
statistics and the neutral-gate misprediction), `detail.rs` (the detail stage),
`look.rs` (look error and the calibration corpus) and `tests.rs` (the module's
own tests). The split moved code and did not edit it: beyond visibility and the
two lines of the one test that read the file as text, every non-blank line of
the old file lands once in the new ones.

**The joint objective (v1.18.0, RULING-1180-joint-r1/r2).** The global solve
has two parts. The stages ESTIMATE — the tone solve, the master curve, the
white balance, the saturation chase, the grade wheels, the detail, the mixer
and the cast curves each write their estimate, and their identification
knowledge (knot support, withheld ranges, band admission) shapes the start —
and ONE objective JUDGES: `F(x) = J*(render(x)) + FIT_QUANT · price(x)` over
every coordinate the stages estimated (`fit::joint`, `Coord::all`; `price` is
the controls off the base, each weighed by the share of the frame it reaches
— *The price is a control's reach* below), under
ONE constraint that only rejects (`Joint::admissible`, read on every candidate
render, each class of controls between its own two frames in the order the
stages compose them, 2026-11-07; since 2026-11-11 the class that refused the
last candidate is asked first of the next and a class's frame without it is
kept by the recipe it renders — the same verdict at less than its cost): the
control-validity law of
`fit::validity`. A class of controls may not leave any evidence cell worse,
on the axes it moves, than it found it. A cell is the set of source pixels
a class cannot act on separately: the partition source-luma bin × hue band
(17 × 8, plus a neutral band under chroma 0.06), merged along the axis the
class cannot tell apart (2026-11-09) — the tone on the 17 brightness ranges,
the white balance on the nine hue bands, the chroma dials on hue band × the
grade wheels' three regions, the channel curves on the fine grid. A cell
stands on `EVIDENCE_MIN_SHARE` of the evidence mass and `SUPPORT_MIN_PIXELS`
pixels, and the units of a grid short of that are POOLED along brightness,
neighbours first, until the pool stands (2026-11-12): a population spread
thin over brightness — a grey ramp that is an eighth of the frame and 0.8 %
of it in each of fifteen ranges — had no cell on the fine grid, and the
channel curves stained it unheard. A cell's ASK is the weighted median of
target − before over its paired pixels, or the quantile-matched change
between the before and target populations where the frame does not pair
(a population ask stands for the cell only where the members that have one
carry the majority of its readable weight, 2026-11-12), with a standard
error; its MOVE
is the class's own work on the cell; "worse" is `|move − ask| > |ask| + se`.
The tone is read on brightness (ln linear luma), the white balance on its
two log-gain axes, the chroma dials and the channel curves on brightness and
the sRGB chroma as a Cartesian vector at the hue. A cell no evidence speaks for on a class's axes that
the class moves anyway is BLIND: refused under `VetoPolicy::Withhold`,
disclosed under `Disclose` (`FIT_NOTE_VETO_DISCLOSED`, the report capped).
A population ask speaks for where a brightness range sits, not for its
contrast (2026-11-13): the tone is also read on what its SHAPE — the
contrast, the four range sliders, the master curve — does to a range a
population asks, as the slope of the members' display luma on the candidate
against their display luma on the candidate without the shape, its exposure
kept (`validity::Cells::stretched`, `solve::without_tone_shape`). Above 1 by
more than its error the range is STRETCHED: refused and disclosed as the
blind cells are, marked `(contrast)` in the note. Rank matching maps a flat
sky's dense ranks onto a painted cloud deck's spread ones at a slope that is
the ratio of the two densities, and a curve that follows it amplifies the
flat sky's own ripple. A range that pairs is not read (its pixels' own
distance reads its contrast in J*), and compressing a range is not read.
The asks' own curve is built inside that reading: under `Withhold` no segment
at a range a population asks rises steeper than 1 (J155, below).
A start the law refuses is not emptied: the refused class is both
RE-ESTIMATED from the law's own asks — its coordinates descend on the ask
misfit `Σ mass · |move − ask|²` (`validity::Cells::asks` / `misfit`,
`Joint::ask_fit`) — and SCALED toward the base to the largest fraction the
law admits (six bisections), and the repair keeps the one that reads the
lower J* (`Joint::class_repairs`, 2026-11-12; until then the re-estimate
was kept wherever it was admitted, unread, and a stage's tone refused by
less than one output code was replaced by an estimate that read several
times worse); the report names the class and the fraction kept
(`FIT_NOTE_SEED_SCALED`). Scaling alone kept the stages' shape, and a shape
refused on direction in one cell stayed refused at every fraction
(2026-11-08): there the re-estimate reads the better look and is kept. The law replaces, as
code, the luma and hue unsupported-range vetoes of the global solve, the
white balance's foreign-hue and rotation gates and its 2026-11-01
shared-component rule, and the four cast gates (ratio, foreign hue, rotation,
fan): each had been one consequence of it, read on one class with numbers
of its own. J* is the per-pixel colour distance
to the target and nothing else (`fit::look`, 2026-11-07): the
presence-weighted mean CIE76 between the two sides' pixels where they pair,
the quantile-matched Lab distance where they do not — a paired population
weighed by its pairing's RELIABILITY, the Pearson ρ² of L* between base and
target over its paired pixels (`look::pairing_reliability`, 2026-11-08: a
loosely paired population, the texture re-synthesised and the layout kept,
is read as partly unpaired, because its per-pixel optimum is the squeezed
conditional mean) — in the unit 1 dE76 =
0.0075. Hue and structure are constraints, not terms — the validity law and the D
thresholds reject, they do not score — because the earlier form (the pixels
pooled at 2 px, a band colour offset and a structural divergence scored
beside the distance) preferred, on two finished pairs, the frame the plain
distance and the eye both put farther from the target. A deterministic descent moves the
free coordinates TOGETHER along the finite-difference gradient of J* at step
multipliers 8/4/2/1 (`Joint::descend`: a step is accepted on lower F under
the law, a class the law refuses leaves the direction once, a dof refusal
retries on the coordinates already off the base — a single coordinate's step
was never admissible where exposure and contrast had to move together), a
coordinate polish follows at 2/1 (`Joint::polish`); the
self-consistency law is read whole (`Joint::eliminate`: a control's absence
is the recipe with it at the base and pinned, re-polished at the quantum, and
the control is dropped when the absence is no worse on F — the four band
sliders may keep by R22's band clause); and the base recipe is a candidate
with no degrees of freedom, shipping when the solve is no better on F (the
detail exemption aside, `only_detail_and_quantized_companions`, which reads
every coordinate the joint solves). Atmosphere mode runs the same solver on
the same per-pixel ruler (its structure-blind model keeps the frame's pairing
since 2026-11-07, scoped to the shared-content population where a field is
readable; blindness is estimation support, not the score) with the
channel curves, the grade wheels and
vibrance pinned (`Coord::atmosphere_pinned`). Nothing is judged twice on two
rulers: the per-stage give-backs this section records below — the saturation
and mixer shrink loops, the mixer's per-round give-back, the band-hue and
grade vouched-share searches, the white balance's cell verdict and share
search, the stage and terminal do-no-harm, the cast projection search and
the cast→WB hand-off walk, the zoned pass's second
do-no-harm read, and the global solve's own gates (the luma and hue
unsupported-range vetoes, the white balance's foreign-hue and rotation gates
and its shared-component rule, the four cast gates — the one validity law
reads what each of them read) — are retired, and the passages describing them stand as the
record of the questions they answered and the measurements that answered
them. What survives of each is its question, now asked of F: a move the cells
refuse is inadmissible, a control that does not buy its own rounding is
dropped, a base that is no worse ships. The zoned pass admits a local
correction by R19's `ships_local` at k = 1 and, after the boundary gate sets
the strength that ships, by the same law at that strength
(`AcceptedZone::still_accepted`). J* is read on every candidate with the
target's side prepared once per solve (`look::TargetLook`,
`structure::TargetSide`): the same sums in the same order, so a prepared read
is the unprepared read bit for bit, and the solve's trace line prints its
render count and where the seconds went.

**The price is a control's reach, and a class is also heard alone (v1.18.0,
2026-11-10).** `FIT_QUANT` is the rounding of a per-pixel mean over the frame,
so a control that reaches a share `s` of the frame can round — and can earn —
only on that share: read on the frame its quantum is `s · FIT_QUANT`
(`joint::Reach`, read once per solve on the base render: a mixer band's reach
is the engine's own partition weight times the chroma gate's fade,
`render::hsl_band_reach`; a wheel's is its grade region's weight; a
population under `EVIDENCE_MIN_SHARE` is priced at that share, so no control
is free; the frame-wide controls reach the whole frame and cost one quantum
as before; `dof` stays a reading). At one whole quantum a band that reaches
4 % of the frame could never buy its place — a +20 band hue the fit itself
had rendered read 0.0008 at the base and shipped nothing — and for the same
reason the "already matched" early return reads every priced population on
its own pixels (`solve::priced_populations_matched`) and the terminal
full-size re-read charges the finished recipe its global controls' price by
reach, capped at one quantum (`joint::terminal_price`), and asks each
reach-priced control again of the frame that ships
(`joint::confirm_at_export`). The stages run in
sequence, each on the frame the ones before it left, so a target that ONE
class explains reaches the joint solve as a start every earlier stage has
already spent on (a white balance the fit itself had rendered entered at 17
controls, and the solve kept the wheels and band dials that rationalised
them and dropped the temperature). `solve::alone_check` therefore proposes
each class ALONE from the base and repairs it into the law; a start that
already reads a lower F, or a lower J*, than the whole solve FINISHED on is a
basin the sequence never visited, the solve is run again from the best such
start with every coordinate free, and the lower finished F ships. The zoned
pass asks the same of its zones (`fit_zoned::entry::zone_alone_check`): the
two semantic zones attached alone on the base — no bands, field, tiles, free
masks or detail — and only where that already reads a lower frame J* than
the finished recipe is the zoned fit run again in full with the global
controls held at the base, shipping when the frame reads no worse (a tie
goes to the smaller domain; note `ZONE_ALONE_SHIPPED`). Three mechanics of
the solver were set right beside it. An ABSENCE is read inside the law
(`Joint::absence_at`): the rest of a point was solved with the control, so the
point without it can be one the law refuses, and the elimination used to
read such an absence as it stood and could ship it. It is scaled into the
law first — each refused class toward the base, to the largest fraction its
own verdict admits, with no re-estimation — and priced there as it stands;
one that is kept is settled at the quantum before the next control is read
against it. (Re-estimating every refused absence as a start is re-estimated
cost one solve per control off the base: a pair entering the elimination
with 21 controls did not end its fit.) A class's repair
bisects on the class's OWN verdict (`Joint::refused_on`; `Joint::refusal`
names the first refused class in the stages' order, and read by another
class's bisection it made the tone and the white balance walk each other
down to the base on the night RAW pair, whose global solve shipped nothing),
and a start still refused when the rounds end is scaled WHOLE toward the base
to the largest fraction the law admits. And the Atmosphere stage's tone has
three carriers, each solved from its own start with the lower FINISHED F
shipping (`fit::atmosphere`, the alone check's law): the exposure with the
stage's quantile knots; the knots alone, no exposure, offered wherever the
stage's exposure is off the base — an exposure that pushes a withheld range
near white into clipping cannot be undone by any knot inside the slope
budget; and the law's own asks as a curve (J142, below). On a
shared-content population the evidence model is built on the
correspondence-remapped pair by the frame model's own construction and
scoped by membership (`evidence::shared_content_pairing`): one model judges
J*, the law's cells, the white balance's pair weight and the report, and
under an identity field it is the frame's model field for field — a
restriction that drops nothing moves nothing
(`a_field_that_drops_nothing_moves_nothing`, which read a saturation of 27.6
against 29.9 while the estimation weights were multiplied in twice).

**The solve's readings that do not depend on each other are taken side by
side (v1.18.1).** Every reading of the solve — a render, J* on it, the law's
verdict between it and its leave-one-class-out frames — is a function of the
shared context and one recipe, and until v1.18.1 the solve took them one
after another on one thread: the released program kept two to three
processors busy through a fit. Since v1.18.1 whatever the next steps will ask
for is read by solves of their own over the shared context, on the worker
pool, and USED in the order the one-after-the-other solve used it, so the
recipe, the controls set back and F are the same bit for bit:

- the six alone starts are proposed and repaired beside the sequence's own
  solve (`solve::alone_starts`), and the Atmosphere stage's carriers are
  solved beside each other and folded in their order;
- `Joint::direction` reads each coordinate's finite-difference probe, its
  doubling included, by a solve of its own, and keeps the coordinates' order;
- the descent reads a step and its halvings ahead of the backtracking that
  walks them, and the next steps of a walk (two, then four, … up to
  `SolveCtx::candidates_ahead`); the polish reads the next trials of a pass
  (`Joint::look_ahead`). `Joint::eval`, `Joint::admissible` and
  `Joint::refusal` find by the recipe what they would have read themselves;
- the elimination reads a pass's absences together (`Joint::absences_at`);
  an absence read on the state as it stands is held for the pass after a
  drop instead of being read again; and after a drop the next controls are
  read one, then two, then four at a time, up to `SolveCtx::read_ahead` —
  what was read on a state that then moved is thrown away;
- the grade stage reads its 180 hues side by side (`grade::solve_wheel`) and
  takes the least remainder in the hues' order, a tie the earlier hue's.

What is read ahead and never asked for is discarded, so the render count on
the trace line counts every render TAKEN and differs between the two orders;
the tests compare what ships. `AUTOSHADE_FIT_SERIAL` in the environment keeps
the one-after-the-other order (nothing read ahead, nothing held), which is
how the equality is shown on a pair. Work handed to a pool thread enters the
calling thread's panic containment (`panic_guard::Carried`): a panic inside a
solve is handed back to the guarded thread and stays the fit's own failure —
without it the application's hook would read it, on the pool's thread, as
fatal. Three tests read a solve both ways at several widths
(`the_elimination_read_side_by_side_is_the_elimination_read_in_turn`, which
also compares every verdict with the reading it was given on;
`a_solve_read_side_by_side_is_the_solve_read_in_turn`;
`a_fit_solved_side_by_side_is_the_fit_solved_one_after_the_other`), and a
fourth that what is read ahead is found by the recipe it was read for, in
whatever order it is asked for
(`a_reading_taken_ahead_is_the_asked_candidates_own`). With
`AUTOSHADE_FIT_TRACE` the fit prints each stage's seconds, the alone starts'
and both solves' lines — the sequence's too, which until v1.18.1 went
unprinted where the solve from an alone start shipped — each phase with its
renders and its seconds.

**The tone's third carrier is the law's own asks; a frame nothing pairs on
has no withheld range (J142, v1.18.0).** With the colour field off the pair
whose target is a different photograph (J141), what was left was its global
fit, and it had barely moved: the stage proposed an exposure with three
quantile knots, or the knots alone, and neither shape can say what that pair
asks — its ground far down, its brightest ranges nothing. A bounded point
only scales its shape, so each was scaled back until the one range it
overran was admitted (finished J* 0.15871 and 0.12427 from a start at
0.16549). The law was not the cause: its asks, laid as knots, are admitted
on every cell. `fit::asks_curve::asks_tone_curve` builds that curve — the
tone class's asks read as G reads them on the frame the other classes leave
(`Cells::luma_asks`), one knot per brightness range at the range's display
level, moved by its ask in linear light, then projected by the ranges'
masses onto the curves that move no range past its ask or against it and
keep every slope, the end segments' included, inside the strength dial's
budget — at most 1, since J155 below, on a segment at a range a population
asks while the fit withholds (a convex set that holds the identity;
Dykstra's alternating
projections, stopped only when the iterate AND its correction steps are
still, then one forward pass through the knots' exact intervals so the two
promises do not rest on the sweeps having settled). Knots the line through
their neighbours passes within half a code of are dropped — the curve is
straight between knots, so they carry price and no shape — and the rest are
rounded to the nearest code. It is a START like the other two: repaired,
solved, and shipped on a lower finished F (until J152, below, it was solved
only where its repair already read a lower F or J* than the best finished
solve). And `withheld_identity_pins` makes no pin
where the structural model pairs no population
(`EvidenceModel::pairs_a_population`): a pin says "the paired reading of
this range is not trusted", and on such a frame the law itself reads every
range on the population's asks. Read on the round after it: the
different-photo pair finishes at J* 0.05961 on the asks' curve (whole-frame
ΔE 32.12; the last release 32.75, the round before 38.60), its ground at
dusk and its sky and sun where they were; on the six other fits that solve
in this mode the start is offered, repaired and not taken, and their
renders are byte-identical to the round before. No tuned constant is new:
half a code is the rounding's own resolution, and the sweep bound and its
settling threshold read no photograph. Pinned by
`the_asks_curve_is_the_model_s` (against a numpy model of the same
projection), the 200-case property test
`no_range_is_moved_past_its_ask_or_against_it_and_every_slope_is_in_the_budget`,
`a_frame_nothing_pairs_on_has_no_withheld_range` and
`two_photographs_tone_is_carried_by_the_asks`.

**Every carrier of the tone is solved (J152, v1.18.0).** The loop over the
other carriers solved one only where its REPAIRED start already read below
the best FINISHED solve, in F or in J* — a shortcut past the solve that
compared the two kinds of reading the paragraph above says cannot be
compared, in a fit where processing time is a reading and never a gate. What
a repair leaves is where the law's edge stopped the re-estimate, not what the
descent reaches from there. Round V14 hid it: on the different-photograph
pair the asks' start read J* 0.11685 after its repair beside a best of
0.12456, so it was solved, to 0.05855. Once the fit's plate kept the
light its base cuts (J151) the same repair stopped at 0.15385 beside a
best of 0.11687; the carrier was never solved and the pair shipped at
0.11687, its frame 34.23 from the target where the last release
reads 32.75 and the round before 31.70. Solved from the same start it
ends at 0.05834 and the frame reads 31.74. Each carrier is now
repaired and solved from its own start, and two are compared on finished F
only (`fit::atmosphere`). No constant is involved. Pinned by
`every_tone_carrier_is_solved_and_a_chroma_only_edit_ships_no_tone`: one
population of pixels laid out two ways, the target then developed at
Saturation +90, an edit with no tone in it — the stage's own start keeps an
exposure through its solve (finished F 0.07206), the asks' start reads worse
than that after its repair (F 0.11530) and, solved, drops the tone and ends
at F 0.05875 with chroma alone.

**The asks' curve states only what the law admits (J155, v1.18.0).** Until
2026-11-14 the asks' curve was built from the raw asks under the slope
budget alone and the law's contrast reading (above) judged it afterwards:
one ruler built the proposal and another judged it. Two neighbouring ranges
of a population whose asks differ ARE a contrast. On the withheld-top
fixture the checker sky's lower ranges ask down and its upper ranges up; the
curve followed them (189 to 182, 230 to 243: a slope of 1.49), the reading
refused it (contrast ×1.066 ± 0.027 on one range) and the repair scaled the
WHOLE tone toward the base, so the paired ground under that sky lost a
correction no reading had refused: the fixture read 0.0467 to 0.0405 where
the same curve had read 0.0094 before the reading existed, and the online
run turned red on it. Under `VetoPolicy::Withhold` a knot whose range's ask
is a population's is now HELD: no segment that touches it rises steeper
than 1 (`asks_curve::segment_caps`, a per-segment bound inside the same
projection), and a knot is dropped only where the chord that replaces its
two segments is no steeper than the least of their bounds (`chord_inside`),
so the promise holds exactly on the rounded curve. With every knot held
only the identity is left, and the start is still offered: the frame the
other classes leave, its tone absent, solved like any carrier. The hold
changes what the start states, never whether it is solved — withdrawn
there, as the rule first read, the pair of one population laid out two ways
shipped the stage's exposure of 0.11 for an edit with no tone in it
(`every_tone_carrier_is_solved_and_a_chroma_only_edit_ships_no_tone`, red
on the online run of that first reading). From strength
0.85 nothing is held and the curve is what it was. The fixture reads 0.0467
to 0.0141 with its sky within one code of where it stood (the pin of
2026-11-11 is 0.0155). No constant is new: the bound is the reading's own 1.
Pinned by `a_held_range_s_segments_rise_no_steeper_than_one` (against the
numpy model on held knots) and the 400-case
`a_held_range_keeps_its_slope_on_the_curve_that_ships`, each turned red by
a hand mutation of the line it reads; the fixture is
`tone_stage_keeps_withheld_luma_range_at_identity`.

**One inversion bit, one composition, and the zone picks one home.** This
engine spells a mask's polarity twice — `LocalAdjustment::inverted` (the GUI's
Invert checkbox, applied by the weight loop) and the geometry's own bit (a
radial's `flipped`, a brush group's or an AI mask's `MaskInverted`, applied
inside `mask_weight`). `LocalAdjustment::net_inverted` is the ONE place they
meet, and everything that must agree about which half of a mask is covered
reads it: `xmp::lr_net_inverted` (so `ai_mask_xml` and `brush_mask_xml` write
the NET as the component's `crs:MaskInverted`, never the raw geometry bit),
and the GUI's `draw_mask_overlay`. The land zone sets
the correction's flag and leaves the component's at `false`
(`src/fit_zoned/attach.rs`'s `land_attachment`); Lightroom has only the component, so the
sidecar carries the net there, and re-importing our own file lands the bit in
the OTHER home with the net unchanged — which is why the round trip renders
byte-identically
(`fit_zoned::a_zone_survives_the_sidecar_round_trip_byte_for_byte`). Two
defects closed with it: the AI arm of `mask_weight` read no inversion at all,
so every Lightroom sky mask the photographer had inverted rendered over the
sky they excluded; and the writer wrote the geometry's raw bit, so an Invert
ticked on a brush or AI mask never reached the sidecar.

**The source frame is one function** (R33 §A, v1.3.0):
`pipeline::fit_source` — the base develop of the RAW at
`FIT_SOURCE_EDGE = 2048` under its calibration's camera profile (a neutral
develop until v1.17.0) plus the per-photo calibration recipe — and both
entry points, `main.rs`'s `match` and the GUI's `start_fit` worker, call it.
Since v1.18.0 that develop is the export's own (`render::source_plate`,
above), and a baked source (a JPEG or PNG, what Normal mode fits) has no
sensor frame: `fit_source` reads it on its own pixels under the calibration
its saved develop carries, the CLI's baked arm, which `match_source`'s last
arm calls.
The CLI used to take the camera's embedded JPEG preview when one existed, and
the two frames read differently enough to choose different solvers: on the
desert-dusk reference pair the embedded rendition measures D = 0.361 and buys
the bounded Atmosphere path, the neutral develop of the same sensor frame
measures D = 0.275 and earns the full solve. That divergence between the two
front ends was the defect; one function is the cure, pinned both by a
source-text test that neither entry may reach the frame another way and by a
fixture test on the geometry.

**The target's geometry is measured, and the pair lives in the sensor frame**
(v1.16.0). `fit_source` is a base develop, which runs no geometry stage, while
five of the six calibration targets were exported from Lightroom with the lens
profile on: every pixel pair was off by the distortion (top-centre 5 px, corners
10 px at 1000 px), and the fit read the misalignment as content — cloud edges
that "moved", refusers along building edges, a structural divergence of 0.205 on
a frame whose aligned reading is 0.095. `pipeline::fit_target` now measures the
target before anything is paired: six-patch phase correlation against the source
as shot and as the profile corrects it, the winner leading by
`GEOMETRY_WIN_RATIO` (2×) and `GEOMETRY_WIN_MARGIN` (0.10). A corrected target is
resampled once into the sensor frame through the engine's own inverse map
(`render::corrected_to_sensor_frame`, the `MaskUnwarp` arithmetic), and the
sensor pixels outside its field — about 3 % on the calibration photos — carry a
presence of 0 in the target's alpha (`fit::presence_of`) that runs through one
mechanism: the evidence model's frame membership, every zone's pair weights, the
structure readers, the seam samplers and the segmentation vote. An uncorrected
target (`TargetGeometry::AsShot`) is paired as it stands and the recipe's
distortion and CA switches go off, so the render keeps the geometry the target
was exported with; an undecided reading leaves the profile as it was and says so
(`TARGET_GEOMETRY_*` rationale notes) — since v1.18.0 with the source in the
frame that profile renders, below. Masks and recipes stay in the sensor frame;
only the comparison moved. Both entry points call `fit_target` after `fit_source`,
and `apply <raw> <sidecar.xmp>` stamps the same `fresh_lens_profile_for_sidecar`
the desktop app stamps, so one sidecar renders one geometry everywhere. On the
calibration pairs the look error after the fit fell to 0.009 / 0.006 / 0.011 /
0.013 from 0.023 / 0.025 / 0.034 / 0.035; the pair exported without the profile
and the two generated references read undecided and render the same pixels.

**…and since v1.17.0 the pair lives in the target's frame, not the sensor
frame.** `fit_source` is the base develop in the sensor frame; when the probe
finds the target exported with the profile on, the engine's own geometry
stage moves the source into the corrected frame, and the fit pairs the
corrected target as it stands: the target is never resampled and carries no
absent ring. The fit's zone rasters are drawn in the source's frame and
marked (above), so neither the target nor a mask is mapped from one frame
into the other on the way; `render::corrected_to_sensor_frame` is left to the
GUI's segmentation, depth and face helpers, which draw on the sensor frame.

**…and an undecided target is paired in the frame the recipe ships
(v1.18.0).** Until then `TargetGeometry::Ambiguous` paired the target with
the source as it stood while the recipe went on drawing the profile, so
every candidate was read in one frame and exported in the other. On the
night pair from its master — nothing in its repainted sky aligns either way,
0.02 against 0.03 — the export's sky rows sat half an analysis pixel off the
rows the solve had matched, and the horizon glow, up to 0.85 L\* a row
there, read 0.3–0.8 L\* dark against a target the solve's own frame matched.
The profile is still left as it was (which frame the target is really in
stays unknown, and the note says so); the source is moved into the frame
that profile renders by the engine's own geometry stage, as for a corrected
target, so the fit judges the frame it ships.

The objective reads **per pixel where the two frames correspond and by
distribution where they do not** (v1.18.0, `fit::look_err_with_evidence`).
Where the evidence model pairs a pixel, it reads the CIE76 distance between
the two sides' σ = 2 px local means (`PAIRED_POOL_SIGMA`, the pool the
structural instrument already reads its gradients at), a pixel-level reading
that grain and sharpening do not move; where it does not — a repainted or
generated region, whose pixels are not aligned with the source — it reads
the distance between the two Lab distributions, √(T_L² + T_a² + T_b²)/100
over 21 clamped quantiles per channel, in the same units, so a uniform offset
of d ΔE reads d/100 either way. The look error is
`0.75·[p·E_paired + (1 − p)·E_dist] + 0.15·H_ab·w + 0.10·S`, `p` the paired
share; `H_ab` is the worst qualifying band's mean a\*b\* offset in units of
the target band's own chroma (a 60° rotation is a chord of length one, so the
old hue term's saturation carries over), `S` the structural divergence under
its tie rule — two luma values within one output code are a tie, charged by
the fraction of a code that separates them, never as a whole rank step, so a
clipped sky or a crushed shadow is not read as scrambled. Every term weighs a
pixel by its presence (its membership, 1 for a present pixel), never by the
evidence model's estimation weights, which only drive the solves. Who pairs
is decided by the finest mode that was read, both ways: an Atmosphere zone's
pixels never pair, even in a Full frame, and a Full zone's pixels pair by
its own model, even in an Atmosphere frame. `S` is read only where the
question is structure — mode, evidence and the comparisons of two global
solves; a local correction's do-no-harm reads `E_paired + H_ab`
(`LookTerms::local`), its seams the boundary and ramp rulers. The solves
themselves stay distribution-level (CDF matching, mean-chroma ratio): only
the judging moved. Until v1.18.0 the objective was
`0.55·T + 0.20·C + 0.15·H + 0.10·S` in display sRGB, a frame-level
distribution distance that could not credit a local correction for moving
its own pixels and in which a night sky's brightness outweighed its colour
many times over. A rank/gradient/pyramid structural-divergence reading
still selects the global policy before any CDF solve.

**One law decides what ships** (v1.18.0). Every stage-vs-absence decision is
`fit::ships`: a stage ships only when its gain over its absence is at least
`FIT_QUANT`; a smaller gain is no difference and goes to the simpler recipe,
a loss of any size refuses, so the stages' allowances cannot add up.
`FIT_QUANT` is measured, not chosen: an identical pair with every stored
control displaced by half its storage step, read through the fit's own
preview on the per-pixel ruler, worst of four corpus pairs 0.001832, hence
1.9e-3 (2.3e-3 from 0.002250 while J* pooled the pixels at σ 2 and scored a
hue and a structural term beside the distance; 1.8e-3 from 0.001786 on the
estimation weights); the nine bare
1e-4 margins, the tone rulers', the bands' end state and the zones' frame
allowance all read it, and since J146 the colour field's per-zone guard does
too. A LOCAL correction (zone, tile, free mask, band set,
range set, zone tint) ships when it earns `FIT_QUANT` on its own population —
the objective over the region's own present pixels and its own worst band —
and the frame is a guard that may not rise by more than `FIT_QUANT`
(`fit::ships_local`): read on the frame, a region's gain is divided by its
share, and a tile covering 6 % of the frame was asked for seventeen times
the margin on its own pixels. After every joint solve, and once more on the
finished recipe, each control off its base is set back in order of smallest
effect and stays there when its loss is under `FIT_QUANT`
(`eliminate_unearned`, note `FIT_NOTE_UNEARNED`); on the finished recipe a
tone slider that does not earn on the frame may earn on the one L\* band its
own response weighs most, fixed before any error is read
(`look::LumaBands::acting_band`, the frame a guard) — contrast, exposure and
the tone curve act on the frame and earn there. The finished recipe and the
calibration-only base are then each rendered once as the export renders
them, at full size and then resampled, and read on the frame's evidence; the
recipe ships only when it ships against the base there
(`pipeline::reread_at_full_size`, notes `FIT_TERMINAL_FULL_SIZE` /
`FIT_TERMINAL_FULL_SIZE_BASE`), because the search previews on a plate
clamped where the export clamps and clamp-then-average differs from
average-then-clamp wherever a window holds clipped and unclipped pixels —
0.0032 to 0.0214 of look error on the corpus's finished recipes, past
`FIT_QUANT`. A control priced by its reach is confirmed on that frame too
(v1.18.0, `joint::confirm_at_export`, note `FIT_TERMINAL_UNEARNED`): the
search keeps it for less than `FIT_QUANT` of the frame's J*, which is inside
the distance between the preview and the export, so each mixer band and
regional grade wheel off its base is read against its own absence as the
export renders both — on F at the control's price, the smallest absence
first, every other control read again after a drop — and one that does not
earn its price there is set back, the report's mixer and grade sentences
restated from the recipe that ships. On the gate's exposure case (−0.4 EV
on a corpus RAW) the solve finished on the exposure with Aqua saturation
+0.7, 0.00618 on the preview with the band priced at 0.042 of a quantum;
the export of that recipe read 0.00005 and the exposure alone reads 0.00000
there, so the band is set back and the exposure ships alone. A note
describes what ships: the cast, hand-off and zone
sentences are derived from the finished recipe, and a shrunk zone's
vouched-colour notes are withdrawn when the shrink refuses it. The
self-consistency gate ([`src/fit/self_consistency.rs`](../src/fit/self_consistency.rs),
[`src/fit_zoned/self_consistency.rs`](../src/fit_zoned/self_consistency.rs))
renders a corpus RAW with one control set to a known value, takes the render
as the target and asks the fit to find it again from the straight
conversion: the control must come back with its sign and at least half its
size, nothing else may move, and the finished frame must land within
`FIT_QUANT`; the same file checks that an untouched recipe reads as identical
to its own export. No case is `#[ignore]`d at v1.18.0; an `#[ignore]` on one
is the record of an open defect.

**Two scales, both read, both disclosed** (R33 §B). `divergence_pair_for`
builds the 384×256 raster once and takes two readings off it: the existing
`structure_divergence`, and `structure_divergence_coarse`, the same statistic
after a separable Gaussian low-pass at σ = `ANALYZE_EDGE / COARSE_SIGMA_DIVISOR`
(8 px at 384; the taps are renormalised at the border, as the band blurs
inside `structure_divergence` are too since v1.18.0 — each a normalised
masked blur, blur(m·x) / blur(m), so a pixel the reading's mask leaves out
contributes nothing at any scale, and each band reads max(E, f) against a
floor f derived from the ranks' own 1024-bin rounding carried through that
band's filter — so the coarse pass cannot inject a shared vignette). The pair reports a `PairingScale` — `Pixel` when the FINE reading is
under `DIVERGENCE_GLOBAL`, else `Cell` — and both numbers reach the CLI line,
the GUI status line and the rationale.

The coarse reading was added to test a hypothesis and REFUTED it, which is why
the mode line did not move to it. The hypothesis was that a repaint leaves the
LAYOUT intact, so a low-passed reading would be more forgiving and could
license the full control set on a pair whose texture was replaced. Measured on
the reference pair it is the opposite at every scope — frame 0.275 fine /
0.609 coarse, sky zone 0.620 / 0.959, land zone 0.271 / 0.546, 3×3 spatial
support 0.585 / 0.454, 12×8 cell support 0.417 / 0.413 — because the luma is
rank-equalised against each image's OWN histogram: removing the shared fine
texture does not remove a common mode, it leaves exactly the regional luma the
repaint moved. So the mode line stays on the fine reading, `structural_survival`,
`spatial_evidence` and `local_support` were NOT switched to coarse, and the
coarse number is carried as a disclosed second scale. `the_coarse_reading_is_a_second_scale_not_a_more_forgiving_one`
pins the refutation so a future reader does not re-derive the hypothesis.

**One admission instrument, `fit_cells`** (R33 §C–§E). A `PairedCells` over the
same 12×8 grid `fit_field` uses answers ONE question: did this edit take the
frame's cell means toward the target's, or away from them? A cell mean over a
rectangle needs the two frames to show the same scene in the same place, not
the same pixels — which is what survives a repaint whose layout is intact and
whose texture is invented, and exactly where a per-pixel voucher is noise. It
can only LIFT a veto: it never estimates, never names a value, and an
abstention (no cell resolved) is never a vouch. Trust per cell is the frozen
evidence model's own `spatial_weights` averaged over the cell, not a second
divergence pass — the coarse reading was measured for this job first and
refused it (0.417 vs 0.413 at 12×8 is a wash, so a second 96-cell instrument
per admission would have moved the weights by 0.004).

Two stages consume it. **Full mode now has a white balance** (R33 §E):
`temperature_k` was assigned in exactly one function, on the Atmosphere branch,
so the commonest pair there is — the same frame regraded — could never be told
its light had changed and had to express the whole cast through saturation, the
mixer and three channel curves, which the hue gates then correctly refused. The
stage is `solve_white_balance`, extracted line for line and called by both
modes (Atmosphere unchanged), placed after tone and before saturation for the
reason the cast stage already gives about itself.

> Retired in v1.18.0: the white balance ships where the joint objective earns
> it, like every other control; the cell verdict, the share search and their
> three notes have no producer. What follows stands as the record.

What decided whether it SHIPPED
was the cells: the WB is solved from the population as before, rendered, and
returned to as-shot unless the target's own cell means vouch the render it
produced. Both outcomes are disclosed. Since 2026-10-21 a refusal on SIZE is
not a refusal on DIRECTION (R36 for the white balance, after the zone probes'
`vouched_share`): where `CellVouch::direction_agrees` holds and the full move
fails, the stage bisects the as-shot-to-solved path (Kelvin in log space,
tint linear, quantised as the solve quantises; `WB_VOUCH_SHRINK_STEPS` = 6
renders) and ships the largest share the same voucher admits AND that
carries size evidence — its diverged share at most half the full move's
(`WB_SHARE_SIZE_EVIDENCE`): cells still diverging at the share were not pushed
past their targets but away from them. Under `FIT_NOTE_WB_CELLS_VOUCHED_AT_SHARE`
the refused full verdict rides beside the shipped share's three shares
(`WbCellVerdict::shipped_at`). Measured on the seaside street: 0.883
converged / 0.105 diverged / 0.960 aligned along chromaticity — the diverging
tenth is the blue sky under a cast the sunlit walls asked for — and the
threshold alone shipped 0.969 of it at 0.097 diverged, an orange sky; the
size rule refuses it and the cast returns to as-shot.
Until v1.18.0 the tone stage and the residual curve stage each carried their
own do-no-harm (two solve facts and the notes `FIT_NOTE_TONE_WITHHELD_HARM` /
`FIT_NOTE_CURVE_WITHHELD_HARM`, retired producers): the sliders were rendered
against the untouched source and withheld where they read worse, the curve against the sliders alone
— on the TONAL term of the objective (`look::tonal_err_with_evidence`), the
term a tone move controls. Held to the whole objective, a correct luma move on
a muted frame with a vivid target was charged for the colour-mean drift the
later stages exist to correct (the land-and-sky toy: 0.1233 → 0.1240 on the
sliders alone, and its zones lost the global move they were solved beside).
Measured on the lantern street, in the objective of the day: the tone stage alone took the look error from
0.0595 to 0.0815 and its tonal term from 0.0468 to 0.0748 (+1.65 EV against a
darker target), the curve on top of the withheld sliders to 0.0837 against
the untouched source, and the terminal do-no-harm — the only
such check until then — returned the whole recipe to neutral, the cell-vouched
40000 K white balance included; with the stage checks the white balance and
the cast ship (0.0595 → 0.0532). Since v1.18.0 that question is the joint
objective's: no stage holds its own estimate to a ruler, and F reads the
finished render once. The same instrument reopens the mixer's
hardest case — a band the frozen evidence calls one-sided is admitted when it
is two-sided ON THE RENDER THE STAGE SOLVES FROM (the WB having corrected the
light first) AND the cells holding those members vouch the stages so far. That
is the anti-laundering rule kept, not dropped: an edit may not create its own
evidence unless the paired target says the created pixels went the right way.
Atmosphere passes no cells, deliberately.

The zone probes were measured for the same treatment and refused it in R33 —
`fit_zone_dials` solves `color_gains` from the zone's mask-weighted MEAN
moments, and a cell voucher restricted to the same mask reads cell MEANS over
the same pixels, so (the argument ran) the estimator's objective and the
voucher's measurement are one quantity. **R34 supersedes that**; see *The
region's cells vouch what its pixels cannot* below for what was wrong with it
and what replaced it. **Full** mode keeps four stages, in this
order: luminance-CDF tone matching (sampled
at the engine's own tone knots and least-squares solved against the engine's own
slider basis, with a ridge + penalised model-selection prior so numerically
equivalent but semantically ruinous slider combos lose); then saturation by
mean-chroma ratio, secant-refined through real renders and closed with a
do-no-harm check; then the per-band colour mixer, on the ACR bands admitted
by the same two-sided population gate the rest of the module reads, with
refusals typed and named. Where the pixels do not pair (Atmosphere mode)
`hsl.saturation` and `hsl.luminance` are solved from each band's own
population statistics (weighted mean chroma, weighted mean Rec.601 luma) and
no hue is solved; where they pair, the two amounts read the pairs too
(v1.18.0, *The mixer reads the pairs* below); since v1.17.0 `hsl.hue` is solved
on the paired pixels after the colour grade — each band's mass-weighted
median hue change read by brightness range, nothing where the band's ranges
ask opposite rotations,
the engine's own hue law on the band's pixels, the cells' admission and the
stage strength as the band's saturation and luminance obey them — because
the white balance that takes only the brightness-common change leaves the
per-hue part to the mixer, and a carrier must carry; it is judged
twice, once where it is fitted and once after the cast curves against its own
absence on the finished frame; then per-channel CDF residuals as red/green/blue curves,
judged by the validity law on the cells they move (v1.18.0; until then
through four vetoes — aggregate error, foreign hue, rotation, hue fan — each
a real-photo failure recorded at its const block). The curves are read off the finished frame's residual but the engine
applies them before the mixer, the grade, clarity / texture and saturation,
which scale what they deliver (the neon street's red knots arrived 1.17–1.63×
as far from the uncurved frame as they were set), so since v1.17.1 a fitted
cast has its loop closed on the finished frame
(`fit::curves::refine_curves_on_finished_frame`): the curves rendered where the
render applies them, one secant step per knot toward the target's quantile at
the share of the frame that knot governs, rounds while the look error still
improves by the finished-frame arbitration's own margin (1e-4) and at most
`DO_NO_HARM_MAX_ROUNDS`, the best round kept. Since v1.18.0 the refined
curves are the estimate the joint solve starts from, judged by the law on the
finished render like every other candidate.

**The mixer reads the pairs (v1.18.0).** Until then the mixer's saturation
and luminance were solved from each band's POPULATION even on a paired
frame, with a reach linearised on the finished frame (`1 + adj / 100` on
every member). A population answers for more than its band's amount: a hue
rotation re-populates the bands it moves pixels between, and members at the
top of the engine's saturation scale do not answer an increase at all. On
the self-consistency gate's seaside frame — a sky between the Aqua and the
Blue centres, seven tenths of it at full HSL saturation — a target made by
Blue hue +20 ALONE was proposed Aqua −33.4 / Blue +33.4 on saturation and
again on luminance beside the right rotation; the validity law set the
proposal aside, and the rotation went with it.
`fit::hsl::fit_band_amounts` solves the two amounts in the form the hue is
solved in. DEMAND: each paired pixel's own change of the quantity the axis
scales (chroma for saturation, HSL lightness for luminance), weighted by its
trust and by the weight the engine gives its hue in each of the two bands
that bracket it, binned by luma range, a range testifying its weighted
median. MOVE: a band's reach on a range is that range's weighted median of
what THE ENGINE does to those pixels when the band's amount moves — one
probe render per asking band — so pixels the control cannot move say nothing
about its amount. CONSENSUS: a band whose movable ranges ask opposite amounts
in force asks nothing (`wb_consensus`, the white balance's own rule). SOLVE:
the mass-weighted least squares over the combinations of bands the frame
MEASURES (`measured_least_squares`): two bands that share a population reach
its ranges in near proportion, so the equations fix one combination of the
two and say nothing of the other, and a combination that, taken to the
strength's whole band budget, moves the heard mass by less than half an
output code (`FRAME_ROUNDING`; every frame the fit reads is 8-bit) is left
where it stands — the minimum-norm answer, which the elimination then holds
against each band's absence. Solved as if it were measured, that combination
is fitted to the readings' rounding and comes out as the fan. Two
closed-loop rounds. The population solve (`fit_band_populations`) is
unchanged and is Atmosphere mode's only.

**The tone estimator follows the pairing scale** (R33 §D). `paired_correspondence`
returns the robust map's points only at `PairingScale::Pixel`; at cell scale
the population-quantile arm beside it in the same function is the honest
estimator, and returning the empty vec rather than a flag is what stops a
scale verdict from being applied to the map and forgotten by the knot-support
rule. Stated plainly: the Cell branch is NOT reachable through the shipped
solve today — with the mode line on the fine reading a Full solve is under
`DIVERGENCE_GLOBAL` by definition, and the only other route is an abstention a
384×256 all-ones raster cannot produce (`STRUCTURE_MIN_CORE_PX` is 100 against
~94 500 core pixels). It is written and unit-pinned anyway because the coupling
is the rule and the measurement behind it is real: on a pair whose texture was
re-synthesised the paired estimator reports 54 map points, rejects 0.1% of
them, and under-reads the map's contrast by 10%, while the quantile arm
recovers the same map to 0.3%.

**Lightroom-native composition and residual-earned bands** (R35, v1.3.0).
The writer and reader share the measured composition spelling: Add is
`MaskBlendMode=0 / MaskValue=1`, Subtract is `1 / 0`, and Intersect is
Subtract with `MaskInverted` complemented. A census of 174 sidecars, 399
correction groups and 102 composed groups verifies that syntax. It does not
measure Lightroom's alpha arithmetic on feathered intersections. The component
mode overrides a Brush/AI shape's carried blend; a plain Add retains a carried
zero value. Every radial component uses the base's aspect/rotation projection.
Only Bitmap extras retain `ComponentsFlattened` (displayed as “bitmap
components omitted”). AutoShade's namespaced editing metadata preserves zone
roles, the original inversion homes, and the ambiguous Subtract versus
Intersect-inverted editor choice; Adobe's own attributes carry the complete
spellable geometry. Whole-correction inversion distributes through the
component folds by De Morgan's laws.

A spatial tile is four intersecting half planes, with a Zero/Full separation
of `TILE_GRADIENT_RAMP = 0.5 / 2048`. Integer raster boundaries are retained
even at odd dimensions. Coverage is pinned against the old raster within one
code at every pixel and frozen evidence shares within 1e-4. Guided refinement
is compared at every alpha sample. Core/mass equality does not prove edge
identity. A changed raster first passes its ordinary estimator and boundary
gate; a native trial then repeats those gates using the frozen cell evidence.
The native trial's contour is built in the preview's own mask frame (R38,
`render::preview_mask_coverage`): the pixels every ruler judges come from
`develop_preview`, which evaluates a parametric geometry through
`MaskFrame::downstream`, and under the reference pair's lens profile that
edge sits three to four analysis pixels off the stored contour — a
stored-frame contour put the step ruler's feet on two lifted pixels, read a
27-code seam as 5 codes, and shipped a tile as a rectangle in the sky. The
zone regression check and the band rulers read their weights in the same
frame.
The carrier is then chosen by fidelity to the target, not by resemblance
between the two renders (R36, `native_carrier_fits`): the native tile ships
unless its residual on the hard cell's own population or its frame error is
worse than the refined raster's by more than `CARRIER_TIE` (1e-6), and a tie
goes to the carrier Lightroom can read. R35 had asked instead whether the two
actual 2048-edge renders differed by more than `ZONE_BOUNDARY_STEP_MAX` at any
channel/pixel, which kept a raster whose guided edge had never been asked
which edge fits the photo better; the raster is an intermediate, not the
truth. The tile's note prints the refinement delta, the rendered change and
both hard-cell residuals. These geometry tiles can be pasted and turned with
their components; any Bitmap component still belongs to its source photo.

After the single sky/land corrections and their horizon gate,
`fit_zoned::subzones` reads the zone's ROW PROFILE (and since v1.17.0 it does so
also when no single correction survived — none attached, the horizon gate
dropped them, or every one was refused after the shared shrink: the bands are
tried against the refused parent, `attach::finish_with_bands_only`; on the
night pair (measured during v1.17.0's development) both single zones were refused at k 0.137
and the bands, and the colour field a tile used to hand back, were never
tried) — the mask-weighted mean
signed Lab residual of every analysis row (`residual_models`). Signed a/b
matters: equal-strength warm and cool residuals have the same unsigned
deltaE. Two/three-band models are fitted to that profile: every ramp centre
on a 32-step grid of the zone's extent at every width of a geometric scale
(`SUBZONE_WIDTH_SCALES`), the band levels the least-squares answer for each
(`fit_levels`), requiring R2 > 0.50 and a difference between every adjacent
band above the zone's 0.02 floor expressed on Lab's 100-unit scale. Every
qualifying partition reaches the render gates;
R2 does not discard a weaker explanation whose native rendering may fare
better. Both candidate sizes use `attach_one_zone`, the parent's
PairingScale/correspondence, and the band's own population/cell probes. A
trial replaces the parent, never stacks on it. The whole trial must improve
the zone's mean deltaE by >0.02 and retain zone/frame do-no-harm. Where the
single zone shipped, the frame's do-no-harm is a REPLACEMENT's (v1.17.1): the
bands compete with a correction of the same region on the same finished
frame, so they may leave it worse than the single zone did by no more than the
finished-frame arbitration's own margin (1e-4 in v1.17.1, `FIT_QUANT` since
v1.18.0, when the band set also came to earn on the zone's own pixels with
the frame as a guard, `fit::ships_local`) — held only to the zone stage's
attachment tolerance (0.02) they had taken the zoned fixture's land zone
deltaE 9.57 → 6.40 and the finished frame 0.03535 → 0.03606, worse than the
single inverted zone they replaced. The bands-only exit, which has no single
zone to compare with, reads the zone tolerance, `FIT_QUANT` too since
v1.18.0. A band the model's breaks leave under the zone share floor is not a
zone: since v1.18.0, before a trial is solved, the smallest such band is
merged into its neighbour by removing the break it sits behind (into the
neighbour whose merged model leaves the lower residual on the zone's own
profile), the merged partition is held to the band model's own earning test,
and a partition already tried is not tried again. One shared
boundary-budget shrink covers every band break and the semantic horizon,
using the same frozen-rim measurement and zero-difference invariant as the
single-zone gate. After that, the complete set must not regress the
target-referenced band readings at EACH break and at the horizon — in luma,
the widest channel and Lab chroma, separately in every 12×8 evidence cell.
Since R37 both readings are CELL MEANS (`rim_cell_gaps`: the render's
transition band against the target's through the settled-sky transport;
`step_cell_gaps`: the cross-contour step against the target's — the
transported soft-rim bow is not that target gap, and has no samples at a hard
edge). Since v1.18.0 the contour step charges a trial only for the part of
each cell's gap that the mover's own residual at the inside foot explains,
`|clamp(a, min(0, g), max(0, g))|` (`cell_charged_gaps`): a mover on its
target is charged nothing beside a neighbour that is still off, an overshoot
its overshoot, and a mover beside a correct neighbour the whole gap as
before. Since v1.13.0 the set is held on average only: over the contour's
occupied evidence cells no component of either ruler may get farther from
the target by more than the one-code floor (`boundary_does_not_regress`,
`mean_regression`), because a visible seam is the boundary gate's to
catch and what is left to ask is whether the boundary as a whole ended up
closer to the target. Until then a cell also could not move away from the
target by more than the family's
own seam ceiling in luma or the widest channel — the largest step the
boundary gate lets any one crossing introduce, so a fidelity ruler that
refused less would refuse what the gate had just accepted as a seam — and
by no more than one just noticeable difference in chroma (2.3 ΔE*ab; Mahy,
Van Eycken & Oosterlinck 1994); on a night pair that per-cell veto refused
every sky band set the boundary gate had passed, for a few hundredths of
chroma in one or two contour cells while the contour's mean improved. Until R37 both readings were per-crossing 90th-percentile
ranks, which on a re-synthesised target rank its texture: on the reference
pair at 0.85 they read 24 codes of noise, and a band set that improved the
sky's deltaE 30.4 → 25.4 and every worst seam and target step was refused
for "regressing" one cell by that noise — at every strength since R35. The
cell means are texture-free, but a one-code per-cell tolerance was still a
Pareto demand on 288 entries per rim: it refused the same set (deltaE 30.1
→ 27.0, every maximum of both rulers better) for 1.3 ΔE of chroma in one
horizon-band cell and 1.2 codes of luma in one contour cell, read through
the verdict's own disclosure (`worst cell regression band
+0.01332@rim0/cell46/chroma, contour +0.00481@rim0/cell55/luma`,
2026-09-11), which now prints each ruler's mean beside its worst cell. The
compact disclosure still prints the worst cell, but since v1.13.0 the
verdict reads the mean (`the_boundary_is_judged_on_its_mean_not_its_worst_cell`).
`a_target_referenced_cell_gap_reads_the_band_shape_not_the_texture` pins
that a three-code checkerboard twin of the target reads under a code while a
four-code band reads at least three. Rejected trials restore the recipe and
notes; the single outcome note is the only change when no split ships. An
accepted trial replaces the single zone's account as well as its correction
(v1.17.1, `drop_replaced_zone_notes`): every note the single zone wrote under
its own label before the bands were tried — its divergence reading, its robust
down-weighting, its quality verdict, "correction attached" — leaves the notes
and the persisted rationale together, so neither claims a correction the
recipe no longer carries and the quality gate counts no verdict for a mask
that does not ship; the bands' notes carry their band labels and every other
zone keeps its own. The account follows the controls, though (v1.18.0): when a
band of the accepted set keeps the zone's correction
(`ZONE_BAND_KEEPS_PARENT`, next paragraph), the recipe still carries that
correction on the band's pixels, so the zone's notes stay as that band's
account — its own sentences went with the controls it lost.

**A band is read against the zone's correction on its own pixels
(v1.18.0).** A band that REPLACES part of a zone competes with the zone's own
correction there: that correction is the band's absence, not "no
correction". A band that does not bring its own pixels closer by `FIT_QUANT`
than the zone's correction leaves them keeps the zone's controls — the
geometry stays, the difference goes (`ZONE_BAND_KEEPS_PARENT`) — and the set
ships on the bands that do earn; the zone's whole population and the frame
are guards, and neither may rise by more than `FIT_QUANT`
(`fit_zoned::subzones::replace_zone_with`). Until then the set was read as
one on the parent's whole population: on the night pair the sky's upper band
(0.72 of the frame) solved a colour of its own that read 0.061 on its pixels
against the zone's 0.058, the foot band (0.08) gained 0.009 on its own, and
the whole-sky distribution reading — which cannot say where in the sky a
tone belongs — refused all seven trials.

Replacement shrink uses the same boundary gate and bisection, but its zero
baseline retains the accepted parent's controls on each band's geometry.
Shrinking absolute controls toward zero would erase the parent's accepted
tone along with the new colour differences. The parent is never stacked
underneath. The bands' actual zero render anchors the differential gate;
final target-step and do-no-harm checks still compare against the original
single correction, so overlap equivalence is measured, not assumed.

Band geometry is Select Sky (inverted in the base for land) intersected with
one or two shared ramps. A ramp's centre and width are read off the target's
own profile (2026-10-20): the rule used to bin the profile into eight
equal-mass steps and try a preset ladder of widths at the largest jumps, and
on a night sky whose residual is one continuous gradient to the horizon,
whichever width the gates kept painted a line where its ramp ended. Ramps
that would cross are not a partition; at most `SUBZONE_MODELS_PER_COUNT` (3)
distinct partitions per band count reach the render gates, fewer bands first
and higher R2 next (R35 had walked sixteen six-point steps for every
qualifying model: 95 + 106 trials on the reference pair, all refused, and a
zoned match took 17 min where it had taken 1 min 35 s). Beside the measured
ramps, and outside their quota, ONE model's ramp is the zone's own profile
(`shaped_model`): the row residual smoothed over a thirty-second of the
zone's height, projected onto the direction it moves between the zone's two
ends and scaled to 0..1, rendered as a `MaskGeometry::Shaped` gradient — a
linear gradient on the zone's extent whose falloff is that table rather than
the linear falloff law. It exists because the horizon glow of a night sky rises
like an exponential over the lowest sixth of the sky and no S-shaped ramp
fits that without a visible band where the two shapes part (±1.5 L* on the
reference pair); it leaves for XMP as a plain gradient on the same handles.
A band's controls are solved on the population its ramp reaches and are
delivered through the ramp again, so a ramp still rising at the zone's edge
ships under its level; each band is therefore stretched from the parent's
controls to the factor whose render leaves the zone's deltaE smallest
(`level_the_ramp_needs`, golden section up to the open-loop bound
`full_coverage_factor`). A trial whose ramps are steeper than the target's
own profile by more than one just noticeable difference is refused
(`ramp_excess`, `RAMP_JND`): the Lab step per 2 % of height, read row pair
by row pair over the settled zone, may exceed the target's by at most 2.3.
The trials' control render (the recipe without its parent) is rendered once
per zone rather than once per trial. Every width owes the same boundary and
do-no-harm gates.
The renderer's measured linear feather is asymmetric, so a new optional
component inversion bit complements the SAME ramp; reversing handles would
not sum to one. Adjacent bands sum to one, within coverage quantization, using
the measured eased profile. False is omitted from JSON, preserving older
recipe bytes; older readers fail loudly only when true is present. SCHEMA_ERA
did not change for it: it counts `crs:` control sets, and this adds no key. The warm/cool
fixture requires accepted bands to replace the single correction and improve
its measured deltaE; a uniform recolour earns no split. The terminal colour field is unchanged and receives the accepted mask
stack, so it fits only the remainder. Native geometry adds no geometry loss;
AI recomputation, local recolour gains past Temp/Tint's reach and any
remaining field retain their own named disclosures.

**The region's cells vouch what its pixels cannot** (R34, v1.3.0). The
doctrine R34 replaces is one sentence: *`D >= 0.35` in this region, therefore
nothing may be paired, therefore nothing may move.* The measurement that breaks
it is the desert-dusk reference pair, where the FRAME pairs at pixel scale
(D_fine 0.275) and the sky SUB-REGION does not (0.617). Region is not frame,
and four separate gates were reading the frame's ruler onto a region it does
not describe — so an AI repaint that changed the sky's colour and nothing else
came back 18.2 dE short in exactly the region the user was looking at (17.6 in
the R33 ledger; 18.2 is the merged tree's own rerun on the binary R34 is
measured against), with every refusal correctly reasoned from a premise that
did not hold there.

R33's refusal of the zone probes was wrong in one specific way — the argument
it rested on, not the caution — and the fix is in the instrument rather than in
the thresholds. (The caution was right about WHERE: see *where it may be asked
at all* below, which is the half of R34 that took two measurements to get
right.) `fit_zone_dials` matches ONE
number — the zone-wide mean per channel — while the voucher reads 96 cells;
and since R34 the voucher also reads the DIRECTION of each cell's move against
the direction to its OWN target mean: `cos(angle(a-b, t-b)) >= ALIGN_COS`
(0.5, i.e. within 60 degrees), taken on the same cell means transformed into
linear light, with a cell already AT its target counting as aligned only if it
was left alone. A zone-wide gain that matches the mean while dragging cells
whose targets lie elsewhere converges the mean and fails the partition, so
`CellVouch::vouched` is now `converged >= 0.70 && diverged <= 0.10 && aligned
>= 0.70`, and the verdict stops being a tautology: R33's reading was 1.000 /
0.000 for any probe that moved anything at all, while the reference sky reads
0.865 converged / 0.135 diverged / 1.000 ALIGNED — every one of its cells wants
the same warm push, and a seventh of its trust-weighted mass still ends further
from its own target than it started.

**A refusal on size is not a refusal on direction** (R36). That reading fails
`vouched` on the diverged share alone: every cell asked for the warm push, and
a seventh of the mass was pushed PAST its own target because the one gain the
zone mean solved was too large for those cells, not wrong for them. R34
withheld the whole gain, and the colour field then carried the sky at its
saturated bound. Where `CellVouch::direction_agrees` holds (`aligned >= 0.70`)
and the full move is refused, `attach_one_zone` bisects the SHARE of the
solved move — the gains scaled linearly toward unity and the saturation step
with them (`scale_zone_colour`), or the six tone dials (`scale_zone_tone`),
rounded as the solve rounds so the probe is what would ship — over
`ZONE_VOUCH_SHRINK_STEPS` (6) renders, and ships the largest share whose
render the same voucher admits. Admission stays evidence: the move that ships
is a move the cells vouched, and the search is a budget on size, which is what
a share of a move is. A region whose cells want opposite moves fails `aligned`
and is never asked for less of one move; an abstention still lifts nothing. The
sentence (`ZONE_COLOUR_VOUCHED_AT_SHARE` / `ZONE_TONE_VOUCHED_AT_SHARE`)
prints the share, the refused full move's verdict and the shipped share's
three shares. The pin is a 96x64 pair whose source sky is blue over five
sixths and already nine tenths of the way to the target's warm over the last
sixth: the bounded zone gain overshoots that sixth, the full move is refused
at 0.805 converged / 0.155 diverged / 0.853 aligned over 60 cells, and 0.859
of it ships at 0.805 / 0.054 / 0.853.

WHERE IT MAY BE ASKED AT ALL is the rule this design lives or dies by, and it
is one sentence: *the cells answer where the pixels CANNOT BE ASKED — never
where they were asked and said no.* A pixel whose texture survived has a
counterpart; moving it away from that counterpart is evidence against the move,
not a reason to poll its neighbours. Both consumers that lift a per-pixel veto
therefore test the structural reading first, and both were measured getting it
wrong before they got it right:

  * the global cast arm reads the PIXEL's own `spatial_weights` against
    `DIVERGENCE_GLOBAL`. Through that predicate the arm still carries
    [Aqua, Blue] on the reference pair (0.966 / 0.017 / 0.937) and is refused
    on the canyon-gold fixture, which is the whole difference between the two.
    Guarding on "the paired arm did not vouch" instead
    rotated that fixture's pale-blue sky 158° into the target's native gold
    with the cells reading 0.921 / 0.079 / 0.981, which is exactly the policy
    `cast_must_not_rotate_the_sky_into_a_target_native_hue` exists to refuse.
    Note that it may NOT read `evidence.spatial_supported`: that flag is
    `globally_same_content || d < DIVERGENCE_ZONE`, so a frame that pairs
    overall marks every pixel of a repainted sky supported — R33's "region is
    not frame" defect inside the flag's own definition.
  * the zone probes read the ZONE's own reading against the same line, which is
    the `PairingScale` they already compute for their tone estimator. Asking
    unconditionally shipped a colour move twelve pinned refusals exist to
    refuse, on toy fixtures whose zones read D 0.024 to 0.101 — while the
    sentence printed for them, "because this region's texture was
    re-synthesised", was false about every one.

That is also why a zone's refusal has two sentences and not one. A region whose
pixels pair keeps R33's words to the byte, because nothing about it changed; a
region past the line gets the sentence that prints what its cells measured.
`is_colour_refusal` / `is_tone_refusal` are the one place that knows the two
carriers are one outcome.

**Where the pixels can be asked, they are** (2026-10-21, user ruling). The rule
above was read from one side only: a region that pairs at pixel scale was never
asked anything — its colour probe passed the hue guard no voucher at all, so a
one-sided band withheld the zone's colour on the strict doctrine even where
every pixel the move touched had its own counterpart and landed closer to it.
Measured on the seaside street: the source sky sits in Aqua, the target's in
Blue, the region pairs, and the sky zone shipped unity gains under
`ZONE_EVIDENCE_WITHHELD_COLOUR` for a recolour that was "zero-evidence" by
construction. The zone colour probe now hands the guard the same per-pixel
voucher the global end-state guard has carried since the paired doctrine — the
zone's own robust pairing weights and each pixel's paired target
(`converges_toward`) — and only where `PairingScale::Pixel` holds; a
Cell-scale region still passes `None` and asks its cells. Evidence is still
evidence: a pixel that diverges from its counterpart, or that the robust fit
threw out, keeps the veto, and a band whose unvouched mass crosses the share
line is refused with R33's sentence as before. What changed is that a band
changing is no longer read as evidence missing. The shipped outcome has its own
sentence, `ZONE_COLOUR_VOUCHED_BY_PIXELS`, so the three ways a zone's colour
can ship — on paired pixels, on the region's cells, at a share of the move —
never read the same. Admission is not quality: a colour class the evidence
admitted is still the local-quality gate's to refuse, and that gate used to
drop the whole correction of a zone whose colour shipped while a
colour-withheld zone backed its tone off through the ladder. The colour class
is now probed alone against the gate first and, where the full move fails,
withheld under the gate's own sentence (`ZONE_COLOUR_WITHHELD_BY_QUALITY`, the
third carrier `is_colour_refusal` knows); the tone is then judged as every
colour-withheld zone's is.

**The zone tint trials** (v1.17.0, `fit_zoned::tint`). A target made with a
mask Color tint is a move the zone vocabulary could not make: gains solved
from a zone's mean push a blue sky one way and its neutral clouds another, and
the per-pixel voucher rightly refused that badly shaped move. Each semantic
zone that is Full at pixel scale is therefore solved three times: the plain
solve as before, and two trials that read ONE tint from all the zone's paired
pixels, neutral and coloured alike. The read regresses
the Oklab (a, b) gaps target − candidate on the render's own ramp (the tint
window at the candidate's luma × the mask's coverage) under the zone's robust
pairing weights, Huber-reweighted three times, which gives the direction and
the vector in closed form; `render::tint_from_push` takes it back to
Lightroom's hue and amount through the measured wheel. The two trials differ
in when the tint is read and in what the zone-mean gains are asked. Tint-first
reads the tint BEFORE the zone's tone, lets the tone answer what the tint
leaves, reads once more on the toned zone for what it still asks
(`tint::read_zone_tint_over`), and then solves the gains and the saturation on
the TINTED candidate — right for a gap that is a tint and nothing else. Until
v1.18.0 it read after the tone: a Color tint holds Oklab lightness and still
moves the Rec.601 luma the zone's tone solve pairs, so on the app's own render
of a sky tint of 30 at hue 200 the tone took exposure −0.05, contrast +2.6 and
highlights +1.7 for the tint's own luma and the zone's paired reading stopped
at 0.0058, where the read-first order solves the tone to nothing and reaches
0.0008. On-gains
keeps the plain solve's gains and reads the tint after the tone on what they leave — right
for a cast plus a tint, which is what the seaside street turned out to be: the
fit's own global stage leaves its sky 35 b* warmer than the target, read first
the tint swallowed that cast and stopped at Lightroom's end stop (1.00) with
weaker gains behind it, and the finished sky and clouds both landed further
from the target than the plain solve's; read on the gains it came out at 0.50
and the frame, the sky and the clouds all landed closer. On-gains runs only
when the tint-first read sits at that end stop — the sign that one tint
cannot explain the gap; below it, a tint read on what plain gains leave
chases a residual, and small tints of that kind beat the margin on
gains-shaped zones. Each trial runs
through `attach_one_zone` itself, so the same probes, voucher, quality,
acceptance and boundary gates judge it; the one-sided band veto judges the
trial's gains and saturation exactly as the plain solve's and does not judge
the tint, because the tint was read from the pairs on both sides of every band.
A trial counts only when it shipped a tint, lands the zone's mean ΔE lower
than the plain solve by `ZONE_DELTA_E_MARGIN` (0.02 ΔE, the ΔE use the zone
tolerance's old 0.02 doubled as, named in v1.18.0) and, since v1.18.0, earns
`FIT_QUANT` over the plain solve on the zone's own pixels with the frame as a
guard (`fit::ships_local`; until then it had to leave the frame within the
zone's own regression tolerance of what the plain solve left) — and
the counting trial with the lower zone ΔE replaces the plain
solve; when none counts, the plain solve stands to the byte. On a
gains-shaped gap a trial keeps or re-solves the same gains and can add only a
residual tint that lands the zone closer (on the pinned warm-recolour zone,
0.03 on the plain gains, zone ΔE 4.42 → 4.17). The shipped tint says so
(`ZONE_TINTED`).

SCOPE is the other half of the instrument, and it is not the same at every
site. Lifting a REGIONAL veto takes a REGIONAL verdict: a veto that is a SHARE
of the moved population dissolves entirely once enough of that population is
carried, so admitting pixel by pixel lets a converged minority delete a
refusal its own region disagrees with (measured: a frame whose cells read 0.337
converged / 0.663 diverged lifted a one-sided Blue band's veto). The region's
verdict is therefore folded FIRST (`vouch`, `CellVouch`), and the per-cell view
(`moves`) goes only to the one consumer that chooses a vertex per cell; the
arm that lifted a veto cell by cell inside a vouched region left with the
global cast gate it served (v1.18.0, below). One pass, one set of
numbers, so a pixel can never be admitted by a cell the region verdict counted
the other way.

A region is also what the reading is TAKEN OVER, all of it: each cell's before
and after means, the target mean they are put to, the evidence mass the cell
votes with, and the trust that mass is scaled by. Restricting only the means —
which is what the first implementation did — is not a smaller error but a
different measurement: a cell a zone's feather merely clips answers for a
population it does not hold, in a voice sized for the population it does. On
the 64x64 zone fixture the twelve boundary cells then carried 0.447 of the vote
and diverged by construction, and the region refused a recolour every one of
its own 48 sky cells had moved correctly (0.553 / 0.447 / 0.553 before the fix,
0.988 / 0.012 / 0.988 after). With no region the membership is 1.0 everywhere
and every accumulation is the frame-scope one it always was.

The abstention is unchanged and load-bearing: a cell whose evidence mass x
trust is zero is not read, so a region made only of structurally unsupported
pixels ABSTAINS and every strict refusal stands — by construction, not by
threshold. Four sites consumed it (the second retired in v1.18.0):

  * **the zone probes** (`fit_zoned::attach_one_zone`). Each control class is
    probed as before; where the strict arm withholds AND the zone's own reading
    is past the pairing line, the probe render is put to the region's own cells
    over the zone's soft membership, and a vouched class SHIPS with a note
    naming the band the pixel-scale reading withheld and the three shares that
    admitted it. A cell-scale refusal now prints those shares too, so "withheld"
    can no longer be read as "nobody looked". Both zone modes pass cells — this
    is the one place R33's "Atmosphere passes no cells" is deliberately not
    followed, and for the reason that doctrine exists: an Atmosphere zone is the
    CLAIM that the content was replaced, and the cells are exactly the
    instrument that separates a replaced TEXTURE (layout intact, recoverable)
    from a replaced LAYOUT (nothing to recover). Admission is evidence; the
    strength budget still bounds what is admitted.
  * **the global cast gate** — retired in v1.18.0. Its only voucher had been
    per-pixel (`spatially && weight >= 0.5 && converges_toward`), noise on a
    repainted region, so from v1.3.0 each of its arms folded the frame's
    verdict first and, inside a vouched frame, carried a moved pixel whose own
    cell said `Some(true)`, disclosing the two kinds of vouching in two
    sentences. The one validity law (`fit::validity`) now reads the same cells
    on every class of controls directly — each cell's ask and standard error,
    not a vouched/diverged verdict — so the global solve has no gate left to
    open or to vouch for; the per-pixel voucher (`PixelVouch`) and the frame
    fold (`moved_unsupported_range_hits`) remain for the zoned solve's vetoes.
  * **the colour field** (`fit_zoned::field::attach_colour_field`). Only the
    SHIPPED producer changed; the analysis solve, its ceiling, the shape
    verdicts and `LOCAL_STOP_MARGIN` (`FIT_QUANT` since v1.18.0) are byte-identical, because the two things
    that differ are now explicit parameters (`fit_field::FieldSolveOpts`) whose
    defaults are the analyzer's own constants. Pass A is today's solve. Pass B
    drops the `local_support` factor — `1 - clamp(D_cell)`, which is ~0 exactly
    where a repaint put the residual, so the horizon row saturated 15 red
    vertices covering for two rows that carried no weight at all — and takes
    its per-channel gain bound from `FitBudget::field_gain`. Pass B is then
    RENDERED and put to the cells: an admitted cell takes its vertices (its
    column, the vertex rows that refine its row, every luma bin —
    `fit_field::cell_vertex_spans`), every other cell keeps pass A's, and a field that admits no cell
    is the pre-R34 field byte for byte. Since v1.18.0 (J147) a READ cell that
    refuses the whole of pass B is asked again along the axes the field moves
    (`fit_cells::PairedCells::moves`, `fit_zoned::field::cell_take`): it takes
    the whole of pass B when it landed closer and points toward the target
    along tone and along colour, each read on its own axis; failing that, pass
    B's colour over pass A's tone or its tone over pass A's colour
    (`compose_axes`), whichever lands closer, when that part alone is vouched
    on its axis. It is the zones' rule — a control vouched along the axis it
    moves — at the one stage that was still asked all or nothing, and every
    candidate is a part of the pixel-solved pass B put to the same cell means.
    The whole-move angle holds brightness and colour to one proportion: on
    the reference pair at 0.65 it refused a sky cell whose pass B landed
    closer (13.3 -> 11.5 codes from its target mean) and was toward the
    target on both axes (cosines 1.00 and 0.87, 0.36 on the whole move), the
    cell kept pass A — nothing — inside a block its neighbours corrected, and
    showed as a greenish patch (`FIELD_AXIS_ADMITTED` counts such cells,
    printed only when there are any). Since J148 the reading a cell is judged
    by is one that weighs the MAJORITY of the cell's present pixels
    (`fit_cells::CELL_MAJORITY`, `PairedCells::cell_shares`,
    `fit_zoned::field::speaking_reading`): the fine reading where it does, the
    pairing's where the fine one cannot read the cell or weighs only a
    minority of it, and none otherwise — the cell is unread and keeps pass A.
    A cell's verdict moves every vertex the cell owns, and until then the fine
    reading spoke wherever it weighed any pixel at all. On the reference pair
    at 0.65 it weighs scattered blocks of the re-synthesised sky: 17.2 % of
    the top-right cell refused a pass B that takes the whole cell from 23.2
    codes off its target mean to 3.9 (the minority read 11.2 -> 15.2), 3.9 %
    of the top-left cell refused another (25.5 -> 3.7 on the whole cell), and
    the cell J147 was measured on was read on 12.5 % of its pixels, whose
    target mean (111.8/92.0/88.7) asks darker where the cell's
    (129.4/102.4/93.9) asks brighter. The first of them showed as a lighter
    block once J147 gave it pass B's colour alone; J147's ladder stays for a
    cell that refuses on a majority reading. Two do-no-harm checks follow, the
    frame's and a per-ZONE one read off the attached zone masks through
    `render::preview_mask_coverage`, because a field that pays for the sky out of the
    land wins on the frame and loses the picture. Since 2026-09-24 both checks
    measure the ROUNDED field the render will apply
    (`render::apply_colour_field`), not the unrounded solve, and the per-zone
    check reads every attached mask with coverage — a custom region or a free
    mask included, where it used to read the sky and land roles only; a stage
    whose solver finds nothing to fit says so (`FIELD_UNSOLVED`) instead of
    attaching nothing in silence. Since 1.17.0 a zone the per-zone check finds
    regressed is PINNED rather than the field given back at once: inside that
    zone's coverage the solve's target becomes the zone's own current render at
    full evidence weight — in pass A and in the support-free pass B that most
    cells take, since a pin pass A alone heard barely reached the render — and
    the field is solved again around it
    (`FIELD_ZONE_PINNED` names the zone before the field, under the first solve
    and under the field that ships). The re-solve faces the same two checks; a
    zone still regressed after its pin gives the field back as before.
    "Regressed" is read at the fit's own margin (v1.18.0, J146): the per-zone
    check is a guard, as the frame is to a local correction
    (`fit::ships_local`), and a zone is regressed when the field raises its
    own reading by more than `FIT_QUANT`. Under R1 any rise refused, and the
    reference pair at 0.65 gave its whole solved field back for a free mask's
    0.009720 -> 0.010004, 0.15 of the margin: whole-frame deltaE 10.28 where
    v1.17.1 read 4.70, and 4.35 in the next round with the guard at its
    margin. Zones are
    pinned only once they regress, because the field does real work inside
    settled zones: pinning every zone before the first solve took the night
    pair from its master at 0.85 to deltaE 11.15 and ripple 7.40, against 5.11
    and 2.45 unpinned.
  * **the zone tone estimator** (R34 §D5). MODE governs the control set, SCALE
    governs the estimator — R33 §D's split, now asked of the ZONE's own reading
    at the frame's own line. A Full zone whose divergence is past
    `DIVERGENCE_GLOBAL` solves its tone from the zone's own luma distribution
    instead of a per-pixel regression, which on a re-synthesised texture
    measures the regression of one noise draw on another and under-reads the
    contrast (R33 measured 10% low at frame level; the reference sky read 0.72
    of the target's L* spread). The scale is disclosed only where it changed
    the estimator, so a pixel-scale zone's rationale is unchanged. A
    pixel-scale zone is held to the same doctrine by a dilution guard
    (2026-10-22, `ZONE_PAIRED_SPREAD_FLOOR = 0.80`): the paired map is the
    target's conditional median, and applied to the source zone it must
    reproduce at least 0.80 of the target zone's p10–p90 luma spread, or the
    same distribution match solves the zone instead
    (`ZONE_TONE_PAIRING_DILUTED`). Both spreads, and the fallback's two
    CDFs, are read under the mask alphas rather than the robust-composed
    weights: those weights are the map's own verdict on which pixels it
    could explain, so a guard read through them is circular. On the neon
    street pair the building region (D = 0.264) mapped to 0.700 of the
    target's spread under the alphas (source 0.0657–0.2508, target
    0.0436–0.2818, mapped 0.0592–0.2260) but to 0.893 under the robust
    weights, which cut the target's p90 to the map's own plateau (0.2270);
    its sliders darkened every brightness bin and the frame regressed
    0.036988 → 0.043763; the distribution match on the same zone improved
    it to ≈0.0315.
    The distribution branch scores its slider solve on the zone's own
    population (24 equal-mass quantiles of the source CDF the transport
    reads), then refines `(ev, sliders)` by coordinate descent on the
    engine's rendered spline (`fit::refine_tone_sliders_on`; the paired
    branch, whose points carry pairing noise, and the global stage are
    untouched): the eight fixed knots cannot see a bend inside a zone's
    own range. On the
    building (luma 0.066–0.25, only the knots 0 / 0.10 / 0.25 nearby) the
    map put p10 at 0.0437 against the target's 0.0436, and the knot-fitted
    sliders rendered 0.0785 — the x = 0 knot, an extrapolation below the
    population, lifted the blacks the map deepens.

What all four did on the reference pair, which is the only honest summary of a
design — and "did" means CHANGED THE SHIPPED BYTES, read off a leaf-by-leaf
diff of the three recipes against the merged tree's own baseline rather than
inferred from the sentences they print:

  * the cast arm ships at Strength 0.65, and only there. The baseline gave the
    whole per-band mixer back at that strength ("blind movement is vetoed
    rather than shipped"); with the cells vouching on 0.963 / 0.020 / 0.937 it
    ships [Red sat +18 lum +18, Orange sat +18 lum +18] and the frame residual
    reads 0.110 → 0.049 against the baseline's 0.051. At 0.85 and 1.0 the same
    bands were already carried by F1's high-strength disclosure, and the two
    recipes' global controls are identical leaf for leaf: what the arm changes
    there is the SENTENCE — "the controls were retained, but confidence is
    capped by the strength budget" becomes a measurement, 0.966 / 0.017 /
    0.937. One outcome, two qualifications: permitted by a budget, or vouched
    by evidence.
  * the zone tone estimator changes bytes at every strength. The sky's own
    correction moves +0.18 → +0.12 EV at 0.65 and +0.17 → +0.12 EV at 1.0, and
    the free mask field-zone-2 — refused outright as `zone-refused` on the
    baseline, because a per-pixel regression on its re-synthesised texture
    solved every control to neutral — becomes an attached +0.08 EV correction
    at 0.85 and at 1.0 (frame 0.045236 → 0.043859 at 0.85).
  * the colour field: 81 of 88 measured cells at a 0.61 gain bound on 0.85
    (frame 0.043859 → 0.017267, against the baseline's 0.045236 → 0.021079),
    80 of 88 at 0.80 on Strength 1. Until R41 (2026-09-22) there was no field
    at all at 0.65, which was most of why that strength barely moved: the
    2026-09-22 re-fit under R40 read a sky mean ΔE of 26.7 against the target
    at 0.65 and 4.6 at 0.85. R41 opens the stage at the default too, at the
    ladder's 0.35 bound — the 0.65 re-fit then attaches 87 of 88 cells (frame
    0.042208 → 0.025230) and the 1000 px render's sky reads ΔE 7.2, the whole
    frame's mean |diff| 0.0296 against 0.0687 before and 0.0256 at 0.85.
  * the zone probes' admission arm shipped on NO site of this pair. Four
    regions past the pairing line (sky 0.617, two spatial tiles 0.352 and
    0.422, one free mask 0.391) asked their cells and were refused, the sky at
    0.865 converged / 0.135 diverged / 1.000 aligned — every cell of it moved
    the right way, and a seventh of its trust-weighted mass still ended further
    from its own target in Chebyshev terms, which a single zone-wide gain
    cannot fix and the colour field can. The sky's zone colour therefore still
    ships neutral, and the sky's ΔE went 18.2 → 5.9 anyway. That arm is pinned
    on fixtures; its refusals here are measurements where R33 printed silence.

`FitBudget` gains `field_gain` for the third of those: default point 0.35, the
analyzer's own `BOUNDS_HIGH` gain, so the default recipe — which ships no field
at all — is unchanged (since 2026-09-22 the default ships a field too, at this 0.35 bound), rising to 0.80 at Strength 1. The ladder is calibrated
against a measured demand, not chosen: after the whole zone ladder has run, the
reference sky still wants R x1.465 / G x1.07 / B x0.78 in linear mean gain.

**Eight corrections from the 2026-09-24 audit and one finding kept** (issue
#6), each pinned by a test of its own: the terminal veto's joint readings are
wired (§the confidence cap); `rescore_report` measures against the base the
caller names (§R33 §H); the Atmosphere route's disclosed cells (its hue
veto, until v1.18.0) are recomputed at compose time from the recipe it ships
instead of the one it measured three stages earlier; a flat side of
`structure_divergence` KEEPS its correlation of 1.0, now documented as the
value that switches the correlation term off — when no translation offers
gradient variance on both sides, D is the band-energy ratio alone, which is the
whole structural evidence such a pair offers (a uniform patch that stayed
uniform reads D = 0, a checkerboard that became flat reads far past
`DIVERGENCE_ZONE`); the audit's abstention was tried and withdrawn on the
day, because `fit_zoned::spatial`'s own tests show the tile stage attaching
to uniform patches through exactly that term, and an abstention would also
have let a flattened target through the mode gate as "not divergent"
(`fit::tests::a_flat_side_reads_through_the_energy_term_alone`); an HSL move
is not a detail-only companion; a zone's after-reading is taken on the SOURCE weights
it was solved on, and the accepted zone records those same weights as its
populations while its boundary ruler and its share keep reading the mask's
own raster (`AcceptedZone::mask_weights` — handed the robust-composed
population instead, the ruler took that population's holes for transitions
and refused the calibration corpus's third semantic region, which is how the
four-region calibration test caught it on the day — the release battery's
calibration lane, not the default lane, which was green); the
luma-only tone ladder probes the fitted tone (factor 1.0) before backing off;
and the colour field's two do-no-harm checks read the rounded field over every
mask (above). On the calibration corpus the ladder is the one of the eight that
moves a pinned number (`calibration_sky_zone_survives_luminance_with_partial_chroma_refusal`,
re-pinned): the sky's luma-only band passes the local quality gate at its full
step and ships −0.174 EV where it shipped three quarters of its fit
(−0.152 EV); the partition re-arbitrated around that step — the second band
−0.062 → −0.007 EV at saturation +2.2 (was +2.4), the land bands' saturation
+2.4 → +1.6 — with the sky bands' ΔE after the fit 21.41 → 21.24, the land
bands' 5.91 → 6.08 and the frame-wide residual 0.095 either way. Measured by
reverting each of the two zoned-fit corrections alone in a copy of the tree:
the after-reading population moves one land gain by one ulp and nothing else.
On the reference pair at 0.85 the same population reaches R39's do-no-harm
re-judgement (`AcceptedZone::judged` on `source_weights`, against
the k = 1 frame on the sequential routes, until v1.18.0): v1.6.0 read the shipped correction
on the mask's raster against a baseline read on the solver's population, and
that mixed comparison refused two spatial tiles (k = 0.073, 0.009) and a
colour-field zone (k = 0.307) that the consistent reading keeps — on its own
a 0.15 codes mean difference between the renders, measured with the installed
v1.6.0 re-fitting the pair beside the build at `dd7bb79`, before R42 below.
On the reference pair (the final gate, before the tag) the release CLI
re-fitted at 0.65 / 0.85 / 1.0 reads sky ΔE / whole-frame mean |diff| of
6.3 / 0.0283, 3.8 / 0.0248 and 3.8 / 0.0249 against the target, where
v1.6.0 read 7.0 / 0.0296, 4.6 / 0.0260 and 4.7 / 0.0263 and the build
before R42 (below) 7.0 / 0.0295, 4.6 / 0.0260 and 4.7 / 0.0263.

**Layout identity for the colour field (R42, v1.6.1).** The user's eyes at the
final gate found what those numbers had not: a grey-blue block at the top
centre of the reference pair's sky, where the target's purple deepens —
identical in v1.6.0's render (0.15 codes mean between v1.6.0's 0.85 render
and the build before this correction's). The cause is measured, not
inferred, with a probe build that dumps
the frozen evidence model and the per-cell structural readings of the pair:
the pixel-scale instrument reads the featureless top-centre ninth of the frame
(the 3×3 spatial-evidence cell r0c1) at correlation +0.479, energy term 1.093,
D 1.210 — the source's noise against the target's smooth re-synthesis, which
IS a texture that did not survive — so its confidence is 0, every pixel there
carries zero evidence weight, and the eight colour-field cells it holds (y0
and y1, x4–x7 of the 12×8 grid; "88 of 88 measured cells" is 96 less these)
are neither read by the cell instrument nor given a vertex by either solve.
The sky's one zone gain, solved from the sky's paired population and vouched
at 0.797 of its move, then delivers the same shift everywhere: the top corners
land within 4–7 codes of the target's B−R and the top centre stays 7–12 codes
too blue, because the source's zenith is bluer than its sides and the
target's is not. The fix follows the crate's own doctrine rather than adding
to it: pixel pairing needs the fine reading, cell statistics need only the
layout (`fit_cells`, R33 §C), and a class the segmenter found in the same
place on both frames IS the layout. Inside such a pairing (`paired_layout`:
the product of the source and target rasters at analysis size — the
two-region route's sky plane, every resolved class on the multi-region route,
never the land complement) the colour field's pass B reads every pixel at the
structure-blind population weight where the fine reading gave it less, and
the cells the fine reading could not read at all are read on the pairing
(`PairedCells::with_layout`, the same target means) on the same verdict a
fine-read cell takes it on — converged and aligned against the target's own
cell mean — and on no further guard. Two guards were tried on the pair and
withdrawn the same night, both meant to keep a cloud the target grew over
open sky from being flattened into a blotch. "The target's cell must be no
more structured than the source's" (raw variance of the guide luma) refused
all eight, and the probe dump says why: the source, a develop reduced
sixteenfold, is smoother than the re-synthesised target in EVERY sky cell,
read or not — the target's variance 5–500 times the source's in the vouched
cells too — so it read the target's grain and not a cloud. "No more
structure grown than the pairing's own vouched cells grew" (plane-detrended
variance over the pairing's pixels, target less source, against the largest
such growth among the vouched cells the pairing owns whole) refused one — a
cell holding a faint contrail the target had brightened — and a lone zero
vertex inside a corrected block is a patch more conspicuous than the block
it replaced: against the target's B−R the eighth of the top row it sits in
read +5.7 codes between −1.2 and −5.2 in its neighbours. A cell mean inside
a pairing is the statistic the zone stage already ships at region scale,
clouds and all, under the same convergence reading, and the field's two
do-no-harm checks judge the result as they judge every field; a guard whose
line moves with which cells happen to be vouched and whole is not a
measurement. On the reference pair the eight cells are read and admitted at
every strength; in the 8×6 grid of the frame the top row's B−R excess
against the target, −3.6 −7.1 −5.0 +7.1 +12.3 +4.5 −5.3 −4.5 codes left to
right on v1.6.0, reads −3.6 −7.2 −8.7 −8.5 −7.4 −5.9 −5.2 −4.1 — a uniform
warmth and no block — and sky ΔE / whole-frame mean |diff| go 4.6 / 0.0260
→ 3.8 / 0.0248 at 0.85 (0.65: 7.0 / 0.0295 → 6.3 / 0.0283; 1.0: 4.7 /
0.0263 → 3.8 / 0.0249); the calibration corpus pins are unchanged (29
passed, 0 failed, 3 ignored on the corrected tree). Disclosed by its own
sentence (`FIELD_LAYOUT_ADMITTED`), printed only when such cells exist;
every pair without them is byte-identical. Pinned by
`a_cell_the_pixel_evidence_cannot_read_is_read_on_its_region_pairing` and
`the_layout_reading_raises_weight_only_inside_the_pairing_and_only_upward`.
Since v1.18.0 (J148) a cell the fine reading weighs only a minority of is
read on the pairing too, and the sentence says so (the colour field stage
above; `a_cell_weighed_on_a_minority_is_read_on_its_pairing_or_not_at_all`).

**A pixel pair testifies for the colour field only as a pair (J141,
v1.18.0).** The eyes at the final gate again found what the numbers had not.
With every pair of the round past the last release's readings, the reference
pair carried a grey smudge of sky beside each butte, and the pair whose target
is a different photograph had the target's buildings drawn across it — its
whole-frame ΔE "improved" from 32.75 to 11.43. The field's data term is per
pixel; the frame objective reads the pixels that do not pair as a distribution,
and structure had become a gate instead of a term of it (2026-11-04 and 07) —
but the field had no such gate. A pixel that is sky in the source and rock at
the same index of the target testified like any other, the field drew the
target's layout, and the distribution read closer for it. Every solve of the
field (both passes, the re-solve after the stop rule, the layout cells of R42)
now reads `field::field_testimony`: a pixel's evidence weight times one minus
its `split` — the total variation between the two frames' class memberships at
that pixel, a new plane of `paired_layout` — and no weight at all on a frame
whose paired share is not a population (`EvidenceModel::pairs_a_population`):
two photographs get no field, through the solver's existing `FIELD_UNSOLVED`.
No constant is new and the objective did not move. Read on the round after
it: the reference pair at 0.85 at 4.05 whole-frame (the last release 4.46),
the strip of sky beside the left butte −5.53 L* against the open sky (the
last release −4.90, the build before the rule −13.43); the night pair from its
master 4.44 with ripple 0.60 (5.14 and 0.73). What the rule gives up: a
different photograph with one cell that happens to read as the same place is
still solved, and a same-scene pair so re-synthesised that no cell pairs loses
its field. Pinned by `the_layout_reads_a_displaced_contour_as_split`,
`a_pair_split_across_the_two_frames_zones_does_not_testify`,
`two_photographs_get_no_colour_field` and
`a_frame_that_pairs_somewhere_testifies_as_it_did`.

**A pair in a small value range, and a channel beside a clipped one, testify
to the colour field (J150, v1.18.0).** Round V14 put every pair past the last
release's whole-frame reading, and on the sunset street the brightest clouds
over the horizon were pink-white against a yellow-orange target. The frame's
mean had hidden them (2.81 against the last release's 4.75); read per band
of the target's luma, the frame's two brightest bands stood at
11.08 / 18.92 against the last release's 10.35 / 17.53. Two rules had
left those pixels without a witness in the one control that answers per
place. The evidence weighs a value range only where both frames populate it
(`EVIDENCE_MIN_SHARE`), a line for a control estimated from a range's
population: six of that frame's seventeen luma ranges, the five brightest
among them, hold 5.0 % of it and none reaches the line, so the clouds
weighed 0.000 in the field's solve. And the white-clip rule, stated per
channel, was applied to the pixel: the target's red is at the clip there and
the frame's a few codes under it, which took the measured green and blue of
84.7 % / 89.4 % of those bands' pixels in the clouds out with it. The
field's testimony now reads `EvidenceModel::per_place_source_weights` — the
source weights with the population line lifted; every other pixel, and every
control that answers per range, as they were; a layout member still on the
line — and `fit_field::testifying` answers per channel: a channel across the
clip weighed nothing in the data term (until J153, below), the pixel's other
channels keep their say, and the pixel counts toward occupancy while any
channel does (`testifies`). On the planes of that solve under the NumPy model of it
(which reads the build's own render of those bands to 0.01), the clouds' two
brightest bands in CIE76:
37.25 / 45.49 before the field, 34.39 / 43.98 as it shipped, 13.19 / 20.16 on the pairs' weights, 4.84 / 6.70 with the rule on the channel.
No constant is new. Pinned by
`a_pair_in_a_small_value_range_testifies_to_the_field` and
`a_channel_across_the_clip_does_not_silence_the_pixels_other_channels`.

**To the colour field a channel at the white clip is the value it meets
(J153, v1.18.0).** J150 left a channel across the clip — at it on one side
only — out of the data term, on the reason the rule had carried since
v1.17.1: its true value on that side is unknown above the clip. Round V15
showed what that costs. On the seaside street the white clouds' target holds
its blue at the clip: their brightest 4 % read (248.9, 250.3, 254.8) in the target
and (242.0, 239.6, 238.7) before the field, the red and the green asked up, nothing
asked the blue, and the clouds rendered (250.8, 252.8, 243.6) — cream where the target
is blue-white, 7.10 dE76 from it against 5.46 with no
field at all and 2.75 in the round before. The reason does not hold
for this control. The field is a move of the rendered value — the develop
adds it to the pixel as the stages before it left it, inside the range — and
it is solved toward a picture, so a channel at the clip is the clip code on
either side: the difference is the least the frame has to rise where the
target holds the clip (the render's clamp stops it there), and exactly the
move to its target where the frame does. What is unknown above the clip is
the scene's light, which the field does not read. `fit_field::testifying`
now answers every channel past the luma gate, with the engine's own
exception: a frame pixel blown in every channel leaves the field neutral
(`render::blown_white`, the predicate `keep_blown_white` reads), so of such
a pixel only the channels its target holds at the clip too are asked. Under
the NumPy model of the solve, the two brightest luma bands in CIE76, channel
across the clip silent → asked: the seaside street's frame 1.77 / 5.58 →
1.17 / 1.84 (on the render without the field and the target, every pixel
weighed alike), the sunset street's clouds over the horizon 4.84 / 6.70 →
3.90 / 6.13 and the lantern street's frame 0.90 / 0.48 → 0.75 / 0.49 (on those
solves' planes). The evidence cells keep their target-only clip check, so
they do not see pixels whose target is at the clip; what the field does
there is read by the per-band census of a finished render. No constant is
new. Pinned by
`a_channel_the_target_alone_holds_at_the_clip_asks_the_frame_up_to_it` and
`a_frame_pixel_blown_in_every_channel_is_asked_only_where_its_target_is_at_the_clip`.

**The fit's plate keeps the light its base's white clamps cut (J151,
v1.18.0).** The same per-band reading put the lantern street's overcast sky
at 3.73 / 2.22 in its two brightest bands against the last release's 0.80 / 1.14,
and there the fit had done its work: on its own frame the sky matched. The
export of the recipe it shipped did not — blue 253.0 in the mean where the fit's
own preview of that recipe read 244.3, on the 5.74 % of the frame whose blue the
base's develop holds at white, the two agreeing to 0.2 of a code over the
rest of the frame. The plate a candidate is rendered on is the export's
develop of the base decoded back through the base's pointwise stages (the
base develop, above), and that develop clamps every channel at white after
each stage: where the camera's base curve lifts a channel past white the
decode returned less of it than the photograph holds. The export never makes
that cut — it runs the white balance before those stages and clamps what the
photo's own tone leaves — so the fit's warmer white balance pulled down, in
its preview, light the plate had already lost. `BaseEncoding` now keeps an
open form of its two stages beside the develop's own; their difference is
what the clamps cut, exactly zero wherever they cut nothing.
`render::source_plate` develops the base a second time before those stages,
reads the cut there, puts it back on the develop's frame and decodes, and a
resample of a plate carries the cut through the same resampler beside the
frame. On that photograph the preview of a white balance half again as warm
as shot reads 0.12 codes of blue from its export on those pixels
(12.52 on a plate decoded from the clamped frame alone). Pinned by
`a_fit_plate_keeps_the_light_its_base_curve_lifts_past_white`,
`the_open_operators_are_the_develops_own_inside_white` and, on the corpus,
`the_fit_previews_a_warmer_white_balance_as_the_export_renders_it_where_the_base_cuts_a_channel`.

**The feather widener's smoothness reading follows its guide** (R34 §D8). The
one-code rule in `mask_refine::widen_smooth_feather` is an absolute statement
calibrated on an absolute guide — the camera's embedded preview, with the
body's noise reduction already applied. R33 §A made the source frame one thing
for both entry points, the 2048-px NEUTRAL develop, which has no noise
reduction: featureless haze then carries two or three codes of sensor noise at
the probe distance, the rule read 0.0% of the contour smooth on a visibly
smooth horizon, and the mask shipped the step the widening exists to remove
(2.8 codes, against 1.1 on the previous frame). The crossing is now measured
against what the SAME guide does where nothing is happening — the lower
quartile of its own variation over the collar, times `SMOOTH_NOISE_MULTIPLE`,
floored at one code — so the verdict survives a change of source frame, of
exposure and of contrast, while a guide that really is flat everywhere gets the
one-code rule byte for byte.

**A rescored report keeps its producers' account** (R33 §H). `rescore_report`
rebuilds the GLOBAL solve field by field off `SolveFacts`, which is right for a
recipe someone adjusted after the solve. Every note a LOCAL producer wrote —
zones, ranges, tiles, free masks, the boundary gate, the guided refiner, the
field — had no field to ride on and was dropped, so a `--zoned` fit that went
through `--deep` reached the user with its masks still rendering and its whole
local half missing from the rationale. The carrying rule is now a DENYLIST in
one place, `rationale::GLOBAL_SOLVE_KEYS`; everything else rides through in
order. An allowlist was the defect — a list a new producer forgets to join, and
five families had — and the denylist is pinned against `rationale.rs`'s own
text, because a key's value is its English template and not its name. Since
2026-09-24 `rescore_report` also measures against the BASE the caller names
(`fit_base`, the calibration base the solve itself measured against): it used
to read `base_px` off `EditRecipe::default()`, so every rescore of a `--deep`
or GUI-adjusted recipe took its divergence and its terminal harm from a base
the solve never used.

> Retired in v1.18.0 with the other three vetoes: the one validity law
> (`fit::validity`) reads every class of controls on the cells it moves, so
> curves that sort one hue population apart by luminance move the dark
> half's cells and the bright half's cells in different directions on the
> chroma axes, and whichever side moves against its own ask is refused for
> that — no fan census, no second ruler. The section stands as the record of
> the question and the measurements that answered it.

The fourth veto, the **hue-fan gate** (v1.2.3), closes the hole the first
three structurally cannot see. They all ask about a pixel's DESTINATION: how
far it travelled, whether it landed in a hue the target holds nowhere,
whether the aggregate improved. Three INDEPENDENT monotone channel maps do
something no hue-preserving control can and none of those questions reach:
they sort a single-hued region into several hues BY LUMINANCE. On the
Cornwall lighthouse-islet reverse fit (the pair v1.2.2 shipped as fitted —
closed by this gate in v1.2.3, made structural by the terminal re-read in
v1.2.4) the admitted curves moved the sky's mean hue 218.3° → 217.6°,
rotated no pixel past the 75° census at all (weighted re-hued share
0.000000), created 0.000000 foreign share and halved the look error
(0.0576 → 0.0334) — while splitting the sky's hue across luminance from a
1.6° spread to 33.1° in the delivered render: 226.8° in the dark half
(violet), 193.8° in the bright cloud (green-cyan). The gate re-reads the
rotation budget's exact census population — a measurable hue before (chroma
≥ 0.03), a visible tint after (chroma ≥ 0.04), evidence-weighted — bins it
by 15° hue class and by the evidence model's own luma bins, and measures the
widest circular gap between a class's slice mean hues MINUS the gap they
started from, so a class that was already fanned (content) or that the
curves rotate rigidly (a real global cast) reads zero. A class holding ≥ 5%
of the population that gains ≥ 15° of spread is refused. Calibration, all
measured on the analysis raster the fit itself uses: the wreck 37.6° and its
synthetic fixture 44.6° against the accepted haze-correction 7.8°,
canyon-warm 7.5°, canyon-gold 5.2°, hazy→vivid 2.7° — 15° is one full hue
class, 1.9× above the largest legitimate reading and 2.5× below the wreck.
It was verified end to end, not only on the census: at a 20° threshold the
Cornwall solve does not refuse outright (the mixer's do-no-harm loop halves
Aqua/Blue and refits until a milder cast measures 19°, which ships and still
leaves a 20.6° fan in the delivered sky); at 15° the refusal stands and the
delivered sky's spread is 1.6° — the same coherence the target's own sky
has — at a look error of 0.058 instead of 0.033. That 20° result is also
what the fix had to answer structurally rather than by calibration. The
do-no-harm loop re-fits after every shrink, so the solve can search for a cast
that clears the limit rather than give the cast up, and the 20° experiment is
exactly that behaviour caught in the act: a threshold nothing re-reads at the
end is a threshold the pipeline can walk around one admissible step at a time.

Since v1.2.4 the finished render is read once more, with the same census,
against the untouched base — the pair the user actually gets, rather than one
stage's candidate. Over the line, the cast curves are withdrawn and the frame
re-measured, and the recipe that clears is what ships. If the reading survives
the withdrawal the curves were not the cause, so they go back — a fit must not
pay look error for a fan it did not open — and the delivered reading is
disclosed with both numbers; that arm is not defensive, because tone and
saturation alone reach 12.9° of added fan on the `p36` calibration pair, which
carries no cast at all. Measured over the whole library battery (2026-09-02):
108 finished Full-mode renders, and the widest ADDED fan among them — the
reading this check judges, the same one the gate judges — is the coast
fixture's 14.2° against the 15° line, so the check fires on nothing in the
tree and changes no recipe. That is what a structural guarantee looks like
while the calibration above it is doing its job.

Two tolerances are stated here rather than discovered later. **The worst
case**: the gate judges the spread the curves ADD and subtracts the spread
the class arrived with, and that baseline is bounded by one class width —
which is 15°, the same number — so an ADMITTED cast can leave up to 30° of
ABSOLUTE in-class spread in the delivered frame. That bound is asserted on
the admitted haze pair, not promised. **The bin phase**: the classes are a
fixed 15° grid, so a coherent region straddling a class edge splits into two
and can fall under the 5% floor. That is the same grid-phase sensitivity the
foreign-hue veto has always had, and it is kept deliberately: reading the
census on one identical population is what stops the two gates drifting into
disagreeing about WHICH pixels they judge. Cornwall's convicted class holds
0.917 of the census population — the seascape's whole blue class, sky AND
sea, which the curves sort by luminance together; the row-defined sky alone
carries 0.561 of the hue weight. The 0.917 names a hue population, not a
region, and prose that calls it "the sky" is naming the wrong thing.

The refusal is disclosed with its readings, and a pair the pixel-aligned
gates already refuse keeps reporting exactly the note it reported before,
which is what holds those recipes byte-identical. The scope of that
byte-identity claim is exact, because the admission notes below APPEND to the
rationale and the rationale is part of the recipe: a pair whose cast is
refused (the viaduct) or never fitted is byte-identical to v1.2.2; a pair
whose cast is ADMITTED or PROJECTED is not. Since v1.18.0 the admitted and
projected sentences are derived from the finished recipe — whether any cast
curve still ships after every elimination — not from the gates' mid-solve
verdict, so a cast whose curves an elimination set back is never reported
as projected.

### …and a projection, so a convicted cast is shrunk rather than thrown away

> Retired in v1.18.0: the joint objective scales a cast by its strength on F
> and reads the four gates on every candidate, so no stage shrinks a convicted
> cast on a ruler of its own. The section stands as the record of the
> question and of the measurements that answered it.

Refusing outright cost the showcase pair a third of its fit (look error
0.137 → 0.058 instead of 0.137 → 0.033, confidence 0.646 → 0.577), and the
fan gate's verdict is narrower than "this cast is wrong": it says "not in
this SHAPE". So when the fan gate is the ONLY gate that fails — the two
pixel-aligned vetoes, the unsupported-hue-range veto AND the aggregate ratio
gate all clear — the stage does not empty the curves. It walks them down a
one-parameter path and ships the best-PAYING point on that path that clears
(v1.2.3 shipped the strongest one; see the search's own section below).

The path gives up the CHROMATIC part first. Write `L` for the per-knot mean
of the three fitted outputs (the shape all three channels share — one curve
applied to every channel) and `dC = C − L` for each channel's deviation from
it. Then `C(t) = x + min(1, 2t)·(L − x) + max(0, 2t − 1)·dC`: `t = 1` is the
fitted cast, `t = 0.5` is one shared curve with no chromatic difference left
at all, `t = 0` is no curves. It is still three Lightroom RGB curves at every
`t`, so the recipe round-trips to XMP unchanged, and it is the same idiom one
stage up — shrink until the finished frame stops objecting.

The lower half of that path is there because measurement put it there. The
design this implements stopped at `L`, on the premise that one curve applied
to all three channels cannot fan a hue class. The premise is false, and the
showcase pair is where it fails: hue is a RATIO, so a shared curve moves it
wherever its slope changes, and Cornwall's shared shape has segment slopes
0.172 / 0.859 / 1.127 / 0.188 — its top segment nearly flat because the
fitted red curve clips at 179 from input 191 up. Measured on that shape
(2026-09-02): a dark sky pixel moves +0.2°, a mid one −3.2°, a bright one
−20.1° as its blue channel is crushed toward the other two, and the census
reads 17.3° of ADDED fan at `t = 0.5` — above FAN_DEG itself. A family whose
mildest member is still convicted can rescue nothing, so the path continues
to the identity, where the fan is zero by construction and the outcome is
exactly the old refusal.

The search reads the RENDERED candidate at every probe, never an
algebraic reading of the curves — the same rule every closed-loop stage here
follows — and re-judges each one by all four
gates from scratch, so a milder cast that makes the aggregate ratio fail, or
that trips a pixel veto the fitted cast happened to clear, is refused and
says so; and the strength budget's bound rides into that judgement exactly as
it does for a fitted cast. It runs in three phases: a 12-step bisection for
the admissible frontier t_max, a fixed eight-cell sweep of (0, t_max] that
keeps the best-PAYING admissible probe, and eight golden-section iterations on
the winning cell so the answer is not quantised to the grid.

Two thresholds are the projection's own. It must
clear **half** the refusal line — `FAN_PROJECT_DEG` = 7.5°, not 15° —
because 15° is where the calibration put the visibility edge (the FAN_DEG=20
experiment shipped a 19° cast that left 20.6° of delivered fan) while the
widest fan the gate passes on its own merits is the haze correction's 7.8°: a
cast the fit CHOOSES to keep must be no worse than one it already accepts.
And it must buy more than `FIT_QUANT` of absolute look error — the fit's own
quantisation budget, the same constant the terminal do-no-harm check used
until v1.18.0 and, since v1.18.0, every stage-vs-absence decision (`fit::ships`), measured
rather than chosen (above) —
because the gates decide whether a MEASURED cast may ship, not whether an
INVENTED milder one is worth shipping, and marginal gain does not earn
regional risk.

Those two thresholds are applied in different PLACES, and that is a soundness
requirement rather than tidiness. A bisection can only find the largest member
of a downward-closed set, and only the gates-and-fan half is downward-closed:
the fan grows with `t`, and every gate clears as the curves approach the
identity. The gain runs the other way — it falls to zero at `t = 0`, where
there are no curves at all — and it is not monotone in between: measured on
the coast fixture's candidate (2026-09-02) it reads 0.00104 at `t` 0.25,
0.00190 at 0.35, 0.00169 at 0.40, 0.00187 at 0.50, a wiggle the size of
`FIT_QUANT` itself. Testing both inside the loop makes the clearing
set an interval `[a, b]` with `a > 0`, so a probe that fails on the GAIN
pushes the search away from the band and out at `None`, refusing a pair whose
refusal sentence then claims the whole path was searched. So the bisection is
pointed at admissibility alone, and the gain question is answered by SWEEPING
the admissible interval the bisection found. The bar is then applied once, to
the MAXIMUM over that interval, which is what makes a refusal honest: `None`
means "nothing on this path pays" rather than "the strongest point on this
path did not pay".

v1.2.3 judged the frontier alone and wrote the cost of doing so down: a shrink
that pays only at a milder `t` was not found, and the two-family HSL pair was
refused although every `t ≤ 0.25` on its path was admissible and paid
0.0019–0.0033 while the frontier read −0.012. v1.2.4 closes that, and the
sweep is what a bisection could not do soundly. The pair now ships a shrink at
`t = 0.318` whose look error is 0.885 of the error without it, and its finished
residual falls 0.0256 → 0.0227 — under the `FIT_QUANT_CLEAN` = 0.025 floor (0.038 since v1.18.0) at
which the unrepresented-controls disclosure returns early because there is
nothing left to explain, so that pair ships a better fit and a shorter
rationale, and the `hsl` sentence it used to carry is asserted on a wider band
gap instead. Nothing else in the tree moves: the calibration pairs p36–p41 and
the generated pair are byte-identical before and after, because on none of them
does the fan gate convict alone.

The precedence is the design's, exactly: the fan gate must be the ONLY gate
that convicted. A pixel-aligned veto says the DESTINATION is wrong and no
point on the path makes a wrong destination right; the ratio gate says the
curves did not buy enough, and a weaker version of curves that did not pay is
not an answer to that — it would also ship a sentence naming the fan and only
the fan, disclosing one of the two verdicts its curves had to survive. Either
way the pair stays refused, with the note it already had.

A projected cast discloses at least what an ADMITTED one does, and for a
sharper reason: these are curves the fit INVENTED to answer a conviction
rather than curves it measured off the pair, so the two pixel-aligned readings
matter more here, not less. Its head note carries the conviction, the shrink,
the ratio against its bound and the re-hued share, and the admission's own
foreign-hue clause follows it — the same key, so there is one sentence and one
translation, and the same measured / not-measurable pair so a census that
never ran is never published as `0.000`. A projected curve that lands on the
identity at every knot is emitted EMPTY, per channel, exactly as the fit
leaves a channel it never fitted, so `t = 1` reproduces the fitted curves byte
for byte including the empty ones and no recipe ships five knots that do
nothing.

Ordering is the whole of the byte-identity argument. A pair the pixel vetoes
refuse is refused unprojected, so the viaduct's `match` recipe is byte-for-byte
what it was. The rescue runs on exactly two calls, and both of them produce
the recipe the user gets: the `fit_cast_stage` after the mixer's do-no-harm
block, and the 4b do-no-harm loop's re-fit, which REPLACES that recipe one
saturation step down. The mixer's do-no-harm loop judges both of
its branches with the cast the gates MEASURED, because its question is about
the MIXER and an invented compromise must not out-vote a per-band solve the
evidence supports — with the rescue live in every call, four fixture verdicts
moved that have nothing to do with this feature (canyon-warm's mixer flipped
from withdrawn to attached, the two-family HSL pair's the other way; that
experiment's four are a superset of the THREE that survive the confinement,
named below).

The 4b call is exercised and its SUCCESS is UNREACHABLE, which is a
measurement rather than an impression. Instrumenting the loop body and running
the whole library battery with all seven calibration pairs present
(2026-09-02) logs 186 entries — 107 on the error arm, 140 on the hue-guard
arm, 62 on both — of which 9 re-fit a fan-convicted cast, so the rescue is
entered there with something to answer. Every one of those 9 is ALSO
rotation-blocked, so the earning test answers none and the search is not
even called: 0 of the 186 earn a projection and 0 come back projected. At the
stage's own call site the two gates do come apart (67 fan-only refusals in 545
stage runs), so what couples them is the stepped-down state rather than the
gates themselves; about forty pairs built to separate them reproduced the
coupling every time. The projection's arithmetic is pinned directly at
`search_cast_projection`; what no test witnesses is the ROUTE through this
loop, and the census is why that is a dead end rather than a gap. The comment
that used to stand at that loop, "no current fixture reaches the loop body",
was false and is corrected in place.

Cornwall, global stage, `match` without `--zoned` (2026-09-02): the fitted
curves would have opened 37.6° in a class holding 0.917 of the frame's
measurable colour; shrunk to `t = 0.363` they open +7.4°, and the fit reports
look error 0.137 → 0.030 at confidence 0.664 — better than the v1.2.2 render
that carried the defect (0.033 / 0.646). The delivered sky's hue spread
across luma octiles is 10.5°, against 33.1° in v1.2.2, 1.6° when the cast is
refused outright and 1.6° in the target itself; its mean hue is 216.7°
against the target's 215.3°. The 15° target was measured beside it and
rejected: it recovers a little more (0.026 at confidence 0.680, `t = 0.483`)
by delivering a 15.3° sky fan, and the recovered 0.004 of look error is not
worth a fan the user cannot undo.

THREE fixture verdicts moved, and they are named here because a feature that
moves a calibration owes the reader the list.

**One.** A pair whose cast is convicted can now land where the terminal
do-no-harm check used to reset the whole recipe to the calibration base: the
canyon-warm regression went from 0.0387 → 0.0387 at the 0.25 confidence floor
to 0.0387 → 0.0339 at 0.406, with its delivered sky at 216.9° against 213.9°
before and no fan at all (that fixture's sky is one flat colour). Its joint
reading moves with it, 0.1796 → 0.0437, which takes it out of the joint
family's refusal band and leaves canyon-gold as that band's only member — the
whole record of six fixture readings was re-measured on this tree and had
drifted in every row.

**Two.** Canyon-warm's protection MIGRATED. Because its mixer now attaches
first, the cast curves re-derived against that state rotate nothing at all
(0.0000 of the frame, against 0.1250 with the mixer neutralised), so the
rotation veto no longer fires on it and what stops the violet is the
composition of the mixer and the projection. The `ROT_DEG`/`ROT_SHARE`
calibration test therefore reads the gate on the PAIR — mixer neutralised —
which is what that calibration is about; the delivered-frame guard is where
the protection is measured, and it reads 216.9° against a ±30° band around
213°.

**Three.** The two-family HSL fixture ends where it began. With the gain bar
tested inside the bisection it shipped a rescue worth 0.0006 of look error,
which took its finished residual under the `FIT_QUANT_CLEAN` = 0.025 floor (0.038 since v1.18.0) and
cost the pair the sentence naming `hsl`. With the bar applied once, to the
winner, that rescue is refused, the residual is back at 0.0256 and the
disclosure is back with it — the fix-up's soundness change paid for itself
here.

What the projection does NOT do is pay the gate's deliberate cost: a scene
genuinely lit at two colour temperatures needs the fan, so every point on the
path reproduces proportionally less of what it needed, no `t` both clears and
buys anything, and the refusal stands — now saying that the shrink was tried.
That case has a fixture of its own since v1.2.3.

The colour stage's ADMISSION is disclosed too, from the same release. Every
way of producing nothing already had a note, and the strength budget
disclosed when IT bought a marginal cast, but the commonest outcome of the
whole stage — the curves shipped on their own merits — reached the user as
an unexplained presence. An admitted cast now carries the four gates' own
readings so the admission can be checked rather than believed — across THREE
notes, not one, because two of the four can ABSTAIN. The look-error ratio,
the bound it was judged against and the re-hued share are always measured and
ride the head note; the foreign-hue share and the hue fan each get a measured
clause and a not-measurable clause, so a census that never ran (a target with
no chromatic mass; no hue class region-sized across two luma slices) says so
in words instead of publishing `0.000` as though it had been measured. The
ratio is stated against its bound rather than as "cut the look error to": the
ratio arm rejects only when the evidence is ALSO unidentifiable
(`identifiability < 0.25`), so an admitted ratio may legitimately exceed 1.0,
and the old wording then stated the opposite of its own measurement. The
bound is `budget.cast_ratio` — the value the path actually used, which the
strength budget widens from 2.0 at the shipped default up to 3.0 — not a
fixed constant. The fan is SIGNED, because three channel curves can narrow a
class's spread as easily as widen it, and it is printed to one decimal,
because at whole degrees the admitted haze pair's 14.6° rendered as "+15
degrees, against a limit of 15" — a sentence stating a violation of the
number beside it, over a reading that had passed.

**The cast→WB hand-off** (2026-10-23; retired in v1.18.0, where the joint
objective solves the white balance and the curves together on one F) was
asked BEFORE the projection, on the
same fan-only conviction. A fan is often three independent channel curves
doing a white balance's job: each channel's keep/skip and clip is decided on
its own (`residual_channel_curve_weighted`, skip at a quantile gap under
0.012), so one channel is left alone while the other two carry the cast and a
hue class is sorted apart by luminance. On the neon street pair the per-pixel
median white balance read 10100 K, green got no curve and blue was clamped at
127, the bright deep reds turned orange (+44.9°, limit 15) and the projection
kept `t = 0.398` — one shared curve, no colour — so the sky's red push was
lost (a* +36.45 against the target's +44.80). The hand-off search walked
the white balance from the shipped one along the direction the as-fitted
curves pull, read by the white-balance stage's own estimator on the curves'
own move (a mean of linear values read that warm cast as COOLER, measured),
doubling the walk's extent from `λ = 1` until its point reaches a
`WB_SEARCH_K` edge, leaves the strength budget, or stops moving (twice the
extent inverts onto the same pair), and trying 24 even points on it. The
budget and the stopped point ended a defect (2026-10-29, measured on p40): on
a start v1.17.0 later removed the curves' pull pinned the tint at +100 by `λ = 1`, the
Kelvin settled at 3550 K without meeting an edge, the extent ran to 64, and
all 24 candidates inverted onto one out-of-budget pair while the budget
admitted the walk's own points up to `λ ≈ 0.25`. At each point saturation is chased again (stage 3 reads mean
chroma, and a moved white balance carries a different amount of it) and the
curves are re-fitted — except on the 4b do-no-harm loop's re-fit
(a keep-saturation re-fit), which keeps the saturation the loop is
stepping down: a chase there handed back the value the loop had just halved,
so a hand-off admitted every round would have kept the loop from ever
descending (found by reading, 2026-10-26; the loop is also bounded at
its round cap and warns when it hits the bound). The candidate
counts only if the strength budget holds the white balance; above the
default strength, the white-balance stage's own two content gates — foreign
hue and re-hued share, read by `read_wb_step` on the same step from the
frame the stage found to the stage's recipe under the candidate white
balance — admit it too (a refusal of its own; the four cast gates read
the curve step and cannot see the white-balance one); all four cast gates
admit the re-fitted curves with a measured fan; and the target's own 12×8
cells vouch the white balance exactly as they vouch the white-balance
stage's (the cells' vouch on the stage's own recipe). The look error decides among the candidates and `pull` — the
L2 length of the estimator's log gains on the curves' own move, the
white-balance work the curves are still doing — breaks ties inside
`FIT_QUANT` of the best, because on that pair the admissible look errors are
a plateau (0.03651–0.03868 from 13100 K to 40000 K) whose minimum, 15900 K,
finished at a mean ΔE of 8.29 against the target while 40000 K, inside the
band and pulling least (0.24 against 0.43), finished at 7.52. The winner
ships only when it beats the frame without curves by more than `FIT_QUANT`,
the projection's own bar; otherwise the projection runs exactly as before,
on an untouched recipe. (The synthetic pair that pinned that path by value
until 2026-10-29 had been refused only at the coarse steps; the finer walk
reaches a white balance its cells vouch, and a test pinned that until
v1.18.0. A luminance split no single white balance takes back enters the walk
and ships nothing through it, another pinned that.) A shipped
hand-off says so (`FIT_NOTE_CAST_HANDED_TO_WB`: Kelvin and tint before and
after, the fan before and after, the cells' shares) and, on the Kelvin
domain's edge above the default strength, adds the white-balance stage's own
bound sentence.

**Atmosphere** mode instead uses bounded robust exposure, white balance,
a five-point tone curve, saturation and the same evidence-gated per-band
colour mixer, never per-channel curves, and caps the
reported confidence because develop controls cannot reconstruct the changed
structure. Atmosphere mode is entered because structure diverges; its
instruments are the budgets (EV ±1, WB gain [0.80, 1.25], saturation ±30,
curve slope [0.5, 1.5]) and the population facts, not structural survival.
The budget is derived from the requested strength: 0.0 uses EV +/-0.5,
saturation +/-15, per-band +/-6, WB [0.90, 1.12], ratio 1.20 and slope
[0.7, 1.3]; 0.65 keeps the calibrated EV +/-1, WB [0.80, 1.25], saturation
+/-30, per-band +/-18, slope [0.5, 1.5] and the calibrated WB gain ratio; 1.0
permits EV +/-2.5, saturation +/-60, per-band +/-45, WB [0.50, 2.00], ratio
3.0 and slope [0.25, 3.0]. The WB rotation share and the Full cast-error
ratio left the budget in v1.18.0 with the gates that read them: what a white
balance or a cast may do to a hue is the validity law's question
(`fit::validity`), not a budget dimension. At or below
default, an out-of-budget WB remains as-shot exactly as in the pre-F1 path.
Above default, an out-of-budget WB is scalar-shrunk from as-shot along the
fitted move (log-space Kelvin and linear tint) and ships shrunk, disclosed
with its gain ratios (`FIT_NOTE_WB_BUDGETED`).
The confidence cap is the measured look-error ladder capped by the strength
budget: it is 0.50 at strengths 0.00/0.65, 0.414 at 0.85, and 0.35 at full
strength. From strength 0.85 the law's blind cells, and the brightness ranges
a population asks that the tone's shape stretched, are disclosed rather than
withheld (`VetoPolicy::Disclose`), and the report is capped while any is.
Its report therefore has one ruler: frame error, harm, confidence and disclosure
all read a structure-blind re-aggregation that preserves one-sided, sparse and
minimum-share population vetoes and, since 2026-11-07, the structural pairing —
so its J* is the per-pixel reading the terminal re-read and the floor take — over
the shared-content population, against the corresponded target, where a field
is readable (§R30 R2); the
zoned entry re-pairs nothing by mode. The structural model is carried separately
only for Full zones and the detail stage. Every Atmosphere report discloses the
structurally withheld ranges and explains that they do not constrain its bounded
atmosphere controls. Since R30 batch 1 it also states the POPULATION those
controls were read over, and since R30 R2 that population is no longer always
the whole frame. With NO usable cross-image correspondence field the population is
unrestricted and the report says so: both controls are read WHOLE-FRAME, and
how much of that population has no counterpart reads as NOT MEASURED rather
than as zero. The two controls read it differently, and since step 9 they read
it with different statistics. EXPOSURE is a ratio of two whole-frame weighted
luma medians, which pairs the two frames as DISTRIBUTIONS and so presumes both
describe the same content — the presumption selecting Atmosphere denies.
WHITE BALANCE no longer does: it is a weighted median of the PER-PIXEL log
ratio, one cloud of per-pixel colour changes rather than a ratio of two
marginals, because three independent per-channel medians on a bimodal frame
draw their halfway points from different sub-populations and their ratio is no
pixel's colour. Since 2026-10-21 the cloud is a cloud of CHROMATICITY changes:
each pixel's red and blue log ratios are taken against its own green before
any median is read (a median per channel, even of per-pixel ratios, still
draws its red and its blue from different pixels — the lantern street read tint
−29 that way and −5 as a chromaticity), and the inversion is in the engine's
own normalisation, green 1 under a pure Kelvin move: the Kelvin is the red/blue
axis, the tint the green axis against the red/blue mean of the residual at that
Kelvin, so a warm move no longer reads as green. Since v1.17.0 every step of
the fit's white balance — this inversion, the budget path, the cast hand-off,
the vouch — asks `render::WbLaw`, which under the one develop law is the
recipe's as-shot anchor and nothing more: one white-balance law, inverted as
above, whatever file the recipe came from. And the demand is read BY
BRIGHTNESS, two ways. Atmosphere's is the CONSENSUS of the brightness ranges: the cloud is read per evidence
luma range (the 17 ranges and the 1.5% share floor the evidence model already
uses; pixels with a channel maximum under 0.04 on either side carry no
chromaticity and do not testify), each range's medians go on the engine's two
axes, and on each axis the ranges asking the opposite sign of the
mass-weighted median, by at least a fifth of its size (a range asking a
sliver the other way is idle, not a second light), are weighed — where
they hold a tenth or more of the testifying mass there is no single illuminant
and the demand is nothing, otherwise it is that median — because an illuminant moves every brightness the same way and
a grade that warms the shadows while cooling the highlights is not one. The
Full solve goes one step further (2026-11-01), because it has a stage that can
carry what an illuminant cannot: its cloud is read per TONAL REGION of the
colour grade — shadows, midtones, highlights, each pixel testifying with the
weights the grade itself gives its source luma, a region under the evidence
share floor silent (`evidence::wb_axes_by_region`) — and on each axis the
white balance takes only the part EVERY region asks: the smallest demand when
they all ask the same sign, nothing when any two disagree (`wb_common`). What a
region asks past that is its own remainder and goes to the COLOUR-GRADE stage
(`fit::grade`, after the saturation chase and before the mixer and the cast
curves): each wheel is solved from its region's own paired pixels — the
region's median chromaticity change less the part every region shares, which
is the white balance's whether it shipped it or gave it back over budget, and
within the region only what every hue band shares (a band asking nothing or
the other way leaves the wheel nothing), the per-hue part being the mixer's,
whose per-band hue is solved since the same day — modelled on the region's
own pixels, admitted by the target's cells
along the colour axis or at the largest share they vouch, and held under the
strength budget's wheel ceiling (`FitBudget::grade_wheel`, v1.17.1): the
mixer's own band ceiling read as a share of its control's reach — 6 / 18 / 45
of the band's ±100 — and applied to the wheel's 0..100 Saturation, so 6 at
Strength 0, 18 at the default and 45 at 1, interpolated like the band's.
Until then the wheels obeyed only the saturation chase's ceiling (30 / 60),
which sat above what the seaside street's wheels asked at any strength, so
the grade moved about as far at Strength 0 as at 1. A shipped wheel held at
the ceiling says so (`FIT_NOTE_COLOR_GRADE_HELD`: the ceiling and the largest
Saturation the paired pixels asked for), unless the cells' share cut it
below the ceiling first, and a rescore carries the fact from the note. The seaside street is the case: its
shadows ask warm (log blue/red −1.0) and its sky and highlights ask cool
(+0.16), so there is no common part, the white balance stays as shot and the
wheels carry the split tone — where the whole cloud's mass-weighted median,
owned by the dark 85%, had shipped 40000 K at the clamp, and the sky zone that
had to undo it was cut to a fifth by the boundary gate, leaving an orange sky
under cyan clouds. The first form of the range rule took the least demand across the ranges, and one
small range could zero a frame: the night sky's near-black darkest fifth read
−0.22 against the sky's −2.7 and the stage shipped tint 100 at 5000 K instead
of the deep cool the frame asked (ΔE 5.2 → 12.6), the sunset city's blown
highlights read cool against a warm frame and the stage shipped nothing. A
demand that is the anchor itself is no demand — the stage persists nothing and
says nothing. And every point BETWEEN as-shot and the solved demand — the
strength budget's scalar, the cells' share search — is a point of the log-gain
segment inverted for its own Kelvin (2026-10-22), not a Kelvin walked in log
space with the tint scaled beside it: a tint is the green against the red/blue
mean of the residual AT the Kelvin it was solved with, and at the 2000 K search
bound the engine's red and blue do not balance about the green, so the night
sky's −100 tint shrunk to −26.8 at 4850 K turned the horizon green (ΔE 5.2 →
14.8) where the same share in gain space keeps the point on the manifold. The
Full solve reads the demand from the render AS THE TONE STAGE LEFT
IT, not from the base: tone sliders act on every channel, and the seaside
street's contrast 100 read 40000 K / −24 from the base against 17400 K / +5
from the toned frame. On the crate's own `flat_sky_to_cloud_deck` fixture, where the
land half is byte-identical between the two frames and the sky keeps its exact
chromaticity vector with only its luminance redrawn — so no pixel changed
colour at all — the marginal form read K 4400 / tint +55.2 and the per-pixel
form reads the anchor back, which is no demand, and persists nothing. WITH a field, the
SHARED-CONTENT population replaces the whole frame on BOTH sides: target
pixels no confident source cell maps onto (generated content that is not a
rendition of this frame) and source pixels whose content the target replaced
(evidence with nothing left to compare against) are dropped before the two
medians are read, and the report states the evidence mass each side kept.
Both sides, because `median(target)/median(source)` is a ratio of two
populations and moving one of them onto the shared content while the other
stays whole exchanges the mismatched pairing for a louder one — measured on a
synthetic pair whose invented region is the brighter 60% of the frame and
therefore owns every whole-frame median, where the truth is `gr/gb` 1.2181 at
0.00 EV: whole-frame answers 0.911 at +0.694, TARGET-side only answers 1.945
at −2.867, SOURCE-side only answers 0.512 at +3.593, and the shipped
two-sided cut answers 1.216 at +0.032. Since v1.18.0 the same population is the
solve's RULER as well as its reference: J*, the base candidate, the law's cells
and the report's identifiability read the shared content against the
corresponded target (`EvidenceModel::scoped`), because content with no standing
to refuse a move has none to score one — judged on the whole frame, the invented
60 % outvoted the real half's cast and the joint elimination dropped the white
balance the restriction had found (measured 2026-11-07: `gr/gb` 1.000 against
the truth 1.218).
The cut is BINARY at the same 0.5 the disclosure publishes, because the
sidecar's confidence measures trust rather than mass and a confidence-weighted
average would let a large barely-trusted population outvote a small certain
one. The mask is the very bitmap the unpaired share is counted from, projected
onto the analysis raster by the same nearest-cell rule, so the sentence and
the population can never disagree. When either side retains less than
`SHARED_POPULATION_MIN_RETENTION` of its own evidence mass — the evidence
model's own range-survival floor, 1 − `DIVERGENCE_ZONE` = 0.35 — the
restriction is REFUSED, the whole-frame medians stand, and a second sentence
says why: solving a global control on a corner of the frame is the same
failure in a different costume. Measured on the seven-pair corpus: three pairs
never reach the solve at all (Full mode consults no field), the island pair
retains 84%/76% and restricts, the calibration pair 58%/50% and restricts, and
`p37` retains 11%/7% and refuses.
The restriction moves the reference population of those two controls and
nothing else — the structure-blind ruler, mode selection, the 0.50 confidence
cap, the tone curve, the saturation chase and the per-band mixer are untouched,
and a pair with no field is byte-identical by construction rather than by
arithmetic. Since v1.18.0 the ship decisions read the population the solve
did: a white-balance axis, and the Atmosphere exposure solved on the shared
content, earns `FIT_QUANT` over the kept population's own present pixels and
is guarded there too, so the content the restriction removed vetoes neither
through the gain nor through the guard; every other control keeps the frame.
It is also a PARTIAL repair on real pairs, and the size of what it leaves is
measured rather than assumed. On the island pair it moves the white balance
4400 K/−20.6 to 4350 K/−33.1 and the bottom third's closures by less than
three points in mixed directions: linear R/B −72.93% → −75.64%, chroma
+40.28% → +40.59%, linear luma +48.08% → +48.64%. The reason is that DIFT's
confidence does not isolate that pair's replaced sky — the cells it drops are
61–69% sky against a 46–47% frame-wide base rate — and even an ORACLE
population with the sky removed by segmentation, which no shipped instrument
can identify, only reaches −35.05%. No choice of reference population in this
estimator closes that gap, because the residue is not a population defect: the
pair's whole-frame per-channel MEAN R/B ratio is 0.9991 — the target's white
balance IS the source's — while the per-channel MEDIAN ratio is 0.8293,
because on a bimodal frame the three channels' independent medians are drawn
from different sub-populations and their ratio is no pixel's colour. That is a
defect in the robust STATISTIC rather than in its population; R2 registered it
and STEP 9 discharged it. The estimator is now a weighted median of the
per-pixel log ratio over ONE population, and when the correspondence field is
readable it reads the target through that field's own remap rather than by
raw index — the same field that decided WHICH pixels are shared also decides
WHICH target pixel each source pixel is paired with, because taking the
population without the pairing is what lets a RECOMPOSED pair (the same
content, moved in frame) be read as a colour cast. What step 9 does NOT claim
is that this closes the island's bottom third: the target's white-balance
demand there is spatially OPPOSITE to its demand over the top two thirds, so
no single global gain can serve both halves, and the honest contribution is
removing a wrong-way error rather than supplying a right-way one.

The tone stage's MARGINAL arm prefers NEAR-NEUTRAL pixels (saturated ones carry
chroma-clipped luma), which rests on an identification assumption — "grey"
must name the same pixels on both sides. The PAIRED arm reads every paired
pixel since 2026-10-21: it has each pixel's own counterpart and a robust fit to
reject the inconsistent ones, so the gate chose a population there rather than
identifying one — on the seaside street the near-neutral eighth of the frame is
its shadow walls, which the target crushes (0.06–0.28 → 0.024) while the
chromatic seven eighths at the same brightness go 0.06 → 0.058 and 0.25 →
0.156; the gated map solved contrast 100 and the lower-left shadows went black.
The robust map's monotone backstop is mass-weighted isotonic regression
(pool-adjacent-violators) since the same day: the clamp it replaces lifted every
later bin to the highest earlier one, so a mask-edge bin of negligible mass
reading a target of 0.967 flattened a sky zone's whole map and a −0.18 EV sky
solved as +1.25 EV. And a pixel with a channel at the gamut ceiling (≥ 0.995)
while its luma is not is no tone reading on either side — its luma is where
the ceiling left it, not where the map sent it — so the paired arm does not
sample it: on the crate's roundtrip fixture the chromatic bands agree with the
grey band's map within 0.005 wherever no channel clips and read it 0.03–0.05
short where one does, and read anyway those pixels were the majority of their
bins, the fit followed them and contrast solved −6 against the truth's +18. A
grey pixel at the ceiling keeps its say. Since v0.26.0 (R17) the marginal arm's assumption
is policed by three conditions in `tone_cdf_pair`: per-side sample floors, the
1.75× share-ratio ceiling, and a **misprediction gate**
(`neutral_gate_misprediction`) that scores the gated evidence map against the
shared class's own empirical pairing — the one exception to the
statistics-only rule, and a deliberate one: it reads coarse CO-MEMBERSHIP at
equal thumbnail index (same-frame pairs on the same 384-edge grid) as a
diagnostic, never as pixel evidence, and it fails OPEN — under broken
registration the metric slides toward 0 and the older gates stand alone (the
share ratio is alignment-free, which is why both detectors stay: measured on
the archive, one real pair is caught only by the misprediction gate and the
misaligned class only by the share gate).
Any condition failing falls the solve back to full-pixel CDFs on both sides.
This is what un-murked the live pair the share gate had waved through (its
target re-hued a quarter of the source's neutral class — the pale sky — into
vivid blue; the gated map then darkened every upper-mid by up to 22/255 while
the scalar claimed victory). The residual tone curve places its knots
uniformly in the LUT's OUTPUT domain (inverted through the LUT) rather than
uniformly in raw input, because the curve's input axis is the engine's output
and a steep camera base compresses fixed-x samples into 38-u8 gaps whose
piecewise-linear chords sag ~10/255. `--zoned`
([`src/fit_zoned.rs`](../src/fit_zoned.rs)) is one automatic local-fit entry:
it fits globally first, then uses mutually exclusive producers. Successful
segmentation adds up to four disjoint semantic class bitmap corrections (one
OneFormer inference per frame); each accepted region selects Full or Atmosphere
independently and confidence is the minimum of global confidence and the worst
accepted-region confidence. The historical two-region route is the default;
four regions are opt-in through `--regions 4` or the GUI control. A disabled or
unavailable sidecar instead runs the pure-Rust range pass
([`src/fit_zoned/range.rs`](../src/fit_zoned/range.rs)); if neither
producer keeps a correction, the global fit ships unchanged. Segmentation
success does not derive range bands. The same structural statistic independently selects **Full** or bounded
**Atmosphere** policy for each zone; structural divergence never drops a zone
by itself. Every candidate must preserve mask-weighted texture energy and
clipped-luma share; the same analysis render also feeds a boundary-continuity
gate that reads the luma bow only in the mask's 5%-95% transition band, then
applies the largest shared, direction-preserving differential shrink `k`
inside its calibrated budget. Since step 9 that bow is the bow the correction
INTRODUCED: the same band on the render WITHOUT the correction is subtracted
first, and it is TRANSPORTED through the settled sky's own linear multiplier
before it is — `encode(M · decode(L))` with `M` the settled sky's linear
ratio — because every zone dial is multiplicative in linear light, so a band
pixel carrying a content rim above the settled sky moves MORE in absolute luma
under the same multiplier and a plain difference of differences would charge
that to the correction. On a hazy 12x4 probe under ONE multiply applied to the
whole frame, where no seam exists by construction, the plain difference reads
+0.0201 at a +1 EV dial (1.68x the budget) and the transported difference
reads exactly 0.0000. The reading is ranked by MAGNITUDE at the 90th
percentile, exactly as the cross-boundary step already ranks its own samples
and for the same reason: a correction that darkens its side of a border is as
visible a seam as one that brightens it. Before step 9 the rim was ABSOLUTE —
measured against the settled sky alone with no reference at all — so a bow the
scene already carried under the feather was charged to whatever correction
happened to be under test; on the island pair that dropped BOTH zones for a
+0.060 reading of which `k=0`, no local correction, still left +0.058.
Consequently the drop branch (`k=0` still over budget) is now an INVARIANT
rather than a policy branch — `k=0` zeroes every additive dial and drops every
gain, so the `k=0` render must reproduce the reference exactly — and it is
kept, and asserted, because a deleted branch cannot catch the engine bug it
now names. That ruler needs a transition band to read, so it serves the
FEATHERED segmentation masks only. Every hard-edged raster — spatial tiles
and free masks, written 0/255 — is measured instead by the CROSS-BOUNDARY STEP:
paired samples 1.5 px either side of the mask's 50% contour, `(inside minus
outside)` on the corrected render minus the same difference on the render
WITHOUT the correction, ranked by magnitude at the same 90th percentile.
Differencing against the uncorrected render is what makes a subject edge lying
under the mask border cancel on BOTH rulers, so only the discontinuity the
correction itself introduced is budgeted. The two constants are SEPARATE
(`ZONE_BOUNDARY_RIM_MAX`, `ZONE_BOUNDARY_STEP_MAX`), both `0.012` today:
they were one constant until step 9, which meant re-deriving either ruler's
budget silently re-tuned the other, and the island's three accepted tiles
sit 1.7%-3.3% below the step ceiling where that would have moved them.
Since v1.18.0 the gate's composed-frame re-check is one law for every family
(`fit::ships_local`): the candidate earns `FIT_QUANT` on its own pixels and
the composed frame may not rise by more than `FIT_QUANT`; a tile refused
after the rulers negotiated its strength reports the strength and reading
they settled on. Until then each family carried the tolerance its caller had
admitted the candidate on — spatial tiles and free masks 0.0, a semantic
region `ZONE_GLOBAL_REGRESSION_TOL` = 0.02 (until 2026-10-22, 0.0 for every
family) — and the allowances could add.
Since v1.2.2 the step constant is a CEILING rather than a flat budget:
0.012 was calibrated where neighbourhood contrast masks a discontinuity of
that size, and a measured tile seam in clean sky sat exactly on it at 7.8
sigma over a mask-free neutral control. Each crossing is therefore charged
against its own per-crossing budget — since R40 (v1.6.0) the scene's own
DISCONTINUITY at that crossing, clamped to `[BOUNDARY_STEP_FLOOR = 1/255,
ceiling]` (`discontinuity_budget`) — and the gate compares the charged 90th
percentile alongside the still-disclosed raw step. A crossing on a scene
edge that reaches the ceiling is charged its raw step bit-for-bit, so
textured borders are governed by exactly the number they were governed by
before; a crossing in smooth sky must fit inside what its own
neighbourhood can actually mask, and a smooth gradient masks nothing.

The zoned fit's source is `src/fit_zoned.rs` and the files under `src/fit_zoned/`.
Through v1.6.5 the root was one file of 11,388 lines beside the children it
already had (`field.rs`, `range.rs`, `spatial.rs`, `semantic.rs`, `subzones.rs`,
`freemask.rs` and their own files); it is now the module doc, the imports, the
`mod` declarations and a re-export of every moved item in the visibility it had
(no `fit_zoned::` path changed), and the code sits where its stage sits:
`limits.rs` (the layer options, the zone share and pixel floors, the per-zone
budgets, the boundary maxima, the acceptance ratios), `zone_fit.rs` (fitting one
zone: modes, moments and dials, the saturation step, gain
shrinking, local quality, the shrink of a zone's corrections, the zone error and
luma CDF), `boundary.rs` (the boundary ruler: readings, crossing samples and
step frames, the line walks, cell sums and shares, the rims and the steps a
zone's edge may show), `joint.rs` (the joint family: luma bands and chroma
classes, the far-error cause, joint buckets and readings, the family's own
acceptance ladder), `entry.rs` (the entry points: the seeded and multi-region
solves, the paired layout, the local sequencer, raster release, feather widening
and the refinement notes), `regions.rs` (semantic regions: multi-class
segmentation of both renditions and attaching the regions), `attach.rs` (the
divergence and attachment records, segmentation of both renditions, and
`attach_zones` with its divergence gate), `accept.rs` (the accepted-zone record,
the refusal of shrunk zones, the boundary gates and the attached note),
`one_zone.rs` (`attach_one_zone`: the per-zone solve and its acceptance, the
zone confidence slope), `detail.rs` (per-zone local-contrast matching: the
band readings at the engine's texture and clarity radii, the pairing gate, the
closed-loop slider solve and its gates — see **Per-zone local-contrast
matching** below), `rasters.rs` (the centroid, the colour and tone refusal
classifiers, the mask weights) and `tests.rs` (the module's own tests). The
split moved code and did not edit it: beyond visibility and the two lines of
the one test that read the file as text, every non-blank line of the old file
lands once in the new ones.

**R40 (v1.6.0): the hard family reads discontinuities, not 3-px
differences.** Until R40 each crossing's reading was the plain `(inside −
outside)` difference over 3-px feet, its budget the larger of the scene's
own step over the same feet and `BOUNDARY_STEP_SHAPE = 3` times the
correction's own same-side slope, and the R37 allowance the target's own
step there. All three call a smooth GRADIENT a discontinuity, and the
reference pair's re-fit at 0.85 showed what that buys: a per-crossing dump
of the accepted `r1c0` reading (2026-09-22) found the tile's sky-side
crossings introducing +0.009 luma (2.3 codes) against a context of
0.005–0.007 that was the sky's own 3-px gradient, an allowance of 0.0055
that was the difference between the target's sky gradient and the source's,
and a charged p90 of 0.0102 — under the 0.012 ceiling, so a visible pale
block was accepted at `k = 0.134` with every gate green (R39 keeps it too:
the residual its acceptance read improves under the shrunk tile). The ruler
now reads every frame's crossing as `disc(F) = (inside − outside) − F's own
trend`, the trend being the mean change per baseline over a flank
`STEP_FLANK_BASELINES = 2` baselines (6 px) beyond each far foot on its own
side of the contour (a missing flank contributes nothing; with neither, the
plain step), so a gradient reads ~0 on every frame and a jump reads its
height; the reading is `disc(rendered) − disc(reference)`, the budget
`|disc(reference)|` clamped to the floor and ceiling, the R37 allowance the
target's own discontinuity pooled per cell as before, and there is no slope
term — a correction that ramps is not a discontinuity in the first place
and reads ~0 under the same de-trending, so it needs no credit to stay
whole. Six-pixel flanks rather than three because the de-trended reading's
own rounding noise must stay under the one-code floor (per channel 6.5/12
code² of variance, p90 ≈ 0.94 code; 3-px flanks would read 1.17) and
because the first baseline out is the resample-and-refine collar the seam
itself wears. `crossing_budget`, `crossing_slope`, `colour_slope_credit`
and `BOUNDARY_STEP_SHAPE` remain the SOFT family's.

**Both mask families now charge, against the same per-crossing budget, read
off the same three frames.** Until this batch the soft rim ruler DECLINED,
on the argument that it samples only inside a feather "where the correction
is a ramp by construction". A real desert-dusk pair falsified that. The
OneFormer sky raster is the model's own soft class probability
(`python/segment.py`, "edges come pre-feathered"), so in featureless haze its
5%-95% band is whatever the model emitted — two or three analysis pixels —
and a flat ceiling let the shared shrink park the correction exactly on it:
the CLI disclosed `introduced transition rim 0.021 to 0.012 luma after shared
differential shrink k=0.592 (budget 0.012, 691 measured transitions)`, and the
finished 2048-px render carried a 0.013-0.016 luma step across the 50% contour
in smooth haze (p50 0.018 with the mask against 0.005 without, 8-px stand-off,
154 columns) — 3-4 codes of 255 in a gradient with nothing to hide them. The
hard family's own ruler would have budgeted that same neighbourhood at ONE
code. `boundary_rim` therefore takes the same `StepFrames` the step ruler
takes and charges each transition against `max(|scene's own luma change
across the transition band on the reference|, BOUNDARY_STEP_SHAPE × the
correction's own same-side slope read outward from the 50% contour on the
frozen k=1 candidate, minimum over two consecutive baselines)`, clamped to
`[BOUNDARY_STEP_FLOOR, ZONE_BOUNDARY_RIM_MAX]`; `rim` stays the raw p90 for
logs and pinned triples, `charged` is what the gate compares. The scene term
spans the whole BAND rather than the hard ruler's 3-px feet, because the
quantity being budgeted is not a 3-px step: it is how far the treatment
inside the band falls short of the settled treatment, which the band's whole
width carries. The slope term is read from the CONTOUR outward, exactly where
the hard ruler reads it, and that placement is what makes a wide alpha ramp
earn credit (the probes stay inside its own ramp) while a two-pixel one earns
none (they land on the settled plateaus). One contract for both families: no
seam larger than what the scene itself carries at that place — the band's
own variation for the soft family, the scene's own discontinuity for the
hard (R40) — floor one code, ceiling 0.012.

**A step the target itself carries is not a seam (R37).** The ceiling was
absolute: whatever a crossing's context earned, nothing could introduce more
than 0.012 luma there — and on the reference desert-dusk pair the target's own
horizon steps +8.4 codes at the median (+15.3 at the 90th percentile) against
the source's +3.0, so the two acceptance rulers — |render step − target step|
and |introduced step| — contradicted each other by construction. Both rulers
now take the paired target at the analysis geometry (`StepFrames::target`;
`boundary_rim_toward`, `boundary_step_toward`, `enforce_boundary_gate_toward`,
`BitmapBoundaryInput::target_boundary`): the target's own difference in
differences at a crossing — for the soft family, its own band shortfall
through its own settled-sky transport — is what the correction may reproduce,
and only the UNASKED part is charged (`unasked`: nothing while the introduced
step goes the target's way and no further, the overshoot past it, the whole
step when it goes the other way; zero asked reduces bit-for-bit to the rule
above, so `k=0` still reads exactly 0.0 and the bisection keeps its
invariant). The target's texture is re-synthesised where the zoned fit runs,
so at one pixel its step is that texture's noise — twelve codes on the
reference pair's horizon, the size of the correction's own step — and a
per-crossing sign vote of it is a coin flip even where a cell's mean stands
thirty standard errors out (385 of 718 crossings agreeing, measured
2026-09-11). The allowance is therefore a per-cell MEAN: every band pixel
(soft) or crossing (hard) adds the target's own step, the frozen k=1
candidate's and the render's to its 12×8 evidence cell (`CellSums`), and a
cell's SHARE — mean target step over mean candidate step — is honoured only
from eight crossings, with both means at least one code, the target moving
the correction's way and its mean at least two standard errors from zero
(`cell_share`, `TARGET_STEP_MIN_CROSSINGS`, `TARGET_STEP_SIGMAS`,
`BOUNDARY_STEP_FLOOR`); a coin-flip boundary allows nothing. A share rather
than a pooled step because a zone dial is multiplicative in linear light —
its step grows with the base level along one cell, and a pooled absolute
step left the brighter half of every cell charged for a horizon the target
carries at exactly the candidate's height — and the allowance it yields,
share × the crossing's own frozen step, holds still through the shrink
bisection exactly as the slope credit does. The pass sentences print the
asked rank beside the charged one (`of which the target's own boundary asks
{asked}; the unasked part context-charged {charged}`), the free-mask
attachment note too. The no-target forms (`boundary_rim`, `boundary_step`,
`enforce_boundary_gate`) survive as the test-only rulers the context-budget
pins above measure. Pinned on both families
(`a_step_the_target_itself_carries_is_not_charged_as_a_seam`,
`a_tile_edge_the_target_itself_carries_is_not_charged_as_a_seam`): the
candidate as its own target is charged exactly 0.0 and kept at k=1; the
untouched frame and the opposite dose charge bit-for-bit what the context
rule charged; half the dose sits strictly between; a coin-flip target charges
exactly the no-target bits; and
`a_cell_share_needs_a_quorum_a_mean_its_noise_cannot_hide_and_a_code` pins
the vote itself — a five-code mean honoured from forty pixels and refused
from ten. On the reference pair this allows the sky zone nothing in the hazy
middle of its horizon, and correctly so: there the target's band is
relatively BRIGHTER than its settled sky — a glow — the opposite of a
feathered uniform correction's shortfall, and what that horizon asks for is a
band. That is where the same measurement changed an outcome: the sub-zone
trial rulers (below). The reference pair's numbers are in the R37 ledger
entry.

**The soft ruler reads footed transitions only, and colour through a one-code
dead band (2026-10-22).** Across the 11-pair battery all 22 zone verdicts
bound on the COLOUR charge, every one parked at the 0.012 ceiling, and the
charge was rounding: a single channel's step is the difference of two 8-bit
renders, and raw colour steps of 1–1.5 codes charged ×3 at the one-code floor
budget fill the whole ceiling. `reading_of` therefore charges the colour step
through `sign(v)·max(|v| − BOUNDARY_STEP_FLOOR, 0)` (`colour_dead_band`, both
families, since both rank through it); luma — three quantisations averaged,
sub-code resolution — and the raw `colour` rank the disclosure prints are
unchanged. And `boundary_line_rims` now skips a band with no feet — both
settled ends on one side of the contour (an alpha dip inside the zone, a bump
outside it) or one end on the frame edge — whole: no crossing sample and no
contribution to its cell's `CellSums`, so the R37 cell means, and the
sub-zone trial rulers' `rim_cell_gaps`, are read from footed transitions
only. Such a band is not a transition between the two sides, its context
cannot be read, and reading it as 0 was the harshest reading there is.
Measured: the neon street's building had 62% of its 4224 crossings unfooted
(49.6% in-in, the mask's alpha holes on its sign letters), 93% of those at the
floor budget, and 196 of its top-5% 212 unfooted; the same pair's sky had 63% of 1655
unfooted and its top 5% all unfooted, while on the footed tree line the target
carried the candidate's own red step (−0.0995 against −0.106) and every cell
still asked 0, its mean diluted by the unfooted band pixels. An interior alpha
dip is the mask stage's question (`mask_refine`'s confidence-hole filling);
the hard ruler still reads tile contours, and the ceiling, the 90th
percentile, the luma floor and the `cell_share` rules are untouched.

**The soft ruler's owed treatment is the correction's own law where the gate
can render it (2026-11-10).** The transport above — the settled side's median
multiplier in linear light — is exact for a dial that is one multiplier and
for no other, and the mask Color tint is not one: its move is set by each
pixel's own level through the lightness window. On the app's own render of a
sky tint of 30 at hue 200 and nothing else, refitted with the same sky raster,
the candidate matched the target to 0.0001 of a channel over the settled sky
and the frame read 0.0008, and the multiplier form read red steps of up to
0.075 inside the feather, either sign from one pixel to the next; pooled as
cell means the target's own step came out under one code, the R37 allowance
bought nothing on 155 of the 193 crossings charged past the ceiling (of 544),
and the gate shipped the tint's colour dials at 0.38 — a tint of 11 for the 30
that was set, the frame at 0.0155. The semantic sky/land gate therefore hands
the ruler the EXACT treatment (`boundary::Owed`, `accept::semantic_full_sides`):
the same recipe rendered with one side's zones at full weight over the whole
frame and the other side's absent, two more analysis renders a candidate,
mixed by each band pixel's content share in linear light exactly as the
multipliers were. The paired target has no recipe to render, so its own step
is read against the candidate's exact treatment re-levelled by the gap between
the two frames' settled multipliers: a target that carries the candidate's law
reads the candidate's step, bit for bit where the two frames are one. For
exposure and the colour gains the two forms agree to the renders' rounding;
the band gate, whose corrections name no two sides, and the no-target fixtures
keep the multiplier transport. The ceiling, the dead band, the cell quorum,
the two-sigma line and the bisection are unchanged. After the change the same
frame keeps the tint whole (30 at 200 at `k = 1`, the frame 0.0008; the colour
charge's 90th percentile 0.0114 against the 0.012 ceiling), pinned without a
global solve by `the_zones_alone_on_the_base_carry_a_mask_colour_tint_whole`
and, on a law no multiplier describes, by
`the_soft_rim_reads_a_law_that_is_no_multiplier_through_its_own_full_treatment`.

**The render delivers the share the ruler owes (v1.18.0, J149).** Until
v1.18.0 the mask pass blended a band pixel by the mask's area weight and this
ruler was the only place the light form lived. Where a dim side was lifted
far more than a bright one it read the rim that drew — on the night pair
0.092 luma against the 0.012 ceiling — and the R37 allowance credited it to
the target's own boundary (which asked 0.324), whose re-synthesised band
carries a large step of its own in the same direction. The mask pass now
delivers that share itself (the mask pass, above), reading a raster's two
sides where the raster is flat and not by this ruler's two thresholds;
`boundary.rs` takes the reach and the light fraction from `render` and pins
its one-code floor to the renderer's at compile time. The ruler itself is
unchanged: it still says what a band pixel is owed and measures what was
rendered against it.

**Both rulers also read COLOUR, charged identically.** The same difference in
differences is taken per channel — for the step ruler on R, G and B directly,
for the rim ruler through a per-channel transport `M_c` — and the crossing
reports the largest of the three magnitudes together with the channel that
produced it, which is then charged against THAT channel's own context. The
gate compares `max(charged luma p90, charged colour p90)`
(`BoundaryReading::gated`), and both colour ranks ride in the disclosure
beside the luma ones. A luma-only ruler reads a coloured halo as 0: gains
that reproduce a target's mean colour can hold luma601 inside one code while
moving one channel several, which along a mesa silhouette is exactly the
artefact the eye picks up first.

That is not only an argument: it is what moved a repository fixture. The
`sky+land` pair in `every_accepted_fixture_zone_still_passes_the_boundary_gate`
asks for wide per-channel gains ([0.60, 0.63, 0.67] source to
[0.92, 0.72, 0.48] target), and its verdict changed under this batch while
`sky` — a photograph — did not move by a bit. Both fixtures put a real scene
step under the contour, so on both the luma budget saturates and the charge is
inert (`charged` equals the raw rim on every row); what the luma ruler read as
a 0.019 rim shrinking to 0.012 was carrying a colour rim the same size, and
ranking `max(charged luma, charged colour)` runs the shrink on until the
COLOUR p90 reaches the ceiling: `k` 0.852 to 0.088, kept luma rim 0.012 to
0.002, colour rim on 0.012.

One instrument note rides with that (soft family; the hard family stopped
reading a slope at R40). A single channel's `u1` is a difference
of two 8-BIT renders, so its slope over the 3-px baseline quantises to whole
code values and the min-over-two-baselines rule reads 0 on a ramp that is
plainly there; luma is the same measurement with three independent
quantisations averaged, so it resolves the SAME shared alpha ramp sub-code.
The channel slope is therefore floored at the luma slope
(`colour_slope_credit`) — a lower bound on the correction's own shape, never
an invented credit. Without it the budget stops cancelling the channel ratio
and a pure EXPOSURE dial over a warm field is charged as if it were a halo:
measured on `shoulder_fixture(32.0, 0.37)` under the pre-R40 hard ruler, the
accepted shrink fell 0.24536 to 0.14795 and the kept step from two code
values to one.

**The range family still declines, and for a reason that is not an assumption
about shape:** `range_transition_rim` admits only crossings whose REFERENCE is
already smooth and then reports the RENDERED gradient there, in whichever
coordinate the band it is reading is made of, so the scene's own variation
sits inside the reading instead of being differenced away. It builds its
`BoundaryReading` through `BoundaryReading::uncharged`, whose colour ranks are
0.0 because the per-channel ruler was not run — not because a colour seam was
measured and found absent.

**A budget can only take strength away, so the other half of the fix adds
ramp.** `mask_refine::widen_smooth_feather` runs on the SOURCE semantic raster
in both semantic producers, beside the guided refinement and before any
boundary reading is taken. Within a collar of `2 × cap` px around the mask's
50% contour it measures the GUIDE's own change over a `cap / 4` probe
distance — the box-averaged guide here against the same average `probe` px
away along either axis — and compares it to ONE CODE, the rule
`BOUNDARY_STEP_FLOOR` is built on, read on the guide instead of the render. A
DIFFERENCE of smoothed values rather than an average of |gradient|, because
the second does not cancel: an 8-bit gradient IS a staircase of one-code
steps, whose |gradient| averages to something near the threshold however wide
the window, so a rule built on it would refuse to widen exactly the
featureless haze it exists for.

The credit falls linearly from 1 at a perfectly flat guide to 0 at one code,
is read ON the 50% contour, and is then carried out to everything the
broadening kernel reaches by taking the SMALLEST credit in reach
(`mask_refine::spread_min`, the graded twin of the collar's dilation).
Smoothness is a property of the CROSSING, not of the pixel being written:
nine pixels to the flat side of a mesa silhouette the guide is perfectly
smooth, and a rule that read the guide where it writes would widen that flank
while the silhouette itself stayed pinned — a stepped profile, and a worse
boundary than the one it started from. (Measured on the split-guide fixture
before the propagation landed: the silhouette row came back with alpha 3/255
nine pixels out where the original mask had 0.)

The delivered alpha is then `alpha + credit × (box-blurred alpha − alpha)` at
a box radius capped at `FEATHER_CAP_SHARE = 3%` of the mask's own height, so
the ramp it delivers is about 6% of the frame — a SHARE, so the rule needs no
rescaling between the analysis grid and the raster the PNG is written at, and
a BRACKETED one: the transition-band ruler reads the correction's shortfall
at the 50% contour, `(1 − ZONE_BOUNDARY_MID) = 0.5` of the settled height,
which a wider ramp does not reduce, while a ramp `W` analysis px wide earns
`BOUNDARY_STEP_SHAPE × (3-px baseline ÷ W)` of that height back as slope
credit and earns it only where the ramp persists past two consecutive
baselines. Below ~14 analysis px the second baseline lands on the settled
plateau and the credit is refused; above ~18 the credit falls below the
shortfall it has to pay for. Where the guide has an edge the credit is zero
and the alpha is untouched, so silhouettes stay crisp; where it is
featureless haze the same correction height is delivered over a ramp several
times wider, which divides the per-pixel step by the same factor without
taking any strength away. Coverage is conserved inside
`COVERAGE_DELTA_MAX`, nothing outside the collar may move, and the operation
abstains — with its own `MASK_FEATHER_WIDENED` / `MASK_FEATHER_ABSTAINED`
disclosure — when nothing is smooth, when the widened bytes would be
identical, or when either conservation law fails. Hard rasters (spatial tiles,
free masks) are never widened: they are 0/255 by construction and the
cross-boundary-step ruler is reading exactly that.

Order matters and is enforced by placement: the widening runs FIRST, so the
gate measures the mask that will actually be rendered, and so the widened ramp
earns slope credit against the budget above — the two halves of the fix
compose instead of each taking strength away. Measured on the 64x256 haze
fixture at +0.30 EV (`FEATHER_WIDENING`, printed by
`widening_the_feather_first_buys_back_the_charge_the_budget_takes`): a 3-px
segmentation feather reads `rim 0.0235`, is charged `0.0720` — 3.06x, which is
the whole `ceiling / floor` exchange, because a flat neighbourhood earns
nothing but the floor — and the shared shrink keeps `k = 0.142`. Widen the
same feather first and the rim is UNCHANGED at `0.0235` while the charge falls
to `0.0240`, 1.02x, and the shrink keeps `k = 0.526`: **3.7x the strength, at
the same 0.012 ceiling**. Not `k = 1`, and the reason is the instrument rather
than the fix: the transition-band ruler reads the correction's SHORTFALL at
the 50% contour — the ramp's height, which a wider ramp does not reduce — so
what widening buys back is the slope credit, not the reading.

**The range family's half of that sentence is measured (2026-09-01), and it
holds for a reason the step ruler does not share.** `range_transition_rim`
never differences the scene away: it admits a neighbouring pair only where
the REFERENCE crossing is already smooth (`|Δl| ≤ 2.5/255`) and then reports
the RENDERED gradient there, so the scene's own gradient sits inside the
reading and is spent before the correction adds anything. That argument was
already in the tree — the comment inside `range_transition_rim` has said
since v1.2.2 that a graded context here is capped near 2.5/255 by
construction and therefore has no dynamic range; what 2026-09-01 adds is the
measurement behind it and a test. Charging this ruler the way the step ruler
is charged would OVER-tighten it, not loosen it: the v1.2.2 charge is
`raw × (MAX ÷ budget)` with `budget` clamped at or below `MAX`, so the
multiplier is ≥ 1 by construction and can never weaken a gate; and here the
context term is the admitted crossing itself, capped at 2.5/255 = 0.0098 and
so always under the 0.012 ceiling, which would collapse the pass condition to
"scene + correction ≤ scene" — no steepening admitted anywhere.

What the budget buys is a **p90**, not a per-crossing cap. The reading is the
90th percentile of |signed bow|, so a tenth of the crossings rank above it
and are not bounded at all. At that rank the widest crossing the window
admitted on either real pair measures 0.00978 luma (2.49 codes) against the
budget's 3.06, so where the scene already sits at the top of the window a
correction adds 0.57 of a code and no more, and where it is flat the ceiling
is the whole 3.06 — 1.22× the steepest crossing the window is willing to call
smooth. The measured maxima sit above both, as a p90 gate permits:
calibration 0.00978 → 0.01217 (1.24×), viaduct 0.00978 → 0.01407 (1.44×, i.e.
1.09 codes added at that one crossing, past the 0.012 budget itself).

Driven first-party with segmentation and correspondence made unavailable so
`match --zoned` takes the fallback, a band attaches on the calibration pair
(luma [0.471, 0.765], −0.56 EV) and on the stone viaduct (luma [0.118,
0.882], −0.80 EV and saturation +23); the Cornwall pair attaches none. TWO
RASTERS are in play and the table says which. The ENGINE gates on the 384-px
thumbnail it develops itself, and disclosed `k=1.000` over 18 651 and 1 214
crossings. The readings below are a transcription of the same statistic over
a full-resolution develop downsampled to a 384-px long edge, on the basis the
engine passes it — `&global_px`, the globals-only twin with no range masks.

| transcription, twin basis | calibration | stone viaduct |
|---|---:|---:|
| crossings | 18 297 | 1 224 |
| uncorrected p90 (max) | 0.00392 (0.00978) | 0.00874 (0.00978) |
| delivered p90 (max) | 0.00230 (0.01217) | 0.00857 (0.01407) |

The correction moved the RANKED reading down on both pairs. The delivered
transitions are ramps rather than steps: over the populated 1-code bins of
the delivered transfer (twin luma → delivered luma at 1200 px) the
calibration band shows 0 reversals in 30 bins with a minimum slope of +0.019
and a maximum of +0.964 — compressive, 30 input codes into 9.9 delivered ones
with 9 of the 30 bins under slope 0.1 — and the viaduct 0 in 19 with +0.855.
The same estimator over the zero-weight control region, where the true slope
is exactly 1.000, reads +0.942 to +1.039: a ±0.05 noise floor, which puts
+0.019 one noise unit away from a reversal and is why the magnitude-blindness
below is registered rather than dismissed. `scripts/rim_overshoot.py` reads
mean 0.0006 / p90 0.0018 / max 0.0082 luma at the calibration transition,
against its own control of exactly 0.0000.

The seam-style statistic that decided v1.2.2 does not decide this one, and
its own numbers say why. Stepping across the calibration band's contours in
8-bit codes at 1200 px, all four measured rows: lo_outer +9.05 codes at
z +10.08 on the twin basis but +2.83 at z +1.94 on the neutral one; lo +7.18
at z +6.99 twin and +8.28 at z +8.92 neutral — with p90 |·| 22.84 codes, 26.8
times the control's sd of 0.853. A fivefold swing at ONE contour between two
honest bases is itself the evidence that the reading is basis-dependent. A
tile edge is an arbitrary rectangle laid across continuous sky, so any step
there is an artefact; a range edge IS an iso-luminance contour of the
photograph, so a difference across it is the correction doing its job — and
the transfer above shows the ramp compressing (maximum +0.964 inside it), so
those 9 codes are the scene's own gradient being flattened rather than an
induced step. Beside the v1.2.2 seam table (neutral +0.15 codes at 1.3 σ, the
v1.2.1 tile +1.59 at 7.8 σ, the fix +0.92) the range family is a different
SHAPE of thing, not a smaller number of the same shape.

Two limits go on the record with it. The mask-free spatial ruler is not
applicable at the viaduct's contour, by its own numbers — its 60 px plateau
windows must bracket the transition, and there the band's own spread (40.4
codes) exceeds the plateau gap (22.1) on 201 of 231 columns. And this ruler
ranks MAGNITUDE, so it cannot tell a preserved gradient from an inverted one
of the same size: on a synthetic 16-bit grey ramp a 1.5/17 band reverses from
−0.56 EV (a 2-code dip, 26.5 codes at −1.50) and a 1/17 band from −0.35 EV,
while `rim_overshoot.py` reads max 0.0000 over its full n = 1024 on every one
of those MEASURED rows, because the difference it ranks stays monotone. The
widest ramp the producer emits (2/17) was unmeasurable by that instrument on
that probe rather than measured clean — it needs 180 px of margin each side
and the probe's locator landed exactly on row 180 of a 512-row frame, so every
column was rejected and n = 0.

v1.2.4 re-cut the probe and closed both gaps. The frame is 64 x 1020 with a
4/17 band, the mask-free instrument's own 60/60/60 geometry is ported into the
test, and the band's luminance POSITION — the third axis the old probe pinned
— is swept over five values, so every cell returns n = 64 of 64, the 2/17 rows
included. Over 3 ramps x 5 EVs x 5 positions the mask-free ruler reads 0.0000
in all 90 cells while the delivered tone order inverts by up to 38 codes; the
widest ramp is the safest of the three at every cell and still inverts from
−0.80 EV upward, and position alone moves one row from 0 to 6 codes. The
answer ships with the measurement instead of after it: `range_transfer_reversal`
reads the depth of the delivered transfer's non-monotone excursion and
`enforce_range_boundary_gate` applies it beside the rim, shrinking a band that
inverts the tone order to the largest amount that does not
(`RANGE_TRANSFER_REVERSAL_MAX` = 0.5/255; the control reads exactly 0.000000 in
all 15 of its cells and both real pairs read 0). The rim ceiling itself is
unchanged and was never what was wrong.

For the step family a reading of ZERO measured crossings is a refusal, never
a pass — until 2026-08-30 the rim ruler returned `0.000` from an empty
transition band for every hard raster ever gated, and the gate read that as
comfortably inside budget. A zone then ships on ONE law (v1.18.0):
`fit::ships_local` — it earns `FIT_QUANT` of the objective on its own present pixels, and the
frame is a guard that may rise by at most `FIT_QUANT`; an Atmosphere zone also
may not leave its own pixels worse. The kept zone says so with
`ZONE_SHIPPED_ON_OWN_PIXELS` (own before / after, frame before / after). The
four moments arms it replaced (halve the zone error, land at the 0.02 matched
floor, be strictly better by 0.012 with a still frame, land the luma
distribution) were the display objective's readings ANDed with that law; on the
night pair's land they refused a band whose own reading gained 11.7 `FIT_QUANT` while
the frame improved. The texture gate (`ZONE_TEXTURE_MIN`) stays: it is a
structure do-no-harm, not an objective. A zone already inside the
observed matched DOMAIN (≤0.012, same EV companion) is left alone with an
honest "already matches" note instead of being dialled, regressed, and
reported as a dropped improvement; every zone above it is attempted, so
nothing fixable is declined untried. The GUI's **反推 / Reverse-fit** action drives the
same two entry points (`fit_recipe`, `fit_recipe_zoned`) and lands the
result as an editable variant.

The fallback range producer reuses the global fit's 17 rank-paired luminance
evidence bins. After the global render it joins contiguous signed residuals at
`0.03`, keeps at most four evidence-supported runs, and discloses every merge
or per-band abstention. Each accepted band is fitted once, in ascending-luma
order, through the same robust weighted estimator, correspondence composition,
share/mismatch/already-matched/local-quality gates, and frame guard
as a semantic zone: since v1.18.0 both ship on `fit::ships_local`, earning
`FIT_QUANT` on their own pixels while the composed frame may rise by at most
`FIT_QUANT` (until then semantic zones carried a `0.02` drift insurance and a
range band zero drift tolerance). Source weights are
re-derived from the current rendered stack before each fit; overlapping
estimator ramps are normalized to sum to at most one, while the correction's
movement coverage remains its own raw, pre-normalization range ramp. Ramps span
one to two bin widths, and one final value-transition gate
applies a shared direction-preserving bisection shrink against the range
path's own `0.012` rim budget (`RANGE_BOUNDARY_RIM_MAX`, which has always been
its own constant). A native correction uses `MaskRole::Custom`, a deterministic English
name, and the full-frame sentinel `Linear { zero_x: 0.5, zero_y: -0.8,
full_x: 0.5, full_y: -0.4 }` intersected with `RangeMask::Luminance`; the XMP
reader and writer therefore need no new grammar.

**The second range family partitions by colour (v1.2.4).** A hue band is a
population like a luminance band, so it is produced by the same machinery and
judged by the same gates. `derive_colour_bands`
([`src/fit_zoned/range.rs`](../src/fit_zoned/range.rs)) walks the eight ACR hue
bands the evidence model already carries, stays silent on any band already
inside the observed matched domain (`ZONE_MATCHED_ERR`), and then has to clear
FOUR independent guards against the circularity a hue-shifting edit creates by
depopulating its own band on the target side. The FROZEN evidence verdict must
be two-sided (`evidence_refusal`, the same call the luminance family makes);
both DELIVERED populations must clear the shared `0.015` two-sided floor on the
frames the mask will actually be applied to, because the global stage may have
moved hues since the evidence was frozen; `attach_one_zone` re-scopes the
evidence over the mask's OWN population and withholds the colour class when the
hue bands that population moves are unsupported; and — because ONE mask is
derived from the source band and read on BOTH frames — a move large enough to
carry the target's pixels out of that mask leaves the two shares past the
shared 2:1 composition gate, and the band is refused rather than fitted against
a population that is no longer there. A band that survives is keyed to its
members' weighted mean colour at their `ZONE_BOUNDARY_PERCENTILE` chromaticity
radius — the same percentile the boundary readings are budgeted at, so the mask
and the gate agree on which members are the body of the band — stopped before
that ball can reach neutral, and emitted as `RangeMask::Color` against the same
`RANGE_HOST` sentinel: `Type="1"` with `crs:ColorAmount` and a `PointModels`
sample in the sidecar, a grammar the reader and writer already carried. The
four-band cap, the ranking (residual weighted by two-sided share), the rim
budget, the composed-frame guard (`FIT_QUANT`, since v1.18.0) and every disclosure channel are
the luminance family's.

**Each family is a stage of its own, and that is measured rather than tidy.**
The boundary gate shrinks everything it holds by ONE bisection `k`, so a single
gate over both families let a colour band's edge crush the luminance bands
beside it: on the p37 corpus pair `k` fell to 0.003 and the composed frame went
from 0.15915 — where the luminance bands alone left it — to 0.16474, invisible
to the composed-frame ceiling because that ceiling compares against the
residual the FALLBACK was handed. `attach_band_stage` runs each family with its
own shrink and its own entry ceiling, and the colour stage is measured against
the frame the luminance stage actually left behind. Staging also gave the range
family the byte-identity refusal the semantic family has had since step 9: a
bisection that lands on `k = 0` renders the reference back and is refused as
`RANGE_BOUNDARY_INERT`, instead of shipping a mask with every dial at zero.

**…and each AXIS is released on its own (v1.18.0).** The gate reads two rims
— the luma step and the colour step, each charged for the part the target's
own boundary does not ask — and the corrections move on two axes, the tone
dials and the colour dials. One scalar over both let a seam on one axis take
the other with it: on the night pair the sky's foot band solved +1.14 EV,
the target's own boundary asked a luma step of 0.290 and none of it was
charged, the COLOUR rim read 0.025 against the ceiling 0.012, and the one
scalar took the whole band to k 0.205 — the lift to +0.20 EV — leaving the
colour field to deliver the rest past its own bound. After the shared
bisection each axis is tried back at the full solved move, the axis the
shared shrink did not bind on first, and bisected between the shared k and 1
where the full move does not pass (`enforce_boundary_gates_with_shrink`,
note `ZONE_BOUNDARY_AXES`); the verdict on every candidate is the same gate,
so nothing ships that the shared form would have refused on a rim.

**What ships is judged, not only what was admitted (R39, v1.6.0).** Every
route judges a candidate at `k = 1` (`attach_one_zone`) and the boundary gate
then shrinks it; until v1.6.0 nothing judged the shrunk correction, and on the
reference pair spatial tile r1c0 shipped at `k = 0.134` with its own cell's
colour-inclusive residual WORSE than the render without it (0.19166 ->
0.20101), bought by a frame reading that moved 0.0003 the right way — a pale
block in the sky. (That tile is NOT what this predicate refuses: the residual
its acceptance read is luma only, its colour arm having been withheld, and
that one improves, so R39 keeps r1c0. The block is the boundary ruler's to
stop, R40 above: under R40 the 2026-09-22 re-fit no longer attaches r1c0 at
0.85 — its correction is dropped by the zone-residual test, 0.193 → 0.166 —
and at 1.0 attaches it at `k = 0.119`, raw step 0.0090 luma, context-charged
p90 0.0078, where the pre-R40 fit shipped `k = 0.161`, 0.0125 and 0.0104.)
`AcceptedZone::still_accepted` holds the shipped correction to the ONE law
at the strength that ships (v1.18.0, RULING-1180-joint-r2 §3): R19's
`fit::ships_local` — `FIT_QUANT` of own-pixel J* against the shipped set
rendered WITHOUT that correction (the frame before the tile on the sequential
tile and free-mask routes, a fresh analysis render minus the zone's own mask
on the shared semantic and range routes, `refuse_shrunk_zones`), the frame a
guard of `FIT_QUANT`. Until v1.18.0 it read do-no-harm with no margin (own no
worse than without) and kept, by design, the inverted-raster fixture's sky at
`k = 0.088` for improving its zone 0.040 -> 0.038; the one law refuses it — a
correction that buys less than the quantum is not worth a control — and the
tiles' and free masks' second read against the `k = 1` frame is gone with it
(the boundary gate already judged them by the same law on their coverage). A refused zone leaves with `ZONE_SHRUNK_REFUSED` (its residual with and
without it, the frame pair) and the survivors are gated again from their
full-strength controls, not from a shrink negotiated for a set they are no
longer part of. The shrink itself (`shrink_zone_corrections`) writes each
gain as unity plus a differential summed BEFORE the offset, so a zone whose
colour was withheld stays at exactly unity under every `k`
(`a_withheld_channel_is_exactly_unity_under_every_shrink`); the offset-first
form read one ulp under unity on the day the mask's own raster went back
under the boundary ruler and the ladder's full step sent a fixture that had
always passed at full strength through the bisection (2026-09-24, caught by
CI on every platform).

**The rim ruler follows each band's own coordinate.** `RangeSelector` gives a
mask the reading its transitions are actually made of — signed luma difference
for a luminance band, chromaticity distance for a colour one — so a colour
band's edge is measured across the pixels the photograph gave the same COLOUR,
not the same brightness, and the luminance readings are byte-identical across
the split (pinned by
`the_luminance_boundary_readings_are_unchanged_by_the_selector_split`). The
delivered tone-order test stays a luminance reading only, and `range_footprint`
returns `None` for a colour mask to say so: chromaticity distance from a band's
own key is a RADIAL coordinate, which a rigid colour move inverts by
construction, so asking the order question of it would refuse exactly the
correction a colour band exists to make
(`the_order_test_is_not_asked_of_a_radial_coordinate`).

**Evidence verdicts follow the population a correction moves (B1,
2026-08-27).** `EvidenceModel::scoped(tp, source_zone, target_zone)`
([`src/fit/evidence.rs`](../src/fit/evidence.rs)) re-aggregates the same 17 luma bins and 8 hue
bands over one zone's soft memberships: target luma bins are rank-paired
within the zone's own target members at the source:target mass ratio, and the
structural-survival gate (`1 - DIVERGENCE_ZONE = 0.35`) and the per-pixel
spatial confidence are unchanged, so over the whole frame the scoped view is
the model itself byte for byte (pinned by test). `EvidenceModel::structure_blind`
re-aggregates the frame with structural survival and per-pixel withholding off
but population facts intact and, since 2026-11-07, the pairing kept. An Atmosphere report scopes that blind model for
Atmosphere zones; a Full zone scopes the separately retained structural model,
and the frame-law judge remains on the report's single blind ruler, which
scores the same pixels per pixel as the structural one (they differ in
estimation weights only; the entry's re-pairing by the finest mode read, R2,
is retired). Detail is
the other structural consumer because texture identifiability is a structural
fact. Every evidence statistic
pairs source pixel `i` with target pixel `i`, so the two analysis rasters
share ONE geometry by construction: `fit::analysis_pair` thumbnails the
source and thumbnails the target into exactly that width and height with
the same box operator (`thumbnail_exact`; a Lanczos3 target against a
box-filtered source was measured to move a same-scene fit from 0.019 to
0.034 by kernel asymmetry alone); an equal-shape pair is therefore
byte-for-byte the two thumbnails it always was, by construction, and
every producer (global fit, rescore, semantic zones, both range families,
tiles) reads the pair through that one helper. Before this, the two images were
thumbnailed independently and a ONE-ROW rounding difference (1600x1067 ->
384x256 against 1600x1069 -> 384x257) made `structure_divergence` return
`matched` on the unequal lengths, the same-content verdict came out true,
and no evidence range could be withheld -- the structural gate was silently
off for every such pair, the calibration pair included. The aligned-prefix
arithmetic inside the model (`0..min(source.len(), target.len())`,
population and both movement audits over the same mass) is the defensive
form of that contract. Semantic zones and quadtree
tiles ask their tone/colour vetoes of the view scoped over the coverage their
raster moves (`ZoneAttachment.coverage`; a tile's estimator weights are
evidence-weighted and would hide the withheld pixels its raster still moves),
tiles derive their per-pixel weights from their own view, and the blind-move
audit's 5% region line is a share of that population (`EvidenceModel::
population`) rather than of the frame -- a depth-2 tile is 6% of the frame, so
under the frame line its blind half could never be a "region". Range discovery
and composed-frame arbitration use the frame model, while each range
attachment's movement vetoes use the raw ramp of its own `RangeMask`. On the calibration
pair this ends the collateral veto in which the replaced sky, sharing the
land's luma bins, withheld the land's tone controls; with colour withheld the
skip line was then asked of tone alone, so the land (luma residual 0.004, under
the 0.012 skip line) was declared already matched instead of being dialled
+0.10 EV for a hairline gain that regressed the frame 0.0179 -> 0.0193 (since
v1.18.0 the skip is the one law's own consequence — a zone whose own-pixel J*
is already under `FIT_QUANT` cannot earn the quantum and is left alone — and
the luma-only re-ask is gone with the moments line). Its
remaining gap is chroma withheld by the hue doctrine (Blue one-sided). Live
A/B against the step-9 executable (user-ratified 2026-08-27): on the GUI path
(neutral development) the old code attached a land +0.08 EV that worsened the
land's own residual 0.041 -> 0.045 and a tile r2c0 (-0.24 EV, gains 1.30/0.86/
0.79) that undid most of that; B1 keeps the sky only, frame 0.0175 -> 0.0180.
On the RAW CLI path the range band [0.118, 0.294] stays tone-withheld -- a
value range spans replaced sky and land alike, so its own population is blind
(the grid's win was spatial x value, B2/B3 territory) -- and r2c0's warm gains
are withheld because Blue/Purple are one-sided inside the tile (the old frame
share let them through): 0.0549 -> 0.0452 -> 0.0369 against 0.0345. A zone
whose dials come out neutral is dropped with `ZONE_NO_MOVEMENT_SURVIVED`,
which names the zone and the residual it started from; `ZONE_ALREADY_MATCHED`
is reserved for the two skip exits whose residual really is under the
threshold.

Shared analysis geometry and the structure-blind Atmosphere ruler (2026-08-27,
user-ruled). Every GUI-path figure in the two paragraphs above (0.0175 ->
0.0180, the +0.10 EV land dial, the 0.0179 -> 0.0193 regression) was measured
with the structural evidence gate silently OFF: the 1600x1067 neutral
development thumbnails to 384x256 and the 1600x1069 target to 384x257, and
`structure_divergence` answered `matched` on unequal lengths. The RAW-path
figures (0.0549 -> 0.0452 -> 0.0369) had the gate on, which is the whole "3x
gap" between the two paths. With `fit::analysis_pair` both rasters share one
geometry and the gate is live everywhere. The calibration pair then reads
D = 0.49 (Atmosphere); its dark-land ranges survive structurally (0.54-0.57 on
luma [0.12-0.29], 41% of the frame) while the mid-tones the generator
re-rendered (0.10-0.33 on [0.29-0.59]) and the replaced sky (0.08-0.18 on
[0.59-0.82]) do not, and under the old range vetoes every global atmosphere
move was reset (0.057 -> 0.057; tiles alone reached 0.0362). Under the ruled
doctrine the report reads its population ruler: neutral -> target gives EV
-1.00, WB 7100 K / tint +22, saturation 0 (Aqua/Blue one-sided), a five-point
curve, clarity/texture 0, ruler 0.189 -> 0.096, confidence 0.25; with
segmentation off one tile attaches (-0.56 EV), with it on the sky zone
(-0.08 EV); the RAW path gives EV -1.00 and a sky zone at -0.27 EV (0.194 ->
0.108). On a user-visible pixel ruler (`scripts/pixel_ruler.py`: mean CIE76
dE of the render against the target at 384 px wide; frame / sky / land) the
untouched neutral scores 23.5 / 37.0 / 12.4, the gate-on result under the old
vetoes 22.5 / 37.0 / 10.7, the previously shipped gate-off result 11.9 / 17.5
/ 7.4, and the ruled result 10.6 / 16.4 / 5.9 (segmentation off) and 12.5 /
20.6 / 5.9 (on). The Full-mode pairs (p36, viaduct) were byte-identical across that batch; the
per-band colour mixer has since moved both (p36 finished error
0.032592 -> 0.031792, viaduct look error 0.052060 -> 0.030419 with the
post-cast arbiter load-bearing). Repeated runs are SHA-identical. A 512 / 768 analysis edge was
measured and rejected: the same tiles, +4% / +25-50% wall time, and the
384-calibrated ruler collapses at 768.

**The colour field as a control (R33 §G, v1.3.0; its gate moved by R41,
2026-09-22).** At `GradeStrength::DEFAULT` and above, and below it nowhere,
`run_local_sequencer` runs one last
producer after the ranges, the tiles and the free masks: it RE-SOLVES the field
on the current render (every earlier producer applied — the head-of-sequencer
field measured a frame that no longer exists), renders it, and keeps it only if
the frame moved toward the target. Three outcomes, one note each:
`FIELD_ATTACHED`, `FIELD_WITHHELD` (the frame the field renders is not at
least `FIT_QUANT` better than the frame already reached, `fit::ships` —
`LOCAL_STOP_MARGIN`, 0.002 until v1.18.0, is that constant now; since v1.17.0
read on the field that ships — pass B on its admitted cells — not on pass A's
ceiling, which the shipped field beats: on p36 a ceiling of 0.0116 withheld a
field that reaches 0.0090) and `FIELD_REGRESSED`.

The strength gate is the design, not a safety valve: the dial means "how far
past what the sidecar can carry may this fit go", and this is the first control
the sidecar cannot carry at all. Below the default every result is byte-identical to
v1.2.6, the stage does not narrate itself, and the recipe writes no key
(until R41 that read "at or below": on the reference pair the default fit
carried no field, and that was most of the distance the user saw between 0.65
and 0.85, so the gate moved down one step — the calibration point, one click
below, still ships nothing a sidecar cannot carry)
(`skip_serializing_if`, the `quarter_turns` rule — an archived version's
`store::recipe_struct_hash` still matches and no re-archive pass is needed).
`SCHEMA_ERA` is deliberately NOT bumped: its one consumer,
`xmp::unspoken_attr_keys`, asks whether a recipe has seen each
control-set era's `crs:` keys, and a colour field owns none.

ONE renderer: `render::apply_colour_field`, with `LocalField::render` a call
into it and the guide (`render::field_guide_luma`, re-exported into
`fit_field` under its analyzer name) and the axis mapping
(`render::field_axis`) moved into the engine with it. The solve's own forward
operator — the trilinear read and the delta its ceiling and its CG solve
render with (`fit_field::slice_flat`, `delta`) — keeps the eight-corner sum in
the f64 it accumulates and applies the delta in f64, the arithmetic
`render::apply_colour_field` performs on the same corners, so the analyzer's
render of a grid and the engine's are the same bits
(`fit_field::tests::the_engine_renders_the_analyzers_field_bit_for_bit`, on two
full solved fields); until v1.17.1 `slice_flat` rounded the parameters to f32
between the read and the delta, and the two differed by 1 ulp. The field runs LAST in
`apply_develop`, after `apply_masks`, because it is the residual the masks
could not reach and must read the frame they produced. A field that is off, at
zero amount, or whose grid length disagrees with its own declared shape leaves
the frame untouched. The grid's spatial axes are normalised, so a field solved
on the 384×256 analysis raster renders correctly at any size; the guide's
3-tap kernel does not rescale, and the resulting discrepancy was MEASURED on
the reference pair rather than argued: 0.173 codes mean, 1.0 at p99, 2.0 worst
case, against a field effect of 8.9 codes mean and 60 at p99.

**The field's rows are refined (2026-10-20).** The grid is the 12×8 evidence
cell grid along x and FOUR vertex rows per cell row along y
(`fit_field::FIELD_Y_REFINE`, `FIELD_Y = 32`), because the trilinear read
between vertex rows 36 analysis rows apart cannot follow a horizon glow that
rises over the lowest sixth of a sky with an e-folding of about 13 rows. On
the night reference pair the 8-row field averaged that flat-then-steep demand
into a band 1.5 L brighter and 1 b* bluer than the target 25 rows above the
horizon, kinked at a vertex row — the faint line the user circled, which
neither the sub-zone band's shape (`MaskGeometry::Shaped`) nor its strength
could remove because it was drawn by the field, not the bands. Measured
rather than argued (`field_profile.py` in the lane: the field's own per-row
contribution, with and without it): twofold refinement narrowed the band but
kept its depth (−1.3 L, the 17-row spacing still above the glow's scale);
fourfold removed it (−0.6 L; sky row-profile ripple 2.40 → 0.63 L, sky
deltaE 3.96 → 3.26). Three things follow from the refinement and are
written next to it. The regulariser was calibrated at 12×8×8 and is carried
per vertex — Tikhonov and the x/luma smoothers weigh `1 / FIELD_Y_REFINE`
because they are summed over four times as many vertices — while the y
smoother stays 1 per EDGE: rescaled to keep a ramp's cost (×31/7) it spread
the glow upward and left a 1.0 L shoulder, which is the thing the refinement
exists to remove. The occupancy floor (`OCCUPANCY_MIN = 8`) is read per CELL
(`fit_field::supported`: the vertex rows that refine a cell summed, per
column and luma bin), not per vertex: per vertex it zeroed rows a sharp
horizon or a dark bin leaves thin inside a well-measured cell and cost the
calibration ceiling 0.0023. Since v1.18.0 the floor is the analyzer's
exclusion only (the band marginals, the dispersion, the saturation count)
and is no longer written into the rendered grid: an unmeasured vertex ships
the solve's own value, the smoother's continuation of its measured
neighbours, because a zero written there renders as a measured "no change"
and drew a rectangular plateau on a horizon cell's boundary. And the cell admission copies a vouched cell's
verdict onto all of its vertices (`fit_field::cell_vertex_spans`), so
`fit_cells::CELLS_Y` is now `fit_field::CELL_ROWS`, the 8 the instrument has
always read, not `FIELD_Y`. `local_support`'s 96 structural readings are
taken on the cells, unchanged. The recipe grows with the grid: 3072
vertices where there were 768 (`ColourField.y = 32`; a stored `y = 8` field
still renders, the engine reads the shape the recipe declares). Nothing was
measured along x and nothing changed there.

**The solve is refined once, and it is solved in the frame it is read in
(v1.18.0).** The ridge and the smoothers are constants on multiplicative
parameters; the data term is in display units and evidence-weighted, a
vertex's curvature `Σ w·tri²·c²`. Wherever that is small against the
constants — dark pixels, weakly evidenced ones, a vertex few pixels reach —
one regularised solve leaves a FRACTION of whatever it is handed, so what
the field left followed what the zones before it left: on the night pair
from its master the zones handed the horizon rows 12–15 L\* and the field
left 0.5–1.9 of them. The shipped solve therefore solves the same system
once more with its regulariser centred on the first answer,
`(AᵀWA + R)·v = AᵀWδ + R·v₁` — the first answer plus the same smooth of its
own residual, a linear smoother's twicing (`fit_field`'s `System::solve`,
`refine`). ONE refinement, not a loop: each further solve gives the weakly
measured vertices back to the data, the regulariser removed by repetition.
The bounds are applied once, to the refined answer. And the field is solved
where it is read: a stored grid spans the original frame, the engine has
read each pixel of a lens-corrected frame at the original-frame point it
shows since v1.17.0, and the fit solved at each analysis pixel's own place,
so on a corrected plate the grid was solved on one frame's coordinates and
read on the other's by every develop of the recipe. `render::FieldFrame` is
the one statement of the frame both sides read: the fit builds it for its
analysis plate (`FieldFrame::of_preview`) and solves, renders and judges the
field through it, and
`a_field_solved_on_a_corrected_plate_is_the_field_its_develop_renders` holds
the solve's render to the develop's, code for code.

**An estimated colour correction scales measured pixels only (v1.18.0).** A
pixel that reaches a mask's colour gains or the colour field with EVERY
channel at the white clip (`render::WHITE_CLIP`, the number the reverse fit's
tone evidence already reads) carries no ratio between its channels, and the
estimate was never read from it: it leaves the stage neutral, at the
brightest of the values the stage gave it (`render::wb::keep_blown_white`).
A pixel with one or two channels at the clip is rendered as before, bit for
bit. The white balance and a mask's own Temp and Tint are the photographer's
instruction and colour a blown pixel like any other; the curves, the wheels
and the mixer map the rendered value itself. Until then the night pair's
brightest star cores, white in the base, rendered (0.73, 1.00, 1.00) under
the sky zone's gains — cyan cores the correction had never been read from.

A quarter turn permutes the field's cells with every other coordinate in
`orient_recipe_coords` and swaps its two axis lengths (a 12×8 grid over a
landscape frame is an 8×12 grid over the portrait one); the five parameters are
photometric and ride unchanged. `paste::paste_payload` drops it from the
foreign arm and counts it, like a bitmap mask. `pipeline::carry_over_unrepresentable`
carries it through a refine, because no response schema can state ninety-six
vertices.

It was the THIRD `Tier::RenderedNotExported` global (F6's `upright_transform`
and F7's `look` have since joined ahead of it in registry order) and the first
one that is an edit rather than a measurement, which moved a rule: `gui::util::xmp_loss_interrupts`
asked `engine_only` whether an export loss is actionable, which was the right
answer for the wrong reason (every engine-only global that could be lost
happened to be stamped calibration). It now asks
`catalogue::STAMPED_CALIBRATION` directly, so the base curve stays quiet at
every hand-off to Lightroom and a field the user asked for says so out loud.

**The local-field analyzer (B2, 2026-08-28).** Before any local producer runs,
`fit_zoned::field::solve_local_field`
([`src/fit_zoned/field.rs`](../src/fit_zoned/field.rs)) solves a read-only
12x32x8 bilateral field over the pair's shared analysis geometry
([`src/fit_field.rs`](../src/fit_field.rs)) and reads shape verdicts off it. It
was DISCLOSURE ONLY until R33 §G (v1.3.0): the field is an owned local of
`fit_recipe_zoned_inner`, never a `FitReport` member, and a test greps
the engine's files (`render.rs` and `render/`) and `recipe.rs` for any mention
of the module. It now also SHIPS,
as `EditRecipe.colour_field`, from the default Strength up — see **The colour
field as a control** below; the grep pin survives in the one direction that
still matters (`the_engine_renders_the_field_from_the_recipe_and_never_calls_the_analyzer`),
and schema era 1 is unchanged because the field owns no `crs:` key.
`LocalField::solve` returns
`None` when the evidence leaves nothing to estimate from (identifiability
<= 1e-5; since v1.18.0 that is the estimation's refusal alone — the
objective returns its unmeasurable sentinel only when a side has no present
pixel), when the fit weight carries no mass, or when the solve is
non-finite; a `None` field — like the disabled layer `ZonedLayerOpts { field:
false }` — leaves all three producers byte for byte as they were
(`field_disabled_layer_is_byte_identical`).

The single `run_local_sequencer` function owns the local-stage verdicts. The field is not threaded through
`attach_zones_with_divergence`; only two typed products cross into a producer
— the band proposals into `range::derive_luminance_bands` and the effective
attachment cap into `spatial::attach_tiles` — while `fit_recipe_zoned_inner`
itself reads the running `report.err_after` the producers already maintain (it
never recomputes it) and appends the realized and stop notes. `realized =
(global − err_after) / (global − ceiling)`, disclosed as `n/a` rather than
divided when the denominator is within 1e-6 of zero. When a producer already
lands within `LOCAL_STOP_MARGIN = 0.002` of the ceiling, the tile stage is
skipped and named — that was the rule until v1.18.0, when a ceiling solved
before the zones was compared with the frame after them. Since v1.18.0 the
field is re-solved on the render the free masks would start from, on the
report's own ruler (`reread_field`), and `stop_verdict` stops the
field-derived producers — the free masks, carved from the field's
remainder — when that field's own ceiling cannot gain `FIT_QUANT` over its
own global (`fit::ships`): the ceiling bounds the field and says nothing
about the tiles, so no stop runs before them. Either way it stops only
when `ceiling < global`: a field that saturated
or regularised its way ABOVE the producer-free frame measured nothing about
the headroom, is disclosed as such, and never vetoes a producer (the adversarial
review of 2026-08-28 found the unguarded rule would have suppressed the tiles
after any failed solve). Nothing else is appended on that path: every producer
already closes its own stage with `fit::append_finished_disclosure` on ITS
final render, so a skipped stage leaves exactly one finished disclosure,
and the persisted rationale string is never rebuilt from the
`MAX_NOTES`-bounded typed vector (which would truncate it and render the
truncation sentinel).

**Per-zone local-contrast matching (2026-10-21,
[`src/fit_zoned/detail.rs`](../src/fit_zoned/detail.rs)).** The sequencer's
last stage, after the colour field and not ended by a stop: a stop is a
verdict on the tone residual, and a zone's local contrast is a question the
tone producers never asked. Every zone solve matches a luma DISTRIBUTION and
colour MOMENTS; a quantile map is monotone and pointwise, so it cannot tell
"the target's bricks have twice the contrast of mine" from a midtone lift,
and every zone shipped with texture and clarity at 0 whatever the target
showed. The stage reads both frames at `DETAIL_EDGE = 768` (at the 384
analysis size both radii sit on their floors — texture 2 px is 0.8% of the
short edge against the 0.5% it means, clarity 8 px is 3.1% against 2% — at
768 both land on their ratio) and splits each side's Rec.601 luma into two
bands with the engine's own box³ blur (`render::texture_radius`,
`render::clarity_radius`, `render::blur_plane`: one definition): the FINE
band, luma minus its blur at the texture radius — what the positive texture
pass multiplies by `1 + amount`, to within a few percent — and the MID band,
that blur minus the blur at the clarity radius. The mid band is read instead
of the clarity pass's own operand because that operand contains the fine
band, and a re-synthesised texture then biases the coarse reading toward
"softer" and asks for a negative clarity the layout never asked for
(measured: clarity −31 on the synthetic re-synthesised fixture). Inside the
zone — the source membership times the target membership — two numbers per
band: the CORRELATION of the two bands, which is the evidence gate
(`DETAIL_PAIRED_MIN = 0.6`), and the gain the band ASKS (`asked_gain`):
the regression slope of the target's band on the render's in units of each
zone's mean luma (`r` times the ratio of the two normalised contrasts) — the
gain this photo's OWN structure needs where the two frames' structure
corresponds — asked only when the ratio of the whole bands agrees on the
direction. Not the ratio alone: that counts the target's unpaired energy
(its grain, a re-synthesised texture, JPEG halos), which no slider on this
photo can produce; measured with the ratio as the gain, the busy street's
ground (fine texture drawn, r 0.02; mid band paired at 0.65 with the target
at 1.37× the render's contrast) took clarity +80 and its lanterns ended
harder than the target's, where the slope reads 0.89. And not the slope
alone either: where the slope is under 1 and the ratio over it, the target
is busier overall but its corresponding structure is softer, so its extra
contrast sits somewhere other than on this photo's structure, and softening
what corresponds would move the photo away from a busier target — that band
is left alone and says so (`DETAIL_NOT_ON_STRUCTURE`). The first cut's one
worse frame (the busy street's building at clarity −52 for a slope of 0.92,
ΔE 13.03 → 13.62) was the unbounded secant below, not the estimator. Calibrated on
the eleven final-check pairs: paired zones read r 0.83–0.99 on both bands; a
re-synthesised zone fails the fine band by a wide margin (the night pair's
AI-drawn sky 0.03, its repainted ground 0.22, the desert pair 0.01 and 0.04)
while its mid band tells the layout's own story (night sky 0.65 at the
target's 1.5× — a slope of 0.98, nothing asked; the desert's sky 0.70,
asked clarity +48 and refused by the evidence ceiling), and each band is
gated on its own. What ships is two-sided and modest (`fc-detail6`,
2026-10-21): the blue hour's ground pairs at 0.96/0.99 and stands at
1.13/1.17 of the target's contrast, so texture +10 and clarity −56 land it at
0.93/1.00; a daylight sky paired at 0.83 takes clarity +25 (a quarter of its
solve, the ladder's last rung); the desert's mountain +8. Zones whose fine
band is drawn and whose mid band just pairs — the busy street's ground (0.02
/ 0.65, the target 1.37× busier, the slope 0.89), the sunset city's ground —
ship nothing: their asks are not corroborated or their unpaired band would
rise, and they say which. The eleven-pair check reads every frame as neutral
(ΔE within 0.1 of the frame without the stage, 0 of 11 worse). The night pair is why the gate is a
correlation: its target's brightest fifty stars carry 154× the sky
background's light in a 5×5 window where the RAW decoded plainly carries
0.50× (0.32× after the AI denoise); every combination of the three detail
sliders that lifted them to 60% of the target's contrast put the flat sky's
noise at 2.3× the target's. The sliders solved are texture and clarity — both
defined as a share of the short edge, so the reading and the 61 MP export
mean the same thing — and NOT capture sharpening, whose radius is in film
pixels (σ 0.75 of the negative is 0.06 px at this reading, and the target, an
AI rendition or an export of a few megapixels, has no 1:1 pixels of the
negative to compare against). Texture is solved on its positive half only
(`DETAIL_TEXTURE_RANGE = (0, 100)`): the negative half is a different
operator — two film-scale low-passes, σ 13 px and
1.17 px of a 4160-px short edge — whose fine arm is clamped out at this
reading and whose coarse arm is 1.6 px, so a closed loop drives it to its
stop measuring nothing (texture −86 on the synthetic softer-target fixture),
and the target has no pixels at the scale it works on; a softer fine band is
read, disclosed, and left to the clarity solve, whose operand contains it and
whose negative half is the same unsharp mask with its sign turned. The solve
is closed loop on real renders (`DETAIL_STEPS = 3`: a response prior, then
the measured response, held inside `DETAIL_SLOPE_BOUNDS = (0.25, 4)` of the
prior with each step capped at `DETAIL_STEP_MAX = 40` points — a dark zone's
8-bit render answers a small step with quantisation, and the unbounded
secant ran the night pair's ground to clarity +100; the two sliders leak into each other's band and the
loop re-reads both — a softer target above the clarity radius lands as a
negative clarity plus the positive texture that gives the fine band back),
then the gates every zone control answers to — the local-quality gate on the
zone's coverage, a band-energy ceiling that follows the evidence
(`pushed_past_evidence`, `DETAIL_ENERGY_TOL = 0.05`: judged on every band
both frames carry structure in, since the sliders leak across bands; a
PAIRED band may rise to the target's energy, an UNPAIRED band may not rise
at all — the target's energy there is drawn, so it is no ceiling, and what a
clarity move adds there is leak: the night pair's sky took clarity +53 for a
mid band paired at 0.62, its unpaired fine band rose 0.38 → 0.52 of the
target's, and the frame's ΔE went 5.22 → 8.05 with every gate passing until
this one) and the frame's do-no-harm — since v1.17.0 the fit's own
quantisation (`FIT_QUANT`, 1.9e-3 since v1.18.0; 1.8e-3 before), not the zones' drift budget
`ZONE_GLOBAL_REGRESSION_TOL` (0.02, sized for a mask that cannot touch pixels
outside its raster): measured under a start v1.17.0 later removed, a land
zone's clarity moved the whole frame's tone and 0.02 let it ship — p39 at 0.65 frame 0.0108 → 0.0260 at half the solved clarity, the
fit ending worse than its own start (0.024 → 0.026), p40 at 0.85 0.0199 →
0.0322 at a quarter; with the quantisation bound both lands are refused and
the fits end at 0.011 and 0.020 — with the tone ladder's shrink
(`DETAIL_SHRINK_LADDER = [0.75, 0.5, 0.25]`) before a refusal. Before those
three, a reach rule with no ladder: a slider that ran to its stop in the
direction it was still asked, with the band outside the matched window, is
refused (`DETAIL_REFUSED_REACH`) — what the target shows at that scale is
not what the slider makes, and a share of a slider that did not reach
reaches less. Measured on the ratio estimator without it, five skies ran
clarity to +100 and stayed at 0.75–0.95 of the target (the night sky asked
1.5×, +100 answered 1.2×, and the frame's ΔE went 5.22 → 5.55). The sliders
ride on a mask of their OWN with the zone's geometry (the Select Sky
component the sky and land zones ride, a region's raster — `sky_land_geometry`
is the one place that builds it), because a zone's tone may have been
refused, shrunk or split into bands and its local contrast is a separate
answer; a zone whose tone was refused has released its raster, and the stage
puts the alpha back only for a mask it ships. One sentence per outcome:
`DETAIL_ATTACHED` (the sliders, the ladder share, both correlations,
the render's contrast before and after as a share of the target's),
`DETAIL_UNPAIRED`, `DETAIL_NOT_ON_STRUCTURE` (both bands pair, the
contrast difference is not where the structure is shared),
`DETAIL_ALREADY_MATCHED` (`DETAIL_MATCHED_GAIN = 0.05`),
`DETAIL_NO_STRUCTURE`, the reach refusal and the three refusals by gate. Lightroom carries both
sliders (`LocalTexture`, `LocalClarity2012`) on every mask type the fit emits.
The stage is a layer like the field, the tiles and the free masks
(`ZonedLayerOpts::detail`, on in `SHIPPED_LAYERS`; off, the recipe is
byte-identical to the build before it — `layered_disabled_is_byte_identical_to_current_zoned_fit`),
and it reads sky/land zones only from a partition `attach_zones_with_divergence`
judged valid (it now returns that verdict): a 0% sky once handed it a "land"
of the whole frame, and the anchor raster the failed partition had dropped
came back under the detail mask
(`empty_semantic_region_set_hands_off_to_the_seeded_legacy_route`).

When a multi-region trial loses — or ties — arbitration (since v1.18.0 the
four-region recipe must gain `FIT_QUANT` over the two-region one, `fit::ships`,
and the refusal prints that margin), the two-region `FitReport` remains
intact and receives one typed `REGION_FRAME_REFUSED` note naming the trialled
class IDs, labels, and verdict keys. The losing rationale and masks are never
transplanted onto the winning recipe. The default two-region dials and
confidence remain byte-identical to `662b688`; the rationale gains one typed
`ZONE_ALREADY_MATCHED` note per zone whose dials did not move. A multi-class
layer that is unavailable, or that resolves no region past the support floor,
hands off to that same historical route under its own typed note
(`SEMANTIC_REGIONS_UNAVAILABLE`, `SEMANTIC_REGIONS_NONE`); the route's own
verdicts, anchor handling and sequencer apply unchanged. Both bridges size the
sidecar input through the one `segmentation_input` rule (native through
2048 px, thumbnail above), which is what the seeded run's identity rests on.

The verdicts are numbers, not prose. `BAND_DISPERSION_MAX = 15/255` separates a
luma bin a value band can describe from one that only varies in space: the
phase-A fixture sweep reads a spatially UNIFORM two-band edit at at most
9.2/255 (sparse, just-supported vertices included), spatially structured edits
at 21.9–51.8/255, and the calibration pair's re-rendered mid-tones at
28.7–29.1/255 — an order of magnitude apart, with 15/255 in the gap. Bin 0 is
excluded by construction rather than by measurement: every term of the
dispersion metric carries the bin's centre luma as a factor, so it is
identically 0 at `c = 0` and a band at pure black moves nothing either; the
disclosure says `0:blind` once instead of pretending to a reading. Surviving
bins merge while the luma effect of their parameter difference at the shared
boundary stays under 2/255, are capped at `RANGE_MAX_BANDS`, and must carry
`RANGE_MIN_EVIDENCE_SHARE` on both sides of the pair, both shares measured on
the same 3-tap guide luma. Shape is read off the remainder with every sum
weighted by the solve's own per-pixel fit weight (`LocalField.weight`: the
field's testimony x local support x `fit_field::testifies`, a pair with at
least one channel that testifies since v1.18.0), so a pixel the solve gave no weight
cannot pose as spatial structure (until v1.18.0 this also kept out the policy
zero the occupancy floor wrote into an unmeasured vertex; since v1.18.0 such a
vertex carries the solve's own value): `R2(4x4)` against the weighted 4x4 tile
means, `R2(linear)` against the weighted least-squares plane solved in f64.
Once the plane earns `LINEAR_SHAPE_MIN = 0.6` the tile figure becomes its
INCREMENTAL share over the plane's residual — otherwise a smooth ramp, most of
which coarse block means also capture, would be read as tile-shaped; an
incremental share cannot reach `TILE_SHAPE_MIN = 0.5` once the plane holds
0.6, so a `linear` verdict always carries the halved cap by construction.
Below `TILE_SHAPE_MIN` the quadtree's effective cap drops from
`SPATIAL_MAX_ATTACHMENTS` to two, and the calibration test pins that the
`TILE_DEPTH_CAP` note the quadtree prints equals the cap `LOCAL_SHAPE`
disclosed. Fixed in v1.2.4: under `structure_divergence`'s
100-core-pixel floor the reading ABSTAINS (`None`) instead of manufacturing a
matched verdict, and `local_support` gives an unread cell 0.0 — no support
claim — rather than the 1.0 of a measured match. A frame where NO cell
resolves keeps the old constant 1.0, deliberately: an instrument that can read
nothing anywhere must not starve a solve that used to run. Both halves are
pinned on a 190x128 frame that cuts sixteen-pixel columns (core 100, resolved)
and fifteen-pixel ones (core 90, abstaining) at the same time, by
`fit_field::tests::the_structural_reading_abstains_below_its_resolvable_core`
and `fit_field::tests::an_unreadable_cell_makes_no_support_claim_but_an_unreadable_frame_keeps_one`;
`calibration_local_support_is_not_constant` remains the reading's real-pair
check.

A band proposal is a span `[lo, hi)` of CURRENT-render luma — the field's
guide domain — and never an evidence-bin index: the luminance producer bins by
the ORIGINAL source luma (`evidence.source_pixels`), and after a global tone move
the two domains no longer coincide (the calibration pair's −1 EV global fit
shifts them by about two bins). `derive_luminance_bands` therefore maps each
span onto its own bins through the pixels that occupy it — the weighted
10th..90th percentile of their original luma
(`range::evidence_bins_for_span`, pinned by
`field_proposal_spans_are_mapped_through_the_pixels_that_occupy_them`, where
the naive index would have been two bins off). The mapped band enters AFTER
the evidence filter and BEFORE the sort and the cap, so it is judged and ranked
by exactly the rules a rank-paired band is: an overlapping opposite-sign
rank-paired run refuses it, a band whose own rank-paired residual disagrees
with the field's sign is refused as a disagreement (both typed abstentions), an
overlapping or adjacent same-sign run absorbs it and the merge note names why
(`absorbed by the overlapping rank-paired run before the cap`, distinct from the
cap merge's `after the four-band evidence cap`), and the existing
disjoint-sorted `debug_assert` in front of the cap still holds. A run a merge
widens — a proposal absorbed, or a run the cap merges into its nearest
neighbour — is read again on the bins it now holds (`range::residual_run`,
v1.18.1): its residual signs the merges after it and its score ranks it under
the cap, and until then it kept the reading it had before the merge
(`a_run_widened_by_a_merge_is_read_again_on_the_bins_it_holds`; none of the
eleven fits of v1.18.0's last check merged a run). On the
calibration pair no proposal survives its own gates (bins 3 and 4 are
structured, the rest fail the share or 2/255 magnitude line), so the union
changes no band and no dial — the analyzer's whole live effect there is the
disclosure and the smaller tile cap.

The final automatic layer is a frozen-evidence spatial quadtree
([`src/fit_zoned/spatial.rs`](../src/fit_zoned/spatial.rs)). It runs after
either semantic zones or the mutually exclusive range fallback and
always renders the current recipe before deriving residuals. A node intersects
the original pair's source and target evidence with its normalized rectangle;
edits cannot move pixels into evidence. Best-first priority is
`abs(signed_luma_residual) * min(source_share, target_share)`, with
`(depth,row,col)` as the deterministic tie-break. A child needs at least `0.03`
evidence share on both sides, original `D < 0.65`, a weighted 95% confidence
interval excluding zero, and a residual at least `2/255` away from its parent.
Eligible parents split only to `SPATIAL_MAX_DEPTH = 2` (4x4), accepted leaves
are re-derived after every attachment, and the stack stops at the analyzer's
effective cap (`SPATIAL_MAX_ATTACHMENTS = 4`, halved to two when the local
field reads the remainder as not tile-shaped).
Every examined ineligible node lands with its id and reason in that
generation's single typed sweep note (nodes already attached or refused told
their story in their own generation); eligible leaf candidates keep a full
per-node reading, and downstream failures (raster, estimator, boundary) keep
per-tile notes. The persisted-rationale abuse bound is 512 KiB since R36
(16 KiB before v1.2.4, 64 KiB until R36) so this disclosure is never what
truncation eats; the B3 free-mask
stage compacts its tentative attachment text before that bound, and typed
producer readings stay the retained disclosure.

The tile pass reads the pair through `fit::analysis_pair`, so its coverage
and estimator vectors are congruent by construction (asserted). Scoped tile
evidence is cached by `TileId` (v1.2.4): everything in a node's reading except
its residual is a function of the frozen evidence model and the tile's own
geometry, so the full-frame `scoped_mask_evidence` and the
`structure_divergence` behind it are computed once per node per fit instead of
once per node per generation. On the calibration pair the traversal reads 50
node evidences and computes 17 of them, and the cached reading is the same
reading a fresh one produces (`the_tile_evidence_cache_recomputes_each_node_once`).

Each leaf reuses `attach_one_zone` through `ZoneAttachment { min_share: 0.03,
frame_regression_tol: 0.0 }`, then passes its own `0.012` cross-boundary-step
gate and the composed-frame gate (since v1.18.0 `fit::ships_local`: its own
pixels earn `FIT_QUANT`, the frame a guard; the attachment's tolerance field
is still filled in and no gate reads it). Its deterministic normalized-source
raster is capped at a 2048-pixel long edge and persists as an existing
`MaskGeometry::Bitmap`, `MaskRole::Custom` adjustment. Recipe schema era 1 is
unchanged. Classic XMP deliberately skips the bitmap and returns the existing
named bitmap loss; no gradient approximation is emitted.

**Free-form remainder masks (B3, 2026-08-28).** After the quadtree tiles,
`fit_zoned::freemask` consumes only analysis pixels whose local-field remainder
still exceeds `SPATIAL_RESIDUAL_MIN` and whose accepted-tile alpha is below
0.5. Since v1.2.4 that alpha is the one the boundary gate LEFT the tile — its
raster times the accepted `k` — so a tile negotiated down to a sixth of its
dial reserves a sixth of its footprint instead of all of it, and what the
filter does remove is disclosed by number, pixel count and both shares instead
of silently never becoming a component. Deterministic 4-connected components
are sign-pure and ranked by `sum(abs(remainder) * LocalField.weight)`.
Components below the shared 64-pixel footprint floor (`MIN_MASK_PIXELS`, which
v1.2.4 also applies to spatial tiles) are refused before any render,
each must clear the shared 3% source/target evidence gate and
`structure_divergence < DIVERGENCE_ZONE`, with the two-proposal cap disclosing
all capped or otherwise refused components. Accepted components use the tile
upsample/refinement arguments and the exact shared frame/boundary gate (`0.012` cross-boundary step; since
v1.18.0 the frame gate is `fit::ships_local`, the component's own pixels earning
`FIT_QUANT` with the frame a guard, and the `0.0` frame-regression field it is
still handed is read by no gate). The B3 battery covers proposal, attachment,
disclosure, connectivity, cap, layer-off identity, ceiling stop, determinism,
bitmap recipe/XMP losslessness, neutral corpus disclosure, and p36 honest-
refusal checks. No live arm attached a free mask: downstream candidates were
refused by the shared gates. Tentative attachment text is compacted while
refinement and typed refusals remain; the B3 stage stays below 16 KiB, which
was the whole ceiling when it was written and an inherited pre-stage transcript
could reach exactly. v1.2.4 raised the ceiling to 64 KiB — one full note vector
is 16,183 bytes of TEMPLATE alone, so the old bound could be spent before a
single reading was written — and made truncation cut from the FRONT, keeping
the newest lines and stamping the marker that says how many bytes went. R36
raised the typed-note cap from 64 to 512 (a zoned fit on the reference pair
renders about 115 sentences, past the old cap, which put the whole zh panel
back into English) and the ceiling with it to 512 KiB; the two are one
contract, re-derived from the source by the same test.

Mask refinement is a production step, never a post-fit edit
([`src/mask_refine.rs`](../src/mask_refine.rs)). A dependency-free local-linear
guided filter uses integral-image box means, radius 8 and epsilon `(4/255)^2`.
It may propose semantic silhouettes and the boundary collar of an already
evidence-eligible tile, but never an observed-domain luminance range. Pixels
outside a `2 * radius` collar are restored byte for byte, whole-frame coverage
may change by at most `0.002`, and transition-weighted Sobel guide-edge
alignment may not decrease. Otherwise the original alpha is retained with a
typed abstention. A kept alpha is fitted from scratch and still crosses the
ordinary rim and composed-frame gates. A colour range is a range mask like a
luminance one, so the filter never proposes one either: both are observed
domains, and a guided filter has no evidence about which pixels belong to a
domain it did not measure.

**The reference, and the second reading (v0.29.0, R23-6).** The desktop
target is no longer only an app-generated variant: `canvas::fit_target`
prefers an explicitly chosen `fit_ref` (「Choose reference…」 — any finished
rendition of the same frame; a RAW goes through `render::source_pixels` and is
developed NEUTRALLY, which the CLI says out loud) and falls back to a card:
since 2026-12-20 any card in the strip, picked in the fold's 「To:」 menu
(`fit_to`, Automatic = the active card). A pristine 「✨ AI generated」 card is
read as its raster (`FitTarget::File`); every other card is rendered through
the single-card export's steps at the fit's 2048 px edge (`FitTarget::Card`),
and a target that is the fit's own source card is refused. Both entries
coexist, and the CLI has always accepted an arbitrary path. A cheap same-frame check (`fit::same_frame_plausible`, aspect
within 2%) WARNS — never refuses — when the reference is not this shot.
Alongside the frame-global `look_err`, every fit now carries a **joint
value-range reading** (`fit_zoned::joint_reading`): four luminance bands ×
two chroma classes, built on the existing `zone_moments` weight-vector
interface, compared with `zone_err`'s formula read in the DISPLAY domain so
one number means the same thing in shadows and highlights. It answers a
question no term of `look_err` computes per value range — its colour reading
is a Lab distance over the paired pixels or over the whole distribution, and
its band term reads only the worst qualifying band (`H_ab`; until v1.18.0
three *unconditional* channel means and a hue angle that skipped everything
under 0.06 chroma) — and it has exactly three jobs: report; cap the reported confidence
(downward only, never raise); and, until v1.18.0, act as ONE additional bounded-drift veto at
the pipeline END (`fit::terminal_harm`, retired with the terminal do-no-harm when the joint
objective took the question), fail-open, in
`ZONE_GLOBAL_REGRESSION_TOL`'s shape — with its JOINT hue/chroma readings
since 2026-09-24 (both terminal sites handed it `None, None` for them until
then, so the joint veto the function carried was unreachable). It is
deliberately NOT a per-stage gate:
measured on this repo's own fixtures, the bucket a change fixes loses its
members to a neighbour, so a per-stage worst-bucket comparison rejects the one
correct cast in the set and admits both wrecks
(`fit::tests::the_worst_bucket_cannot_gate_a_stage`). It is never mixed into
`look_err`'s weighted sum — R17-R19's constants were each calibrated against a
real failure pair. `AUTOSHADE_FIT_JOINT=off` removes the whole family for
baseline comparison. A zoned fit's **confidence** now comes from the zones it
actually accepted — read on the render that ships: since v1.17.1 after the
band trials, each accepted zone's region measured on the finished frame
whichever of the single zone or its bands carries it, where it used to be
read before them from the single zones' residuals, so a zone the bands
replaced set the confidence with a correction the recipe no longer carried;
its frame figure is the shipped frame's error — rather than the frame-global
number this module's own
acceptance doc proves cannot judge a zone; `err_after` keeps its contract
(frame-global, comparable to `err_before`) and the rationale says which is
which.

Since v0.25.0 the GUI drives both entry points through a **composed
calibration base** (`fit_recipe_from` / `fit_recipe_zoned_from` with
`pipeline::calibration_recipe`): the solve's recipe STARTS from a
calibration-only recipe — base curve, lens profile, as-shot anchors, from
a saved-first authority that falls through to a fresh estimate when the
saved calibration is all-neutral (`pipeline::fit_calibration`; an earlier
UNSTAMPED fit recipe would otherwise poison the authority with its empty
curve) — so every closed-loop candidate render IS the canvas's one-pass
`user(base(x))` and the deliverable carries the calibration by
construction. The CLI `match` keeps its embedded-rendition source and
post-fit stamp, but only while that rendition *is* the sensor frame: a body
set to an in-camera aspect writes a centred crop (a 4:3 preview over a 3:2
sensor), and since v1.2.2 the CLI detects it with the crate's one aspect
rule (`fit::same_frame_plausible_dims`, the 2 % tolerance the reference
check already used) and takes the GUI's composed route on a neutral
develop of the full frame instead — fitting on the crop paired the target
against a different frame, warned "CROPPED", and mapped every zone and
tile mask onto the wrong one. The same rule sizes `reimagine`'s request
from the frame it sends, and `render::camera_frame_of` pairs the base-look
estimator's develop against the frame the rendition shows. Fitting from the raw neutral spent the bounded model (the
±60 saturation cap, the hue gates of the day, the slider ranges)
re-deriving the 0.6–1.4 EV camera look before the actual grade got a say —
measured on a real pair, the neutral-source solve pegged saturation and
had its cast curves vetoed. The tone stage solves its sliders in the USER
domain (their input is the base curve's output) and rebases the residual
curve through the base LUT; statistics are measured against the base
render, so `err_before` means "calibration look vs target". The reported
residual equals a recompute of the canvas's DEVELOP pass to 1e-6
(unit-pinned; the GUI's later lens-geometry resample sits outside the
fit's model — pre-existing; since v1.18.0 measured above `FIT_QUANT`,
0.0032–0.0214 on the corpus's finished recipes, so the app and the CLI
replace a RAW fit's reported residual with the full-size re-read of
`pipeline::reread_at_full_size`), which retired v0.24.0's
two-pass seed and its `scale_chroma` clamp-order gap (measured up to
~18.7/255 mean on saturated fixtures). The CLI `match` composes the
same way on every source (`match_source`): a RAW through
`pipeline::fit_source` (v1.3.0), a `--negative` master under its RAW's
calibration (v1.6.2), and any other baked file on `preview_only` under
the calibration its own saved develop carries (2026-09-26 — the
post-stamp it used before put a camera curve under deltas solved
without one).

**The base look is estimated against the picture the camera drew**
(2026-09-21). Since v1.17.0 this estimate is every develop's
start (below); the open paths that reach it — the GUI
open worker's estimate, `pipeline::photo_base_knots_checked_in` (the era repair
and the jobs probe) and `serve`'s fresh open — enter through one
function, `render::camera_base_look`, which pairs the neutral develop with the
embedded rendition LIKE WITH LIKE before the CDF match: on the frame the
rendition shows (until then only the pipeline's path did, so a GUI or web open
of a body set to an in-camera aspect matched the whole sensor against the
centred crop), and with the lens profile's corner lift only when the rendition
shows it. That second question is MEASURED on the pair
(`render::corner_residual`): block-mean luma on a 64-column grid cut on each
picture's own pixels, the camera's tone map read off the pair as the medians of
32 equal-population groups, and the median of what is left over
compared between the outer blocks (from 0.75 of the half diagonal) and the
inner ones (within 0.5). A neutral the rendition is a tone map of reads near
zero; one that carries a lift the camera never made reads negative; a free
tone map can absorb neither, because blocks of equal luma stand at different
radii. The lift is made on the whole frame and the camera's frame is
cut afterwards, because the gain is a function of the sensor's radius. A pair
that cannot say keeps the sensor's picture: the lift is a claim about what the
camera did.

From 2026-08-03 the lift had been applied unconditionally, on a review's
statement that the camera JPEG already contains the correction. On ten
ILCE-7RM4A frames (corner gains 1.33–1.98, the body's own switch — tag 0x7031 —
reading 257 on every one) NONE of the embedded previews shows it: the measure
reads −0.004…+0.004 as the sensor saw them against −0.009…−0.030 with the lift,
the nearest pair 2.8 times apart, and LibRaw's develop of the same ten (nothing
of this engine in the reading) says the same, while a synthetic rendition that
did carry the lift reads the other way round on all ten. A CDF match has no
notion of place, so the lift the camera never made came out as TONE. On a star
frame whose whole picture sits in a band 0.13 wide the estimate's knot slopes
ran 0.33–2.25 where the camera's own response, read by pairing the two pictures
in place, runs 0.99–1.32; and rendered with those estimates the ten frames sat
0.4–6.0 levels darker than the camera's rendition at the median block. Made
against the sensor's picture the estimates sit within 0.05–1.7 levels, nearer
in rms on all ten, and the star frame's slopes run 0.40–1.73. Until v1.6.0 a
saved recipe kept the curve it was saved with (the next paragraph). The
reverse fit starts from this look, and the
same fits run on both curves over the six calibration-corpus pairs moved both
ways — one pair's fitted residual 0.105 → 0.055, the other five up by
0.0007–0.0168 — so the two pinned two-temperature readings were re-measured
(a two-temperature test pinned them until v1.18.0, when the joint
objective's four gates took the question; the question that test asked kept
its answer).

**…and read on block means (calibration era 3, 2026-09-23).** Paired like
with like, the estimate was still a pixel-level CDF match: eleven quantile
knots, on a night frame crowded 0.004–0.01 apart at the scale of the 8-bit
preview's own 1/255 quantisation, with the preview's in-camera sharpening,
noise reduction and JPEG texture read as tone, so F1's slopes still ran
0.85–1.72 across the sky band. The tone stage scales RGB by the luma ratio
(`scale_chroma`), so each slope wiggle multiplied the input's chroma noise
and the cleaner's output differently — which is what the star standard's
front-end lines read (1f 0.3075; 2f 0.0387, limit 0.0309). `render::camera_base_knots` now matches the two
pictures on the 64-column block-mean lumas `corner_residual` already cuts
(`block_lumas`, both thumbnails ≤ 1024): both lists sorted, walked in groups
spanning at least `MIN_SPAN` 0.06 of neutral luma with at least `MIN_BLOCKS`
64 blocks each (a shorter tail merges into the group before it), one knot
per group at its median block on each side, (0, 0) and (1, 1) pinned, an
identity within 0.02 returning no curve, a grid that does not fit or fewer
than 64 blocks returning `None`. The design was chosen on the real engine,
not on the no-render simulator (which sat about +0.006 above it): pixel-level
matching with merged knots failed 1f at 0.3234, in-place pairing produced
plateaus (isotonic pooling) on p38, p39 and an Olympus body, every block-mean
variant passed (d06 0.2914 / 0.0137). Measured against the camera's rendition
(`probe_real_raw_base_look`, 8-bit levels): F1 rms 0.75, median +0.19,
against 4.24 / +2.56 before, and four knots instead of thirteen; p37 11.92 /
−2.05, p39 22.50 / −0.60, a Sony ILCE-7M3 2.85 / −1.69 (their with-lift
estimates 12.93 / −5.21, 22.99 / −2.79, 7.02 / −6.30). On the product path
(the release build's own fresh-open recipe, one GPU capture of the cleaner
replayed): 1f 0.2922 and 2f 0.0139, both inside, with the cleaner group 6 of
8 (5c passes on these sites, 6 and 7c do not). `recipe::CALIB_ERA` is 3 and
`pipeline::base_curve_is_pre_era(version, curve)` is `version < CALIB_ERA &&
curve.len() >= 3`: a recipe saved by an earlier version is re-estimated the
first time it is opened, whatever its curve's shape (era 1's washed sampler,
era 2's pixel CDF), and the app, the batch exporter, `serve` and `apply` say
so; an empty curve is never re-estimated, because a develop tuned without a
base look would change under one. Era 2 (v1.5.1 and before) had replaced
only era 1's curves and only by their fingerprint.

One deliberate asymmetry: the fit does **not** apply
`render::limit_tone_sliders` to its proposal, even though the engine applies it
when rendering. The solve is a linear inversion of the knot model, and the
acceptance test downstream is a knife edge — on the hazy-to-clean fixture as
it stood pre-R17 (gated evidence, sparse residual knots) the solved recipe was
only 3 % better than neutral (0.08625 against 0.08918), so a 0.34 % nudge to
the sliders pushed it over `err_before`, tripped the saturation do-no-harm
loop, and ended at 0.1286, far worse than doing nothing. (R17's evidence
fallback moved that fixture to 0.0892 → 0.0229; the historical figures stay
because the knife-edge geometry, not the exact numbers, is why the asymmetry
exists.) The fit does not need to predict the limiter, because it scores
candidates by **rendering** them: it already measures whatever the engine
actually does.

### 4.9 What the local web server refuses

`serve` binds `127.0.0.1`, and that on its own protects nothing: any page the
user visits can POST to a loopback port without a preflight, and a DNS-rebinding
name can read the answers too. The threat model is therefore *a hostile page in
the user's own browser*, and the guarantees are:

- **Cross-origin refusal** ([`foreign_origin`](../src/serve.rs)) runs before
  dispatch, so it covers every route. `Host` and `Origin` must be a literal
  loopback authority **on our port** — an absent port means the scheme default
  (80), not "any port", or a page served on loopback:80 would count as
  same-origin and could repoint the AI base URL through `/api/settings`, after
  which the next Analyze hands over the user's API key.
- **The UI is not frameable** (`X-Frame-Options: DENY`): the port is fixed and
  well known, and a framed click is same-origin by construction.
- **Bounded inputs.** JSON bodies cap at 256 MiB, uploads at 500 MB, SSE
  assembly at 64 MiB for text and 512 MiB for images, and XMP sidecars —
  metadata the user *receives* — at 16 MiB through one reader
  ([`store::read_sidecar_checked`](../src/store/sidecar.rs), which reads BYTES and
  checks the size before validating UTF-8, so an over-cap sidecar is never
  reported as "not readable text"). Responses we *read back* from the AI
  endpoint are capped too ([`advisor::into_json_capped_at`](../src/advisor/mod.rs)):
  the blocking JSON arms used `into_json`, which reads until the server stops,
  and an allocation failure aborts the process rather than raising an error.
  The cap is the **caller's** — an images/edits response carries a base64 frame
  roughly the size of the whole text budget — and the reader preserves ureq's
  `TimedOut` kind, because the caller branches on it to decide whether to warn
  that an accepted (2xx) request may already have been billed.
- **Bounded time, measured in CONTENT.** A streaming call runs under an
  inactivity deadline rather than a total one, because a healthy long
  generation proves liveness through events. But the socket's stall timer
  re-arms on *bytes*, and the SSE keep-alive idiom is a comment line — so a
  server or proxy sending only `: keep-alive` held a worker forever, and the
  per-event cancel check never ran because no event ever arrived.
  `for_each_sse_json`'s progress gate therefore re-arms on stream **content**
  only: comment and blank lines do not count, while `event:` / `id:` lines and
  every byte of a multi-megabyte `data:` line do.
- **Work the caller controls is scanned once.** The multipart boundary must not
  occur in any part (RFC 2046 §5.1.1), and the first version of that guard
  extended the candidate one character at a time, rescanning every part — a
  quadratic in a value the caller supplies, reachable through an uncapped
  `prompt`. `generative::choose_boundary` makes one pass, jumps straight past
  the longest run, and refuses past the 70-character ceiling rather than
  sending a body whose delimiter the content could forge.
- **Bounded work.** `EditRecipe::clamp` caps masks/curves/knots **and strings**
  (`rationale`, mask names, bitmap-mask paths), and the cap is enforced at
  **both** persistence boundaries — `pipeline::write_recipe` and
  `write_xmp_doc` each clamp the copy they write — not only on the render
  routes. A recipe that reached disk used to escape every later reader's
  expectations, and the XMP half was protected only by the convention that
  every caller clamps first, while it is the half that lands beside the RAW in
  the user's library. The strings mattered on their own: an upstream HTTP error
  body reaches `rationale` verbatim, so a merely broken endpoint could write
  megabytes into `recipe.json` and into the XMP.
- **Clamping never decides a deletion.** `POST /api/save` treats a neutral
  recipe as "clear my edits" and unlinks the develop, so that branch is decided
  on the recipe **as sent**, before clamping. Clamp drops whole components
  (a zero-area crop becomes `None`), so a body carrying only a degenerate crop
  clamped to exactly `EditRecipe::default()` and deleted saved work that the
  same request would have *saved* before the clamp was added.
- **Two tabs cannot silently destroy each other's saves.** `GET /api/recipe`
  answers with an `ETag` naming the saved *develop* (`store::recipe_revision`):
  the recipe.json bytes (`"none"` when no save exists — absence is a real
  revision, so two tabs racing the *first* save still collide). No file beside
  the RAW ever answers the GET, so none joins the tag. `POST /api/save` honours
  `If-Match` against the same tag: a stale one gets **412** and writes nothing
  — the clear branch included, since a clear destroys a lost update just as
  surely. The bundled client always sends the tag it loaded and adopts the one
  each save/analyze answers with (the save reply computes its tag *after* the
  commit, so the adopted tag describes the compared state); a
  request without the header (curl, the CLI, older pages) stays unconditional.
  pixels.json and mask rasters stay outside the tag by design.
- **Bounded concurrency, released on unwind.** Eight request slots, each held
  by an RAII permit: a handler that panics on a malformed image still gives its
  slot back, where the earlier tail-release leaked one per panic and wedged the
  accept loop after eight.
- **Header values carry no control bytes**, enforced in the constructor rather
  than by each call site remembering to percent-encode.
- Keys are never returned: `GET /api/settings` answers `key_present: bool`.

### 4.10 The delivery root (v0.30.0)

Two folders, two jobs, and only one of them used to be a setting. The **develop
store** (§4.5) holds the state — recipes, XMP, versions, mask rasters — under a
per-user root that `AUTOSHADE_DATA_DIR` can move. The **delivery root** holds the
finished files, and before R24-5 it was not a setting at all: `./out`, spelled
literally in five places (the CLI deliverable name, the batch renderer's dedup
spelling, the pixel masters, the extracted style prompt, the web download
route), relative to whatever directory the app happened to be launched from —
which is precisely why "where did my export go" had no good answer.

`config::delivery_root()` is now the one reader, and `pipeline::default_out` the
one funnel every deliverable name is claimed through. It resolves the settings
file's `out_dir` over `AUTOSHADE_OUT_DIR` over the default `out`, memoised
(it is read on every output-name claim) and dropped by
`update_local_settings`, the one writer. An explicitly blank field is a real
choice — "the default" — and silences the environment variable too, the same
rule the two AI effort fields follow. The GUI exposes it in Settings beside the
develop store, echoing the RESOLVED absolute path, and its export destination's
「Delivery folder」 arm resolves through it, so this window, the CLI, the web
surface and a batch render name one place.

It is `Trust::Destination` in `config::SETTINGS`, unlike the read-only
`AUTOSHADE_LEGACY_OUT` beside it: a planted value does not merely choose a
folder, it decides where a stranger's developed photos are filed and (via
`guard_readonly`'s own-output allowance) which directory stops counting as the
read-only photo library. Neither a `.env` nor an ambient working-directory
`autoshade.local.json` may supply it.

Three things deliberately did NOT move with it, because they only ever shared
the folder NAME: the develop store (its own setting since v0.13), `out/imported`
where the web surface parks an uploaded SOURCE photo (library input, not a
deliverable), and `store::legacy_out_roots` / `AUTOSHADE_LEGACY_OUT` (a read-only
archaeology path pinned to where pre-v0.13 builds actually wrote, which a new
setting cannot retroactively change). `guard_readonly` keeps the literal `./out`
as an output area alongside the configured root, so repointing the root does not
make a `match` on an older export suddenly refused — but a cwd-relative area
that resolves INSIDE the photo's own folder grants nothing (2026-10-26): a CLI
run from inside the library used to write `out\` into it. A photo that itself
lives in that `./out` may still be written beside.

Since v1.12 the pixel masters left it too (user report 2026-10-18). A delivery
folder is the user's to clean, and cleaning it deleted the files cards are built
on: an old in-place denoise master on a ▣ card vanished, and AI denoise on that
card then failed opening it. `pipeline::unique_out` now claims masters in
`store::masters_dir()` (`<store>/masters/<stem>.<tag>[-n].png`, flat, moving with
`AUTOSHADE_DATA_DIR`), which `guard_readonly` already allows as part of the
store. Older masters are not moved: develops link them by absolute path, and a
vanished one is handled where it is found — `on_master_loaded` drops a ▣ card's
link when the file is gone (not when it merely fails to decode), so the card
works from the photo file again. Settings → Develop store names the masters
folder and opens it, because nothing else in the app deletes masters.

### 4.11 macOS: the bundle, the quit guard, and two spellings of one store

Three facts about a Mac break assumptions this app was built on, and each is
answered in one place rather than sprinkled through the call sites.

**⌘Q is not a window close.** AppKit terminates the process without ever
asking the window, so the unsaved-work prompt every other exit path goes
through was simply never reached. The guard installs
`applicationShouldTerminate:` on the delegate winit already owns, answers
`NSTerminateCancel` when the app is busy or dirty, and then asks the app to
run its ordinary close path — the SAME prompt, not a second one. The decision
itself is `quit::QuitState`, a pure function of three inputs (busy, the
user's already-given answer, unsaved work) with the expensive walk of the
variant strip behind a closure, so the two cheap inputs decide without paying
for it. It is compiled and unit-tested on every platform; only
`class_addMethod` is `#[cfg(target_os = "macos")]`.

**A signed bundle is read-only.** Inside `<App>.app/Contents/` the sidecars
ship at `Resources/python/`, so `config::bundled_helper` stops its ancestor
walk AT the bundle instead of climbing out of it into `/Applications`. Model
weights must NOT land there: writing into a signed bundle invalidates the
signature and Gatekeeper refuses the NEXT launch, so `default_weights_dir`
sends them to the develop store instead. That override travels as one
`--cache` argument appended at the three spawn points, and it is appended only
when it DISAGREES with the sidecar's own script-relative default — an
unconfigured Windows install spawns the argv it always did, byte for byte.

**The store root is spelled differently per platform, on purpose.** The
develop store is `Library/Application Support/AutoShade` on macOS, because
that directory holds applications' display names, and lowercase `autoshade`
elsewhere, because those roots hold existing users' data and renaming a
directory named by a hash of an absolute path orphans every develop under it.
For the same reason the one-time adoption of a pre-rename `autoshop` store is
DISABLED on macOS: no Mac ever ran the old name, APFS is case-insensitive by
default, and an adoption firing there could only rename a directory belonging
to somebody else's program. Both spellings are pinned by a test that asserts
the arms it cannot execute still EXIST in the source — deleting the macOS arm
is otherwise a silent no-op on the machine the battery runs on.

The opt-out is stronger than a source assertion. `adopt_pre_rename_root` takes
the decision as a PARAMETER, the shape `adopt_prefs_between` next door already
used, and both production call sites pass the constant; so the refusal runs as
a BEHAVIOURAL test on every platform — that a directory this build does not own
keeps every byte — and the source check is reduced to confirming those two call
sites pass the constant rather than `true`. Reading the constant inside the
function instead left three of the four branches unreachable on macOS while the
tests describing them asserted unconditionally, which is why the Mac lane failed
on exactly those three for every push after the port; and it left the refusal —
the one branch macOS could take — executed by no test on any platform.

The GUI's own preferences (window size, theme, language) use the eframe
storage key `AutoShade` on every platform. The pre-rename `Autoshop`
roaming-profile folder is adopted at launch on the store's own doctrine
(rename wholesale; on failure keep the LEGACY key for the session so nothing
resets, and retry next launch; both-exist keeps both and uses the new one) —
changing the key alone would have silently reset every current user's window.
The same C2 ruling moved the per-output export registry from
`.autoshop-export-registry` to `.autoshade-export-registry`: the directory is
renamed wholesale on first use, so every claimed deliverable suffix survives,
and a failed rename falls back to the legacy namespace rather than
reassigning filenames. macOS opts out of the prefs adoption for the store's
reason (no Mac ever ran the old name; case-insensitive APFS).

The SETTINGS FILE follows the same doctrine and is the last piece of the rename
to do so. v1.2.0 answered to a second spelling forever — every `AUTOSHOP_*`
environment name aliased its `AUTOSHADE_*` twin, and the loader read
`autoshop.local.json` as a permanent fallback — which meant a v1.1 upgrader's
API keys lived in a file the app would read but never write, so the next save
wrote the new name and the old one silently kept a stale key. v1.2.4 closes
both: the alias door is gone (no `AUTOSHOP_*` name resolves anywhere), and the
pre-rename file is RENAMED ONCE on first load, exactly like the store root — a
same-volume `rename`, both-present keeps both and uses the new one, and a
failed rename falls back to READING the old file for that session so nothing is
lost while the rename is retried next launch. The adoption is latched, so it
answers once per process rather than per settings read.

`scripts/build_app_bundle.sh` assembles the bundle: both binaries, the
sidecars, an `.icns` rendered from the shipped PNG, a hand-written
`Info.plist` (`plutil`-linted, its minimum system version checked against the
deployment target the binaries were actually built for), and an inside-out
ad-hoc `codesign`. Ad-hoc signing is a real limitation and is documented as
one in the README: it costs the user one 「Open Anyway」; ad-hoc signing is
final (the ruling of 2026-09-02: no Apple Developer ID will be bought for this
project). The clearance is per MACHINE rather than per launch: both routes
— System Settings → Privacy & Security → Open Anyway, and right-click → Open in
Finder — record the same decision, and a later version installed over the app
inherits it, so the refusal is a first-install cost rather than a recurring one.

### 4.12 Windows: one AppId, and an uninstall the user answers

Two promises live in `installer/autoshade.iss` — setup upgrades an existing
install in place, and the user can choose to uninstall — and both are
behaviour, not settings, so both are checked by installing.
`scripts/installer_scenarios.ps1` drives the installer through the six states a
user can put it in (fresh install, upgrade over a running program, downgrade,
uninstall keeping the data, reinstall, uninstall deleting it) and asserts what
each one leaves in the registry, on `PATH`, in the Start Menu and on disk.
`.github/workflows/installer-upgrade.yml` runs that same script on a clean
Windows runner against the PREVIOUS published release, so the upgrade is
measured across the version boundary the release notes claim it works over, and
not against a second copy of the same build.

**Upgrading is the same install, moved forward.** `AppId` is a constant GUID
that already survived the Autoshop rename, and it is what Inno recognises an
existing install by, so it is never derived from the version;
`UsePreviousAppDir=yes` then puts the new files where the old ones are,
whatever directory that is. What comes out the other side is one Programs and
Features entry, one `PATH` entry, the same three Start Menu shortcuts
overwritten rather than added to, and every shipped file replaced
(`ignoreversion`) — while `{app}\python\weights\`, the multi-gigabyte
download the sidecars fetch on first use, and the develop store outside `{app}`
are left byte for byte alone, because neither is installer payload. A running
AutoShade holds its own executable open, so `CloseApplications=yes` lets
Restart Manager close it and `RestartApplications=no` declines to start it
again; the log names what it found. Going BACKWARDS is refused: setup reads
`DisplayVersion` out of the uninstall key and compares it NUMERICALLY — a
text compare puts 1.2.10 before 1.2.9 — then stops with a message naming
both versions, which in a silent run is a non-zero exit code and the reason in
the log.

**Uninstalling has two doors and one question.** Programs and Features carries
the entry Inno writes from the AppId, and the Start Menu group carries
「Uninstall AutoShade」 beside the two launchers, so a user who never
opens that control panel still has a way out. Either door asks whether to
delete the two things the installer never installed — the downloaded
weights and the develop store — naming the size found in each and
defaulting to keeping both. A silent uninstall cannot be asked, so it keeps
them unless `/DELETEDATA=1` is on its command line. That question is put with
`SuppressibleMsgBox` rather than `MsgBox`, which is the difference between a
decision and a hang: a plain `MsgBox` from Pascal Script displays even under
`/VERYSILENT /SUPPRESSMSGBOXES` and waits there for a click nobody is present
to give. Program files, shortcuts, `PATH` entry and registry entry go in either
mode; the install folder itself goes only when the data went with it. The
`PATH` entry goes by span, not by re-joining: setup records whether it wrote
the separator in front of its directory or appended the directory to a PATH
that already ended in `;`, and the uninstaller deletes exactly that span, so
a PATH that ended in `;` before setup — a GitHub runner's does, a developer's
usually not — ends in `;` after uninstall. The workflow's first run found the
old split-and-rejoin eating that trailing separator; the chain now runs under
three PATH shapes (as found, trailing `;`, trailing `;;`) and asserts the
bytes come back identical under each. An install made by an installer
before 1.2.4 recorded only that it added the entry, not whether it wrote the
separator, so over such an install the uninstaller takes the entry alone and
leaves any separator — exact for the Windows default user PATH, which ends
in `;`, and at worst one trailing `;` otherwise; that is what the chain
asserts when its base is a pre-1.2.4 release, and it goes back to byte
identity by itself once the previous release is 1.2.4.

A scenario run must never be able to touch the real install, so the identity is
a compile-time parameter: `/DAppIdOverride` and `/DAppNameOverride` give a test
build its own GUID, its own Start Menu group and its own installer-state key,
and a release compile passes neither and therefore always gets the constants.
The scenario script asserts that, and photographs the shipped install's
registry entry, directory and Start Menu folder before and after to prove they
did not move.

### 4.13 The update check (v1.18.5) — `src/update.rs`, `src/bin/gui/update_check.rs`

The desktop app asks one place one question: GitHub's latest-release record
of this repository (`update::LATEST_API`). It never downloads or installs
anything.

The library's half (`update::fetch_latest`) sends one `GET` with two headers
of its own, `User-Agent: AutoShade/<version>` and
`Accept: application/vnd.github+json`; the HTTP client adds `Host` and
`Accept-Encoding`. No key rides along — the advisor's request builders,
which attach keys, are not used — and no identifier, nothing of the user's
and nothing of a photo. Redirects are not followed: the address is fixed, so
a redirect is an answer that was not asked for. The connection may take 5 s
and the whole request 10 s. The reply is untrusted. At most 1 MiB of it is
read, and a longer reply is refused, not cut and parsed. Two fields are
used: `tag_name`, accepted only as `v?MAJOR.MINOR.PATCH` in plain digits and
compared number by number (`update::Version`, so 1.18.10 is newer than
1.18.9), and `html_url`, used only when it lies inside this repository on
github.com — otherwise the fixed releases page (`update::RELEASES_PAGE`). No
text of the reply reaches the screen. What went wrong is one of three things
a person can act on (`update::CheckError`): no answer, a refusal, an answer
that cannot be read.

The window's half (`update_check.rs`) holds the rules. The AUTOMATIC check
starts on the first frame, on its own thread, so it never delays startup or
holds the UI thread. It runs when its switch is on
(`UpdatePrefs::auto`, on by default, kept in the settings file), the
environment variable `AUTOSHADE_NO_UPDATE_CHECK` is not set to something
non-empty, and 24 hours have passed since the last automatic check started
— stamped at the start, so a network that fails is not asked again at every
launch. It is silent on every failure. A check that finds a newer version
raises one notice, held until the workspace is showing (the mode page draws
no notices), unless the user chose to skip that version. **Check now**
(Settings → About) always asks, and the row states the outcome. With the
environment variable set the switch is drawn off and disabled, and the
stored choice is left as it was. The newest version found is kept in the
settings file so the row can still name it after a restart inside the 24
hours, and is dropped once the running build is that version or newer. The
release page is handed to the system browser (`egui::Context::open_url`).

Under `cfg(test)` the automatic check never starts, and a check nobody
injected a fetch for answers "no connection" without touching the network.
The window's tests drive every rule through an injected fetch and clock; the
library's tests read the request's headers and each kind of reply on a stub
bound to the loopback interface. The command line and the web server do not
call the module.

### 4.14 Two photos of one scene — `src/pair.rs`, `src/pair/`

The Workshop's two-photo steps (measure, composite) are one library module,
[`src/pair.rs`](../src/pair.rs) with its blocks under `src/pair/`. Two names
run through it: **A** is the photo on the canvas — every output is in A's
frame and at A's size — and **B** is the other photo, which may differ from A
in size and lens. That difference is why none of this is a stack: the stack's
loader refuses exactly it, and `pair::load::stack_compatible_files` is the
stack's two checks, run as the Workshop's pre-flight before a stack's plan
card shows. Every block runs on master pixels, before any develop, and returns
its pixels with a report of what it measured, or a typed `Refusal` the
Workshop turns into a sentence.

**Reading the photos and the areas.** [`src/pair/load.rs`](../src/pair/load.rs)
reads both photos the way a stack reads its frames — through A's base part
and through sixteen bits — so a RAW B enters as its neutral pixels through
A's camera profile and Look, and its own saved develop is not baked in.
[`src/pair/regions.rs`](../src/pair/regions.rs) turns an `Area` — `all`,
`box`, `sky`, `ground`, `subject` — into a soft mask on A's frame: `sky` and
`subject` are what the segmentation sidecar cuts on A, `ground` is one minus
the sky, and the segmenter is a closure so tests hand in a fake. The user's
box is drawn on the frame the user sees and read on A's master frame;
`seen_box_to_master` (the CLI) and `plate_box_to_master` (the window) are the
one conversion (`Masks::cut` builds the masks).

**The chain.** [`src/pair/composite.rs`](../src/pair/composite.rs) runs every
stage in one pass, in this order:

| stage | file | reads | returns |
|---|---|---|---|
| align | [`align.rs`](../src/pair/align.rs), `align/` | A, B, the areas | B warped onto A's frame, `AlignReport`: scale, rotation, the radial terms, a tier per area (pixel / outline / none), the skyline's coverage and the mapping's uncertainty |
| fill photos | [`fill.rs`](../src/pair/fill.rs) | each fill photo, aligned on its own | one layer: B, and each fill photo only where the layer has nothing, after a gain field, a shift field and a seam; `FillReport` per photo, a refused photo left out with its refusal |
| check | [`check.rs`](../src/pair/check.rs) | the aligned layer | the disagreement `Map` and `CheckReport`: per tile, agrees / light / geometry (agrees after a shift) / content / no detail, and the pair's exposure difference in EV |
| replace | [`replace.rs`](../src/pair/replace.rs), [`edge.rs`](../src/pair/edge.rs), [`silhouette.rs`](../src/pair/silhouette.rs) | the aligned layer | A with B's area in, along a soft border; `ReplaceReport` |
| dehaze | [`dehaze.rs`](../src/pair/dehaze.rs) | the replaced picture | B's haze subtracted in linear light; `HazeReport` |
| light | [`light.rs`](../src/pair/light.rs) | the dehazed picture | the placed area relit to A's large-scale light and colour, A's own lights put back over it; `LightReport` |
| grain | [`grain.rs`](../src/pair/grain.rs) | the relit picture | A's grain synthesised over the placed area; `GrainReport` |

The dehaze comes before the light because the light's gain is fitted on
haze-free values (A's own haze light is added back with the haze that was
removed), and the grain comes last so no later stage rescales it. Each stage
writes the placed layer through one mixing rule over one outside layer (A,
with the replace's fill band), and the picture is clamped to 0..1 only at the
end. `CompositeReport` holds every stage's report. Each block is also public
on its own (`align`, `check`, `replace`, `dehaze`, `match_light`,
`match_grain`, `composite`).

**Units and sizes.** Every px a report states is a full-resolution px of A.
The alignment is estimated on working copies of at most `WORK_EDGE` (2048) px
on the long edge and applied at the frame's own size; a measure loads both
photos at `MEASURE_EDGE` (2048 px), a composite at full size. Constants
written in px are px of a 9568 px frame, scaled to A's long edge.

**One accessor for A's region.** Every block that measures A on its own area
reads that area through `edge::a_region`: A's own side, read from A's own
light with the segmenter's mask only as a guide
([`silhouette.rs`](../src/pair/silhouette.rs): the pixels within a band of the
mask's border are decided by `t = (log L − log L_out) / (log L_in − log L_out)`
at one half, connected to their side's core), less a rim of A's safe margin —
`ceil(p90)` of A's own 10–90 % edge widths (`safe_margin`, `off_rim`). The
whole frame and a box are taken as they are. The light match and the grain
match read it; the dehaze reads the same two pieces for A's sky and its
ground cells; the fill band (`fill_layer`) trusts A's other side only beyond
the same margin. The segmenter's mask is a guide and not the truth because
its border can sit tens of px off the skyline.

**The border.** `edge::cut_weight` builds B's placement weight for a cut area.
B's silhouette starts as A's and is re-read from B within `LEVEL_BOX` (20) px
of A's border (`silhouette_of`): B's opacity on its luminance blurred at
0.7 px at one half, the other side keeping only what connects to its core.
The weight is soft only within `p90 / 2 + 0.5` px of B's own silhouette, `p90`
being of B's measured 10–90 % edge widths on the third of the profiles with
the highest contrast to noise (`edge_widths`), or half the feather when fewer
than `MIN_PROFILES` (10) profiles can be measured. In that band B's opacity is
read against 41 × 41 box means of B on each side of B's FINAL silhouette,
outside its own band, so the band follows B's edge wherever B's silhouette
lies (`levels`). The replace writes, per pixel of the band, either B unmixed
over A or a plain mix, whichever has the smaller expected error under the
border's own distribution of readings. Where B (and its fill photos) ends
inside the area, the weight ramps over the border's width like any edge, and
what B does not reach keeps A's pixels.

**The far-plain rules** (`silhouette::far_plain`). On a hazy far plain B's
ground can stay brighter than half-way to its sky for tens of px below the
real horizon, so a silhouette read from B's levels would fall below the
plain's edge. On a far-plain column — B's first ground row no more than 40 px
above A's horizon row, and A's step inside the rows searched (`far_rows`:
80 px above that row to 160 below) — B's silhouette is instead B's own horizon
step: among B's local maxima of the log-luminance drop (over 0.03 across
4 rows), the one nearest A's step within `FAR_STEP_REACH` (15 px), else A's
step, with a 9-column running median. A's step is the first drop over 0.15,
refined to its maximum within 8 rows, a 41-column running median, and held to
one contour (`continuous`: a column jumping by more than the reach from its
neighbour is re-read near the neighbour's row). The rule only lifts B's
silhouette: a step below B's own first ground row is the foot of a far ridge,
and that column keeps B's own row. B's own first ground row is held to the
same 9-column running median as the pick, within each run of far-plain
columns, before the guard and the reach test read it, and the kept branch
sets the column's silhouette from it: read per column, it strayed and put
the contour on itself in that column alone. Then the contour is the LOWER of B's row
and A's step, A's only within the reach below B's: B's ground is placed only
where both photos say ground. Then nothing below the horizon line is sky:
the far columns' contour is carried through the columns between them
(`horizon_line`: linear between the nearest far column on each side, the
nearest alone toward a frame end), and B's silhouette at or below it is
ground in every column B covers — a column whose skyline on A is a butte's
flank otherwise kept B's levels reading, which read the hazy plain beside the
butte as sky down to its skirt. The dehaze reads the same rows
(`in_far_rows`): a rock component whose top lies in them is a far ridge on
the horizon and is treated as ground, while a butte standing above them keeps
its columns out of the ground plane's row profile.

**The other blocks in brief.** The dehaze ([`dehaze.rs`](../src/pair/dehaze.rs))
reads the airlight from B's sky just above the far horizon, fits a ground
plane `h(y)` on 8 px cells, and gives everything that stands nearer than the
plane — a cell whose darkest light, raised by three of B's noise σ, is under
the plane's haze at its row (`I ≥ A·h`) — one haze per standing object, the
plane's at the median row where the object's columns reach the plane
(`standing_objects`); it caps every cell at a noise floor read on the cell's
2 × 2 means (`half_means_where`); the rest of the modelled haze is left in place
and reported. On a ground cut each placed pixel takes the haze of its own
surface (`dehaze/ground.rs`): a cell holds ground when it holds placed
ground and reads B's placed ground only, the plane exists only below the
rows where its model is clamped, a ground cell without a value takes the
nearest ring's per surface, and a pixel — read as standing or plane by the
cell's test at its own half-resolution pixel — takes the haze of its own
surface over its four cells, on an edge between the two the mix of their
hazes by its own dark channel; every per-pixel reader (the removal, the
report, the light match's haze light) reads that one plane. The light match ([`light.rs`](../src/pair/light.rs))
fits a gain field and A's own haze light jointly at the scale chosen by 5-fold
cross-validation, leaves A's own lights and hot pixels out of the fit, and
puts A's lights back over the placed area afterwards (`restore_lights`). The
grain match ([`grain.rs`](../src/pair/grain.rs)) measures A's grain per
brightness bin in five Difference-of-Gaussians bands and synthesises only the
variance each band still lacks, leaving discs around A's lights out of both
sides (`light_discs`).

**Memory.** `composite_peak_mb` estimates the composite's peak at full size
from its buffers (58 bytes per pixel of A at the replace's peak, more for the
alignment and each fill photo); the Workshop's `composite_memory` compares it
with the machine's free memory before starting and refuses with `NoMemory`
when it does not fit. The estimate is not a measurement: nothing reads the
process's peak.

**Where the Workshop calls it.** The planner has two steps for it
([`src/workshop/step.rs`](../src/workshop/step.rs)): `Step::Measure` (an area
list, `Weight::Direct`; a run of consecutive measures runs whole, the reply
ends after its last and the planner is asked again once with the numbers and
every map of the turn, `Again::Measured`; `parse_reply` refuses one photo twice
in one run) and `Step::Composite` (one area, the light / grain / dehaze
switches and up to three fill photos, `Weight::Confirm`). Several sources are
a chain of composites: each runs on the card the one before made, so the
`pair` types stay two-photo. The planner's pictures are one rule for the
window and the CLI session,
[`src/workshop/pictures.rs`](../src/workshop/pictures.rs): at most
`PLANNER_PICTURES_MAX` (8) per call — the canvas, the photo as opened, the
turn's maps (`TurnPictures`, one per measured photo), then the other bench
photos, alone while they fit, else the ones named this turn alone and the
rest on labelled contact sheets of 12; a bench photo left without a picture is named to the planner. `Step::Adjust`, `Fill` and `Reimagine` name bench photos in `refs` ([`src/workshop/refs.rs`](../src/workshop/refs.rs)), each shown to the step as that photo's current develop: the AI edit takes them as named references in place of the library's (`pipeline::edit::named`), the image model as a second picture (`generative::reference`; a custom template needs `{reference}`). `Step::Each` (always
`Weight::Confirm`) runs the steps of `INNER_STEPS` on every other photo of the
bench or the folder: [`src/workshop/each.rs`](../src/workshop/each.rs)
`run_each` opens ONE headless `Session` per photo, in order on one worker,
and saves each through the session's `save` — the store's gated write a
paste makes (`backup_saved_develop`, then `commit_analyzed_develop` under the
develop lock); a `look` copies the canvas card's develop through
[`src/paste.rs`](../src/paste.rs), the paste's own shaping, moved out of the
window so the CLI shares it. The window's `workshop_each.rs` leaves out every
target the navigation stash holds unsaved work for, resolves the export
folder once, and lands through the two-photo steps' message; the CLI's
`--folder` names the folder. Custom modules: [`src/formula.rs`](../src/formula.rs)
is a straight-line language over whole images (number, plane, image; linear
light; the functions of `FUNCTIONS`, each a primitive the app has —
`render::blur_plane`, `pair::rec709_luma`, the Oklab pair, the hashed noise —
or an element-wise loop); `formula::check` parses it by recursive descent and
types it before anything runs, and computes from liveness the peak number of
planes alive at once, which `formula::apply`'s metered evaluator (a value
freed at its last use) holds to; `apply` clamps `out`, blends it over the
source by the area in linear light, and keeps the source bit for bit where
the area is 0, where `out` is not finite, and where `out` leaves a value as
`src` gave it. [`src/custom.rs`](../src/custom.rs) keeps the modules as
`<store>/modules/<name>.json`, checked on every read, and runs one
(`run_files`: the pixels read as a composite reads A, the area cut by
`pair::regions::mask`, refused when free memory is below `estimate_mb`).
The steps `make_tool` (DIRECT; `custom::make` tries the module at the
advisor's preview edge before it is saved), `tool` (CONFIRM; a new master and
card) and `drop_tool` (CONFIRM) live in
[`src/workshop/tools.rs`](../src/workshop/tools.rs) behind the session's
switch; off, the request's schema leaves them out (`step_schema_for`) and
the planner's text says nothing of modules. On, the text describes every
parameter field and role, and `custom::planner_lines` gives the modules whole
(up to `PLANNER_FILES_MAX`, the newest first), so one can be rewritten with
its controls kept. The window's
[`src/bin/gui/panels/workshop_modules.rs`](../src/bin/gui/panels/workshop_modules.rs)
is the fold under the bench (the switch is a preference) and the workers,
under the memory permit; the CLI's `module list|check|run` is
[`src/cli_module.rs`](../src/cli_module.rs). Built-in modules:
[`src/custom/builtin.rs`](../src/custom/builtin.rs) is a table (`ALL`) of
modules whose work is a step the program already has — the first is the
two-photo composite — each a name, its window words, its inputs (a bench
photo, fill photos, an area, switches whose defaults are read from the
program's own value, `pair::Params::default()`) and buttons that build the
`Step` a planner's JSON would. `custom::list` puts them first; no written
module may take their names (`name_refusal`), and a `tool` naming one is
refused with its steps. They are not behind the switch. The window's
[`src/bin/gui/panels/workshop_builtin.rs`](../src/bin/gui/panels/workshop_builtin.rs)
draws every entry from the table at the top of the fold and hands a button's
step to the driver as a plan of one step (`ws_run_step`, no planner call);
`module list` prints them, and `module run` on one names its command.
[`docs/MODULES.md`](MODULES.md) is the public reference a module is written
from (the file, the language, the limits, the built-ins); `custom::tests_doc`
holds its function list, its given names and every limit to the code.
A written module is also a control: [`src/custom/applied.rs`](../src/custom/applied.rs)
is the card fact `modules` (a copy of the module, its values, its switch, and
the area painted for it, [`src/custom/area.rs`](../src/custom/area.rs)),
drawn by `render/finish.rs` after the straighten and before the crop, offered
to the AI edit as `module.<name>.<param>` only while on, and searched by the
reverse fit (`pipeline/fit_run.rs`, `with_modules`): over the plain fit, and,
where the pictures pair by pixel, again over a fit toward the target with the
modules' own part taken off; the closer one ships. A module the photo does not
carry (`FitRun::offered`: `custom::plug_ins` with the preference `fit_plug_ins`
or `--plug-ins` on, empty by default) joins that fit when the target is the
photo with that light on it: with the light taken off the target the two must
pair by pixel, the one that leaves them closest first, each next only if it
brings them closer still. It leaves the card again if it ends off; with none on
the card before and none after, the plain fit ships unchanged.
[`src/bin/gui/panels/plugins.rs`](../src/bin/gui/panels/plugins.rs) is its
section, once in each of the three modes; its brush is the mask brush's own
session, its presets are [`src/custom/presets.rs`](../src/custom/presets.rs).
A band of brightness or hues (`custom::Band`, four parameters of one role) is
one strip there ([`src/bin/gui/panels/band.rs`](../src/bin/gui/panels/band.rs)),
and a point (`Role::Across` with `Role::Down`) is placed on the canvas.
Three written modules come with the program
([`src/custom/shipped.rs`](../src/custom/shipped.rs), JSON files built into
it): `custom::list` and `load` give them unless a saved file stands in, and
neither they nor their presets can be deleted. Their words are i18n keys,
shown through `plugin_word`.
[`src/workshop/run_pair.rs`](../src/workshop/run_pair.rs)
runs them through `PairTools`, a set of closures tests replace with fakes; its
production set calls `measure_files` and `composite_files`, the two
functions that load both photos and run the blocks. The CLI's `pair` command
([`src/cli_pair.rs`](../src/cli_pair.rs)) and the window
([`src/bin/gui/panels/workshop_pair.rs`](../src/bin/gui/panels/workshop_pair.rs))
call the same two. The program's own sentences — what lines up, what was
estimated, what no step can fix — are composed from the reports
(`measure_caveats`, `composite_caveats`), not by the model. In the window a
composite lands as a `VariantKind::Stacked` card named "Composite n", the undo
of a composite card with nothing left to undo goes back to the card it came
from (`ws_undo_composite`), each bench photo keeps its letter for the
conversation (`slots`), and a typed "continue" confirms a waiting plan only
when none of its steps can spend a paid call (`typed_continue` in
[`src/workshop.rs`](../src/workshop.rs)).

**Tests.** The pair blocks are tested on `pair::fixtures`, a synthetic pair
with its ground truth (B's known transform, a patch seen from another
viewpoint, a patch of other content, a known haze plane), and on small
scenes built inside each test: `tests.rs` (the loader, the pre-flight, the
masks, the refusals, the box conversion), `tests_align.rs` (the alignment and
the check against the fixture's truth), `tests_blocks.rs` and `tests_edge.rs`
(the pixel blocks and the border against known answers), `tests_fill.rs`,
`tests_haze.rs`, `tests_grain.rs`, `tests_sil.rs` (A's silhouette and the
far-plain rules) and `tests_chain.rs` (the whole chain through `composite`),
all under `src/pair/`. The Workshop's steps are tested over a loopback stub of
the analysis role and faked blocks in
[`src/workshop/tests_pair.rs`](../src/workshop/tests_pair.rs) and, for three
photos and more, [`src/workshop/tests_multi.rs`](../src/workshop/tests_multi.rs),
and for `each`, [`src/workshop/tests_each.rs`](../src/workshop/tests_each.rs);
the window's in
[`src/bin/gui/tests/workshop_pair.rs`](../src/bin/gui/tests/workshop_pair.rs),
[`src/bin/gui/tests/workshop_pair_multi.rs`](../src/bin/gui/tests/workshop_pair_multi.rs) and
[`src/bin/gui/tests/workshop_each.rs`](../src/bin/gui/tests/workshop_each.rs),
the command's parsing and output in `src/cli_pair.rs`, and
[`tests/pair_cli_json.rs`](../tests/pair_cli_json.rs) runs `autoshade pair
… --json` as a process and parses its whole output. None of them calls a
model or the segmentation sidecar.

## 5. Why Rust — and the whole stack, named

Cross-platform, no GC pauses on large-image pipelines, first-class image crates,
single-binary distribution, trivial `std::process` shell-out to `claude`.
Toolchain in use: rustc/cargo **1.94.1**, **edition 2024**. Since v1.2.4 that
version is PINNED rather than observed — [`rust-toolchain.toml`](../rust-toolchain.toml)
carries the channel, `rustup` honours it for every `cargo` call in the
repository, the release and build workflows assert that the runner got it
before they compile anything, and `scripts/check_docs.py` compares this
sentence against the pin, patch included. Before that the sentence said
"verified locally" and meant it: one laptop, one day, while CI built the
published binaries with whatever `stable` was that morning.

The rest of this section is the complete list of what this project actually
depends on, with each entry's REASON — because "first-class image crates" is a
slogan, and a public repository that is being copyright registered should be
able to answer "what is in it" without anyone reading `Cargo.lock`. Every crate
below is a DIRECT dependency in [`Cargo.toml`](../Cargo.toml), whose own
comments are the source of these one-liners.

**Runtime (both binaries).**

| crate | why |
|---|---|
| `anyhow` 1.0.103 | the application error type everything fallible returns |
| `base64` 0.22 | the preview image goes to the vision API as a base64 `input_image` data URL, and images come back the same way |
| `brotli-decompressor` 5.0.3 | bounded decompression of modern Lightroom `MaskBrushTable` objects from the sibling ACR store; pinned to the version already present through jxl-oxide |
| `bytemuck` 1 | zero-copy `Vec<[f32;3]>` ↔ `Vec<f32>` casts in the orientation stage — a 61 MP portrait RAW otherwise pays three ~732 MB full-frame copies (`render::orient_f32`) |
| `clap` 4.6.1 (`derive`) | the CLI surface: subcommands, `--jobs`, `--strength`, the rest |
| `crc32fast` 1.5 | the sidecar payload's integrity check (`xmp::payload`): a CRC over the recipe JSON and over each embedded raster, so a truncated or hand-edited sidecar is refused rather than restored. Already locked through png |
| `dotenvy` 0.15 | reads `.env` — under the trust table of §3, which is why a `.env` may carry a `Secret` and not a `Destination` |
| `flate2` 1.1 | the sidecar payload's compression (`xmp::payload`): the recipe JSON rides in one root attribute, zlib + base64. Already locked through png (miniz_oxide underneath, pure Rust) |
| `getrandom` 0.3.4 | CSPRNG bytes for the `serve` session token gating image URLs; anything seeded from the clock is guessable, which is the whole attack. Already transitive, so no new dependency |
| `image` 0.25 | baked-source decode + every export encode. `default-features = false` and the codec set is opt-in one at a time — `jpeg`, `png`, `tiff`, `webp`, `bmp`, `gif`. avif/heic stay OUT because they mean a C toolchain (dav1d) this tree does not have; R27 added the last three only after checking each one's dependency closure (all pure Rust, no `build.rs`, no bundled C) |
| `md5` 0.8.0 | verifies the content-addressed key of an ACR `MaskBrushTable` object before parsing it; integrity only, never authentication, and pinned to the version already present through rawler |
| `qcms` 0.3 | ICC → sRGB for baked imports; LR's "Edit in…" exports ProPhoto 16-bit TIFFs, and treating those pixels as sRGB fed every tone decision wrong numbers. Pure Rust |
| `rawler` 0.7.2 | RAW decode — 24 formats, 725 camera models, embedded preview, full EXIF, as-shot WB (§4.1) |
| `rayon` 1 | row-parallel per-pixel stages; it was already in the tree (rawler's demosaic uses it), so our serial tail joins the same pool. Every conversion is per-pixel independent, so outputs stay bit-identical |
| `serde` 1.0.228 (`derive`) + `serde_json` 1.0.150 | `EditRecipe`, `recipe.json`, `variants.json`, the style index, and every AI request/response body |
| `thiserror` 2.0.18 | the typed error enums whose arms callers branch on — `advisor::AdvisorError` is the one that matters (a CLI envelope failure and a bad verdict are different recoveries) |
| `tiny_http` 0.12.0 | the local web server behind `serve` (§4.9) |
| `ureq` 2 (`json`) | the blocking HTTP client for every AI endpoint, including the SSE streaming arm, and for the update check's one request (§4.13) |

The `gpu-match` feature, part of `gui`, adds the reverse fit's previews on the
graphics card. The desktop's **Render device** choice turns it on for the
fold's fit; everywhere else `AUTOSHADE_FIT_GPU=1` does. `pollster` waits for
`wgpu` setup. The fit shader combines white balance, the lens vignette, tone and
RGB curves, HSL, grading and saturation in one pass. Each solve reuses its
buffers. The CPU scores previews, checks rounding and renders unsupported recipes.

**Native GUI**, behind the `gui` feature so a plain `cargo build` / `cargo test`
never pulls in winit and the GL stack: `eframe` + `egui` **0.29** (the desktop
app, with `eframe/persistence` remembering window geometry and our own prefs),
`rfd` 0.15 (native file/folder dialogs), and `ab_glyph` 0.2 — the same version
egui pulls — used to pre-validate a CJK font before handing it to egui, which
panics on an unparseable one, so font loading degrades safely.

**The GUI's modes.** The desktop app opens on a mode page
([`src/bin/gui/mode.rs`](../src/bin/gui/mode.rs)) on every launch — Landscape,
Portraits, Normal, Workshop — and the choice is a GUI-layer preference only: `Prefs.mode`
in `gui-prefs.ron`, read back just to mark the last card. A mode is a table of
display switches (`Mode::shell`) that the shared panel code reads at the one
place each switch governs — which sections are drawn, the Open dialog's
extension order. The
library, the CLI, the web UI and the recipe format know nothing of it, so no battery, gate or saved develop forks
on a mode.

**The Workshop (2026-11-28).** A conversation over the canvas photo and the
other photos on its bench, in three layers; its two-photo steps, measure and
composite, run the pair module of §4.14. The library half is [`src/workshop.rs`](../src/workshop.rs): ONE
analysis-role call, `workshop::plan`, reads a `View` of the state (the active
card and its controls, the cards, the bench by label and the label on the
canvas, the box the user drew, the undo depth), a bounded `Transcript` and the
pictures, and answers a strict-JSON `Reply` — what to say, and an ordered list
of `Step`s from a closed set whose schema refuses anything else. The model
never runs code; the PROGRAM gives each step its `Weight` (DIRECT, or CONFIRM
for a paid, slow or new-master step) and composes the closing line from the
steps' `Outcome` notes, and the planner is asked again only when a step fails
or a reply is refused, at most `TURN_MAX_PLANNER_CALLS` times per message. The
module's head carries the coverage table: every verb of the three other modes,
and the step that covers it or why none does. Spend and stop are
[`src/advisor/spend.rs`](../src/advisor/spend.rs): a `Ledger` counts the
requests actually sent at the send points (`post_ai_json_with`, the `claude`
spawn, the image endpoints) and a `Cancel` is checked before every model call
and kills a running `claude` child or sidecar; both are thread-scoped, so a
scope installed around a worker reaches every send point under it. The
desktop app's ✕ shares its flag with the library's `Cancel`
(`Cancel::sharing`): the AI analysis stops for real, where before
2026-11-28 it ran on — and billed — after ✕.
The window half is [`src/bin/gui/panels/workshop.rs`](../src/bin/gui/panels/workshop.rs),
a view over plain data that emits intents, and the driver between them is
[`src/bin/gui/panels/workshop_run.rs`](../src/bin/gui/panels/workshop_run.rs):
the planner on a worker under the turn's `Cancel` and the conversation's
`Ledger`, then each step through the app's OWN action
([`src/bin/gui/panels/workshop_steps.rs`](../src/bin/gui/panels/workshop_steps.rs)
— `spawn_analyze` with its judge switch, the retouch panel's starters, the
reverse-fit, `start_render_with`, `save_xmp`, the undo history and the strip),
finished by that action's own landing in `poll_workers`. The AI edit's judged
check and the planner's picture render through one function,
`render::render_any`, for a RAW and a baked file alike. The drawn box is kept
in the plate's frame (turned, uncropped, not straightened), where the fill and
heal masks are painted, and the planner is told it mapped into the frame a
`frame` step's crop is written in. Every model-calling
worker the steps start runs inside `model_scope`, so Stop reaches it and the
badge counts it. The CLI's `workshop` command runs the same turn loop
headlessly through `workshop::run::Session`, the library's functions in place
of the window's actions.

**Normal mode's panel.** Normal is the same table of switches, not a second
workspace: `Shell::one_click_sidebar` draws
[`src/bin/gui/panels/normal.rs`](../src/bin/gui/panels/normal.rs) in place of
the shared panels, and `full_toolbar`, `library_batch_rows`,
`canvas_tool_marks` and `variant_strip` hide the rest (§4 of the design: the
toolbar keeps mode / open / undo / redo / compare / settings, the library
panel its folder and thumbnails, the canvas Fit and 1:1). Every verb on the
panel is an existing door. A one-click look is `pipeline::produce_recipe`
through the analyze worker every analysis shares (`spawn_analyze`): a preset
is `Guide::Direction` with a fixed text from
[`advisor::presets`](../src/advisor/presets.rs) (six looks, each saying what
to do and what not to do — only `mono` asks for `convert_to_grayscale`), and
"match my reference photos" is `library::rebuild_named` over the picked
folder followed by `Guide::Library` at Style 1.0 with the reference photos
sent; the build holds `busy` like any worker and remembers the photo it was
started on (`NormalState::build_photo`), and a look that cannot start when it
lands is said on the line, not dropped. That folder lives in its own file because the library takes a NAME:
`library::file_name("")` is the historical `reference-library.json` and
`library::NORMAL_NAME` is `reference-library-normal.json`; the unnamed calls
(`load`, `path`, `summary`, `rebuild`) act on the thread's current name,
which is the default unless a caller is inside `library::with_library` — the
analyze worker wraps `produce_recipe` in it, so the pipeline's own library
read and its signature are unchanged and no other caller sees a difference.
The four sliders write `exposure_ev`, `contrast`, `temperature_k` (warmth =
100·log2 of the temperature over the as-shot anchor) and `saturation`; the
noise switch is the Retouch panel's AI denoise (`set_normal_denoise` calls
`start_ai_denoise`, so the same worker, model and strength, and the ◈ card it
lands is what the canvas shows and the save renders; off switches back to the
card it was made from, on again re-shows the remembered ◈ card with no second
run, the live recipe carried across both ways, and with it the look's undo
history — `take_look_history` / `carry_look_history` keep every step's recipe
on the card now on screen, where `load_active` would reset it;
`after_normal_denoise` records the card after `Msg::Retouched`);
Save is `start_render_with` (a jpg at a quality step, into the one export
destination — never beside the photo, which `pipeline::guard_readonly`
forbids — and `OutName::Numbered` for a name the app made: `pipeline::claim_numbered`
claims the bare name or the first free `-2`, `-3`, … beside it by
`create_new`, so a second save never replaces the first and is not refused; a
file picked in the save window is `OutName::Chosen` and is replaced, as that
window confirmed), and Ctrl+S / Ctrl+E take the same
path in Normal; "apply to every
photo" settles that folder first, then runs `start_paste_to` and
`start_batch_render_for` over the folder, numbered the same way (each
numbered name joins the batch's `renamed` disclosures). A mode without canvas tools holds
none armed: `put_down_hidden_tools` runs at the head of the status bar each
frame, before the status text and the canvas are drawn. The status bar's
marker in Normal follows the jpg (`normal_look_mark`: the card on screen — the
file it renders from — and its look against the ones the photo opened with or
a landed Save-group delivery last wrote), not the develop record the
workspace's marker compares. `guard_readonly`'s two refusals are
typed (`pipeline::OverwriteRefused` and `pipeline::SourceFolderRefused`, same
messages as before): Normal's numbered saves step past the first and meet only
the second, which the batch worker counts per photo by type
(`ExportOutcome::Batch::refused`) and Normal words plainly on both the single
and the batch path, never by matching its English.

**The Portraits mode's panel.** Portraits keeps every shared panel and adds
one above them: `Shell::portrait_panel` draws
[`src/bin/gui/panels/portrait.rs`](../src/bin/gui/panels/portrait.rs) at the
top of `controls_column`. Its four groups are doors the workspace already has.
"Find people and faces" is one worker running two sidecars on the
original-frame preview — `segment::segment_file` with the `subject` target and
`face::detect_faces` — and its landing (`on_portrait_found`) adds or
re-points four bitmap masks by `MaskRole` (`face::portrait_adjustment`,
`face::skin_adjustment`, `face::background_adjustment`), so a second search
moves the rasters and keeps the sliders. A search that finds no face takes the
face's masks off both layers. On a two-layer card the masks and the
sliders are those of the layer in focus, while the skin limits, the face a heal
is held to and the person a blur keeps sharp are read from both layers; a group
whose masks are in the other layer says so. The skin, eyes and background sliders
write `LocalAdjustment` fields of the mask with that role (soften = texture
and half as much clarity, crisp = sharpness and half as much clarity, darken =
exposure, fade = saturation), and the background group's blur is the card's
`LensBlur`, its "keep the person sharp" switch the blur's `protect` raster
(the background mask's own subject matte); "prepare the blur" is the Lens Blur
section's `start_depth`, whose landing (`after_portrait_depth`) aims the focus
at the skin range's sample point. The AI portrait look is the Normal preset
door with `advisor::presets::PORTRAIT`, whose text asks for `kind=ai` masks
on the three portrait targets `AI_MASK_TARGETS` gained: `openai::expand_ai_mask_intents`
turns `face` / `eyes` into a role-carrying bitmap mask that names no raster
and `background` into the subject cut, inverted, and `face::resolve_face_masks`
outlines the first two on the photo's own frame during the analysis (and at
`apply` / `render`), caching the two rasters beside the develop and taking out
— with a typed note — a mask that has no face to stand on; the model's
coordinates are never read. "Keep skin natural" is panel state, not a recipe
field, kept per photo and card. Opening never changes a value: when the
photo's strip or a saved version is read from disk, each card read whose
edit `face::skin_values_beyond` finds past the limits is entered off
(`decide_keep_skin_for_photo` / `_for_card`); every other card, including
one this session made, is on, and a forked card inherits its parent's
switch. The user's turning it on (`set_keep_skin`) is the one act that
clamps a saved edit, and it says how many values it moved. While it is on,
`guard_portrait_skin` runs `face::keep_skin_natural_in`
once per frame, after the workers landed and the panels drew and before the
fork, the develop and the undo commit — the one place a slider, a paste and
an AI landing all pass — and the six limits of `face::keep_skin_natural` hold
the skin and face masks. The warmth limit is a fact about the picture, ∓16
mired, and its slider number follows from the mask white-balance law: ±20
until v1.18.3, and `local_wb_from_legacy(20, 0)` = 10.67 since the slider's
reach grew (owner's ruling 2026-11-20: the guard allows the warmth it always
allowed). `face::SKIN_TEMPERATURE_MAX` is that one expression, so a portrait
an older build saved at its limit opens exactly on this one and the guard
moves nothing (`a_portrait_saved_at_the_older_limit_opens_exactly_on_this_one`);
the model is told the whole number inside it (`advisor::presets::SKIN_GUARDRAIL`,
"-10..+10", as the hue limit 26.67 is told as 26). The panel's sliders
(`slider_impl`) show a number that is not on their whole-number grid as it is
— this limit, a mask Temp carried over from an older build — and change it
only when the user moves them: the rail is egui's with `SliderClamping::Edits`
(the default steps and rounds the number it is merely shown, every frame),
the box prints the decimals the number needs, up to two, and a drag, a typed
number or a nudge lands on the grid inside the track or on the track's own
end (`a_slider_shows_the_number_it_holds_and_changes_it_only_when_moved`).
A write that reaches disk in the same step meets
them where it is written, not a frame later: an analysis landing in
Portraits clamps the recipe `on_analyzed` saves (`skin_held`), the AI
portrait look's masks and blur are put back on the landed recipe before that
write (`restore_portrait_masks`), and a paste clamps each target by its own
switch (`skin_held_for`). Entering Portraits from another mode switches off a
card already past the limits (`decide_keep_skin_on_entry`), and an undo or
redo that puts such a step back does the same (`release_skin_for_history`),
so neither changes a value nor records a step over the redo history. A
search that finds no face takes the Face, Eyes and Skin masks away. The skin
group's "Remove blemishes" is the Retouch
panel's AI heal (`start_heal`) given a limit: the Face-role mask's raster
(`portrait::face_raster`) goes in as `retouch::heal`'s `limit`, which drops
every spot whose centre that mask holds below one half
(`retouch::spots_inside`) before healing — a kept spot is healed whole, so
the heal of one at the face's edge reaches a little past it — and answers the typed
`retouch::NoSpotInsideLimit` when none is left, and the result lands in place
like any heal, one undo step.

**Platform.** `windows-sys` 0.59 with five feature gates:
`Win32_Foundation` + `Win32_System_JobObjects` for the sidecar kill-groups (a
timeout must reap the sidecar's WHOLE process tree), `Win32_Security` +
`Win32_System_Threading` for `CreateJobObjectW`'s security-attributes parameter
and the extended limit struct's `IO_COUNTERS`, and
`Win32_System_SystemInformation` for `GlobalMemoryStatusEx` — the free-memory
reading R27's `--jobs` cap divides by its measured per-photo peak. On unix,
`libc` 0.2 does the two same jobs (`killpg` for the kill-group, `sysconf`
`_SC_AVPHYS_PAGES` for free memory). Both crates were already in `Cargo.lock`
transitively, so promoting them added no download and no new supply-chain
surface. macOS adds NO crate at all: free memory is `libc`'s
`sysctlbyname("hw.memsize")` plus `host_statistics64`, and the ⌘Q guard
([`src/bin/gui/macos.rs`](../src/bin/gui/macos.rs)) reaches AppKit by linking
`libobjc` directly and installing `applicationShouldTerminate:` on winit's
existing delegate at run time — the same raw-`#[link]` shape the Windows
message box already used, chosen over an `objc2`/`cocoa` dependency because
the port needs exactly one selector. The decision that guard reports is a
portable state machine compiled and tested on every platform
([`src/bin/gui/quit.rs`](../src/bin/gui/quit.rs)); only its delivery is
Darwin-only. Build-time: `winresource` 0.1 embeds the Windows app icon
([`build.rs`](../build.rs)), best-effort — no resource compiler still builds.

**Dev-only.** `tiff` 0.11 — the same version `image` already locks — and, on
Windows, `windows-sys` 0.59 a second time with `Win32_System_ProcessStatus`
(`GetProcessMemoryInfo`): the `#[ignore]`d `jobs::probe_per_photo_peak_commit`
harness that re-derives `PER_PHOTO_PEAK_COMMIT_MB`; resolver 3 keeps
dev-dependency features out of the shipped binaries. `image`'s
own TIFF *encoder* cannot round-trip an `IccProfile` tag (probed: the written
tag reads back `None`), so the ICC regression tests write their fixture through
the `tiff` crate directly, the way Lightroom-style writers produce real profiled
TIFFs.

**The Python sidecar stack** is deliberately NOT in `Cargo.toml`: six scripts
under `python/`, shelled out to with `-E`, each doing one job and each failing
loudly rather than degrading silently (`lib.rs::sidecar_wrote`). They need
Python 3 + PyTorch (CUDA where the box has it), plus `transformers` on the sky
and object paths and `rembg` on the subject path. Which device each one runs on
is one shared answer rather than five:
[`python/_device.py`](../python/_device.py) resolves `cuda` -> `mps` -> `cpu`,
so an Apple-silicon Mac reaches the GPU through Metal without any script
deciding for itself. The CUDA spelling is a PARAMETER of that helper precisely
so the CUDA argv it produces is unchanged from before it existed. The rest of
what being a sidecar means — logging, refusing, the pinned checkout, the
verified fetch, the atomic publish — is likewise one answer rather than three,
in [`python/_sidecar.py`](../python/_sidecar.py). The
dependency sets that differ per platform are split into
`python/requirements-{common,cuda,macos}.txt` — the CUDA file is the only one
carrying an extra index URL, and the macOS file installs plain PyPI wheels
because Metal support ships in the default build. The five models they load,
their licences and their pinned byte counts are the 「ML sidecar family」 table
at the top of this document — not repeated here, so there is one place to
correct. Weights are never in this repository: they are fetched on first use
and pinned in the two tiers that table describes — sha256 plus an exact byte
count where the sidecar fetches every file itself, an HF revision only on the
two older segmenter paths, which say so in their own comments.

**The AI services** are two HTTP contracts and one subprocess: an
OpenAI-compatible **Responses** API for the vision advisor and the visual judge
(strict `json_schema`, `store: false`), the **Images** API (`/v1/images/edits`,
`gpt-image-*`) for the experimental generative edits — or, for a provider whose
edit call is shaped differently (Venice's `/image/multi-edit`), a JSON template
the user writes in Settings (`image_endpoint.rs`: path on the same base URL,
body with placeholders (`{aspect_ratio}` for a call that takes a shape), reply
as the image or a JSON pointer, and optionally `models`, the path that lists
the models the call takes) — and the **`claude` CLI**
for the analyst/verifier role — reusing Claude Code OAuth, so that role needs no
API key at all (§3, §4.3).

**The web front-end** is one file: `src/web/index.html`, `include_str!`'d into
the binary and served by `tiny_http`. Vanilla JS, one inline `<script>`, zero
build step, zero CDN — which is also what makes §4.9's origin rules the whole
of the client's trust story.

**The XMP layer is hand-rolled** — [`src/xmp.rs`](../src/xmp.rs) reads and
writes the document itself, and this project takes no XML crate as a
dependency. That is a choice, not an omission: a Lightroom sidecar must be
*merged into*, preserving byte-for-byte everything this engine does not model
(`xmp::insert_crs_description`, the namespace SCOPE STACK of v0.23.3, the
pass-through key set), and a serialise-from-a-DOM round trip cannot promise
that.

The sidecar module's source is `src/xmp.rs` and the files under `src/xmp/`.
Through v1.6.5 the root was one file of 19,726 lines holding everything that
was not already a named sub-module; it is now the module doc, the imports, the
`mod` declarations and a re-export of every moved item in the visibility it had
(no `xmp::` path changed), and the code sits where its job sits: `xml.rs`
(ACR's number spelling, character admission, escaping), `frame.rs` (the mask
frame: Lightroom's stored frame scale, the frame aspect and scope, the declared
orientation, the fallbacks), `geometry.rs` (mask geometry between Lightroom
and the engine: the radial ellipse, the crop rectangle both ways),
`mask_xml.rs` (masks as crs XML: geometry, AI and brush masks, the combine
spelling, the intent attribute, the range masks), `losses.rs` (what a sidecar
cannot carry, both ways, and the pass-through and look-rendered key sets),
`write.rs` (the recipe rendered as a crs description and the `recipe_to_xmp`
entry points), `scan.rs` (the XML scanner: tags, attributes, landmarks,
matching closes, the crs scope), `merge.rs` (merging a recipe into an existing
sidecar), `read.rs` (`xmp_to_recipe` and its clamped, diagnosed and per-photo
forms, the era markers), `crs_source.rs` (the typed crs source, unescaping,
the curve and point-colour parsers), `read_masks.rs` (the retouch areas, the
mask summaries, the import reasons), `brush_table.rs` (the ACR blob index and
the Brotli-compressed brush table), `read_corrections.rs` (brush groups, AI
masks, dabs and strokes, base and parametric geometry, the one-correction
parsers) and `tests.rs` (the module's own tests). The sub-modules that were
already files — `payload.rs` and the two test files beside it — are as they
were. The split moved code and did not edit it: beyond visibility and include
paths, every non-blank line of the old file lands once in the new ones. The
tests sit in parts under `tests/`, spliced into `tests.rs` by `include!`, so
every test keeps its name and its path.

## 6. Open questions

| # | Question | Status |
|---|----------|--------|
| 1 | **Image library path** (originals + finished edits) | resolved: passed per invocation (`batch <dir>`, `serve --dir`, `style-index <dir>`, the GUI folder picker) — no configured library root; develop state is keyed by each photo's absolute path in the per-user store. One exception since R23-2: the STYLE library's source folder is remembered in the GUI prefs (`style_src_dir`) so a rebuild need not re-find it — a convenience, not a library root; the index records the folder it was built from as well |
| 2 | Camera / RAW format | ~~resolved: Sony `.ARW`~~ **← R27 (2026-08-19) widened**: 24 RAW extensions (`decode::RAW_EXTS`) + 8 baked (`pipeline::BAKED_EXTS`), one predicate app-wide; 9 cameras (one per format) verified end to end on CC0 samples, and the zoo is a release gate (`AUTOSHADE_RAW_ZOO`, 9/9 at v0.33.0); Adobe DNG Converter is the documented on-ramp for the rest. Refusals are named per cause (unknown make / unknown model / no decoder); monochrome and 4-colour sensors are refused before the develop; X-Trans develops approximately and says so |
| 3 | Output target | resolved: XMP sidecar **+** rendered, XMP-first |
| 4 | AI roles | resolved: GPT=image, Claude=non-image+verify, unified framework |
| 5 | Exact meaning of Claude's "收货验证" (data-level vs pixel-level) | resolved: **data-level**. The verifier is never sent pixels — it judges the recipe against EXIF/histogram/clipping stats and the advisor's rationale (§3, §4.3, [`src/advisor/claude.rs`](../src/advisor/claude.rs)) |
| 6 | How to feed the preview to the GPT vision API; `crs:` key set for ARW | resolved in shipped code: the preview goes as a base64 `input_image` data URL on the Responses API with a strict `json_schema` ([`src/advisor/openai.rs`](../src/advisor/openai.rs)); the ARW `crs:` key set is the one the writer emits and round-trips ([`src/xmp.rs`](../src/xmp.rs)) |
