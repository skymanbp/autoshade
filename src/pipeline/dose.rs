//! The DOSE loop: the edits rendered, each touched area and mask measured,
//! and each edited control scaled until the result reaches the look stated
//! for it — locally, without another model call.
//!
//! A GOAL is a region (a base area, or a mask's coverage), what it measured
//! at the start, and the look it should reach: the references' target, or the
//! look the model stated. A goal's READING is what it still VISIBLY misses,
//! in the eleven numbers an area is measured in (L* at five anchors, (a*, b*)
//! in three tonal bands): each number one visible step
//! ([`GOAL_MIN_DISTANCE`]) or more from its stated value, short of it in the
//! way asked, past it, or off it (a number the look leaves alone, moved);
//! with nothing left beyond one step the goal is ON TARGET. The share of the
//! start-to-goal distance closed ([`progress`]) rides along as a secondary
//! figure and decides nothing.
//!
//! Every KNOB — each control an edit changed, each tool the engine brought
//! (`edit_apply::MASK_TOOLS`) — has its own factor, and the factors are solved
//! together (bounded, damped Gauss-Newton): the response of every goal's
//! eleven numbers to each knob is measured by rendering that knob a step
//! further, the least-squares step toward all the goals is taken within each
//! knob's bounds, and a step that reads worse is halved. So one global edit
//! that darkens the sky and the ground alike is set where the two goals'
//! misses balance, and a second knob that moves them differently (the
//! highlights against the shadows, a warm temperature against a cool grade)
//! carries the rest — one factor for a whole group could only scale the
//! model's mix, never change it. A reply's knob never falls below what the
//! reply answered (`edit_apply::KNOB_MIN`): one the response says moves its
//! goals the wrong way stays there; one held by its control's range (a
//! saturation slider at 100) stops responding and the others take over.
//! Untouched controls never move: only the knobs' own deltas scale
//! (`edit_apply::Applied::dosed`).

use anyhow::Result;
use image::DynamicImage;

use super::edit_apply::{Applied, GroupKind};
use crate::advisor::control_kind::{kind_of, kind_of_number};
use crate::advisor::look::{self, AreaLook, AreaStatement};
use crate::recipe::EditRecipe;

/// The long edge the dose loop renders and measures at. The probes of the
/// stated-look rounds measured places and rings at 640 px (2026-11-22) and
/// read the same numbers as at 1024 to a tenth of a ΔE; every knob's response
/// is one render, so the smaller frame keeps a solve of a dozen knobs to
/// seconds.
pub const DOSE_EDGE: u32 = 640;

/// The safety bound on Gauss-Newton rounds per solve (each: one render per
/// free knob for the response, up to three for the step). A solve ends when
/// no gain worth one visible step is left — every goal on target — or a round
/// gains nothing; the bound only keeps a pathological one finite: the rounds the trust region ([`TRUST`]) needs to carry a
/// reply's knob across its whole range
/// ([`KNOB_MIN`](super::edit_apply::KNOB_MIN) to
/// [`KNOB_MAX`](super::edit_apply::KNOB_MAX)), twice — there and back. A
/// fixed four rounds stopped the fogged lake of 2026-11-24 with its mean miss
/// still falling and its goals left past their marks.
pub const DOSE_ROUNDS: usize = 2 * (((super::edit_apply::KNOB_MAX - super::edit_apply::KNOB_MIN) as f64 / TRUST) as usize + 1);

/// ONE VISIBLE STEP (CIELAB, L* or a*/b*): the one unit every decision of
/// the dose reads. A goal nearer its start than this (Euclidean, over the
/// eleven numbers) asks for no change worth dosing: a judge cannot see it.
/// A number of a goal whose miss is under it is on its look ([`misses`]); a
/// goal with no number beyond it is on target, and a solve whose goals all
/// are has no gain worth a step left; no step may leave a goal farther from
/// its look than it stood where the stage started by this much (the
/// progress guard); a goal not on target gets the engine's tools.
pub const GOAL_MIN_DISTANCE: f32 = 2.0;

/// The Levenberg damping on each knob's own response: a knob that barely
/// moves the goals is not sent far on the strength of a linear guess. The
/// road replay of 2026-11-22 had a first step, at 0.1, send fifteen of twenty
/// knobs to an end of their range at once (highlights, shadows and blacks to
/// x4, the reply's grade, curve and saturation to x0.25).
pub const DAMPING: f64 = 0.5;

/// How far one round may move a reply's knob (in its factor) and a tool (in
/// units), so the dose finishes the reply's mix rather than replacing it in
/// one leap.
pub const TRUST: f64 = 0.5;
pub const TRUST_TOOL: f64 = 3.0;

/// A reply's knob is pulled toward the reply's own value (factor 1) at this
/// share of its own response's energy: it moves away only as far as that
/// pays for itself in the goals — the dose keeps the model's mix and scales
/// it, and a knob goes to an end of its range only when the goals need it
/// there.
pub const MODEL_RIDGE: f64 = 0.25;

/// The cost of an engine tool's distance from 0, per unit squared, against
/// the squared misses (ΔE²) of the goals' numbers: the engine adds the least
/// change that gets a region there and leaves a tool that buys little at 0.
/// A tool five units out (50 on a slider) costs what a 10-ΔE miss in one of
/// a goal's eleven numbers does.
pub const TOOL_RIDGE: f64 = 4.0;

/// The clipping guard: a dose may not leave more than this share of a
/// region's detail lost to clipping ([`CLIP_BLACK`], [`CLIP_WHITE`]) beyond
/// what the model's own edits lost there. One percent of a region at 640 px
/// is a few specular points; a blown slab is many times that. A pixel already
/// at that end in the start of this edit, or inside a region whose look asks
/// for that end, loses nothing ([`clip_exempt`]).
pub const CLIP_GROWTH_MAX: f32 = 0.01;

/// L* at or under this is clipped black: no detail is left there.
pub const CLIP_BLACK: f32 = 1.0;

/// L* at or over this is clipped white.
pub const CLIP_WHITE: f32 = 99.0;

/// The halo guard: the mean CIE76 change a mask's edits make in the ring
/// just outside it (2-6 % of the frame width beyond its half-coverage
/// contour, where its coverage is under 2 %). Measured on the cafe frame of
/// 2026-11-22: the reverse fit's colour field left a visible magenta halo of
/// 1.95 in that ring around the sign, and a mask-confined edit read 0.02.
pub const HALO_RING_DE_MAX: f32 = 1.0;

/// The spill guard: a reply's mask whose selection is confined by a RANGE
/// (luminance or colour) reads the developed pixels, so a dose of the global
/// controls changes WHICH pixels it selects — the canyon dump of 2026-11-22:
/// the global exposure dosed from -0.6 to -1.2 EV let the far mesas' range
/// (luminance under 0.55) take in the pale haze above them, and the mesas'
/// warm tint painted it as an orange slab. A step may not grow such a mask's
/// selection by more than this share of what it selected as answered.
pub const SPILL_MAX: f32 = 0.1;

/// What the guards read besides the goals.
pub struct Guards<'a> {
    /// The pixels each group acts on (the whole frame for the globals, a
    /// mask's coverage), for the clipping guard.
    pub weights: &'a [Vec<f32>],
    /// Each reply mask confined by a range: its group and its selection as
    /// answered.
    pub ranged: &'a [(usize, Vec<f32>)],
    /// A ranged group's selection under a recipe.
    pub select: &'a dyn Fn(usize, &EditRecipe) -> Vec<f32>,
}

impl<'a> Guards<'a> {
    /// No ranged masks: the clipping guard alone.
    #[cfg(test)]
    pub fn plain(weights: &'a [Vec<f32>]) -> Self {
        Guards { weights, ranged: &[], select: &|_, _| Vec::new() }
    }
}

