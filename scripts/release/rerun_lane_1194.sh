#!/usr/bin/env bash
# v1.19.4 (from rerun_lane_1191.sh): a local step run again in a clean copy of the code commit, for the case where
# the repository's own folder (a .env or local settings beside it) or a full machine turned the step red. It runs
# only if that happens. The commit comes from $WANT and the steps from the arguments; the steps themselves are
# local_1194.sh's, so both read one list of modules. One test thread by default: the usual cause of a red that is
# the machine's is a test refusing for free memory (the two-photo composite needs about 1.8 GB).
# usage: WANT=<code commit> rerun_lane_1194.sh <step>...          steps as in local_1194.sh
#        ONLY="<test name>..."  runs those names alone (lib, gui or cli step)       THREADS=<n>  (default 1)
# Tree: rel1194/rerun (detached), its own target folder rel1194/rerun-target (a first build from nothing).
# Output: release-1194/local-rerun/<step>.log and summary.log there; the first run's logs in local/ are kept.
set -u
R=/d/Projects/.worktrees/autoshade/rel1194
: "${WANT:?rerun_lane_1194.sh: WANT=<the code commit> is not set}"
[ $# -ge 1 ] || { echo "usage: WANT=<code commit> rerun_lane_1194.sh <step>..."; exit 2; }
full=$(git -C /d/Projects/autoshade rev-parse --verify --quiet "$WANT^{commit}") || { echo "rerun_lane STOPPED: no commit $WANT"; exit 4; }
[ -d "$R/rerun" ] || git -C /d/Projects/autoshade worktree add --detach "$R/rerun" "$full" || exit 4
[ -z "$(git -C "$R/rerun" status --porcelain)" ] || { echo "rerun_lane STOPPED: $R/rerun is not clean"; exit 4; }
git -C "$R/rerun" checkout --quiet --detach "$full" || exit 4
WANT="$full" LOCAL_TREE="$R/rerun" LOCAL_TARGET='D:\Projects\.worktrees\autoshade\rel1194\rerun-target' \
  LOCAL_OUT=local-rerun LOCAL_THREADS="${THREADS:-1}" LOCAL_ONLY="${ONLY:-}" \
  bash "$R/release-1194/local_1194.sh" "$@"
rc=$?
tail -n 6 "$R/release-1194/local-rerun/summary.log" 2>/dev/null
exit $rc
