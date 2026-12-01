# -*- coding: utf-8 -*-
"""v1.19.0 (from reflow_gates_1185.py): the release notes' Gates section, each paragraph filled to the width of the rest of the notes.
Only the line breaks inside the section's paragraphs move: the words, in order, are asserted unchanged.
usage: reflow_gates_1190.py [--write]      tree: $REL_TREE (default the Workshop lane's tree)
Refuses while a `待填` paragraph is left (fill_gates_1190.py leaves two for the maintainer's own words)."""
import os
import sys
import textwrap

ROOT = os.environ.get("REL_TREE", "D:/Projects/.worktrees/autoshade/workshop/wire").replace(chr(92), "/").rstrip("/") + "/"
NL, CRLF = chr(10), chr(13) + chr(10)
rel = "docs/RELEASE_NOTES_v1.19.0.md"
raw = open(ROOT + rel, "rb").read()
crlf = CRLF.encode() in raw
t = raw.decode("utf-8").replace(CRLF, NL)
head, mark, gates = t.partition("## Gates" + NL + NL)
assert mark and "## " not in gates, "the Gates section is the last one"
assert "待填" not in gates, "a 待填 paragraph is left in the Gates section"
paras = [p for p in gates.strip(NL).split(NL + NL)]
filled = [textwrap.fill(" ".join(p.split()), width=76, break_long_words=False, break_on_hyphens=False) for p in paras]
out = head + mark + (NL + NL).join(filled) + NL
assert out.split() == t.split(), "only line breaks may move"
print(max(len(line) for line in out.split(NL)), "columns at most;", len(filled), "paragraphs")
if "--write" in sys.argv:
    open(ROOT + rel, "wb").write((out.replace(NL, CRLF) if crlf else out).encode("utf-8"))
    print("written:", rel)
else:
    print("ok (dry run)")
