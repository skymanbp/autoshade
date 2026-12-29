//! A module as a CONTROL of the develop: the recipe carries the module itself
//! beside the slider values ([`Applied`]), so a photo keeps its picture when
//! the module's file is changed or deleted, and opens the same on another
//! computer. Rendered once per card, on the straightened whole frame before
//! the crop ([`render`]), so the preview and the export agree.

use image::DynamicImage;
use serde::{Deserialize, Serialize};

use super::area::Area;
use super::{Module, Role};

/// The most modules one photo carries.
pub const APPLIED_MAX: usize = 8;

/// One module on a photo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Applied {
    pub module: Module,
    /// The sliders, in the order of the module's parameters.
    pub values: Vec<f64>,
    /// Off keeps the sliders and renders nothing.
    pub on: bool,
    /// Where it works: the part the photographer painted, `None` everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
}

impl Applied {
    /// `module` at its own defaults, on.
    pub fn new(module: Module) -> Applied {
        let values = module.params.iter().map(|p| p.default).collect();
        Applied { module, values, on: true, area: None }
    }

    /// The four values of every band in their order again ([`Band::settle`]).
    pub fn settle(&mut self) {
        for b in self.module.bands() {
            b.settle(&mut self.values);
        }
    }

    /// Whether `now`, the module as it is saved today, is another one than
    /// the photo's copy: when it was made says nothing.
    pub fn outdated(&self, now: &Module) -> bool {
        self.module != Module { made: self.module.made, ..now.clone() }
    }

    /// Take `now` in place of the photo's copy: a slider of the same name
    /// keeps its value, a new one stands at its default.
    pub fn renew(&mut self, now: &Module) {
        let had = |name: &str| self.module.params.iter().zip(&self.values).find(|(p, _)| p.name == name).map(|(_, v)| *v);
        self.values = now.params.iter().map(|p| had(&p.name).map_or(p.default, |v| v.clamp(p.lo, p.hi))).collect();
        self.module = now.clone();
        self.settle();
    }

    /// The photo was turned: its painted area and its placed point turn too.
    pub(crate) fn turn(&mut self, o: rawler::Orientation) {
        if let Some(area) = self.area.as_mut() {
            area.turn(o);
        }
        if let Some((x, y)) = self.module.point() {
            let (nx, ny) = crate::render::orient_point(o, self.values[x] as f32, self.values[y] as f32);
            (self.values[x], self.values[y]) = (f64::from(nx), f64::from(ny));
        }
    }
}

/// The recipe's own clamp for its modules: at most [`APPLIED_MAX`], one of a
/// name, each passing the module check, every slider inside its range (a
/// missing or non-finite one at its default).
pub fn clamp(list: &mut Vec<Applied>) {
    let mut seen: Vec<String> = Vec::new();
    list.retain(|a| {
        let keep = a.module.check().is_ok() && !seen.contains(&a.module.name);
        seen.push(a.module.name.clone());
        keep
    });
    list.truncate(APPLIED_MAX);
    for a in list {
        a.values.resize(a.module.params.len(), f64::NAN);
        for (v, p) in a.values.iter_mut().zip(&a.module.params) {
            *v = if v.is_finite() { v.clamp(p.lo, p.hi) } else { p.default };
            if !p.choices.is_empty() {
                *v = v.round();
            }
            if p.role == Some(Role::Peek) {
                *v = 0.0;
            }
        }
        a.settle();
        if a.area.as_ref().is_some_and(|x| !x.fits()) {
            a.area = None;
        }
    }
}

/// Why the modules of `list` cannot run on `px` pixels in the memory free
/// now, `None` when they can. A render that returns a file asks first: a
/// picture without an effect the photo carries is not the photo.
pub fn memory_refusal(list: &[Applied], px: u64) -> Option<String> {
    list.iter().filter(|a| a.on).find_map(|a| super::memory_refusal(&a.module, &a.module.check().ok()?, px))
}

