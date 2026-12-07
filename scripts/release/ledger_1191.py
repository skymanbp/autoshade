# -*- coding: utf-8 -*-
"""docs/ROADMAP.md: the v1.19.1 banner and ledger entry, written after the release exists. Every figure below was
read off the thing itself on 2026-12-07 and the file or command it came from is named beside it. The roadmap is
over 750 lines and CRLF: byte replacement on LF-normalised text, every anchor asserted once.
(roadmap_1191.py / run_roadmap_1191.py, renamed from v1.19.0's, are not used: their sentences are that release's.)
usage: ledger_1191.py [<tree root>] [--write]"""
import json
import os
import re
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
roots = [x for x in sys.argv[1:] if not x.startswith("--")]
ROOT = (roots[0] if roots else "D:/Projects/autoshade").replace(chr(92), "/").rstrip("/") + "/"
CRLF, NL = chr(13) + chr(10), chr(10)
R = "docs/ROADMAP.md"
DATE = "2026-12-07"            # the maintainer's local date of the publish (published 2026-12-07T05:20:12Z)
BASE, PROG, CODE, TAG = "28599c2", "b3c6b67", "fc66048", "9ddf30b"   # v1.19.0's ledger commit; last program change; last code commit; the tag

o = json.load(open(HERE + "/names/online.json", encoding="utf-8"))          # gates_read_1191.py over run 47728552234
lin, mac, dbg = o["linux"], o["macos"], o["debug"]
names = lambda f: set(open(HERE + "/names/" + f, encoding="utf-8").read().split())
lib_old, lib_new = names("lib-names-1190.txt"), names("lib-names-1191.txt")
gui_old, gui_new = names("gui-names-1190.txt"), names("gui-names-1191.txt")
cli_old, cli_new = names("cli-names-1190.txt"), names("cli-names-1191.txt")
assert (len(lib_old), len(lib_new), len(gui_old), len(gui_new), len(cli_old), len(cli_new)) == (2310, 2325, 451, 456, 36, 36)
assert not (lib_old - lib_new) and not (gui_old - gui_new) and cli_old == cli_new
summary = open(HERE + "/local/summary.log", encoding="utf-8", errors="replace").read()
for want in ("lib: test result: FAILED. 461 passed; 6 failed; 4 ignored", "lane lib: test result: ok. 28 passed; 0 failed",
             "cli: test result: ok. 36 passed; 0 failed", "fc66048 gui: test result: ok. 441 passed; 0 failed; 15 ignored",
             "clippy warnings/errors: default=0 EXIT=0 gui=0 EXIT=0", "fc66048 clippy gui: warnings/errors=0 EXIT=0"):
    assert want in summary, want
va = open(HERE + "/verify-assets.log", encoding="utf-8", errors="replace").read()
assert va.count(": OK") == 7 and "sha256sum-exit=0" in va and "unpacked CLI says: autoshade 1.19.1" in va
assert "weights: the pinned address serves the pinned bytes" in va
assert "31/31 checks passed" in open(HERE + "/verify-site.log", encoding="utf-8", errors="replace").read()
up = open(HERE + "/upgrade.log", "rb").read().decode("utf-16" if open(HERE + "/upgrade.log", "rb").read(2) in (b"\xff\xfe", b"\xfe\xff") else "utf-8", errors="replace")
assert "after: 78 files" in up and "changed-or-new 73" in up and "CLI says: autoshade 1.19.1" in up and up.count("== checksums.txt") == 2
stat = subprocess.run(["git", "-C", ROOT, "diff", "--shortstat", f"{BASE}..{CODE}", "--", "src"], capture_output=True, text=True).stdout.strip()
m = re.search(r"(\d+) files? changed(?:, (\d+) insertions?\(\+\))?(?:, (\d+) deletions?\(-\))?", stat)
SRC = f"`src/` 下 {m.group(1)} 个文件 +{m.group(2) or 0} / −{m.group(3) or 0}"
COMMITS = subprocess.run(["git", "-C", ROOT, "rev-list", "--count", f"{BASE}..{CODE}"], capture_output=True, text=True).stdout.strip()
GUI = "%d / 0 / %d" % tuple(lin["gui"])
assert lin["gui"] == mac["gui"]

HEAD = "### v1.19.1 — 工坊的三种步骤能拿台面上另一张照片当参照；Windows 上桌面版干重活时给别的程序让路"

