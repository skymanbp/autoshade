# -*- coding: utf-8 -*-
"""v1.19.4: the pictures of the old program against the pictures of the new one. This release draws a develop in two
passes; a one-layer recipe must still render exactly as v1.19.3 renders it.

OLD and NEW are both LOCAL builds: the published v1.19.3 was built online by another compiler, and its pictures of
fitted cards differ from a local build's of the same code. OLD is the program names_1193.sh built (its path is in
names/cli-program-1193.txt); NEW is target/debug/autoshade.exe after `local_1194.sh contract`.

The recipes are those of the experiment folder D:/Projects/.worktrees/autoshade/manual-priority (recipes/<name>.json;
the ones named top__* are its simulations of a second layer and are skipped). They render from the photo source.txt
names, at 768 px on the long edge, and the ai_* ones from the picture ai_master.txt names, at full size.
  (a) every one-layer recipe is rendered by OLD into pictures/old/ and by NEW into pictures/new/, and each pair is
      compared sample for sample at the depth of the file (these PNGs hold 16 bits a channel; a reader that hands back
      8 would hide a small difference). The release's claim is 0 differing samples for every recipe;
  (b) for information: NEW's pictures against out/, the published v1.19.3 program's, at 16 bits and as verify_final.py
      reads them, at 8. Differences of the other compiler are expected here;
  (c) verify_final.py with NEW, its output added below. Its "released build" is out/ too, so its [single] and
      [neutral] lines show the same compiler differences; they are not failures;
  (d) NEW against itself, file byte for file byte, which the published pictures cannot give: a two-layer card whose
      manual layer is untouched is the same file as its one-layer card, in both spellings, and the two spellings of each
      slider move of the fitted card are the same file. Compared are the files (c) left in manual-priority/new/, and
      from (a) NEW's fit__base and ai_layer__base. A pair that differs, or a file that is not there, is a failure.
One picture at a time, below-normal priority, no API key in the environment. It may run beside a compile, never beside
a reference fit. Each program is hashed before and after: a build that replaced one of them during the run is a failure.

A run that was cut off goes on where it stopped: a picture is kept if the folder's PROGRAM.txt carries the sha256 of
the program that is to render it. Pictures of any other program are moved aside whole (<folder>.before-<time>), never
mixed in; that holds for manual-priority/new/ as well, because verify_final.py takes any file it finds there for its
own. Nothing is deleted.
No photo's file name or folder is printed, only recipe names; a program's own words go to pictures/failed-*.txt.

usage: OLD=<the local v1.19.3 program> NEW=<the local new program> python -X utf8 pictures_1194.py <recipe.rs of NEW's code>
Printed, and appended to pictures/pictures.log. Exit 0 only if every pair of (a) and of (d) is identical,
verify_final.py ended with 0 and rendered everything it asked for, and neither program changed meanwhile."""
import hashlib
import os
import re
import subprocess
import sys
import time

import cv2
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__)).replace(chr(92), "/")
LANE = "D:/Projects/.worktrees/autoshade/manual-priority"
PICS = HERE + "/pictures"
BELOW_NORMAL = 0x00004000
ENV = {k: v for k, v in os.environ.items() if not any(s in k.upper() for s in ("API_KEY", "OPENAI", "ANTHROPIC", "GEMINI"))}
ENV["AUTOSHADE_DATA_DIR"] = os.path.join(LANE, "data")


def stop(why):
    print("pictures_1194.py STOPPED:", why)
    sys.exit(2)


def say(line):
    print(line, flush=True)
    with open(PICS + "/pictures.log", "a", encoding="utf-8", newline="\n") as f:
        f.write(line + "\n")


def run(cmd):
    return subprocess.run(cmd, env=ENV, cwd=LANE + "/data", capture_output=True, text=True, encoding="utf-8", errors="replace",
                          creationflags=BELOW_NORMAL)


def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def folder_of(folder, digest):
    """`folder`, holding pictures of the program with this sha256 and of no other."""
    stamp = folder + "/PROGRAM.txt"
    has = open(stamp, encoding="utf-8").read().strip() if os.path.exists(stamp) else ""
    if has != digest and os.path.isdir(folder) and os.listdir(folder):
        aside = folder + time.strftime(".before-%Y%m%d-%H%M%S")
        os.rename(folder, aside)
        say(f"moved aside, pictures of another program: {folder} -> {os.path.basename(aside)}")
    os.makedirs(folder, exist_ok=True)
    with open(stamp, "w", encoding="utf-8", newline="\n") as f:
        f.write(digest + "\n")


