#!/usr/bin/env bash
# v1.19.4: run pictures_1194.py only while the machine has memory to spare (the owner's use comes first; a render
# takes about 1.4 GB, the script about 0.5 GB). Starts with START_MB available on two looks 30 s apart and no
# reference fit running; while it runs, two looks 15 s apart under STOP_MB stop it (each of its processes by PID) and
# it waits again. pictures_1194.py goes on where it stopped: its own pictures are written as <name>.part.png first.
# verify_final.py writes straight to the final name, so a picture under manual-priority/new/ written in the last two
# minutes before a stop is removed and rendered again.
# usage: [START_MB=5000] [STOP_MB=1500] pictures_when_free_1194.sh     log: logs/pictures-run.log, last line PICTURES_EXIT=<n>
S=/d/Projects/.worktrees/autoshade/rel1194/release-1194
LANE=/d/Projects/.worktrees/autoshade/manual-priority
L=$S/logs/pictures-run.log
START_MB=${START_MB:-5000}
STOP_MB=${STOP_MB:-1500}
avail() { powershell -NoProfile -Command "(Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory).AvailableMBytes" | tr -d '\r'; }
# the job's own processes, by command line: the two scripts and the two programs they start
mine() {
  powershell -NoProfile -Command "Get-CimInstance Win32_Process | Where-Object { (\$_.Name -eq 'python.exe' -and \$_.CommandLine -match 'pictures_1194\.py|verify_final\.py') -or (\$_.Name -eq 'autoshade.exe' -and \$_.CommandLine -match 'rel1194\\\\(new-program|v1193-target)') } | ForEach-Object { \$_.ProcessId }" | tr -d '\r'
}
cd "$S" || exit 2
mkdir -p logs
while :; do
  ok=0; said=0
  while [ $ok -lt 2 ]; do
    a=$(avail)
    if [ "${a:-0}" -ge "$START_MB" ] && [ ! -f "$S/../FIT_RUNNING" ]; then ok=$((ok + 1)); else
      ok=0
      [ $said = 0 ] && echo "$(date +%T) pictures wait: ${a:-?} MB available (start at $START_MB)" >> "$L"
      said=1
    fi
    [ $ok -ge 2 ] || sleep 30
  done
  echo "$(date +%T) pictures start, $a MB available" >> "$L"
  OLD="$(cat names/cli-program-1193.txt)" NEW=D:/Projects/.worktrees/autoshade/rel1194/new-program/autoshade.exe \
    python -X utf8 pictures_1194.py D:/Projects/autoshade/src/recipe.rs >> "$L" 2>&1 &
  job=$!
  low=0
  while kill -0 $job 2>/dev/null; do
    sleep 15
    a=$(avail)
    if [ "${a:-99999}" -lt "$STOP_MB" ]; then low=$((low + 1)); else low=0; fi
    if [ $low -ge 2 ]; then
      echo "$(date +%T) pictures paused: $a MB available (stop under $STOP_MB)" >> "$L"
      for p in $(mine); do powershell -NoProfile -Command "Stop-Process -Id $p -Force -ErrorAction SilentlyContinue"; done
      break
    fi
  done
  wait $job; rc=$?
  if [ $low -ge 2 ]; then
    left=$(mine | wc -w)
    find "$LANE/new" -maxdepth 1 -name '*.png' -mmin -2 -print -delete 2>/dev/null | wc -l | sed "s/^/$(date +%T) pictures paused: still alive $left; recent two-layer pictures removed: /" >> "$L"
    continue
  fi
  echo "$(date +%T) PICTURES_EXIT=$rc" >> "$L"
  exit $rc
done
