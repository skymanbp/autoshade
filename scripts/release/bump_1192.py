# -*- coding: utf-8 -*-
"""The v1.19.2 bump (from bump_1190.py): every literal that names the shipped version, and nothing that
names history (ARCHITECTURE's v1.19.1 status clause, earlier release notes). Asset sizes and hashes stay
v1.19.1's until the release bytes exist (back-filled after the run by backfill_1180.py with BACKFILL_V=1.19.2).
The test counts are not moved here: predoc_1192.py moves them BEFORE this script runs, so the anchors below
read TECH_STACK's battery sentence as predoc left it and move only the version word beside the counts.
The site's `?v=` keys, counted on main at b3c6b67 (2026-12-06): index.html 15, 404.html 1,
architecture.html 2, site/README.md 2 (asserted below; the Workshop changed site text, not its keys).
Line endings kept per file; every anchor hits exactly once. Commit by name (never `git add -A`).
usage: bump_1185.py <tree root> [--write]"""
import difflib
import re
import sys

ROOT = [a for a in sys.argv[1:] if not a.startswith("--")][0].replace(chr(92), "/").rstrip("/") + "/"
OLD, NEW = "1.19.1", "1.19.2"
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

# the counts predoc_1192.py pinned (TECH_STACK's battery sentence; README carried a copy until 2026-12-01, when the
# test counts left the README), so the anchors below follow them (the contract word too: v1.18.5 said 2+2; this
# release's third contract program, tests/pair_cli_json.rs, is counted as predoc_1192.py's CONTRACT_WORD says)
_row = re.search(r"current battery is \*\*(\d+) library \(\d+ pass \+ \d+ `#\[ignore\]`d forensic\s+probes\) / (\d+) CLI / (\d+) GUI / ([0-9+]+) contract\*\*", load("docs/TECH_STACK.md")[0])
assert _row, "TECH_STACK battery sentence"
LIBN, CLIN, GUIN, CONTRACT = _row.groups()
print(f"TECH_STACK battery sentence: {LIBN} library / {CLIN} CLI / {GUIN} GUI (predoc_1192.py must have run first)")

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

# -- ARCHITECTURE: the status line (v1.18.5's clause stays as history) -------------
CLAUSE_1192 = (
    f"> Status: **implemented** (v{NEW} — a second export to the destination folder takes the next free{NL}"
    f"> -2, -3 instead of replacing the first, a mask's shapes are one list of editable parts, and a{NL}"
    f"> radial's angle turns it rigidly in pixels, older turned radials restated once on their photo's frame;{NL}"
)
t, c = load("docs/ARCHITECTURE.md")
t = once(t, f"> Status: **implemented** (v{OLD} — a Workshop adjust, fill or reimagine takes bench photos the{NL}",
         CLAUSE_1192 +
         f"> v{OLD} — a Workshop adjust, fill or reimagine takes bench photos the{NL}")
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
