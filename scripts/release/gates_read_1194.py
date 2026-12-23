# -*- coding: utf-8 -*-
"""v1.19.4 (from gates_read_1192.py): what the online run on the release's code commit RAN, read off its job logs
(the suite is cut in eight shards). The library, the window and maybe the command line's list changed, so each side
is compared by name with v1.19.3; the three contract programs under tests/ are read as they come.

For each platform (ubuntu, macos, debug-asserts) every `test (<os>, <n>)` / `debug-asserts (<n>)` log of the run
is read: the library's result line of each shard (summed), every test name the log shows ending `ok` or
`ignored`, and - from the shard that carries them - the CLI, the contract programs, the doc-tests and the
GUI. A failure anywhere stops the script, and so does a shard that set long tests aside: this release changed the
library, so its figures come from a run that ran every test, the long fit tests included (if the code commit's own
run was scoped because an earlier push of the same library code was green, dispatch the workflow with `full`).
The Windows side is ENUMERATED here (`<test program> --list`, names/lib-names-1194.txt and lib-ignored-1194.txt): a
library name the Linux logs never show is Windows-only and is written to names/windows-only.txt unless it is
ignored; those must be run on this machine, and the ones no local library log shows `ok` are listed last
(rerun by name: WANT=<code commit> ONLY="<names>" rerun_lane_1194.sh lib, or
WANT=<code commit> LOCAL_ONLY="<names>" local_1194.sh lib).

Writes names/gui-names-online-1194.txt, names/windows-only.txt and names/online.json (every figure the notes and the
documents quote, so nothing is typed by hand). The log masks token-shaped text as `***`: such a name is matched
by its prefix.
usage: gates_read_1194.py <dir of job logs> <names dir>
"""
import glob
import json
import os
import re
import sys

LOGS, NAMES = sys.argv[1], sys.argv[2]
NL = chr(10)
ANSI = re.compile(chr(27) + r"\[[0-9;]*m")
L, C, G = "unittests src/lib.rs", "unittests src/main.rs", "unittests src/bin/gui/main.rs"


def read(log):
    """{section: [passed, ignored, seconds]} summed over a log's result lines, and {section: names}."""
    sect, res, seen = None, {}, {}
    for line in open(log, encoding="utf-8", errors="replace"):
        line = ANSI.sub("", line.rstrip(NL))
        m = re.search(r"shard \d of 8: (\d+) long tests of its \d+ set aside", line)
        assert not m, (log, "this run set long tests aside: it is not the run that ran the whole suite", line[-120:])
        m = re.search(r"Z\s+(?:Running|Doc-tests) (\S+(?: \S+)?)", line)
        if m:
            sect = m.group(1).split(" (")[0]
            continue
        m = re.search(r"Z test (\S+) \.\.\. (ok|ignored|FAILED)", line)
        if m and sect:
            assert m.group(2) != "FAILED", (log, line[-120:])
            seen.setdefault(sect, set()).add(m.group(1))
        m = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; .*finished in ([0-9.]+)s", line)
        if m and sect:
            assert m.group(1) == "ok" and m.group(3) == "0", (log, sect, line[-120:])
            r = res.setdefault(sect, [0, 0, 0.0])
            r[0] += int(m.group(2)); r[1] += int(m.group(4)); r[2] += float(m.group(5))
    return res, seen


def platform(prefix):
    logs = sorted(glob.glob(os.path.join(LOGS, prefix + "-[0-7].log")))
    assert len(logs) == 8, (prefix, logs)
    total, names, shard_secs = {}, {}, []
    for log in logs:
        res, seen = read(log)
        assert L in res, (log, sorted(res))
        shard_secs.append(res[L][2])
        for k, v in res.items():
            t = total.setdefault(k, [0, 0, 0.0])
            t[0] += v[0]; t[1] += v[1]; t[2] += v[2]
        for k, v in seen.items():
            names.setdefault(k, set()).update(v)
    assert total[L][0] + total[L][1] == len(names[L]), (prefix, total[L], len(names[L]))
    return total, names, shard_secs


def names_of(f):
    return set(open(os.path.join(NAMES, f), encoding="utf-8").read().split())


lin, lin_names, lin_secs = platform("test-ubuntu-latest")
mac, mac_names, mac_secs = platform("test-macos-latest")
dbg, dbg_names, dbg_secs = platform("debug-asserts")
for name, r in (("linux", lin), ("macos", mac)):
    assert C in r and G in r, (name, sorted(r))
    assert r[G][0] + r[G][1] == len((lin_names if name == "linux" else mac_names)[G])
