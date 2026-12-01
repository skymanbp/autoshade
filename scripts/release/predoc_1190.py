# -*- coding: utf-8 -*-
"""Before the v1.19.0 bump (from predoc_1185.py): the test counts the documents quote, moved by what the lists say.

No local three-lane battery is run; the suite runs on the online runners. The names are those the Windows test
programs list (`<test program> --list`, and with `--ignored`), written by local_1190.sh `names` into
names/{lib,gui,cli}-names-1190.txt and names/{lib,gui,cli}-ignored-1190.txt, and compared here with v1.18.5's lists
(names/*-1185.txt, copied unchanged from rel1185/release-1185/names/). Nothing is typed: v1.18.5's counts are
asserted against its own lists, the nine names that left with the Lightroom pack must be among the removed, the
three new ignored GUI names must be the three new cameras, and the by-name sentence is built from the lists,
module by module.

v1.18.5's sentence said 2+2 contract tests (two programs under tests/). This release adds a third program,
tests/pair_cli_json.rs (one test, since 4a9b0d1). The owner ruled "2+2+1" (2026-11-30): the code commit moved the
documents' word and scripts/check_docs.py (CONTRACT_PROGRAMS) with it, so the anchors below already carry it, and
the online run's contract counts are asserted to be that word, in the registry's order.

Runs BEFORE bump_1190.py, so the anchors carry the old version word ("the v1.18.5 battery").
usage: predoc_1190.py [--write]      tree: $REL_TREE (default the Workshop lane's tree)"""
import collections
import json
import os
import sys

sys.stdout.reconfigure(encoding="utf-8")
ROOT = os.environ.get("REL_TREE", "D:/Projects/.worktrees/autoshade/workshop/wire").replace(chr(92), "/").rstrip("/") + "/"
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
NL, CRLF = chr(10), chr(13) + chr(10)
OLD_V = "1.18.5"
OLD_LIB, OLD_LIB_PASS, OLD_LIB_IGN = 2077, 2054, 23
OLD_CLI, OLD_GUI, OLD_GUI_PASS, OLD_GUI_IGN = 30, 383, 371, 12
OLD_CONTRACT = "2+2+1"
CONTRACT_WORD = "2+2+1"
# check_docs.CONTRACT_PROGRAMS' order, as positions in the online run's list (cargo runs tests/ alphabetically:
# pair_cli_json, repro_deleted_version_resurrection, repro_version_names_follow_their_number)
CONTRACT_ORDER = (1, 2, 0)
GUI_NEW_IGNORED = {"tests::workshop_screenshots", "tests::ws_pair_screenshots", "tests::ws_builtin_screenshots"}
# The nine library tests that left with the me6-2026-09 pack and the lr-payload-2026-09 sidecars (9aa8686).
LIB_GONE = {
    "render::lr_pack::the_pack_imports_every_active_correction_and_names_only_the_inactive",
    "render::lr_pack::the_packs_lightroom_rotation_survives_the_import",
    "render::lr_pack::lightroom_and_the_engine_both_draw_one_ellipse_for_every_roundness",
    "render::lr_pack::one_law_three_faces_a_turn_saved_here_reaches_lightroom_and_comes_back",
    "render::lr_pack::an_inactive_correction_is_skipped_by_both_engines_and_survives_a_merge",
    "render::lr_pack::the_packs_radial_boundary_is_the_stored_ellipse_at_every_size",
    "render::lr_pack::export_lr_pack_renders_for_the_mask_measurement",
    "render::lr_pack::codes_lists_only_the_spelling_its_readers_open",
    "xmp::payload_tests::the_real_lightroom_rewrites_read_as_measured",
}
WORDS = {1: "one", 2: "two", 3: "three", 4: "four", 5: "five", 6: "six", 7: "seven", 8: "eight", 9: "nine"}


def names(f):
    return set(open(HERE + "/names/" + f, encoding="utf-8").read().split())


def load(rel):
    raw = open(ROOT + rel, "rb").read()
    return raw.decode("utf-8").replace(CRLF, NL), CRLF.encode() in raw


def once(t, old, new):
    n = t.count(old)
    assert n == 1, (n, old[:90])
    return t.replace(old, new)


def module(n):
    """The test's library module, as the documents name modules: `workshop::`, `render::`, `pair::` …"""
    return n.split("::")[0] + "::"


