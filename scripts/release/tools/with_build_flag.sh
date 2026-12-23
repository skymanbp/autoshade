#!/usr/bin/env bash
# v1.19.4: run one of the release's building steps with the flag rel1194/BUILD_RUNNING set, after any running
# reference fit has ended (the flag rel1194/FIT_RUNNING). legs_when_free_1194.sh starts no fit while the flag
# stands, so a fit's 11.5 GB helper and a compiler never meet. usage: with_build_flag.sh <command...>
R=/d/Projects/.worktrees/autoshade/rel1194
n=0
while [ -f "$R/FIT_RUNNING" ]; do
  [ $n = 0 ] && echo "with_build_flag.sh: waiting since $(date '+%F %T'), a reference fit is running"
  n=1; sleep 20
done
touch "$R/BUILD_RUNNING"; trap 'rm -f "$R/BUILD_RUNNING"' EXIT
"$@"
