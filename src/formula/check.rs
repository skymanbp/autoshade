//! The check every script passes before anything runs: names, functions,
//! arguments, types, the numbers that must be known before the run, the
//! limits — and, from liveness over the straight-line script and the
//! evaluator's own temporaries, the most planes alive at once.

use std::collections::HashMap;

use super::parse::{parse, Expr, Op};
use super::{refusal, Refusal, Ty, Why, CURVE_POINTS_MAX, CURVE_POINTS_MIN, GIVEN, RADIUS_MAX, SCRIPT_MAX_BYTES, STATEMENTS_MAX};

/// One numeric parameter as the check sees it: its name, its range and its
/// default (the values the check tries the script's constants at).
#[derive(Debug, Clone, Copy)]
pub struct ParamSpec<'a> {
    pub name: &'a str,
    pub lo: f64,
    pub hi: f64,
    pub default: f64,
}

/// A name the script is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Given {
    Src,
    R,
    G,
    B,
    X,
    Y,
    Area,
}

/// The functions of the language ([`super::FUNCTIONS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Func {
    Abs,
    Sqrt,
    Exp,
    Log,
    Sin,
    Cos,
    Enc,
    Lin,
    Pow,
    Min,
    Max,
    Atan2,
    Clamp,
    Mix,
    Smoothstep,
    Where,
    Luma,
    Rgb,
    Red,
    Green,
    Blue,
    Oklab,
    FromOklab,
    Blur,
    Streak,
    Rays,
    Curve,
    Noise,
    Mean,
    Percentile,
}

impl Func {
    fn of(name: &str) -> Option<Func> {
        use Func::*;
        Some(match name {
            "abs" => Abs,
            "sqrt" => Sqrt,
            "exp" => Exp,
            "log" => Log,
            "sin" => Sin,
            "cos" => Cos,
            "enc" => Enc,
            "lin" => Lin,
            "pow" => Pow,
            "min" => Min,
            "max" => Max,
            "atan2" => Atan2,
            "clamp" => Clamp,
            "mix" => Mix,
            "smoothstep" => Smoothstep,
            "where" => Where,
            "luma" => Luma,
            "rgb" => Rgb,
            "red" => Red,
            "green" => Green,
            "blue" => Blue,
            "oklab" => Oklab,
            "from_oklab" => FromOklab,
            "blur" => Blur,
            "streak" => Streak,
            "rays" => Rays,
            "curve" => Curve,
            "noise" => Noise,
            "mean" => Mean,
            "percentile" => Percentile,
            _ => return None,
        })
    }

    /// The number of arguments of an element-wise function, `None` for the
    /// others.
    pub(super) fn elementwise(self) -> Option<usize> {
        use Func::*;
        match self {
            Abs | Sqrt | Exp | Log | Sin | Cos | Enc | Lin => Some(1),
            Pow | Min | Max | Atan2 => Some(2),
            Clamp | Mix | Smoothstep | Where => Some(3),
            _ => None,
        }
    }
}

/// A checked expression, every name resolved and every type known.
#[derive(Debug, Clone)]
pub(super) enum Node {
    Lit(f64),
    Param(usize),
    Slot(usize, Ty),
    Neg(Box<Node>, Ty),
    Bin(Op, Box<Node>, Box<Node>, Ty),
    Call(Func, Vec<Node>, Ty),
}

impl Node {
    pub(super) fn ty(&self) -> Ty {
        match self {
            Node::Lit(_) | Node::Param(_) => Ty::Num,
            Node::Slot(_, t) | Node::Neg(_, t) | Node::Bin(.., t) | Node::Call(.., t) => *t,
        }
    }

    /// Known before the run: numbers, parameters, and the arithmetic and
    /// element-wise functions of them.
    fn constant(&self) -> bool {
        match self {
            Node::Lit(_) | Node::Param(_) => true,
            Node::Slot(..) => false,
            Node::Neg(x, _) => x.constant(),
            Node::Bin(_, a, b, _) => a.constant() && b.constant(),
            Node::Call(f, args, _) => f.elementwise().is_some() && args.iter().all(Node::constant),
        }
    }
}

