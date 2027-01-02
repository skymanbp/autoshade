# -*- coding: utf-8 -*-
"""The v1.19.10 bump, by hand-listed anchors (the v1.19.9 commit f4950147 is the pattern): every literal that names
the shipped version, the battery counts the documents quote, and the release notes. Asset sizes and hashes stay
v1.19.9's until the release bytes exist (backfill after the run). Every anchor must hit exactly the stated number of
times; line endings kept per file. Dry run prints what would change; --write writes.
usage: bump_hand_11910.py <tree root> notes=<file> [--write]"""
import sys

ROOT = [a for a in sys.argv[1:] if not a.startswith(("--", "notes="))][0].replace(chr(92), "/").rstrip("/") + "/"
NOTES = next(a.split("=", 1)[1] for a in sys.argv[1:] if a.startswith("notes="))
WRITE = "--write" in sys.argv
OLD, NEW = "1.19.9", "1.19.10"
NL, CRLF = chr(10), chr(13) + chr(10)
CLAUSE = ("v1.19.10 — the reverse fit can pick plug-ins by itself (a checkbox, off by default: one is switched on\n"
          "> when the target is the photo with that light on it), and the layer switch is one slim control;\n"
          "> ")


def edit(rel, pairs):
    raw = open(ROOT + rel, "rb").read()
    crlf = CRLF.encode() in raw
    text = raw.decode("utf-8").replace(CRLF, NL)
    for old, new, want in pairs:
        got = text.count(old)
        assert got == want, f"{rel}: {old!r} found {got} times, wanted {want}"
        text = text.replace(old, new)
    print(f"{rel}: {sum(p[2] for p in pairs)} replacements{' (CRLF)' if crlf else ''}")
    if WRITE:
        open(ROOT + rel, "wb").write((text.replace(NL, CRLF) if crlf else text).encode("utf-8"))


edit("Cargo.toml", [(f'version = "{OLD}"', f'version = "{NEW}"', 1)])
edit("Cargo.lock", [(f'name = "autoshade"\nversion = "{OLD}"', f'name = "autoshade"\nversion = "{NEW}"', 1)])
edit(".github/ISSUE_TEMPLATE/bug_report.yml",
     [(f"        - v{OLD} (latest release)\n", f"        - v{NEW} (latest release)\n        - v{OLD}\n", 1)])
edit("README.md", [(OLD, NEW, 16)])
edit("docs/DEEP_DIVE.md", [(OLD, NEW, 2)])
edit("docs/TECH_STACK.md", [
    ("2434 library (2410 pass", "2437 library (2413 pass", 1),
    ("36 CLI / 536 GUI", "37 CLI / 538 GUI", 1),
    (f"the v{OLD} battery", f"the v{NEW} battery", 1),
])
edit("docs/ARCHITECTURE.md", [
    (f"(v{OLD} — ", "(" + CLAUSE + f"v{OLD} — ", 1),
    ("2434 library + 36 CLI + 536 GUI", "2437 library + 37 CLI + 538 GUI", 1),
    ("2410 pass + 24", "2413 pass + 24", 1),
    ("519 pass + seventeen ignored", "521 pass + seventeen ignored", 1),
])
edit("site/index.html", [
    (f"The v{OLD} battery: 2434 library, 36 CLI, 536 GUI", f"The v{NEW} battery: 2437 library, 37 CLI, 538 GUI", 1),
    (OLD, NEW, 23),
])
edit("site/404.html", [(OLD, NEW, 1)])
edit("site/architecture.html", [(OLD, NEW, 2)])
edit("site/README.md", [(OLD, NEW, 2)])
notes = open(NOTES, encoding="utf-8").read()
assert "GATES" not in notes and "v1.19.10" in notes, "the notes still hold the GATES placeholder"
print(f"docs/RELEASE_NOTES_v{NEW}.md: {len(notes.splitlines())} lines")
if WRITE:
    open(ROOT + f"docs/RELEASE_NOTES_v{NEW}.md", "w", encoding="utf-8", newline="\n").write(notes)
