//! The Workshop's CUSTOM MODULES: photo-editing tools the photographer asks
//! the Workshop to write, kept as named files in the store
//! (`<store>/modules/<name>.json`). A module is a title and a description in
//! the photographer's (the model's) words, up to [`PARAMS_MAX`] numeric
//! parameters, and a script in the formula language ([`crate::formula`]).
//! Every file is checked again whenever it is read: nothing on disk is
//! trusted. Running one reads the card's master pixels as a composite reads
//! A, runs the script, and writes a new master; it reads and writes nothing
//! else, and makes no network call.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::formula::{self, Checked, ParamSpec};

#[path = "custom/builtin.rs"]
pub mod builtin;

#[path = "custom/applied.rs"]
pub mod applied;

#[path = "custom/area.rs"]
pub mod area;

#[path = "custom/presets.rs"]
pub mod presets;

#[path = "custom/shipped.rs"]
pub mod shipped;

/// The file format this build writes and reads.
pub const FORMAT: u32 = 1;

/// The most parameters a module has.
pub const PARAMS_MAX: usize = 24;

/// The most words a parameter chooses among, and the longest of them.
pub const CHOICES_MIN: usize = 2;
pub const CHOICES_MAX: usize = 8;
pub const CHOICE_MAX_CHARS: usize = 32;

/// The longest title, characters, and description, bytes.
pub const TITLE_MAX_CHARS: usize = 64;
pub const DESCRIPTION_MAX_BYTES: usize = 300;

/// The longest parameter name.
pub const PARAM_NAME_MAX: usize = 24;

/// The long edge a new module is tried at before it is kept, px: the
/// advisor's preview edge, the size the planner sees the photograph at.
pub const TRY_EDGE: u32 = crate::pipeline::ADVISOR_PREVIEW_EDGE;

/// One numeric parameter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    pub title: String,
    pub lo: f64,
    pub hi: f64,
    pub default: f64,
    /// The words the value chooses among: value 0 is the first. Empty for a
    /// slider.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    /// What the window adds to the slider ([`Role`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Shown, searched and offered to the AI only while another parameter
    /// has this choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Only>,
}

/// What a parameter is to the window beyond a slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// A hue in degrees: a coloured slider with an eyedropper.
    Hue,
    /// How strongly that hue tints: the eyedropper sets it too.
    Tint,
    /// How far across the frame a point is, 0 left to 1 right: with
    /// [`Role::Down`], a point the photographer places on the photo.
    Across,
    /// How far down the frame that point is, 0 top to 1 bottom.
    Down,
    /// 1 while the photographer looks at what the module works on, 0
    /// otherwise and in every export: an eye button, no slider.
    Peek,
    /// One of the four values of a band of hues ([`Band`]), in degrees.
    Hues,
    /// One of the four values of a band of brightness, 0 the darkest.
    Lights,
}

/// Every role, as the Workshop's planner is offered them.
pub const ROLES: [Role; 7] = [Role::Hue, Role::Tint, Role::Across, Role::Down, Role::Peek, Role::Hues, Role::Lights];

/// Four parameters in a row that are one strip in the window: where the band
/// begins, where it is full, where it stops being full and where it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    /// The place of the first of the four.
    pub at: usize,
    /// Hues go around: a band may run past red, its end below its start.
    pub around: bool,
}

/// The softest edge of a band of hues, degrees.
pub const HUE_SOFT_MAX: f64 = 90.0;

impl Band {
    /// From one hue on to another, 0 up to 360 degrees.
    pub fn sweep(from: f64, to: f64) -> f64 {
        (to - from).rem_euclid(360.0)
    }

    /// Whether the band is every hue there is.
    pub fn whole(&self, v: &[f64]) -> bool {
        self.around && v[self.at + 2] - v[self.at + 1] >= 360.0
    }

