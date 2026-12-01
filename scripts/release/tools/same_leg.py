# -*- coding: utf-8 -*-
"""rel1181: is one leg's result the result of another leg, byte for byte?

Compares two leg folders (tools/leg.sh; the v1.18.0 validation round's legs/V17/<leg> has the same layout):
the develop folder's files (recipe.json, the mask rasters), out/matched.json and the render at the reading
size. Files are compared by SHA-256. Where a JSON file differs, it is compared again with every "rationale"
string and "notes" list taken out, and the paths of the values that still differ are printed - so a build that
only words its notes differently is told apart from one that fits differently.

No photograph's name is printed: files are named by their extension and order.
usage: same_leg.py <leg A> <leg B>        exit 0 = byte-identical, 1 = identical but for the wording, 2 = differs"""
import hashlib
import json
import os
import re
import sys

WORDING = ("rationale", "notes")


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def develop_of(leg):
    root = os.path.join(leg, "data", "develops")
    subs = sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d)))
    return os.path.join(root, subs[0])


def files_of(folder):
    out = {}
    for base, _dirs, names in os.walk(folder):
        for name in names:
            full = os.path.join(base, name)
            out[os.path.relpath(full, folder).replace(os.sep, "/")] = full
    return out


def unworded(value):
    if isinstance(value, dict):
        return {k: unworded(v) for k, v in value.items() if k not in WORDING}
    if isinstance(value, list):
        return [unworded(v) for v in value]
    return value


def unrooted(value):
    """A leg's own folder taken out of the paths a JSON file names (a mask raster's absolute path)."""
    if isinstance(value, dict):
        return {k: unrooted(v) for k, v in value.items()}
    if isinstance(value, list):
        return [unrooted(v) for v in value]
    if isinstance(value, str):
        return re.sub(r"^.*?[\\/]data[\\/]develops[\\/]", "develops/", value).replace(chr(92), "/")
    return value


def only_the_writer_differs(a, b):
    """Two sidecars that differ in nothing but the line naming the program build that wrote them."""
    la, lb = (open(p, encoding="utf-8", errors="replace").read().splitlines() for p in (a, b))
    if len(la) != len(lb):
        return False
    differing_lines = [x for x, y in zip(la, lb) if x != y]
    return bool(differing_lines) and all(x.lstrip().startswith("asr:Writer") for x in differing_lines)


def differing(a, b, path=""):
    if type(a) is not type(b):
        return [path or "/"]
    if isinstance(a, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append(path + "/" + k)
            else:
                out.extend(differing(a[k], b[k], path + "/" + k))
        return out
    if isinstance(a, list):
        if len(a) != len(b):
            return [path + "[length %d vs %d]" % (len(a), len(b))]
        out = []
        for i, (x, y) in enumerate(zip(a, b)):
            out.extend(differing(x, y, "%s[%d]" % (path, i)))
        return out
    return [] if a == b else [path]


def compare(label, a, b):
    """0 identical, 1 wording only, 2 differs."""
    if sha(a) == sha(b):
        print("  same      %s (%d B)" % (label, os.path.getsize(a)))
        return 0
    if a.endswith(".xmp") and only_the_writer_differs(a, b):
        print("  stamp     %s (only the line naming the build that wrote it differs)" % label)
        return 1
    if a.endswith(".json"):
        ja, jb = (json.load(open(p, encoding="utf-8")) for p in (a, b))
        if not differing(unrooted(ja), unrooted(jb)):
            print("  folder    %s (only the leg's own folder in the paths differs)" % label)
            return 1
        paths = differing(unworded(unrooted(ja)), unworded(unrooted(jb)))
        if not paths:
            print("  wording   %s (only the notes' text differs)" % label)
            return 1
        print("  DIFFERS   %s: %d values, first %s" % (label, len(paths), ", ".join(paths[:6])))
        return 2
    print("  DIFFERS   %s (%d B vs %d B)" % (label, os.path.getsize(a), os.path.getsize(b)))
    return 2


def main():
    leg_a, leg_b = sys.argv[1], sys.argv[2]
    worst = 0
    fa, fb = files_of(develop_of(leg_a)), files_of(develop_of(leg_b))
    kinds = {}
    for rel in sorted(set(fa) | set(fb)):
        ext = os.path.splitext(rel)[1] or "file"
        kinds[ext] = kinds.get(ext, 0) + 1
        label = "develop %s #%d" % (ext, kinds[ext]) if os.path.basename(rel) != "recipe.json" else "develop recipe.json"
        if rel not in fa or rel not in fb:
            print("  DIFFERS   %s is in one leg only" % label)
            worst = 2
            continue
        worst = max(worst, compare(label, fa[rel], fb[rel]))
    for rel in ("out/matched.json",):
        worst = max(worst, compare(rel, os.path.join(leg_a, rel), os.path.join(leg_b, rel)))
    renders = sorted(n for n in os.listdir(leg_a) if n.startswith("render") and n.endswith(".png"))
    for name in renders:
        worst = max(worst, compare(name, os.path.join(leg_a, name), os.path.join(leg_b, name)))
    print(("byte-identical", "identical: the recipe, the masks and the render byte for byte; only what is listed differs", "DIFFERENT")[worst])
    sys.exit(worst)


main()