/// How much `now` selects beyond `answered`, as a share of `answered`.
fn spill(answered: &[f32], now: &[f32]) -> f32 {
    let base: f32 = answered.iter().sum();
    let grown: f32 = answered.iter().zip(now).map(|(a, n)| (n - a).max(0.0)).sum();
    if base > 0.0 { grown / base } else if grown > 0.0 { f32::INFINITY } else { 0.0 }
}

/// The seam guard: where the picture itself has no edge across a mask's
/// boundary (the two sides differ by less than [`SEAM_SMOOTH`] there), the
/// mask's own edit may not differ between the two sides — a hundredth of the
/// frame's width apart — by more than this (CIE76). A segmenter's sky cut
/// runs through featureless haze; the canyon of 2026-11-23 darkened the sky
/// inside it by about 30 L* more than the haze below, and a hard navy line
/// stood above the horizon where the photograph has none. A real edge hides a
/// step (a red sign against the sky), so only the smooth crossings count; a
/// cut feathered across them (`edit_feather`) passes, and only a mask whose
/// edit still steps there is held.
pub const SEAM_MAX: f32 = 6.0;

/// The step (CIE76, between the mean of the two sides of a crossing, in the
/// picture without the mask's edit) under which a crossing has no edge.
pub const SEAM_SMOOTH: f32 = 4.0;

/// A line in the photograph across a crossing: the 95th percentile of the
/// L* range over a ring-wide window. The canyon's haze reads 6 to 14, a
/// sign's rim, a pole's side and a mountain's ridge 20 to 64 (2026-11-23).
pub const SEAM_EDGE: f32 = 17.0;

/// Does an engine tool (`key`) answer number `j` of its goal (0..5 the L*
/// anchors, 5..11 the bands' a* b*)? A tool answers the numbers of its own
/// kind (`advisor::control_kind`: a tone tool the L* anchors, a colour tool
/// the a* b*). What belongs to the reply is read per CONTROL: a control the
/// reply set is dosed through its own factor and is never a tool
/// (`edit_apply::Applied::add_tools`), so no tool reverses the reply on the
/// same control; every control it left unset is the engine's to use toward
/// the stated numbers — the people of 2026-11-24, stated mids up and L95 +3,
/// had their exposure cut to x0.79 because the lift raised L95 by 11 and
/// nothing could hold the highlights apart. Where a stated number opposes the
/// reply's own controls, round 17's check drops it before the dose.
pub fn tool_answers(key: &str, j: usize) -> bool {
    kind_of(key) == Some(kind_of_number(j))
}


/// A number the reply's own controls moved by at least this much (L* or a*
/// b*, one anchor or band) has a direction the engine's tools keep.
pub const OWN_MIN: f32 = 0.5;

/// Where a goal comes from — named in the reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The references' measured areas, mixed with the start by the strength.
    References,
    /// The look the model stated for it.
    Stated,
}

/// One region the dose measures, and the look it should reach.
#[derive(Debug, Clone)]
pub struct Goal {
    /// "sky", or a mask's name.
    pub label: String,
    pub source: Source,
    /// The group of edits responsible for it (`usize::MAX`: none — the
    /// globals were not edited).
    pub group: usize,
    pub weight: Vec<f32>,
    pub start: AreaLook,
    pub goal: AreaStatement,
    /// Per number (0..5 the L* anchors, 5..11 the bands' a* b*): it LEFT the
    /// look — the stating group's own edits move it the other way
    /// (`edit::against_own`) — and is neither dosed nor read ([`seen`]).
    pub left: [bool; 11],
    /// Per number: where the reply's edits AS ANSWERED already carry it past
    /// its stated value, away from the start, the value they carry it to
    /// ([`stand_past`]). The dose aims there ([`aim`]): the controls stand —
    /// no knob is cut for it and no tool undoes them; the reading still
    /// compares it with the stated value and says "past it", for the judge
    /// and the revision. `None`: the dose aims at the stated value.
    pub stand: [Option<f32>; 11],
}

/// Where the dose aims goal `g`: its stated look, each number the edits as
/// answered carried past it ([`Goal::stand`]) where they carried it.
pub fn aim(g: &Goal) -> AreaStatement {
    let mut out = g.goal;
    for (k, v) in g.stand.iter().enumerate() {
        if let Some(v) = *v {
            if k < 5 {
                out.l[k] = v;
            } else {
                out.ab[(k - 5) / 2][(k - 5) % 2] = v;
            }
        }
    }
    out
}

/// Mark each number of `g` that the reply's edits as answered (`answered`,
/// measured over the goal's region) carry past its stated value — a number
/// the look moves by [`OWN_MIN`] or more, the edits beyond it, away from the
/// start — as standing there ([`Goal::stand`]). The model edits the controls,
/// the engine adds force: the overcast photograph of 2026-11-25 had its
/// contrast, highlights, shadows, blacks and saturation cut, nine of them to
/// a quarter, because the look's numbers sat within a point or two of the
/// start, and ended "barely changed". A number that left the look stays out.
pub fn stand_past(g: &mut Goal, answered: &AreaLook) {
    let (s, t, a) = (vector(&g.start), stated(&g.goal), vector(answered));
    for k in (0..11).filter(|&k| !g.left[k]) {
        g.stand[k] = ((t[k] - s[k]).abs() >= OWN_MIN && (a[k] - t[k]) * (t[k] - s[k]) > 0.0).then_some(a[k]);
    }
}

/// `a` as the goal reads it: each number that left the look ([`Goal::left`])
/// set to the stated value, so it closes no distance, misses nothing and
/// asks no knob to move.
pub fn seen(g: &Goal, a: &AreaLook) -> AreaLook {
    let mut out = *a;
    for k in (0..11).filter(|&k| g.left[k]) {
        if k < 5 {
            out.l[k] = g.goal.l[k];
        } else {
            out.ab[(k - 5) / 2][(k - 5) % 2] = g.goal.ab[(k - 5) / 2][(k - 5) % 2];
        }
    }
    out
}

/// Which side of its stated value a number a goal still visibly misses
/// stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Not yet there in the way asked (or moved the other way).
    Short,
    /// Carried beyond it, away from the start.
    Past,
    /// A number the look leaves alone (moved by less than [`OWN_MIN`]), moved.
    Off,
}

/// One number (0..5 the L* anchors, 5..11 the bands' a* b*) a goal still
/// misses by one visible step or more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Miss {
    pub number: usize,
    pub side: Side,
    /// The stated value minus the measured one.
    pub by: f32,
}

impl Miss {
    /// "midtones 3 L* brighter", "shadow colour 4 b* toward yellow" (short);
    /// "white point 9 L* too bright", "midtone colour 5 a* too magenta" (past
    /// or off) — the point named as the check's hint names it.
    pub fn words(&self) -> String {
        let k = self.number;
        let point = crate::advisor::HINT_POINTS[if k < 5 { k } else { 5 + (k - 5) / 2 }];
        let (unit, up, down, too_up, too_down) = match k {
            0..5 => ("L*", "brighter", "darker", "bright", "dark"),
            _ if (k - 5).is_multiple_of(2) => ("a*", "toward magenta", "toward green", "magenta", "green"),
            _ => ("b*", "toward yellow", "toward blue", "yellow", "blue"),
        };
        let amount = self.by.abs();
        match self.side {
            Side::Short => format!("{point} {amount:.0} {unit} {}", if self.by > 0.0 { up } else { down }),
            Side::Past | Side::Off => format!("{point} {amount:.0} {unit} too {}", if self.by < 0.0 { too_up } else { too_down }),
        }
    }
}