    /// The four in their order again after one of them moved: the two edges
    /// stay, the soft ends follow them. Around the hues, a soft end on the
    /// wrong side of its edge or too far from it goes, and the two never meet
    /// behind the band.
    pub fn settle(&self, v: &mut [f64]) {
        let Some(v) = v.get_mut(self.at..self.at + 4) else { return };
        if !self.around {
            v[2] = v[2].max(v[1]);
            v[0] = v[0].min(v[1]);
            v[3] = v[3].max(v[2]);
        } else if v[2] - v[1] >= 360.0 {
            (v[0], v[3]) = (0.0, 360.0);
        } else {
            let room = (360.0 - Self::sweep(v[1], v[2])) / 2.0;
            let soft = |d: f64| if d > HUE_SOFT_MAX { 0.0 } else { d.min(room) };
            v[0] = (v[1] - soft(Self::sweep(v[0], v[1]))).rem_euclid(360.0);
            v[3] = (v[2] + soft(Self::sweep(v[2], v[3]))).rem_euclid(360.0);
        }
    }
}

/// "While `param` has choice `is`".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Only {
    pub param: String,
    pub is: u32,
}

/// A saved module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub format: u32,
    pub name: String,
    pub title: String,
    pub description: String,
    pub params: Vec<Param>,
    pub script: String,
    /// When it was made, seconds since 1970 (UTC).
    pub made: u64,
}

/// The folder the modules live in.
pub fn dir() -> PathBuf {
    crate::store::store_root().join("modules")
}

/// The file of the module `name`.
pub fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.json"))
}

/// A module name: a short lowercase word ([`crate::library::valid_name`]),
/// not empty.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && crate::library::valid_name(name)
}

/// Why `name` is refused as a module name, `None` when it is one: the one
/// reason every entry point gives (writing, running or deleting a module, the
/// steps' checks) — the text refused, and what a name may hold; or that it is
/// a built-in's name, which no written module may take.
pub fn name_refusal(name: &str) -> Option<String> {
    if let Some(b) = builtin::find(name) {
        return Some(format!("\"{}\" is the name of a built-in module, which cannot be written, replaced or deleted: a written module takes another name", b.name));
    }
    let max = crate::library::NAME_MAX;
    (!valid_name(name)).then(|| format!("\"{}\" is not a module name: a name is 1 to {max} lowercase letters, digits and dashes", name.chars().take(max).collect::<String>()))
}

