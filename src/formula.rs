//! The FORMULA language of the Workshop's custom modules: a small
//! straight-line language over whole images, in the manner of PixelMath. A
//! script is lines `name = expression`; the last is `out = …`, an image. No
//! loops, no conditionals other than `where`, no function definitions, no
//! strings, no per-pixel indexing, nothing that reads or writes anything:
//! [`check`] refuses every script that is not of that shape before anything
//! runs, and [`apply`] runs a checked one on a frame.
//!
//! Three types, known before anything runs: a number, a PLANE (one value per
//! pixel) and an IMAGE (red, green and blue planes). Operators `+ - * /`,
//! unary `-`, `< > <= >=` (0 or 1), parentheses; a number goes with a plane
//! or an image, a plane with an image (to each channel), an image with an
//! image channel by channel. Values are LINEAR light, 1.0 the master's white:
//! [`apply`] converts the master in and out (the crate's sRGB transfer),
//! clamps `out` to 0..1, takes the source's pixel where `out` is not finite,
//! and blends `out` over the source by the step's area.
//!
//! Every function is a primitive the app already has, or a plain loop over
//! the pixels ([`FUNCTIONS`]). Nothing here knows the workshop.

#[path = "formula/parse.rs"]
mod parse;

#[path = "formula/check.rs"]
mod check;
pub use check::{check, Checked, ParamSpec};

#[path = "formula/eval.rs"]
mod eval;
pub use eval::{apply, Applied};

#[path = "formula/smear.rs"]
mod smear;

/// The longest script, bytes (the workshop step's own bound on the model's
/// words).
pub const SCRIPT_MAX_BYTES: usize = 2_000;

/// The most statements a script may have.
pub const STATEMENTS_MAX: usize = 64;

/// The largest blur radius, thousandths of the long edge.
pub const RADIUS_MAX: f64 = 500.0;

/// The fewest and the most points of a `curve`.
pub const CURVE_POINTS_MIN: usize = 2;
pub const CURVE_POINTS_MAX: usize = 16;

/// The names a script is given; none of them can be assigned to.
pub const GIVEN: [&str; 7] = ["src", "r", "g", "b", "x", "y", "area"];

/// Every function and its arguments in words, for the planner and the
/// manual: the language is exactly this list.
pub const FUNCTIONS: [(&str, &str); 30] = [
    ("abs", "v"),
    ("sqrt", "v"),
    ("exp", "v"),
    ("log", "v"),
    ("sin", "v"),
    ("cos", "v"),
    ("enc", "v (linear to the sRGB curve)"),
    ("lin", "v (the sRGB curve to linear)"),
    ("pow", "a, b"),
    ("min", "a, b"),
    ("max", "a, b"),
    ("atan2", "a, b"),
    ("clamp", "v, lo, hi"),
    ("mix", "a, b, t"),
    ("smoothstep", "lo, hi, v"),
    ("where", "c, a, b (a where c is not 0, else b)"),
    ("luma", "image (Rec. 709) → plane"),
    ("rgb", "a, b, c (numbers or planes) → image"),
    ("red", "image → plane"),
    ("green", "image → plane"),
    ("blue", "image → plane"),
    ("oklab", "image → image of L, a, b"),
    ("from_oklab", "image of L, a, b → image"),
    ("blur", "v, radius (thousandths of the long edge, up to 500, numbers and parameters only)"),
    ("streak", "v, degrees, length (thousandths of the long edge, up to 500, numbers and parameters only)"),
    ("rays", "v, across, down, reach (a point in fractions of the frame, −2 to 3; reach 0.01 to 0.98; numbers and parameters only)"),
    ("curve", "v, x0, y0, x1, y1, … (2 to 16 points, x rising, flat outside them; numbers and parameters only)"),
    ("noise", "seed (a whole number written in the script) → plane of unit normal values"),
    ("mean", "v → number"),
    ("percentile", "v, p (0 to 100, numbers and parameters only) → number"),
];

