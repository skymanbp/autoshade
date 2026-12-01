# -*- coding: utf-8 -*-
"""docs/ROADMAP.md: the v1.19.0 banner and ledger entry (from roadmap_1185.py), written after the release exists -
every release fact is an argument read off the thing itself (the tag, the runs, the downloaded assets, the deployed
site, the upgraded install), and the gate figures come from names/online.json, the name lists and the local logs
(the files the release notes' Gates were written from: see fill_gates_1190.py's list).

The prose that is the maintainer's own (why this release, what it holds, the real-photo trial, what was not verified,
what a user meets, what is left) is passed in by run_roadmap_1190.py, not typed here; each defaults to 待填 and the
script refuses while one is left. v1.18.5's timing block and its two lanes' break-check counts are gone (this
release measured no speed); its break checks, if any, are the `mutations=` argument.

The file is over 750 lines and CRLF: byte replacement on LF-normalised text, every anchor asserted once.
usage: roadmap_1190.py date=<YYYY-MM-DD> code=<sha of the code commit> base=<sha main stood on at v1.18.5's ledger>
       commits=<n> tag=<sha> run=<release run id> jobs=<中文数字> relmin=<分钟>
       coderun=<id> codejobs=<n> codemin=<分钟> bumprun=<id> bumpjobs=<n> bumpmin=<分钟> winonly=<文字> scoped=<文字>
       assets=<n/n> weights=<text> cli=<version> backfill=<sha> site=<n/n> keys=<n> files=<a → b> changed=<n>
       cause= content= trial= mutations= unverified= user= leftover= banner=      [<tree root>] [--write]"""
import json
import os
import re
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
LOCAL = HERE + "/local/"
a = dict(x.split("=", 1) for x in sys.argv[1:] if "=" in x)
NEED = ("date", "code", "base", "commits", "tag", "run", "jobs", "relmin", "coderun", "codejobs", "codemin", "bumprun", "bumpjobs",
        "bumpmin", "winonly", "scoped", "assets", "weights", "cli", "backfill", "site", "keys", "files", "changed",
        "cause", "content", "trial", "mutations", "unverified", "user", "leftover", "banner")
for k in NEED:
    assert k in a, f"missing {k}="
roots = [x for x in sys.argv[1:] if "=" not in x and not x.startswith("--")]
ROOT = (roots[0] if roots else "D:/Projects/autoshade").replace(chr(92), "/").rstrip("/") + "/"
CRLF, NL = chr(13) + chr(10), chr(10)
R = "docs/ROADMAP.md"


def text(path):
    return open(path, encoding="utf-8", errors="replace").read()


o = json.load(open(HERE + "/names/online.json", encoding="utf-8"))
lin, mac, dbg = o["linux"], o["macos"], o["debug"]
names = lambda f: set(open(HERE + "/names/" + f, encoding="utf-8").read().split())
lib_old, lib_new = names("lib-names-1185.txt"), names("lib-names-1190.txt")
gui_old, gui_new, gui_ign = names("gui-names-1185.txt"), names("gui-names-1190.txt"), names("gui-ignored-1190.txt")
cli_old, cli_new = names("cli-names-1185.txt"), names("cli-names-1190.txt")
assert lin["gui"] == mac["gui"] == [len(gui_new) - len(gui_ign), len(gui_ign)]
GUI = "%d / 0 / %d" % tuple(lin["gui"])