contract = sorted((k, v[0]) for k, v in lin.items() if k.startswith("tests/"))
assert lin["autoshade"][0] == 0, lin["autoshade"]  # the doc-tests line

lib, ign = names_of("lib-names-1194.txt"), names_of("lib-ignored-1194.txt")
base_lib, base_gui = names_of("lib-names-1193.txt"), names_of("gui-names-1193.txt")
listed_gui = names_of("gui-names-1194.txt")
assert ign <= lib
masked = {n.split("***")[0] for n in lin_names[L] if "***" in n}
online = {n for n in lin_names[L] if "***" not in n}
covered = lambda n: n in online or any(n.startswith(p) for p in masked)
win_only = sorted(n for n in lib if not covered(n))
linux_only = sorted(online - lib)
assert len(lin_names[L]) == len(lib) - len(win_only) + len(linux_only), (len(lin_names[L]), len(lib), len(win_only), len(linux_only))
gui = lin_names[G]
open(os.path.join(NAMES, "gui-names-online-1194.txt"), "w", encoding="utf-8", newline=NL).write(NL.join(sorted(gui)) + NL)
# One window test exists on Windows only (since v1.19.1; the priority class is Windows'), so the online lists are the
# Windows listing less that one name; anything else differing stops the script.
GUI_WIN_ONLY = {"budget::tests::the_window_thread_stays_level_and_every_other_thread_sits_below"}
assert GUI_WIN_ONLY <= listed_gui and gui == listed_gui - GUI_WIN_ONLY, ("the GUI names the Linux run shows differ from the Windows listing", sorted(gui ^ listed_gui)[:8])
assert mac_names[G] == listed_gui - GUI_WIN_ONLY, sorted(mac_names[G] ^ listed_gui)[:8]
listed_cli, base_cli = names_of("cli-names-1194.txt"), names_of("cli-names-1193.txt")
assert lin_names[C] == listed_cli and mac_names[C] == listed_cli, sorted(lin_names[C] ^ listed_cli)[:8]
run_here = [n for n in win_only if n not in ign]
open(os.path.join(NAMES, "windows-only.txt"), "w", encoding="utf-8", newline=NL).write(NL.join(run_here) + NL)

out = {
    "linux": {"lib": lin[L][:2], "lib_seconds_longest_shard": max(lin_secs), "cli": lin[C][:2], "gui": lin[G][:2],
              "contract": [c[1] for c in contract], "doctests": lin["autoshade"][0]},
    "macos": {"lib": mac[L][:2], "lib_seconds_longest_shard": max(mac_secs), "cli": mac[C][:2], "gui": mac[G][:2]},
    "debug": {"lib": dbg[L][:2], "lib_seconds_longest_shard": max(dbg_secs)},
    "windows_listed": {"lib": len(lib), "ignored": len(ign)},
    "windows_only": {"all": len(win_only), "ignored": len(set(win_only) & ign), "run_here": len(run_here)},
    "linux_only": len(linux_only),
    "by_name": {"lib_base": len(base_lib), "lib_added": len(lib - base_lib), "lib_removed": len(base_lib - lib),
                "cli_base": len(base_cli), "cli_added": len(listed_cli - base_cli), "cli_removed": len(base_cli - listed_cli),
                "gui_base": len(base_gui), "gui_now": len(listed_gui), "gui_added": len(listed_gui - base_gui), "gui_removed": len(base_gui - listed_gui)},
}
json.dump(out, open(os.path.join(NAMES, "online.json"), "w", encoding="utf-8"), indent=1)
print(json.dumps(out, indent=1))
print("windows-only, run here:", *run_here, sep=NL + "  ")
print("windows-only, ignored:", *sorted(set(win_only) & ign), sep=NL + "  ")
print("linux-only:", *linux_only, sep=NL + "  ")
print("lib added:", *sorted(lib - base_lib), sep=NL + "  ")
print("lib removed:", *sorted(base_lib - lib), sep=NL + "  ")
print("cli added:", *sorted(listed_cli - base_cli), sep=NL + "  ")
print("cli removed:", *sorted(base_cli - listed_cli), sep=NL + "  ")
print("gui added:", *sorted(listed_gui - base_gui), sep=NL + "  ")
print("gui removed:", *sorted(base_gui - listed_gui), sep=NL + "  ")
here = ""
for f in ("local/lib.log", "local/lib-only.log", "local-rerun/lib.log", "local-rerun/lib-only.log"):
    f = os.path.join(NAMES, "..", f)
    if os.path.exists(f):
        here += open(f, encoding="utf-8", errors="replace").read()
print("windows-only, NOT shown ok in any local library log:", *[n for n in run_here if f"test {n} ... ok" not in here], sep=NL + "  ")