/// The numbers `now` misses `goal` by one visible step ([`GOAL_MIN_DISTANCE`])
/// or more, each with its side: a number the goal moves by [`OWN_MIN`] or
/// more from `start` is SHORT until it gets there and PAST beyond it; one it
/// leaves alone is OFF when it moved.
pub fn misses(start: &AreaLook, now: &AreaLook, goal: &AreaStatement) -> Vec<Miss> {
    let (s, n, g) = (vector(start), vector(now), stated(goal));
    (0..11)
        .filter(|&k| (g[k] - n[k]).abs() >= GOAL_MIN_DISTANCE)
        .map(|k| {
            let side = if (g[k] - s[k]).abs() < OWN_MIN {
                Side::Off
            } else if (n[k] - g[k]) * (g[k] - s[k]) > 0.0 {
                Side::Past
            } else {
                Side::Short
            };
            Miss { number: k, side, by: g[k] - n[k] }
        })
        .collect()
}

/// One goal's reading in the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub label: String,
    pub source: Source,
    /// The share of the start-to-goal distance closed ([`progress`]): a
    /// secondary figure, deciding nothing.
    pub progress: f32,
    /// What it still visibly misses ([`misses`]); empty: on target.
    pub misses: Vec<Miss>,
}

impl Reading {
    /// No number left beyond one visible step.
    pub fn on_target(&self) -> bool {
        self.misses.is_empty()
    }

    /// The numbers still short of the look in the way asked.
    pub fn short(&self) -> Vec<&Miss> {
        self.misses.iter().filter(|m| m.side == Side::Short).collect()
    }

    /// "people against its stated look: still short: midtones 3 L* brighter;
    /// past it: white point 9 L* too bright (53% of the distance closed)";
    /// "sky against the references' sky: on target, within one visible step
    /// (91% of the distance closed)".
    pub fn line(&self) -> String {
        let to = match self.source {
            Source::References => format!("the references' {}", self.label),
            Source::Stated => "its stated look".to_string(),
        };
        let share = if self.progress < 0.0 { "farther from it than the start".to_string() } else { format!("{:.0}% of the distance closed", self.progress * 100.0) };
        if self.on_target() {
            return format!("{} against {to}: on target, within one visible step ({share})", self.label);
        }
        let parts: Vec<String> = [(Side::Short, "still short"), (Side::Past, "past it"), (Side::Off, "off it")]
            .into_iter()
            .filter_map(|(side, name)| {
                let list: Vec<String> = self.misses.iter().filter(|m| m.side == side).map(Miss::words).collect();
                (!list.is_empty()).then(|| format!("{name}: {}", list.join(", ")))
            })
            .collect();
        format!("{} against {to}: {} ({share})", self.label, parts.join("; "))
    }
}

/// Which knobs one solve may move, from where.
pub struct Stage {
    /// Per knob: may this solve move it?
    pub free: Vec<bool>,
    /// The factors it starts from.
    pub from: Vec<f32>,
    /// Per group: the clipped share allowed (a later stage keeps the first's
    /// allowance, so stages cannot compound it). `None`: read at `from`.
    pub allowance: Option<Vec<f32>>,
}

impl Stage {
    /// The reply's own knobs, from the edits as given.
    pub fn own(applied: &Applied) -> Self {
        Stage { free: applied.knobs().iter().map(|k| !k.tool).collect(), from: applied.initial(), allowance: None }
    }
}