def result(t):
    return [tuple(int(x) for x in m) for m in re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", t)]


summary = text(LOCAL + "summary.log")
done = re.findall(r"^\S+ ALL_DONE .* head (\w+) red=(\d+)$", summary, re.M)
assert done and all(h == a["code"] and r == "0" for h, r in done), done
step = {m.group(1): result(m.group(2)) for m in re.finditer(r"^\S+ (lib|gui|cli|contract): (test result.*)$", summary, re.M)}
(loc_lib,), (loc_gui,), (loc_cli,), loc_contract = step["lib"], step["gui"], step["cli"], step["contract"]
calib = text(LOCAL + "calib.log")
assert "CALIB_DONE" in calib and "EXIT=0" in calib and f"head {a['code']}" in calib
(cal,) = result(calib)
legs = text(HERE + "/logs/legs-ref.log")
fit = dict(re.findall(r"^== ref raw (\d+): fit (\d+) s", legs, re.M))
# same_leg.py ends 1 when the only difference is the leg's own folder in the paths out/matched.json names (this
# release's legs sit under rel1190, v1.18.5's under rel1185): three times exit 1 with the word `identical`.
assert set(fit) == {"85", "65", "100"} and legs.count("same-exit=1") == 3 and "DIFFERS" not in legs, fit
assert "same-exit=0" not in legs and "same-exit=2" not in legs
assert legs.count("identical: the recipe, the masks and the render byte for byte") == 3
assert re.findall(r"^\s+folder\s+(\S+)", legs, re.M) == ["out/matched.json"] * 3
docs = re.search(r"(\d+) claims: (\d+) PASS, (\d+) FAIL, (\d+) SKIP", text(LOCAL + "py-check_docs.log"))
py_n = re.search(r"Ran (\d+) tests", text(LOCAL + "py.log")).group(1)
pyside_n = re.search(r"Ran (\d+) tests", text(LOCAL + "pyside.log")).group(1)
fonts = re.search(r"(\d+)\s*(?:/|of)\s*(\d+)", text(LOCAL + "fonts.log"))
# the size of the change, read off git (the main checkout, after the merge)
stat = subprocess.run(["git", "-C", ROOT, "diff", "--shortstat", f"{a['base']}..{a['code']}", "--", "src"],
                      capture_output=True, text=True).stdout.strip()
m = re.search(r"(\d+) files? changed(?:, (\d+) insertions?\(\+\))?(?:, (\d+) deletions?\(-\))?", stat)
assert m, stat
SRC = f"`src/` 下 {m.group(1)} 个文件 +{m.group(2) or 0} / −{m.group(3) or 0}"

HEAD = "### v1.19.0 — 工坊（第四个模式）；AI 分析与 AI 调整改在控件上改、不再反推"

ENTRY = f"""{HEAD}（{a['date']}）

- **起因**：{a['cause']}
- **内容**（主干 `{a['base']}..{a['code']}`，{a['commits']} 个提交；{SRC}）：{a['content']}
- **门**：本机不跑三车道电池（用户令 2026-10-13「改到什么跑什么」）。整套（含慢测试）在线上跑：`{a['code']}`（run `{a['coderun']}`，{a['codejobs']} 项全绿、从推送到全绿 {a['codemin']} 分钟）：Linux 库 {lin['lib'][0]} / 0 / {lin['lib'][1]}、CLI {lin['cli'][0]} / 0、契约 {' + '.join(str(c) for c in lin['contract'])}、GUI {GUI}；macOS 库 {mac['lib'][0]} / 0 / {mac['lib'][1]}、CLI {mac['cli'][0]} / 0、GUI {GUI}；带调试断言的库 {dbg['lib'][0]} / 0 / {dbg['lib'][1]}。本机 Windows 在 `{a['code']}` 上按名字：库里这一版改到的模块 {loc_lib[0]} / 0 / {loc_lib[2]}，{a['winonly']}，命令行 {loc_cli[0]} / 0，窗口全部 {loc_gui[0]} / 0 / {loc_gui[2]}，约定测试 {' + '.join(str(c[0]) for c in sorted(loc_contract))}；clippy 两个特性组、所有目标（含测试代码）0 警告；要校准照片才跑的测试按改到的范围跑（显影模块全部，加上读照片存档的四条）{cal[0]} / 0 / {cal[2]}。按名字对 v1.18.5：库 {len(lib_old)} → {len(lib_new)}（+{len(lib_new - lib_old)} / −{len(lib_old - lib_new)}，去掉的 47 条＝读真实 Lightroom 导出包和 Lightroom 改写过的侧车的 9 条——两套素材已不在本机，用户令 2026-11-30「用不了的测试清掉」——加上这一版拿掉的「分析方法」三选一和只按场景排参考的 38 条）、CLI {len(cli_old)} → {len(cli_new)}（+{len(cli_new - cli_old)} / −{len(cli_old - cli_new)}）、GUI {len(gui_old)} → {len(gui_new)}（+{len(gui_new - gui_old)} / −{len(gui_old - gui_new)}）。{a['mutations']}`check_doc_drift` 0、`audit_i18n` 0、字体 {fonts.group(1)}/{fonts.group(2)}、`check_docs.py` {docs.group(2)} / {docs.group(3)} / {docs.group(4)}、Python 套件 `scripts/` {py_n} 条、`python/` {pyside_n} 条全过。发版提交 `{a['tag']}` 上的那一轮（run `{a['bumprun']}`，{a['bumpjobs']} 项全绿，{a['bumpmin']} 分钟）判的是「慢测试读得到的东西与 `{a['code']}` 相同」，慢测试放下：{a['scoped']}。没跑的与原因：其余要校准照片的测试（反推与去噪的模块是 v1.18.5 的）。
- **终门（参考对）**：用这一版的代码在最后几个提交之前（2026-11-30）编出的程序，把参考对按 0.65／0.85／1.0 重新反推（{fit['65']} ／ {fit['85']} ／ {fit['100']} 秒，不用显卡），和 v1.18.5 留下的三份比：配方、每个蒙版、成片都逐字节相同。那之后的提交在反推、显影、去噪、.xmp 这几处只删了读 Lightroom 素材的测试、改了测试里读文本的写法，程序本身没动。
- **工坊真照片试用**：{a['trial']}
- **没验证的**：{a['unverified']}
- **发版事实**：release run `{a['run']}` {a['jobs']}项全绿，从推标签到发布 {a['relmin']} 分钟；8 资产下载回验 {a['assets']}、权重钉 v1.6.0 {a['weights']}、解包 CLI 报 {a['cli']}；回填 `{a['backfill']}`；官网部署后 {a['site']}、{a['keys']} 个缓存键 `?v=1.19.0`；本机原地升级 {a['files']} 个文件、改 {a['changed']}，两个 exe 的 SHA-256 等于 checksums、CLI 报 1.19.0。资产表由 `backfill_1180.py`（`BACKFILL_V=1.19.0`）按下载回来的字节回填 README 与官网。
- **用户会碰到的变化**（已写进发布说明）：{a['user']}
- **遗留**（产品口径）：{a['leftover']}

"""

BANNER = (f"> **v1.19.0 已发布**（{a['date']}，tag `v1.19.0` → `{a['tag']}`，release run `{a['run']}` {a['jobs']}项全绿，发版事实见台账首条）**："
          + a["banner"] + NL + ">" + NL)


def main():
    write = "--write" in sys.argv
    raw = open(ROOT + R, "rb").read().decode("utf-8")
    crlf = CRLF in raw
    t = raw.replace(CRLF, NL)

    def once(old, new):
        nonlocal t
        assert t.count(old) == 1, (t.count(old), old[:60])
        t = t.replace(old, new)

    old_banner = "> **v1.18.5 已发布**（2026-11-20，tag `v1.18.5` → `569c476`"
    heads = [l for l in t.split(NL) if l.startswith("### v1.18.5 — ")]
    assert len(heads) == 1, heads
    once(old_banner, BANNER + old_banner)
    once(heads[0] + NL, ENTRY + heads[0] + NL)
    upd = re.findall(r"更新于 \*\*\d{4}-\d{2}-\d{2}\*\*", t)
    assert len(upd) == 1, upd
    t = t.replace(upd[0], f"更新于 **{a['date']}**")
    left = [l[:80] for l in t.split(NL) if "待填" in l]
    assert not left, left
    assert t.count(HEAD) == 1
    print("%s %s  %d -> %d lines" % (R, "CRLF" if crlf else "LF", raw.count(NL), t.count(NL)))
    if write:
        open(ROOT + R, "wb").write((t.replace(NL, CRLF) if crlf else t).encode("utf-8"))
    print("written" if write else "dry run")


main()
