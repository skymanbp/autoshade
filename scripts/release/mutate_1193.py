# -*- coding: utf-8 -*-
"""v1.19.3: the rules this release adds (v1.19.2..ba18874: the reverse fit can target any card), each broken by
hand once, in a clean detached copy (rel1193/mut, standing on ba18874). Every break must hit exactly once. All
rounds are the window (`--features gui --bin autoshade-gui`); breaks guarded by the same test are in different
rounds, so each expected red is its own break's. BG: baseline (no break).
usage: mutate_1193.py apply R | restore | expect R LOG | names R"""
import io
import subprocess
import sys

TREE = "D:/Projects/.worktrees/autoshade/rel1193/mut/"
HEAD = "ba18874"
BREAKS = [
    ("G1", "src/bin/gui/canvas.rs", "        if self.fit_target_is_source() {\n            return None;",
     "        if false {\n            return None;",
     "a target card that is the fit's starting card is refused",
     "any_card_but_the_starting_one_is_a_fit_target"),
    ("G1", "src/bin/gui/workers.rs", "                            self.fit_to = None; // \u2026and a picked target card",
     "                            // removed", "opening a photo forgets the picked target card",
     "opening_a_photo_forgets_the_picked_target_card"),
    ("G2", "src/bin/gui/canvas.rs", "let recipe = if i == self.active { self.recipe.clone() } else { v.recipe.clone() };",
     "let recipe = v.recipe.clone();", "the active card's target is the canvas's live develop",
     "any_card_but_the_starting_one_is_a_fit_target"),
    ("G2", "src/bin/gui/canvas.rs", "        let _ = std::fs::remove_file(&tmp);", "        let _ = &tmp;",
     "a card target's temp render is removed", "a_card_target_renders_its_develop_into_the_pixels"),
    ("G3", "src/bin/gui/canvas.rs", "        let i = self.fit_to_index()?;",
     "        let i = self.fit_to_index().filter(|&i| self.variants[i].kind == VariantKind::Generated)?;",
     "any card is a target, not only a generated one", "fit_target_reads_the_ai_cards_raster_and_renders_the_edited_cards_develop"),
    ("G3", "src/bin/gui/canvas.rs", "render_to_file(source, &recipe, &tmp,", "render_to_file(source, &EditRecipe::default(), &tmp,",
     "a card target is rendered with the card's develop", "a_card_target_renders_its_develop_into_the_pixels"),
    ("G4", "src/bin/gui/canvas.rs", "        if let Some(p) = &self.fit_ref {\n            return Some(FitTarget::File(p.clone()));\n        }\n        if self.fit_target_is_source",
     "        if self.fit_target_is_source", "a picked reference file wins over any card",
     "any_card_but_the_starting_one_is_a_fit_target"),
    ("G4", "src/bin/gui/canvas.rs", "            .filter(|&i| !self.variants[i].id.is_empty())\n            .map(|i| (self.variants[i].id.clone(), self.numbered_card_label(i)))\n            .collect();\n        let auto = if",
     "            .filter(|&i| i == self.active && !self.variants[i].id.is_empty())\n            .map(|i| (self.variants[i].id.clone(), self.numbered_card_label(i)))\n            .collect();\n        let auto = if",
     "the To menu lists every card", "the_to_menu_lists_every_card_and_automatic_is_the_active_one"),
]


def git(*a):
    return subprocess.run(["git", "-C", TREE, *a], capture_output=True, text=True, encoding="utf-8").stdout


def of(rnd):
    # BL / BG: the baseline, nothing broken, every library / window guard run once on the clean tree.
    return [b for b in BREAKS if b[0] == rnd]


def guards(rnd):
    if rnd == "BG":
        return list(BREAKS)
    return of(rnd)


cmd = sys.argv[1]
if cmd == "apply":
    assert git("status", "--porcelain") == "", "the tree is not clean"
    assert git("rev-parse", "--short=7", "HEAD").strip() == HEAD
    for rnd, rel, a, b, rule, test in of(sys.argv[2]):
        s = io.open(TREE + rel, encoding="utf-8", newline="").read()
        crlf = "\r\n" in s
        aa, bb = (a.replace("\n", "\r\n"), b.replace("\n", "\r\n")) if crlf else (a, b)
        assert s.count(aa) == 1, (rel, a, s.count(aa))
        io.open(TREE + rel, "w", encoding="utf-8", newline="").write(s.replace(aa, bb))
        print(f"[{rnd}] broken: {rel}: {rule} -> expect {test}")
    print(git("diff", "--stat"))
elif cmd == "restore":
    files = sorted({b[1] for b in BREAKS})
    subprocess.run(["git", "-C", TREE, "checkout", "--", *files], check=True)
    left = git("status", "--porcelain")
    print("restored; git status --porcelain:", repr(left), f"| diff --stat vs {HEAD}:", repr(git("diff", "--stat", HEAD)))
    assert left == ""
elif cmd == "names":
    print(" ".join(sorted({b[5] for b in guards(sys.argv[2])})))
elif cmd == "expect":
    log = open(sys.argv[3], encoding="utf-8", errors="replace").read().splitlines()
    base = sys.argv[2] in ("BL", "BG")
    for rnd, rel, a, b, rule, test in guards(sys.argv[2]):
        if base:
            ok = any(l.startswith("test ") and l.split()[1].endswith(test) and l.rstrip().endswith("ok") for l in log)
            print(f"[{sys.argv[2]}] " + ("baseline ok  " if ok else "baseline NOT ok  ") + test)
            continue
        ran = any(l.startswith("test ") and l.split()[1].endswith(test) for l in log)
        red = any(l.startswith("test ") and l.split()[1].endswith(test) and "FAILED" in l for l in log)
        print(f"[{rnd}] " + ("RED   " if red else ("GREEN " if ran else "NOTRUN ")) + test + "  <- " + rule)
