//! Deterministic-rationale NOTES (L12#2B): the same fact carried twice —
//! once as the persisted English string (recipe.json, the XMP comment, the
//! `X-Heal-Rationale` header, the CLI printout and the verifier prompt are
//! all English by contract and must stay BYTE-STABLE), and once as typed
//! `(key, args)` pairs riding ALONGSIDE on in-process results only, so the
//! GUI can render them in the session language at draw time.
//!
//! NOT a field on `EditRecipe`: recipe.json is `deny_unknown_fields`
//! (a new field breaks downgrade compatibility) and the whole struct is
//! serialized into the verifier's LLM prompt (tokens + a wider untrusted
//! surface). The notes travel on `FitReport` / `HealReport` / the
//! `produce_recipe` return value instead — never to disk, never to a model.
//!
//! CONTRACT with consumers: the notes render, in order, the rationale
//! string's SUFFIX (`render_en(&notes)` == the tail of the rationale; the
//! prefix, possibly empty, is the AI model's own prose). A consumer strips
//! that suffix to recover the prose and renders the notes localized; when
//! the strip does not match (a byte cap truncated the string, an old build
//! produced it), the whole raw English string is shown instead — silent
//! English is the sanctioned fallback (user decision, 2026-08-11), never a
//! wrong or partial translation.

/// One deterministic rationale fragment: a catalogue key (its English
/// template, byte-for-byte what the persisted string carries) plus the
/// pre-formatted argument values.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
}

/// Bound on notes riding one result: the RENDERED string is capped
/// elsewhere (MAX_RATIONALE), but the vec itself must not grow without
/// limit if a producer loops. Past the bound, [`push_note`] plants ONE
/// [`TRUNCATED_SENTINEL`] note whose rendering no rationale string carries,
/// so the consumer's suffix strip MISSES and the whole raw English shows —
/// never a partial translation. (Without the pill, 64 retained copies of a
/// REPEATED note could still match the string's tail and localize a
/// truncated subset while the overflow rode as fake "prose" — Codex AL F7.)
///
/// R36: 512, not 64. The bound was set when a fit carried a handful of
/// notes; a zoned fit on the reference pair renders about 115 sentences (a
/// 4x4 + 2x2 tile sweep prints eligibility, boundary, refinement and carrier
/// per tile), so every such fit tripped the pill and the GUI showed its whole
/// rationale in English while the zh panel was on. The string ceiling moves
/// with it (`EditRecipe::MAX_RATIONALE`, 64 KiB → 512 KiB; the two are one
/// contract, re-derived from the source by
/// `the_rationale_ceiling_holds_every_typed_note_a_run_can_produce`), so 512
/// is still a bound a runaway producer hits and one no honest fit reaches.
pub const MAX_NOTES: usize = 512;

/// Renders to text no rationale string contains (a NUL never enters the
/// templates), so a truncated vec can never strip-match its string.
pub const TRUNCATED_SENTINEL: &str = "\u{0}notes-truncated";

impl Note {
    pub fn new(key: &'static str, args: Vec<(&'static str, String)>) -> Self {
        Self { key, args }
    }

    pub fn plain(key: &'static str) -> Self {
        Self { key, args: Vec::new() }
    }
}

/// Argument VALUES that are words rather than measurements.
///
/// `trf` copies an argument's value verbatim into the template, which is right
/// for a number, a path or the model's own prose — and wrong for the handful of
/// args whose value is an ENUMERATED English phrase this engine chose. Those
/// were the one untranslated fragment inside an otherwise translated sentence:
/// the zh Fit panel read 「高强度拟合显示 luma ranges 中…」.
///
/// A REGISTRY, not a special case: `ALL` is what the GUI's `trf` consults
/// before substituting any argument, and what the i18n audit extracts, so a new
/// enumerated value is translated by adding it here and giving it a zh row —
/// and forgotten by neither.
pub mod values {
    /// [`keys::FIT_NOTE_VETO_DISCLOSED`]'s `kind`, when the withheld evidence
    /// is tonal (the zoned solve's vetoes).
    pub const LUMA_RANGES: &str = "luma ranges";
    /// …and when it is chromatic.
    pub const HUE_BANDS: &str = "hue bands";
    /// …and the global solve's reading under the one validity law (v1.18.0):
    /// the evidence cells (brightness range × hue band) no evidence spoke for.
    pub const EVIDENCE_CELLS: &str = "evidence cells";
    /// [`keys::FIT_NOTE_SEED_SCALED`]'s `class`: the four control classes the
    /// validity law reads (`fit::validity`).
    pub const CLASS_TONE: &str = "tone controls";
    pub const CLASS_WHITE_BALANCE: &str = "white balance";
    pub const CLASS_CHROMA_DIALS: &str = "chroma dials";
    pub const CLASS_CHANNEL_CURVES: &str = "channel curves";

    // Native-carrier and residual-band outcomes are values, not prose.
    pub const BITMAP_CARRIER: &str = "bitmap";
    pub const FOUR_GRADIENTS: &str = "four gradients";
    pub const UNMEASURED: &str = "unmeasured";
    pub const UNMEASURED_HARD_MASK: &str = "unmeasured (hard mask)";
    pub const NATIVE_TRIAL_GATED: &str = "native trial gated";
    pub const BAND_ESTIMATOR: &str = "band estimator";
    pub const BOUNDARY_BUDGET: &str = "boundary budget";
    pub const DELTA_E_MARGIN: &str = "deltaE margin";
    pub const ZONE_DO_NO_HARM: &str = "zone do-no-harm";
    pub const FRAME_DO_NO_HARM: &str = "frame do-no-harm";
    pub const BOUNDARY_REGRESSION: &str = "boundary regression";
    pub const RAMP_STEEPER: &str = "ramp steeper than target";

    /// Every enumerated value, for the renderer and for the audit.
    pub const ALL: &[&str] = &[
        LUMA_RANGES, HUE_BANDS, EVIDENCE_CELLS, CLASS_TONE, CLASS_WHITE_BALANCE,
        CLASS_CHROMA_DIALS, CLASS_CHANNEL_CURVES, BITMAP_CARRIER, FOUR_GRADIENTS, UNMEASURED,
        UNMEASURED_HARD_MASK, NATIVE_TRIAL_GATED, BAND_ESTIMATOR, BOUNDARY_BUDGET,
        DELTA_E_MARGIN, ZONE_DO_NO_HARM, FRAME_DO_NO_HARM, BOUNDARY_REGRESSION,
        RAMP_STEEPER,
    ];
}

