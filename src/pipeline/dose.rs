//! The DOSE loop: the edits rendered, each touched area and mask measured,
//! and each group of edits scaled until the result reaches the look stated
//! for it — locally, without another model call.
//!
//! A GOAL is a region (a base area, or a mask's coverage), what it measured
//! at the start, and the look it should reach: the references' target, or the
//! look the model stated. A goal's PROGRESS is how far along the straight line
//! from its start to its goal the result went, in the eleven numbers an area
//! is measured in (L* at five anchors, (a*, b*) in three tonal bands): 100 %
//! is on target, 40 % under-done, 160 % overshot. A group's factor is then
//! moved to the least-squares point of its goals along the change it makes
//! (the response of a render to a slider is close to linear over one dose
//! step), bounded, for at most [`DOSE_ROUNDS`] renders; the render nearest
//! its goals is kept. A group with no goal keeps factor 1.
//! Untouched controls never move: only the groups' own deltas scale
//! (`edit_apply::Applied::dosed`).

use anyhow::Result;
use image::DynamicImage;

use super::edit_apply::{Applied, GroupKind};
use crate::advisor::look::{self, AreaLook, AreaStatement};
use crate::recipe::EditRecipe;

/// The long edge the dose loop renders and measures at. The probes of the
/// stated-look rounds measured places and rings at 640 px (2026-11-22) and
/// read the same numbers as at 1024 to a tenth of a ΔE; every dose round is
/// one render, so the smaller frame keeps a loop of several rounds to
/// seconds.
pub const DOSE_EDGE: u32 = 640;

/// The most renders the loop makes after the first.
pub const DOSE_ROUNDS: usize = 6;

/// The bounds on a group's factor: a model's edit is never cut below a
/// quarter of itself nor pushed past two and a half times. Measured on the
/// cafe dump (2026-11-22): a sign edit the model under-dosed to 18 % of its
/// stated look reached its saturation slider's end (45 -> 100) at 2.5, so
/// past that a group only pushes its other sliders off their ranges — the
/// edit itself is then wrong, which is the judge's to say, not the dose's.
pub const DOSE_MIN: f32 = 0.25;
pub const DOSE_MAX: f32 = 2.5;

/// A least-squares factor within this of the current one is on target: the
/// loop stops.
pub const DOSE_TOLERANCE: f32 = 0.1;

/// A goal nearer its start than this (Euclidean, over the eleven numbers) asks
/// for no change worth dosing: a judge cannot see it.
pub const GOAL_MIN_DISTANCE: f32 = 2.0;

/// The clipping guard: a dose may not leave more than this share of a
/// region's pixels newly clipped (L* ≥ 99 or ≤ 1) beyond what the model's own
/// edits clipped there. One percent of a region at 640 px is a few specular
/// points; a blown slab is many times that.
pub const CLIP_GROWTH_MAX: f32 = 0.01;

/// The halo guard: the mean CIE76 change a mask's edits make in the ring
/// just outside it (2-6 % of the frame width beyond its half-coverage
/// contour, where its coverage is under 2 %). Measured on the cafe frame of
/// 2026-11-22: the reverse fit's colour field left a visible magenta halo of
/// 1.95 in that ring around the sign, and a mask-confined edit read 0.02.
pub const HALO_RING_DE_MAX: f32 = 1.0;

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
    /// The group of edits responsible for it.
    pub group: usize,
    pub weight: Vec<f32>,
    pub start: AreaLook,
    pub goal: AreaStatement,
}

/// One goal's reading in the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub label: String,
    pub source: Source,
    /// 1.0 = on target.
    pub progress: f32,
}

impl Reading {
    /// "sky: 72 % of the way to the references' sky".
    pub fn line(&self) -> String {
        let to = match self.source {
            Source::References => format!("the references' {}", self.label),
            Source::Stated => "its stated look".to_string(),
        };
        format!("{}: {:.0}% of the way to {to}", self.label, self.progress * 100.0)
    }
}

