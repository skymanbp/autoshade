#!/usr/bin/env bash
# rel1191 (from rel1185/release-1185/online_read_1185.sh): an online run's figures in one step, so the notes and the
# ledger quote what the run of the RELEASE code ran.
#   1. every job's log of the run -> ci-logs/<run>/<job>.log (`test (ubuntu-latest, 0)` -> test-ubuntu-latest-0.log);
#   2. gates_read_1191.py over them and over the Windows test program's own listing (names/lib-names-1191.txt and
#      lib-ignored-1191.txt, written by local_1191.sh names) -> names/online.json, gui-names-online-1191.txt, windows-only.txt.
# The run must have ended green; the script refuses otherwise.
# usage: online_read_1191.sh <run id>
set -u
L=/d/Projects/.worktrees/autoshade/rel1191
RUN=$1
N=$L/release-1191/names; D=$L/release-1191/ci-logs/$RUN
cd /d/Projects/autoshade || exit 1
state=$(gh run view "$RUN" -R skymanbp/autoshade --json status,conclusion,headSha --jq '"\(.status) \(.conclusion) \(.headSha[0:7])"')
echo "run $RUN: $state"
case $state in "completed success "*) ;; *) echo "refused: the run has not ended green"; exit 2;; esac
mkdir -p "$D"
gh run view "$RUN" -R skymanbp/autoshade --json jobs --jq '.jobs[] | "\(.databaseId)\t\(.name)"' | tr -d '\r' | while IFS=$'\t' read -r id name; do
  f=$(echo "$name" | sed -E 's/[(),]//g; s/ +/-/g')
  gh run view "$RUN" -R skymanbp/autoshade --job "$id" --log > "$D/$f.log" 2>/dev/null || echo "log of $name not fetched"
done
echo "logs: $(ls "$D" | wc -l)"
python -X utf8 $L/release-1191/gates_read_1191.py "$D" "$N"
