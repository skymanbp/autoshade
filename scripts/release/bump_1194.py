# -*- coding: utf-8 -*-
"""The v1.19.4 bump (from bump_1193.py): every literal that names the shipped version, and nothing that
names history (ARCHITECTURE's v1.19.3 status clause, earlier release notes). Asset sizes and hashes stay
v1.19.3's until the release bytes exist (back-filled after the run by backfill_1180.py with BACKFILL_V=1.19.4).
The test counts are not moved here: predoc_1194.py moves them BEFORE this script runs, so the anchors below
read TECH_STACK's battery sentence as predoc left it and move only the version word beside the counts.
The site's `?v=` keys, counted on branch layers at dd1746f (2026-12-22): index.html 15, 404.html 1,
architecture.html 2, site/README.md 2 (asserted below).
ARCHITECTURE's status line opens with one clause saying what the release is; that sentence is written at release
time and passed in as a file, never kept from the last release.
Line endings kept per file; every anchor hits exactly once. Commit by name (never `git add -A`).
usage: bump_1194.py <tree root> clause=<file: the status clause, plain text, no leading "v1.19.4", no closing ";"> [--write]"""
import difflib
import os
import re
import sys
import textwrap

ROOT = [a for a in sys.argv[1:] if not a.startswith(("--", "clause="))][0].replace(chr(92), "/").rstrip("/") + "/"
CLAUSE_FILE = next((a.split("=", 1)[1] for a in sys.argv[1:] if a.startswith("clause=")), None)
assert CLAUSE_FILE, "clause=<file with ARCHITECTURE's status clause for this release> is not given"
CLAUSE = " ".join(open(CLAUSE_FILE, encoding="utf-8").read().split()).rstrip(";.")
assert CLAUSE and "待填" not in CLAUSE and not CLAUSE.startswith(("v1.", ">")), "the clause file is empty or not a plain clause"
OLD, NEW = "1.19.3", "1.19.4"
NL = chr(10)
CRLF = chr(13) + chr(10)
ASSETS = (f"AutoShade-Setup-{OLD}.exe", f"autoshade-{OLD}-windows-x64.zip", f"AutoShade-{OLD}-macos-universal.zip",
          f"AutoShade-{OLD}-linux-x64.zip", f"AutoShade-{OLD}-macos-cli.zip")
SITE_KEYS = 15
WRITE = "--write" in sys.argv


def load(rel):
    raw = open(ROOT + rel, "rb").read()
    return raw.decode("utf-8").replace(CRLF, NL), CRLF.encode() in raw


def save(rel, text, crlf):
    open(ROOT + rel, "wb").write((text.replace(NL, CRLF) if crlf else text).encode("utf-8"))


def once(s, old, new):
    n = s.count(old)
    assert n == 1, (n, old[:100])
    return s.replace(old, new)


out = {}
assert os.path.exists(ROOT + f"docs/RELEASE_NOTES_v{NEW}.md"), f"docs/RELEASE_NOTES_v{NEW}.md does not exist; DEEP_DIVE is about to link it"

# the counts predoc_1194.py pinned (TECH_STACK's battery sentence; the README carries no test counts), so the
# anchors below follow them, the contract word too
_row = re.search(r"current battery is \*\*(\d+) library \(\d+ pass \+ \d+ `#\[ignore\]`d forensic\s+probes\) / (\d+) CLI / (\d+) GUI / ([0-9+]+) contract\*\*", load("docs/TECH_STACK.md")[0])
assert _row, "TECH_STACK battery sentence"
LIBN, CLIN, GUIN, CONTRACT = _row.groups()
print(f"TECH_STACK battery sentence: {LIBN} library / {CLIN} CLI / {GUIN} GUI (predoc_1194.py must have run first)")

# -- Cargo -------------------------------------------------------------------
t, c = load("Cargo.toml")
t = once(t, f'version = "{OLD}"', f'version = "{NEW}"')
out["Cargo.toml"] = (t, c)
t, c = load("Cargo.lock")
t = once(t, f'name = "autoshade"{NL}version = "{OLD}"', f'name = "autoshade"{NL}version = "{NEW}"')
out["Cargo.lock"] = (t, c)

# -- the bug template's dropdown: the new version first, the old one kept --------
t, c = load(".github/ISSUE_TEMPLATE/bug_report.yml")
t = once(t, f"        - v{OLD} (latest release){NL}", f"        - v{NEW} (latest release){NL}        - v{OLD}{NL}")
out[".github/ISSUE_TEMPLATE/bug_report.yml"] = (t, c)

# -- README ---------------------------------------------------------------------
t, c = load("README.md")
t = once(t, f"[![Release](https://img.shields.io/badge/release-v{OLD}-146b5a?style=flat-square)](https://github.com/skymanbp/autoshade/releases/tag/v{OLD})",
         f"[![Release](https://img.shields.io/badge/release-v{NEW}-146b5a?style=flat-square)](https://github.com/skymanbp/autoshade/releases/tag/v{NEW})")
