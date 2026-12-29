//! `autoshade module list|check|run`: the Workshop's custom modules
//! (`autoshade::custom`) on their own, through the same library functions the
//! Workshop's `tool` step and the window call. No model call in any of them.
//!
//! `run` writes its 16-bit TIFF master into the delivery folder under a fresh
//! numbered name (`<photo>.module.tif`), never over a file, and prints its
//! path. The box (`--box`) is on the master frame of the pixels read, as for
//! `pair composite`.

use std::io::Write;
use std::path::PathBuf;

use anyhow::Result;
use autoshade::config::Config;
use autoshade::custom::{self, Listed, RunJob};
use autoshade::pair::{Area, Rect};
use autoshade::pipeline;

#[derive(clap::Subcommand)]
pub enum ModuleCmd {
    /// List the modules: the built-in ones first, marked, then the saved
    /// ones — name, title, parameters, the day each was made; a file that
    /// cannot be used is listed with why.
    List,
    /// Check a script (a text file) or a module file (JSON) without running
    /// it: print each name's type and the planes alive at once, or the
    /// refusal.
    Check {
        /// The script or module file.
        file: PathBuf,
    },
    /// Run a saved module on a photo into a new 16-bit master in the
    /// delivery folder, and print what it changed. A built-in module has its
    /// own command (`module list` names it).
    Run {
        /// The module's name.
        name: String,
        /// The photo (RAW or baked image).
        photo: PathBuf,
        /// A parameter's value, as name=value; repeat for more (the others
        /// take their defaults).
        #[arg(long = "set", value_parser = parse_set)]
        set: Vec<(String, f64)>,
        /// The area the module works on: all, sky, ground, subject or box.
        #[arg(long, value_parser = super::cli_pair::parse_area, default_value = "all")]
        area: Area,
        /// The box on the master frame, as left,top,right,bottom fractions 0..1.
        #[arg(long = "box", value_parser = super::parse_region)]
        region: Option<autoshade::workshop::Region>,
        /// The pixels from another file made from the photo (a card's
        /// master); the photo stays the photo, whose metadata gives the lens.
        #[arg(long)]
        a_master: Option<PathBuf>,
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn parse_set(s: &str) -> Result<(String, f64), String> {
    let (k, v) = s.split_once('=').ok_or_else(|| format!("`{s}` is not name=value"))?;
    let v: f64 = v.trim().parse().map_err(|_| format!("`{v}` is not a number"))?;
    Ok((k.trim().to_string(), v))
}

pub fn run(cmd: ModuleCmd) -> Result<()> {
    run_to(&Config::load(), cmd, &mut std::io::stdout().lock())
}

/// [`run`] under `cfg`, printing to `out`.
pub fn run_to(cfg: &Config, cmd: ModuleCmd, out: &mut dyn Write) -> Result<()> {
    match cmd {
        ModuleCmd::List => {
            let listed = custom::list();
            let saved = listed.iter().any(|l| !matches!(l, Listed::BuiltIn(_)) && !matches!(l, Listed::Ok(m) if custom::shipped::is(m)));
            for l in listed {
                match l {
                    Listed::BuiltIn(b) => writeln!(out, "{} — \"{}\", built in; on the command line: {}", b.name, b.title, b.command)?,
                    Listed::Ok(m) => {
                        let params = m.params.iter().map(|p| format!("{} {}..{} (default {})", p.name, p.lo, p.hi, p.default)).collect::<Vec<_>>().join(", ");
                        let from = if custom::shipped::is(&m) { "comes with the program".into() } else { format!("made {}", custom::day(m.made)) };
                        writeln!(out, "{} — \"{}\", {from}; {}", m.name, m.title, if params.is_empty() { "no parameters".into() } else { params })?;
                    }
                    Listed::Refused { name, why } => writeln!(out, "{name} — cannot be used: {why}")?,
                }
            }
            if !saved {
                writeln!(out, "no saved modules in {}", custom::dir().display())?;
            }
            Ok(())
        }
        ModuleCmd::Check { file } => {
            let text = std::fs::read_to_string(&file).map_err(|e| anyhow::anyhow!("{} cannot be read ({e})", file.display()))?;
            // A module file is JSON, read through the catalogue's own door
            // (custom::read_file: the same check `list` and `load` make);
            // anything else is a script with no parameters.
            let checked = if text.trim_start().starts_with('{') {
                custom::read_file(&file).and_then(|m| m.check())
            } else {
                autoshade::formula::check(&text, &[]).map_err(|r| r.to_string())
            };
            match checked {
                Ok(c) => {
                    for (name, ty) in &c.types {
                        writeln!(out, "{name}: {}", ty.word())?;
                    }
                    writeln!(out, "planes alive at once: {}", c.peak_planes)?;
                    Ok(())
                }
                Err(why) => anyhow::bail!("refused: {why}"),
            }
        }
        ModuleCmd::Run { name, photo, set, area, region, a_master, json } => {
            if let Some(b) = custom::builtin::find(&name) {
                anyhow::bail!("\"{}\" is a built-in module: run it with `{}`", b.name, b.command);
            }
            let m = custom::load(&name).map_err(anyhow::Error::msg)?;
            let checked = m.check().map_err(anyhow::Error::msg)?;
            let values = m.values(&set).map_err(anyhow::Error::msg)?;
            let part = pipeline::photo_base_part(&photo);
            let a = a_master.clone().unwrap_or_else(|| photo.clone());
            let region = region.map(|r| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom });
            let started = std::time::Instant::now();
            let ran = custom::run_files(cfg, autoshade::diag::stderr(), &m, &checked, &values, &RunJob { a: &a, a_source: &photo, part: &part, area, region, cap: None })?;
            let seconds = started.elapsed().as_secs_f64();
            let said: Vec<String> = autoshade::workshop::run::tools::caveats(&ran).iter().map(autoshade::workshop::english).collect();
            let mut v = autoshade::workshop::run::tools::facts(&m, &ran);
            // The full-size picture is handed on, not copied.
            let mut ran = ran;
            let picture = std::mem::replace(&mut ran.picture, image::DynamicImage::new_rgb8(0, 0));
            // A claimed fresh name, so no file is ever overwritten.
            let master = pipeline::claim_numbered(&pipeline::default_out(&photo, "module", "tif"))?;
            if let Err(e) = pipeline::save_master(&master, picture, ran.baked.as_ref()) {
                let _ = std::fs::remove_file(&master);
                return Err(e);
            }
            if json {
                v["master"] = serde_json::json!(master);
                v["seconds"] = serde_json::json!((seconds * 100.0).round() / 100.0);
                v["said"] = serde_json::json!(said);
                writeln!(out, "{}", serde_json::to_string_pretty(&v)?)?;
                return Ok(());
            }
            writeln!(out, "ran \"{}\" in {seconds:.2} s: {:.1} % of the pixels changed, mean change {:?}", m.title, ran.changed * 100.0, ran.mean_change)?;
            writeln!(out, "planes alive at once {}, memory estimate {} MB, {} pixel(s) with no number", ran.planes, ran.estimate_mb, ran.nonfinite)?;
            for s in &said {
                writeln!(out, "said: {s}")?;
            }
            writeln!(out, "master -> {}", master.display())?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    fn parse(args: &[&str]) -> super::ModuleCmd {
        let mut argv = vec!["autoshade", "module"];
        argv.extend_from_slice(args);
        let crate::Command::Module { action } = crate::Cli::try_parse_from(argv).expect("parses").command else { panic!("not module") };
        action
    }

    fn run(cmd: super::ModuleCmd) -> anyhow::Result<String> {
        let mut out = Vec::new();
        super::run_to(&autoshade::config::Config::load(), cmd, &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    /// `module run` takes repeated `--set name=value`, an area and a box;
    /// a value that is not a number is refused. Catches: a parameter flag
    /// spelled other than the step's, or an area the workshop does not have.
    #[test]
    fn the_module_command_parses_its_values_and_area() {
        let super::ModuleCmd::Run { name, set, area, region, json, .. } = parse(&["run", "glow", "a.arw", "--set", "strength=0.8", "--set", "radius = 20", "--area", "sky", "--json"]) else { panic!("not run") };
        assert_eq!((name.as_str(), area, json), ("glow", autoshade::pair::Area::Sky, true));
        assert_eq!(set, [("strength".to_string(), 0.8), ("radius".to_string(), 20.0)]);
        assert!(region.is_none());
        assert!(crate::Cli::try_parse_from(["autoshade", "module", "run", "glow", "a.arw", "--set", "strength=lots"]).is_err());
        assert!(matches!(parse(&["check", "s.txt"]), super::ModuleCmd::Check { .. }));
    }

    /// `module check` on a script prints each name's type and the planes;
    /// on a bad one the refusal; `module list` shows a saved module and its
    /// day; `module run` writes a fresh 16-bit master of the photo's size,
    /// changes the box's half, and leaves the photo as it was. Catches: a
    /// check that runs nothing but says nothing, a run over a file, or an
    /// input touched.
    #[test]
    fn module_check_list_and_run_print_and_write_what_they_say() {
        let dir = std::env::temp_dir().join(format!("as-cli-module-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("s.txt");
        std::fs::write(&script, "l = luma(src)\nout = src * (0.5 + 0.5 * l)").unwrap();
        let text = run(super::ModuleCmd::Check { file: script.clone() }).unwrap();
        assert!(text.contains("l: a plane") && text.contains("out: an image") && text.contains("planes alive at once:"), "{text}");
        std::fs::write(&script, "out = luma(src)").unwrap();
        assert!(run(super::ModuleCmd::Check { file: script }).unwrap_err().to_string().contains("out must be an image"));
        let name = format!("t{}-cli", std::process::id());
        let m = autoshade::custom::Module {
            format: autoshade::custom::FORMAT,
            name: name.clone(),
            title: "Dim".into(),
            description: "Darker by k.".into(),
            params: vec![autoshade::custom::Param { name: "k".into(), title: "Amount".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }],
            script: "out = src * k".into(),
            made: 1_764_374_400,
        };
        autoshade::custom::save(&m, false).unwrap();
        let listed = run(super::ModuleCmd::List).unwrap();
        assert!(listed.contains(&format!("{name} — \"Dim\", made 2025-11-29; k 0..1 (default 0.5)")), "{listed}");
        let photo = dir.join("photo.png");
        image::RgbImage::from_fn(64, 32, |x, y| image::Rgb([60 + x as u8, 80 + y as u8, 120])).save(&photo).unwrap();
        let before = std::fs::read(&photo).unwrap();
        let region = Some(autoshade::workshop::Region { left: 0.0, top: 0.0, right: 0.5, bottom: 1.0 });
        let text = run(super::ModuleCmd::Run { name: name.clone(), photo: photo.clone(), set: vec![("k".into(), 0.25)], area: autoshade::pair::Area::Box, region, a_master: None, json: true }).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let master = std::path::PathBuf::from(v["master"].as_str().expect("a master path"));
        let img = image::open(&master).expect("the master reads");
        assert!(matches!(img, image::DynamicImage::ImageRgb16(_)) && (img.width(), img.height()) == (64, 32), "{:?}", img.color());
        assert!((v["changed"].as_f64().unwrap() - 0.5).abs() < 0.05, "{v}");
        assert_eq!(std::fs::read(&photo).unwrap(), before, "the photo is unchanged");
        let _ = std::fs::remove_file(autoshade::custom::path(&name));
        let _ = std::fs::remove_file(master);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `module list` prints the built-in modules first, marked, with the
    /// command that runs each; `module run` on a built-in's name says to use
    /// that command and writes nothing. Catches: a built-in listed after the
    /// saved modules or not at all, or run as a written module.
    #[test]
    fn module_list_puts_the_built_ins_first_and_run_points_to_their_command() {
        let listed = run(super::ModuleCmd::List).unwrap();
        let first = listed.lines().next().unwrap_or_default();
        assert_eq!(first, "composite — \"Two-photo composite\", built in; on the command line: autoshade pair composite", "{listed}");
        let photo = std::env::temp_dir().join(format!("as-cli-builtin-{}.png", std::process::id()));
        let e = run(super::ModuleCmd::Run { name: "composite".into(), photo: photo.clone(), set: Vec::new(), area: autoshade::pair::Area::All, region: None, a_master: None, json: false }).unwrap_err();
        assert_eq!(e.to_string(), "\"composite\" is a built-in module: run it with `autoshade pair composite`");
        assert!(!photo.exists(), "nothing read or written");
    }
}
