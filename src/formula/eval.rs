//! The evaluator: a checked script run on a frame, statement by statement.
//! A value is freed after its last use (the check's liveness), and every
//! plane it allocates is counted by a meter — the count a test holds at or
//! under the check's estimate. Every pixel is worked out on its own and
//! every whole-frame number in one fixed order, so the bytes do not depend
//! on the number of threads.

use std::cell::Cell;
use std::rc::Rc;

use rayon::prelude::*;

use super::check::{bind, elem, num, op, Checked, Func, Given, Node};
use super::{Refusal, Ty};

/// The planes alive now and the most there have been.
#[derive(Debug, Default)]
struct Meter {
    live: Cell<usize>,
    peak: Cell<usize>,
}

impl Meter {
    fn add(&self, n: usize) {
        let l = self.live.get() + n;
        self.live.set(l);
        self.peak.set(self.peak.get().max(l));
    }

    fn sub(&self, n: usize) {
        self.live.set(self.live.get().saturating_sub(n));
    }
}

/// One plane the evaluator allocated; its drop is counted.
struct Buf {
    v: Vec<f32>,
    meter: Rc<Meter>,
}

impl Drop for Buf {
    fn drop(&mut self) {
        self.meter.sub(1);
    }
}

#[derive(Clone)]
enum Val {
    Num(f32),
    Plane(Rc<Buf>),
    Image([Rc<Buf>; 3]),
}

/// One operand of an element-wise loop: a number, or a plane's values.
enum Src<'a> {
    K(f32),
    S(&'a [f32]),
}

impl Src<'_> {
    #[inline]
    fn at(&self, i: usize) -> f32 {
        match self {
            Src::K(k) => *k,
            Src::S(s) => s[i],
        }
    }
}

fn channel(v: &Val, c: usize) -> Src<'_> {
    match v {
        Val::Num(k) => Src::K(*k),
        Val::Plane(p) => Src::S(&p.v),
        Val::Image(im) => Src::S(&im[c].v),
    }
}

/// What a run came to.
#[derive(Debug, Clone)]
pub struct Applied {
    /// The pixels, sRGB-encoded as the frame was.
    pub px: Vec<[f32; 3]>,
    /// Pixels where `out` was not finite (they keep the source's value).
    pub nonfinite: usize,
    /// The most planes the evaluator held at once.
    pub planes_held: usize,
}

struct Run<'a> {
    meter: Rc<Meter>,
    w: usize,
    h: usize,
    frame: &'a [[f32; 3]],
    area: &'a [f32],
    params: &'a [f64],
    slots: Vec<Option<Val>>,
}