/// One element-wise function or operator on numbers — the one definition
/// the evaluator applies to every pixel and the check to the constants.
pub(super) fn elem(f: Func, a: &[f32]) -> f32 {
    use Func::*;
    match f {
        Abs => a[0].abs(),
        Sqrt => a[0].sqrt(),
        Exp => a[0].exp(),
        Log => a[0].ln(),
        Sin => a[0].sin(),
        Cos => a[0].cos(),
        Enc => crate::render::linear_to_srgb(a[0]),
        Lin => crate::render::srgb_to_linear(a[0]),
        Pow => a[0].powf(a[1]),
        Min => a[0].min(a[1]),
        Max => a[0].max(a[1]),
        Atan2 => a[0].atan2(a[1]),
        Clamp => a[0].max(a[1]).min(a[2]),
        Mix => a[0] + (a[1] - a[0]) * a[2],
        Smoothstep => {
            let (lo, hi, v) = (a[0], a[1], a[2]);
            if hi == lo {
                return if v >= lo { 1.0 } else { 0.0 };
            }
            let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }
        Where => {
            if a[0] != 0.0 {
                a[1]
            } else {
                a[2]
            }
        }
        _ => f32::NAN,
    }
}

pub(super) fn op(o: Op, a: f32, b: f32) -> f32 {
    let truth = |c: bool| if c { 1.0 } else { 0.0 };
    match o {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div => a / b,
        Op::Lt => truth(a < b),
        Op::Gt => truth(a > b),
        Op::Le => truth(a <= b),
        Op::Ge => truth(a >= b),
    }
}

/// A constant node's value under the parameters `p`.
pub(super) fn num(n: &Node, p: &[f64]) -> f32 {
    match n {
        Node::Lit(v) => *v as f32,
        Node::Param(i) => p.get(*i).copied().unwrap_or(f64::NAN) as f32,
        Node::Neg(x, _) => -num(x, p),
        Node::Bin(o, a, b, _) => op(*o, num(a, p), num(b, p)),
        Node::Call(f, args, _) => {
            let v: Vec<f32> = args.iter().map(|a| num(a, p)).collect();
            elem(*f, &v)
        }
        Node::Slot(..) => f32::NAN,
    }
}

/// One checked statement: its line, the slot it assigns, its expression,
/// the given names first used here (materialized before it runs), and the
/// slots whose last use it is (freed after it).
#[derive(Debug, Clone)]
pub(super) struct CStmt {
    pub line: usize,
    pub slot: usize,
    pub node: Node,
    pub materialize: Vec<(usize, Given)>,
    pub drop_after: Vec<usize>,
}

/// A script that passed the check, ready to run.
#[derive(Debug, Clone)]
pub struct Checked {
    pub(super) stmts: Vec<CStmt>,
    pub(super) out_slot: usize,
    pub(super) slots: usize,
    /// Each statement's name and the type of what it assigns, in order.
    pub types: Vec<(String, Ty)>,
    /// The most planes alive at once while it runs (an image is 3): the
    /// assigned and given values alive, the evaluator's temporaries and the
    /// blur's own scratch — not the frame read in, the area or the result
    /// written out.
    pub peak_planes: usize,
    pub(super) params: usize,
}

struct Resolver<'a> {
    params: &'a [ParamSpec<'a>],
    scope: HashMap<String, usize>,
    slot_ty: Vec<Ty>,
    last: Vec<usize>,
    given: [Option<usize>; 7],
    stmt: usize,
    line: usize,
    materialize: Vec<(usize, Given)>,
    assigned_later: Vec<String>,
}

fn given_of(name: &str) -> Option<(usize, Given, Ty)> {
    let g = match name {
        "src" => (Given::Src, Ty::Image),
        "r" => (Given::R, Ty::Plane),
        "g" => (Given::G, Ty::Plane),
        "b" => (Given::B, Ty::Plane),
        "x" => (Given::X, Ty::Plane),
        "y" => (Given::Y, Ty::Plane),
        "area" => (Given::Area, Ty::Plane),
        _ => return None,
    };
    GIVEN.iter().position(|n| *n == name).map(|i| (i, g.0, g.1))
}