/// What the loop settled on.
#[derive(Debug, Clone)]
pub struct Dosed {
    pub recipe: EditRecipe,
    /// One factor per knob (`Applied::knobs`).
    pub factors: Vec<f32>,
    pub readings: Vec<Reading>,
    /// Renders made (the first included).
    pub renders: usize,
    /// KNOBS a guard held where they were, and which guard.
    pub held: Vec<(usize, &'static str)>,
    /// Per goal: a number still one visible step or more from where the
    /// dose aims it ([`aim`]) — the goals the engine's tools are brought for.
    pub open: Vec<bool>,
    /// Per group: the share of its detail the clipping may take ([`lost_share`]).
    pub allowance: Vec<f32>,
}

fn vector(a: &AreaLook) -> [f32; 11] {
    [a.l[0], a.l[1], a.l[2], a.l[3], a.l[4], a.ab[0][0], a.ab[0][1], a.ab[1][0], a.ab[1][1], a.ab[2][0], a.ab[2][1]]
}

fn stated(s: &AreaStatement) -> [f32; 11] {
    [s.l[0], s.l[1], s.l[2], s.l[3], s.l[4], s.ab[0][0], s.ab[0][1], s.ab[1][0], s.ab[1][1], s.ab[2][0], s.ab[2][1]]
}

/// A share of an area's weight the reply's stated masks cover at which they,
/// not the area's own goal, govern it ([`masks_govern`]).
pub const GOVERNED_SHARE: f32 = 0.5;

/// The area goals `areas` without those whose weight the stated masks'
/// goals (`masks`) cover by at least
/// [`GOVERNED_SHARE`]: the model stated a look for the whole sky and others
/// for the masks inside it, and the two pulled against each other (the cafe
/// of 2026-11-23: the subject's look held the red panel at 49 %; the adjust
/// of the sky took the clouds' mask from 109 % back to 64 %). The most
/// specific look governs a region.
///
/// An area the masks cover less than that is read over the REST of it — its
/// weight without the masks' coverage, its start measured again there — so
/// a mask's own change is not counted to the area it sits in (the road's
/// adjust of 2026-11-23 read the ground at 208 % of a look stated as "left
/// as it is": the darkened mountains inside it were the whole of the move).
/// Its goal there is the start measured again plus the CHANGE the model
/// stated (its look minus the start the request showed it), number by
/// number ([`rebased`]): never its absolute look laid on a different region
/// (round 20: a snowy subject asked +27 L* at its L75 where the model had
/// stated +6, the snow mask's own lift).
///
/// Only a mask no wider than the area ([`WIDER_THAN_AREA`]) governs it: a
/// wider one is the less specific region, and the area keeps its pixels
/// from it ([`areas_govern`]).
///
/// An area whose stated look IS a mask's (every number within half a unit)
/// is that mask's statement repeated, and leaves: the city street's adjust
/// stated one warm look for the subject and for the brick building inside
/// it, the subject reached 108 % on the pixels around the building, and
/// the overshoot guard held the building at 65 % (2026-11-23).
pub fn masks_govern(areas: Vec<Goal>, masks: &[Goal], start_lab: &[[f32; 3]]) -> Vec<Goal> {
    let repeated = |a: &Goal| masks.iter().any(|m| stated(&m.goal).iter().zip(stated(&a.goal)).all(|(x, y)| (x - y).abs() <= 0.5));
    areas
        .into_iter()
        .filter(|a| !repeated(a))
        .filter_map(|a| {
            let masks: Vec<&Goal> = masks.iter().filter(|m| !wider(m, &a)).collect();
            let free: Vec<f32> = a.weight.iter().enumerate().map(|(i, w)| w * (1.0 - masks.iter().map(|m| m.weight[i]).fold(0.0f32, f32::max))).collect();
            let total: f32 = a.weight.iter().sum();
            let rest: f32 = free.iter().sum();
            if total <= 0.0 || rest / total <= 1.0 - GOVERNED_SHARE {
                return None;
            }
            let a = if masks.is_empty() { a } else { rebased(a, free, start_lab) };
            (distance(&a.start, &a.goal) >= GOAL_MIN_DISTANCE).then_some(a)
        })
        .collect()
}

/// `g` read over `free` (a part of its region): its start measured again
/// there, and its goal that start plus the change it states from the start
/// it was stated against, number by number (`edit::changed`: L* within
/// 0..100 and non-decreasing).
fn rebased(mut g: Goal, free: Vec<f32>, start_lab: &[[f32; 3]]) -> Goal {
    let start = look::measure(start_lab, &free);
    let (s, t) = (vector(&g.start), stated(&g.goal));
    let d = AreaStatement { l: std::array::from_fn(|k| t[k] - s[k]), ab: std::array::from_fn(|b| std::array::from_fn(|c| t[5 + 2 * b + c] - s[5 + 2 * b + c])) };
    g.goal = super::edit::changed(&start, &d);
    g.start = start;
    g.weight = free;
    g
}

/// How much wider (in total weight) than an area a mask goal must be for
/// the AREA to govern the pixels they share ([`areas_govern`]).
pub const WIDER_THAN_AREA: f32 = 1.25;

/// Is mask goal `m` wider than area goal `a` ([`WIDER_THAN_AREA`])?
fn wider(m: &Goal, a: &Goal) -> bool {
    m.weight.iter().sum::<f32>() > WIDER_THAN_AREA * a.weight.iter().sum::<f32>()
}

/// The mask goals `masks`, each read without the pixels of every area goal
/// (`areas`) it is wider than: the area is the more specific region, and
/// its own stated look governs it. The road of 2026-11-23: a "golden grass"
/// gradient over the whole lower frame took in the road the reply stated
/// as near grey; half its coverage was road whose colour barely moves, and
/// the dose drove the grass to b* 45 (the owner's finish 31) to bring the
/// mean of grass and road to the grass's look, and warmed the road. Its goal
/// there is its stated change laid on the start measured again ([`rebased`]).
/// A goal left with too little to read, or asking for nothing there, leaves.
pub fn areas_govern(masks: Vec<Goal>, areas: &[Goal], start_lab: &[[f32; 3]]) -> Vec<Goal> {
    masks
        .into_iter()
        .filter_map(|m| {
            let over: Vec<&Goal> = areas.iter().filter(|a| wider(&m, a)).collect();
            if over.is_empty() {
                return Some(m);
            }
            let free: Vec<f32> = m.weight.iter().enumerate().map(|(i, w)| w * (1.0 - over.iter().map(|a| a.weight[i]).fold(0.0f32, f32::max))).collect();
            if free.iter().sum::<f32>() <= 0.0 {
                return None;
            }
            let m = rebased(m, free, start_lab);
            (m.start.share > 0.0 && distance(&m.start, &m.goal) >= GOAL_MIN_DISTANCE).then_some(m)
        })
        .collect()
}

/// How far `now` got from `start` toward `goal`: the share of the distance
/// between them it closed, over the eleven numbers the solve minimises — 1 on
/// the look, 0 as far from it as the start, below 0 farther. The projection
/// on the start-to-goal line this replaces counted going past the look in
/// one number as progress and let a drift in another cancel out of it: the
/// bridge's revision of 2026-11-24 read 96 % with its midtones lifted half as
/// far again as stated, its black point raised and its shadows turned blue —
/// farther from its own stated look than the start.
pub fn progress(start: &AreaLook, now: &AreaLook, goal: &AreaStatement) -> f32 {
    let (s, n, g) = (vector(start), vector(now), stated(goal));
    let way = (0..11).map(|k| f64::from(g[k] - s[k]).powi(2)).sum::<f64>().sqrt();
    let left = (0..11).map(|k| f64::from(g[k] - n[k]).powi(2)).sum::<f64>().sqrt();
    if way <= 0.0 {
        if left <= 0.0 { 1.0 } else { 0.0 }
    } else {
        (1.0 - left / way) as f32
    }
}

/// The miss of `now` in the numbers `goal` asks to move (by [`OWN_MIN`] or
/// more from `start`), split by side, each as a share of the way: (BEHIND —
/// the distance those that have not got there still lack; PAST — the
/// distance those that went beyond the stated number, away from the start,
/// went too far). A number the goal leaves alone counts in neither: a drift
/// there is a miss of the reading, not a side.
pub fn sides(start: &AreaLook, now: &AreaLook, goal: &AreaStatement) -> (f32, f32) {
    let (s, n, g) = (vector(start), vector(now), stated(goal));
    let way = (0..11).map(|k| (g[k] - s[k]).powi(2)).sum::<f32>().sqrt();
    if way <= 0.0 {
        return (0.0, 0.0);
    }
    let (mut behind, mut past) = (0.0f32, 0.0f32);
    for k in (0..11).filter(|&k| (g[k] - s[k]).abs() >= OWN_MIN) {
        let miss = (n[k] - g[k]).powi(2);
        if (n[k] - g[k]) * (g[k] - s[k]) > 0.0 { past += miss } else { behind += miss }
    }
    (behind.sqrt() / way, past.sqrt() / way)
}

/// The distance from a start to its goal (does the goal ask for anything?).
pub fn distance(start: &AreaLook, goal: &AreaStatement) -> f32 {
    let (s, g) = (vector(start), stated(goal));
    s.iter().zip(&g).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

/// Per end (0 black, 1 white) and pixel, how far a clip there is NOT detail
/// lost, 0..1: the pixel was at that end in the start of this edit (`start_lab`),
/// or it lies in a goal whose look asks for that end — its black point (its
/// white point) within one visible step ([`GOAL_MIN_DISTANCE`]) of the clip,
/// a number that has not left the look — by that goal's weight. The aurora of
/// round 23: half the trees were black in the start and their look asked for
/// black, and the guard read the rest going black as damage.
pub(crate) fn clip_exempt(start_lab: &[[f32; 3]], goals: &[Goal]) -> [Vec<f32>; 2] {
    let asks = |g: &Goal, end: usize| {
        let s = stated(&g.goal);
        if end == 0 { !g.left[0] && s[0] - CLIP_BLACK < GOAL_MIN_DISTANCE } else { !g.left[4] && CLIP_WHITE - s[4] < GOAL_MIN_DISTANCE }
    };
    std::array::from_fn(|end| {
        let asking: Vec<&Goal> = goals.iter().filter(|g| asks(g, end)).collect();
        start_lab
            .iter()
            .enumerate()
            .map(|(p, px)| {
                let at = if end == 0 { px[0] <= CLIP_BLACK } else { px[0] >= CLIP_WHITE };
                if at { 1.0 } else { asking.iter().map(|g| g.weight.get(p).copied().unwrap_or(0.0)).fold(0.0f32, f32::max).clamp(0.0, 1.0) }
            })
            .collect()
    })
}

/// The share of a region (`weight`) whose detail `lab` loses to clipping:
/// each clipped pixel counted by how far it is not exempt ([`clip_exempt`]).
pub(crate) fn lost_share(lab: &[[f32; 3]], weight: &[f32], exempt: &[Vec<f32>; 2]) -> f32 {
    let (mut c, mut t) = (0.0f64, 0.0f64);
    for (p, (px, &w)) in lab.iter().zip(weight).enumerate() {
        t += f64::from(w);
        let end = if px[0] <= CLIP_BLACK {
            0
        } else if px[0] >= CLIP_WHITE {
            1
        } else {
            continue;
        };
        c += f64::from(w * (1.0 - exempt[end].get(p).copied().unwrap_or(0.0)));
    }
    if t > 0.0 { (c / t) as f32 } else { 0.0 }
}

/// What a step refused by the clipping or the range guard broke.
enum Broke {
    /// The groups whose lost detail passed their allowance.
    Clip(Vec<usize>),
    /// The ranged masks (indices into [`Guards::ranged`]) that spread.
    Range(Vec<usize>),
}

/// One evaluated dose.
struct Eval {
    recipe: EditRecipe,
    lab: Vec<[f32; 3]>,
    /// Each goal's region as the render measures.
    now: Vec<AreaLook>,
    err: f32,
}

impl Eval {
    /// The goals' numbers, concatenated.
    fn numbers(&self) -> Vec<f32> {
        self.now.iter().flat_map(vector).collect()
    }
}

/// Solve `a x = b` (small, symmetric positive definite after damping) by
/// Gaussian elimination with partial pivoting.
fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        let pivot = a[c].clone();
        for r in c + 1..n {
            let m = a[r][c] / pivot[c];
            for (v, u) in a[r].iter_mut().zip(&pivot).skip(c) {
                *v -= m * u;
            }
            b[r] -= m * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// The damped least-squares step over the knobs `cols` (their measured
/// responses `jac`, per unit of factor) toward the residual `r`, within the
/// bounds: a knob whose step would cross its bound is held there and the
/// others re-solved without it.
fn bounded_step(
    jac: &[Vec<f64>],
    r: &[f64],
    x: &[f32],
    cols: &[usize],
    bounds: &dyn Fn(usize) -> (f32, f32),
    prior: &dyn Fn(usize, f64) -> (f64, f32),
) -> Vec<f32> {
    let mut step = vec![0.0f32; x.len()];
    let mut active: Vec<usize> = (0..cols.len()).collect();
    let mut rest = r.to_vec();
    for _ in 0..=cols.len() {
        if active.is_empty() {
            break;
        }
        let p = active.len();
        let mut a = vec![vec![0.0f64; p]; p];
        let mut b = vec![0.0f64; p];
        for (i, &ci) in active.iter().enumerate() {
            for (j, &cj) in active.iter().enumerate() {
                a[i][j] = jac[ci].iter().zip(&jac[cj]).map(|(u, v)| u * v).sum();
            }
            // The prior pulls a knob toward its anchor (a tool toward 0, a
            // reply's knob toward the reply's own value): the gradient of
            // `mu * (x - anchor)^2` at the step's end, linearised.
            let (mu, anchor) = prior(cols[ci], a[i][i]);
            b[i] = jac[ci].iter().zip(&rest).map(|(u, v)| u * v).sum::<f64>() - mu * f64::from(x[cols[ci]] - anchor);
            a[i][i] += mu;
        }
        // Levenberg's damping: a knob with a weak response is not sent to
        // the far end of its range on the strength of a linear guess.
        for (i, row) in a.iter_mut().enumerate() {
            row[i] = row[i] * (1.0 + DAMPING) + 1e-6;
        }
        let Some(d) = solve_linear(a, b) else { break };
        let mut crossed = None;
        for (i, &ci) in active.iter().enumerate() {
            let k = cols[ci];
            let (lo, hi) = bounds(k);
            let want = x[k] + d[i] as f32;
            if want < lo - 1e-6 || want > hi + 1e-6 {
                crossed = Some((i, want.clamp(lo, hi) - x[k]));
                break;
            }
            step[k] = d[i] as f32;
        }
        let Some((i, held)) = crossed else { break };
        let ci = active.remove(i);
        step[cols[ci]] = held;
        for (v, u) in rest.iter_mut().zip(&jac[ci]) {
            *v -= u * f64::from(held);
        }
        for &cj in &active {
            step[cols[cj]] = 0.0;
        }
    }
    step
}

/// The dose loop. `render` develops a recipe at [`DOSE_EDGE`] (the plate the
/// goals' weights were read on); `start_lab` is the start render's Lab;
/// `guards` what the clipping and the spill guards read; `stage` which knobs
/// move, from where.
pub fn dose(
    applied: &Applied,
    goals: &[Goal],
    start_lab: &[[f32; 3]],
    guards: &Guards<'_>,
    render: &dyn Fn(&EditRecipe) -> Result<DynamicImage>,
    stage: Stage,
) -> Result<Dosed> {
    let n = applied.groups.len();
    // A diagnostic switch: each dose tried, its miss and its progress.
    let trace = crate::config::live_env_os("AUTOSHADE_DOSE_TRACE").is_some();
    let eval = |f: &[f32]| -> Result<Eval> {
        let recipe = applied.dosed(f)?;
        let lab = look::lab_of_image(&render(&recipe)?.to_rgb8());
        let now: Vec<AreaLook> = goals.iter().map(|g| seen(g, &look::measure(&lab, &g.weight))).collect();
        let err = now.iter().zip(goals).map(|(m, g)| distance(m, &aim(g))).sum::<f32>() / goals.len().max(1) as f32;
        if trace {
            let p: Vec<String> = goals.iter().zip(&now).map(|(g, m)| format!("{} {:.0}%", g.label, 100.0 * progress(&seen(g, &g.start), m, &g.goal))).collect();
            eprintln!("dose {f:?}: mean miss {err:.2}, {}", p.join(", "));
        }
        Ok(Eval { recipe, lab, now, err })
    };
    let exempt = clip_exempt(start_lab, goals);
    let lost = |lab: &[[f32; 3]], g: usize| lost_share(lab, &guards.weights[g], &exempt);
    let mut x = stage.from.clone();
    let mut cur = eval(&x)?;
    let numbers = |v: [f32; 11]| v.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(" ");
    if trace {
        for (g, m) in goals.iter().zip(&cur.now) {
            eprintln!("goal {} at the stage's start: start [{}] stated [{}] now [{}]", g.label, numbers(vector(&g.start)), numbers(stated(&g.goal)), numbers(vector(m)));
        }
    }
    // Each goal's distance from its look where the stage starts: what the
    // progress guard keeps.
    let before: Vec<f32> = goals.iter().zip(&cur.now).map(|(g, m)| distance(m, &aim(g))).collect();
    // No gain worth one visible step is left once every goal is where the
    // dose aims it.
    let open = |e: &Eval| goals.iter().zip(&e.now).map(|(g, m)| !misses(&seen(g, &g.start), m, &aim(g)).is_empty()).collect::<Vec<bool>>();
    let on_target = |e: &Eval| !open(e).contains(&true);
    let allowance = stage.allowance.unwrap_or_else(|| (0..n).map(|g| lost(&cur.lab, g) + CLIP_GROWTH_MAX).collect());
    let mut held: Vec<(usize, &'static str)> = Vec::new();
    let mut renders = 1usize;
    let free: Vec<usize> = (0..x.len()).filter(|&k| stage.free.get(k).copied().unwrap_or(false)).collect();
    if !goals.is_empty() && !free.is_empty() {
        // A knob whose step a guard refuses at every length is held where
        // it is and the rest solved again without it: the global exposure
        // that would let a mask's range spread is held, the colour knobs
        // beside it still move.
        let mut free = free;
        let mut rounds = 0;
        // The solve goes on while a goal still visibly misses its look and a
        // round still lowers the mean miss: the readings are in visible
        // steps, and a gain under one in a round adds up over the rounds (the
        // fogged lake stopped with its miss still falling at a fixed four).
        while rounds < DOSE_ROUNDS && !free.is_empty() && !on_target(&cur) {
            let base = cur.numbers();
            let target: Vec<f32> = goals.iter().flat_map(|g| stated(&aim(g))).collect();
            let r: Vec<f64> = target.iter().zip(&base).map(|(t, b)| f64::from(t - b)).collect();
            // Each free knob's response, a step further (back, at its end).
            // Each kept knob's probe, for the guards: its unit, the detail
            // it loses per group and its recipe (what a ranged mask selects
            // under it).
            let (mut jac, mut cols) = (Vec::new(), Vec::new());
            let mut probes: Vec<(f32, Vec<f32>, EditRecipe)> = Vec::new();
            for &k in &free {
                let (lo, hi) = applied.bounds(k);
                let unit = if applied.knobs()[k].tool { 1.0 } else { 0.5 };
                let h = if x[k] + unit <= hi { unit } else if x[k] - unit >= lo { -unit } else { continue };
                let mut probe = x.clone();
                probe[k] += h;
                let e = eval(&probe)?;
                renders += 1;
                let mut col: Vec<f64> = e.numbers().iter().zip(&base).map(|(a, b)| f64::from(a - b) / f64::from(h)).collect();
                // A tool is solved against the goal it was brought for (a
                // global tool, brought for every area, against them all):
                // its response in the other goals' numbers is not a reason
                // to move it (the progress guard keeps them from paying). A
                // tone tool answers the goal's tones (its five L* anchors), a
                // colour tool its colours (the bands' a* b*): solved on every
                // number, Tint +55 darkened the road's range (it moves L* a
                // little) and turned it violet (2026-11-23).
                if applied.knobs()[k].tool {
                    let serves = applied.groups[applied.knobs()[k].group].serves.as_deref();
                    for (g, rows) in goals.iter().zip(col.chunks_mut(11)) {
                        for (j, v) in rows.iter_mut().enumerate() {
                            if serves.is_some_and(|s| s != g.label) || !tool_answers(&applied.knobs()[k].key, j) {
                                *v = 0.0;
                            }
                        }
                    }
                }
                if col.iter().any(|v| v.abs() > 1e-4) {
                    jac.push(col);
                    cols.push(k);
                    probes.push((h, (0..n).map(|g| lost(&e.lab, g)).collect(), e.recipe));
                }
            }
            if cols.is_empty() {
                break;
            }
            // A tool moves only to the side where it helps its own goal on
            // its own (its response along the miss, measured this round): the
            // engine brings a tool to push a region toward its look, not to
            // cancel another tool's side effect (the canyon replay of
            // 2026-11-23 had the far-mesa glow's tools answer a warm goal with
            // Tint -72 (green) beside Contrast +43 — numbers met, colours
            // nobody asked for). The side is read again every round and the
            // tool may cross 0 toward it; the others never push it further to
            // the side where it does not help. Latched by its first move, the
            // upper sky's Tint of 2026-11-24 stayed magenta (+0.02 to +0.15)
            // while the sky drifted 3.6 a* magenta.
            let helps: Vec<(usize, bool)> = cols
                .iter()
                .zip(&jac)
                .map(|(&k, col)| (k, col.iter().zip(&r).map(|(u, v)| u * v).sum::<f64>() >= 0.0))
                .collect();
            // A reply's knob moves within its own bounds: never below what
            // the reply answered (`edit_apply::KNOB_MIN`), whatever a stated
            // number asks.
            let at = x.clone();
            let round_bounds = |k: usize| -> (f32, f32) {
                let (lo, hi) = applied.bounds(k);
                if !applied.knobs()[k].tool {
                    return (lo, hi);
                }
                let up = helps.iter().find(|(c, _)| *c == k).is_none_or(|(_, u)| *u);
                if up { (lo.max(at[k].min(0.0)), hi) } else { (lo, hi.min(at[k].max(0.0))) }
            };
            let prior = |k: usize, energy: f64| if applied.knobs()[k].tool { (TOOL_RIDGE, 0.0) } else { (MODEL_RIDGE * energy, 1.0) };
            let mut step = bounded_step(&jac, &r, &x, &cols, &round_bounds, &prior);
            // The trust region: no knob moves further in one round than
            // [`TRUST`] (the whole step is shortened, keeping its direction).
            let reach = (0..step.len()).map(|k| f64::from(step[k].abs()) / if applied.knobs()[k].tool { TRUST_TOOL } else { TRUST }).fold(0.0f64, f64::max);
            if reach > 1.0 {
                step.iter_mut().for_each(|s| *s = (f64::from(*s) / reach) as f32);
            }
            let (mut accepted, mut guarded) = (false, None::<&'static str>);
            let mut broke: Option<Broke> = None;
            for t in [1.0f32, 0.5, 0.25] {
                let next: Vec<f32> = x.iter().zip(&step).enumerate().map(|(k, (a, s))| (a + t * s).clamp(round_bounds(k).0.min(*a), round_bounds(k).1.max(*a))).collect();
                if next.iter().zip(&x).all(|(a, b)| (a - b).abs() <= 1e-4) {
                    break;
                }
                let e = eval(&next)?;
                renders += 1;
                let clipped: Vec<usize> = (0..n).filter(|&g| lost(&e.lab, g) > allowance[g]).collect();
                let clips = !clipped.is_empty();
                if trace {
                    // Each step tried: the miss, each goal's distance from
                    // its look before and after it (and at the stage's
                    // start, what the guard reads), its past share and share
                    // closed, and the guards' inputs, so a refused step can
                    // be read afterwards.
                    let spill_now = guards.ranged.iter().any(|(g, answered)| spill(answered, &(guards.select)(*g, &e.recipe)) > SPILL_MAX);
                    let goals_now: Vec<String> = goals
                        .iter()
                        .zip(e.now.iter().zip(cur.now.iter().zip(&before)))
                        .map(|(g, (a, (c, &b)))| {
                            format!(
                                "{} left {:.1}->{:.1} (stage start {b:.1}) past {:.2}->{:.2} closed {:.0}%->{:.0}%",
                                g.label,
                                distance(c, &g.goal),
                                distance(a, &g.goal),
                                sides(&seen(g, &g.start), c, &g.goal).1,
                                sides(&seen(g, &g.start), a, &g.goal).1,
                                100.0 * progress(&seen(g, &g.start), c, &g.goal),
                                100.0 * progress(&seen(g, &g.start), a, &g.goal),
                            )
                        })
                        .collect();
                    eprintln!("dose step t {t}: miss {:.2} -> {:.2}, clips {clips}, spills {spill_now}; {}", cur.err, e.err, goals_now.join("; "));
                }
                // THE progress guard, in every stage (the reply's own dose,
                // the engine's tools beside it): no step makes ANY goal
                // visibly worse — farther from its look, by one visible step
                // ([`GOAL_MIN_DISTANCE`]) or more, than it stood where the
                // stage started — a goal the step's tools serve included. A
                // stated look is where the reply wanted a region; no step
                // buys one goal at another's expense, and one carried past
                // its look is as far from it as any other miss. The road of
                // 2026-11-22 had its subject area pushed back from 26 % to
                // 11 % of its way so the ground and the grass could move
                // further; the road of 2026-11-23 dosed its verge past its
                // stated green (chroma 12 -> 47, neon). A change a goal does
                // not show is not refused: the street's people stopped at
                // 54 % where the shade beside them would have given up 1.2 ΔE.
                let robbed = goals.iter().zip(e.now.iter().zip(&before)).any(|(g, (a, &b))| distance(a, &aim(g)) > b + GOAL_MIN_DISTANCE);
                if robbed {
                    guarded = guarded.or(Some("a goal losing ground"));
                    continue;
                }
                let spread: Vec<usize> = (0..guards.ranged.len())
                    .filter(|&m| {
                        let (g, answered) = &guards.ranged[m];
                        spill(answered, &(guards.select)(*g, &e.recipe)) > SPILL_MAX
                    })
                    .collect();
                if clips || !spread.is_empty() {
                    guarded = Some(if clips { "clipping" } else { "a mask's range taking in more of the picture" });
                    broke = Some(if clips { Broke::Clip(clipped) } else { Broke::Range(spread) });
                    continue;
                }
                if e.err < cur.err {
                    accepted = true;
                    x = next;
                    cur = e;
                    break;
                }
            }
            if accepted {
                rounds += 1;
            } else if let Some(why) = guarded {
                let worst = match &broke {
                    // The clipping and the range guards hold the knob whose
                    // own measured response (its probe this round, along its
                    // part of the step) does most of what the guard refused;
                    // a knob whose response does none of it is not held for
                    // it, and with none to hold the solve ends. Holding the
                    // largest mover held the aurora's own green for the
                    // trees' blacks (round 23).
                    Some(b) => {
                        let cur_lost: Vec<f32> = (0..n).map(|g| lost(&cur.lab, g)).collect();
                        let cur_spill: Vec<f32> = guards.ranged.iter().map(|(g, answered)| spill(answered, &(guards.select)(*g, &cur.recipe))).collect();
                        let caused = |i: usize| -> f64 {
                            let (h, lost_at, recipe) = &probes[i];
                            let rate: f64 = match b {
                                Broke::Clip(gs) => gs.iter().map(|&g| f64::from(lost_at[g] - cur_lost[g])).sum(),
                                Broke::Range(ms) => ms
                                    .iter()
                                    .map(|&m| {
                                        let (g, answered) = &guards.ranged[m];
                                        f64::from(spill(answered, &(guards.select)(*g, recipe)) - cur_spill[m])
                                    })
                                    .sum(),
                            };
                            rate / f64::from(*h) * f64::from(step[cols[i]])
                        };
                        let causes: Vec<(usize, f64)> = (0..cols.len()).map(|i| (i, caused(i))).collect();
                        if trace {
                            let named: Vec<String> = causes.iter().map(|&(i, c)| format!("{} {c:.4}", applied.knobs()[cols[i]].key)).collect();
                            eprintln!("dose refused by {why}: each knob's part, by its own response: {}", named.join(", "));
                        }
                        let Some(i) = causes.iter().filter(|(_, c)| *c > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).map(|&(i, _)| i) else { break };
                        i
                    }
                    // The progress guard: the knob that moves the picture
                    // most in the refused step.
                    None => {
                        let size = |i: usize| f64::from(step[cols[i]].abs()) * jac[i].iter().map(|v| v * v).sum::<f64>().sqrt();
                        let Some(i) = (0..cols.len()).max_by(|&a, &b| size(a).total_cmp(&size(b))) else { break };
                        i
                    }
                };
                let k = cols[worst];
                free.retain(|&f| f != k);
                held.push((k, why));
            } else {
                break;
            }
        }
    }
    let readings = readings_of(goals, &cur.now);
    if trace {
        for (g, m) in goals.iter().zip(&cur.now) {
            let left: Vec<String> = (0..11).filter(|&k| g.left[k]).map(|k| k.to_string()).collect();
            eprintln!("goal {}: start [{}] stated [{}] now [{}] left [{}]", g.label, numbers(vector(&g.start)), numbers(stated(&g.goal)), numbers(vector(m)), left.join(" "));
        }
    }
    let open = open(&cur);
    Ok(Dosed { recipe: cur.recipe, factors: x, readings, renders, held, allowance, open })
}

/// Each goal's reading over its region as measured now.
pub fn readings_of(goals: &[Goal], now: &[AreaLook]) -> Vec<Reading> {
    goals
        .iter()
        .zip(now)
        .map(|(g, m)| {
            let (s, m) = (seen(g, &g.start), seen(g, m));
            Reading { label: g.label.clone(), source: g.source, progress: progress(&s, &m, &g.goal), misses: misses(&s, &m, &g.goal) }
        })
        .collect()
}

/// `core` (true where a mask covers at least half) dilated by `r` pixels,
/// as a square window (separable maxima).
pub(crate) fn dilate(core: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    // One line at a time: a pixel is within `r` of a set pixel of its line
    // when the nearest one before or after it is.
    let pass = |get: &dyn Fn(usize) -> bool, len: usize| -> Vec<bool> {
        let mut out = vec![false; len];
        let mut last: Option<usize> = None;
        for (i, o) in out.iter_mut().enumerate() {
            if get(i) {
                last = Some(i);
            }
            *o = last.is_some_and(|l| i - l <= r);
        }
        let mut next: Option<usize> = None;
        for i in (0..len).rev() {
            if get(i) {
                next = Some(i);
            }
            if next.is_some_and(|n| n - i <= r) {
                out[i] = true;
            }
        }
        out
    };
    let mut rows = vec![false; core.len()];
    for y in 0..h {
        let line = pass(&|x| core[y * w + x], w);
        rows[y * w..(y + 1) * w].copy_from_slice(&line);
    }
    let mut out = vec![false; core.len()];
    for x in 0..w {
        let line = pass(&|y| rows[y * w + x], h);
        for (y, v) in line.into_iter().enumerate() {
            out[y * w + x] = v;
        }
    }
    out
}

/// The mean CIE76 distance between two renders over the ring just outside a
/// mask: pixels where its coverage is under 2 %, within 6 % of the frame
/// width of its half-coverage contour and not within 2 %.
pub fn ring_change(a: &[[f32; 3]], b: &[[f32; 3]], coverage: &[f32], w: usize, h: usize) -> f32 {
    let core: Vec<bool> = coverage.iter().map(|&c| c >= 0.5).collect();
    if !core.iter().any(|&c| c) {
        return 0.0;
    }
    let (near, far) = ((0.02 * w as f32).ceil() as usize, (0.06 * w as f32).ceil() as usize);
    let (inner, outer) = (dilate(&core, w, h, near), dilate(&core, w, h, far));
    let (mut s, mut n) = (0.0f64, 0usize);
    for i in 0..coverage.len() {
        if outer[i] && !inner[i] && coverage[i] < 0.02 {
            let d = (0..3).map(|c| (a[i][c] - b[i][c]).powi(2)).sum::<f32>().sqrt();
            s += f64::from(d);
            n += 1;
        }
    }
    if n == 0 { 0.0 } else { (s / n as f64) as f32 }
}

/// A mask's boundary crossings: the rings `r` pixels (half a hundredth of the
/// width, at least 2) each side of its half-coverage contour, cut in square
/// tiles of 4 % of the width. `side[i]`: 0 the inner ring, 1 the outer, 2
/// neither.
pub(crate) struct Crossings {
    pub r: usize,
    pub tile: usize,
    pub tw: usize,
    pub side: Vec<u8>,
}

impl Crossings {
    pub(crate) fn of(inside: &[bool], w: usize, h: usize) -> Option<Self> {
        if !inside.iter().any(|&c| c) || inside.iter().all(|&c| c) {
            return None;
        }
        // Rings a hair wide: a step is a change over a short distance; a
        // feathered edit falls over many of them and passes.
        let r = ((0.005 * w as f32).ceil() as usize).max(2);
        let outside: Vec<bool> = inside.iter().map(|v| !v).collect();
        let (near_out, near_in) = (dilate(&outside, w, h, r), dilate(inside, w, h, r));
        let tile = ((0.04 * w as f32).ceil() as usize).max(2 * r);
        let side = (0..inside.len())
            .map(|i| if inside[i] && near_out[i] { 0 } else if !inside[i] && near_in[i] { 1 } else { 2 })
            .collect();
        Some(Crossings { r, tile, tw: w.div_ceil(tile), side })
    }

    /// Per tile and side: the mean of `img` and the pixel count, over the
    /// tile's square widened by the rings' width — a contour on a tile's
    /// border would otherwise put its inner ring in one tile and its outer
    /// ring in the next, and no tile would hold the crossing.
    fn means(&self, img: &[[f32; 3]], w: usize, h: usize) -> Vec<[[f64; 4]; 2]> {
        let th = h.div_ceil(self.tile);
        let mut acc = vec![[[0.0f64; 4]; 2]; self.tw * th];
        for ty in 0..th {
            for tx in 0..self.tw {
                let a = &mut acc[ty * self.tw + tx];
                let (y0, y1) = ((ty * self.tile).saturating_sub(self.r), ((ty + 1) * self.tile + self.r).min(h));
                let (x0, x1) = ((tx * self.tile).saturating_sub(self.r), ((tx + 1) * self.tile + self.r).min(w));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let i = y * w + x;
                        let s = self.side[i];
                        if s < 2 {
                            for c in 0..3 {
                                a[s as usize][c] += f64::from(img[i][c]);
                            }
                            a[s as usize][3] += 1.0;
                        }
                    }
                }
                for s in a.iter_mut() {
                    if s[3] > 0.0 {
                        for c in 0..3 {
                            s[c] /= s[3];
                        }
                    }
                }
            }
        }
        acc
    }

    /// Per tile: does it hold a crossing (both rings, 4 pixels each) where
    /// `photo` has no edge — its two sides differ by less than
    /// [`SEAM_SMOOTH`] (CIE76) AND no line runs between them (the 95th
    /// percentile of the L* range over a ring-wide window in the band stays
    /// under [`SEAM_EDGE`])? The means alone call a faded sign's rim against
    /// a white cloud smooth (2026-11-23: 66 against 68 L*, one tile of the
    /// panel's whole contour, with a 64 L* line between them), and the guard
    /// held the whole sign for it.
    pub(crate) fn smooth(&self, photo: &[[f32; 3]], w: usize, h: usize) -> Vec<bool> {
        let l: Vec<f32> = photo.iter().map(|p| p[0]).collect();
        let range = local_range(&l, w, h, self.r);
        let th = h.div_ceil(self.tile);
        let means = self.means(photo, w, h);
        (0..self.tw * th)
            .map(|t| {
                let [a, b] = &means[t];
                if a[3] < 4.0 || b[3] < 4.0 || gap(a, b) >= f64::from(SEAM_SMOOTH) {
                    return false;
                }
                let (ty, tx) = (t / self.tw, t % self.tw);
                let (y0, y1) = ((ty * self.tile).saturating_sub(self.r), ((ty + 1) * self.tile + self.r).min(h));
                let (x0, x1) = ((tx * self.tile).saturating_sub(self.r), ((tx + 1) * self.tile + self.r).min(w));
                let mut v: Vec<f32> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| y * w + x)).filter(|&i| self.side[i] < 2).map(|i| range[i]).collect();
                let k = ((v.len() as f32 * 0.95) as usize).min(v.len() - 1);
                v.select_nth_unstable_by(k, f32::total_cmp);
                v[k] < SEAM_EDGE
            })
            .collect()
    }
}

/// The range (max - min) of `v` over a `(2r+1)` square, separable.
pub(crate) fn local_range(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |src: &[f32], max: bool, horizontal: bool| -> Vec<f32> {
        let pick = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) };
        let mut out = vec![0.0f32; src.len()];
        for y in 0..h {
            for x in 0..w {
                let mut m = src[y * w + x];
                if horizontal {
                    for k in x.saturating_sub(r)..=(x + r).min(w - 1) {
                        m = pick(m, src[y * w + k]);
                    }
                } else {
                    for k in y.saturating_sub(r)..=(y + r).min(h - 1) {
                        m = pick(m, src[k * w + x]);
                    }
                }
                out[y * w + x] = m;
            }
        }
        out
    };
    let hi = pass(&pass(v, true, true), true, false);
    let lo = pass(&pass(v, false, true), false, false);
    hi.iter().zip(&lo).map(|(a, b)| a - b).collect()
}

