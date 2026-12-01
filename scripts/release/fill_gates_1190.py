# -*- coding: utf-8 -*-
"""v1.19.0 (from fill_gates_1185.py): the release notes' Gates section, written from what was read. Nothing is typed
that a file holds; every input must be THIS release's code commit's, green, or the script refuses:
  names/online.json             the online run on the code commit (online_read_1190.sh <run id>)
  names/*-1185.txt, *-1190.txt  the by-name lists of the Windows test programs (v1.18.5's copied from rel1185;
                                this release's from local_1190.sh `names`)
  names/windows-only.txt        the library names no Linux log shows (written by gates_read_1190.py)
  local/summary.log             the local run on the code commit: WANT=<sha> local_1190.sh lib gui cli contract
                                clippy names docs calib (one ALL_DONE line per call, each head = sha, red=0)
  local/lib.log                 the library run's own log (each Windows-only name must show `ok` in it)
  local/py-check_docs.log, docdrift.log, i18n.log, fonts.log, py.log, pyside.log   the docs step
  local/calib.log               the calibration-photo tests for what this release touched, on the code commit
  ../logs/legs-ref.log          the reference pair fitted again at three strengths (ref_legs_1190.sh), each compared
                                byte for byte with v1.18.5's
Not read, on purpose: wire-lane/close_p3/ (the Workshop branch's closing run), wire-lane/verify_removal.log and
wire-lane/calib_gated.log are on earlier commits (902e523..0b083d4 with uncommitted work, 9aa8686, 0b083d4);
local_1190.sh repeats their steps on the code commit, and that run is what the notes quote.
Two paragraphs are the maintainer's own words and stay `待填` until written by hand: the real-photo trial of the
Workshop, and the break checks of the rules this release adds (if any were made). reflow_gates_1190.py refuses
while a `待填` is left.
usage: fill_gates_1190.py run=<run id> sha=<short sha of the code commit> jobs=<n> [--write]
       tree: $REL_TREE (default the Workshop lane's tree)"""
import json
import os
import re
import sys
import textwrap

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
ROOT = os.environ.get("REL_TREE", "D:/Projects/.worktrees/autoshade/workshop/wire").replace(chr(92), "/").rstrip("/") + "/"
LOCAL = HERE + "/local/"
NL, CRLF = chr(10), chr(13) + chr(10)
a = dict(x.split("=", 1) for x in sys.argv[1:] if "=" in x)
for k in ("run", "sha", "jobs"):
    assert k in a, f"missing {k}="


def text(path):
    return open(path, encoding="utf-8", errors="replace").read()


o = json.load(open(HERE + "/names/online.json", encoding="utf-8"))
lin, mac, dbg = o["linux"], o["macos"], o["debug"]
names = lambda f: set(open(HERE + "/names/" + f, encoding="utf-8").read().split())
lib_old, lib_new, lib_ign = names("lib-names-1185.txt"), names("lib-names-1190.txt"), names("lib-ignored-1190.txt")
gui_old, gui_new, gui_ign = names("gui-names-1185.txt"), names("gui-names-1190.txt"), names("gui-ignored-1190.txt")
cli_old, cli_new = names("cli-names-1185.txt"), names("cli-names-1190.txt")
assert lin["gui"] == mac["gui"] == [len(gui_new) - len(gui_ign), len(gui_ign)], (lin["gui"], mac["gui"])
assert lin["cli"][0] == mac["cli"][0] == len(cli_new), (lin["cli"], len(cli_new))
assert o["by_name"]["lib_added"] == len(lib_new - lib_old) and o["by_name"]["lib_removed"] == len(lib_old - lib_new)