def render(side, name):
    """The picture's path, or None when the program failed."""
    out = f"{PICS}/{side}/{name}.png"
    if os.path.exists(out):
        return out
    part = f"{PICS}/{side}/{name}.part.png"      # the program refuses an output that exists; a cut-off run may leave one
    if os.path.exists(part):
        os.replace(part, f"{PICS}/{side}/{name}.cut-off")
    ai = name.startswith("ai_")
    p = run([PROGRAM[side], "apply", AI_MASTER if ai else SOURCE, f"{LANE}/recipes/{name}.json", "--out", part]
            + ([] if ai else ["--long-edge", "768"]))
    if p.returncode or not os.path.exists(part):
        with open(f"{PICS}/failed-{side}-{name}.txt", "w", encoding="utf-8") as f:
            f.write(f"exit {p.returncode}\n{p.stdout}\n{p.stderr}")
        say(f"  {name}: NOT RENDERED by {side.upper()} (exit {p.returncode}; its words are in pictures/failed-{side}-{name}.txt)")
        return None
    os.replace(part, out)
    return out


def samples(path):
    a = cv2.imdecode(np.fromfile(path, np.uint8), cv2.IMREAD_UNCHANGED)
    assert a is not None, "a picture does not decode: " + os.path.basename(path)
    return a


def differ(a, b):
    """(largest difference, samples that differ, samples that differ at 8 bits), or None when size or depth differ."""
    x, y = samples(a), samples(b)
    if x.shape != y.shape or x.dtype != y.dtype:
        return None
    d = np.abs(x.astype(np.int64) - y.astype(np.int64))
    eight = (x >> 8 != y >> 8) if x.dtype == np.uint16 else d > 0
    return int(d.max()), int((d > 0).sum()), int(eight.sum())


if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
    print(__doc__)
    sys.exit(2)
RECIPE_RS = os.path.abspath(sys.argv[1])
PROGRAM = {}
for side in ("old", "new"):
    PROGRAM[side] = os.environ.get(side.upper(), "").strip()
    if not PROGRAM[side]:
        stop(f"{side.upper()}=<the local {'v1.19.3' if side == 'old' else 'new'} command-line program> is not set")
    if not os.path.isfile(PROGRAM[side]):
        stop(f"no program at {side.upper()}={PROGRAM[side]} (write it as D:/..., not /d/...)")
    PROGRAM[side] = os.path.abspath(PROGRAM[side])
for need in (RECIPE_RS, os.path.join(os.path.dirname(RECIPE_RS), "fixtures", "default-recipe.json"), LANE + "/verify_final.py",
             LANE + "/source.txt", LANE + "/ai_master.txt"):
    if not os.path.isfile(need):
        stop("missing: " + need)
SOURCE, AI_MASTER = (open(f"{LANE}/{f}", encoding="utf-8").read().strip() for f in ("source.txt", "ai_master.txt"))
for f, photo in (("source.txt", SOURCE), ("ai_master.txt", AI_MASTER)):
    if not os.path.isfile(photo):
        stop(f"the picture manual-priority/{f} names is not there")
NAMES = sorted(f[:-5] for f in os.listdir(LANE + "/recipes") if f.endswith(".json") and not f.startswith("top__"))
if not NAMES:
    stop("no one-layer recipe in manual-priority/recipes")
# the slider moves of the fitted card, as verify_final.py names them; it renders each in both spellings
MOVES = re.search(r"^    moves = \{(.*?)\}\}$", open(LANE + "/verify_final.py", encoding="utf-8").read(), re.M | re.S)
MOVES = re.findall(r'"([^"]+)": \{', MOVES[1]) if MOVES else []
if not MOVES:
    stop("verify_final.py no longer lists its slider moves as `moves = {...}`: part (d) cannot tell which files to compare")
SHA = {side: sha(p) for side, p in PROGRAM.items()}
if SHA["old"] == SHA["new"]:
    stop("OLD and NEW are the same program")

os.makedirs(PICS, exist_ok=True)
say(f"== {time.strftime('%F %T')} pictures of {len(NAMES)} one-layer recipes")
for side in ("old", "new"):
    v = run([PROGRAM[side], "--version"]).stdout.strip()
    say(f"{side.upper()}: {PROGRAM[side]} answers '{v}', sha256 {SHA[side][:16]}")
    if side == "old" and v != "autoshade 1.19.3":
        stop("OLD does not answer 1.19.3")