old_lib, lib, lib_ign = names("lib-names-1185.txt"), names("lib-names-1190.txt"), names("lib-ignored-1190.txt")
old_gui, gui, gui_ign = names("gui-names-1185.txt"), names("gui-names-1190.txt"), names("gui-ignored-1190.txt")
old_cli, cli = names("cli-names-1185.txt"), names("cli-names-1190.txt")
assert (len(old_lib), len(old_gui), len(old_cli)) == (OLD_LIB, OLD_GUI, OLD_CLI), (len(old_lib), len(old_gui), len(old_cli))
assert len(names("lib-ignored-1185.txt")) == OLD_LIB_IGN and len(names("gui-ignored-1185.txt")) == OLD_GUI_IGN
assert lib_ign <= lib and gui_ign <= gui
assert gui_ign - names("gui-ignored-1185.txt") == GUI_NEW_IGNORED, sorted(gui_ign ^ names("gui-ignored-1185.txt"))
assert not names("gui-ignored-1185.txt") - gui_ign, sorted(names("gui-ignored-1185.txt") - gui_ign)

LIB, GUI, CLI = len(lib), len(gui), len(cli)
LIB_IGN, GUI_IGN = len(lib_ign), len(gui_ign)
LIB_PASS, GUI_PASS = LIB - LIB_IGN, GUI - GUI_IGN
lib_add, lib_rem = lib - old_lib, old_lib - lib
gui_add, gui_rem = gui - old_gui, old_gui - gui
cli_add, cli_rem = cli - old_cli, old_cli - cli
assert LIB_GONE <= lib_rem, sorted(LIB_GONE - lib_rem)
# Two of the nine were ignored in v1.18.5 (the producer) or not (the rest): the ignored list moves with them.
lib_ign_gone = names("lib-ignored-1185.txt") - lib_ign
assert lib_ign_gone <= lib_rem, sorted(lib_ign_gone - lib_rem)

by_mod = collections.Counter(module(n) for n in lib_add)
by_mod_rem = collections.Counter(module(n) for n in lib_rem - LIB_GONE)
print(f"library {OLD_LIB} -> {LIB} ({LIB_PASS} + {LIB_IGN} ignored), +{len(lib_add)} / -{len(lib_rem)}; "
      f"CLI {OLD_CLI} -> {CLI} (+{len(cli_add)} / -{len(cli_rem)}); "
      f"GUI {OLD_GUI} -> {GUI} ({GUI_PASS} + {GUI_IGN} ignored), +{len(gui_add)} / -{len(gui_rem)}")
print("library added, by module:", ", ".join(f"{m} +{n}" for m, n in by_mod.most_common()))
print("library removed beside the nine Lightroom-pack names:", sorted(lib_rem - LIB_GONE) or "none")
print("CLI added:", sorted(cli_add) or "none", "; removed:", sorted(cli_rem) or "none")
print("GUI removed:", sorted(gui_rem) or "none")

online = json.load(open(HERE + "/names/online.json", encoding="utf-8"))
contract = online["linux"]["contract"]
print("contract programs on the online run (tests/*.rs, by name):", contract)
if CONTRACT_WORD is None:
    print("CONTRACT_WORD is unset: the owner rules how the third contract program is counted, and check_docs.py "
          "moves with it; nothing is written until then.")


def counts_phrase(c, plus_only=False):
    parts = [f"{m} +{n}" for m, n in sorted(c.items(), key=lambda kv: (-kv[1], kv[0]))]
    return ", ".join(parts)


rem_other = sorted(lib_rem - LIB_GONE)
# The removed names beside the Lightroom-pack nine are the tests of v1.18's three-way analysis method (the
# `statement` and `auto` approaches and their stated-look reverse fit), which this release takes out, and the
# library's scene-only ranking, which the scene-and-light rule replaces. Asserted by name, so a removal of any
# other kind stops the script instead of riding along under this sentence.
METHOD_GONE = ("advisor::look::", "advisor::statement::", "pipeline::statement::", "pipeline::develop::tests::auto_",
               "pipeline::develop::tests::controls_is_byte_for_byte_todays_flow",
               "pipeline::develop::tests::statement_returns_the_judges_decision_as_the_verdict",
               "pipeline::develop::tests::the_approach_spellings_round_trip_and_the_default_is_controls",
               "pipeline::develop::tests::the_choice_shows_the_reference_then_todays_then_the_statements_develop",
               "pipeline::develop::tests::the_rubric_the_judge_is_sent_carries_the_band_the_gate_reads",
               "pipeline::develop::tests::where_the_statement_cannot_run_auto_is_todays_analysis_with_a_note",
               "library::tests::the_scene_alone_ranks")