t = once(t, f"**[Download v{OLD}](https://github.com/skymanbp/autoshade/releases/tag/v{OLD})**",
         f"**[Download v{NEW}](https://github.com/skymanbp/autoshade/releases/tag/v{NEW})**")
t = once(t, f"All on the **[v{OLD} release page](https://github.com/skymanbp/autoshade/releases/tag/v{OLD})**.",
         f"All on the **[v{NEW} release page](https://github.com/skymanbp/autoshade/releases/tag/v{NEW})**.")
t = once(t, f"- **Release gates at v{OLD}** cover", f"- **Release gates at v{NEW}** cover")
for name in ASSETS:
    # the platform table and the asset table; the macOS CLI zip is named once
    assert t.count(name) == (1 if name.endswith("-macos-cli.zip") else 2), (name, t.count(name))
    t = t.replace(name, name.replace(OLD, NEW))
left = [l for l in t.split(NL) if OLD in l]
assert not left, left
out["README.md"] = (t, c)

# -- DEEP_DIVE: the release notes link --------------------------------------------
t, c = load("docs/DEEP_DIVE.md")
t = once(t, f"the release notes, [docs/RELEASE_NOTES_v{OLD}.md](RELEASE_NOTES_v{OLD}.md).",
         f"the release notes, [docs/RELEASE_NOTES_v{NEW}.md](RELEASE_NOTES_v{NEW}.md).")
out["docs/DEEP_DIVE.md"] = (t, c)

# -- ARCHITECTURE: the status line (v1.19.3's clause stays as history) -------------
CLAUSE_LINES = NL.join(textwrap.wrap(f"> Status: **implemented** (v{NEW} — {CLAUSE};", width=96, subsequent_indent="> ",
                                     break_long_words=False, break_on_hyphens=False)) + NL
t, c = load("docs/ARCHITECTURE.md")
t = once(t, f"> Status: **implemented** (v{OLD} — the desktop reverse fit solves toward any card of the strip,{NL}",
         CLAUSE_LINES +
         f"> v{OLD} — the desktop reverse fit solves toward any card of the strip,{NL}")
out["docs/ARCHITECTURE.md"] = (t, c)

# -- TECH_STACK: the battery sentence's version word (counts as predoc left them) ---
t, c = load("docs/TECH_STACK.md")
t = once(t, f"  probes) / {CLIN} CLI / {GUIN} GUI / {CONTRACT} contract** tests — the v{OLD} battery; v1.6.0{NL}",
         f"  probes) / {CLIN} CLI / {GUIN} GUI / {CONTRACT} contract** tests — the v{NEW} battery; v1.6.0{NL}")
out["docs/TECH_STACK.md"] = (t, c)

# -- the site ---------------------------------------------------------------------
t, c = load("site/index.html")
n_keys = t.count(f"?v={OLD}")
assert n_keys == SITE_KEYS, n_keys
t = t.replace(f"?v={OLD}", f"?v={NEW}")
t = once(t, f'<h2 id="download-title">Download v{OLD}.</h2>', f'<h2 id="download-title">Download v{NEW}.</h2>')
for name in ASSETS:
    t = once(t, f"<code>{name}</code>", f"<code>{name.replace(OLD, NEW)}</code>")
t = once(t, f'href="https://github.com/skymanbp/autoshade/releases/tag/v{OLD}">Open the v{OLD} release</a>',
         f'href="https://github.com/skymanbp/autoshade/releases/tag/v{NEW}">Open the v{NEW} release</a>')
t = once(t, f"The v{OLD} battery: {LIBN} library, {CLIN} CLI, {GUIN} GUI a", f"The v{NEW} battery: {LIBN} library, {CLIN} CLI, {GUIN} GUI a")
assert OLD not in t, [l for l in t.split(NL) if OLD in l]
out["site/index.html"] = (t, c)
print(f"site/index.html cache keys bumped: {n_keys}")
for rel, want in (("site/404.html", 1), ("site/architecture.html", 2), ("site/README.md", 2)):
    t, c = load(rel)
    n = t.count(f"?v={OLD}")
    assert n == want, (rel, n)
    t = t.replace(f"?v={OLD}", f"?v={NEW}")
    assert OLD not in t, rel
    out[rel] = (t, c)
    print(f"{rel} cache keys bumped: {n}")

# every location, line by line, against the tree as it is
for rel, (t_new, _c) in out.items():
    old_lines, new_lines = load(rel)[0].split(NL), t_new.split(NL)
    sm = difflib.SequenceMatcher(None, old_lines, new_lines, autojunk=False)
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag != "equal":
            for j in range(j1, j2):
                print(f"  {rel}:{j + 1}: {new_lines[j].strip()[:150]}")

files = list(out)
if WRITE:
    for rel, (t, c) in out.items():
        save(rel, t, c)
    print("written:", ", ".join(out))
else:
    print("ok (dry run):", ", ".join(out))
print("commit by name (never `git add -A`): git add -- " + " ".join(files))