folder_of(PICS + "/old", SHA["old"])
folder_of(PICS + "/new", SHA["new"])

# (a) the local v1.19.3 against the local new build
different, published = 0, []
for name in NAMES:
    old, new = render("old", name), render("new", name)
    if old is None or new is None:
        different += 1
        continue
    d = differ(old, new)
    if d is None:
        say(f"  {name}: DIFFERENT in size or depth")
    elif d[1]:
        say(f"  {name}: DIFFERENT, {d[1]} samples, by {d[0]} at most ({d[2]} of them still differ at 8 bits)")
    different += d is None or d[1] > 0
    kept = f"{LANE}/out/{name}.png"
    if os.path.exists(kept):
        published.append(differ(new, kept))
say(f"one-layer recipes: {len(NAMES)} compared, {len(NAMES) - different} identical, {different} different")

# (b) for information: the published v1.19.3 program's pictures
sized = [d for d in published if d is not None]
say(f"for information, NEW against the published v1.19.3 program's pictures: {len(published)} compared, "
    f"{sum(d[1] == 0 for d in sized)} identical at the file's own depth, {sum(d[2] == 0 for d in sized)} identical at 8 bits; "
    f"largest difference {max((d[0] for d in sized), default=0)}, {len(published) - len(sized)} of another size or depth")

# (c) the two-layer develop
folder_of(LANE + "/new", SHA["new"])
say("== manual-priority/verify_final.py with NEW (its \"released build\" is the published program)")
p = run([sys.executable, "-B", "-X", "utf8", LANE + "/verify_final.py", LANE, PROGRAM["new"], RECIPE_RS])
unrendered = 0
for line in p.stdout.splitlines():
    m = re.match(r"\s*FAILED (\S+) exit (-?\d+)", line)
    unrendered += m is not None
    say(f"  FAILED {m[1]} exit {m[2]} (the program's words are left out: they may name the photo)" if m else line)
if p.returncode:
    at = re.findall(r'verify_final\.py", line (\d+)', p.stderr)
    kind = re.match(r"[\w.]+", (p.stderr.strip().splitlines() or [""])[-1])
    say(f"verify_final.py stopped at its line {at[-1] if at else '?'}: {kind[0] if kind else 'no message'}")
say(f"verify_final.py: exit {p.returncode}, {unrendered} pictures not rendered")

# (d) NEW against itself, the files' own bytes. Both sides of a pair are one program's render of one photo at one size:
# fit__base in (a) and every two_fit_* in verify_final.py from the photo source.txt names, with --long-edge 768 (its
# render()'s default, the number render() above passes); ai_layer__base in (a) and two_ai_neutral_* in verify_final.py
# from the picture ai_master.txt names, at full size (no --long-edge on either side).
PAIRS = [(f"{LANE}/new/two_{two}_neutral_{focus}.png", f"{PICS}/new/{one}.png")
         for two, one in (("fit", "fit__base"), ("ai", "ai_layer__base")) for focus in ("manual", "base")]
PAIRS += [(f"{LANE}/new/two_fit_{m}_manual.png", f"{LANE}/new/two_fit_{m}_base.png") for m in MOVES]
say("== NEW against itself: the same file, byte for byte")
unlike = 0
for a, b in PAIRS:
    gone = [os.path.basename(p) for p in (a, b) if not os.path.isfile(p)]
    same = not gone and sha(a) == sha(b)
    unlike += not same
    say(f"  {os.path.basename(a)} = {os.path.basename(b)}: "
        + ("same bytes" if same else f"NOT COMPARED, no {' and no '.join(gone)}" if gone else "DIFFERENT BYTES"))
say(f"two layers against one, and spelling against spelling: {len(PAIRS)} pairs, {len(PAIRS) - unlike} the same file, {unlike} not")

changed = [side.upper() for side in ("old", "new") if sha(PROGRAM[side]) != SHA[side]]
if changed:
    say(f"CHANGED DURING THE RUN: {', '.join(changed)} (a build replaced it): copy the program aside and run again")
good = different == 0 and unlike == 0 and p.returncode == 0 and unrendered == 0 and not changed
say(f"PICTURES_DONE {time.strftime('%F %T')} {'as claimed' if good else 'NOT AS CLAIMED'}")
sys.exit(0 if good else 1)