/// [`render_in`] on a picture in the frame the areas were painted in.
pub fn render(img: DynamicImage, list: &[Applied]) -> DynamicImage {
    render_in(img, list, &|area| area)
}

/// Run every module that is on over `img`, in order, each inside its own
/// painted area, which `warp` carries into `img`'s frame. A module whose
/// values the check refuses, or whose area cannot be read, changes nothing.
pub fn render_in(img: DynamicImage, list: &[Applied], warp: &dyn Fn(image::GrayImage) -> image::GrayImage) -> DynamicImage {
    let ready: Vec<_> = list.iter().filter(|a| a.on).filter_map(|a| Some((a, a.module.check().ok()?))).collect();
    if ready.is_empty() || img.width() == 0 || img.height() == 0 {
        return img;
    }
    let deep = !matches!(img, DynamicImage::ImageRgb8(_));
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut px: Vec<[f32; 3]> = if deep {
        img.into_rgb16().pixels().map(|p| p.0.map(|v| f32::from(v) / 65535.0)).collect()
    } else {
        img.into_rgb8().pixels().map(|p| p.0.map(|v| f32::from(v) / 255.0)).collect()
    };
    let peeked = PEEKED.with_borrow(Clone::clone);
    for (a, checked) in ready {
        let area = match &a.area {
            None => vec![1.0f32; w * h],
            Some(x) => match x.weights(w, h, warp) {
                Some(v) => v,
                None => continue,
            },
        };
        let mut values = a.values.clone();
        if let Some(p) = a.module.role(Role::Peek).filter(|_| peeked.as_deref() == Some(a.module.name.as_str())) {
            values[p] = 1.0;
        }
        if let Ok(done) = crate::formula::apply(&checked, &px, w, h, &area, &values) {
            px = done.px;
        }
    }
    if deep {
        DynamicImage::ImageRgb16(image::ImageBuffer::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize].map(crate::render::to_u16))))
    } else {
        DynamicImage::ImageRgb8(image::ImageBuffer::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize].map(crate::render::to_u8))))
    }
}

thread_local! {
    /// The module this thread's renders show the workings of ([`with_peek`]).
    static PEEKED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Run `f` with the module `name` drawn as its [`Role::Peek`] shows it: the
/// canvas's preview while the photographer holds that eye open. The recipe
/// never carries it, so no export, thumbnail or saved photo can.
pub fn with_peek<R>(name: Option<String>, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PEEKED.set(self.0.take());
        }
    }
    let _restore = Restore(PEEKED.replace(name));
    f()
}

thread_local! {
    /// The modules of the photo this thread analyses ([`with_photo_modules`]).
    static ON_THE_PHOTO: std::cell::RefCell<Vec<Applied>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The modules an analysis from the photo's initial develop keeps: those the
/// photographer has on the photo now ([`with_photo_modules`]), none otherwise.
pub fn photo_modules() -> Vec<Applied> {
    ON_THE_PHOTO.with_borrow(Clone::clone)
}

/// Run `f` as the analysis of a photo that carries `list`: an analysis starts
/// over from the photo, and which plug-ins are switched on is the
/// photographer's choice, not part of the look it replaces. This thread only,
/// restored on the way out (`library::with_library`'s own shape).
pub fn with_photo_modules<R>(list: Vec<Applied>, f: impl FnOnce() -> R) -> R {
    struct Restore(Vec<Applied>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ON_THE_PHOTO.set(std::mem::take(&mut self.0));
        }
    }
    let _restore = Restore(ON_THE_PHOTO.replace(list));
    f()
}

/// The wire name of parameter `p` of a module: `module.<module>.<parameter>`.
/// A module's name holds no dot and a parameter's neither, so it splits back.
fn control_name(a: &Applied, p: usize) -> String {
    format!("module.{}.{}", a.module.name, a.module.params[p].name)
}

