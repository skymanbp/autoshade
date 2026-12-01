# -*- coding: utf-8 -*-
"""roadmap_1190.py with the release facts of v1.19.0, each read off the thing itself on 2026-12-01 (the file that
holds each is named beside it, as run_roadmap_1185.py did). Arguments are set here, not on a command line, so no
shell re-encodes the Chinese ones. roadmap_1190.py refuses while a 待填 is left. usage: run_roadmap_1190.py [--write]"""
import os
import runpy
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ARGS = [
    "date=2026-12-01",         # the maintainer's local date of the publish
    "code=23b35de",            # commit-code.txt: the last code commit, the one online_read_1190.sh and local_1190.sh read
    "base=8dabaac",            # v1.18.5's ledger commit (git log -- docs/ROADMAP.md)
    "commits=213",             # git rev-list --count 8dabaac..23b35de
    "tag=29b04e8",             # the bump commit; git ls-remote: refs/tags/v1.19.0 -> 29b04e8
    "run=46703369255",         # release-run-id.txt
    "jobs=十四",               # 14 jobs, all success
    "relmin=22",               # tag pushed 17:27:32Z (tag-push-time.txt), published 17:49:57Z
    "coderun=46671714157",
    "codejobs=28",
    "codemin=109",             # pushed 14:48:50Z (code-push-time.txt), last job ended 16:37:35Z
    "bumprun=46699710406",
    "bumpjobs=28",
    "bumpmin=18",              # pushed 17:08:58Z (bump-push-time.txt), last job ended 17:26:30Z
    "winonly=只在 Windows 上有的五条库测试都在其中、全过",                    # names/windows-only.txt against local/lib.log
    "scoped=每组八个分片共放下 446 条、其余全过（Linux 1845 / 0 / 15、macOS 1843 / 0 / 15、带调试断言 1845 / 0 / 15）",  # scoped_read_1190.sh 46699710406
    "assets=七个的 SHA-256 全等于 checksums.txt（7/7）",                      # verify-assets.log
    "weights=的地址整份取回、字节与钉值相同（130,590,559 B）",
    "cli=1.19.0",
    "backfill=fc5ac84",        # commit-backfill.txt
    "site=31/31 项全过",       # verify-site.log (verify_site_1180.py)
    "keys=15",                 # site/index.html's ?v= keys (bump_1190.py asserts it)
    "files=76 → 77",           # upgrade.log
    "changed=73 个",
    # the owner's words and rulings, quoted from the project's memory record (the dated files there), not recalled
    'cause=这一版是三件事合在一起发。①AI 分析的做法，用户 2026-11-22 改判（原话）：「ai分析下面又分"ai分析出图"和"ai微调出图"，'
    '唯一的区别就是，ai分析是基于变体的初始状态，而微调是基于变体的当前状态。」「如果我们ai分析也走反推的路线，那跟我们的反推功能有什么区别？」'
    '——分析和微调改成同一套，AI 在控件上改、程序量着加力，不走反推；此前 2026-11-21 定了两个模型位置（原话）：'
    '「还是只放两个llm调用，一个是生图，一个是分析（包括照片调整、分析，等等，除了生图之外所有的llm调用）」。'
    '②模型文件夹，用户 2026-11-26（原话）：「我建议软件本身的设置也要让用户可以自己选模型存放位置」。'
    '③工坊，用户 2026-11-27/28 提出（记录下来的要点）：「做一个 AI 工坊，把 AS 现在所有功能融合进一个新模式，用户像平时跟 LLM 对话那样操作 AS，全程不用碰控件」；'
    '2026-11-28 四项裁决：新开第四个模式、先做单张对话、只在要紧时先问（花钱、耗时久、生成新成片）、默认不评审而点「精修」才评审返工；'
    '2026-11-29：批量的付费上限不加、靠确认卡，以及（原话）「给ai工坊加一个“自定义模块”，用来放用户让ai工坊写的照片编辑（仅限照片编辑工具，作为插件）」；'
    '2026-11-30：两张照片合成「破例作为插件」（要的是窗口里看得见的入口），借细节降噪不写进软件。'
    '发版，用户 2026-11-30（原话）：「用不了的测试清掉。然后你帮我用几张真照片试试看，一切没问题就走标准发布流程，发布新版本。」版本号用户定为 1.19.0。',
    "content=\n"
    "  - **工坊**（第四个模式；库里的 `workshop`、`pair`、`custom`、`formula` 几个模块，命令 `workshop`／`pair`／`module`，窗口的工坊页）："
    "用户用自己的话说要对照片做什么，分析模型把话拆成步骤，程序用现成功能执行（显影控件、AI 调整、降噪、堆栈、修补、生成填充、导出），"
    "每步是一次可撤销的编辑或一张新卡片；花钱多、耗时久或出新卡片的步骤先出计划卡（写明步骤和最多几次付费调用），有「停止」和本次对话的付费调用计数；做不了的照实说。\n"
    "  - **两张照片**：量（逐区域说对得上到什么程度、曝光差几档，出一张标明哪里对不上的图，不改任何东西）和合成（把另一张的天空或地面放进来，"
    "分界线按照片自己的明暗读天际线；调光调色、去雾、配颗粒、把原片的小灯放回，可以点名不做其中某项；最多再用三张照片补盖不到的地方）；量到的数由程序自己报、不算 AI 的意见。\n"
    "  - **整批**：同样的步骤跑台面上或打开的文件夹里的每一张，先出计划卡写明几张、最多几次付费调用；窗口里改过没存的那张跳过并计数，一张失败不停其余的。\n"
    "  - **模块**：自带模块（第一个是两张照片合成，点按钮量或运行，不经 AI、不花钱）；自定义模块（默认关；AI 写一个标题、最多六个滑杆和一段只有赋值和表达式的公式，"
    "程序先检查、在小图上试，失败或没变化的不留；留下的工具只读卡片的像素、不联网、运行不花钱；规范在 `docs/MODULES.md`）。\n"
    "  - **AI 分析与 AI 调整**：同一套做法——模型看当前画面、控件和天空／地面／主体量到的数，回答对控件的改动（滑杆、混色与调色、曲线、蒙版）和改完各处该量到多少；"
    "程序渲染后量、按比例加力，在会多裁切、出光晕或出接缝之前停；评审对着整句指示查、从最好的结果起最多返工三轮（一次分析最多 8 次调用），评审怎么说都交付；"
    "不再跑反推，v1.18 的「分析方法」三选一和 `analyze --approach` 拿掉；AI 调整从卡片当前的样子起、没点名的控件不动；状态栏的取消真的停。\n"
    "  - **参考库**：参考要和这张照片同一种光（白天、黄金时刻、黄昏、夜、阴天）才算，没有就不用参考并说明；`library-search` 显示这张的光线和每个候选的两项分数。\n"
    "  - **设置与其它**：两个模型位置（分析模型管生图以外的全部 AI 调用，默认走已登录的 Claude 订阅；图像模型只管生图）；「模型文件夹」；"
    "前后对比的两张同顶同大；命令行显影时的提示改走错误流。",
    # gates-own-words.md (TRIAL), wire-lane/live-photos
    "trial=发版前用命令行在用户自己的 RAW 照片上、用用户自己存的分析模型跑：14 次分析调用，没有生图调用（用户批的是最多 15 次、不用生图）。"
    "五张照片上改观感（三张单独做、两张经「整个文件夹」那条路），量出来都朝要求的方向变；一次保存、一对各 6000 万像素的夜景与傍晚照片的量和合成、"
    "三个存下的自定义模块，都跑完并照实报了结果。那一对的完整合成（降噪后的夜景、傍晚的地面、一张补片）用这一版的程序重做，和开发时留的成片逐字节相同。"
    "试用用的是最后几处改动之前的构建，之后改的是命令行报告的措辞、窗口对话里重复的内容和测试。",
    # mutations.md: 25 rules broken, 25 red, 0 not red
    "mutations=新规矩故意改坏 25 处（24 条规矩，加文档检查的一条）：计划卡等什么和卡上写的付费调用数、停止、整批跳过什么和一张失败不停、合成的三种拒绝、"
    "自定义公式的限制和不留的工具、AI 调整的三个停点（多裁切、光晕、接缝）、参考库的光线下限、第三轮返工是最后一轮——点名的测试都转红，还原后逐字节相同；"
    "其中五处第一次改坏时没有测试转红（合成的三种拒绝、光晕停点、最后一轮返工），给它们补了测试，再改坏都红。"
    "发版过程中查出并修掉的四处，都在测试或窗口一层：模块栏三个勾选框是直接用界面库画的、没走统一的方框勾选框；一条窗口测试打开一张不存在的照片，"
    "在 macOS 上赶上后台打开失败而红（改成打开真的图并等它开完）；靠读仓库文本核对的测试在整仓 CRLF 的检出上红（统一先转成 LF 再找）；"
    "模型假接口的测试之间，经进程里「这个地址用哪种请求格式」的记忆和被系统复用的端口互相影响（每个假接口开头先忘掉自己地址的记忆）。",
    "unverified=没在真照片上试的：精修、修补、生成填充、生图、堆栈；窗口没有人手点过，工坊页由用户自己试。两张照片合成只在一对真实照片（一处地方的夜景和傍晚）上开发和试过。"
    "真模型写自定义模块只试过三句、都一次写成，写错后重写那条路没见到。",
    "user=AI 分析和 AI 调整现在全走分析模型（默认是已登录的 Claude 订阅）；以前用密钥跑它们的，要在「设置 → AI 模型」把分析模型改成 API，填地址、密钥和一个能看图的模型。"
    "同一张照片重新分析，结果和 v1.18.5 给的不同；存过的显影不动。`analyze --approach` 没了；`AUTOSHADE_OPENAI_MODEL`、`AUTOSHADE_IMAGE_EFFORT`、"
    "`AUTOSHADE_IMAGE_API_FAMILY` 三个环境变量不再读，旧设置文件照常读入、旧条目下次保存时去掉。命令行显影时的提示改走错误流。"
    "存档格式不变：这一版存的显影 v1.18.5 能打开；留下自定义模块时显影仓多一个 `modules` 文件夹。",
    "leftover=无。",
    "banner=新增第四个模式「工坊」：用自己的话说要对照片做什么，程序拆成步骤、用现成功能去做，花钱多、耗时久或出新卡片的先出计划卡；"
    "能量两张照片对得上多少、把一张的天空或地面合成进另一张、对整个文件夹照做、留下让它写的小工具（自定义模块，默认关）。"
    "AI 分析与 AI 调整改成同一套——模型在控件上改、程序量着加力、对着整句指示评审并最多返工三轮，不再跑反推，全部走分析模型。"
    "参考库里和这张照片同一种光的才当参考。设置里可以选模型文件夹。蒙版、反推、去噪、.xmp 是 v1.18.5 的。",
]
sys.argv = ["roadmap_1190.py"] + ARGS + [x for x in sys.argv[1:] if x == "--write"]
runpy.run_path(os.path.join(HERE, "roadmap_1190.py"), run_name="__main__")
