#!/usr/bin/env bash
# v1.19.0: delete lane copies under D:\Projects\.worktrees\autoshade the one sanctioned way (edict WT02; the user's
# CLAUDE.md names it: D:/Projects/.worktrees/Claude-Code-Local/fastland/kit/go/remove_lane_copy.sh). rel1185 carried a
# local copy of the older rel1171 script; this one only hands each copy to the kit's script, with AutoShade's main tree
# as its main (the kit's default main is Claude-Code-Local's). The kit refuses a copy a process holds, one with links
# left after unlinking, and anything not at least two levels under .worktrees; it writes its own log beside the copy.
# usage: remove_lane_copy_1191.sh [--no-git-ok] <copy root>...      (one kit call per copy; stops at the first refusal)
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