/// Whether the AI and the reverse fit may move slider `p`: one that does
/// something now, and not a choice, which is the photographer's own, nor the
/// soft end of a band, which follows its edge.
fn movable(a: &Applied, p: usize) -> bool {
    let q = &a.module.params[p];
    q.choices.is_empty() && q.role != Some(Role::Peek) && a.module.live(p, &a.values) && !a.module.bands().iter().any(|b| p == b.at || p == b.at + 3)
}

/// The sliders an AI edit may set: those of the modules switched ON on the
/// photo, by wire name. None on, none offered.
pub fn control_names(list: &[Applied]) -> Vec<String> {
    list.iter().filter(|a| a.on).flat_map(|a| (0..a.module.params.len()).filter(|&p| movable(a, p)).map(|p| control_name(a, p))).collect()
}

/// Where `control` stands in `list`: the module's index and the slider's.
pub fn locate(list: &[Applied], control: &str) -> Option<(usize, usize)> {
    list.iter().enumerate().filter(|(_, a)| a.on).find_map(|(i, a)| (0..a.module.params.len()).find(|&p| movable(a, p) && control_name(a, p) == control).map(|p| (i, p)))
}

/// The request's paragraph on the modules switched on; `None` without any,
/// so a photo that uses none asks what it always asked. The titles and
/// descriptions are the photographer's words, bounded and fenced as such.
pub fn request_words(list: &[Applied]) -> Option<String> {
    use crate::advisor::BoundedUntrustedText as Bounded;
    let mut lines: Vec<String> = Vec::new();
    for a in list.iter().filter(|a| a.on) {
        lines.push(format!("- \"{}\": {}", Bounded::new(&a.module.title, 256, &[]), Bounded::new(&a.module.description, super::DESCRIPTION_MAX_BYTES, &[])));
        for (i, (p, v)) in a.module.params.iter().zip(&a.values).enumerate().filter(|(i, _)| movable(a, *i)) {
            lines.push(format!("  {} ({}): {}..{}, now {v}", control_name(a, i), Bounded::new(&p.title, 256, &[]), p.lo, p.hi));
        }
    }
    (!lines.is_empty()).then(|| {
        format!(
            "PLUG-INS the photographer switched on for this photograph, drawn over the finished picture. Their sliders are \
global controls like the others: set one in \"global\" by its name where the brief is served by it, and leave the rest.\n{}",
            lines.join("\n")
        )
    })
}

/// One reading of a picture by [`search`].
type Pixels = [[f32; 3]];

/// What [`search`] works with.
pub(crate) struct Ruler<'a> {
    /// The picture with these modules drawn on it.
    pub draw: &'a (dyn Fn(&[Applied]) -> Vec<[f32; 3]> + Sync),
    /// How far a picture is from the target.
    pub err: &'a (dyn Fn(&Pixels) -> f32 + Sync),
    /// What a module brings: the picture with it, then without.
    pub gain: &'a (dyn Fn(&Pixels, &Pixels) -> f32 + Sync),
    /// The least gain that keeps a module on.
    pub quantum: f32,
}

/// One step [`search`] tries: a module, and what it sets of its sliders.
type Try = (usize, Vec<(usize, f64)>);

/// The parts of a module's effect [`search`] tries while it looks for the
/// effect's shape.
const DOSES: [f32; 8] = [0.03, 0.06, 0.12, 0.2, 0.35, 0.55, 0.8, 1.0];