stray = [n for n in rem_other if not n.startswith(METHOD_GONE)]
assert not stray, stray
rem_phrase = ", ".join(f"{m} {n}" for m, n in sorted(by_mod_rem.items(), key=lambda kv: (-kv[1], kv[0])))
BYNAME = (
    "> screenshots). For v1.19.0, by name against the v1.18.5 battery: library" + NL +
    f"> +{len(lib_add)} / −{len(lib_rem)} — added by module: {counts_phrase(by_mod)};" + NL +
    f"> removed: the {WORDS[len(LIB_GONE)]} tests that read the Lightroom export pack and the" + NL +
    "> sidecars Lightroom rewrote, which are no longer on the project's machine" +
    (f", and {len(rem_other)} of the three-way analysis method and the scene-only reference ranking this release takes out ({rem_phrase})" if rem_other else "") + ";" + NL +
    (f"> CLI +{len(cli_add)} / −{len(cli_rem)}" if cli_add or cli_rem else "> the CLI list is v1.18.5's") +
    f"; GUI +{len(gui_add)} / −{len(gui_rem)}, three of the added" + NL +
    "> ignored (the offline cameras for the Workshop, its two-photo steps and its" + NL +
    "> modules fold). For v1.18.5, by name against the v1.18.4 battery: library" + NL
)
print(BYNAME)

if CONTRACT_WORD is None:
    sys.exit(3)
CW = CONTRACT_WORD
assert len(contract) == 3 and "+".join(str(contract[i]) for i in CONTRACT_ORDER) == CW, (contract, CW)

out = {}
t, c = load("README.md")
t = once(t, f"| Automated test battery | {OLD_LIB} library / {OLD_CLI} CLI / {OLD_GUI} GUI / {OLD_CONTRACT} contract tests |",
         f"| Automated test battery | {LIB} library / {CLI} CLI / {GUI} GUI / {CW} contract tests |")
t = once(t, f"**{OLD_LIB} library ({OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic probes) / {OLD_CLI} CLI / {OLD_GUI} GUI / {OLD_CONTRACT} contract** tests.",
         f"**{LIB} library ({LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic probes) / {CLI} CLI / {GUI} GUI / {CW} contract** tests.")
out["README.md"] = (t, c)

t, c = load("docs/ARCHITECTURE.md")
t = once(t,
         f"> {OLD_LIB} library + {OLD_CLI} CLI + {OLD_GUI} GUI + {OLD_CONTRACT} contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {OLD_GUI_PASS} pass + twelve ignored (an explicit scratch-recipe export" + NL +
         "> probe, a table of a selected mask's row widths and the offline panel, window, mode-workspace, Settings, controls-width, library, Versions-section, .xmp-question, selected-mask and Updates-row screenshots) in the ordinary battery. One of the" + NL,
         f"> {LIB} library + {CLI} CLI + {GUI} GUI + {CW} contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {GUI_PASS} pass + fifteen ignored (an explicit scratch-recipe export" + NL +
         "> probe, a table of a selected mask's row widths and the offline panel, window, mode-workspace, Settings, controls-width, library, Versions-section, .xmp-question, selected-mask, Updates-row, Workshop, two-photo and modules-fold screenshots) in the ordinary battery. One of the" + NL)
t = once(t, "> screenshots). For v1.18.5, by name against the v1.18.4 battery: library" + NL, BYNAME)
out["docs/ARCHITECTURE.md"] = (t, c)
assert GUI_IGN == 15, GUI_IGN

t, c = load("docs/TECH_STACK.md")
t = once(t,
         f"- The current battery is **{OLD_LIB} library ({OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic" + NL +
         f"  probes) / {OLD_CLI} CLI / {OLD_GUI} GUI / {OLD_CONTRACT} contract** tests — the v{OLD_V} battery; v1.6.0",
         f"- The current battery is **{LIB} library ({LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic" + NL +
         f"  probes) / {CLI} CLI / {GUI} GUI / {CW} contract** tests — the v{OLD_V} battery; v1.6.0")
out["docs/TECH_STACK.md"] = (t, c)

t, c = load("site/index.html")
t = once(t, f"The v{OLD_V} battery: {OLD_LIB} library, {OLD_CLI} CLI, {OLD_GUI} GUI and {OLD_CONTRACT} contract tests.",
         f"The v{OLD_V} battery: {LIB} library, {CLI} CLI, {GUI} GUI and {CW} contract tests.")
out["site/index.html"] = (t, c)

if "--write" in sys.argv:
    for rel, (t, c) in out.items():
        open(ROOT + rel, "wb").write((t.replace(NL, CRLF) if c else t).encode("utf-8"))
    print("written:", ", ".join(out))
else:
    print("ok (dry run):", ", ".join(out))
