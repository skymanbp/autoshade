# -*- coding: utf-8 -*-
"""Before the v1.19.4 bump: the test counts the documents quote, moved by what the lists say.
The lists are the Windows test programs' own (`--list`, `--list --ignored`): names/{lib,cli,gui}-{names,ignored}-1194.txt
made on the code commit by local_1194.sh, and names/*-1193.txt made again from tag v1.19.3 by names_1193.sh. No count
is typed: every old one is asserted against v1.19.3's list before it is replaced, and every new one is read off this
release's. (v1.19.3 changed the window only and its one moved count was changed by hand; this release moved the
library's list too, so the script is run.)
What a list cannot say is passed in, never kept from the last release, and the script refuses while it is unset:
  gui=<text>      what the added window tests are about, for the brackets after "GUI +N / -M"
  removed=<text>  which names are gone and why - only needed, and only accepted, when a list lost a name
A renamed test counts as one added and one removed.
The contract programs' counts are read from local/contract.log, or from local-rerun/contract.log when the first is
missing or red (rerun_lane_1194.sh writes it); the script says which one it read.
It stops, for a hand edit of the ARCHITECTURE sentence, if a window test was added to or taken from the ignored ones
(that sentence names each of them).
Runs BEFORE bump_1194.py, so the anchors carry the old version word ("the v1.19.3 battery").
Line endings kept per file; every anchor hits exactly once.
usage: predoc_1194.py <tree root> gui=<text> [removed=<text>] [--write]"""
import collections
import os
import re
import sys
import textwrap

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
OWN = dict(a.split("=", 1) for a in sys.argv[1:] if a.startswith(("gui=", "removed=")))
ROOT = [a for a in sys.argv[1:] if not a.startswith(("--", "gui=", "removed="))][0].replace(chr(92), "/").rstrip("/") + "/"
WRITE = "--write" in sys.argv
NL = chr(10)
CRLF = chr(13) + chr(10)
OLD_V = "1.19.3"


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


old = {k: names(k, "names", "1193") for k in ("lib", "cli", "gui")}
new = {k: names(k, "names", "1194") for k in ("lib", "cli", "gui")}
old_ign = {k: names(k, "ignored", "1193") for k in ("lib", "cli", "gui")}
new_ign = {k: names(k, "ignored", "1194") for k in ("lib", "cli", "gui")}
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
print("library added, by module:", ", ".join(f"{m} +{n}" for m, n in by_mod.most_common()))
for k in ("lib", "cli", "gui"):
    print(f"{k} added:", *sorted(add[k]), sep=NL + "  ")
    print(f"{k} removed:", *sorted(rem[k]), sep=NL + "  ")
    print(f"{k} newly ignored:", sorted(new_ign[k] - old_ign[k]), "no longer ignored:", sorted(old_ign[k] - new_ign[k]))
assert new_ign["gui"] == old_ign["gui"] and GUI_IGN == 16, "the window's ignored tests changed: edit ARCHITECTURE's sentence that names them by hand, then this check"
# the documents' "2+2+1": the three contract programs, as local_1194.sh ran them
text = None
for rel in ("local/contract.log", "local-rerun/contract.log"):
    if not os.path.exists(f"{HERE}/{rel}"):
        print(f"contract counts: {rel} is missing")
        continue
    text = open(f"{HERE}/{rel}", encoding="utf-8", errors="replace").read()
    if text.split()[-1:] == ["EXIT=0"]:
        print(f"contract counts: read from {rel}")
        break
    print(f"contract counts: {rel} is red (it does not end EXIT=0)")
    text = None
assert text is not None, "no green contract log (local_1194.sh contract, or rerun_lane_1194.sh contract)"
contract = sorted(int(n) for n in re.findall(r"test result: ok\. (\d+) passed", text))
assert contract == [1, 2, 2], ("the contract programs ran", contract)
gone = {k: len(rem[k]) for k in rem if rem[k]}
assert OWN.get("gui", "").strip() or not add["gui"], "gui=<what the added window tests are about> is not given"
assert bool(gone) == bool(OWN.get("removed", "").strip()), ("removed=<which names are gone and why> must be given exactly when a list lost a name", gone)
phrase = ", ".join(f"{m} +{n}" for m, n in sorted(by_mod.items(), key=lambda kv: (-kv[1], kv[0])))
cli_words = f"the CLI list is v{OLD_V}'s" if not add["cli"] and not rem["cli"] else f"CLI +{len(add['cli'])} / −{len(rem['cli'])}"
words = (f"> screenshots). For v1.19.4, by name against the v{OLD_V} battery: library "
         f"+{len(add['lib'])} / −{len(rem['lib'])}" + (f" — added by module: {phrase}" if phrase else "") + f"; {cli_words}; "
         f"GUI +{len(add['gui'])} / −{len(rem['gui'])}" + (f" ({OWN['gui'].strip()})" if add["gui"] else "")
         + (f"; {OWN['removed'].strip()}" if gone else "") + ".")
OLD_NEXT = "> screenshots). For v1.19.2, by name against the v1.19.1 battery: library" + NL
BYNAME = (NL.join(textwrap.wrap(words, width=96, subsequent_indent="> ", break_long_words=False, break_on_hyphens=False)) + NL
          + OLD_NEXT.replace("> screenshots). ", "> "))
print(BYNAME)

out = {}
t, c = load("docs/ARCHITECTURE.md")
t = once(t,
         f"> {OLD_LIB} library + {OLD_CLI} CLI + {OLD_GUI} GUI + 2+2+1 contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {OLD_LIB_PASS} pass + {OLD_LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {OLD_GUI_PASS} pass + sixteen ignored (an explicit scratch-recipe export" + NL,
         f"> {LIB} library + {CLI} CLI + {GUI} GUI + 2+2+1 contract tests are enumerated in the GUI" + NL +
         f"> build; the library result is {LIB_PASS} pass + {LIB_IGN} `#[ignore]`d forensic probes and" + NL +
         f"> the GUI result is {GUI_PASS} pass + sixteen ignored (an explicit scratch-recipe export" + NL)
t = once(t, OLD_NEXT, BYNAME)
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