/// A parameter name: a lowercase letter, then lowercase letters, digits or
/// underscores, at most [`PARAM_NAME_MAX`].
pub fn valid_param_name(name: &str) -> bool {
    let mut c = name.chars();
    name.len() <= PARAM_NAME_MAX
        && c.next().is_some_and(|f| f.is_ascii_lowercase())
        && c.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// Now, seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The calendar day (UTC) of `secs` since 1970, as YYYY-MM-DD (the civil
/// date from a day count, H. Hinnant's algorithm).
pub fn day(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

impl Module {
    /// Why the module's fields cannot stand, or `None`.
    pub fn refusal(&self) -> Option<String> {
        if self.format != FORMAT {
            return Some(format!("the module file is format {}, and this build reads format {FORMAT}", self.format));
        }
        if let Some(why) = name_refusal(&self.name) {
            return Some(why);
        }
        if self.title.trim().is_empty() || self.title.chars().count() > TITLE_MAX_CHARS {
            return Some(format!("a module's title is 1 to {TITLE_MAX_CHARS} characters"));
        }
        if self.description.len() > DESCRIPTION_MAX_BYTES {
            return Some(format!("a module's description is at most {DESCRIPTION_MAX_BYTES} bytes"));
        }
        if self.params.len() > PARAMS_MAX {
            return Some(format!("a module has at most {PARAMS_MAX} parameters"));
        }
        for (i, p) in self.params.iter().enumerate() {
            if !valid_param_name(&p.name) {
                return Some(format!("the parameter name \"{}\" is not a lowercase letter then letters, digits or underscores (at most {PARAM_NAME_MAX})", p.name.chars().take(32).collect::<String>()));
            }
            // A word the formulas already give a meaning to (a given name or
            // a function) would be shadowed by the parameter in the script.
            if formula::GIVEN.contains(&p.name.as_str()) || formula::FUNCTIONS.iter().any(|(f, _)| *f == p.name) {
                return Some(format!("the parameter name \"{}\" already means something in formulas (a given name or a function): give the parameter another name", p.name));
            }
            if self.params[..i].iter().any(|q| q.name == p.name) {
                return Some(format!("the parameter \"{}\" is named twice", p.name));
            }
            if p.title.trim().is_empty() || p.title.chars().count() > TITLE_MAX_CHARS {
                return Some(format!("the parameter \"{}\" needs a title of 1 to {TITLE_MAX_CHARS} characters", p.name));
            }
            let ordered = p.lo.is_finite() && p.hi.is_finite() && p.lo < p.hi;
            if !ordered || !(p.lo..=p.hi).contains(&p.default) {
                return Some(format!("the parameter \"{}\" needs lo < hi with its default between them", p.name));
            }
            if let Some(why) = self.extras_refusal(i) {
                return Some(why);
            }
        }
        None
    }

    /// Why parameter `i`'s choices, role or condition cannot stand.
    fn extras_refusal(&self, i: usize) -> Option<String> {
        let p = &self.params[i];
        let n = p.choices.len();
        if n > 0 {
            let words = p.choices.iter().all(|c| !c.trim().is_empty() && c.chars().count() <= CHOICE_MAX_CHARS);
            if !(CHOICES_MIN..=CHOICES_MAX).contains(&n) || !words {
                return Some(format!("the parameter \"{}\" chooses among {CHOICES_MIN} to {CHOICES_MAX} words of 1 to {CHOICE_MAX_CHARS} characters", p.name));
            }
            if p.lo != 0.0 || p.hi != (n - 1) as f64 || p.default.fract() != 0.0 || p.role.is_some() {
                return Some(format!("the parameter \"{}\" has {n} choices, so its range is 0 to {}, its default a whole number and it has no role", p.name, n - 1));
            }
        }
        if let Some(role) = p.role {
            let (range, default) = match role {
                Role::Hue => ((0.0, 360.0), p.default),
                Role::Tint => ((0.0, p.hi), p.default),
                Role::Peek => ((0.0, 1.0), 0.0),
                // The same room beyond either edge: a turned photo swaps the two.
                Role::Across | Role::Down => ((p.lo.min(0.0), 1.0 - p.lo.min(0.0)), p.default),
                Role::Hues => return self.band_refusal(i, role, 360.0),
                Role::Lights => return self.band_refusal(i, role, 100.0),
            };
            if (p.lo, p.hi) != range || p.default != default || p.only.is_some() {
                return Some(format!("the parameter \"{}\" does not have the range of its role (hue 0 to 360, tint from 0, peek 0 to 1 with default 0, across and down 0 to 1 or as far past both edges), or has a condition", p.name));
            }
            if self.params[..i].iter().any(|q| q.role == p.role) {
                return Some(format!("two parameters have the role of \"{}\"", p.name));
            }
            if let Some(other) = match role {
                Role::Across => Some(Role::Down),
                Role::Down => Some(Role::Across),
                _ => None,
            } && !self.role(other).is_some_and(|j| (self.params[j].lo, self.params[j].hi) == (p.lo, p.hi))
            {
                return Some(format!("the parameter \"{}\" is half a point: across and down come together, with one range", p.name));
            }
        }
        if let Some(only) = &p.only
            && !self.params.iter().any(|q| q.name == only.param && q.name != p.name && q.only.is_none() && (only.is as usize) < q.choices.len())
        {
            return Some(format!("the parameter \"{}\" is shown for a choice \"{}\" does not have", p.name, only.param.chars().take(32).collect::<String>()));
        }
        None
    }

    /// Why parameter `i`, one of a band's four, cannot stand.
    fn band_refusal(&self, i: usize, role: Role, hi: f64) -> Option<String> {
        let p = &self.params[i];
        let at = self.role(role).unwrap_or(i);
        let mut set: Vec<f64> = self.params.iter().map(|p| p.default).collect();
        if let Some(b) = self.bands().iter().find(|b| b.at == at) {
            b.settle(&mut set);
        }
        let four = self.params.iter().filter(|q| q.role == Some(role)).count() == 4 && (at..at + 4).contains(&i);
        let fits = (p.lo, p.hi) == (0.0, hi) && p.only.is_none() && set[i] == p.default;
        (!four || !fits).then(|| format!("the parameter \"{}\" is not one of a band's four: they stand one after the other (begins, full from, full to, ends), each 0 to {hi}, their defaults in that order, without a condition", p.name))
    }

    /// The module's bands, by the place of their first parameter.
    pub fn bands(&self) -> Vec<Band> {
        [(Role::Lights, false), (Role::Hues, true)].into_iter().filter_map(|(r, around)| self.role(r).map(|at| Band { at, around })).collect()
    }

    /// The parameter with `role`, by its place.
    pub fn role(&self, role: Role) -> Option<usize> {
        self.params.iter().position(|p| p.role == Some(role))
    }

    /// The point the photographer places: its across and its down.
    pub fn point(&self) -> Option<(usize, usize)> {
        Some((self.role(Role::Across)?, self.role(Role::Down)?))
    }

    /// Whether parameter `i` does anything at `values`: its condition holds.
    pub fn live(&self, i: usize, values: &[f64]) -> bool {
        self.params[i].only.as_ref().is_none_or(|o| self.params.iter().zip(values).any(|(q, v)| q.name == o.param && v.round() == f64::from(o.is)))
    }

    fn specs(&self) -> Vec<ParamSpec<'_>> {
        self.params.iter().map(|p| ParamSpec { name: &p.name, lo: p.lo, hi: p.hi, default: p.default }).collect()
    }

    /// The module's fields, then its script, checked.
    pub fn check(&self) -> Result<Checked, String> {
        if let Some(why) = self.refusal() {
            return Err(why);
        }
        formula::check(&self.script, &self.specs()).map_err(|r| r.to_string())
    }

    /// The values a run uses, in the parameters' order: those given, the
    /// defaults for the rest. Refused: a parameter it does not have, a value
    /// outside its range.
    pub fn values(&self, given: &[(String, f64)]) -> Result<Vec<f64>, String> {
        if let Some((k, _)) = given.iter().find(|(k, _)| !self.params.iter().any(|p| p.name == *k)) {
            return Err(format!("the module \"{}\" has no parameter \"{}\"", self.name, k.chars().take(32).collect::<String>()));
        }
        self.params
            .iter()
            .map(|p| match given.iter().rev().find(|(k, _)| *k == p.name) {
                Some((_, v)) if v.is_finite() && (p.lo..=p.hi).contains(v) => Ok(*v),
                Some((_, v)) => Err(format!("{} = {v} is outside {}..{}", p.name, p.lo, p.hi)),
                None => Ok(p.default),
            })
            .collect()
    }

    /// The module whole, as the planner reads one it may rewrite: what a
    /// `make_tool` step writes, as JSON (the photographer's words, untrusted).
    fn planner_file(&self) -> String {
        let file = serde_json::json!({"title": self.title, "description": self.description, "params": self.params, "script": self.script});
        format!("{} — {file}", self.name)
    }

    /// The module in short as the planner reads it: its name, its description quoted
    /// (the photographer's words, untrusted), and its parameters.
    pub fn planner_line(&self) -> String {
        let params = self.params.iter().map(|p| format!("{} {}..{} (default {})", p.name, p.lo, p.hi, p.default)).collect::<Vec<_>>().join(", ");
        let params = if params.is_empty() { "no parameters".to_string() } else { format!("parameters {params}") };
        format!("{} — \"{}\"; {params}", self.name, self.description.replace('"', "'"))
    }
}

/// One entry of the catalogue: a built-in module, or one file of the modules
/// folder — the module, or why it cannot be used.
#[derive(Debug, Clone)]
pub enum Listed {
    BuiltIn(&'static builtin::BuiltIn),
    Ok(Module),
    Refused { name: String, why: String },
}

/// The module in `file`, checked: the one door every reader of a module
/// file goes through (the catalogue's list, `load` and so `module run` and
/// the `tool` step, and `module check` of a module file). Refused: a file
/// that cannot be read, is not a module, does not pass the module's check,
/// or names another module than its own file name says.
pub fn read_file(file: &Path) -> Result<Module, String> {
    let text = crate::store::read_text_capped(file, crate::store::MAX_STORE_JSON).map_err(|e| format!("the module file cannot be read ({e})"))?;
    let m: Module = serde_json::from_str(&text).map_err(|e| format!("the module file is not a module ({e})"))?;
    m.check()?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if m.name != stem {
        return Err(format!("the file names the module \"{}\"", m.name));
    }
    Ok(m)
}

/// The catalogue: the built-in modules first ([`builtin::ALL`]), then the
/// plug-ins that come with the program ([`shipped`]) but for those a file
/// stands in for, then every module of the folder, by name; a file that
/// cannot be used is listed as refused, with why, and hides no other.
pub fn list() -> Vec<Listed> {
    let own = written();
    let replaced = |s: &Module| own.iter().any(|l| matches!(l, Listed::Ok(m) if m.name == s.name));
    let came: Vec<Listed> = shipped::all().filter(|s| !replaced(s)).cloned().map(Listed::Ok).collect();
    builtin::ALL.iter().map(Listed::BuiltIn).chain(came).chain(own).collect()
}

/// The written modules: every file of the folder, by name.
fn written() -> Vec<Listed> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir())
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect())
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .map(|f| {
            let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            match read_file(&f) {
                Ok(m) => Listed::Ok(m),
                Err(why) => Listed::Refused { name: stem, why },
            }
        })
        .collect()
}

