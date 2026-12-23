#!/usr/bin/env bash
# v1.19.4: the three reference fits, one at a time, each started only when the machine is free for it.
# A fit's helper takes 11.5 GB of private memory for about twelve minutes. The owner's use of the machine comes
# first (2026-12-22: his game was running, with 3.7 GB available), and no build may run beside a fit. So before
# EACH leg this script waits until, on two looks a minute apart, all of these hold:
#   - no program named in GAMES is running (process names without .exe, e.g. a game the owner plays; none by default);
#   - at least NEED_MB of memory is available (free + standby);
#   - no rustc or cargo runs, the flag rel1194/BUILD_RUNNING is not set (tools/with_build_flag.sh sets it around the
#     release's own builds), and no job of the lane is in flight (a log under layers-tools/logs without its .exit).
# Then it runs that one leg through ref_legs_1194.sh, which sets rel1194/FIT_RUNNING while it runs (builds wait on
# that flag). A leg that exists and ended well is skipped, so the script can be started again after a stop.
# usage: as ref_legs_1194.sh, with the same variables:
#   RUN=<name> BASE_EXE=<old program> legs_when_free_1194.sh base
#   RUN=<name> BASE=<base run> EXE=<new program> legs_when_free_1194.sh new
# -> logs/when-free-<mode>-<RUN>.log; last line WHEN_FREE_DONE ... good N of 3; exit 0 only with 3 of 3.
set -u
L=/d/Projects/.worktrees/autoshade/rel1194/release-1194
R=/d/Projects/.worktrees/autoshade/rel1194
MODE=${1:?usage: legs_when_free_1194.sh base|new}
: "${RUN:?RUN=<name of this run> is not set}"
GAMES=${GAMES:-}
NEED_MB=${NEED_MB:-10000}
W=$L/logs/when-free-$MODE-$RUN.log
mkdir -p "$L/logs"
say() { echo "$(date '+%F %T') $*" | tee -a "$W"; }
whole() { [ "$(tail -n 1 "$1/match.log" 2>/dev/null)" = "match-exit=0" ] && [ "$(tail -n 1 "$1/apply.log" 2>/dev/null)" = "apply-exit=0" ] && [ -s "$1/render1000.png" ]; }
busy() { # prints why the machine is not free, nothing if it is
  local g a
  for g in $GAMES; do
    if tasklist //FI "IMAGENAME eq $g.exe" 2>/dev/null | grep -qi "$g"; then echo "the game $g is running"; return; fi
  done
  a=$(powershell -NoProfile -Command "(Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory).AvailableMBytes" | tr -d '\r')
  if [ "${a:-0}" -lt "$NEED_MB" ]; then echo "only ${a:-?} MB of memory available (need $NEED_MB)"; return; fi
  if tasklist 2>/dev/null | grep -qiE '^(rustc|cargo)\.exe'; then echo "a build is running"; return; fi
  if [ -f "$R/BUILD_RUNNING" ]; then echo "the flag BUILD_RUNNING is set"; return; fi
  for f in /d/Projects/.worktrees/autoshade/layers-tools/logs/*.log; do
    [ -f "$f" ] || continue
    case "$(basename "$f")" in py.log) continue;; esac
    [ -f "${f%.log}.exit" ] || { echo "the lane job $(basename "$f" .log) is in flight"; return; }
  done
}
good=0
for t in 85 65 100; do
  D=$L/legs/$RUN/ref-raw-$t
  if [ -e "$D" ]; then
    if whole "$D"; then say "leg $t: already there and whole, skipped"; good=$((good + 1)); continue; fi
    say "leg $t: $D exists and did not end well; a leg is never overwritten, start again under another RUN"; break
  fi
  n=0; ok=0; last=""
  while [ $ok -lt 2 ]; do
    why=$(busy)
    if [ -z "$why" ]; then ok=$((ok + 1)); else
      ok=0
      if [ "$why" != "$last" ] || [ $((n % 15)) = 0 ]; then say "leg $t waits: $why"; fi
      last=$why; n=$((n + 1))
    fi
    [ $ok -ge 2 ] || sleep 60
  done
  say "leg $t starts"
  bash "$L/ref_legs_1194.sh" "$MODE" "$t" >> "$W" 2>&1; rc=$?
  if [ $rc = 0 ]; then good=$((good + 1)); say "leg $t ended well"; else say "leg $t ended with $rc (see logs/legs-$MODE-$RUN.log)"; fi
done
say "WHEN_FREE_DONE mode $MODE run $RUN good $good of 3"
[ $good = 3 ]
