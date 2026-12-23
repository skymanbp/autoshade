#!/usr/bin/env bash
# v1.19.4 (from remove_lane_copy_1191.sh, unchanged but for this header): delete the release's scratch copies under
# D:\Projects\.worktrees\autoshade the one sanctioned way (edict WT02; the user's CLAUDE.md names it:
# D:/Projects/.worktrees/Claude-Code-Local/fastland/kit/go/remove_lane_copy.sh). This only hands each copy to the
# kit's script, with AutoShade's main tree as its main (the kit's default main is Claude-Code-Local's). The kit
# refuses a copy a process holds, one with links left after unlinking, one with another worktree inside it, and
# anything not at least two levels under .worktrees; it writes its own log beside the copy.
# The copies of this release, in this order (a worktree inside rel1194 must go before rel1194 itself):
#   rel1194/mut, rel1194/v1193, and rel1194/rerun if it was made; the lane `layers`, once its branch is in main and
#   `mutate_1194.py collect` has been run; then, with --no-git-ok, the plain folders layers-tools, manual-priority
#   (the experiment's renders and its data folder; pictures_1194.py reads it) and rel1194.
# Run the last call from a copy of this file outside rel1194 (the one put into scripts/release/): the folder that holds
# it is the one being deleted. rel1194/store-backup, the user's develop store copied aside before the upgrade, goes
# with rel1194: not before the store was checked unchanged after the upgrade.
# A plain file is not a lane copy, and the kit refuses it (it takes a directory). Three lie beside the lanes, and the
# kit adds a log pair per removal; they go last, by name, with an ordinary rm (no -r):
#   cd /d/Projects/.worktrees/autoshade && rm -- layers-prewarm.log layers-prewarm.out layers-prewarm.sh remove_*.log remove_*.log.unlink.txt
# D:/Projects/.worktrees/autoshade/lagwatch stays: the owner still uses it.
# usage: remove_lane_copy_1194.sh [--no-git-ok] <copy root>...      (one kit call per copy; stops at the first refusal)
set -u
KIT=/d/Projects/.worktrees/Claude-Code-Local/fastland/kit/go/remove_lane_copy.sh
[ -x "$KIT" ] || { echo "REFUSED: the kit's remove_lane_copy.sh is not at $KIT"; exit 2; }
NOGIT=""
if [ "${1:-}" = --no-git-ok ]; then NOGIT=--no-git-ok; shift; fi
[ $# -ge 1 ] || { echo "usage: $0 [--no-git-ok] <copy root>..."; exit 2; }
for p in "$@"; do
  echo "== $p"
  REMOVE_LANE_COPY_MAIN=/d/Projects/autoshade bash "$KIT" $NOGIT "$p" || { rc=$?; echo "stopped at $p (kit exit $rc)"; exit $rc; }
done
