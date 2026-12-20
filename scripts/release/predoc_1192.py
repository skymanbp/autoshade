# -*- coding: utf-8 -*-
"""Before the v1.19.2 bump: the test counts the documents quote, moved by what the lists say.
The lists are the Windows test programs' own (`--list`, `--list --ignored`): names/{lib,cli,gui}-{names,ignored}-1192.txt
made on b3c6b67 by local_1192.sh (the window's list again on fc66048, which adds one window test), and names/*-1190.txt made again from the tag v1.19.1 by names_1190.sh (the lists
kept from that release were deleted with its scratch folder). Nothing is typed: every old count is asserted
against v1.19.1's list before it is replaced, and every new one is read off this release's.
Runs BEFORE bump_1192.py, so the anchors carry the old version word ("the v1.19.1 battery").
Line endings kept per file; every anchor hits exactly once.
usage: predoc_1192.py <tree root> [--write]"""
import collections
import os
import sys

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
ROOT = [a for a in sys.argv[1:] if not a.startswith("--")][0].replace(chr(92), "/").rstrip("/") + "/"
WRITE = "--write" in sys.argv
NL = chr(10)
CRLF = chr(13) + chr(10)
OLD_V = "1.19.1"


def names(kind, which, ver):
    return set(open(f"{HERE}/names/{kind}-{which}-{ver}.txt", encoding="utf-8").read().split())


def load(rel):
    raw = open(ROOT + rel, "rb").read()
    return raw.decode("utf-8").replace(CRLF, NL), CRLF.encode() in raw


def save(rel, text, crlf):
    open(ROOT + rel, "wb").write((text.replace(NL, CRLF) if crlf else text).encode("utf-8"))


def once(s, old, new):
    n = s.count(old)
    assert n == 1, (n, old[:100])
    return s.replace(old, new)


old = {k: names(k, "names", "1191") for k in ("lib", "cli", "gui")}
new = {k: names(k, "names", "1192") for k in ("lib", "cli", "gui")}
old_ign = {k: names(k, "ignored", "1191") for k in ("lib", "cli", "gui")}
new_ign = {k: names(k, "ignored", "1192") for k in ("lib", "cli", "gui")}
add = {k: new[k] - old[k] for k in new}
rem = {k: old[k] - new[k] for k in new}
OLD_LIB, OLD_CLI, OLD_GUI = len(old["lib"]), len(old["cli"]), len(old["gui"])
LIB, CLI, GUI = len(new["lib"]), len(new["cli"]), len(new["gui"])
OLD_LIB_IGN, LIB_IGN = len(old_ign["lib"]), len(new_ign["lib"])
OLD_GUI_IGN, GUI_IGN = len(old_ign["gui"]), len(new_ign["gui"])
OLD_LIB_PASS, LIB_PASS = OLD_LIB - OLD_LIB_IGN, LIB - LIB_IGN
OLD_GUI_PASS, GUI_PASS = OLD_GUI - OLD_GUI_IGN, GUI - GUI_IGN
by_mod = collections.Counter(n.split("::")[0] + "::" for n in add["lib"])
print(f"library {OLD_LIB} -> {LIB} ({LIB_PASS} + {LIB_IGN} ignored), +{len(add['lib'])} / -{len(rem['lib'])}; "
      f"CLI {OLD_CLI} -> {CLI} (+{len(add['cli'])} / -{len(rem['cli'])}); "
      f"GUI {OLD_GUI} -> {GUI} ({GUI_PASS} + {GUI_IGN} ignored), +{len(add['gui'])} / -{len(rem['gui'])}")
# What this script's sentences say, asserted so that a list that says otherwise stops it.
assert not rem["lib"] and not rem["cli"] and not rem["gui"], rem
assert not add["cli"] and CLI == OLD_CLI, add["cli"]
assert new_ign["lib"] - old_ign["lib"] == {"render::tests::real_store_radials_convert_to_the_same_coverage"} and not old_ign["lib"] - new_ign["lib"], "lib ignored"
assert new_ign["gui"] - old_ign["gui"] == {"tests::mask_parts_screenshot"} and not old_ign["gui"] - new_ign["gui"], "gui ignored"
assert GUI_IGN == 16, GUI_IGN
assert len(add["gui"]) == 8 and len(add["lib"]) == 9, (sorted(add["gui"]), sorted(add["lib"]))
print("library added, by module:", ", ".join(f"{m} +{n}" for m, n in by_mod.most_common()))
print("GUI added:", sorted(add["gui"]))
phrase = ", ".join(f"{m} +{n}" for m, n in sorted(by_mod.items(), key=lambda kv: (-kv[1], kv[0])))
BYNAME = (
    "> screenshots). For v1.19.2, by name against the v1.19.1 battery: library" + NL +
    f"> +{len(add['lib'])} / −0 — added by module: {phrase}; the CLI list is v1.19.1's; GUI +{len(add['gui'])} / −0 (a second export, the" + NL +
    "> side panel's drag, the mask overlay, a mask's parts and the turned radial on the canvas). For v1.19.1, by name against the v1.19.0 battery: library" + NL
)
print(BYNAME)

out = {}
t, c = load("docs/ARCHITECTURE.md")
t = once(t,
         f"> {OLD_LIB} library + {OLD_CLI} CLI + {OLD_GUI} GUI + 2+2+1 contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {OLD_GUI_PASS} pass + fifteen ignored (an explicit scratch-recipe export" + NL,
         f"> {LIB} library + {CLI} CLI + {GUI} GUI + 2+2+1 contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {GUI_PASS} pass + fifteen ignored (an explicit scratch-recipe export" + NL)
t = once(t, "> screenshots). For v1.19.1, by name against the v1.19.0 battery: library" + NL, BYNAME)
t = once(t, "> the GUI result is " + str(GUI_PASS) + " pass + fifteen ignored", "> the GUI result is " + str(GUI_PASS) + " pass + sixteen ignored")
t = once(t, "Workshop, two-photo and modules-fold screenshots)", "Workshop, two-photo, modules-fold and mask-parts screenshots)")
out["docs/ARCHITECTURE.md"] = (t, c)

t, c = load("docs/TECH_STACK.md")
t = once(t,
         f"- The current battery is **{OLD_LIB} library ({OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic" + NL +
         f"  probes) / {OLD_CLI} CLI / {OLD_GUI} GUI / 2+2+1 contract** tests — the v{OLD_V} battery; v1.6.0",
         f"- The current battery is **{LIB} library ({LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic" + NL +
         f"  probes) / {CLI} CLI / {GUI} GUI / 2+2+1 contract** tests — the v{OLD_V} battery; v1.6.0")
out["docs/TECH_STACK.md"] = (t, c)

t, c = load("site/index.html")
t = once(t, f"The v{OLD_V} battery: {OLD_LIB} library, {OLD_CLI} CLI, {OLD_GUI} GUI and 2+2+1 contract tests.",
         f"The v{OLD_V} battery: {LIB} library, {CLI} CLI, {GUI} GUI and 2+2+1 contract tests.")
out["site/index.html"] = (t, c)

if WRITE:
    for rel, (t, c) in out.items():
        save(rel, t, c)
    print("written:", ", ".join(out))
else:
    print("ok (dry run):", ", ".join(out))