/// The plug-ins a photo can carry, in the catalogue's order ([`list`]): those
/// that come with the program, then the written ones; no built-in, and no file
/// that cannot be used.
pub fn plug_ins() -> Vec<Module> {
    list().into_iter().filter_map(|l| if let Listed::Ok(m) = l { Some(m) } else { None }).collect()
}

/// The most of the modules' files the planner is given, bytes.
pub const PLANNER_FILES_MAX: usize = 24 * 1024;

/// The usable modules with a script, as the planner reads them (a built-in is
/// reached through its own steps, which the planner already has).
pub fn planner_lines() -> Vec<String> {
    lines_within(&plug_ins(), PLANNER_FILES_MAX)
}

/// `modules` in their order: whole, the newest first, while they fit in `room`
/// bytes, the rest in short.
fn lines_within(modules: &[Module], mut room: usize) -> Vec<String> {
    let mut lines: Vec<String> = modules.iter().map(Module::planner_line).collect();
    let mut newest: Vec<usize> = (0..modules.len()).collect();
    newest.sort_by_key(|&i| std::cmp::Reverse(modules[i].made));
    for i in newest {
        let file = modules[i].planner_file();
        if file.len() <= room {
            room -= file.len();
            lines[i] = file;
        }
    }
    lines
}

/// The module `name`, checked.
pub fn load(name: &str) -> Result<Module, String> {
    if let Some(why) = name_refusal(name) {
        return Err(why);
    }
    let (file, came) = (path(name), shipped::find(name).cloned());
    if !file.is_file() {
        return came.ok_or_else(|| format!("there is no module named \"{name}\""));
    }
    read_file(&file).or_else(|why| came.ok_or(why))
}