/// Every note template, byte-for-byte the English the persisted rationale
/// carries (leading separators/spaces included — notes concatenate with NO
/// joiner). In ONE module so the i18n audit extracts the full key set
/// mechanically; a new note key without a zh pair fails the gate.
pub mod keys {
    // --- reverse fit (fit.rs) -------------------------------------------
    pub const FIT_SUMMARY_WITH_CURVE: &str =
        "Reverse-fit from a target rendition (statistical match; the target is not \
         pixel-aligned, so local masks and per-band hue rotation are not recovered): luma-CDF \
         → tone sliders + residual tone curve, chroma → saturation, per-band colour mixer, \
         per-channel cast curves. Residual look error {err_before} → {err_after}.";
    pub const FIT_SUMMARY_NO_CURVE: &str =
        "Reverse-fit from a target rendition (statistical match; the target is not \
         pixel-aligned, so local masks and per-band hue rotation are not recovered): luma-CDF \
         → tone sliders (no residual curve), chroma → saturation, per-band colour mixer, \
         per-channel cast curves. Residual look error {err_before} → {err_after}.";
    pub const FIT_SUMMARY_ATMOSPHERE: &str =
        "Reverse-fit Atmosphere mode (structural divergence D={d}): the target's \
         structure cannot be reconstructed by develop controls, so only its atmosphere \
         and overall tone/colour were matched with bounded robust controls. Residual look \
         error {err_before} → {err_after}.";
    /// The two structural readings and the pairing scale they chose. TWO full
    /// keys rather than one with a `{scale}` argument: a fragment inside an
    /// arg would stay English in the zh rendering.
    pub const FIT_NOTE_PAIRING_PIXEL: &str =
        " Structural reading: D {fine} at pixel scale, {coarse} at layout scale — the \
         pixel-scale reading holds, so this solve paired source pixel with target pixel.";
    pub const FIT_NOTE_PAIRING_CELL: &str =
        " Structural reading: D {fine} at pixel scale, {coarse} at layout scale — the \
         pixel-scale reading does not hold, so only cell statistics were paired and never \
         individual pixels.";
    pub const FIT_NOTE_MODE_MARGIN: &str =
        " The pixel-scale reading is {margin} from the {line} mode threshold: this pair \
         chose between the full solve and Atmosphere mode by that margin.";
    /// R33 §E: the white balance the population asked for was rendered and
    /// the paired cells refused it. NOT a capability veto (that is
    /// `FIT_NOTE_WB_WITHHELD_FOREIGN_HUE` / `_ROTATION`) and NOT "no cast was
    /// found" — a cast WAS found, and the target said it was the wrong one.
    /// RETIRED PRODUCER (v1.18.0, the joint objective judges the white
    /// balance with every other control; the cell verdict and the share
    /// search went with the stage retreats): no solve files this note; the
    /// key stays so a rescore of an older recipe drops it.
    pub const FIT_NOTE_WB_CELLS_REFUSED: &str =
        " A white balance was solved from the population and then rendered and checked \
         against the target's own 12x8 cell means: only {converged} of the frame moved \
         closer, {diverged} moved away, and {aligned} moved in the direction its own \
         target asks for, so it was returned to as-shot rather than shipped on \
         population evidence alone.";
    /// …and the other half of the same sentence: it WAS vouched.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_WB_CELLS_REFUSED`].
    pub const FIT_NOTE_WB_CELLS_VOUCHED: &str =
        " The fitted white balance was checked against the target's own 12x8 cell means \
         before it shipped: {converged} of the frame moved closer to its target, \
         {diverged} moved away, and {aligned} moved in the direction its own target \
         asks for.";
    /// R36 for the white balance (2026-10-21): the third outcome between the
    /// two above. The cells agreed on the DIRECTION of the solved white
    /// balance and refused its SIZE (the seaside street: 0.847 converged /
    /// 0.117 diverged / 0.954 aligned along chromaticity), so the largest
    /// share of the move the same cells vouch is what ships, and the sentence
    /// prints both verdicts: the full move's and the shipped share's.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_WB_CELLS_REFUSED`].
    pub const FIT_NOTE_WB_CELLS_VOUCHED_AT_SHARE: &str =
        " The fitted white balance shipped at {share} of the solved move: the full move was \
         refused by the target's own 12x8 cell means ({full}), and at this share \
         {converged} of the frame moved closer to its target, {diverged} moved away, and \
         {aligned} moved in the direction its own target asks for.";
    pub const FIT_NOTE_FAR: &str =
        " NOTE: the fitted recipe still renders far from the target \
         (residual {err_after}) — this look exceeds what global \
         sliders can express; consider the AI variant itself or a zoned \
         edit.";
    pub const FIT_NOTE_SAT_PEGGED: &str = " Saturation demand exceeded the model cap (±60).";
    pub const FIT_NOTE_ATMOSPHERE_SAT_PEGGED: &str =
        " Atmosphere-mode saturation demand exceeded its conservative cap (±{cap}).";
    pub const FIT_NOTE_ATMOSPHERE_CONFIDENCE: &str =
        " Atmosphere-mode confidence is capped at {cap} because develop controls cannot \
         recreate the divergent structure.";
    pub const FIT_NOTE_ATMOSPHERE_POPULATION_EVIDENCE: &str =
        " Atmosphere controls were read on population evidence; structural withholding \
         of luma ranges [{luma_ranges}] and hue bands [{hue_bands}] applies to the \
         residual, zone and detail fits, not to the bounded atmosphere controls.";
    /// RETIRED PRODUCER (v1.18.0, the one validity law — rel1180
    /// design-control-validity-1180 §2: the white-balance stage's re-hued
    /// share census went with its gates; the strength budget's own scaling
    /// is [`FIT_NOTE_WB_BUDGETED`]): no solve files this note; the key stays
    /// so a rescore of an older recipe drops it.
    pub const FIT_NOTE_WB_CLAMPED: &str =
        " White balance was clamped into the strength budget (gain ratio {from} to {to}, rotated share {rotated_share} over {coverage} of the frame); the requested cast exceeded the honest range.";
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_WB_CLAMPED`]: the foreign-hue
    /// gate is an instance of the validity law, which refuses the white
    /// balance between its own frames and scales the seed instead.
    pub const FIT_NOTE_WB_WITHHELD_FOREIGN_HUE: &str =
        " White balance withheld: it would paint hues the target does not contain.";
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_WB_CLAMPED`].
    pub const FIT_NOTE_WB_WITHHELD_ROTATION: &str =
        " White balance withheld: rotated share {rotated_share} over {coverage} of the frame exceeded the strength budget.";
    pub const FIT_NOTE_WB_SEARCH_BOUND: &str =
        " White balance search reached the {k} K domain bound; the requested colour temperature may lie beyond the fitted range.";
    /// v1.18.0: the strength budget's own reach on the white balance — the
    /// free demand scaled into the gains budget along the gain-space path
    /// (`budgeted_wb`). The budget is the user's dial, not evidence; what the
    /// evidence allows is the validity law's (`fit::validity`).
    pub const FIT_NOTE_WB_BUDGETED: &str =
        " White balance was scaled into the strength budget (gain ratio {from} to {to}); the requested cast exceeded the honest range.";
    /// v1.18.0: the joint solve's start. A class of controls the stages
    /// proposed that moved an evidence cell against that cell's own ask (the
    /// one validity law, `fit::validity`) entered the descent scaled toward
    /// the base, at the largest fraction of the estimate the law admits
    /// (`Joint::repair`). `class` is one of the four `values::CLASS_*`.
    pub const FIT_NOTE_SEED_SCALED: &str =
        " The {class} the stages proposed moved a value range against its own evidence, so they were re-estimated from the cells' own asks and entered the joint solve at {lambda} of that estimate.";
    /// RETIRED PRODUCER (v1.18.0, the one validity law): the cast stage judges
    /// nothing; the law reads the curves between their own frames in G. The
    /// key stays so a rescore of an older recipe drops it.
    pub const FIT_NOTE_CAST_ADMITTED_BY_STRENGTH: &str =
        " Colour-cast curves were admitted by the strength budget (measured ratio {ratio}, budget {budget}).";
    /// v1.2.3: ORDINARY admission, silent until now. The stage disclosed
    /// every way it could produce nothing and the one way the strength
    /// budget bought a marginal cast, but the commonest outcome — the curves
    /// shipped on their own merits — reached the user as an unexplained
    /// presence.
    ///
    /// The four gates' readings ride THREE notes, not one, because two of
    /// them can ABSTAIN. `ratio`, `bound` and `rehued` are always measured,
    /// so they sit here; `foreign` and `fan` each get a measured clause and a
    /// not-measurable clause below, so an abstention reaches the user as a
    /// SENTENCE and never as a digit. It has to be a separate key rather than
    /// a word substituted into `{foreign}`: interpolated args are copied
    /// verbatim into whichever language the note renders in, so an English
    /// word in an arg would be the one untranslatable part of a translated
    /// sentence.
    ///
    /// `ratio` is stated against its bound rather than as "cut the look error
    /// to": the ratio arm rejects only when the evidence is unidentifiable,
    /// so an ADMITTED cast's ratio may legitimately exceed 1.0 (the curves
    /// made the aggregate look error worse and were still the honest answer),
    /// and "cut the error to 1.202" states the opposite of its own
    /// measurement. `bound` is the value the path actually used —
    /// `budget.cast_ratio`, which the strength budget widened from 2.0 at the
    /// shipped default up to 3.0 — not a fixed constant.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_ADMITTED_BY_STRENGTH`]
    /// — with its four readings below.
    pub const FIT_NOTE_CAST_ADMITTED: &str =
        " Colour-cast curves were admitted: the look error with the curves is \
         {ratio} of the error without them (the strength budget's bound is \
         {bound}), and they re-hued {rehued} of the frame past the rotation \
         budget.";
    /// The foreign-hue reading of an admitted cast, when the target carries
    /// enough colour for the question to have an answer.
    pub const FIT_NOTE_CAST_ADMITTED_FOREIGN: &str =
        " They created {foreign} of the frame in hues the target does not \
         contain.";
    /// …and when it does not. The share is not zero; it is undefined, and
    /// `0.000` here would report a measurement never taken.
    pub const FIT_NOTE_CAST_ADMITTED_FOREIGN_NA: &str =
        " The foreign-hue share was not measurable: the target carries too \
         little colour to say which hues are foreign to it.";
    /// The hue-fan reading of an admitted cast. SIGNED, because the curves
    /// can also NARROW a class's spread across luminance and "opened a −3
    /// degree hue fan" is not a thing that happens.
    pub const FIT_NOTE_CAST_ADMITTED_FAN: &str =
        " They changed the widest hue class's hue spread across luminance by \
         {fan} degrees, against a limit of {limit} (a negative value means \
         they narrowed it).";
    /// …and when no hue class is region-sized across two luma slices, so the
    /// fan has no value to report at all.
    pub const FIT_NOTE_CAST_ADMITTED_FAN_NA: &str =
        " The hue fan was not measurable: no hue class holds enough of the \
         frame across two luma slices for a fan to have a value.";
    /// v1.2.3: the fan gate's refusal. Named apart from
    /// [`FIT_NOTE_REHUE_BLOCKED`] because the damage is a different shape —
    /// no pixel travels far, the region's MEAN hue barely moves, and what
    /// breaks is the hue's coherence ACROSS luminance.
    ///
    /// Since the projection landed, this sentence is reached ONLY after the
    /// stage has tried shrinking the three curves toward the shape they share
    /// and been refused there too, so it says so: a refusal that does not
    /// mention the cheaper answer invites the reader to ask for it.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_ADMITTED_BY_STRENGTH`]:
    /// a fan is a cell left worse than the law found it.
    pub const FIT_NOTE_CAST_HUE_FANNED: &str =
        " Colour-cast curves were withheld: they would have fanned one hue \
         class apart across luminance — that class holds {share} of the \
         frame's measurable colour, and the three channel curves would have \
         spread its dark and bright slices {fan} degrees apart (limit \
         {limit}). Every milder version of them the descent could reach \
         either still fanned or bought less than the fit's own quantisation \
         budget, so none shipped. A single-hued region sorted into a hue fan \
         by brightness is not something any develop control can put back.";
    /// v1.2.3: the stage's THIRD outcome — the fan gate convicted the fitted
    /// curves and a PROJECTED, milder cast shipped instead of nothing.
    ///
    /// Written in place of [`FIT_NOTE_CAST_ADMITTED`], never beside it: the
    /// curves that shipped are not the curves the gates first judged, and
    /// "admitted" would describe a cast the fit never handed back. `ratio`
    /// and `bound` are the PROJECTED candidate's, stated the same neutral way
    /// the admission states them, because the same thing is true of them —
    /// the ratio arm rejects only when the evidence is unidentifiable, so an
    /// admitted ratio may legitimately exceed 1.0.
    ///
    /// `rehued` is here, and [`FIT_NOTE_CAST_ADMITTED_FOREIGN`] travels beside
    /// this note, because a projected cast must disclose AT LEAST what an
    /// admitted one does: these are curves the fit INVENTED to answer a
    /// conviction rather than curves it measured off the pair, so the two
    /// pixel-aligned readings matter more here, not less.
    /// RETIRED PRODUCER (v1.18.0, the joint objective reads the fan gate on
    /// every candidate and keeps none that fans; the projection search went
    /// with the stage retreats): no solve files this note; the key stays so
    /// a rescore of an older recipe drops it.
    pub const FIT_NOTE_CAST_PROJECTED: &str =
        " Colour-cast curves were shrunk toward the shape all three channels \
         share: as fitted they would have opened a {fan_before} degree hue \
         fan in a class holding {share} of the frame's measurable colour \
         (limit {limit}), so they were taken back to t = {t} of the fitted \
         cast (1 = as fitted, 0.5 = one curve shared by all three channels, \
         0 = none). The look error with the shrunk curves is {ratio} of the \
         error without them (the strength budget's bound is {bound}), and \
         they re-hued {rehued} of the frame past the rotation budget.";
    /// The projected curves' own fan reading, when the census has one.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_PROJECTED`].
    pub const FIT_NOTE_CAST_PROJECTED_FAN: &str =
        " The projected curves change that class's hue spread across \
         luminance by {fan_after} degrees, inside the {target} degree target \
         a projection has to reach.";
    /// …and when it does not. Not zero — undefined, exactly as for an
    /// admitted cast whose census abstains.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_PROJECTED`].
    pub const FIT_NOTE_CAST_PROJECTED_FAN_NA: &str =
        " The projected curves' hue fan was not measurable: no hue class \
         holds enough of the frame across two luma slices for a fan to have \
         a value.";
    /// v1.2.4: the TERMINAL delivered-fan check. The fan gate judges one
    /// stage's candidate; this reads the same census on the finished render
    /// against the untouched photo, so a do-no-harm loop cannot walk the
    /// recipe around the limit one admissible step at a time.
    /// RETIRED PRODUCER (v1.18.0, the joint objective reads the fan gate on
    /// every candidate): no solve files this note; the key stays so a rescore
    /// of an older recipe drops it.
    pub const FIT_NOTE_DELIVERED_FAN: &str =
        " The finished recipe was read once more against the untouched photo: \
         it sorted one hue class apart across luminance — that class holds \
         {share} of the frame's measurable colour and its dark and bright \
         slices ended {fan} degrees apart, against a limit of {limit} — so \
         the colour-cast curves were taken back out, which brings that class \
         inside the limit.";
    /// …and the arm where the curves were NOT the cause: taking them out
    /// leaves the reading standing, so they go back — a fit must not pay look
    /// error for a fan it did not open — and the reading is disclosed.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_DELIVERED_FAN`].
    pub const FIT_NOTE_DELIVERED_FAN_UNCAUSED: &str =
        " The finished recipe was read once more against the untouched photo: \
         it sorted one hue class apart across luminance — that class holds \
         {share} of the frame's measurable colour and its dark and bright \
         slices ended {fan} degrees apart, against a limit of {limit}. Taking \
         the colour-cast curves back out still left {after} degrees, so they \
         were not the cause and they were kept; tone and saturation are what \
         spread that class, and no develop control puts a brightness-sorted \
         hue fan back.";
    /// The cast→WB hand-off (2026-10-23): the fan gate convicted the
    /// as-fitted curves, and a white balance moved along the direction they
    /// pull, vouched by the target's own cells, let the curves re-fitted on
    /// top of it ship whole instead of being projected.
    /// RETIRED PRODUCER (v1.18.0, the joint objective solves the white
    /// balance and the curves together): no solve files this note; the key
    /// stays so a rescore of an older recipe drops it.
    pub const FIT_NOTE_CAST_HANDED_TO_WB: &str =
        " Colour cast handed to the white balance: as fitted on top of \
         {k_before} K / tint {tint_before} the channel curves would have opened \
         a {fan_before} degree hue fan in a class holding {share} of the frame's \
         measurable colour (limit {limit}), so the white balance was searched \
         along the direction those curves pull and moved to {k_after} K / tint \
         {tint_after}, where the curves re-fitted on top of it read {fan_after} \
         degrees on the same census and ship whole. The target's own 12x8 cell \
         means vouched the moved white balance: {converged} of the frame moved \
         closer, {diverged} moved away, and {aligned} moved in the direction its \
         own target asks for.";
    /// [`FIT_NOTE_CAST_HANDED_TO_WB`] when the finished recipe carries no
    /// cast curve: the white balance it names is the one that ships, and no
    /// curves ship with it (Q-FL2: a note names what ships).
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_HANDED_TO_WB`].
    pub const FIT_NOTE_CAST_HANDED_TO_WB_NO_CURVES: &str =
        " Colour cast handed to the white balance: as fitted on top of \
         {k_before} K / tint {tint_before} the channel curves would have opened \
         a {fan_before} degree hue fan in a class holding {share} of the frame's \
         measurable colour (limit {limit}), so the white balance was searched \
         along the direction those curves pull. What ships is {k_after} K / tint \
         {tint_after} and no channel curves: the curves re-fitted on top of the \
         moved white balance did not reach the finished recipe. The target's own \
         12x8 cell means vouched the moved white balance: {converged} of the frame \
         moved closer, {diverged} moved away, and {aligned} moved in the direction \
         its own target asks for.";
    pub const FIT_NOTE_GLOBAL_CAST: &str =
        " Global colour cast measured from consistent hue rotation across the populated frame (rotation {rotation} degrees, chroma ratio {ratio}); white balance and saturation were read from population evidence.";
    pub const FIT_NOTE_VETO_DISCLOSED: &str =
        " High-strength fit disclosed unsupported movement in {kind}: {ranges}. The controls were retained, but confidence is capped by the strength budget.";
    pub const FIT_NOTE_STRENGTH: &str =
        " Reverse-fit strength {pct}% set how far weak evidence could move the sliders.";
    pub const FIT_DEGENERATE: &str = " Fit refused: the source or target frame has no tonal variation (blank or single-tone), so a statistical match would produce a constant tone map — no recipe was fitted.";
    /// Per-stage do-no-harm (2026-10-21). The terminal `FIT_NOTE_REGRESSED`
    /// below resets the whole recipe (since 2026-11-08 it is read only where
    /// the solve's own render ended farther than the base by the objective's
    /// resolution, `fit::ships`: a base that ships because no control earned
    /// its quantum is `FIT_NOTE_UNEARNED`'s case, not a discard — the cloud
    /// deck read "rendered farther" at 0.0748 → 0.0748); these two name the ONE stage that
    /// rendered the frame farther from the target and was withheld there,
    /// so the stages after it kept solving from the frame as it was.
    /// RETIRED PRODUCER (v1.18.0, the joint objective): no solve files this
    /// note; the key stays so a rescore of an older recipe drops it.
    pub const FIT_NOTE_TONE_WITHHELD_HARM: &str =
        " The tone sliders were withheld: rendered, they did not bring the frame's tones closer \
         to the target's than the untouched source's by the objective's own rounding (tonal \
         reading {before} → {after}), so the tone stage shipped nothing and the stages after it \
         solved from the untoned frame.";
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_TONE_WITHHELD_HARM`].
    pub const FIT_NOTE_CURVE_WITHHELD_HARM: &str =
        " The residual tone curve was withheld: rendered on top of the sliders it did not bring \
         the frame's tones closer to the target's by the objective's own rounding (tonal \
         reading {before} → {after}), so the sliders ship without it.";
    /// v1.18.0 R8: the controls the backward elimination set back to their
    /// zero (`fit::eliminate_unearned`), named.
    pub const FIT_NOTE_UNEARNED: &str =
        " These controls were set back to zero, because each earned less than the objective's \
         own rounding against its own absence: {controls}.";
    pub const FIT_NOTE_REGRESSED: &str =
        " The full fit rendered farther from the target than the untouched \
         source at every saturation level — returning a NEUTRAL recipe \
         (do-no-harm terminal case); this look is outside the global \
         model's reach.";
    /// RETIRED PRODUCER (v1.18.0): the saturation do-no-harm loop went with
    /// the stage retreats; a saturation the joint objective set back is named
    /// by [`FIT_NOTE_UNEARNED`]. Kept so an older recipe's note is dropped on
    /// rescore rather than carried.
    pub const FIT_NOTE_SAT_REDUCED: &str =
        " Saturation was pulled back from the chroma-matched {sat_fitted} \
         to {sat_now} after the full-strength fit rendered farther from the \
         target than the untouched source (do-no-harm check).";
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_ADMITTED_BY_STRENGTH`].
    pub const FIT_NOTE_REHUE_BLOCKED: &str =
        " Colour-cast curves were withheld: they would have re-hued a \
         region of the frame (pixel-aligned hue-damage gates).";
    /// R23-6 A-2: the colour stage's SILENT rejection arm. `ratio_fail`
    /// empties all three channel curves and used to push no note at all, so
    /// "the colour stage produced nothing" — its commonest outcome — reached
    /// the user as an unexplained absence.
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_CAST_ADMITTED_BY_STRENGTH`]:
    /// the joint objective's elimination owns "the curves bought nothing"
    /// ([`FIT_NOTE_UNEARNED`]).
    pub const FIT_NOTE_CAST_REJECTED: &str =
        " The colour stage produced NOTHING: the per-channel cast curves it \
         fitted did not improve the look by a clear enough margin to earn \
         the risk of dragging every region, so they were rejected and this \
         fit carries tone and saturation only.";
    /// R23-6 C: the second reading, independent of the look error above.
    pub const FIT_NOTE_JOINT: &str =
        " Joint distribution check (luminance × chroma value ranges, {n} of \
         them carried evidence on both sides): area-weighted mismatch \
         {weighted}, worst range {worst} in {label}. These are VALUE ranges, \
         not areas of the picture — their pixels are spread over the whole \
         frame.";
    /// The fail-open case, said out loud. When the joint family finds no
    /// value range with evidence on both sides it has NO opinion — and the
    /// confidence still carries the shared-evidence identifiability cap, so
    /// the missing joint opinion cannot turn into an unsupported high claim.
    /// Silence here would make two different claims look identical.
    pub const FIT_NOTE_JOINT_NONE: &str =
        " (the joint distribution check found no value range with enough \
         evidence on both sides, so it has no opinion on this pair; confidence \
         remains capped by the pair's shared-evidence identifiability)";
    pub const FIT_NOTE_JOINT_MISS: &str =
        " The fit tried the supported controls but did not reach the target: \
         the two images still differ inside matching value ranges, which the \
         single residual number above cannot show; treat this fit as a starting \
         point, not a match.";
    pub const FIT_NOTE_JOINT_REFUSED: &str =
        " The fit withheld supported movement because the evidence was one-sided, \
         so this result is deliberately farther from the target; this is a \
         refusal, not a miss.";
    pub const FIT_NOTE_JOINT_REGRESSED: &str =
        " (the refusal came from the joint distribution check, not the \
         residual: the fitted recipe pushed the value ranges further apart \
         than leaving the photo alone)";
    pub const FIT_NOTE_EVIDENCE_CONTRADICTED: &str =
        " Fit refused because the evidence contradicted the proposed correction: \
         the measurable value ranges moved farther apart, so the recipe was reset \
         to the untouched calibration.";
    pub const FIT_NOTE_EVIDENCE_UNMEASURABLE: &str =
        " Fit withheld because nothing measurable was available here: no shared \
         value range had enough evidence on both sides, so no correction was fitted.";
    /// R23-6 A-5: which controls THIS pair seems to need that the solver
    /// never assigns.
    pub const FIT_NOTE_UNREPRESENTED: &str =
        " This target's look appears to use more {controls} than the reverse-fit \
         could ship (its solution space is exposure/contrast/\
         highlights/shadows/whites/blacks, white balance, a tone curve, one global \
         saturation, clarity/texture, the colour-grade wheels, an evidence-gated \
         per-band colour mixer whose hue is read from paired pixels only, and the \
         three channel curves, each shipping only what its evidence admits) — that \
         part of the look cannot arrive through this route.";
    pub const FIT_NOTE_ATMOSPHERE_UNREPRESENTED: &str =
        " This target's remaining look appears to need {controls}; Atmosphere mode only \
         solves bounded exposure, white balance, a robust five-point tone curve, \
         saturation, an evidence-gated per-band colour mixer that never rotates hue, \
         and evidence-gated clarity/texture, so that part cannot arrive through this route.";
    /// R23-6 D: the deep reverse-fit adopted a guided retry. The persisted
    /// record has to say the shipped recipe is not the plain solve — the
    /// status line is transient, the rationale is what reopening the photo
    /// shows.
    pub const FIT_NOTE_DEEP_ADOPTED: &str =
        " Deep reverse-fit: the visual reviewer scored the plain solve \
         {score1}/100, so one guided retry was bought ({action}); it \
         re-scored {score2}/100 and was kept (a lower score would have been \
         discarded).";
    /// R23-6 B-7: the reference may not be the same frame.
    ///
    /// R23 round review LOW-3: the VERDICT was right and the attribution was
    /// wrong. At a 2% aspect tolerance the commonest trigger by far is a crop
    /// of exactly the frame the user meant — a 3:2 photo exported at 16:9 is
    /// 18% out — and telling that user "two different pictures" sends them
    /// hunting a file mix-up they did not make. Name the crop first. The
    /// conclusion does not change: a crop moves which pixels the statistics are
    /// taken over, so the two distributions are incomparable either way.
    pub const FIT_NOTE_NOT_SAME_FRAME: &str =
        " WARNING: the reference's proportions do not match this photo's — it \
         was CROPPED, or it is not the same frame. Either way the two \
         distributions are not comparable, because a crop changes which pixels \
         the statistics are taken over. The fit matched them anyway, as it was \
         asked to — treat the result as unreliable.";

    /// The paired-path summaries: same solve family, but the sentence must
    /// not claim "the target is not pixel-aligned" on the pairs whose
    /// alignment the solve just used.
    pub const FIT_SUMMARY_WITH_CURVE_PAIRED: &str =
        "Reverse-fit from a target rendition (paired robust match on corresponding \
         pixels; local masks are still not solved; per-band hue rotation is solved from the paired pixels): robust paired \
         luma regression → tone sliders + residual tone curve, chroma → saturation, \
         per-band colour mixer, per-channel cast curves. Residual look error {err_before} → {err_after}.";
    pub const FIT_SUMMARY_NO_CURVE_PAIRED: &str =
        "Reverse-fit from a target rendition (paired robust match on corresponding \
         pixels; local masks are still not solved; per-band hue rotation is solved from the paired pixels): robust paired \
         luma regression → tone sliders (no residual curve), chroma → saturation, \
         per-band colour mixer, per-channel cast curves. Residual look error {err_before} → {err_after}.";
    pub const FIT_NOTE_ROBUST_REJECTED: &str =
        " Paired robust fit: {pct}% of the comparable pixels disagreed with any \
         single global develop of this source (concentrated in [{ranges}]) and \
         were down-weighted before the controls were solved.";
    pub const ZONE_ROBUST_REJECTED: &str =
        " Zoned {label} robust fit down-weighted {pct}% of the overlapping pixels \
         as content the two zones do not share (concentrated in [{ranges}]).";

    /// The paired-doctrine refinement's disclosure half: when vouched
    /// convergence carries movement through a one-sided hue band, the
    /// withheld-note's "vetoed movement" claim must not stand alone.
    pub const FIT_NOTE_VOUCHED_CONVERGENCE: &str =
        " Paired convergence carried movement through one-sided hue bands \
         [{bands}]: each moved pixel was individually vouched (robust \
         weight, hue-coherent with the global edit) and moved toward its own \
         paired target pixel; unvouched pixels kept the veto.";

    /// R34 §D3. The cast curves moved pixels through a one-sided hue band that
    /// no per-pixel voucher could carry — the texture there was re-synthesised,
    /// so pixel `i` has no counterpart to converge toward — and the REGION's own
    /// 12x8 cells carried them instead. A different claim from
    /// [`FIT_NOTE_VOUCHED_CONVERGENCE`], which is about pixels that WERE paired,
    /// and the two never describe one band: a pixel the per-pixel arm vouches
    /// never reaches the cell arm.
    pub const FIT_NOTE_CAST_CELLS_VOUCHED: &str =
        " The region's own cells carried movement through one-sided hue bands \
         [{bands}]: those pixels are re-synthesised and have no paired counterpart, so \
         admission was asked of the target's 12x8 cell means instead — {converged} of \
         the frame moved closer, {diverged} moved away, and {aligned} moved in the \
         direction its own target asks for. Pixels in cells that did not converge kept \
         the veto.";

    pub const FIT_NOTE_EVIDENCE_WITHHELD: &str =
        " Evidence gating withheld luma ranges [{luma_ranges}] and hue bands [{hue_bands}]. One-sided [{one_sided}] is UNMEASURABLE, not equal, so it vetoed movement. Sparse on both sides [{sparse}] was excluded from estimation but did not veto a move. Structurally divergent [{divergent}] also vetoed movement.";
    pub const FIT_NOTE_DETAIL: &str =
        " Detail evidence fitted clarity {clarity} and texture {texture} within the +/-20 budget; their high-frequency reading used only identifiable pixels.";
    pub const FIT_NOTE_DETAIL_WITHHELD: &str =
        " Detail controls were withheld: two-sided structural and luma-range evidence did not support a safe global detail move, so clarity and texture were not moved.";

    /// Stage 4a: the per-band colour mixer. Both halves matter — what moved,
    /// and which bands were left alone because neither frame's population
    /// could speak for them. Since v1.18.0 (J134) a paired frame's saturation
    /// and luminance read the pairs as its hue does; the sentence says which
    /// evidence each kind of frame is read on.
    pub const FIT_NOTE_HSL_BANDS: &str =
        " Per-band colour mixer (saturation, luminance and hue from the paired pixels' own changes where the frame pairs; saturation and luminance from each band's own population, and no hue, where it does not): [{moved}]. Bands left neutral for want of two-sided population evidence: [{refused}].";
    /// R33 §E: bands the pair's FROZEN evidence called one-sided that the
    /// render in front of the stage carries on both sides, whose members the
    /// target's own cells then vouched. The band stops being unmeasurable
    /// because the light was corrected, not because anything was assumed.
    pub const FIT_NOTE_HSL_BANDS_VOUCHED: &str =
        " Hue bands [{bands}] were one-sided on the pair as it arrived and are two-sided on \
         the render this stage solved from; the target's own cell means vouched that the \
         earlier stages moved those pixels toward it, so the bands were admitted rather \
         than left neutral.";
    /// The colour-grade stage (`fit::grade`): the white balance takes the
    /// colour change every tonal region shares, the wheels the rest.
    pub const FIT_NOTE_COLOR_GRADE: &str =
        " The colour grade carries the part of the paired colour change that differs by brightness, which no white balance can: \
         shadows {shadows}, midtones {midtones}, highlights {highlights}.";
    /// The colour grade was held at the strength budget's wheel ceiling.
    pub const FIT_NOTE_COLOR_GRADE_HELD: &str =
        " The grade was held at this strength's ceiling, Saturation {ceiling} per wheel; the paired pixels asked for up to {asked}. A higher reverse-fit strength lets it move further.";
    /// RETIRED PRODUCER (v1.18.0): the mixer's frame-ruler withdrawal went
    /// with the stage retreats; bands the joint objective set back are named
    /// by [`FIT_NOTE_UNEARNED`]. Kept for older recipes' rescore, which
    /// drops the note.
    pub const FIT_NOTE_HSL_WITHDRAWN_ERROR: &str =
        " The per-band colour move was given back: applying it did not leave the frame closer to the target, so every band returned to neutral.";
    /// RETIRED PRODUCER (v1.18.0), as [`FIT_NOTE_HSL_WITHDRAWN_ERROR`]: the
    /// blind arm is the population gate's veto, disclosed by
    /// [`FIT_NOTE_HSL_BANDS`]'s refused list.
    pub const FIT_NOTE_HSL_WITHDRAWN_BLIND: &str =
        " The per-band colour move was given back: it would have carried pixels through hue bands no two-sided evidence covers, and blind movement is vetoed rather than shipped.";

    /// R30 batch 1 (R2-lite): what the Atmosphere global solve's two robust
    /// controls are actually READ FROM. Zero behaviour change — the
    /// assumption was always there, and was never stated.
    pub const FIT_ATMOSPHERE_REFERENCE_POPULATION: &str =
        " Atmosphere white balance and exposure were solved from WHOLE-FRAME per-channel \
         weighted medians of both sides. That pairs the two frames as distributions, which \
         assumes both describe the same content — the assumption this mode is selected \
         precisely because it does not hold.";
    /// …and, when a correspondence field exists, HOW MUCH of that reference
    /// population had no counterpart to be paired with.
    pub const FIT_ATMOSPHERE_REFERENCE_UNPAIRED: &str =
        " Of that reference population, {share}% of the target has no confident counterpart \
         in the source (cross-image correspondence below {tau}, read on the sidecar's {grid} \
         cell grid, so this is a coarse share) — and defined those two controls all the same.";
    /// R30 R2: …and once that unpaired share is EXCLUDED from the two
    /// controls rather than left to define them, the sentence above stops
    /// being true and this one takes its place. Same measurement, opposite
    /// consequence — which is why it is a second key and not an edit to the
    /// first (a persisted rationale must never change meaning under its own
    /// spelling).
    pub const FIT_ATMOSPHERE_REFERENCE_EXCLUDED: &str =
        " Of the whole-frame reference population, {share}% of the target has no confident \
         counterpart in the source (cross-image correspondence below {tau}, read on the \
         sidecar's {grid} cell grid, so this is a coarse share) — and was EXCLUDED from \
         those two controls rather than left to define them.";
    /// R30 R2: the whole-frame sentence's replacement, for the case where a
    /// correspondence field let the solve read those two controls over the
    /// content the two frames actually share.
    pub const FIT_ATMOSPHERE_REFERENCE_SHARED: &str =
        " Atmosphere white balance and exposure were solved from the SHARED-CONTENT \
         population of the two frames rather than from the whole frame: target pixels no \
         confident source pixel answers for are generated content that is not a rendition \
         of this frame, and source pixels whose content the target replaced have nothing \
         left to be compared with (cross-image correspondence below {tau} on either side), \
         so both were dropped before the per-channel weighted medians were read. That left \
         {src}% of the source's evidence mass and {tgt}% of the target's, and the two \
         distributions being paired now describe the same content. The fit's look error and \
         its validity cells were read on that same population against the corresponded \
         target, so the invented content neither asked for a move nor scored one.";
    /// R30 R2: …and when the shared population is too small to be read as a
    /// population, the whole-frame sentence stands and this one says why it
    /// had to.
    pub const FIT_ATMOSPHERE_REFERENCE_THIN: &str =
        " The shared-content population that would have replaced it retains only {src}% of \
         the source's evidence mass and {tgt}% of the target's, under the {floor}% a \
         population must keep to be read as one — so the whole-frame medians above stand, \
         and so does their pairing assumption.";
    /// …and when there is no field, the share is UNKNOWN, not zero.
    pub const FIT_ATMOSPHERE_REFERENCE_UNMEASURED: &str =
        " How much of that reference population has no counterpart in the source was not \
         measured: no cross-image correspondence field was available for this pair.";

    /// Step 7b: a content-divergent fit obtained a cross-image correspondence
    /// field (local DIFT sidecar) and the zone estimators use it.
    pub const FIT_CORRESPONDENCE: &str =
        " Cross-image correspondence measured (DIFT): {cov}% of the frame has a \
         confident counterpart in the target (median confidence {med}); full \
         zone fits weight pairs by it and read shifted content at its \
         corresponded position.";
    /// …and the sidecar failing must degrade with its reason, never silently.
    pub const FIT_CORRESPONDENCE_UNAVAILABLE: &str =
        " Cross-image correspondence unavailable ({e}) — the content-divergent \
         estimators ran without it.";

    // --- zoned fit (fit_zoned.rs) ---------------------------------------
    pub const ZONED_UNAVAILABLE: &str =
        " Zoned sky fit unavailable ({e}) — trying the automatic luminance-range fallback.";
    pub const ZONED_NO_PARTITION: &str =
        " Zoned fit skipped: no usable sky partition (sky covers {s}% \
         of the source frame, {t}% of the target's).";
    pub const ZONE_TOO_SMALL: &str =
        " The {label} zone covers too little of the frame (source {s}%, \
         target {t}%) — skipped.";
    pub const ZONE_MODE_FULL: &str =
        " The {label} structural divergence is D={d}; Full zone fit selected.";
    pub const ZONE_MODE_ATMOSPHERE: &str =
        " The {label} structure cannot be reconstructed by develop controls; \
         matching atmosphere only (D={d}).";
    pub const ZONE_QUALITY_PASSED: &str =
        " Local quality gate passed for {label}: texture ratio {texture}, clipped \
         share {clip_before}% → {clip_after}%.";
    pub const ZONE_QUALITY_TEXTURE_FAILED: &str =
        " Zoned {label} correction dropped by the local-quality texture gate: \
         ratio {ratio} is outside [{min}, {max}].";
    pub const ZONE_QUALITY_CLIPPING_FAILED: &str =
        " Zoned {label} correction dropped by the local-quality clipping gate: \
         clipped share {before}% → {after}% (allowed growth {growth} percentage point).";
    /// 2026-10-21. The quality gate's refusal of the COLOUR class alone: a
    /// colour move the evidence admitted (paired pixels or the region's
    /// cells) that crushed, amplified or clipped the zone's texture is
    /// withheld here, and the tone move is judged on its own through the
    /// ladder — where the gate used to drop the whole correction. The third
    /// carrier of "zone colour withheld" (`is_colour_refusal`), and the only
    /// one that is not about evidence, so it prints the gate's readings.
    pub const ZONE_COLOUR_WITHHELD_BY_QUALITY: &str =
        " Zoned {label} colour controls withheld by the local-quality gate: with them the zone read texture ratio {ratio} and clipped share {clip_before}% → {clip_after}% (allowed texture [{min}, {max}], clipping growth {growth} percentage point); the tone controls are judged alone.";
    /// The zoned fit withholds control CLASSES, not whole corrections: a
    /// one-sided hue band silences colour movement while supported luma
    /// evidence still earns the zone its tone correction, and the reverse.
    /// One sentence claiming "the correction was withheld" therefore said
    /// something the code does not do, and said the SAME thing for three
    /// different outcomes (colour-only, tone-only, both). One key per claim;
    /// when both classes are refused BOTH notes ride and their conjunction
    /// IS the whole-correction refusal. What survived is stated positively
    /// by [`ZONE_ATTACHED`], which carries the values that were kept.
    pub const ZONE_EVIDENCE_WITHHELD_COLOUR: &str =
        " Zoned {label} colour controls withheld: they would move zero-evidence hue bands [{hue_bands}]. Those bands were not adjusted blindly.";
    pub const ZONE_EVIDENCE_WITHHELD_TONE: &str =
        " Zoned {label} tone controls withheld: they would move zero-evidence luma ranges [{luma_ranges}]. Those ranges were not adjusted blindly.";
    /// R34 §D2. The refusal a region at CELL scale earns: its pixels are not
    /// each other's counterparts, so the cells were asked — and said no. A
    /// separate key from the two above because the two situations are
    /// different, not because the wording is: a region whose pixels pair was
    /// never asked, and printing an empty measurement for it would be the
    /// "nobody looked" reading R34 exists to remove.
    pub const ZONE_EVIDENCE_WITHHELD_COLOUR_CELLS: &str =
        " Zoned {label} colour controls withheld: they would move zero-evidence hue bands [{hue_bands}], and this region's pixels are not each other's counterparts, so the target's own 12x8 cell means were asked instead — and did not vouch the move either ({cells}). Those bands were not adjusted blindly.";
    /// R34 §D2, the tone half of [`ZONE_EVIDENCE_WITHHELD_COLOUR_CELLS`].
    pub const ZONE_EVIDENCE_WITHHELD_TONE_CELLS: &str =
        " Zoned {label} tone controls withheld: they would move zero-evidence luma ranges [{luma_ranges}], and this region's pixels are not each other's counterparts, so the target's own 12x8 cell means were asked instead — and did not vouch the move either ({cells}). Those ranges were not adjusted blindly.";
    /// R34 §D2. The positive twin of the two sentences above, and the reason
    /// this is a pair of keys rather than a flag on the withheld one: a zone
    /// whose colour SHIPPED on region evidence and a zone whose colour was
    /// withheld are two different outcomes, and the user has to be able to tell
    /// which one happened from the sentence alone.
    pub const ZONE_COLOUR_VOUCHED_BY_CELLS: &str =
        " Zoned {label} colour controls shipped on REGION evidence: the pixel-scale reading withholds hue bands [{hue_bands}] because this region's texture was re-synthesised, so the move was rendered and put to the target's own 12x8 cell means over the zone — {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.";
    pub const ZONE_TONE_VOUCHED_BY_CELLS: &str =
        " Zoned {label} tone controls shipped on REGION evidence: the pixel-scale reading withholds luma ranges [{luma_ranges}] because this region's texture was re-synthesised, so the move was rendered and put to the target's own 12x8 cell means over the zone — {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.";
    /// 2026-10-21 (user ruling). The third carrier of "zone colour shipped",
    /// for a region whose pixels ARE each other's counterparts: the zone's
    /// colour probe now hands the hue guard the per-pixel paired voucher the
    /// global end-state guard has carried since the paired doctrine
    /// ([`FIT_NOTE_VOUCHED_CONVERGENCE`] is the frame's sentence for the same
    /// claim). A one-sided band on such a region is band MEMBERSHIP, not a
    /// lack of evidence, when each moved pixel lands closer to its own paired
    /// target; the pixels that did not were still vetoed, and if enough of
    /// them were the refusal rides instead and this sentence does not.
    pub const ZONE_COLOUR_VOUCHED_BY_PIXELS: &str =
        " Zoned {label} colour controls shipped on PAIRED evidence through one-sided hue bands [{hue_bands}]: this region's pixels are each other's counterparts, and each moved pixel was individually vouched (robust weight) and moved toward its own paired target pixel; unvouched pixels kept the veto.";
    /// The zone tint trial's sentence (`fit_zoned::tint`): the tint shipped
    /// in place of the plain colour solve. It names the hue, the amount on
    /// Lightroom's 0..1 swatch scale and the paired population it was read
    /// from, neutral pixels counted separately — the reason the tint exists:
    /// gains solved from a zone's mean move a neutral and a coloured
    /// population apart, while one shift of every pixel's chroma toward one
    /// hue moves both the way a Lightroom Color swatch does. The one-sided hue
    /// bands it moved through are named, with the reason they did not veto it.
    pub const ZONE_TINTED: &str =
        " Zoned {label} tinted toward {hue}° at {amount}: read from {n} paired pixels, {neutral} of them neutral, clouds and sky alike — one shift of every pixel's chroma toward one hue, strongest in the midtones and leaving lightness alone, lands the zone's neutral and coloured pixels together, where per-channel gains solved from the zone's mean push the two apart. One-sided hue bands [{hue_bands}] did not veto it, because its hue and amount were read from the pairs on both sides of them; it passed the quality, acceptance and boundary gates like every colour move, and replaced the plain colour solve because it landed the zone closer pixel by pixel.";
    /// R34 §D5. A zone's tone estimator follows the REGION's own pairing scale
    /// rather than the frame's: a Full zone whose pixels do not pair solves its
    /// tone from the zone's population instead of from paired pixels. Mode
    /// governs the control set, scale governs the estimator.
    /// R36. The third outcome between "vouched" and "withheld": the cells
    /// agreed on the DIRECTION of the move and refused its SIZE (the reference
    /// sky: 0.865 converged / 0.135 diverged / 1.000 aligned — every cell asked
    /// for the warm push, a seventh of the mass was pushed past its own
    /// target). The largest share of the solved move whose render the same
    /// voucher admits is what ships, and the sentence prints both verdicts:
    /// the full move's and the shipped one's.
    pub const ZONE_COLOUR_VOUCHED_AT_SHARE: &str =
        " Zoned {label} colour controls shipped at {share} of the solved move on REGION evidence: the pixel-scale reading withholds hue bands [{hue_bands}], the full move was refused by the target's own 12x8 cell means ({full}), and at this share {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.";
    pub const ZONE_TONE_VOUCHED_AT_SHARE: &str =
        " Zoned {label} tone controls shipped at {share} of the solved move on REGION evidence: the pixel-scale reading withholds luma ranges [{luma_ranges}], the full move was refused by the target's own 12x8 cell means ({full}), and at this share {converged} of the region moved closer, {diverged} moved away, and {aligned} moved in the direction its own target asks for.";
    /// The five sentences that say a zone's colour or tone SHIPPED on a
    /// voucher. A zone refused after its boundary shrink ships none of its
    /// controls, so these are withdrawn with it (`fit_zoned::accept`).
    pub const ZONE_VOUCHED: [&str; 5] = [
        ZONE_COLOUR_VOUCHED_BY_CELLS,
        ZONE_TONE_VOUCHED_BY_CELLS,
        ZONE_COLOUR_VOUCHED_BY_PIXELS,
        ZONE_COLOUR_VOUCHED_AT_SHARE,
        ZONE_TONE_VOUCHED_AT_SHARE,
    ];
    /// R36: the carrier is chosen by fidelity to the target — the hard cell's
    /// own residual under each carrier — not by how closely the native render
    /// resembles the raster's; the rendered change stays as a reading.
    pub const TILE_MASK_CARRIER: &str =
        " Spatial tile {id} uses {carrier}: maximum refinement alpha change {delta}, rendered change {rendered}, hard-cell residual raster/native {fidelity}.";
    pub const ZONE_SUBZONES_ATTACHED: &str =
        " Zoned {label} accepted {k} bands after {trials} trials: residual R2={r2}, breaks={breaks}, overlap={overlap}, deltaE {before} -> {after}, seam {seam_before} -> {seam_after}, target steps {step_before} -> {step_after}, worst cell regression {regression}.";
    pub const ZONE_SUBZONES_NOT_EARNED: &str =
        " Zoned {label} kept the current recipe: the residual did not earn bands (R2={r2}).";
    pub const ZONE_SUBZONES_REGRESSED: &str =
        " Zoned {label} kept the current recipe: {k} trial bands regressed or failed a gate ({reason}, {trials} trials); R2={r2}, breaks={breaks}, overlap={overlap}, deltaE {before} -> {after}, seam {seam_before} -> {seam_after}, target steps {step_before} -> {step_after}, worst cell regression {regression}.";
    /// 2026-11-10: R19 at the band's own granularity
    /// (`fit_zoned::subzones::replace_zone_with`).
    pub const ZONE_BAND_KEEPS_PARENT: &str =
        " Zoned {label} keeps the correction of the zone it divides: its own solve read {with} on its own pixels against {without} under that correction, short of a gain of FIT_QUANT {quant}.";
    /// 2026-11-10: the alone check at the zone layer
    /// (`fit_zoned::entry::zone_alone_check`).
    pub const ZONE_ALONE_SHIPPED: &str =
        " The zones were fitted again with the global controls held at their starting values, and that recipe ships: the frame reads {alone} against {solved} with the global solve. Where a zone's own correction explains what a frame-wide control was moved for, the smaller domain keeps it.";
    pub const ZONE_PAIRING_SCALE: &str =
        " Zoned {label} tone was solved at CELL scale: this zone's own structural reading is {d}, past the {line} pairing line, so its pixels are not each other's counterparts — the tone came from the zone's own luma distribution rather than from a per-pixel regression, which reads a re-synthesised texture's contrast low.";
    /// The dilution guard (2026-10-22, `fit_zoned::limits::ZONE_PAIRED_SPREAD_FLOOR`):
    /// a Pixel-scale zone whose paired tone map squeezed its luma spread
    /// under the floor is solved by distribution matching instead.
    pub const ZONE_TONE_PAIRING_DILUTED: &str =
        " Zoned {label} tone was solved from the zone's own luma distribution: the per-pixel pairing at D={d} squeezed the zone's spread to {ratio} of the target's (p10–p90 {mapped} vs {target}), below the {floor} floor — a conditional median narrows a loosely paired zone.";
    /// The detail stage (2026-10-21, `fit_zoned::detail`): a zone's local
    /// contrast at the engine's texture and clarity scales, paired by
    /// correlation and solved closed loop. One sentence per outcome;
    /// `k` is the shrink-ladder share the shipped sliders are of the solve.
    pub const DETAIL_ATTACHED: &str =
        " Local contrast matched for {label}: texture {texture}, clarity {clarity} (share {k} of the solve). The target's structure pairs with this photo's at r={r_tex} on the texture scale and r={r_cla} on the clarity scale; the render's local contrast went from {tex_before} to {tex_after} of the target's at the texture scale and from {cla_before} to {cla_after} at the clarity scale.";
    pub const DETAIL_UNPAIRED: &str =
        " Local contrast left alone for {label}: the target's fine structure does not sit where this photo's does (paired r={r_tex} on the texture scale, r={r_cla} on the clarity scale, line {min}). A slider can only amplify what the photograph holds, so what the target shows there was drawn in, not developed.";
    pub const DETAIL_ALREADY_MATCHED: &str =
        " Local contrast already matched for {label} (paired r={r_tex}/{r_cla}; the target asks {beta_tex} of the render's structure at the texture scale and {beta_cla} at the clarity scale).";
    pub const DETAIL_NOT_ON_STRUCTURE: &str =
        " Local contrast left alone for {label}: the target shows {ratio_tex}x this render's contrast at the texture scale and {ratio_cla}x at the clarity scale, but on the structure the two frames share (paired r={r_tex}/{r_cla}) it asks {beta_tex}x and {beta_cla}x — the difference is not on this photo's structure, and a slider cannot put it there.";
    pub const DETAIL_NO_STRUCTURE: &str =
        " Local contrast not measured for {label}: neither frame carries fine structure there to pair.";
    pub const DETAIL_REFUSED_QUALITY: &str =
        " Local contrast match for {label} refused by the local-quality gate at every rung of the shrink ladder (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).";
    pub const DETAIL_REFUSED_ENERGY: &str =
        " Local contrast match for {label} refused: at every rung of the shrink ladder it would push a band's local contrast past what the evidence allows — the target's at a scale where the structure pairs, this render's own at one where it does not (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).";
    pub const DETAIL_REFUSED_FRAME: &str =
        " Local contrast match for {label} refused: at every rung of the shrink ladder it moved the frame past its drift budget (solved texture {texture}, clarity {clarity}; paired r={r_tex}/{r_cla}).";
    pub const DETAIL_REFUSED_REACH: &str =
        " Local contrast match for {label} refused: a slider ran to its stop (texture {texture}, clarity {clarity}) with the render's local contrast still at {share} of the target's at that scale — what the target shows there is not what this slider makes (paired r={r_tex}/{r_cla}).";
    /// The share-mismatch exit attaches NO zone. It used to borrow the
    /// evidence-withheld sentence with both range lists empty, which read
    /// as "it would move zero-evidence luma ranges [none]" -- a claim about
    /// ranges, where the actual reason is that the two populations are not
    /// measurements of the same subject at all.
    pub const ZONE_SHARE_NO_CORRECTION: &str =
        " No zoned correction attached: the source and target zone shares differ by more than 2:1, so neither population is a comparable measurement of the same subject.";
    /// R37: `asked` is the step the target's own boundary carries there, which
    /// the correction may reproduce; only the unasked part is charged.
    pub const ZONE_BOUNDARY_PASSED: &str =
        " Boundary-continuity gate kept {n} zoned correction(s): introduced transition \
         rim {before} to {after} luma after shared differential shrink k={k}, of which \
         the target's own boundary asks {asked}; the unasked part context-charged \
         {charged}, colour {colour} charged {colour_charged} \
         (ceiling {max}, {transitions} measured transitions).";
    /// 2026-11-10: the shared shrink released per axis
    /// (`fit_zoned::accept::enforce_boundary_gates_with_shrink`).
    pub const ZONE_BOUNDARY_AXES: &str =
        " The shared shrink was then released on each axis in turn: the tone dials stand at {tone} of the solved move and the colour dials at {colour} — the gate reads the luma rim and the colour rim separately, and a seam on one axis is not evidence against the other.";
    /// Step 9. Distinct from [`ZONE_BOUNDARY_DROPPED`], which says the k=0
    /// render was itself over budget (an engine invariant failure). THIS one
    /// says the gate found a shrink inside the budget and that shrink moves
    /// no pixel at all, so there is nothing to attach.
    pub const ZONE_BOUNDARY_INERT: &str =
        " Zoned {n} correction(s) dropped by the boundary-continuity gate: \
         candidate introduced rim {before} luma, and the largest shrink inside \
         ceiling {max} was k={k}, whose render is byte-identical to the frame \
         without it — reading {after} luma (context-charged {charged}, colour \
         {colour} charged {colour_charged}) over {transitions} measured \
         transitions. An inert attachment would occupy the correction budget \
         and disclose a change it did not make.";
    /// A correction was admitted at full strength, a boundary gate then
    /// shrank it to k, and the SHRUNK correction — the one that would ship —
    /// no longer earns its place by the law that admitted it (FIT_QUANT of
    /// its own residual against the render without it, the frame a guard;
    /// RULING-1180-joint-r2). Distinct from every boundary note: the boundary
    /// was fine; the correction stopped earning its place.
    pub const ZONE_SHRUNK_REFUSED: &str =
        " {label} correction refused after its boundary shrink to k={k}: at that \
         strength its own residual reads {after} against {before} for the same \
         render without it, with the frame {frame_before} -> {frame_after}; a \
         shrunk correction ships only while it still earns {quant} on its own \
         pixels and the frame guard holds (the frame may rise at most {quant}).";
    pub const ZONE_BOUNDARY_DROPPED: &str =
        " Zoned corrections dropped by the boundary-continuity gate: candidate \
         rim {before} luma, and even shared shrink k=0 left {after} \
         (context-charged {charged}, colour {colour} charged {colour_charged}, \
         ceiling {max}, {transitions} measured transitions).";
    /// A zone whose carrier is a raster classic XMP has no encoding for — the
    /// semantic REGION masks. The sky/land pair is [`ZONE_ATTACHED_AI`]
    /// instead; `fit_zoned::push_zone_attached_note` picks by carrier.
    pub const ZONE_ATTACHED: &str =
        " Zoned {label} correction attached ({label}-to-{label} moments → \
         local exposure {ev} EV, colour gains [{g0} {g1} {g2}], \
         saturation {sat}): zone residual {before} → {after}. The correction \
         is a BITMAP mask — rendered in-app; the Lightroom sidecar \
         carries the global fit only (classic XMP cannot hold raster \
         masks).";
    /// The sky and land zones, which DO reach the sidecar: they ride out as
    /// Lightroom's own Select Sky mask (`crs:MaskSubType="2"`).
    ///
    /// The second half of the sentence is the honesty the bitmap wording used
    /// to carry in its own way, and it must not be dropped: Lightroom rebuilds
    /// its own sky alpha from the component, so the pixels shown in this app
    /// are AutoShade's render and not Adobe's raster. Recolour gains stay
    /// engine-only and keep their own named loss.
    pub const ZONE_ATTACHED_AI: &str =
        " Zoned {label} correction attached ({label}-to-{label} moments → \
         local exposure {ev} EV, colour gains [{g0} {g1} {g2}], \
         saturation {sat}): zone residual {before} → {after}. The correction \
         rides out as Lightroom's own Select Sky mask — Lightroom rebuilds \
         its own sky alpha from it, and the raster shown here is the one \
         AutoShade rendered, not Adobe's.";
    pub const ZONE_SHARE_MISMATCH: &str =
        " Note: the {label} zone covers {s}% of the source frame \
         but {t}% of the target's — the compositions differ, so the \
         overall distribution residual stays where the global fit \
         left it.";
    pub const ZONE_DROPPED: &str =
        " Zoned {label} correction dropped: its own pixels read {own_before} → \
         {own_after}, a gain that must reach FIT_QUANT {quant}, and the frame \
         moved {drift} (a guard: it may rise at most {quant}); zone residual \
         {before} → {after}.";
    pub const ZONE_ATMOSPHERE_DROPPED: &str =
        " Zoned {label} atmosphere correction dropped: its own pixels read \
         {own_before} → {own_after}, a gain that must reach FIT_QUANT {quant} \
         (and they may not get worse), or the frame moved {drift} (a guard: it \
         may rise at most {quant}); zone residual {before} → {after}.";
    /// RULING-1180-int-r5 (b): one law at the zone's acceptance, so a kept
    /// zone names the readings it was decided on — its own pixels' J* and the
    /// frame it guards. (It replaced the strictly-better and distribution
    /// arms' two notes with the arms.)
    pub const ZONE_SHIPPED_ON_OWN_PIXELS: &str =
        " Zoned {label} correction kept on its own pixels: they read {own_before} → \
         {own_after}, a gain of at least FIT_QUANT {quant}, and the frame {frame_before} → \
         {frame_after} (a guard: it may rise at most {quant}).";
    /// Which frame the residual above was measured on.
    ///
    /// The AI-proposal path solves and scores over the camera's EMBEDDED
    /// rendition -- deliberately, because the base look and the lens
    /// corrections are already in those pixels (pipeline.rs `produce_recipe`'s
    /// header) and the confidence ladder is calibrated on exactly those
    /// numbers. The photo's calibration is then stamped onto the finished
    /// recipe, so the delivered render is `user(base(x))`: a different frame,
    /// differing in chroma by construction because `camera_base_knots` matches
    /// luma only. Without this note the reader compares a printed residual
    /// against a picture it was never measured on.
    ///
    /// Emitted ONLY when the stamp actually introduces that difference. A
    /// source with no camera rendition and no lens profile is already the
    /// delivered frame, and claiming otherwise would be its own false note.
    pub const FIT_RESIDUAL_PRE_CALIBRATION: &str =
        " The residual above was measured on this camera's embedded rendition, \
         which is the frame the fit and the review both saw. The delivered \
         render additionally applies this photo's own calibration ({what}), so \
         it is a different frame — closer to the target in luma, and differing \
         in chroma, because the camera curve is matched on luma alone.";
    /// [`crate::pipeline::TargetGeometry::Corrected`]: the two readings are the
    /// mean alignment peaks of the target against the source frame as
    /// corrected and as shot.
    pub const TARGET_GEOMETRY_CORRECTED: &str =
        " Target geometry: lens-corrected (alignment {corrected} corrected vs \
         {as_shot} as shot); the target was paired as it stands, in the \
         lens-corrected frame the fit's source and masks are in.";
    pub const TARGET_GEOMETRY_AS_SHOT: &str =
        " Target geometry: as shot (alignment {corrected} corrected vs {as_shot} \
         as shot); the target was paired as it stands and the lens profile's \
         distortion and chromatic-aberration corrections were switched off, so \
         the render keeps the geometry the target was exported with.";
    /// [`crate::pipeline::reread_at_full_size`] (v1.18.0, R13b).
    pub const FIT_TERMINAL_FULL_SIZE: &str =
        " Read again as the export renders it (full size, then resampled): {full} against {preview} on the fit's preview \
         and {base} for the calibration-only base.";
    pub const FIT_TERMINAL_FULL_SIZE_BASE: &str =
        " Read again as the export renders it (full size, then resampled), the finished recipe ({full}) did not come closer \
         than the calibration-only base ({base}) by the objective's own rounding, so the base ships.";
    /// [`crate::pipeline::reread_at_full_size`] (v1.18.0, J135): the controls
    /// priced by their reach, each read against its own absence as the export
    /// renders both (`fit::confirm_at_export`).
    pub const FIT_TERMINAL_UNEARNED: &str =
        " Read as the export renders it, these controls did not earn their price against their own absence and were set back to zero: {controls}.";
    pub const FIT_MODULES_USED: &str =
        " Plug-ins set over the fitted develop: {modules} (difference {before} without them, {after} with them).";
    pub const FIT_MODULES_UNUSED: &str =
        " The plug-ins switched on brought the result no closer to the target, so they were switched off here.";
    pub const TARGET_GEOMETRY_AMBIGUOUS: &str =
        " Target geometry: undecided (alignment {corrected} corrected vs \
         {as_shot} as shot, no clear margin); the lens profile was left as it \
         was, and the target was paired as it stands with the source in the \
         frame that profile renders.";
    pub const ZONE_ALREADY_MATCHED: &str =
        " The {label} zone already matches the target (zone residual \
         {before}) — no correction needed.";
    /// The neutral-solution exit attaches NO zone, and it is NOT
    /// [`ZONE_ALREADY_MATCHED`]. That sentence claims the zone matches the
    /// target; this exit is reached when every dial the estimator produced
    /// came back within 1e-4 of neutral, which is a statement about the
    /// SOLUTION -- the evidence and quality gates left nothing they were
    /// willing to move. The two are independent: a zone can be far from its
    /// target and still solve to neutral, and the borrowed sentence then
    /// printed the contradicting residual inside its own claim ("already
    /// matches the target (zone residual 0.143)" against a 0.012 ceiling).
    /// Same rule, same fix as [`ZONE_SHARE_NO_CORRECTION`]: a terminal exit
    /// states its own reason.
    pub const ZONE_NO_MOVEMENT_SURVIVED: &str =
        " No zoned {label} correction attached: every control that survived \
         the evidence and quality gates solved to neutral, so the zone \
         residual {before} is left uncorrected.";
    /// R23-6 A-4: what the reported confidence of a ZONED fit now means.
    /// Before this round the zone stage overwrote both `err_after` and
    /// `confidence` with the frame-global look error of the zoned render —
    /// the very number this module's own acceptance doc proves cannot judge
    /// a zone (0.507 → 0.015 zone-local while the frame moved 0.1768 →
    /// 0.1792). The frame number is still reported, because it is what
    /// `err_before` is comparable to; it is simply no longer the verdict.
    pub const ZONE_CONFIDENCE: &str =
        " Confidence for this fit comes from the {n} zone correction(s) that \
         were actually accepted (worst zone residual {worst}), not from the \
         frame-wide residual {frame} — a frame-wide distribution cannot \
         judge a zone whose share of the two frames differs.";
    pub const REGION_FRAME_REFUSED: &str =
        " Multi-region semantic corrections refused after the final comparison: \
         the multi-region frame residual {multi} did not earn FIT_QUANT {quant} over \
         the seeded two-region residual {two}, so the byte-identical two-region result was kept. \
         Trialled regions: {regions}.";
    /// The multi-class layer failed (sidecar, manifest, budget, claim). The
    /// historical sky/land route ran INSTEAD and is what the report describes;
    /// its own `ZONED_UNAVAILABLE` would narrate a luminance-range fallback
    /// that did not happen here, hence a key of its own.
    pub const SEMANTIC_REGIONS_UNAVAILABLE: &str =
        " Multi-region semantic segmentation unavailable ({e}) — the historical \
         sky/land pass was used instead.";
    /// The multi-class layer ran but no class cleared the shared support floor
    /// on both frames: a typed hand-off to the historical route, which judges
    /// the sky partition on its own numbers.
    pub const SEMANTIC_REGIONS_NONE: &str =
        " No semantic region cleared the shared support floor on both frames \
         (up to {n} requested) — the historical sky/land pass was used instead.";
    /// A semantic region's own boundary gate refused it. The shared gate hands
    /// back only what it measured — the candidate rim and why — so no `after`
    /// reading or shrink factor is reported for a shrink it never accepted.
    pub const REGION_BOUNDARY_REFUSED: &str =
        " The {label} region was refused by its boundary-continuity gate \
         ({why}): candidate rim {before} luma, context-charged {charged}, \
         colour {colour} charged {colour_charged}, against ceiling {max} \
         ({transitions} measured transitions).";

    // --- spatial residual tiles and bitmap-mask refinement -------------
    pub const TILE_ELIGIBLE: &str =
        " Spatial tile {id} eligible in derivation {generation}: frozen evidence \
         shares source {s}, target {t}, original D={d}, signed residual {residual} \
         (95% CI +/-{ci}, parent {parent}).";
    pub const TILE_ATTACHED: &str =
        " Spatial tile {id} attached: local residual \
         {before} -> {after}, composed frame {frame_before} -> {frame_after}, \
         boundary {boundary}.";
    pub const TILE_ABSTAINED: &str =
        " Spatial tile {id} abstained in derivation {generation} ({reason}): \
         frozen evidence shares source \
         {s}, target {t}, original D={d}, signed residual {residual} (95% CI \
         +/-{ci}, parent {parent}).";
    pub const TILE_SWEEP: &str =
        " Spatial sweep {generation}: eligible parent nodes {eligible}; \
         abstentions by source share {s}, target share {t}, structural \
         divergence {d}, confidence interval {ci}, parent proximity {parent}, \
         other {other}.";
    pub const TILE_DEPTH_CAP: &str =
        " Spatial traversal stopped at depth {depth} with a {cap}-tile attachment \
         cap; {attached} tile(s) attached.";
    pub const TILE_BOUNDARY_PASSED: &str =
        " Spatial tile {id} passed the boundary gate: cross-boundary step \
         {before} -> {after} luma after direction-preserving shrink k={k}, of which \
         the target's own boundary asks {asked}; the unasked part context-charged \
         {charged}, colour {colour} charged {colour_charged} \
         (ceiling {max}, {transitions} measured crossings).";
    pub const TILE_BOUNDARY_REFUSED: &str =
        " Spatial tile {id} refused by its boundary/composed-frame gate: \
         candidate step {before}, final reading {after}, context-charged \
         {charged}, colour {colour} charged {colour_charged}, ceiling {max} \
         ({transitions} measured crossings, k={k}).";
    pub const MASK_REFINEMENT_KEPT: &str =
        " Guided mask refinement kept for {label}: coverage delta {coverage}, \
         guide-edge alignment {before} -> {after}, core pixels changed {core}.";
    pub const MASK_REFINEMENT_ABSTAINED: &str =
        " Guided mask refinement abstained for {label}: coverage delta {coverage}, \
         guide-edge alignment {before} -> {after}, core pixels changed {core}; \
         the original mask bytes were retained.";
    /// The second bounded mask operation, disclosed separately from the
    /// guided refinement because it is a different claim: the refinement says
    /// where the boundary IS, this says how WIDE it was made and over how
    /// much of the contour.
    pub const MASK_FEATHER_WIDENED: &str =
        " Semantic mask feather widened for {label}: {share}% of the 50% \
         contour runs through guide detail too smooth to hide a seam, so the \
         alpha ramp there was broadened to a radius of up to {radius} px \
         (coverage delta {coverage}); where the guide has edges the alpha was \
         left untouched, so silhouettes stay crisp.";
    /// The third, and the one that MOVES a ramp: where the scene steps across
    /// the boundary, the transition is set to each pixel's own content share
    /// (`mask_refine::content_matte`).
    pub const MASK_EDGE_MATTED: &str =
        " Semantic mask edge keyed to the scene for {label}: {share}% of the 50% \
         contour runs along an edge the scene itself makes, so within {radius} \
         px of it each pixel the model was unsure of was set to the share of it \
         that is this region's content, read off the scene's brightness between \
         the two sides (coverage delta {coverage}); where the scene is smooth \
         the ramp was left to the feather widening.";
    pub const MASK_EDGE_MATTE_ABSTAINED: &str =
        " Semantic mask edge keying abstained for {label}: {share}% of the 50% \
         contour runs along an edge the scene makes (coverage delta \
         {coverage}); the original mask bytes were retained.";
    /// Before the keying: partial alpha with no other region in reach is the
    /// model's hesitation, not a transition (`mask_refine::fill_confidence_holes`).
    pub const MASK_HOLES_FILLED: &str =
        " Semantic mask confidence holes filled for {label}: {share}% of the \
         pixels the model left partial had no other region within {radius} px, \
         so they were not a transition between two regions but the model's \
         hesitation inside one; they were taken to that region's own level, \
         fully beyond twice that reach and fading to untouched at it.";
    pub const MASK_FEATHER_ABSTAINED: &str =
        " Semantic mask feather widening abstained for {label}: {share}% of \
         the 50% contour was smooth enough to widen against a radius cap of \
         {radius} px (coverage delta {coverage}); the original mask bytes were \
         retained.";

    // --- native luminance-range fallback (fit_zoned.rs) -----------------
    pub const RANGE_ATTACHED: &str =
        " {label} attached for luminance [{lo}, {hi}] (local exposure {ev} EV, \
         colour gains [{g0} {g1} {g2}], saturation {sat}): band residual \
         {before} → {after}. The sentinel-hosted luminance range is native in \
         the Lightroom sidecar.";
    pub const RANGE_ABSTAINED: &str =
        " Luminance range [{lo}, {hi}] abstained: {reason}.";
    pub const RANGE_MERGED: &str =
        " Luminance range [{lo}, {hi}] merged into [{into_lo}, {into_hi}] \
         {why}; both runs have sign {sign}.";
    pub const RANGE_BOUNDARY_PASSED: &str =
        " Range boundary-continuity gate kept {n} correction(s): transition \
         rim {before} to {after} after shared direction-preserving shrink \
         k={k} (budget {max}, {transitions} measured crossings, each read in \
         its own band's selector — luma for a luminance band, chromaticity \
         for a colour band); the delivered tone order, a reading only a \
         luminance band's coordinate carries, falls back by at most \
         {reversal} luma against the {rev_max} allowed.";
    pub const RANGE_BOUNDARY_REFUSED: &str =
        " Range corrections refused by the boundary-continuity gate: candidate \
         rim {before}, and even zero differential left {after} (budget \
         {max}, {transitions} measured crossings, each read in its own \
         band's selector); the delivered tone order, a reading only a \
         luminance band's coordinate carries, falls back by at most \
         {reversal} luma against the {rev_max} allowed.";
    /// Distinct from [`RANGE_BOUNDARY_REFUSED`], which says the k=0 render
    /// was itself over budget. THIS one says the gate found a shrink inside
    /// the budget and that shrink moves no pixel at all, so there is nothing
    /// to attach.
    pub const RANGE_BOUNDARY_INERT: &str =
        " {n} range correction(s) dropped by the boundary-continuity gate: \
         candidate rim {before}, and the largest shrink inside budget {max} \
         was k={k}, whose render is byte-identical to the frame without it — \
         reading {after} over {transitions} measured crossings, with the \
         delivered tone order falling back {reversal} luma against the \
         {rev_max} allowed. An inert attachment would occupy the correction \
         budget and \
         disclose a change it did not make.";
    pub const RANGE_FRAME_REFUSED: &str =
        " Range corrections refused after the final boundary pass: on their \
         own pixels they read {own_before} → {own_after}, a gain that must reach \
         FIT_QUANT {quant}, and the composed frame moved {global} → {after} (a \
         guard: it may rise at most {quant}), so all {n} range correction(s) \
         were removed.";
    pub const RANGE_CONFIDENCE: &str =
        " Confidence for this fit includes the {n} accepted range \
         correction(s) (worst band residual {worst}); the final frame residual \
         is {frame}.";

    // --- native colour-range fallback (fit_zoned/range.rs) --------------
    pub const COLOUR_RANGE_PROPOSED: &str =
        " {label} proposed from the {band} colour band: the mask selects \
         {share}% of the frame within {tol} chromaticity of that band's own \
         mean colour, and the band differs from the target by {residual}.";
    pub const COLOUR_RANGE_ATTACHED: &str =
        " {label} attached (local exposure {ev} EV, colour gains \
         [{g0} {g1} {g2}], saturation {sat}): band residual {before} → \
         {after}. The sentinel-hosted colour range is native in the \
         Lightroom sidecar.";
    pub const COLOUR_RANGE_ABSTAINED: &str =
        " Colour range on the {band} band abstained: {reason}.";

    // --- local-field analyzer (fit_zoned/field.rs) ----------------------
    pub const LOCAL_CEILING: &str =
        " Local-field ceiling: global {global}, ceiling {ceiling}, realized \
         {realized}, saturated vertices {saturated}, CG iterations {iterations}.";
    pub const LOCAL_SHAPE: &str =
        " Local-field shape: R2 tiles {r2_tiles}, R2 linear {r2_linear}, verdict \
         {shape}, effective tile cap {cap}, structured bins [{structured}].";
    pub const LOCAL_BAND_SKIPPED: &str =
        " Local-field band skipped: bin {bin}, dispersion {dispersion}/255, \
         maximum {max}/255.";
    pub const LOCAL_REALIZED: &str =
        " Local-field realized after {producer}: frame {err_after}, ceiling \
         {ceiling}, share {realized}.";
    pub const LOCAL_STOP: &str =
        " Local-field stop after {producer}: the field re-read on this state \
         reaches {ceiling} from {global} (frame {err_after}), a gain under the margin \
         {margin}; skipped [{skipped}].";
    pub const FIELD_ATTACHED: &str =
        " Colour field attached ({x}x{y}x{b} vertices): frame {before} -> {after}, \
         ceiling {ceiling}, share {realized}, saturated vertices {saturated}. It is \
         rendered in-app only — classic XMP has no coordinate system for a smooth \
         local field, so the Lightroom sidecar carries the rest of this recipe \
         without it.";
    /// R34 §D4. Which cells of the SHIPPED colour field took the support-free
    /// solve, and the per-channel gain bound the strength dial allowed them. A
    /// field that admitted no cell is byte-identical to the pre-R34 one, and
    /// says so by reading `0 of {read}`.
    pub const FIELD_CELLS_ADMITTED: &str =
        " Colour field cell admission: {admitted} of {read} measured cells took the \
         support-free solve, because the target's own cell means vouch there what \
         their pixels cannot, at a per-channel gain bound of {bound}. The rest kept \
         the support-weighted solve.";
    /// R42 / J148. The cells the pixel-scale evidence could not read, or
    /// weighs only a minority of (`fit_cells::CELL_MAJORITY`), that lie inside
    /// a region the segmenter found in both frames, read on that pairing
    /// instead (`fit_cells::PairedCells::with_layout`). Printed only when
    /// there were such cells, so every other pair's rationale is unchanged.
    pub const FIELD_LAYOUT_ADMITTED: &str =
        " Colour field layout admission: {read} cells the pixel-scale evidence could \
         not read, or weighs only a minority of, lie inside a region the segmenter \
         found in both frames and were read on that pairing instead, and {admitted} \
         took the support-free solve on the same cell-mean verdict the measured \
         cells take it on.";
    /// J147. The read cells that refused the WHOLE support-free solve and
    /// took it by axis: on the direction read along tone and colour apart, or
    /// one part alone on its own axis's verdict. Printed only when there were
    /// such cells, so every other pair's rationale is unchanged.
    pub const FIELD_AXIS_ADMITTED: &str =
        " Colour field axis admission: of the cells that refused it whole, {whole} \
         took the support-free solve on the direction read along tone and along \
         colour separately, {colour} took its colour alone and {tone} its tone \
         alone, each landing closer to the target's own cell mean; only the others \
         kept the support-weighted solve.";
    pub const FIELD_WITHHELD: &str =
        " No colour field was attached: the frame it renders, {with}, is not \
         more than {margin} better than the frame this fit already reached \
         ({err_after}), so there was nothing left for it to carry.";
    /// The field SOLVER abstained — no vertex had evidence to fit. Said, at
    /// the analysis stage and at the attach stage, because a silent
    /// abstention read exactly like a field nobody asked for.
    pub const FIELD_UNSOLVED: &str =
        " No colour field was solved at the {stage} stage: the field solver found \
         no evidence to fit, so nothing was measured and nothing attached.";
    /// R34 §D4. The other half of the field's do-no-harm, and the one the
    /// frame ruler cannot make: a field that pays for one zone out of another
    /// wins on the frame and loses the picture.
    pub const FIELD_ZONE_REGRESSED: &str =
        " The solved colour field was given back: it improved the frame but moved \
         the {label} zone {before} -> {after}, a loss past the fit's own rounding, \
         and the field may not cost an attached zone that (per-zone do-no-harm check).";
    /// v1.17.0. The first half of that check no longer gives the field back on
    /// its own: the zone is pinned (the solve asked to leave it where the zone
    /// stage put it) and the field solved again, and the check judges that.
    pub const FIELD_ZONE_PINNED: &str =
        " The solved colour field moved the {label} zone {before} -> {first}, a \
         loss the field may not cause an attached zone, so that zone was pinned to its own \
         render and the field solved again around it: with the field it ships the \
         zone reads {after}.";
    pub const FIELD_REGRESSED: &str =
        " The solved colour field was given back: rendering it moved the frame \
         {before} -> {after}, away from the target rather than toward it \
         (do-no-harm check).";
    pub const FIELD_MASK_PROPOSED: &str =
        " Field mask {n} proposed: {sign} m={mass} s={share_src}/{share_tgt} D={d} p={pixels}.";
    pub const FIELD_MASK_ATTACHED: &str =
        " Field mask {n} attached: {err_before}->{err_after}, cross-boundary step \
         {step}, of which the target's own boundary asks {asked}; the unasked part \
         context-charged {charged} (bitmap/XMP loss).";
    pub const FIELD_MASK_REFUSED: &str =
        " Field mask component(s) {n} refused: {why}.";
    pub const ZONE_TONE_UNSUPPORTED: &str =
        " No tone move was solved for {label}: its own population covers \
         {knots} of the 8 tone knots, and a slider solve needs at least 2.";
    pub const FIELD_MASK_WITHHELD: &str =
        " Field mask candidate {n} was not offered: an accepted spatial tile \
         already covers it ({filter}), p={pixels} s={share_src}/{share_tgt}.";
    pub const FIELD_MASK_NONE: &str =
        " No field mask qualified: {why}.";

    // --- the propose/verify pipeline (pipeline.rs) ----------------------
    pub const REVISION_FAILED: &str =
        " [revision round {round} failed ({e}) — keeping the previous verified proposal]";
    pub const REVISION_VERIFY_FAILED: &str =
        " [verification of revision round {round} failed ({e}) — keeping the previous \
         verified proposal]";
    pub const REVISION_NOT_BETTER: &str =
        " [the verifier did not rate revision round {round} above the proposal it revised — \
         keeping that proposal]";
    pub const ANALYSIS_FRAME_FELL_BACK: &str =
        " [this analysis looked at the camera's embedded preview because the RAW's neutral \
         develop could not be made ({e})]";
    pub const VERIFY_FAILED: &str =
        " [the verifier could not check this proposal ({e}) — it is kept unverified and is not \
         accepted automatically]";
    pub const STYLE_UNAVAILABLE: &str =
        " [reference library unavailable ({e}) — the Style slider had no effect on this \
         develop]";
    /// R23-2, feedback #6: a develop that asked for references and got none
    /// says so — no library yet, or a search that found nothing — and names
    /// the GUI entry point, because the windowed app is where this is most
    /// often read. (The arrow is `→`, not `›`: the GUI's embedded font subset
    /// is generated from the GUI sources, and a character only this module
    /// used would draw as a tofu box there.)
    pub const STYLE_NO_REFERENCE: &str =
        " [no reference look was available for this photo — the Style slider ({pct}%) had \
         no effect on this develop. Build your reference library in the AI panel → \
         Reference library: a folder of finished photos whose look you like]";
    /// The library was searched and no finished photo cleared both floors
    /// (`library::SCENE_FLOOR`, `library::LIGHT_FLOOR`; owner's ruling
    /// 2026-11-21): the develop goes without references rather than with
    /// ones in the wrong light, and says so.
    pub const STYLE_NO_SHARED_LIGHT: &str =
        " [no finished photo in your reference library is close enough to this photo in both \
         scene and light — this develop went without references, so the Style slider ({pct}%) \
         had no effect]";
    /// Which finished photos this develop followed (R23-2 transparency).
    pub const STYLE_NEIGHBOURS: &str =
        " [reference looks: {files} — the {n} closest finished photos in your reference \
         library]";
    /// The opt-in reference IMAGES (off by default — each is an extra image on
    /// a paid vision call).
    pub const STYLE_REF_IMAGE: &str =
        " [{n} reference photo(s) also went to the vision model as images — that many \
         extra images on each call of this analysis]";
    pub const STYLE_REF_IMAGE_FAILED: &str =
        " [a reference photo could not be prepared ({e}) — it went as words only]";
    pub const ADVISOR_NOTE_DIRECTION_ADHERENCE: &str = " [direction adherence tier: {tier}]";
    pub const MASKS_NOT_PRESERVED: &str =
        "\n⚠ the response did not preserve mask identities (a mask was renamed or \
         duplicated) — your masks were kept unchanged and the model's mask edits were \
         discarded";

    // --- the vision proposer's own repairs (advisor/openai.rs) -----------
    /// The FIRST clamp of a model proposal, disclosed. Typed since v1.2.4 for
    /// the same reason the axis-length repair below is: the provider used to
    /// push both as English prose into `recipe.rationale`, where the
    /// suffix-strip contract reads them as the MODEL's own words and no
    /// surface can translate them.
    /// The `ai` masks a proposal asked for (sky / subject / the object under
    /// a point) were cut by the local segmenter before the judge saw the
    /// render; one note per call, and one per mask it could not cut.
    pub const AI_MASKS_SEGMENTED: &str =
        " {n} AI mask(s) the proposal asked for were cut by the local segmenter (an approximation of the named part, not a hand-drawn selection).";
    pub const AI_MASK_NOT_CUT: &str =
        " AI mask \"{name}\" asked for by the proposal was carried but NOT rendered ({why}).";
    /// The Portraits targets (`face` / `eyes`, v1.14.0): outlined by the face
    /// finder on this computer; one note per call, and one per mask it could
    /// not outline — that mask is taken out (`face::resolve_face_masks`).
    pub const FACE_MASKS_OUTLINED: &str =
        " {n} face or eye mask(s) the proposal asked for were outlined on this computer by the face finder (MediaPipe).";
    pub const FACE_MASK_LEFT_OUT: &str =
        " Face mask \"{name}\" asked for by the proposal was left out ({why}).";
    pub const PROPOSAL_LIMITS_DISCARDED: &str =
        " [the proposal exceeded recipe limits — discarded {dropped}]";
    /// R23-1: OpenAI strict mode cannot bound an array's LENGTH, so a
    /// miscounted `hsl` axis used to fail the whole recipe deserialize and
    /// throw away a paid high-detail vision call. The axis is repaired and
    /// the repair disclosed. Both this and the clamp above are written by the
    /// PROVIDER, which had no notes vec of its own, so both rendered as
    /// English in the rationale's PROSE prefix whatever the session language
    /// was. v1.2.4 gave `Proposal` a `notes` field: they travel as typed keys
    /// now, and their zh rows reach a surface.
    pub const HSL_AXIS_LENGTH_REPAIRED: &str =
        " [the proposal's 8-band colour mixer arrived with the wrong number of values \
         ({axes}) — the missing bands were read as neutral 0 and any extra ones dropped, \
         so the rest of the proposal was kept]";

    // --- visual judge closed loop (pipeline.rs, R20) ---------------------
    pub const JUDGE_SCORE: &str =
        " [AI visual review: {score}/100 — {critique}]";
    pub const JUDGE_ADOPTED: &str =
        " [AI visual review: {score1}/100 first; a guided revision re-scored \
         {score2}/100 and was adopted — {critique}]";
    pub const JUDGE_KEPT: &str =
        " [AI visual review: {score1}/100 — {critique}; the guided revision \
         re-scored lower ({score2}/100) and was discarded (do-no-harm)]";
    /// A guided round's candidate, shown beside the held develop in ONE look,
    /// was not preferred (a tie keeps the held develop). Replaces
    /// `JUDGE_KEPT`'s "re-scored lower": the round no longer compares two
    /// separate scores.
    pub const JUDGE_PREFERRED_HELD: &str =
        " [AI visual review: {score1}/100; shown the guided revision beside this \
         develop, the judge preferred this one and the revision was discarded \
         (do-no-harm) — {critique}]";
    pub const JUDGE_UNCHANGED: &str =
        " [AI visual review: {score}/100 — {critique}; the guided revision \
         returned the same recipe — keeping it]";
    pub const JUDGE_ROUND_FAILED: &str =
        " [AI visual review: {score}/100 — {critique}; the guided revision \
         round failed ({e}) — keeping the reviewed develop]";
    pub const JUDGE_REJUDGE_FAILED: &str =
        " [AI visual review: {score}/100 — {critique}; the guided revision \
         could not be re-judged ({e}) and was discarded (do-no-harm)]";
    pub const JUDGE_UNAVAILABLE: &str =
        " [AI visual review unavailable ({e}) — the develop was not visually \
         checked]";

    // --- the AI edit (pipeline/edit.rs, pipeline/develop.rs) ---
    /// The model's one sentence naming the look its control edits make (bounded model text).
    pub const EDIT_LOOK: &str = " [AI edit: {look}]";
    /// Which reference photographs the model said it followed as direct guides.
    pub const EDIT_GUIDES: &str = " [The AI edit followed {n} reference photograph(s) as direct guides: {files}]";
    /// No sky mask: the whole frame was measured as one area.
    pub const EDIT_NO_SKY: &str = " [No sky mask for the AI edit ({e}) — the whole frame was measured as one area]";
    /// Edits the reply named that the engine could not apply, each with why.
    pub const EDIT_DROPPED: &str = " [Edits the AI named that were not applied: {edits}]";
    /// A selection an edit added could not be cut locally.
    pub const EDIT_MASKS_UNCUT: &str = " [A mask the AI edit added has no pixels yet ({e}) — it changes nothing until it is cut]";
    /// An area where the model departed from the references' target, with its reason.
    pub const EDIT_DEPARTURE: &str = " [The AI edit departs from the references' {area}: {why}]";
    /// The factor each edited control was scaled by after measuring, and the renders it took.
    pub const EDIT_DOSE: &str = " [Dose after measuring the result ({n} local renders): {doses}]";
    /// Where each area and mask stands against its target or its stated look:
    /// what is still short, past or off by a visible step, or on target.
    pub const EDIT_READING: &str = " [Where the result stands: {reading}]";
    /// The engine's own tools, brought where the AI's controls fell short.
    pub const EDIT_TOOLS: &str = " [Where the AI's controls fell short the engine added: {tools}]";
    /// What the dose left visibly short.
    pub const EDIT_SHORT: &str = " [Still short after the dose: {short}]";
    /// The instruction judge's word on the develop: the score (lowered only for a technical defect) and its critique.
    pub const EDIT_JUDGE: &str = " [Instruction check of the AI edit: {score}/100 — {critique}]";
    /// The judge's separate technical gate failed: the defect it named.
    pub const EDIT_DEFECT: &str = " [Technical check of the AI edit: {defects}]";
    /// Revision `round`'s check judged it better than the develop it revised (seen beside it): it was kept.
    pub const EDIT_REVISED: &str = " [Revision {round} of the AI edit, made with the check's findings: the check judged it better than the develop it revised ({score1}/100 → {score2}/100), and it was kept]";
    /// Revision `round`'s check did not judge it better than the develop it revised: that develop was kept.
    pub const EDIT_REVISION_NOT_KEPT: &str = " [Revision {round} of the AI edit, made with the check's findings: the check did not judge it better than the develop it revised ({score1}/100 → {score2}/100) — that develop was kept]";
    /// Revision `round` was not judged better and failed the technical check the develop it revised passed: that develop was kept, the defect named.
    pub const EDIT_REVISION_DEFECT: &str = " [Revision {round} of the AI edit, made with the check's findings: the check did not judge it better than the develop it revised ({score1}/100 → {score2}/100) and named a technical defect in it ({defects}) — that develop was kept]";
    /// Revision round `round` failed: the best develop so far was kept.
    pub const EDIT_REVISION_FAILED: &str = " [Revision {round} of the AI edit failed ({e}) — the best develop so far was kept]";
    /// The develop was not checked against the instruction (the check switched off).
    pub const EDIT_NOT_CHECKED: &str = " [The AI edit was not checked against the instruction — it is delivered as made]";
    /// The AI edit failed; the controls analysis ran instead.
    pub const EDIT_FAILED: &str = " [The AI edit failed ({e}) — the controls analysis ran instead]";
    /// The AI edit cannot run on this develop; the controls analysis ran instead.
    pub const EDIT_UNAVAILABLE: &str = " [The AI edit cannot run here ({why}) — the controls analysis ran instead]";
    /// R23-4: ONE intermediate round of the multi-round convergence loop. The
    /// terminal round keeps `JUDGE_ADOPTED` (so a single-round analysis — every
    /// default-path one — writes exactly what it wrote before this round), and
    /// each earlier adoption logs here with its number and both scores.
    pub const JUDGE_ROUND: &str =
        " [AI visual review round {round}: {score1}/100 → a guided revision \
         re-scored {score2}/100 and was adopted; still under the {target}/100 \
         target, so another round was bought]";

    // --- deep thinking mode (pipeline.rs, R23-4) -------------------------
    /// The proposer's own reading of the photograph, one sentence. Model prose
    /// rides the arg verbatim (the `{e}`/`{critique}` convention).
    pub const THINK_SCENE: &str = " [deep thinking — what it saw: {scene}]";
    pub const THINK_LOOK: &str = " [deep thinking — the look it aimed for: {look}]";
    pub const THINK_CRITIQUE: &str =
        " [deep thinking — its own critique against your strength target: {critique}]";
    /// R23-1b: the PIXEL tools the model thinks this photo needs — advice
    /// only, and named as such. No develop control can express them, so this
    /// note is the whole channel: the app never runs one on the model's say-so
    /// (several are paid and destructive — R20's "the fee is the explicit
    /// caller's decision"). `{tools}` is our own joined list of enum names +
    /// bounded model clauses.
    pub const PIXEL_TOOLS: &str =
        " [it also suggests the pixel tools (nothing was run — these are for you to \
         choose): {tools}]";

    // --- heuristic baseline (advisor/heuristic.rs) ----------------------
    pub const HEURISTIC_UNAVAILABLE: &str =
        "AI vision was unavailable ({e}), so a simple automatic exposure fix was applied instead: mean luma {mean}/255, clipped black/white {clip_b}%/{clip_w}% → exposure {ev}EV, highlights {hl}, shadows {sh}. Check the Analysis model settings.";
    pub const HEURISTIC_NO_KEY: &str =
        "No AI vision (the analysis model is not set up), so a simple automatic exposure fix was applied instead: mean luma {mean}/255, clipped black/white {clip_b}%/{clip_w}% → exposure {ev}EV, highlights {hl}, shadows {sh}. Set up the Analysis model in Settings.";

    // --- heal / retouch (retouch.rs) ------------------------------------
    pub const HEAL_DETECT_FAILED: &str =
        "AI spot-detection failed ({e}); healed the painted mask only.";
    pub const HEAL_NOTE_SEP: &str = "; ";
    /// Planned spots the engine left untouched because no donor disk of the
    /// spot's own size fits inside the frame (`HealReport::skipped`). A typed
    /// note since 2026-09-24 — it used to be a stderr line plus one
    /// hand-written sentence per surface (GUI, web page, header).
    pub const HEAL_SKIPPED_NO_DONOR: &str =
        "{n} of {planned} spot(s) left untouched — no donor area of the spot's own size fits \
         inside the frame around it";
    pub const HEAL_BUDGET: &str =
        "healed {n} of {total} painted region(s) — the rest exceeded the retouch budget \
         ({max_spots} regions / {max_bbox}x bbox / {max_disk}x \
         heal coverage) and were left UNTOUCHED; paint fewer or smaller regions";
}

