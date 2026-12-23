# -*- coding: utf-8 -*-
"""docs/ROADMAP.md: the v1.19.4 banner and ledger entry (from ledger_1193.py: its structure, none of its sentences).
The words are written at release time by hand, from this release's own logs, into two UTF-8 text files, and this script
only puts them in place: CRLF kept, every anchor asserted once.
  banner=<file>  one paragraph; it must start `**v1.19.4 已发布**` (the script adds the `> ` and the `>` line after it)
  entry=<file>   the ledger entry; its first line must start `### v1.19.4 — ` and it must be the only such heading
  date=<YYYY-MM-DD>  the maintainer's local date of the publish; it must stand in both texts, and it replaces the
                 page's `更新于` date
It refuses while a 待填 is left, when a text does not name tag v1.19.4, or when the entry is already in the page.
usage: ledger_1194.py banner=<file> entry=<file> date=<YYYY-MM-DD> [--write]"""
import re
import sys

sys.stdout.reconfigure(encoding="utf-8")
P = "D:/Projects/autoshade/docs/ROADMAP.md"
a = dict(x.split("=", 1) for x in sys.argv[1:] if "=" in x)
for k in ("banner", "entry", "date"):
    assert a.get(k), f"{k}= is not given"
assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", a["date"]), a["date"]


def words(path):
    return open(path, encoding="utf-8").read().replace("\r\n", "\n").strip("\n")


banner, entry = words(a["banner"]), words(a["entry"])
assert banner.startswith("**v1.19.4 已发布**") and "\n" not in banner, "the banner is one paragraph starting **v1.19.4 已发布**"
assert entry.startswith("### v1.19.4 — ") and len(re.findall(r"^### ", entry, re.M)) == 1, "the entry starts with its one heading, ### v1.19.4 — ..."
for name, text in (("banner", banner), ("entry", entry)):
    assert "待填" not in text, f"a 待填 is left in the {name}"
    assert "`v1.19.4`" in text, f"the {name} does not name tag `v1.19.4`"
    assert a["date"] in text, f"the {name} does not carry the date {a['date']}"

raw = open(P, "rb").read()
crlf = b"\r\n" in raw
t = raw.decode("utf-8").replace("\r\n", "\n")
assert "### v1.19.4 — " not in t and "**v1.19.4 已发布**" not in t, "the page already carries v1.19.4"


def once(old, new):
    global t
    assert t.count(old) == 1, (t.count(old), old[:80])
    t = t.replace(old, new)


OLD_BANNER = "> **v1.19.3 已发布**（2026-12-20，"
OLD_ENTRY = "### v1.19.3 — 反推可以拿任意一张卡当目标（2026-12-20）"
once(OLD_BANNER, f"> {banner}\n>\n{OLD_BANNER}")
once(OLD_ENTRY, f"{entry}\n\n{OLD_ENTRY}")
dates = re.findall(r"更新于 \*\*\d{4}-\d{2}-\d{2}\*\*", t)
assert len(dates) == 1, dates
t = t.replace(dates[0], f"更新于 **{a['date']}**")
print(banner, entry, dates[0] + " -> " + a["date"], sep="\n\n")
if "--write" in sys.argv:
    open(P, "wb").write((t.replace("\n", "\r\n") if crlf else t).encode("utf-8"))
    print("written")
else:
    print("ok (dry run)")
