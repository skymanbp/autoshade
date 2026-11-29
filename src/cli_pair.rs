//! `autoshade pair measure|composite A B`: the workshop's two-photo blocks on
//! their own, through the same functions the workshop's steps and the window
//! call (`workshop::run::pair::{measure_files, composite_files}`), printing
//! the blocks' full reports and the program's own sentences — to compare the
//! numbers with the Python prototype's on the same inputs.
//!
//! Both write into the delivery folder under fresh numbered names, never over
//! a file: `measure` its map (`<A>.pair-map.jpg`), `composite` its 16-bit TIFF
//! master (`<A>.composite.tif`) and its map. Every path is printed. The box
//! (`--box`) is on A's master frame: these commands read both photos as they
//! open, with no develop of their own.

use std::io::Write;
use std::path::PathBuf;

use anyhow::Result;
use autoshade::config::Config;
use autoshade::pair::{Area, Params, Rect};
use autoshade::pipeline;
use autoshade::workshop::english;
use autoshade::workshop::run::pair::{composite_caveats, composite_files, measure_caveats, measure_files, measured_note, CompositeJob, MeasureJob};

#[derive(clap::Subcommand)]
pub enum PairCmd {
    /// Put B on A, check where they disagree, and print the alignment, the
    /// check and the program's sentences; the map of the disagreement is
    /// written to the delivery folder.
    Measure {
        /// Photo A, the one B is put on.
        a: PathBuf,
        /// Photo B.
        b: PathBuf,
        /// A's pixels from another file made from photo A (a card's master,
        /// such as a denoise's 16-bit TIFF); A stays the photo, whose
        /// metadata gives the lens and the full size.
        #[arg(long)]
        a_master: Option<PathBuf>,
        /// An area to measure: all, sky, ground, subject or box; repeat for
        /// more (default: all).
        #[arg(long = "area", value_parser = parse_area)]
        areas: Vec<Area>,
        /// The box on A's master frame, as left,top,right,bottom fractions 0..1.
        #[arg(long = "box", value_parser = super::parse_region)]
        region: Option<autoshade::workshop::Region>,
        /// Print the reports as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Put B's area into A with the light, grain and haze matched, as a new
    /// 16-bit master in the delivery folder (never over a file), and print
    /// the report, the program's sentences and the memory budget.
    Composite {
        a: PathBuf,
        b: PathBuf,
        /// As `measure --a-master`.
        #[arg(long)]
        a_master: Option<PathBuf>,
        /// A fill photo: another photo of B's moment that reaches where B
        /// does not; repeat for more, in order (named C, D, ... in the
        /// sentences).
        #[arg(long = "fill")]
        fills: Vec<PathBuf>,
        /// The area of A that takes B's pixels.
        #[arg(long, value_parser = parse_area, default_value = "all")]
        area: Area,
        /// Skip the light match.
        #[arg(long)]
        no_light: bool,
        /// Skip the grain match.
        #[arg(long)]
        no_grain: bool,
        /// Skip the dehaze.
        #[arg(long)]
        no_dehaze: bool,
        #[arg(long = "box", value_parser = super::parse_region)]
        region: Option<autoshade::workshop::Region>,
        #[arg(long)]
        json: bool,
    },
}

fn parse_area(s: &str) -> Result<Area, String> {
    serde_json::from_value(serde_json::Value::String(s.trim().to_lowercase())).map_err(|_| format!("`{s}` is not an area: all, sky, ground, subject or box"))
}

fn rect(r: Option<autoshade::workshop::Region>) -> Option<Rect> {
    r.map(|r| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
}

/// `bytes` under a fresh numbered `<A>.<kind>.<ext>` in the delivery folder.
fn write_new(a: &std::path::Path, kind: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    let path = pipeline::claim_numbered(&pipeline::default_out(a, kind, ext))?;
    std::fs::write(&path, bytes)?;
    Ok(path)
}

pub fn run(cmd: PairCmd) -> Result<()> {
    run_to(&Config::load(), cmd, &mut std::io::stdout().lock())
}

/// [`run`] under `cfg`, printing to `out`.
pub fn run_to(cfg: &Config, cmd: PairCmd, out: &mut dyn Write) -> Result<()> {
    let sink = autoshade::diag::stderr();
    match cmd {
        PairCmd::Measure { a, b, a_master, areas, region, json } => {
            let areas = if areas.is_empty() { vec![Area::All] } else { areas };
            let part = pipeline::photo_base_part(&a);
            let m = measure_files(cfg, sink, &MeasureJob { a: a_master.as_deref().unwrap_or(&a), a_source: &a, b: &b, part: &part, areas: &areas, region: rect(region) })?;
            let said: Vec<String> = std::iter::once(measured_note("B", &m.align, &m.check)).chain(measure_caveats("B", &m.align, &m.check)).map(|n| english(&n)).collect();
            let map = m.map.as_deref().map(|j| write_new(&a, "pair-map", "jpg", j)).transpose()?;
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&serde_json::json!({"align": m.align, "check": m.check, "said": said, "map": map}))?)?;
                return Ok(());
            }
            let r = &m.align;
            writeln!(out, "scale {:.4}, rotation {:.3} deg, A {:?} px, B {:?} px as loaded; px below are full-resolution px of A ({:.3} per loaded px)", r.scale, r.rotation_deg, r.size_a, r.size_b, r.full_scale)?;
            for f in &r.regions {
                writeln!(out, "  {}: {:?}, err {:.2} px, p90 {:.2} px, covered {:.3}, share {:.3}", f.area.name(), f.tier, f.err_px, f.p90_px, f.covered, f.share)?;
            }
            writeln!(out, "ev {:.2}", m.check.ev)?;
            for d in &m.check.disagree {
                writeln!(out, "  disagree {}: {:?}, share {:.3}, {:.2} px", d.area.name(), d.kind, d.share, d.px)?;
            }
            writeln!(out, "can replace {:?}, borrow texture {:?}", m.check.replace, m.check.borrow_texture)?;
            for s in &said {
                writeln!(out, "said: {s}")?;
            }
            if let Some(p) = map {
                writeln!(out, "map -> {}", p.display())?;
            }
            Ok(())
        }
        PairCmd::Composite { a, b, a_master, fills, area, no_light, no_grain, no_dehaze, region, json } => {
            let part = pipeline::photo_base_part(&a);
            let params = Params { areas: vec![area], area, light: !no_light, grain: !no_grain, dehaze: !no_dehaze, ..Params::default() };
            let done = composite_files(cfg, sink, &CompositeJob { a: a_master.as_deref().unwrap_or(&a), a_source: &a, b: &b, fills: &fills, part: &part, params: &params, region: rect(region) })?;
            // A claimed fresh name, so no file is ever overwritten.
            let master = pipeline::claim_numbered(&pipeline::default_out(&a, "composite", "tif"))?;
            if let Err(e) = pipeline::save_master(&master, done.picture, done.baked.as_ref()) {
                let _ = std::fs::remove_file(&master);
                return Err(e);
            }
            let map = done.map.as_deref().map(|j| write_new(&a, "pair-map", "jpg", j)).transpose()?;
            let labels: Vec<String> = (0..fills.len()).map(|i| ((b'C' + i as u8) as char).to_string()).collect();
            let said: Vec<String> = composite_caveats("B", &labels, &done.report).iter().map(english).collect();
            // The peak itself is not read: the crate links no process-memory
            // call outside its tests, so the budget's estimate stands for it.
            let memory = serde_json::json!({"estimate_mb": done.memory.estimate_mb, "free_mb": done.memory.free_mb, "peak_working_set_mb": null});
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&serde_json::json!({"master": master, "map": map, "report": done.report, "said": said, "memory": memory}))?)?;
                return Ok(());
            }
            let r = &done.report;
            writeln!(out, "replaced {:.3} of the frame, seam {:.2} dE, {} px clipped", r.replaced_share, r.seam_de, r.clipped_px)?;
            writeln!(out, "replace {:?}\nhaze {:?}\nlight {:?}\ngrain {:?}", r.replace, r.haze, r.light, r.grain)?;
            for s in &said {
                writeln!(out, "said: {s}")?;
            }
            writeln!(out, "memory: estimate {} MB, free {:?} MB (the peak is not measured)", done.memory.estimate_mb, done.memory.free_mb)?;
            writeln!(out, "master -> {}", master.display())?;
            if let Some(p) = map {
                writeln!(out, "map -> {}", p.display())?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    /// `pair measure` takes repeated areas and the JSON switch, `pair
    /// composite` defaults to the whole frame with every stage on, an
    /// unknown area is refused, `--a-master` names A's pixels while A stays
    /// the photo, and `--fill` repeats in order. Catches: an area spelled other than the
    /// workshop step's (`pair::Area`'s serde names), or a stage flag that
    /// turns the wrong stage off.
    #[test]
    fn the_pair_command_parses_its_areas_and_stages() {
        let parsed = crate::Cli::try_parse_from(["autoshade", "pair", "measure", "a.png", "b.png", "--area", "sky", "--area", "Ground", "--json"]).expect("measure parses");
        let crate::Command::Pair { action: super::PairCmd::Measure { areas, json, region, .. } } = parsed.command else { panic!("not pair measure") };
        assert_eq!(areas, [autoshade::pair::Area::Sky, autoshade::pair::Area::Ground]);
        assert!(json && region.is_none());
        let parsed = crate::Cli::try_parse_from(["autoshade", "pair", "composite", "a.png", "b.png", "--no-grain"]).expect("composite parses");
        let crate::Command::Pair { action: super::PairCmd::Composite { area, no_light, no_grain, no_dehaze, .. } } = parsed.command else { panic!("not pair composite") };
        assert_eq!((area, no_light, no_grain, no_dehaze), (autoshade::pair::Area::All, false, true, false));
        assert!(crate::Cli::try_parse_from(["autoshade", "pair", "measure", "a.png", "b.png", "--area", "water"]).is_err(), "an unknown area");
        let parsed = crate::Cli::try_parse_from(["autoshade", "pair", "composite", "a.arw", "b.arw", "--a-master", "a.tif"]).expect("a master parses");
        let crate::Command::Pair { action: super::PairCmd::Composite { a, a_master, .. } } = parsed.command else { panic!("not pair composite") };
        assert_eq!((a, a_master), (std::path::PathBuf::from("a.arw"), Some(std::path::PathBuf::from("a.tif"))), "A stays the photo, the master is its pixels");
        let parsed = crate::Cli::try_parse_from(["autoshade", "pair", "composite", "a.arw", "b.arw", "--fill", "c.arw", "--fill", "d.arw"]).expect("fill photos parse");
        let crate::Command::Pair { action: super::PairCmd::Composite { fills, .. } } = parsed.command else { panic!("not pair composite") };
        assert_eq!(fills, [std::path::PathBuf::from("c.arw"), std::path::PathBuf::from("d.arw")], "the fill photos in their order");
    }

    /// `pair measure --json` and `pair composite --json` on the synthetic
    /// pair (the whole frame: no segmenter): each prints its full report
    /// with the detail, the program's sentences and the paths it wrote; the
    /// composite is a fresh 16-bit TIFF of A's size, a second run takes
    /// another name, the inputs are unchanged, and the memory line is there.
    #[test]
    fn cli_pair_measure_and_composite_write_and_print_everything() {
        let dir = std::env::temp_dir().join(format!("as-cli-pair-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fx = autoshade::pair::fixtures::generate(&autoshade::pair::fixtures::Spec::default());
        let (a, b) = fx.write_pngs(&dir).unwrap();
        let (ha, hb) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
        // The whole frame needs no segmenter, so nothing here reaches the sidecar.
        let cfg = autoshade::config::Config::load();
        let run = |args: &[&str]| -> serde_json::Value {
            let mut argv = vec!["autoshade", "pair"];
            argv.extend_from_slice(args);
            let crate::Command::Pair { action } = crate::Cli::try_parse_from(argv).unwrap().command else { panic!("not pair") };
            let mut out = Vec::new();
            super::run_to(&cfg, action, &mut out).unwrap();
            serde_json::from_slice(&out).unwrap()
        };
        let (sa, sb) = (a.to_str().unwrap(), b.to_str().unwrap());
        let m = run(&["measure", sa, sb, "--json"]);
        assert!(m["align"]["detail"]["coverage"].is_object() && m["check"]["disagree"].is_array(), "{m}");
        assert!(m["said"][0].as_str().unwrap().starts_with("Measured photo B"), "{m}");
        let map = std::path::PathBuf::from(m["map"].as_str().expect("a map path"));
        assert!(map.is_file());
        let c = run(&["composite", sa, sb, "--json"]);
        let master = std::path::PathBuf::from(c["master"].as_str().expect("a master path"));
        let img = image::open(&master).expect("the master reads");
        assert!(matches!(img, image::DynamicImage::ImageRgb16(_)) && (img.width(), img.height()) == (480, 320), "{:?}", img.color());
        assert!(c["report"]["replace"]["detail"].is_object() && c["said"].is_array() && c["memory"]["estimate_mb"].as_u64().unwrap() > 0, "{c}");
        let again = run(&["composite", sa, sb, "--json", "--no-grain"]);
        let second = std::path::PathBuf::from(again["master"].as_str().unwrap());
        assert_ne!(second, master, "a second composite takes a fresh name");
        assert!(std::fs::read(&a).unwrap() == ha && std::fs::read(&b).unwrap() == hb, "the inputs are unchanged");
        for p in [map, master, second, std::path::PathBuf::from(c["map"].as_str().unwrap_or_default()), std::path::PathBuf::from(again["map"].as_str().unwrap_or_default())] {
            let _ = std::fs::remove_file(p);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
