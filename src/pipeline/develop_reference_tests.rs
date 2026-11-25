//! The reference library must TAKE EFFECT (owner, 2026-11-22): its measured
//! areas become targets mixed by the strength, the dose pushes toward them,
//! the whole instruction rides every call, and the rationale says how far
//! the result went toward them.

use super::super::{Checked, EditSession};
use super::*;

fn entry(tag: &str, n: usize) -> crate::library::Entry {
    crate::library::Entry {
        id: format!("{tag}{}x{n}", std::process::id()),
        path: format!("refs/{tag}-{n}.jpg"),
        stamp: crate::library::Stamp { len: 1, modified: 2 },
        image: vec![0.0; 4],
        phrases: Some(format!("{tag} finished dusk, open shadows")),
        settings: None,
        settings_checked: None,
    }
}

struct Done {
    recipe: EditRecipe,
    notes: Vec<Note>,
    bodies: Vec<String>,
}

/// One library-guided analysis over these references (closest first), with
/// the pictures shown, the check on.
fn guided(tags: &[&str], script: Vec<String>) -> Done {
    let (url, seen, handle) = stub_endpoint(script.into_iter().map(|b| (200, "application/json", b)).collect());
    let (dir, png) = fixture_png("edit-refs");
    let cfg = stub_cfg(&url);
    let req = GradeRequest { guide: Guide::Library, style: 0.8, send_reference_image: true, ..GradeRequest::default() };
    let entries: Vec<crate::library::Entry> = tags.iter().enumerate().map(|(i, t)| entry(t, i)).collect();
    let hits: Vec<crate::library::Hit<'_>> = entries.iter().map(|e| crate::library::Hit { entry: e, scene: 0.9 }).collect();
    let t = tools(&dir);
    let session = EditSession::prepare(&png, &cfg, &req, None, &hits, None, &t).expect("the start is measured");
    let first = session.round(None).expect("the first round");
    let say = |_: &str| {};
    let style_look = crate::library::look_summary(&hits);
    let ctx = Checked { raw: &png, cfg: &cfg, req: &req, direction: None, style_look: style_look.as_deref(), adjusting: false, tools: &t, say: &say };
    let (recipe, _, notes) = ctx.judged(&session, first);
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
    Done { recipe, notes, bodies }
}

/// Every call of the chain carries the whole instruction: the references'
/// words and numbers and their pictures ride the edit call, the check, the
/// revision and its check — not a one-line summary.
///
/// MUTATION: send the check only the look summary (or drop the references
/// from the revision) — the containment or the image-count assertions go red.
#[test]
fn every_call_carries_the_references_words_numbers_and_pictures() {
    let d = guided(&["bright"], vec![exposure(0.1), checked("revise", 50, true, Some("much brighter, like the reference")), exposure(0.3), super::rechecked("accept", 85, true, true)]);
    assert_eq!(d.bodies.len(), 4);
    for (i, b) in d.bodies.iter().enumerate() {
        let t = text_of(b);
        assert!(t.contains("photograph 1: bright finished dusk, open shadows"), "call {i} carries the words: {t}");
        assert!(t.contains("L* at the 2/25/50/75/98% tonal anchors"), "call {i} carries the numbers");
        assert!(t.contains("THE REFERENCES' TARGETS"), "call {i} carries the targets");
    }
    assert_eq!(images_of(&d.bodies[0]).len(), 2, "the start and the reference");
    assert_eq!(images_of(&d.bodies[1]).len(), 3, "before, after and the reference");
    assert_eq!(images_of(&d.bodies[2]).len(), 3, "the first result (the revision's start), the reference, and the footprint of the mask the engine made");
    assert!(text_of(&d.bodies[2]).contains("MASK FOOTPRINTS - IMAGE 3"), "{}", text_of(&d.bodies[2]));
    assert!(text_of(&d.bodies[1]).contains("THE PHOTOGRAPHER'S REFERENCES - part of the instruction"));
}

/// A reply that UNDER-USES the reference — a token edit, no look stated — is
/// dosed toward the references' targets by measurement, and the rationale
/// says how far the result went toward the references' areas.
///
/// MUTATION: build goals only from the model's stated looks (drop the
/// targets) — the edit stays at 0.05 and the reading names no reference.
#[test]
fn a_reply_that_ignores_the_reference_is_dosed_toward_it() {
    let d = guided(&["bright"], vec![exposure(0.05), checked("accept", 80, true, None)]);
    assert!(d.recipe.exposure_ev > 0.08, "dosed up toward the references: {}", d.recipe.exposure_ev);
    assert!(d.recipe.rationale.contains("against the references' sky") || d.recipe.rationale.contains("against the references' ground"), "{}", d.recipe.rationale);
    let check = text_of(&d.bodies[1]);
    assert!(check.contains("against the references'"), "the judge reads the same reading: {check}");
    assert!(d.notes.iter().any(|n| n.key == keys::EDIT_READING));
}

/// Two different references on the same photo, the same reply (a little
/// more exposure): toward a bright reference the edit is raised, toward a
/// dark one it is cut — the results differ, each in its own reference's
/// direction.
///
/// MUTATION: mix the targets from the start alone (ignore the references) —
/// the two results are the same and this goes red.
#[test]
fn two_references_give_different_results_each_in_its_own_direction() {
    let bright = guided(&["bright"], vec![exposure(0.2), checked("accept", 80, true, None)]);
    let mid = guided(&["dark"], vec![exposure(0.2), checked("accept", 80, true, None)]);
    assert!(bright.recipe.exposure_ev > mid.recipe.exposure_ev + 0.05, "bright {} vs dark {}", bright.recipe.exposure_ev, mid.recipe.exposure_ev);
    let l = |r: &EditRecipe| {
        let lab = crate::advisor::look::lab_of_image(&crate::render::develop_preview(&frame_image(), r).to_rgb8());
        lab.iter().map(|p| p[0]).sum::<f32>() / lab.len() as f32
    };
    let (lb, lm) = (l(&bright.recipe), l(&mid.recipe));
    assert!(lb > lm + 3.0, "the bright reference's result is the brighter: {lb:.1} vs {lm:.1}");
}