/// The sliders of the modules that are on, set so that the picture is closest
/// to the target. The SHAPE of the effect is found first, each candidate read
/// at the dose that suits it best: read as drawn, a glow of the right shape
/// that starts too strong is beaten by none at all, the first slider that can
/// put it out does, and every other slider is dead from then on. Then the
/// sliders are set for the effect as it is drawn, beginning with the ONE that
/// brings it closest. A hue and its tint are also tried together: a hue does
/// nothing without a tint, and a tint of the wrong hue only harms. A module whose gain is under the quantum is switched off.
/// Returns the list and its error.
pub(crate) fn search(start: &[Applied], ruler: &Ruler) -> (Vec<Applied>, f32) {
    use rayon::prelude::*;
    let Ruler { draw, err, gain, quantum } = *ruler;
    let mut best = start.to_vec();
    let on: Vec<usize> = (0..start.len()).filter(|&i| start[i].on).collect();
    let mut none = start.to_vec();
    none.iter_mut().for_each(|a| a.on = false);
    let bare = draw(&none);
    let drawn = |list: &[Applied]| err(&draw(list));
    let shaped = |list: &[Applied]| {
        let full = draw(list);
        DOSES.iter().map(|d| err(&bare.iter().zip(&full).map(|(a, b)| std::array::from_fn(|c| a[c] + d * (b[c] - a[c]))).collect::<Vec<_>>())).fold(f32::INFINITY, f32::min)
    };
    let sliders: Vec<(usize, usize)> = on.iter().flat_map(|&i| (0..start[i].module.params.len()).filter(move |&p| movable(&start[i], p)).map(move |p| (i, p))).collect();
    let range = |(i, p): (usize, usize)| (start[i].module.params[p].lo, start[i].module.params[p].hi);
    let grid = |at: (usize, usize), n: u32| -> Vec<Try> {
        let (lo, hi) = range(at);
        (0..=n).map(|k| (at.0, vec![(at.1, lo + (hi - lo) * f64::from(k) / f64::from(n))])).collect()
    };
    let tinted: Vec<Try> = on
        .iter()
        .filter_map(|&i| Some((i, start[i].module.role(Role::Hue)?, start[i].module.role(Role::Tint)?)))
        .flat_map(|(i, h, t)| {
            let full = start[i].module.params[t].hi;
            (0..12).flat_map(move |k| [0.25, 0.6].map(|part| (i, vec![(h, f64::from(k) * 30.0), (t, full * part)])))
        })
        .collect();
    // The best of `tries` takes the place of `best` when it is closer; the
    // tries run side by side, and the first of equals wins whatever the order
    // they end in.
    let attempt = |best: &mut Vec<Applied>, low: &mut f32, tries: Vec<Try>, read: &(dyn Fn(&[Applied]) -> f32 + Sync)| {
        let read: Vec<(Vec<Applied>, f32)> = tries
            .into_par_iter()
            .map(|(i, set)| {
                let mut next = best.clone();
                for (p, v) in set {
                    next[i].values[p] = v;
                }
                next[i].settle();
                let e = read(&next);
                (next, e)
            })
            .collect();
        for (next, e) in read {
            if e < *low {
                (*best, *low) = (next, e);
            }
        }
    };
    let mut low = f32::INFINITY;
    for (as_drawn, first) in [(false, true), (false, false), (true, true), (true, false)] {
        let read: &(dyn Fn(&[Applied]) -> f32 + Sync) = if as_drawn { &drawn } else { &shaped };
        if first {
            low = read(&best);
        }
        if as_drawn && first {
            attempt(&mut best, &mut low, sliders.iter().flat_map(|&at| grid(at, 16)).collect(), read);
        }
        if first {
            attempt(&mut best, &mut low, tinted.clone(), read);
        }
        for &at in &sliders {
            let (lo, hi) = range(at);
            if first {
                attempt(&mut best, &mut low, grid(at, 6), read);
            }
            let mut step = (hi - lo) / if first { 12.0 } else { 24.0 };
            for _ in 0..3 {
                let now = best[at.0].values[at.1];
                attempt(&mut best, &mut low, [(now - step).max(lo), (now + step).min(hi)].map(|v| (at.0, vec![(at.1, v)])).to_vec(), read);
                step /= 2.0;
            }
        }
    }
    for &i in &on {
        let mut without = best.clone();
        without[i].on = false;
        let px = draw(&without);
        let g = gain(&draw(&best), &px);
        // Below the quantum, or not a number: nothing it can show for itself.
        if g.is_nan() || g < quantum {
            // Off, at the sliders it came with: the search moved them for nothing.
            without[i].values = start[i].values.clone();
            (best, low) = (without, err(&px));
        }
    }
    (best, low)
}