/// What the loop settled on.
#[derive(Debug, Clone)]
pub struct Dosed {
    pub recipe: EditRecipe,
    pub factors: Vec<f32>,
    pub readings: Vec<Reading>,
    /// Renders made (the first included).
    pub renders: usize,
    /// Groups whose dose a guard held, and which guard.
    pub held: Vec<(usize, &'static str)>,
}

fn vector(a: &AreaLook) -> [f32; 11] {
    [a.l[0], a.l[1], a.l[2], a.l[3], a.l[4], a.ab[0][0], a.ab[0][1], a.ab[1][0], a.ab[1][1], a.ab[2][0], a.ab[2][1]]
}

fn stated(s: &AreaStatement) -> [f32; 11] {
    [s.l[0], s.l[1], s.l[2], s.l[3], s.l[4], s.ab[0][0], s.ab[0][1], s.ab[1][0], s.ab[1][1], s.ab[2][0], s.ab[2][1]]
}

/// How far `now` went from `start` toward `goal` (projection on the line).
pub fn progress(start: &AreaLook, now: &AreaLook, goal: &AreaStatement) -> f32 {
    let (s, n, g) = (vector(start), vector(now), stated(goal));
    let (mut dot, mut len) = (0.0f64, 0.0f64);
    for k in 0..11 {
        let want = f64::from(g[k] - s[k]);
        dot += f64::from(n[k] - s[k]) * want;
        len += want * want;
    }
    if len <= 0.0 { 1.0 } else { (dot / len) as f32 }
}

/// The distance from a start to its goal (does the goal ask for anything?).
pub fn distance(start: &AreaLook, goal: &AreaStatement) -> f32 {
    let (s, g) = (vector(start), stated(goal));
    s.iter().zip(&g).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

fn miss(now: &AreaLook, goal: &AreaStatement) -> f32 {
    distance(now, goal)
}

fn clipped_share(lab: &[[f32; 3]], weight: &[f32]) -> f32 {
    let (mut c, mut t) = (0.0f64, 0.0f64);
    for (p, &w) in lab.iter().zip(weight) {
        t += f64::from(w);
        if p[0] >= 99.0 || p[0] <= 1.0 {
            c += f64::from(w);
        }
    }
    if t > 0.0 { (c / t) as f32 } else { 0.0 }
}

/// One evaluated dose.
struct Eval {
    recipe: EditRecipe,
    lab: Vec<[f32; 3]>,
    /// Each goal's region as the render measures.
    now: Vec<AreaLook>,
    progress: Vec<f32>,
    err: f32,
}

/// The dose loop. `render` develops a recipe at [`DOSE_EDGE`] (the plate the
/// goals' weights were read on); `start_lab` is the start render's Lab;
/// `group_weights[g]` the pixels group `g` acts on (the whole frame for the
/// globals, a mask's coverage) for the clipping guard.
pub fn dose(
    applied: &Applied,
    goals: &[Goal],
    start_lab: &[[f32; 3]],
    group_weights: &[Vec<f32>],
    render: &dyn Fn(&EditRecipe) -> Result<DynamicImage>,
) -> Result<Dosed> {
    let n = applied.groups.len();
    // A diagnostic switch: each dose tried, its miss and its progress.
    let trace = crate::config::live_env_os("AUTOSHADE_DOSE_TRACE").is_some();
    let eval = |f: &[f32]| -> Result<Eval> {
        let recipe = applied.dosed(f)?;
        let lab = look::lab_of_image(&render(&recipe)?.to_rgb8());
        let mut progress = Vec::with_capacity(goals.len());
        let mut now = Vec::with_capacity(goals.len());
        let mut err = 0.0f32;
        for g in goals {
            let m = look::measure(&lab, &g.weight);
            progress.push(self::progress(&g.start, &m, &g.goal));
            err += miss(&m, &g.goal);
            now.push(m);
        }
        let err = err / goals.len().max(1) as f32;
        if trace {
            eprintln!("dose {f:?}: mean miss {err:.2}, progress {progress:?}");
        }
        Ok(Eval { recipe, lab, now, progress, err })
    };
    let clip_growth = |lab: &[[f32; 3]], g: usize| {
        let w = &group_weights[g];
        clipped_share(lab, w) - clipped_share(start_lab, w)
    };
    let mut f = vec![1.0f32; n];
    let first = eval(&f)?;
    let allowance: Vec<f32> = (0..n).map(|g| clip_growth(&first.lab, g).max(0.0) + CLIP_GROWTH_MAX).collect();
    let mut cap = vec![DOSE_MAX; n];
    let mut held: Vec<(usize, &'static str)> = Vec::new();
    let mut renders = 1usize;
    let mut best = (first.err, f.clone(), first);
    let mut last = best.2.now.clone();
    // A dose that read worse than the best so far is not followed: the next
    // try is halfway back toward the best (a line search), since one factor
    // per group cannot follow a response that bends.
    let mut halfway: Option<Vec<f32>> = None;
    for _ in 0..DOSE_ROUNDS {
        let next = match halfway.take() {
            Some(t) => t,
            None => match least_squares(goals, &last, &f, &cap) {
                Some(next) => next,
                None => break,
            },
        };
        if next.iter().zip(&f).all(|(a, b)| (a - b).abs() <= 1e-3) {
            break;
        }
        let e = eval(&next)?;
        renders += 1;
        let mut ok = true;
        for g in 0..n {
            if next[g] > f[g] && clip_growth(&e.lab, g) > allowance[g] {
                cap[g] = f[g].max(1.0).min(cap[g]);
                if !held.iter().any(|(h, _)| *h == g) {
                    held.push((g, "clipping"));
                }
                ok = false;
            }
        }
        if !ok {
            continue;
        }
        if e.err < best.0 {
            f = next;
            last = e.now.clone();
            best = (e.err, f.clone(), e);
        } else {
            halfway = Some(f.iter().zip(&next).map(|(a, b)| 0.5 * (a + b)).collect());
        }
    }
    let (_, factors, chosen) = best;
    let readings = goals
        .iter()
        .zip(&chosen.progress)
        .map(|(g, &p)| Reading { label: g.label.clone(), source: g.source, progress: p })
        .collect();
    Ok(Dosed { recipe: chosen.recipe, factors, readings, renders, held })
}

/// Each group's next factor: the least-squares point of its goals along
/// the change it made at factor `f` (taken as linear in the factor), so a
/// goal the edits cannot reach in some of its numbers (a hue a pure exposure
/// edit cannot give) does not push the numbers they can reach past their
/// mark. A group that moves its goals the WRONG way is cut to the least of
/// itself (scaling cannot turn a direction; the judge names it); one that
/// moves them a little the right way — a token edit that under-uses its
/// target — is raised as far as the bounds allow. `None` when no group has
/// anywhere to go.
fn least_squares(goals: &[Goal], now: &[AreaLook], f: &[f32], cap: &[f32]) -> Option<Vec<f32>> {
    let mut next = f.to_vec();
    let mut moved = false;
    for (g, factor) in next.iter_mut().enumerate() {
        let (mut num, mut den) = (0.0f64, 0.0f64);
        for (goal, m) in goals.iter().zip(now).filter(|(goal, _)| goal.group == g) {
            let (s, n, t) = (vector(&goal.start), vector(m), stated(&goal.goal));
            for k in 0..11 {
                let d = f64::from(n[k] - s[k]);
                num += f64::from(t[k] - s[k]) * d;
                den += d * d;
            }
        }
        if den < 1e-6 {
            continue;
        }
        let q = (num / den) as f32;
        if !q.is_finite() || (q - 1.0).abs() <= DOSE_TOLERANCE {
            continue;
        }
        let want = if q <= 0.0 { DOSE_MIN } else { (*factor * q).clamp(DOSE_MIN, cap[g]) };
        if (want - *factor).abs() > 1e-3 {
            *factor = want;
            moved = true;
        }
    }
    moved.then_some(next)
}

/// `core` (true where a mask covers at least half) dilated by `r` pixels,
/// as a square window (separable maxima).
fn dilate(core: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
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

/// The halo guard over a settled dose: each mask group whose ring change
/// (its edits against the same recipe without them) passes
/// [`HALO_RING_DE_MAX`] is halved, at most three times; the readings are
/// then taken again on the recipe that stands.
pub fn hold_haloes(
    applied: &Applied,
    goals: &[Goal],
    dosed: &mut Dosed,
    coverage: &[(usize, Vec<f32>)],
    size: (usize, usize),
    render: &dyn Fn(&EditRecipe) -> Result<DynamicImage>,
) -> Result<()> {
    let mut changed = false;
    for (g, cov) in coverage {
        if !matches!(applied.groups[*g].kind, GroupKind::Mask(_)) {
            continue;
        }
        for _ in 0..3 {
            let mut without = dosed.factors.clone();
            without[*g] = 0.0;
            let a = look::lab_of_image(&render(&applied.dosed(&dosed.factors)?)?.to_rgb8());
            let b = look::lab_of_image(&render(&applied.dosed(&without)?)?.to_rgb8());
            dosed.renders += 2;
            if ring_change(&a, &b, cov, size.0, size.1) <= HALO_RING_DE_MAX {
                break;
            }
            dosed.factors[*g] *= 0.5;
            changed = true;
            if !dosed.held.iter().any(|(h, _)| h == g) {
                dosed.held.push((*g, "a halo at its edge"));
            }
        }
    }
    if changed {
        dosed.recipe = applied.dosed(&dosed.factors)?;
        let lab = look::lab_of_image(&render(&dosed.recipe)?.to_rgb8());
        dosed.renders += 1;
        dosed.readings = goals
            .iter()
            .map(|g| Reading { label: g.label.clone(), source: g.source, progress: progress(&g.start, &look::measure(&lab, &g.weight), &g.goal) })
            .collect();
    }
    Ok(())
}