def result(t):
    return [tuple(int(x) for x in m) for m in re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", t)]


# the local run: one summary line per step, the last of each kind is the one that counts
summary = text(LOCAL + "summary.log")
done = re.findall(r"^\S+ ALL_DONE .* head (\w+) red=(\d+)$", summary, re.M)
assert done and all(h == a["sha"] and r == "0" for h, r in done), ("the local run is not this commit's, or not green", done)
step = {}
for m in re.finditer(r"^\S+ (lib|gui|cli|contract|calib): (test result.*)$", summary, re.M):
    step[m.group(1)] = result(m.group(2))
(loc_lib,), (loc_gui,), (loc_cli,), loc_contract = step["lib"], step["gui"], step["cli"], step["contract"]
assert loc_gui == (len(gui_new) - len(gui_ign), 0, len(gui_ign)) and loc_cli[:2] == (len(cli_new), 0), (loc_gui, loc_cli)
# three contract programs now (tests/pair_cli_json.rs beside the two repro ones), each green, as the online run counts them
assert loc_lib[1] == 0 and sorted(c[0] for c in loc_contract) == sorted(lin["contract"]) and all(c[1] == 0 for c in loc_contract), (loc_lib, loc_contract, lin["contract"])
assert re.search(r"clippy warnings/errors: default=0 EXIT=0 gui=0 EXIT=0", summary), "clippy"
docs = re.search(r"(\d+) claims: (\d+) PASS, (\d+) FAIL, (\d+) SKIP", text(LOCAL + "py-check_docs.log"))
assert docs and docs.group(3) == "0", docs
assert "doc_drift rc=0" in text(LOCAL + "docdrift.log") and "i18n rc=0" in text(LOCAL + "i18n.log")
fonts = re.search(r"(\d+)\s*(?:/|of)\s*(\d+)", text(LOCAL + "fonts.log"))
assert fonts and fonts.group(1) == fonts.group(2), fonts
py = text(LOCAL + "py.log")
py_n = re.search(r"Ran (\d+) tests", py)
assert py_n and "OK" in py, py[-200:]
pyside = text(LOCAL + "pyside.log")
pyside_n = re.search(r"Ran (\d+) tests", pyside)
assert pyside_n and "python(python) rc=0" in pyside, pyside[-200:]

# the Windows-only library names (names/windows-only.txt, written by gates_read_1190.py): each `ok` in the local log
win_only = text(HERE + "/names/windows-only.txt").split()
lib_log = text(LOCAL + "lib.log")
assert win_only and all(f"test {n} ... ok" in lib_log for n in win_only), [n for n in win_only if f"test {n} ... ok" not in lib_log]
WORDS = {1: "one", 2: "two", 3: "three", 4: "four", 5: "five", 6: "six"}

# the calibration-photo tests of the touched parts, on the code commit
calib = text(LOCAL + "calib.log")
assert "CALIB_DONE" in calib and "EXIT=0" in calib and f"head {a['sha']}" in calib, "the calibration run is not this commit's, or not green"
(cal,) = result(calib)
assert cal[1] == 0, cal
assert "skipped:" not in calib, [l for l in calib.split(NL) if "skipped:" in l]

# the reference pair: three fits, every file of each the same bytes as v1.18.5's
legs = text(HERE + "/logs/legs-ref.log")
assert "LEGS_DONE" in legs and legs.count("match-exit=0") == 3 and legs.count("apply-exit=0") == 3
# same_leg.py ends 1, not 0, when the only thing that differs is the leg's own folder in the paths one JSON file
# names (this release's legs sit under rel1190, v1.18.5's under rel1185). So: three times exit 1, the word
# `identical`, no DIFFERS / wording / stamp line, and the one `folder` line per leg is out/matched.json.
assert legs.count("same-exit=1") == 3 and "same-exit=0" not in legs and "same-exit=2" not in legs, [l for l in legs.split(NL) if "same-exit" in l]
assert "DIFFERS" not in legs and not re.search(r"^\s+(wording|stamp)\s", legs, re.M), [l for l in legs.split(NL) if "DIFFERS" in l]
assert legs.count("identical: the recipe, the masks and the render byte for byte") == 3
assert re.findall(r"^\s+folder\s+(\S+)", legs, re.M) == ["out/matched.json"] * 3, re.findall(r"^\s+folder\s+(\S+)", legs, re.M)
assert len(re.findall(r"^\s+same\s+render1000\.png", legs, re.M)) == 3
assert len(re.findall(r"^\s+same\s+develop recipe\.json", legs, re.M)) == 3
fit_secs = dict(re.findall(r"^== ref raw (\d+): fit (\d+) s", legs, re.M))
assert set(fit_secs) == {"85", "65", "100"}, fit_secs

paras = [
    f"""This release adds the Workshop (the library's workshop, pair, custom and
formula modules, the `workshop`, `pair` and `module` commands and the
Workshop's window), rebuilds AI Analyze and AI adjust, and changes the
reference search and Settings. No local three-lane battery was run; the whole
suite, long tests included, ran on the project's online runners on
`{a['sha']}`, the commit that carries this release's code (run {a['run']}, {a['jobs']} jobs, each
platform's library tests cut in eight shards). On Linux: library
**{lin['lib'][0]} passed / 0 failed / {lin['lib'][1]} ignored**, CLI **{lin['cli'][0]} / 0**, contract
{' + '.join(str(c) for c in lin['contract'])}, doc-tests {lin['doctests']}, GUI **{lin['gui'][0]} / 0 / {lin['gui'][1]}**. On macOS: library
{mac['lib'][0]} / 0 / {mac['lib'][1]}, CLI {mac['cli'][0]} / 0, GUI {mac['gui'][0]} / 0 / {mac['gui'][1]}. The debug-assertion library
trip: {dbg['lib'][0]} / 0 / {dbg['lib'][1]}. On Windows, on the maintainer's machine, on the same
commit and by name: the library modules this release changed {loc_lib[0]} / 0 /
{loc_lib[2]}, the {WORDS[len(win_only)]} library names that exist on Windows only among them;
the command line {loc_cli[0]} / 0; every test of the desktop window {loc_gui[0]} / 0 /
{loc_gui[2]}; the contract programs {' + '.join(str(c[0]) for c in sorted(loc_contract))}. By name against v1.18.5, the names
as the Windows test programs list them: library {len(lib_old)} → {len(lib_new)} (+{len(lib_new - lib_old)} /
−{len(lib_old - lib_new)}, the removed being nine tests that read a Lightroom export pack and
sidecars Lightroom rewrote, which are no longer on the project's machine, and
the tests of the three-way analysis method this release takes out), CLI
{len(cli_old)} → {len(cli_new)} (+{len(cli_new - cli_old)} / −{len(cli_old - cli_new)}), GUI {len(gui_old)} → {len(gui_new)} (+{len(gui_new - gui_old)} / −{len(gui_old - gui_new)}). `audit_i18n` 0, the
font check ({fonts.group(1)} of {fonts.group(2)} code points embedded) and `check_doc_drift`
(0 findings); clippy 0 warnings on both feature sets, test code included;
the Python suites, all passing: `scripts/` {py_n.group(1)} tests and `python/` (the
sidecars, on the processor, with the real weights from the models folder)
{pyside_n.group(1)}; `check_docs.py`
{docs.group(2)} / {docs.group(3)} / {docs.group(4)} PASS / FAIL / SKIP — the skipped rows are the test-count claims,
which it checks only against a local battery's transcript. No test makes a
paid model call: the Workshop's and the AI edit's tests answer from stubs on
the machine itself.""",
    """待填（新规矩的故意改坏：哪几条、各自守它的测试转红、逐字节还原；没做就删掉这一段并在下面「没跑」里写一句）""",
    f"""The reverse fit, checked on the reference pair. A build of this release's
code from before its last commits — which change the Workshop's wording, one
window panel's checkboxes and tests, and nothing the reverse fit or the
renderer reads — fitted the pair again at 0.65, 0.85 and 1.0. Against the
same three fits kept from v1.18.5, the recipe, every mask and the render are
the same bytes. The tests that
need the calibration photos were run for what this release touches, the
renderer's and the four that read the photos' saved recipe: {cal[0]} / 0 /
{cal[2]}.""",
    """待填（工坊真照片试用：用了什么、看到什么、结论；只写看到的）""",
    f"""The commits after `{a['sha']}` (the documents and the version number) change
nothing a long test can read, so the online runs on them set the long tests
aside; the run above is where the long tests ran for this release.""",
    """Not run, and why: the other tests gated on the calibration photos (the
reverse fit's and the denoiser's modules are v1.18.5's). The real window was
not opened by the tests; their pictures come from the offline camera. No
Workshop step was run against a paid model in the tests; the stubs stand in
for the planner and the analysis model.""",
]
out = (NL + NL).join(textwrap.dedent(p).strip() for p in paras) + NL
print(out)
print(f"fit seconds, this build: 0.65 {fit_secs['65']}, 0.85 {fit_secs['85']}, 1.0 {fit_secs['100']}")

rel = "docs/RELEASE_NOTES_v1.19.0.md"
raw = open(ROOT + rel, "rb").read()
crlf = CRLF.encode() in raw
t = raw.decode("utf-8").replace(CRLF, NL)
old = "## Gates" + NL + NL + "待填"
assert t.count(old) == 1 and t.split(old, 1)[1].strip() == "", "the notes must end with an empty Gates section: ## Gates / 待填"
t = t.split(old, 1)[0] + "## Gates" + NL + NL + out
if "--write" in sys.argv:
    open(ROOT + rel, "wb").write((t.replace(NL, CRLF) if crlf else t).encode("utf-8"))
    print("written:", rel, "(CRLF)" if crlf else "(LF)", "- two 待填 paragraphs remain for the maintainer's own words")
else:
    print("ok (dry run)")