impl Resolver<'_> {
    fn err(&self, why: Why) -> Refusal {
        refusal(Some(self.line), why)
    }

    fn use_slot(&mut self, s: usize) -> Node {
        self.last[s] = self.stmt;
        Node::Slot(s, self.slot_ty[s])
    }

    fn name(&mut self, n: &str) -> Result<Node, Refusal> {
        if let Some(&s) = self.scope.get(n) {
            return Ok(self.use_slot(s));
        }
        if let Some(i) = self.params.iter().position(|p| p.name == n) {
            return Ok(Node::Param(i));
        }
        if let Some((k, g, t)) = given_of(n) {
            let s = match self.given[k] {
                Some(s) => s,
                None => {
                    let s = self.slot_ty.len();
                    self.slot_ty.push(t);
                    self.last.push(self.stmt);
                    self.given[k] = Some(s);
                    self.materialize.push((s, g));
                    s
                }
            };
            return Ok(self.use_slot(s));
        }
        if self.assigned_later.iter().any(|a| a == n) {
            return Err(self.err(Why::UseBeforeAssign(n.to_string())));
        }
        Err(self.err(Why::UnknownName(n.to_string())))
    }

    fn expr(&mut self, e: &Expr) -> Result<Node, Refusal> {
        Ok(match e {
            Expr::Num(v) => Node::Lit(*v),
            Expr::Name(n) => self.name(n)?,
            Expr::Neg(x) => {
                let x = self.expr(x)?;
                let t = x.ty();
                Node::Neg(Box::new(x), t)
            }
            Expr::Bin(o, a, b) => {
                let (a, b) = (self.expr(a)?, self.expr(b)?);
                let t = a.ty().max(b.ty());
                Node::Bin(*o, Box::new(a), Box::new(b), t)
            }
            Expr::Call(name, args) => self.call(name, args)?,
        })
    }

    fn arity(&self, name: &str, want: &str, ok: bool, got: usize) -> Result<(), Refusal> {
        if ok { Ok(()) } else { Err(self.err(Why::Arity { function: name.to_string(), want: want.to_string(), got })) }
    }

    fn want(&self, what: String, want: &'static str, got: Ty, ok: bool) -> Result<(), Refusal> {
        if ok { Ok(()) } else { Err(self.err(Why::Type { what, want, got })) }
    }

    fn constant(&self, what: String, n: &Node) -> Result<(), Refusal> {
        if n.constant() { Ok(()) } else { Err(self.err(Why::NotKnownBeforeRun(what))) }
    }

    fn call(&mut self, name: &str, raw: &[Expr]) -> Result<Node, Refusal> {
        use Func::*;
        let Some(f) = Func::of(name) else { return Err(self.err(Why::UnknownFunction(name.to_string()))) };
        let n = raw.len();
        if f == Noise {
            self.arity(name, "1", n == 1, n)?;
            return match raw[0] {
                Expr::Num(v) if v.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&v) => Ok(Node::Call(Noise, vec![Node::Lit(v)], Ty::Plane)),
                _ => Err(self.err(Why::Seed("the seed of noise must be a whole number from 0, written in the script".into()))),
            };
        }
        let args: Vec<Node> = raw.iter().map(|e| self.expr(e)).collect::<Result<_, _>>()?;
        let t0 = args.first().map_or(Ty::Num, Node::ty);
        let pixels = |t: Ty| t != Ty::Num;
        let ty = match f {
            _ if f.elementwise().is_some() => {
                let k = f.elementwise().unwrap_or(1);
                self.arity(name, &k.to_string(), n == k, n)?;
                args.iter().map(Node::ty).max().unwrap_or(Ty::Num)
            }
            Luma | Red | Green | Blue | Oklab | FromOklab => {
                self.arity(name, "1", n == 1, n)?;
                self.want(format!("the argument of {name}"), "an image", t0, t0 == Ty::Image)?;
                if matches!(f, Oklab | FromOklab) { Ty::Image } else { Ty::Plane }
            }
            Rgb => {
                self.arity(name, "3", n == 3, n)?;
                for a in &args {
                    self.want(format!("each argument of {name}"), "a number or a plane", a.ty(), a.ty() != Ty::Image)?;
                }
                Ty::Image
            }
            Blur => {
                self.arity(name, "2", n == 2, n)?;
                self.want("what blur blurs".into(), "a plane or an image", t0, pixels(t0))?;
                self.constant("the radius of blur".into(), &args[1])?;
                t0
            }
            Streak | Rays => {
                let k = if f == Streak { 3 } else { 4 };
                self.arity(name, &k.to_string(), n == k, n)?;
                self.want(format!("what {name} drags"), "a plane or an image", t0, pixels(t0))?;
                for a in &args[1..] {
                    self.constant(format!("the numbers of {name}"), a)?;
                }
                t0
            }
            Curve => {
                let points = n.saturating_sub(1) / 2;
                let ok = n % 2 == 1 && (CURVE_POINTS_MIN..=CURVE_POINTS_MAX).contains(&points);
                if !ok {
                    return Err(self.err(Why::CurveArity { got: n }));
                }
                for a in &args[1..] {
                    self.constant("the points of curve".into(), a)?;
                }
                t0
            }
            Mean => {
                self.arity(name, "1", n == 1, n)?;
                self.want(format!("the argument of {name}"), "a plane or an image", t0, pixels(t0))?;
                Ty::Num
            }
            Percentile => {
                self.arity(name, "2", n == 2, n)?;
                self.want(format!("the argument of {name}"), "a plane or an image", t0, pixels(t0))?;
                self.constant("the p of percentile".into(), &args[1])?;
                Ty::Num
            }
            _ => Ty::Num,
        };
        Ok(Node::Call(f, args, ty))
    }
}