/// Whether a module goes by `name` already.
fn taken(name: &str) -> bool {
    path(name).exists() || shipped::find(name).is_some()
}

fn exists(name: &str) -> String {
    format!("a module named \"{name}\" exists already: ask to replace it, or give another name")
}

/// Save `m` (checked first). A module of the same name is replaced only when
/// `replace` is asked.
pub fn save(m: &Module, replace: bool) -> Result<PathBuf, String> {
    m.check()?;
    let file = path(&m.name);
    if taken(&m.name) && !replace {
        return Err(exists(&m.name));
    }
    std::fs::create_dir_all(dir()).map_err(|e| format!("the modules folder cannot be made ({e})"))?;
    let text = serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?;
    crate::store::durable_write(&file, &text).map_err(|e| format!("the module cannot be written ({e})"))?;
    Ok(file)
}

/// Why the module `name` cannot be deleted, `None` when it can.
pub fn delete_refusal(name: &str) -> Option<String> {
    name_refusal(name).or_else(|| {
        (!path(name).is_file()).then(|| match shipped::find(name) {
            Some(_) => format!("the module \"{name}\" comes with the program and stays"),
            None => format!("there is no module named \"{name}\""),
        })
    })
}

/// Delete the module `name` (the cards it made stay).
pub fn delete(name: &str) -> Result<(), String> {
    if let Some(why) = delete_refusal(name) {
        return Err(why);
    }
    std::fs::remove_file(path(name)).map_err(|e| format!("the module cannot be deleted ({e})"))
}