impl Run<'_> {
    fn n(&self) -> usize {
        self.w * self.h
    }

    fn buf(&self, v: Vec<f32>) -> Rc<Buf> {
        self.meter.add(1);
        Rc::new(Buf { v, meter: Rc::clone(&self.meter) })
    }

    fn plane(&self, f: impl Fn(usize) -> f32 + Sync) -> Rc<Buf> {
        let mut v = vec![0.0f32; self.n()];
        v.par_iter_mut().enumerate().for_each(|(i, o)| *o = f(i));
        self.buf(v)
    }

    /// `f` over `args` per pixel, broadcast to `ty`.
    fn zip(&self, args: &[Val], ty: Ty, f: impl Fn(&[f32]) -> f32 + Sync) -> Val {
        let one = |c: usize| {
            let srcs: Vec<Src<'_>> = args.iter().map(|a| channel(a, c)).collect();
            self.plane(|i| {
                let mut xs = [0.0f32; 3];
                for (k, s) in srcs.iter().enumerate() {
                    xs[k] = s.at(i);
                }
                f(&xs[..srcs.len()])
            })
        };
        match ty {
            Ty::Num => {
                let xs: Vec<f32> = args.iter().map(|a| channel(a, 0).at(0)).collect();
                Val::Num(f(&xs))
            }
            Ty::Plane => Val::Plane(one(0)),
            Ty::Image => Val::Image([one(0), one(1), one(2)]),
        }
    }

    fn given(&self, g: Given) -> Val {
        let (w, h, px) = (self.w, self.h, self.frame);
        let lin = |c: usize| self.plane(|i| crate::render::srgb_to_linear(px[i][c]));
        match g {
            Given::Src => Val::Image([lin(0), lin(1), lin(2)]),
            Given::R => Val::Plane(lin(0)),
            Given::G => Val::Plane(lin(1)),
            Given::B => Val::Plane(lin(2)),
            Given::X => Val::Plane(self.plane(|i| ((i % w) as f32 + 0.5) / w as f32)),
            Given::Y => Val::Plane(self.plane(|i| ((i / w) as f32 + 0.5) / h.max(1) as f32)),
            Given::Area => {
                let area = self.area;
                Val::Plane(self.plane(move |i| area.get(i).copied().unwrap_or(0.0)))
            }
        }
    }

    fn values(v: &Val) -> Vec<&[f32]> {
        match v {
            Val::Num(_) => Vec::new(),
            Val::Plane(p) => vec![&p.v[..]],
            Val::Image(im) => im.iter().map(|b| &b.v[..]).collect(),
        }
    }

    fn eval(&self, n: &Node) -> Val {
        match n {
            Node::Lit(_) | Node::Param(_) => Val::Num(num(n, self.params)),
            Node::Slot(s, _) => self.slots[*s].clone().unwrap_or(Val::Num(f32::NAN)),
            Node::Neg(x, t) => {
                let x = self.eval(x);
                self.zip(&[x], *t, |a| -a[0])
            }
            Node::Bin(o, a, b, t) => {
                let a = self.eval(a);
                let b = self.eval(b);
                self.zip(&[a, b], *t, |x| op(*o, x[0], x[1]))
            }
            Node::Call(f, args, t) => self.call(*f, args, *t),
        }
    }

    fn call(&self, f: Func, args: &[Node], t: Ty) -> Val {
        if f.elementwise().is_some() {
            let vals: Vec<Val> = args.iter().map(|a| self.eval(a)).collect();
            return self.zip(&vals, t, |x| elem(f, x));
        }
        match f {
            Func::Luma => {
                let v = self.eval(&args[0]);
                let (r, g, b) = (channel(&v, 0), channel(&v, 1), channel(&v, 2));
                Val::Plane(self.plane(|i| crate::pair::rec709_luma([r.at(i), g.at(i), b.at(i)])))
            }
            Func::Red | Func::Green | Func::Blue => {
                let c = match f {
                    Func::Red => 0,
                    Func::Green => 1,
                    _ => 2,
                };
                match self.eval(&args[0]) {
                    Val::Image(im) => Val::Plane(Rc::clone(&im[c])),
                    other => other,
                }
            }
            Func::Rgb => {
                let vals: Vec<Val> = args.iter().map(|a| self.eval(a)).collect();
                let ch = |v: &Val| match v {
                    Val::Plane(p) => Rc::clone(p),
                    Val::Num(k) => {
                        let k = *k;
                        self.plane(move |_| k)
                    }
                    Val::Image(im) => Rc::clone(&im[0]),
                };
                Val::Image([ch(&vals[0]), ch(&vals[1]), ch(&vals[2])])
            }
            Func::Oklab | Func::FromOklab => {
                let v = self.eval(&args[0]);
                let (a, b, c) = (channel(&v, 0), channel(&v, 1), channel(&v, 2));
                let to = f == Func::Oklab;
                let one = |k: usize| {
                    self.plane(|i| {
                        let p = [a.at(i), b.at(i), c.at(i)];
                        let q = if to { crate::render::linear_to_oklab(p) } else { crate::render::oklab_to_linear(p) };
                        q[k]
                    })
                };
                Val::Image([one(0), one(1), one(2)])
            }
            Func::Blur => {
                let v = self.eval(&args[0]);
                let radius = num(&args[1], self.params);
                let px = ((f64::from(radius) / 1000.0) * self.w.max(self.h) as f64).round() as usize;
                let one = |p: &[f32]| {
                    if dark(p) {
                        return self.buf(vec![0.0; p.len()]);
                    }
                    // blur_plane's own output and intermediate plane.
                    self.meter.add(2);
                    let out = crate::render::blur_plane(p, self.w, self.h, px);
                    self.meter.sub(2);
                    self.buf(out)
                };
                match &v {
                    Val::Plane(p) => Val::Plane(one(&p.v)),
                    Val::Image(im) => Val::Image([one(&im[0].v), one(&im[1].v), one(&im[2].v)]),
                    Val::Num(k) => Val::Num(*k),
                }
            }
            Func::Streak | Func::Rays => {
                let v = self.eval(&args[0]);
                let k: Vec<f32> = args[1..].iter().map(|a| num(a, self.params)).collect();
                let long = self.w.max(self.h) as f32;
                let one = |p: &[f32]| {
                    if dark(p) {
                        return self.buf(vec![0.0; p.len()]);
                    }
                    // The smear's own planes, its output among them.
                    let held = if f == Func::Streak { 3 } else { 2 };
                    self.meter.add(held);
                    let out = if f == Func::Streak {
                        super::smear::streak(p, self.w, self.h, k[0], k[1] / 1000.0 * long)
                    } else {
                        super::smear::rays(p, self.w, self.h, k[0], k[1], k[2])
                    };
                    self.meter.sub(held);
                    self.buf(out)
                };
                match &v {
                    Val::Plane(p) => Val::Plane(one(&p.v)),
                    Val::Image(im) => Val::Image([one(&im[0].v), one(&im[1].v), one(&im[2].v)]),
                    Val::Num(k) => Val::Num(*k),
                }
            }
            Func::Curve => {
                let v = self.eval(&args[0]);
                let pts: Vec<(f32, f32)> = args[1..].chunks(2).map(|c| (num(&c[0], self.params), num(&c[1], self.params))).collect();
                self.zip(&[v], t, |x| curve(&pts, x[0]))
            }
            Func::Noise => {
                let seed = num(&args[0], self.params) as u64;
                Val::Plane(self.plane(|i| crate::pair::align::img::gauss(seed, i as u64)))
            }
            Func::Mean => {
                let v = self.eval(&args[0]);
                let planes = Self::values(&v);
                let count: usize = planes.iter().map(|p| p.len()).sum();
                let sum: f64 = planes.iter().flat_map(|p| p.iter()).map(|&x| f64::from(x)).sum();
                Val::Num((sum / count.max(1) as f64) as f32)
            }
            Func::Percentile => {
                let v = self.eval(&args[0]);
                let p = f64::from(num(&args[1], self.params));
                let planes = Self::values(&v);
                let mut all: Vec<f32> = Vec::with_capacity(planes.iter().map(|q| q.len()).sum());
                // The sorted copy, as many planes as the value has.
                self.meter.add(planes.len());
                for q in &planes {
                    all.extend_from_slice(q);
                }
                all.sort_unstable_by(f32::total_cmp);
                let at = ((p / 100.0) * (all.len().saturating_sub(1)) as f64).round() as usize;
                let out = all.get(at).copied().unwrap_or(f32::NAN);
                drop(all);
                self.meter.sub(planes.len());
                Val::Num(out)
            }
            _ => Val::Num(f32::NAN),
        }
    }
}

