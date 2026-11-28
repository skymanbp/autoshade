//! The conversation memory the PROGRAM holds: what the user said, what the
//! workshop said back, which steps ran and how they ended. Each planner call
//! reads it rendered under a byte bound, newest lines kept.

use super::{english, Outcome, Reply, Step};

/// The bound on the rendered transcript in one planner request.
pub const TRANSCRIPT_MAX_BYTES: usize = 6_000;

/// The bound on one line, so one long sentence cannot take the whole budget.
const LINE_MAX_BYTES: usize = 600;

#[derive(Debug, Clone)]
enum Line {
    User(String),
    Said(String),
    Ran { step: String, ok: bool, note: String, facts: String },
    Waiting(Vec<String>),
    Dropped(Vec<String>),
}

/// The conversation so far.
#[derive(Debug, Clone, Default)]
pub struct Transcript {
    lines: Vec<Line>,
}

fn cut(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// A step in a few words for the transcript: its tag and its parameters.
fn step_words(s: &Step) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| s.name().to_string())
}

impl Transcript {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user(&mut self, text: &str) {
        self.lines.push(Line::User(cut(text.trim(), LINE_MAX_BYTES)));
    }

    /// What the workshop said back (the reply's `say`, `ask` or `cannot`, or
    /// the program's closing line).
    pub fn said(&mut self, text: &str) {
        if !text.trim().is_empty() {
            self.lines.push(Line::Said(cut(text.trim(), LINE_MAX_BYTES)));
        }
    }

    /// The reply's own words: `say`, then `ask` and `cannot` when present.
    pub fn reply(&mut self, r: &Reply) {
        self.said(&r.say);
        if let Some(a) = &r.ask {
            self.said(&format!("(asked) {a}"));
        }
        if let Some(c) = &r.cannot {
            self.said(&format!("(cannot) {c}"));
        }
    }

    /// One step and how it ended: its note, the program's own lines after
    /// it, and its facts.
    pub fn outcome(&mut self, step: &Step, o: &Outcome) {
        let facts = if o.facts.is_null() { String::new() } else { cut(&o.facts.to_string(), LINE_MAX_BYTES) };
        let note = std::iter::once(&o.note).chain(&o.caveats).map(english).collect::<Vec<_>>().join(" ");
        self.lines.push(Line::Ran { step: cut(&step_words(step), LINE_MAX_BYTES), ok: o.ok, note: cut(&note, LINE_MAX_BYTES), facts });
    }

    /// Steps of a reply that did not run because a step before them ended
    /// the reply (a `measure`).
    pub fn dropped(&mut self, steps: &[Step]) {
        if !steps.is_empty() {
            self.lines.push(Line::Dropped(steps.iter().map(|s| cut(&step_words(s), LINE_MAX_BYTES)).collect()));
        }
    }

    /// Steps shown to the user and waiting for a confirmation.
    pub fn waiting(&mut self, steps: &[Step]) {
        self.lines.push(Line::Waiting(steps.iter().map(|s| cut(&step_words(s), LINE_MAX_BYTES)).collect()));
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The transcript for the planner: one line each, oldest first, as many
    /// of the NEWEST lines as fit in `max` bytes (a line marks what was left
    /// out).
    pub fn render(&self, max: usize) -> String {
        let text = |l: &Line| match l {
            Line::User(t) => format!("user: {t}"),
            Line::Said(t) => format!("workshop: {t}"),
            Line::Ran { step, ok, note, facts } => {
                let end = if *ok { "done" } else { "failed" };
                if facts.is_empty() { format!("step {step}: {end} — {note}") } else { format!("step {step}: {end} — {note} {facts}") }
            }
            Line::Waiting(s) => format!("waiting for the user to confirm: {}", s.join(", ")),
            Line::Dropped(s) => format!("not run, the reply ended at its measure: {}", s.join(", ")),
        };
        // Room kept for the left-out marker, so the whole stays within `max`.
        let budget = max.saturating_sub(48);
        let mut kept: Vec<String> = Vec::new();
        let mut used = 0usize;
        for l in self.lines.iter().rev() {
            let t = text(l);
            if used + t.len() + 1 > budget {
                break;
            }
            used += t.len() + 1;
            kept.push(t);
        }
        let left_out = self.lines.len() - kept.len();
        kept.reverse();
        let mut out = String::new();
        if left_out > 0 {
            out.push_str(&format!("({left_out} earlier line(s) left out)\n"));
        }
        out.push_str(&kept.join("\n"));
        out
    }
}