/// The constants a run reads — blur radii, curve points, percentiles —
/// within their ranges under the parameters `p`. The check tries the
/// defaults; a run tries its own values before any pixel is read.
pub(super) fn bind(stmts: &[CStmt], p: &[f64]) -> Result<(), Refusal> {
    fn walk(n: &Node, p: &[f64], line: usize) -> Result<(), Refusal> {
        let out = |what: &str, value: f32, range: &str| Err(refusal(Some(line), Why::OutOfRange { what: what.into(), value: f64::from(value), range: range.into() }));
        match n {
            Node::Lit(_) | Node::Param(_) | Node::Slot(..) => Ok(()),
            Node::Neg(x, _) => walk(x, p, line),
            Node::Bin(_, a, b, _) => walk(a, p, line).and(walk(b, p, line)),
            Node::Call(f, args, _) => {
                for a in args {
                    walk(a, p, line)?;
                }
                match f {
                    Func::Blur => {
                        let r = num(&args[1], p);
                        let inside = r > 0.0 && f64::from(r) <= RADIUS_MAX;
                        if !inside {
                            return out("the radius of blur", r, "(0, 500] thousandths of the long edge");
                        }
                    }
                    Func::Streak => {
                        let (degrees, length) = (num(&args[1], p), num(&args[2], p));
                        if !degrees.is_finite() {
                            return Err(refusal(Some(line), Why::NotFinite { what: "the degrees of streak".into(), value: f64::from(degrees) }));
                        }
                        if !(length > 0.0 && f64::from(length) <= RADIUS_MAX) {
                            return out("the length of streak", length, "(0, 500] thousandths of the long edge");
                        }
                    }
                    Func::Rays => {
                        for (k, what) in [(1, "the across of rays"), (2, "the down of rays")] {
                            let v = num(&args[k], p);
                            if !(-2.0..=3.0).contains(&v) {
                                return out(what, v, "-2..3");
                            }
                        }
                        let reach = num(&args[3], p);
                        if !(0.01..=0.98).contains(&reach) {
                            return out("the reach of rays", reach, "0.01..0.98");
                        }
                    }
                    Func::Percentile => {
                        let v = num(&args[1], p);
                        if !(0.0..=100.0).contains(&v) {
                            return out("the p of percentile", v, "0..100");
                        }
                    }
                    Func::Curve => {
                        let all: Vec<f32> = args[1..].iter().map(|a| num(a, p)).collect();
                        if let Some(v) = all.iter().find(|v| !v.is_finite()) {
                            return Err(refusal(Some(line), Why::NotFinite { what: "a point of curve".into(), value: f64::from(*v) }));
                        }
                        let xs: Vec<f32> = all.iter().step_by(2).copied().collect();
                        if let Some(w) = xs.windows(2).find(|w| w[1] <= w[0]) {
                            return Err(refusal(Some(line), Why::NotRising { value: f64::from(w[1]) }));
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
        }
    }
    stmts.iter().try_for_each(|s| walk(&s.node, p, s.line))
}

/// The planes a node holds while it is worked out (its peak) and the planes
/// of its result when that is a new value (0 when it is a name's value).
/// The evaluator works the same way (`eval.rs`): the arguments in order,
/// each kept while the next is worked out, then the result beside them.
fn cost(n: &Node) -> (usize, usize) {
    let args: &[Node] = match n {
        Node::Lit(_) | Node::Param(_) | Node::Slot(..) => return (0, 0),
        Node::Neg(x, _) => std::slice::from_ref(x.as_ref()),
        Node::Bin(_, a, b, _) => return seq(&[a.as_ref(), b.as_ref()], n.ty().planes()),
        Node::Call(_, args, _) => args,
    };
    match n {
        // As the blur; a streak also holds its one way beside the other.
        Node::Call(Func::Streak | Func::Rays, ..) => {
            let (pk, owned) = cost(&args[0]);
            let ch = args[0].ty().planes();
            let scratch = if matches!(n, Node::Call(Func::Streak, ..)) { 2 } else { 1 };
            (pk.max(owned + ch + scratch), ch)
        }
        Node::Call(Func::Blur, ..) => {
            let (pk, owned) = cost(&args[0]);
            let ch = args[0].ty().planes();
            // Each channel: blur_plane's output and one intermediate plane
            // beside the channels done before it.
            (pk.max(owned + ch + 1), ch)
        }
        Node::Call(Func::Noise, ..) => (1, 1),
        Node::Call(Func::Mean, ..) => {
            let (pk, owned) = cost(&args[0]);
            (pk.max(owned), 0)
        }
        Node::Call(Func::Percentile, ..) => {
            let (pk, owned) = cost(&args[0]);
            // The sorted copy of the values.
            (pk.max(owned + args[0].ty().planes()), 0)
        }
        // A curve's points are numbers: only its first argument holds pixels.
        Node::Call(Func::Curve, ..) => seq(&[&args[0]], n.ty().planes()),
        _ => seq(&args.iter().collect::<Vec<_>>(), n.ty().planes()),
    }
}

fn seq(args: &[&Node], out: usize) -> (usize, usize) {
    let (mut peak, mut held) = (0, 0);
    for a in args {
        let (pk, owned) = cost(a);
        peak = peak.max(held + pk);
        held += owned;
    }
    (peak.max(held + out), out)
}

/// Check `script` with these parameters: refused with the first reason, or
/// ready to run with its types and the most planes alive at once.
pub fn check(script: &str, params: &[ParamSpec<'_>]) -> Result<Checked, Refusal> {
    if script.len() > SCRIPT_MAX_BYTES {
        return Err(refusal(None, Why::TooLong { bytes: script.len() }));
    }
    let stmts = parse(script)?;
    if stmts.len() > STATEMENTS_MAX {
        return Err(refusal(None, Why::TooManyStatements { n: stmts.len() }));
    }
    let mut r = Resolver {
        params,
        scope: HashMap::new(),
        slot_ty: Vec::new(),
        last: Vec::new(),
        given: [None; 7],
        stmt: 0,
        line: 0,
        materialize: Vec::new(),
        assigned_later: stmts.iter().map(|s| s.name.clone()).collect(),
    };
    let mut out = Vec::with_capacity(stmts.len());
    let mut types = Vec::with_capacity(stmts.len());
    for (k, st) in stmts.iter().enumerate() {
        r.stmt = k;
        r.line = st.line;
        if GIVEN.contains(&st.name.as_str()) || params.iter().any(|p| p.name == st.name) {
            return Err(r.err(Why::Given(st.name.clone())));
        }
        let node = r.expr(&st.expr)?;
        let ty = node.ty();
        let slot = r.slot_ty.len();
        r.slot_ty.push(ty);
        r.last.push(k);
        r.scope.insert(st.name.clone(), slot);
        out.push(CStmt { line: st.line, slot, node, materialize: std::mem::take(&mut r.materialize), drop_after: Vec::new() });
        types.push((st.name.clone(), ty));
    }
    let Some(last) = stmts.last() else { return Err(refusal(None, Why::NoOut)) };
    if last.name != "out" {
        let why = if stmts.iter().any(|s| s.name == "out") { Why::OutNotLast } else { Why::NoOut };
        return Err(refusal(Some(last.line), why));
    }
    let out_slot = out[out.len() - 1].slot;
    let out_ty = r.slot_ty[out_slot];
    if out_ty != Ty::Image {
        return Err(refusal(Some(last.line), Why::OutNotImage(out_ty)));
    }
    r.last[out_slot] = usize::MAX;
    for (s, &k) in r.last.iter().enumerate() {
        if k != usize::MAX {
            out[k].drop_after.push(s);
        }
    }
    let (mut peak, mut live) = (0usize, 0usize);
    for st in &out {
        live += st.materialize.iter().map(|(s, _)| r.slot_ty[*s].planes()).sum::<usize>();
        let (pk, _) = cost(&st.node);
        peak = peak.max(live + pk);
        live += r.slot_ty[st.slot].planes();
        peak = peak.max(live);
        live -= st.drop_after.iter().map(|s| r.slot_ty[*s].planes()).sum::<usize>();
    }
    let defaults: Vec<f64> = params.iter().map(|p| p.default).collect();
    bind(&out, &defaults)?;
    Ok(Checked { stmts: out, out_slot, slots: r.slot_ty.len(), types, peak_planes: peak, params: params.len() })
}