/// A plane of zeros: spreading it gives zeros, so a module that offers two
/// ways of spreading light pays for the one chosen.
fn dark(p: &[f32]) -> bool {
    p.par_iter().all(|v| *v == 0.0)
}

/// Piecewise linear through `pts` (x rising), flat outside them.
fn curve(pts: &[(f32, f32)], x: f32) -> f32 {
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    last.1
}

/// Run `checked` on `frame` (sRGB-encoded, `w × h`) with the parameter
/// `values` (in the order the check was given them) and the step's `area`
/// (0..1 per pixel): `out` clamped to 0..1, blended over the source by the
/// area in linear light, written back encoded. Where the area is 0 the
/// pixel is the source's, bit for bit; where `out` is not finite, too, and
/// it is counted; and so is every value `out` leaves as `src` gave it. Refused before any pixel is touched when a constant is
/// out of its range under these values.
pub fn apply(checked: &Checked, frame: &[[f32; 3]], w: usize, h: usize, area: &[f32], values: &[f64]) -> Result<Applied, Refusal> {
    bind(&checked.stmts, values)?;
    let meter = Rc::new(Meter::default());
    let mut run = Run { meter: Rc::clone(&meter), w, h, frame, area, params: values, slots: vec![None; checked.slots] };
    debug_assert_eq!(values.len(), checked.params);
    for st in &checked.stmts {
        for (s, g) in &st.materialize {
            let v = run.given(*g);
            run.slots[*s] = Some(v);
        }
        let v = run.eval(&st.node);
        run.slots[st.slot] = Some(v);
        for d in &st.drop_after {
            run.slots[*d] = None;
        }
    }
    let out = run.slots[checked.out_slot].take();
    let (or, og, ob) = match &out {
        Some(v) => (channel(v, 0), channel(v, 1), channel(v, 2)),
        None => (Src::K(f32::NAN), Src::K(f32::NAN), Src::K(f32::NAN)),
    };
    let mut px = vec![[0.0f32; 3]; w * h];
    px.par_iter_mut().enumerate().for_each(|(i, o)| {
        let s = frame[i];
        let a = area.get(i).copied().unwrap_or(0.0);
        let v = [or.at(i), og.at(i), ob.at(i)];
        *o = if a <= 0.0 || v.iter().any(|c| !c.is_finite()) {
            s
        } else {
            std::array::from_fn(|c| {
                let t = v[c].clamp(0.0, 1.0);
                let l = crate::render::srgb_to_linear(s[c]);
                let m = if a >= 1.0 { t } else { l + (t - l) * a };
                // A value the script left as it came (the same linear value
                // `src` gave) keeps its encoded value bit for bit: the round
                // trip through linear light is not exact.
                if m == l { s[c] } else { crate::render::linear_to_srgb(m) }
            })
        };
    });
    let nonfinite = (0..w * h).filter(|&i| area.get(i).copied().unwrap_or(0.0) > 0.0 && [or.at(i), og.at(i), ob.at(i)].iter().any(|c| !c.is_finite())).count();
    drop(out);
    drop(run);
    Ok(Applied { px, nonfinite, planes_held: meter.peak.get() })
}
