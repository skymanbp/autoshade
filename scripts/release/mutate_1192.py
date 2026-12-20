# -*- coding: utf-8 -*-
"""v1.19.2: the rules this release adds (v1.19.1..d13100a), each broken by hand once, in a clean detached copy
(rel1192/mut, standing on d13100a). Every break is one line, must hit exactly once, and is in a different
function from the others of its round. A round is one build: L1..L3 the library (`--lib`), GA/GB the window
(`--features gui --bin autoshade-gui`). Breaks whose guarding tests would also be tripped by another break are
put in different rounds, so each expected red is its own break's. `apply R` writes round R's breaks; `restore`
puts the files back with git and proves the tree is clean; `expect R log` reads the test log.
BL / BG: baseline (no break).
usage: mutate_1192.py apply R | restore | expect R LOG | names R"""
import io
import subprocess
import sys

TREE = "D:/Projects/.worktrees/autoshade/rel1192/mut/"
HEAD = "d13100a"
BREAKS = [
    # (round, file, the line as it stands, the line broken, the rule, the test expected red)
    # -- rule 4: a radial's angle is a rigid pixel rotation; angle 0 bit-identical (b61437d)
    ("L1", "src/render/mask_weight.rs", "mask_weight_at(g, nx, ny, bmp, w / h)", "mask_weight_at(g, nx, ny, bmp, 1.0)",
     "4: a turned radial is rotated in square pixels of its real frame",
     "a_pixel_circle_covers_the_same_pixels_at_every_angle"),
    ("L2", "src/render/mask_weight.rs", "            return (px / self.rx, py / self.ry);",
     "            return (px * self.aspect / (self.rx * self.aspect), py / self.ry);",
     "4: angle 0 keeps the pre-change arithmetic bit for bit",
     "an_unrotated_radial_weighs_exactly_as_before_the_pixel_rotation"),
    # -- rule 5: old turned radials converted exactly, once, stamped MASK_RADIAL_ERA (5b70a57)
    ("L3", "src/render/mask_weight.rs", "    let (nrx, nry) = (u / s, v);", "    let (nrx, nry) = (u, v);",
     "5: legacy_radial_to_pixel restates an old radial to the same coverage",
     "a_legacy_radial_converts_to_the_same_coverage_exactly"),
    ("L2", "src/recipe.rs", "        if self.mask_wb_era >= MASK_RADIAL_ERA {", "        if self.mask_wb_era > MASK_RADIAL_ERA {",
     "5: convert_legacy_radials happens once (gated on the stamp)",
     "a_legacy_recipe_converts_its_radials_once"),
    ("L1", "src/pipeline.rs", "        r.mask_wb_era = crate::recipe::MASK_RADIAL_ERA;\n        return moved;",
     "        r.mask_wb_era = r.mask_wb_era;\n        return moved;",
     "5: convert_legacy_masks stamps MASK_RADIAL_ERA on a recipe with no turned radial",
     "the_load_door_restates_an_older_builds_turned_radials_in_the_photos_frame"),
    # -- rule 1: Export to the destination folder numbers (f32e9d1)
    ("GA", "src/bin/gui/export.rs", "                self.start_render_to(out, OutName::Numbered);",
     "                self.start_render_to(out, OutName::Chosen);",
     "1: the workspace Export to the destination folder numbers",
     "a_second_workspace_export_keeps_the_first_file"),
    ("GB", "src/bin/gui/export.rs", "let out = autoshade::pipeline::claim_numbered(&named)?;", "let out = named.clone();",
     "1: the batch export numbers",
     "a_second_workspace_export_keeps_the_first_file"),
    # -- rule 2: a side panel's column keeps its width while the edge is dragged (9284af0)
    ("GA", "src/bin/gui/side_panel.rs",
     "    let dragging = ctx.read_response(id.with(\"__resize\")).is_some_and(|r| r.dragged());",
     "    let dragging = ctx.read_response(id.with(\"__resize\")).is_some_and(|r| r.dragged()) && false;",
     "2: the column keeps its width while the resize handle is dragged",
     "a_side_panels_column_keeps_its_width_until_the_drag_ends"),
    # -- rule 3: the mask overlay steps aside on an effect edit, shows on a coverage edit (1a6f142)
    ("GA", "src/bin/gui/model.rs", "            let effect = self.recipe.is_some() && key == self.key;",
     "            let effect = false;",
     "3: an effect edit hides the overlay",
     "the_mask_overlay_steps_aside_while_the_effect_is_edited"),
    ("GB", "src/bin/gui/model.rs", "            let effect = self.recipe.is_some() && key == self.key;",
     "            let effect = self.recipe.is_some();",
     "3: a coverage edit shows the overlay",
     "the_mask_overlay_steps_aside_while_the_effect_is_edited"),
    # -- rule 6: mask parts (c2af587)
    ("GA", "src/bin/gui/panels/develop.rs", "                    Some(c) => &mut m.components[c].geometry,",
     "                    Some(_) => &mut m.mask,",
     "6: Edge feather / Angle change the selected part",
     "the_geometry_controls_change_the_selected_part"),
    ("GA", "src/bin/gui/util.rs", "            MaskGeometry::Radial { flipped, .. } => *flipped = !*flipped,",
     "            MaskGeometry::Radial { flipped, .. } => *flipped = *flipped,",
     "6: deleting the base promotes the first part with its coverage",
     "deleting_the_base_promotes_the_first_part_with_its_coverage"),
    ("GA", "src/bin/gui/masks.rs", "                let Ok(promoted) = mask_without_base(m) else {",
     "                let Ok(promoted) = mask_without_base(m).or_else(|_| Ok::<_, ()>(m.clone())) else {",
     "6: a base whose next part cannot keep its coverage is not deleted",
     "a_base_whose_next_part_cannot_carry_its_inversion_is_not_deleted"),
]


def git(*a):
    return subprocess.run(["git", "-C", TREE, *a], capture_output=True, text=True, encoding="utf-8").stdout


def of(rnd):
    # BL / BG: the baseline, nothing broken, every library / window guard run once on the clean tree.
    return [b for b in BREAKS if b[0] == rnd]


def guards(rnd):
    if rnd in ("BL", "BG"):
        return [b for b in BREAKS if b[0][0] == rnd[1]]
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
