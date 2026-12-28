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
/// something now, and not a choice, which is the photographer's own.
fn movable(a: &Applied, p: usize) -> bool {
    let q = &a.module.params[p];
    q.choices.is_empty() && q.role != Some(Role::Peek) && a.module.live(p, &a.values)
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

/// How many times the search goes over every slider.
const SEARCH_ROUNDS: usize = 3;

/// The sliders of the modules that are on, set so that `err` of the picture
/// is lowest: a grid over each slider in turn, then halving steps around the
/// best. A module whose absence is no worse by `quantum` is switched off.
/// Returns the list and its error.
pub(crate) fn search(start: &[Applied], quantum: f32, err: &dyn Fn(&[Applied]) -> f32) -> (Vec<Applied>, f32) {
    let mut best = start.to_vec();
    let mut low = err(&best);
    let attempt = |best: &mut Vec<Applied>, low: &mut f32, i: usize, p: usize, v: f64| {
        let mut next = best.clone();
        next[i].values[p] = v;
        let e = err(&next);
        if e < *low {
            (*best, *low) = (next, e);
        }
    };
    let on: Vec<usize> = (0..start.len()).filter(|&i| start[i].on).collect();
    for round in 0..SEARCH_ROUNDS {
        for &i in &on {
            for p in (0..start[i].module.params.len()).filter(|&p| movable(&start[i], p)) {
                let (lo, hi) = (start[i].module.params[p].lo, start[i].module.params[p].hi);
                if round == 0 {
                    for k in 0..=6 {
                        attempt(&mut best, &mut low, i, p, lo + (hi - lo) * f64::from(k) / 6.0);
                    }
                }
                let mut step = (hi - lo) / 12.0 / f64::from(1 << round);
                for _ in 0..3 {
                    let at = best[i].values[p];
                    attempt(&mut best, &mut low, i, p, (at - step).max(lo));
                    attempt(&mut best, &mut low, i, p, (at + step).min(hi));
                    step /= 2.0;
                }
            }
        }
    }
    for &i in &on {
        let mut without = best.clone();
        without[i].on = false;
        let e = err(&without);
        if e - low < quantum {
            // Off, at the sliders it came with: the search moved them for nothing.
            without[i].values = start[i].values.clone();
            (best, low) = (without, e);
        }
    }
    (best, low)
}