fn gap(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    (0..3).map(|c| (a[c] - b[c]).powi(2)).sum::<f64>().sqrt()
}

/// How much a mask's edit (`with` against `without` it) differs between the
/// two sides of its boundary where the PHOTOGRAPH (`photo`, the start) has no
/// edge there: the mean over the whole contour's crossings ([`Crossings`]),
/// weighted by their pixels, a crossing the photograph hides counting 0. A STEP: an edit feathered over the width
/// (`edit_feather`) changes little between two rings this close. Read on the
/// photo, not on `without`: there another mask's edit draws its own step on
/// the same line (the canyon of 2026-11-23: the dark sky's step hid the warm
/// glow's, and the glow's the sky's, and neither was read).
pub fn seam_step(with: &[[f32; 3]], without: &[[f32; 3]], photo: &[[f32; 3]], coverage: &[f32], w: usize, h: usize) -> f32 {
    let inside: Vec<bool> = coverage.iter().map(|&c| c >= 0.5).collect();
    let Some(cross) = Crossings::of(&inside, w, h) else { return 0.0 };
    let smooth = cross.smooth(photo, w, h);
    let edit: Vec<[f32; 3]> = with.iter().zip(without).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]).collect();
    // Over the WHOLE contour: a smooth crossing counts its step, a crossing
    // the photograph hides counts none. A seam is as visible as it is long;
    // averaged over the smooth tiles alone, one tile of a canyon's sky (of
    // twenty-five) held the whole darkened sky (2026-11-23), as one tile of a
    // sign's rim held the sign before.
    let (mut sum, mut weight) = (0.0f64, 0.0f64);
    for (t, [a, b]) in cross.means(&edit, w, h).iter().enumerate() {
        if a[3] >= 4.0 && b[3] >= 4.0 {
            let n = a[3].min(b[3]);
            if smooth[t] {
                sum += gap(a, b) * n;
            }
            weight += n;
        }
    }
    if weight > 0.0 { (sum / weight) as f32 } else { 0.0 }
}