/// The memory a run of `c` on a frame of `px` pixels is budgeted, MB: the
/// planes alive at once, the frame read in and the result (3 each) and the
/// area (1), 4 bytes a pixel each, and the loader's allowance for reading the
/// master ([`crate::jobs::PER_PHOTO_PEAK_COMMIT_MB`]).
pub fn estimate_mb(c: &Checked, px: u64) -> u64 {
    ((c.peak_planes as u64 + 7) * 4 * px).div_ceil(1 << 20) + crate::jobs::PER_PHOTO_PEAK_COMMIT_MB
}

/// Why a run of `m` (checked as `c`) on `px` pixels is refused for memory:
/// the machine's free memory under [`estimate_mb`], the plane count in the
/// reason; `None` when it holds it, or when the machine does not say. The
/// window asks before it takes its memory permit, which would otherwise wait
/// for memory that never comes.
pub fn memory_refusal(m: &Module, c: &Checked, px: u64) -> Option<String> {
    let estimate = estimate_mb(c, px);
    crate::jobs::free_memory_mb()
        .filter(|f| px > 0 && *f < estimate)
        .map(|free| format!("the module \"{}\" holds {} planes at once, about {estimate} MB at this size, and only {free} MB is free", m.name, c.peak_planes))
}

/// What a module run is asked: the card's pixels (`a`), the photo they were
/// made from (`a_source`, for the lens and the full size), the base part, the
/// area and the user's box on the master frame, and the long edge it is read
/// at (`None`: full size).
pub struct RunJob<'p> {
    pub a: &'p Path,
    pub a_source: &'p Path,
    pub part: &'p crate::render::BasePart,
    pub area: crate::pair::Area,
    pub region: Option<crate::pair::Rect>,
    pub cap: Option<u32>,
}

/// What a module run made.
pub struct Ran {
    pub picture: image::DynamicImage,
    pub baked: Option<crate::render::BakedGeometry>,
    /// The share of pixels changed, 0..1.
    pub changed: f32,
    /// The mean change per channel, encoded values.
    pub mean_change: [f32; 3],
    pub nonfinite: usize,
    pub planes: usize,
    pub estimate_mb: u64,
}