/// The note keys the GLOBAL reverse-fit solve OWNS: everything
/// `fit::compose_report` and its helpers can emit, which is the whole
/// `// --- reverse fit (fit.rs)` section of [`keys`] except
/// [`keys::ZONE_ROBUST_REJECTED`] (defined there beside its global twin but
/// pushed by the zoned pass).
///
/// It exists for R33 §H, as a DENYLIST: `fit::rescore_report` regenerates
/// this family from the recipe in front of it, and everything ELSE in a
/// prior report — zones, native ranges, spatial tiles, free masks, the
/// boundary gate, the guided refiner, the local field — rides through
/// untouched. The inverse list, an allowlist of what may be carried, is a
/// list a new producer forgets to join, and five families had.
///
/// `rescore_report_carries_every_key_this_module_files_under_the_solve` pins
/// it against this file's own text, so a new key in that section fails the
/// build rather than silently teleporting into a rescored report.
pub(crate) const GLOBAL_SOLVE_KEYS: &[&str] = &[
    keys::FIT_SUMMARY_WITH_CURVE, keys::FIT_SUMMARY_NO_CURVE, keys::FIT_SUMMARY_ATMOSPHERE,
    keys::FIT_NOTE_PAIRING_PIXEL, keys::FIT_NOTE_PAIRING_CELL, keys::FIT_NOTE_MODE_MARGIN,
    keys::FIT_NOTE_WB_CELLS_REFUSED, keys::FIT_NOTE_WB_CELLS_VOUCHED,
    keys::FIT_NOTE_WB_CELLS_VOUCHED_AT_SHARE, keys::FIT_NOTE_FAR,
    keys::FIT_NOTE_SAT_PEGGED, keys::FIT_NOTE_ATMOSPHERE_SAT_PEGGED,
    keys::FIT_NOTE_ATMOSPHERE_CONFIDENCE, keys::FIT_NOTE_ATMOSPHERE_POPULATION_EVIDENCE,
    keys::FIT_NOTE_WB_CLAMPED, keys::FIT_NOTE_WB_WITHHELD_FOREIGN_HUE,
    keys::FIT_NOTE_WB_WITHHELD_ROTATION, keys::FIT_NOTE_WB_SEARCH_BOUND,
    keys::FIT_NOTE_WB_BUDGETED, keys::FIT_NOTE_SEED_SCALED,
    keys::FIT_NOTE_CAST_ADMITTED_BY_STRENGTH, keys::FIT_NOTE_CAST_ADMITTED,
    keys::FIT_NOTE_CAST_ADMITTED_FOREIGN, keys::FIT_NOTE_CAST_ADMITTED_FOREIGN_NA,
    keys::FIT_NOTE_CAST_ADMITTED_FAN, keys::FIT_NOTE_CAST_ADMITTED_FAN_NA,
    keys::FIT_NOTE_CAST_HUE_FANNED, keys::FIT_NOTE_CAST_PROJECTED,
    keys::FIT_NOTE_CAST_PROJECTED_FAN, keys::FIT_NOTE_CAST_PROJECTED_FAN_NA,
    keys::FIT_NOTE_DELIVERED_FAN, keys::FIT_NOTE_DELIVERED_FAN_UNCAUSED,
    keys::FIT_NOTE_CAST_HANDED_TO_WB, keys::FIT_NOTE_CAST_HANDED_TO_WB_NO_CURVES,
    keys::FIT_NOTE_GLOBAL_CAST, keys::FIT_NOTE_VETO_DISCLOSED, keys::FIT_NOTE_STRENGTH,
    keys::FIT_DEGENERATE, keys::FIT_NOTE_REGRESSED, keys::FIT_NOTE_SAT_REDUCED,
    keys::FIT_NOTE_TONE_WITHHELD_HARM, keys::FIT_NOTE_CURVE_WITHHELD_HARM, keys::FIT_NOTE_UNEARNED,
    keys::FIT_NOTE_REHUE_BLOCKED, keys::FIT_NOTE_CAST_REJECTED, keys::FIT_NOTE_JOINT,
    keys::FIT_NOTE_JOINT_NONE, keys::FIT_NOTE_JOINT_MISS, keys::FIT_NOTE_JOINT_REFUSED,
    keys::FIT_NOTE_JOINT_REGRESSED, keys::FIT_NOTE_EVIDENCE_CONTRADICTED,
    keys::FIT_NOTE_EVIDENCE_UNMEASURABLE, keys::FIT_NOTE_UNREPRESENTED,
    keys::FIT_NOTE_ATMOSPHERE_UNREPRESENTED, keys::FIT_NOTE_DEEP_ADOPTED,
    keys::FIT_NOTE_NOT_SAME_FRAME, keys::FIT_SUMMARY_WITH_CURVE_PAIRED,
    keys::FIT_SUMMARY_NO_CURVE_PAIRED, keys::FIT_NOTE_ROBUST_REJECTED,
    keys::FIT_NOTE_VOUCHED_CONVERGENCE, keys::FIT_NOTE_CAST_CELLS_VOUCHED,
    keys::FIT_NOTE_EVIDENCE_WITHHELD, keys::FIT_NOTE_DETAIL,
    keys::FIT_NOTE_DETAIL_WITHHELD, keys::FIT_NOTE_HSL_BANDS, keys::FIT_NOTE_HSL_BANDS_VOUCHED,
    keys::FIT_NOTE_HSL_WITHDRAWN_ERROR, keys::FIT_NOTE_HSL_WITHDRAWN_BLIND,
    keys::FIT_NOTE_COLOR_GRADE, keys::FIT_NOTE_COLOR_GRADE_HELD,
    keys::FIT_ATMOSPHERE_REFERENCE_POPULATION, keys::FIT_ATMOSPHERE_REFERENCE_UNPAIRED,
    keys::FIT_ATMOSPHERE_REFERENCE_EXCLUDED, keys::FIT_ATMOSPHERE_REFERENCE_SHARED,
    keys::FIT_ATMOSPHERE_REFERENCE_THIN, keys::FIT_ATMOSPHERE_REFERENCE_UNMEASURED,
    keys::FIT_CORRESPONDENCE, keys::FIT_CORRESPONDENCE_UNAVAILABLE,
];

