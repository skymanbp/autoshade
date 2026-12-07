#!/usr/bin/env bash
# v1.18.2: read a scoped online run — for every test / debug-asserts job, the shard's own line saying how many
# long tests it set aside, how many library tests it ran, and the library's result line (the first
# "test result:" after it). Prints one row per job and the sums per group. usage: scoped_read_1182.sh <run id>
set -u
R=skymanbp/autoshade
run=$1
out=$(dirname "$0")/ci-logs/$run
mkdir -p "$out"
gh run view "$run" -R "$R" --json jobs --jq '.jobs[] | select(.name|test("^(test|debug-asserts) ")) | "\(.databaseId)\t\(.name)"' > "$out/jobs.tsv"
while IFS=$'\t' read -r id name; do
  f="$out/$id.log"
  [ -s "$f" ] || gh api "repos/$R/actions/jobs/$id/logs" > "$f" 2>/dev/null
  python - "$f" "$name" <<'PY'
import re, sys
aside = share = ran = None
res = None
seen = False
for l in open(sys.argv[1], encoding="utf-8", errors="replace"):
    m = re.search(r"shard \d of 8: (\d+) long tests of its (\d+) set aside", l)
    if m:
        aside, share = int(m.group(1)), int(m.group(2))
    m = re.search(r"shard \d of 8: (\d+) of (\d+) library tests", l)
    if m:
        ran, seen = int(m.group(1)), True
    m = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored", l)
    if m and seen and res is None:
        res = (m.group(1), int(m.group(2)), int(m.group(3)), int(m.group(4)))
    if "no library test left to run" in l:
        res = ("none", 0, 0, 0)
print("%s\t%s\t%s\t%s\t%s" % (sys.argv[2], aside, share, ran, "\t".join(map(str, res)) if res else "?"))
PY
done < "$out/jobs.tsv" | sort > "$out/rows.tsv"
cat "$out/rows.tsv"
python - "$out/rows.tsv" <<'PY'
import collections, sys
g = collections.defaultdict(lambda: [0, 0, 0, 0, 0, 0])
for l in open(sys.argv[1], encoding="utf-8"):
    name, aside, share, ran, ok, p, f, i = l.rstrip("\n").split("\t")
    k = "debug" if name.startswith("debug") else ("macos" if "macos" in name else "linux")
    for n, v in enumerate((aside, share, ran, p, f, i)):
        g[k][n] += int(v)
    g[k].append(ok)
for k in sorted(g):
    v = g[k]
    print("%s: shards %d, set aside %d of %d, ran %d: %d passed / %d failed / %d ignored  (%s)" % (k, len(v) - 6, v[0], v[1], v[2], v[3], v[4], v[5], ",".join(sorted(set(v[6:])))))
PY