ENTRY = f"""{HEAD}（{DATE}）

- **起因**：用户 2026-12-06 报了两件事（原话）。卡顿：「解决一下卡顿问题。一使用AS电脑就变得奇卡无比，根本没法用。而且跟电脑资源使用无关，根本没跑吃内存/cpu/显卡的活也会这样。之前出现过也修过好多次，但是又出现了。」工坊：「另外两个问题：1.AI工坊没法读到所有打开的图片。2.AI工坊没法真正去看图片。」问清后是：左栏台面上的照片，干活的步骤看不到，用户要「让它照着另一张调」「让它用另一张做别的事」；用户裁决调色、生成、填充三步都要能看参考图，批了真调用分析 10 次、生图 3 次。发版也是用户选的：两项改动一起发成 1.19.1，卡顿那处没经证实也带上，原话「不用等我专门试用。我后面遇到问题会跟你说」。
- **内容**（主干 `{BASE}..{CODE}`，{COMMITS} 个提交；{SRC}）：
  - **工坊的参考照片**（库里 `workshop::refs`、`pipeline::edit::named`、`generative::reference`，窗口的 `panels/workshop_refs.rs`）：`adjust`、`fill`、`reimagine` 三种步骤可以在 `refs` 里点名台面上的照片——调色最多三张，填充和生成各一张。给步骤看的是那张照片**现在的样子**：窗口里没保存的调整优先，其次是存过的显影，都没有就是打开时的样子。调色把点名的照片当「要达到的样子」，顶替参考库找来的那几张，等权、满强度；填充和生成把它作为第二张图发给生图模型，并附一句说明它是什么。点了台面上没有的字母、点了画布上那张自己、同一张点两次、超过张数、在「整批」步骤里点参考，都当场拒绝并说原因，不花钱。
  - **自定义生图接口的模板**多三个占位符：`{{reference}}`、`{{reference_data_url}}`、`{{reference_note}}`。模板里没有 `{{reference}}` 时，带参考的填充或生成在花钱之前就拒绝，并说要加什么；不带参考的请求和以前逐字节一样（有测试按哈希钉住）。
  - **规划那一步的两处补漏**：台面照片多到图片放不下时，告诉规划模型哪几张它没看到图；每张照片报画幅尺寸，读不到就说「尺寸未知」。
  - **卡顿**（`src/bin/gui/budget.rs` 的 `yield_cpu_to_other_programs`，只在 Windows）：桌面版整个进程降一档优先级，窗口自己的线程抬回和别的程序同一档。实测依据（在用户这台 16 核机器上、装着的 1.19.0、用户正在编辑时量的）：显影占住六个核以上的那几秒，别的程序的线程从 1 毫秒的睡眠醒来要等中位 104 毫秒、最长 374 毫秒；AS 占不到一个核时是 17 毫秒。每改一下都要重新显影，所以编辑照片时桌面上每个程序都在付这个等待。降一档之后别的程序一醒就能拿到核；机器空着时显影和以前一样快。同一轮查过并排除的：蒙版列表每帧查蒙版文件（8 张蒙版图实测每帧 0.15 毫秒）。
- **门**：本机不跑三车道电池（用户令 2026-10-13「改到什么跑什么」）。整套（含慢测试）在线上跑：最后一个改程序的提交 `{PROG}`（run `47728552234`，28 项全绿，123 分钟）：Linux 库 {lin['lib'][0]} / 0 / {lin['lib'][1]}、CLI {lin['cli'][0]} / 0、契约 {' + '.join(str(c) for c in lin['contract'])}、GUI {GUI}；macOS 库 {mac['lib'][0]} / 0 / {mac['lib'][1]}、CLI {mac['cli'][0]} / 0、GUI {GUI}；带调试断言的库 {dbg['lib'][0]} / 0 / {dbg['lib'][1]}。其后的 `{CODE}` 只加一条窗口测试（run `47744574993`，28 项全绿，18 分钟，慢测试放下，GUI 440 / 0 / 15）。本机 Windows 按名字：库里这一版改到的五个模块（advisor、generative、image_endpoint、pipeline、workshop）在 `{PROG}` 上 467 / 0 / 4——其中两张照片合成的六条是第二遍才过的：第一遍机器空闲内存只有 0.4–1.6 GB，合成要约 1.8 GB，步骤按设计拒绝（同 2026-12-01 记下的那类假红）；命令行 36 / 0；约定测试 1 + 2 + 2；窗口全部 441 / 0 / 15（在 `{CODE}` 的干净副本里跑；在仓库自己的目录里有一条会红，它假设本机没有降噪助手，而那个目录里有本机设置）；clippy 两个特性组、含测试代码 0 警告。按名字对 v1.19.0（两版的清单都是现编的测试程序自己列的）：库 {len(lib_old)} → {len(lib_new)}（+{len(lib_new - lib_old)} / −0）、CLI 36 → 36、GUI {len(gui_old)} → {len(gui_new)}（+{len(gui_new - gui_old)} / −0，其中窗口线程优先级那条只在 Windows 上有）。新规矩故意改坏 12 处（库 6、窗口 6），每处都有测试转红，还原后逐字节相同；窗口读台面字母的三条（字母不在台面上、画布上那张自己、没保存的调整）原先没有测试，补了一条后再改坏都红。`check_doc_drift` 0、`audit_i18n` 0、字体 926/926、`check_docs.py` 28 / 0 / 2、Python 套件 `scripts/` 63 条全过（`python/` 自 v1.19.0 没变、没跑）。发版提交 `{TAG}` 上的那一轮（run `47749954731`，28 项全绿，22 分钟）慢测试放下：每组八个分片共放下 446 条、其余全过（Linux 1860 / 0 / 15、macOS 1858 / 0 / 15、带调试断言 1860 / 0 / 15）。没跑的与原因：参考对终门和要校准照片的测试（显影、反推、去噪的模块和 v1.19.0 逐字节相同）。
- **真照片试用**：发版前用命令行在用户自己的照片上跑了三步，各带一张台面照片当参考：照着另一张调、按另一张的样子生成、框内按另一张填充。分析调用 7 次（批了 10 次）、生图调用 3 次（批了 3 次）。调色朝点名的那张走、并把它报成依据；生成的图跟着参考；填充只改了框里。**生图里有一次是多花的**：为了看「模板没有参考位就拒绝」，命令带了 `--yes`，拒绝之后规划模型自己改成不带参考重做并执行了——以后验证拒绝不带 `--yes`。
- **没验证的**：窗口没有人手点过（窗口里带参考的三步、没保存的调整那条路只有测试和读代码）。OpenAI 自己的生图接口带参考没真调过，只按官方文档写的格式由测试核对请求。卡顿那处改动由测试从 Windows 读回了优先级，**用户报的卡顿是否就此消失没有证实**，等日常使用。已知边界：参考照片存过的显影里若有从没算过的 AI 蒙版，给步骤看的那张图里这个蒙版不起作用。
- **发版事实**：tag `v1.19.1` → `{TAG}`；release run `47752537686` 十四项全绿，从推标签到发布 25 分钟；8 资产下载回验七个的 SHA-256 全等于 checksums.txt（7/7）、权重钉 v1.6.0 的地址整份取回、字节与钉值相同（130,590,559 B）、解包 CLI 报 1.19.1，两个程序的字节里都有这一版才有的两句话（装着的 1.19.0 里都是 0）；回填 `05d4139`；官网部署后 31/31 项全过、15 个缓存键 `?v=1.19.1`；本机原地升级 78 → 78 个文件、改 73 个，两个 exe 的 SHA-256 等于 checksums、CLI 报 1.19.1。升级后把用户生图设置里的模板加上了参考图的位置，并用本机假接口确认装好的程序照常发得出生图请求（没花钱）。
- **发版过程中查出并改掉的**：①合并工坊改动前只跑了工坊相关的测试，推上去后线上红了两条——窗口「干重活的地方」登记表没补新文件、设置说明新用的两个汉字不在内置字体里；登记表补上、说明改用已有的字。②替用户往生图模板里加参考图那一行时，用户装的还是 1.19.0，而 1.19.0 遇到不认识的占位符会拒绝整个模板——发现后当即撤回，等装好 1.19.1 再加。改别人正在用的设置之前，先看装着的版本认不认。
- **用户会碰到的变化**（已写进发布说明）：用自定义生图接口的，要在模板的图片清单里 `{{image}}` 后面加 `{{reference}}`，带参考的填充和生成才发得出去；不加时这类步骤在花钱前被拒绝并说明。存档格式不变，没有新增或去掉的命令和选项。加了 `{{reference}}` 的模板 1.19.0 读不了。
- **遗留**（产品口径）：无。

"""