/// The halo and seam guards over a settled dose: each mask group whose ring
/// change (its edits against the same recipe without them) passes
/// [`HALO_RING_DE_MAX`], or whose seam ([`seam_step`]) passes [`SEAM_MAX`],
/// has its knobs halved, at most three times; the readings are then taken
/// again on the recipe that stands.
pub fn hold_haloes(
    applied: &Applied,
    goals: &[Goal],
    dosed: &mut Dosed,
    coverage: &[(usize, Vec<f32>)],
    size: (usize, usize),
    render: &dyn Fn(&EditRecipe) -> Result<DynamicImage>,
) -> Result<()> {
    let mut changed = false;
    // The photograph as the edit started: where it has no edge.
    let photo = look::lab_of_image(&render(&applied.dosed(&vec![0.0; dosed.factors.len()])?)?.to_rgb8());
    dosed.renders += 1;
    for (g, cov) in coverage {
        if !matches!(applied.groups[*g].kind, GroupKind::Mask(_)) {
            continue;
        }
        let mine: Vec<usize> = (0..dosed.factors.len()).filter(|&k| applied.knobs()[k].group == *g).collect();
        for _ in 0..3 {
            let mut without = dosed.factors.clone();
            for &k in &mine {
                without[k] = 0.0;
            }
            let a = look::lab_of_image(&render(&applied.dosed(&dosed.factors)?)?.to_rgb8());
            let b = look::lab_of_image(&render(&applied.dosed(&without)?)?.to_rgb8());
            dosed.renders += 2;
            let seam = seam_step(&a, &b, &photo, cov, size.0, size.1);
            if crate::config::live_env_os("AUTOSHADE_DOSE_TRACE").is_some() {
                eprintln!("guards of {}: ring {:.2}, seam {seam:.2}", applied.groups[*g].label(), ring_change(&a, &b, cov, size.0, size.1));
            }
            let why = if ring_change(&a, &b, cov, size.0, size.1) > HALO_RING_DE_MAX {
                "a halo at its edge"
            } else if seam > SEAM_MAX {
                "a seam where the picture has no edge"
            } else {
                break;
            };
            for &k in &mine {
                dosed.factors[k] *= 0.5;
            }
            changed = true;
            // The guard that REDUCED the knob is named first for it; a hold
            // a step guard made before (it only kept the knob from rising)
            // stays after it. The aurora of round 23 read "held by clipping"
            // for knobs the seam guard had halved.
            for &k in &mine {
                let before: Vec<(usize, &'static str)> = dosed.held.iter().filter(|(h, w)| *h == k && *w != why).copied().collect();
                dosed.held.retain(|(h, _)| *h != k);
                dosed.held.push((k, why));
                dosed.held.extend(before);
            }
        }
    }
    if changed {
        dosed.recipe = applied.dosed(&dosed.factors)?;
        let lab = look::lab_of_image(&render(&dosed.recipe)?.to_rgb8());
        dosed.renders += 1;
        let now: Vec<AreaLook> = goals.iter().map(|g| look::measure(&lab, &g.weight)).collect();
        dosed.readings = readings_of(goals, &now);
    }
    Ok(())
}
