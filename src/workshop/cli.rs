//! `autoshade workshop` without a window: the command's inputs and its
//! printout of each message's replies, steps, outcomes and requests.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{pair, Session, Tools};
use crate::config::Config;
use crate::workshop::{Cancel, Region, Spend, Step, Weight};

/// The command's inputs.
pub struct Args<'a> {
    pub photo: &'a Path,
    pub says: &'a [String],
    pub bench: &'a [PathBuf],
    pub yes: bool,
    pub region: Option<Region>,
    /// The folder an `each` over the folder runs through.
    pub folder: Option<&'a Path>,
    /// The custom-modules switch.
    pub modules: bool,
    /// Whether a `fit` may switch installed plug-ins on by itself.
    pub plug_ins: bool,
}

/// `autoshade workshop`: open the session, run each `--say` as one user
/// message, and print what was said, the steps, their outcomes and the
/// ledger to `out`.
pub fn cli(cfg: &Config, tools: &Tools<'_>, args: &Args<'_>, out: &mut dyn std::io::Write) -> Result<()> {
    if args.says.is_empty() {
        anyhow::bail!("nothing to do: give at least one --say \"…\"");
    }
    for b in args.bench {
        if !b.is_file() {
            anyhow::bail!("--bench {} does not exist", b.display());
        }
    }
    if let Some(f) = args.folder.filter(|f| !f.is_dir()) {
        anyhow::bail!("--folder {} is not a folder", f.display());
    }
    let mut s = Session::open(args.photo, args.bench.to_vec(), tools)?;
    s.region = args.region;
    s.folder = args.folder.map(Path::to_path_buf);
    s.modules = args.modules;
    s.plug_ins = args.plug_ins;
    let cancel = Cancel::new();
    for (k, said) in args.says.iter().enumerate() {
        writeln!(out, "you: {said}")?;
        let turn = s.turn(cfg, tools, said, args.yes, &cancel);
        for (ri, r) in turn.replies.iter().enumerate() {
            if !r.say.is_empty() {
                writeln!(out, "workshop: {}", r.say)?;
            }
            if let Some(a) = &r.ask {
                writeln!(out, "workshop asks: {a}")?;
            }
            if let Some(c) = &r.cannot {
                writeln!(out, "workshop cannot: {c}")?;
            }
            for st in &r.steps {
                writeln!(out, "  step {} [{}] {}", st.name(), if st.weight() == Weight::Direct { "direct" } else { "confirm" }, serde_json::to_string(st)?)?;
            }
            // What this reply's steps came to, before the next reply speaks.
            for ((st, o), _) in turn.ran.iter().zip(&turn.ran_reply).filter(|(_, k)| **k == ri) {
                pair::print_ran(out, args.photo, st, o)?;
            }
        }
        if !turn.waiting.is_empty() {
            let calls = turn.waiting.iter().fold(Spend::default(), |a, st| {
                let c = s.paid_calls_of(st);
                Spend { analysis: a.analysis + c.analysis, image: a.image + c.image }
            });
            writeln!(
                out,
                "  waiting (run again with --yes to do them): {} — at most {} analysis and {} image call(s)",
                turn.waiting.iter().map(Step::name).collect::<Vec<_>>().join(", "),
                calls.analysis,
                calls.image
            )?;
        }
        // The steps' own lines were printed with each reply above.
        for l in turn.after_steps() {
            writeln!(out, "workshop: {l}")?;
        }
        let total = s.ledger.snapshot();
        writeln!(
            out,
            "ledger: message {}: {} planner call(s), {} analysis + {} image request(s); this conversation: {} request(s)",
            k + 1,
            turn.planner_calls,
            turn.spend.analysis,
            turn.spend.image,
            total.total()
        )?;
    }
    writeln!(out, "active card: {}", s.card().name)?;
    Ok(())
}