BANNER = (f"> **v1.19.1 已发布**（{DATE}，tag `v1.19.1` → `{TAG}`，release run `47752537686` 十四项全绿，发版事实见台账首条）**："
          "工坊里调色、填充、生成三种步骤能拿台面上另一张照片当参照（「照着 B 调」「按 B 的样子生成」「框里用 B 的天空填」），给步骤看的是那张照片现在的样子；"
          "规划时会被告知哪些台面照片没看到图。Windows 上桌面版干重活时降一档优先级、窗口自己不降，别的程序不再被挤住（用户报的卡顿是否消失待日常使用证实）。"
          "显影、蒙版、反推、去噪、.xmp 和工坊以外的 AI 分析是 v1.19.0 的。**" + NL + ">" + NL)


def main():
    write = "--write" in sys.argv
    raw = open(ROOT + R, "rb").read().decode("utf-8")
    crlf = CRLF in raw
    t = raw.replace(CRLF, NL)

    def once(old, new):
        nonlocal t
        assert t.count(old) == 1, (t.count(old), old[:60])
        t = t.replace(old, new)

    old_banner = "> **v1.19.0 已发布**（2026-12-01，tag `v1.19.0` → `29b04e8`"
    heads = [l for l in t.split(NL) if l.startswith("### v1.19.0 — ")]
    assert len(heads) == 1, heads
    once(old_banner, BANNER + old_banner)
    once(heads[0] + NL, ENTRY + heads[0] + NL)
    upd = re.findall(r"更新于 \*\*\d{4}-\d{2}-\d{2}\*\*", t)
    assert len(upd) == 1, upd
    t = t.replace(upd[0], f"更新于 **{DATE}**")
    assert t.count(HEAD) == 1 and "待填" not in ENTRY + BANNER
    print("%s %s  %d -> %d lines" % (R, "CRLF" if crlf else "LF", raw.count(NL), t.count(NL)))
    if write:
        open(ROOT + R, "wb").write((t.replace(NL, CRLF) if crlf else t).encode("utf-8"))
    print("written" if write else "dry run")


main()
