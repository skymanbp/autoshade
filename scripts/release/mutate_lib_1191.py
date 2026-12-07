# -*- coding: utf-8 -*-
"""v1.19.1: the library rules this release adds, each broken by hand once, all in one build, in the lane tree
(rel1191/v1190, standing on b3c6b67). Every break is one line, must hit exactly once, and is in a different
function, so each expected test goes red for its own break. `apply` writes the breaks; `restore` puts the files
back with git and proves the tree is clean. The tests are run between the two by mutate_lib_1191.sh.
usage: mutate_lib_1191.py apply|restore"""
import io
import subprocess
import sys

TREE = "D:/Projects/.worktrees/autoshade/rel1191/v1190/"
BREAKS = [
    # (file, the line as it stands, the line broken, the rule, the test expected red)
    ("src/workshop/refs.rs", "    if refs.len() > max {", "    if refs.len() > max + 9 {",
     "more references than the step takes are refused", "refs_that_cannot_be_run_are_refused_plainly"),
    ("src/workshop/refs.rs", "    if let Some(h) = held {", "    if let Some(h) = held.filter(|_| false) {",
     "the window's unsaved develop of a reference wins", "a_reference_is_its_held_then_saved_develop_then_as_it_opened"),
    ("src/workshop/refs.rs", "if let Some(why) = crate::generative::reference::template_refusal(cfg) {",
     "if let Some(why) = crate::generative::reference::template_refusal(cfg).filter(|_| false) {",
     "a template without a place refuses the step before anything is made",
     "a_reimagine_after_b_sends_b_and_a_template_without_a_place_refuses"),
    ("src/workshop/plan.rs", "let unpictured = if view.unpictured.is_empty() {", "let unpictured = if true {",
     "the planner is told which bench photos it has no picture of",
     "the_planner_hears_which_photos_have_no_picture_and_no_size"),
    ("src/pipeline/edit_named.rs", "weight: 1.0, named: true }", "weight: 1.0, named: false }",
     "named references are said to be named", "named_photographs_ride_the_edit_call_in_order_as_named"),
    ("src/generative_reference.rs", "    if reference { format!(", "    if reference && false { format!(",
     "OpenAI's call says what the second picture is", "the_openai_body_carries_the_reference_after_the_photograph"),
]


def git(*a):
    return subprocess.run(["git", "-C", TREE, *a], capture_output=True, text=True, encoding="utf-8").stdout


if sys.argv[1] == "apply":
    assert git("status", "--porcelain") == "", "the lane tree is not clean"
    assert git("rev-parse", "--short", "HEAD").strip() == "b3c6b67"
    for rel, a, b, rule, test in BREAKS:
        s = io.open(TREE + rel, encoding="utf-8", newline="").read()
        assert s.count(a) == 1, (rel, a, s.count(a))
        io.open(TREE + rel, "w", encoding="utf-8", newline="").write(s.replace(a, b))
        print(f"broken: {rel}: {rule} -> expect {test}")
elif sys.argv[1] == "restore":
    files = sorted({b[0] for b in BREAKS})
    subprocess.run(["git", "-C", TREE, "checkout", "--", *files], check=True)
    left = git("status", "--porcelain")
    print("restored; git status --porcelain:", repr(left), "| diff vs b3c6b67:", repr(git("diff", "--stat", "b3c6b67")))
    assert left == ""
elif sys.argv[1] == "expect":
    log = open(sys.argv[2], encoding="utf-8", errors="replace").read()
    for rel, a, b, rule, test in BREAKS:
        red = any(l.startswith("test ") and test in l and "FAILED" in l for l in log.splitlines())
        print(("RED   " if red else "GREEN ") + test + "  <- " + rule)