/// A value's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    Num,
    Plane,
    Image,
}

impl Ty {
    /// How many planes a value of this type holds.
    pub fn planes(self) -> usize {
        match self {
            Ty::Num => 0,
            Ty::Plane => 1,
            Ty::Image => 3,
        }
    }

    /// The type in words.
    pub fn word(self) -> &'static str {
        match self {
            Ty::Num => "a number",
            Ty::Plane => "a plane",
            Ty::Image => "an image",
        }
    }
}

/// Why a script is refused.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Syntax(String),
    TooLong { bytes: usize },
    TooManyStatements { n: usize },
    UnknownName(String),
    UnknownFunction(String),
    UseBeforeAssign(String),
    Arity { function: String, want: String, got: usize },
    Type { what: String, want: &'static str, got: Ty },
    Given(String),
    NoOut,
    OutNotLast,
    OutNotImage(Ty),
    NotKnownBeforeRun(String),
    OutOfRange { what: String, value: f64, range: String },
    /// A value a run reads that is not a finite number.
    NotFinite { what: String, value: f64 },
    /// A point of `curve` whose x does not rise above the x before it.
    NotRising { value: f64 },
    /// `curve` given a count of arguments other than a value and
    /// [`CURVE_POINTS_MIN`]..=[`CURVE_POINTS_MAX`] (x, y) points.
    CurveArity { got: usize },
    Seed(String),
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Why::Syntax(s) => write!(f, "{s}"),
            Why::TooLong { bytes } => write!(f, "the script is {bytes} bytes, more than {SCRIPT_MAX_BYTES}"),
            Why::TooManyStatements { n } => write!(f, "the script has {n} statements, more than {STATEMENTS_MAX}"),
            Why::UnknownName(n) => write!(f, "\"{n}\" is not a name the script has"),
            Why::UnknownFunction(n) => write!(f, "\"{n}\" is not a function of the language"),
            Why::UseBeforeAssign(n) => write!(f, "\"{n}\" is used before it is assigned"),
            Why::Arity { function, want, got } => write!(f, "{function} takes {want} argument(s), not {got}"),
            Why::Type { what, want, got } => write!(f, "{what} must be {want}, not {}", got.word()),
            Why::Given(n) => write!(f, "\"{n}\" is given to the script and cannot be assigned to"),
            Why::NoOut => write!(f, "the script never assigns out"),
            Why::OutNotLast => write!(f, "the last line must assign out"),
            Why::OutNotImage(t) => write!(f, "out must be an image, not {}", t.word()),
            Why::NotKnownBeforeRun(what) => write!(f, "{what} must be written with numbers and parameters only"),
            Why::OutOfRange { what, value, range } => write!(f, "{what} is {value}, outside {range}"),
            Why::NotFinite { what, value } => write!(f, "{what} is {value}, not a finite number"),
            Why::NotRising { value } => write!(f, "a point of curve is {value}, not above the x before it"),
            Why::CurveArity { got } => write!(
                f,
                "curve takes a value and {CURVE_POINTS_MIN} to {CURVE_POINTS_MAX} points ({} to {} arguments, an odd number), not {got}",
                1 + 2 * CURVE_POINTS_MIN,
                1 + 2 * CURVE_POINTS_MAX
            ),
            Why::Seed(s) => write!(f, "{s}"),
        }
    }
}

/// A refused script: the line (from 1) when the reason belongs to one, and
/// the reason.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub line: Option<usize>,
    pub why: Why,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(n) => write!(f, "line {n}: {}", self.why),
            None => write!(f, "the script: {}", self.why),
        }
    }
}

impl std::error::Error for Refusal {}

fn refusal(line: Option<usize>, why: Why) -> Refusal {
    Refusal { line, why }
}

#[cfg(test)]
#[path = "formula/tests.rs"]
mod tests;