/// Whether `key` belongs to the global solve's own account — see
/// [`GLOBAL_SOLVE_KEYS`]. Linear over 72 pointers on a path that runs once
/// per rescored report; a set would cost more to build than to skip.
pub(crate) fn is_global_solve_key(key: &str) -> bool {
    GLOBAL_SOLVE_KEYS.iter().any(|k| std::ptr::eq(*k, key) || *k == key)
}

/// Render ONE note's English text: substitute each `{name}` with its arg,
/// in a single pass over the TEMPLATE only (the GUI trf rule — a value that
/// happens to contain brace syntax is never reinterpreted as markup). An
/// unmatched placeholder stays visible; a bare `{` with no closer is text.
pub fn render_one(n: &Note) -> String {
    let mut out = String::with_capacity(n.key.len());
    let mut rest = n.key;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match n.args.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Render a note sequence to the English string the persisted rationale
/// carries — plain concatenation, each template owns its leading separator.
pub fn render_en(notes: &[Note]) -> String {
    notes.iter().map(render_one).collect()
}

/// Append a note to BOTH carriers at once: the English rendering onto the
/// rationale string (the persisted truth) and the typed note onto the vec
/// (the GUI's localizable copy) — one call site per fact, so the two can
/// never drift. Past [`MAX_NOTES`] the string still grows (it stays the
/// complete record) and the vec stops; the consumer-side strip rule then
/// falls back to raw English rather than rendering a partial translation.
/// Take back every note `withdrawn` selects, from the typed list and from the
/// rendered rationale (each rendered sentence once, where `push_note` put it):
/// a note describes what ships, so a step that takes a control back out takes
/// its sentence with it.
pub fn withdraw_notes(rationale: &mut String, notes: &mut Vec<Note>, withdrawn: impl Fn(&Note) -> bool) {
    notes.retain(|note| {
        if !withdrawn(note) {
            return true;
        }
        let text = render_one(note);
        if let Some(at) = rationale.find(&text) {
            rationale.replace_range(at..at + text.len(), "");
        }
        false
    });
}

pub fn push_note(rationale: &mut String, notes: &mut Vec<Note>, note: Note) {
    rationale.push_str(&render_one(&note));
    if notes.len() < MAX_NOTES {
        notes.push(note);
    } else if notes.len() == MAX_NOTES {
        // Poison pill (see MAX_NOTES): a truncated vec must never
        // strip-match the (complete) string again.
        notes.push(Note::plain(TRUNCATED_SENTINEL));
    }
}

/// Reduce an operational error to the single sanitized line safe for a
/// persisted rationale. Full diagnostics remain available to stderr/logging.
pub fn error_line(error: &anyhow::Error) -> String {
    let display = error.to_string();
    let first = display
        .lines()
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .unwrap_or("operation failed");
    // A Python traceback opens with "Traceback (most recent call last):" and
    // ends with the exception line; the exception line is the disclosure.
    let first = if first.to_ascii_lowercase().starts_with("traceback") {
        display
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("operation failed")
    } else {
        first
    };
    let mut line = sanitize_error_paths(first);
    if let Some(code) = error.chain().find_map(|cause| exit_code(&cause.to_string())) {
        let canonical = format!("exit {code}");
        if !line.contains(&canonical) {
            let suffix = format!("; {canonical}");
            let room = 160usize.saturating_sub(suffix.chars().count());
            line = format!("{}{}", truncate_chars(&line, room), suffix);
        }
    }
    truncate_chars(&line, 160)
}

fn exit_code(text: &str) -> Option<i32> {
    // ASCII lowercasing keeps every byte offset: a match in `lower` indexes
    // `text` at the same place.
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for marker in ["exited", "exit"] {
        for (offset, _) in lower.match_indices(marker) {
            // The WORD, not the substring: "exiting after 3 retries" and
            // "SystemExit" carry no exit code, and the substring test read
            // one out of both ("exits … past 4096" gave 4096).
            let end = offset + marker.len();
            let opens_word = offset == 0 || !bytes[offset - 1].is_ascii_alphanumeric();
            let closes_word = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if !opens_word || !closes_word {
                continue;
            }
            let tail: String = text[end..].chars().take(32).collect();
            for token in tail.split(|c: char| !c.is_ascii_digit() && c != '-') {
                if token.is_empty() || token == "-" {
                    continue;
                }
                if let Ok(value) = token.parse::<i32>() {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn sanitize_error_paths(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        // A drive letter OPENS a token, like the unix rule's slash: the `s:/`
        // inside `https://` is not one, and matching it there ate the URL's
        // scheme ("httpcompletions").
        let drive = chars[i].is_ascii_alphabetic()
            && chars.get(i + 1) == Some(&':')
            && matches!(chars.get(i + 2), Some('/' | '\\'))
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric());
        let unix = chars[i] == '/'
            && chars.get(i + 1).is_some_and(|c| !c.is_whitespace())
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric());
        if drive || unix {
            let start = i;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !matches!(chars[i], '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\'')
            {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            out.push_str(&path_basename(&token));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn path_basename(token: &str) -> String {
    let mut value = token.trim_end_matches(|c: char| ",.;!?".contains(c)).to_string();
    if let Some((before, suffix)) = value.rsplit_once(':')
        && !suffix.is_empty()
        && suffix.chars().all(|c| c.is_ascii_digit())
    {
        value = before.to_string();
    }
    let parts: Vec<&str> = value.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    let lower: Vec<String> = parts.iter().map(|part| part.to_ascii_lowercase()).collect();
    if let Some(index) = lower.iter().position(|part| part == "users" || part == "home")
        && parts.len() <= index + 2
    {
        return "[path]".into();
    }
    parts.last().copied().unwrap_or("[path]").into()
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R33 §H. [`GLOBAL_SOLVE_KEYS`] is the denylist `fit::rescore_report`
    /// carries a prior report through, so a key MISSING from it is a global
    /// claim that teleports, unchanged and unearned, onto a recipe someone
    /// adjusted after the solve — the exact defect R23 MED-3 cured. The list
    /// cannot be derived at run time (a key's VALUE is its English template,
    /// not its name), so it is pinned against this file's own text instead.
    #[test]
    fn rescore_report_carries_every_key_this_module_files_under_the_solve() {
        let text = crate::lf_text(include_str!("rationale.rs"));
        let section = {
            let from = text.find("    // --- reverse fit (fit.rs)").expect("the solve's section");
            let to = text.find("    // --- zoned fit (fit_zoned.rs)").expect("the next section");
            &text[from..to]
        };
        let declared: Vec<&str> = section
            .lines()
            .filter_map(|line| line.strip_prefix("    pub const "))
            .filter_map(|rest| rest.split_once(": &str"))
            .map(|(name, _)| name)
            // Filed here beside its global twin, but PUSHED by the zoned
            // pass: a producer note, and it must ride through.
            .filter(|name| *name != "ZONE_ROBUST_REJECTED")
            .collect();
        assert_eq!(
            declared.len(),
            GLOBAL_SOLVE_KEYS.len(),
            "{} key(s) in the solve's section are not in GLOBAL_SOLVE_KEYS",
            declared.len() as i64 - GLOBAL_SOLVE_KEYS.len() as i64
        );
        // …and each of them is the SAME const, matched by the value the
        // name binds, which is what the note carries at run time.
        for name in declared {
            let at = section.find(&format!("pub const {name}: &str")).expect("just found");
            let template = &section[at..];
            let head = template
                .split_once('"')
                .and_then(|(_, rest)| rest.split(['"', '\\']).next())
                .filter(|head| head.len() > 12);
            let Some(head) = head else { continue };
            assert!(
                GLOBAL_SOLVE_KEYS.iter().any(|k| k.starts_with(head)),
                "{name} is counted but its template is not in GLOBAL_SOLVE_KEYS"
            );
        }
    }

    /// The refactor moved every deterministic rationale from `format!` to a
    /// template + args. recipe.json, the XMP comment, the HTTP header, the
    /// CLI printout and the verifier prompt all carry the STRING, so its
    /// bytes must be exactly what the old `format!` produced — pinned here
    /// against the original expressions for representative producers.
    #[test]
    fn deterministic_rationale_renders_byte_identical_english_from_notes() {
        let round = 2usize;
        let e = "boom {braces} stay";
        assert_eq!(
            render_one(&Note::new(
                keys::REVISION_FAILED,
                vec![("round", round.to_string()), ("e", e.to_string())],
            )),
            format!(" [revision round {round} failed ({e}) — keeping the previous verified proposal]"),
        );
        let (err_before, err_after) = (0.2013_f32, 0.0567_f32);
        assert_eq!(
            render_one(&Note::new(
                keys::FIT_SUMMARY_NO_CURVE,
                vec![
                    ("err_before", format!("{err_before:.3}")),
                    ("err_after", format!("{err_after:.3}")),
                ],
            )),
            format!(
                "Reverse-fit from a target rendition (statistical match; the target is not \
                 pixel-aligned, so local masks and per-band hue rotation are not recovered): luma-CDF \
                 → tone sliders {}, chroma → saturation, per-band colour mixer, per-channel cast \
                 curves. Residual look error {err_before:.3} → {err_after:.3}.",
                "(no residual curve)",
            ),
        );
        let (s_share, t_share) = (0.075_f32, 0.226_f32);
        assert_eq!(
            render_one(&Note::new(
                keys::ZONE_SHARE_MISMATCH,
                vec![
                    ("label", "sky".to_string()),
                    ("s", format!("{:.0}", s_share * 100.0)),
                    ("t", format!("{:.0}", t_share * 100.0)),
                ],
            )),
            format!(
                " Note: the {} zone covers {:.0}% of the source frame \
                 but {:.0}% of the target's — the compositions differ, so the \
                 overall distribution residual stays where the global fit \
                 left it.",
                "sky",
                s_share * 100.0,
                t_share * 100.0,
            ),
        );
        assert_eq!(
            render_one(&Note::plain(keys::MASKS_NOT_PRESERVED)),
            "\n⚠ the response did not preserve mask identities (a mask was renamed or \
             duplicated) — your masks were kept unchanged and the model's mask edits were \
             discarded",
        );
    }

    /// The substitution is single-pass over the template: values carrying
    /// brace syntax are inserted verbatim, an unknown placeholder stays
    /// visible, and a bare `{` is plain text (the GUI trf contract).
    #[test]
    fn note_rendering_is_single_pass_and_total() {
        let n = Note::new(
            keys::REVISION_FAILED,
            vec![("round", "1".into()), ("e", "err with {round} inside".into())],
        );
        let s = render_one(&n);
        assert!(s.contains("(err with {round} inside)"), "{s}");
        assert!(!s.contains("(err with 1 inside)"), "value braces must not re-expand: {s}");

        let missing = Note::new(keys::REVISION_FAILED, vec![("round", "1".into())]);
        assert!(render_one(&missing).contains("({e})"), "unmatched placeholder stays visible");

        let both = render_en(&[Note::plain(keys::FIT_NOTE_SAT_PEGGED), Note::plain(keys::FIT_NOTE_REHUE_BLOCKED)]);
        assert!(both.starts_with(" Saturation demand"));
        assert!(both.contains("cap (±60). Colour-cast curves"), "plain concatenation: {both}");
    }

    #[test]
    fn sidecar_failure_disclosure_has_no_traceback_or_home_path() {
        let error = anyhow::anyhow!("model sidecar exited Some(7)")
            .context("sidecar failed at C:\\Users\\alice\\Pictures\\run.py:17\nTraceback (most recent call last):\n  /home/alice/run.py");
        let safe = error_line(&error);
        assert!(!safe.contains("Traceback"), "{safe}");
        assert!(!safe.contains("alice"), "{safe}");
        assert!(!safe.contains("Users") && !safe.contains("home"), "{safe}");
        assert!(safe.contains("run.py") && safe.contains("exit 7"), "{safe}");
        assert!(safe.chars().count() <= 160, "{} chars", safe.chars().count());
        let unix = error_line(&anyhow::anyhow!("failed at /home/alice/run.py"));
        let traceback = error_line(&anyhow::anyhow!(
            r#"Traceback (most recent call last):
  File "/home/alice/run.py", line 3, in <module>
ValueError: boom at C:\Users\alice\x.py"#
        ));
        assert!(traceback.starts_with("ValueError: boom"), "{traceback}");
        assert!(!traceback.contains("Traceback") && !traceback.contains("alice"), "{traceback}");
        assert!(unix.contains("run.py") && !unix.contains("/home") && !unix.contains("alice"), "{unix}");
        assert!(error_line(&anyhow::anyhow!("sidecar exited with code 9")).contains("exit 9"));
        let long = anyhow::anyhow!("worker exited Some(12)").context("x".repeat(300));
        let long = error_line(&long);
        assert!(long.chars().count() <= 160 && long.ends_with("; exit 12"), "{long}");

        for key in [
            keys::FIT_CORRESPONDENCE_UNAVAILABLE,
            keys::ZONED_UNAVAILABLE,
            keys::REVISION_FAILED,
            keys::REVISION_VERIFY_FAILED,
            keys::VERIFY_FAILED,
            keys::ANALYSIS_FRAME_FELL_BACK,
            keys::STYLE_UNAVAILABLE,
            keys::STYLE_REF_IMAGE_FAILED,
            keys::JUDGE_ROUND_FAILED,
            keys::JUDGE_REJUDGE_FAILED,
            keys::JUDGE_UNAVAILABLE,
            keys::HEURISTIC_UNAVAILABLE,
            keys::HEAL_DETECT_FAILED,
        ] {
            let rendered = render_one(&Note::new(
                key,
                vec![
                    ("round", "1".into()),
                    ("score", "70".into()),
                    ("critique", "test".into()),
                    ("mean", "100".into()),
                    ("clip_b", "0".into()),
                    ("clip_w", "0".into()),
                    ("ev", "0".into()),
                    ("hl", "0".into()),
                    ("sh", "0".into()),
                    ("e", safe.clone()),
                ],
            ));
            assert!(!rendered.contains("Traceback"), "{key}: {rendered}");
            assert!(!rendered.contains("alice"), "{key}: {rendered}");
            assert!(!rendered.contains("C:\\Users") && !rendered.contains("/home/"), "{key}: {rendered}");
        }
    }

    /// F3 (2026-09-24 audit). The drive-letter rule matched the `s:/` INSIDE
    /// `https://` and collapsed a URL to its last segment glued onto `http`
    /// ("httpcompletions"). A drive letter opens a token; nothing spells one
    /// mid-word.
    #[test]
    fn a_url_scheme_is_not_a_drive_letter() {
        let line = error_line(&anyhow::anyhow!(
            "POST https://api.example.test/v1/chat/completions: 429 Too Many Requests"
        ));
        assert!(line.starts_with("POST https:"), "{line}");
        assert!(!line.contains("httpcompletions"), "{line}");
        // A real drive letter still collapses wherever the sentence puts it.
        let win = error_line(&anyhow::anyhow!("failed at C:\\Users\\alice\\x.py and (D:/tmp/y.py)"));
        assert!(!win.contains("alice") && !win.contains("Users") && !win.contains("tmp"), "{win}");
        assert!(win.contains("x.py") && win.contains("(y.py)"), "{win}");
    }

    /// F7 (2026-09-24 audit). `exit_code` matched "exit" as a SUBSTRING, so
    /// "exiting after 3 retries" put "; exit 3" on the disclosure line and
    /// "exits every frame past 4096" read an exit code of 4096. The marker
    /// is a word.
    #[test]
    fn exit_codes_are_read_from_the_word_exit_and_not_from_inside_other_words() {
        assert_eq!(exit_code("worker exited Some(12)"), Some(12));
        assert_eq!(exit_code("sidecar exited with code 9"), Some(9));
        assert_eq!(exit_code("sys.exit(1) was called"), Some(1));
        assert_eq!(exit_code("Exit code: 3"), Some(3));
        assert_eq!(exit_code("exit_code=-1"), Some(-1));
        assert_eq!(exit_code("exiting after 3 retries"), None);
        assert_eq!(exit_code("the model exits every frame past 4096"), None);
        assert_eq!(exit_code("SystemExit raised by 2 workers"), None);
        let line = error_line(&anyhow::anyhow!("exiting after 3 retries"));
        assert!(!line.contains("exit 3"), "{line}");
    }

    /// push_note keeps string and vec in lockstep, and the vec stops at the
    /// bound while the string keeps the complete record.
    #[test]
    fn push_note_binds_the_string_and_the_vec_together() {
        let mut r = String::new();
        let mut v = Vec::new();
        for _ in 0..(MAX_NOTES + 3) {
            push_note(&mut r, &mut v, Note::plain(keys::FIT_NOTE_SAT_PEGGED));
        }
        assert_eq!(v.len(), MAX_NOTES + 1, "the bounded vec plus ONE poison pill");
        assert_eq!(v.last().unwrap().key, TRUNCATED_SENTINEL);
        assert_eq!(
            r.len(),
            keys::FIT_NOTE_SAT_PEGGED.len() * (MAX_NOTES + 3),
            "the string keeps the complete record"
        );
        // Codex AL F7: with REPEATED notes the retained 64 renderings match
        // the string's tail byte-for-byte — without the pill the consumer
        // would localize a truncated subset and present the overflow as
        // prose. The pill renders to text the string cannot contain, so the
        // strip misses and the raw-English fallback engages.
        assert!(
            !r.ends_with(render_en(&v).as_str()),
            "a truncated vec must never strip-match its string"
        );
        // Below the bound the two carriers are byte-lockstep — the suffix
        // rule that consumers strip on.
        let mut r2 = String::from("model prose.");
        let mut v2 = Vec::new();
        push_note(&mut r2, &mut v2, Note::plain(keys::FIT_NOTE_SAT_PEGGED));
        push_note(&mut r2, &mut v2, Note::plain(keys::FIT_NOTE_REHUE_BLOCKED));
        assert_eq!(r2.strip_suffix(render_en(&v2).as_str()), Some("model prose."));
    }
}
