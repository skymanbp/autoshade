#!/usr/bin/env bash
# v1.19.4 (from online_read_1193.sh): the online run on the release's CODE commit read into figures in one step, so
# the notes and the ledger quote what the run of the release code ran.
#   1. every job's log of the run -> ci-logs/<run>/<job>.log (`test (ubuntu-latest, 0)` -> test-ubuntu-latest-0.log);
#   2. gates_read_1194.py over them and over the Windows test programs' own lists (names/*-1194.txt, written by
#      local_1194.sh names; names/*-1193.txt, by names_1193.sh) -> names/online.json, gui-names-online-1194.txt,
#      windows-only.txt.
# v1.19.3 changed the window only: its run set the 446 long fit and denoise tests aside, and step 2 was done by hand
# for want of a library list. This release changed the library, so the run on the code commit runs everything, the
# long tests included, both lists exist, and step 2 refuses a run that set a long test aside.
# The run must have ended green and must be a run of $WANT; the script refuses otherwise.
# usage: WANT=<code commit> online_read_1194.sh <run id>
set -u
L=/d/Projects/.worktrees/autoshade/rel1194
: "${WANT:?online_read_1194.sh: WANT=<the code commit> is not set}"
RUN=${1:?usage: WANT=<code commit> online_read_1194.sh <run id>}
N=$L/release-1194/names; D=$L/release-1194/ci-logs/$RUN
cd /d/Projects/autoshade || exit 1
full=$(git rev-parse --verify --quiet "$WANT^{commit}") || { echo "refused: no commit $WANT"; exit 2; }
state=$(gh run view "$RUN" -R skymanbp/autoshade --json status,conclusion,headSha --jq '"\(.status) \(.conclusion) \(.headSha)"' | tr -d '\r')
echo "run $RUN: $state"
case $state in "completed success "*) ;; *) echo "refused: the run has not ended green"; exit 2;; esac
[ "${state##* }" = "$full" ] || { echo "refused: the run is of ${state##* }, not of the code commit $full"; exit 2; }
for f in lib-names-1193 cli-names-1193 gui-names-1193 lib-names-1194 lib-ignored-1194 cli-names-1194 gui-names-1194; do
  [ -s "$N/$f.txt" ] || { echo "refused: names/$f.txt is missing (names_1193.sh, local_1194.sh names)"; exit 2; }
done
mkdir -p "$D"
gh run view "$RUN" -R skymanbp/autoshade --json jobs --jq '.jobs[] | "\(.databaseId)\t\(.name)"' | tr -d '\r' | while IFS=$'\t' read -r id name; do
  f=$(echo "$name" | sed -E 's/[(),]//g; s/ +/-/g')
  gh run view "$RUN" -R skymanbp/autoshade --job "$id" --log > "$D/$f.log" 2>/dev/null || echo "log of $name not fetched"
done
echo "logs: $(ls "$D"/*.log | wc -l)"
python -X utf8 "$L/release-1194/gates_read_1194.py" "$D" "$N"
