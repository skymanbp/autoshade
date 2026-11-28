//! `autoshade pair measure|composite A B`: the workshop's two-photo blocks on
//! their own, through the same functions the workshop's steps call
//! (`workshop::run::pair`), printing the blocks' reports — to compare the
//! numbers with the Python prototype's on the same inputs.

use std::path::PathBuf;

use anyhow::Result;
use autoshade::config::Config;
use autoshade::pair::{Area, Params, Rect};
use autoshade::pipeline;
use autoshade::workshop::run::pair::{composite_files, measure_files, CompositeJob, MeasureJob};

#[derive(clap::Subcommand)]
pub enum PairCmd {
    /// Put B on A, check where they disagree, and print the alignment and
    /// the check; the map of the disagreement is written to ./out.
    Measure {
        /// Photo A, the one B is put on.
        a: PathBuf,
        /// Photo B.
        b: PathBuf,
        /// An area to measure: all, sky, ground, subject or box; repeat for
        /// more (default: all).
        #[arg(long = "area", value_parser = parse_area)]
        areas: Vec<Area>,
        /// The box on A, as left,top,right,bottom fractions 0..1.
        #[arg(long = "box", value_parser = super::parse_region)]
        region: Option<autoshade::workshop::Region>,
        /// Print the reports as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Put B's area into A with the light, grain and haze matched, as a new
    /// master in ./out (never over a file), and print the report.
    Composite {
        a: PathBuf,
        b: PathBuf,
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

pub fn run(cmd: PairCmd) -> Result<()> {
    let cfg = Config::load();
    let sink = autoshade::diag::stderr();
    match cmd {
        PairCmd::Measure { a, b, areas, region, json } => {
            let areas = if areas.is_empty() { vec![Area::All] } else { areas };
            let part = pipeline::photo_base_part(&a);
            let m = measure_files(&cfg, sink, &MeasureJob { a: &a, b: &b, part: &part, areas: &areas, region: rect(region) })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({"align": m.align, "check": m.check}))?);
            } else {
                let r = &m.align;
                println!("scale {:.4}, rotation {:.3} deg, A {:?} px, B {:?} px", r.scale, r.rotation_deg, r.size_a, r.size_b);
                for f in &r.regions {
                    println!("  {}: {:?}, err {:.2} px, p90 {:.2} px, covered {:.3}, share {:.3}", f.area.name(), f.tier, f.err_px, f.p90_px, f.covered, f.share);
                }
                println!("ev {:.2}", m.check.ev);
                for d in &m.check.disagree {
                    println!("  disagree {}: {:?}, share {:.3}, {:.2} px", d.area.name(), d.kind, d.share, d.px);
                }
                println!("can replace {:?}, borrow texture {:?}", m.check.replace, m.check.borrow_texture);
            }
            if let Some(map) = m.map {
                let path = pipeline::claim_numbered(&pipeline::default_out(&a, "pair-map", "jpg"))?;
                std::fs::write(&path, map)?;
                println!("map -> {}", path.display());
            }
            Ok(())
        }
        PairCmd::Composite { a, b, area, no_light, no_grain, no_dehaze, region, json } => {
            let part = pipeline::photo_base_part(&a);
            let params = Params { areas: vec![area], area, light: !no_light, grain: !no_grain, dehaze: !no_dehaze, ..Params::default() };
            let done = composite_files(&cfg, sink, &CompositeJob { a: &a, b: &b, part: &part, params: &params, region: rect(region) })?;
            let out = pipeline::claim_numbered(&pipeline::default_out(&a, "composite", "tif"))?;
            if let Err(e) = pipeline::save_master(&out, done.picture, done.baked.as_ref()) {
                let _ = std::fs::remove_file(&out);
                return Err(e);
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&done.report)?);
            } else {
                let r = &done.report;
                println!("replaced {:.3} of the frame, seam {:.2} dE", r.replaced_share, r.seam_de);
                println!("light {:?}\ngrain {:?}\nhaze {:?}", r.light, r.grain, r.haze);
                for c in &r.caveats {
                    println!("  caveat {c:?}");
                }
            }
            println!("master -> {}", out.display());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    /// `pair measure` takes repeated areas and the JSON switch, `pair
    /// composite` defaults to the whole frame with every stage on, and an
    /// unknown area is refused. Catches: an area spelled other than the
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
    }
}