/// Run module `m` (checked as `c`) with `values` on the job's pixels:
/// refused before any pixel is read when the machine's free memory does not
/// hold the estimate (the plane count in the reason), and with the pair
/// steps' area refusals.
pub fn run_files(cfg: &crate::config::Config, sink: &dyn crate::diag::Sink, m: &Module, c: &Checked, values: &[f64], job: &RunJob<'_>) -> Result<Ran> {
    let px = match job.cap {
        Some(_) => 0,
        None => crate::pair::load::full_pixels(job.a).unwrap_or(0),
    };
    let estimate = estimate_mb(c, px);
    if let Some(why) = memory_refusal(m, c, px) {
        anyhow::bail!(why);
    }
    // The pixels are read as a composite reads A; the source names the
    // photo they came from (the lens, the full size), as `RunJob` says.
    let frame = crate::pair::load::frame(job.a, job.part, job.cap)?;
    let seg = crate::pair::regions::production_segmenter(cfg, sink);
    let area = crate::pair::regions::mask(&frame, (frame.w, frame.h), job.area, job.region, Some(&*seg))?;
    let done = formula::apply(c, &frame.px, frame.w, frame.h, &area.v, values)?;
    let n = (frame.w * frame.h).max(1);
    let changed = frame.px.iter().zip(&done.px).filter(|(a, b)| a != b).count() as f32 / n as f32;
    let mut sum = [0.0f64; 3];
    for (a, b) in frame.px.iter().zip(&done.px) {
        for ((s, x), y) in sum.iter_mut().zip(a).zip(b) {
            *s += f64::from(y - x);
        }
    }
    let out = crate::pair::Frame { px: done.px, w: frame.w, h: frame.h, baked: frame.baked.clone() };
    let picture = out.image().ok_or_else(|| anyhow::anyhow!("the result's size does not fit an image"))?;
    Ok(Ran {
        picture,
        baked: frame.baked,
        changed,
        mean_change: sum.map(|s| (s / n as f64) as f32),
        nonfinite: done.nonfinite,
        planes: c.peak_planes,
        estimate_mb: estimate,
    })
}

/// Make `m` (the `make_tool` step): checked; refused when a module of its
/// name exists and `replace` is not asked; tried on the pixels `a` at
/// [`TRY_EDGE`] over the whole frame with its defaults; refused when that
/// changed no pixel; then saved. Nothing is kept when any of it fails, and
/// the photo's pixels are only read. The try is what comes back.
pub fn make(cfg: &crate::config::Config, sink: &dyn crate::diag::Sink, m: &Module, replace: bool, a: &Path, a_source: &Path, part: &crate::render::BasePart) -> Result<Ran> {
    let c = m.check().map_err(anyhow::Error::msg)?;
    if !replace && taken(&m.name) {
        anyhow::bail!(exists(&m.name));
    }
    let values = m.values(&[]).map_err(anyhow::Error::msg)?;
    let job = RunJob { a, a_source, part, area: crate::pair::Area::All, region: None, cap: Some(TRY_EDGE) };
    let ran = run_files(cfg, sink, m, &c, &values, &job)?;
    if ran.changed == 0.0 {
        anyhow::bail!("on a small copy of the photo the module \"{}\" changed no pixel, so it was not kept", m.name);
    }
    save(m, replace).map_err(anyhow::Error::msg)?;
    Ok(ran)
}

#[cfg(test)]
#[path = "custom/tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "custom/tests_builtin.rs"]
mod tests_builtin;

#[cfg(test)]
#[path = "custom/tests_applied.rs"]
mod tests_applied;

#[cfg(test)]
#[path = "custom/tests_controls.rs"]
mod tests_controls;

#[cfg(test)]
#[path = "custom/tests_shipped.rs"]
mod tests_shipped;

#[cfg(test)]
#[path = "custom/tests_doc.rs"]
mod tests_doc;
