#!/usr/bin/env bash
# v1.19.0 (2026-11-30, from rel1185/tools/ref_legs.sh): the reference pair fitted again by this release's
# command-line program (the Workshop branch's trial build) at 0.85, 0.65 and 1.0, one after another, on logical
# processors 8..15 and without the graphics card (tools/leg.sh), then each compared byte for byte with the same
# fit kept from v1.18.5 (rel1185/legs/F1). No shared lock (the owner's rule of 2026-11-30: AS runs in parallel).
# usage: ref_legs_1190.sh      -> release-1190/legs/F1/ref-raw-{85,65,100}, release-1190/logs/legs-ref.log
L=/d/Projects/.worktrees/autoshade/rel1190/release-1190
V=/d/Projects/.worktrees/autoshade/rel1185/legs/F1
EXE=/d/Projects/.worktrees/autoshade/workshop/wire/target-lane-trial/release/autoshade.exe
LOG=$L/logs/legs-ref.log
echo "begin $(date '+%F %T') exe sha256 $(sha256sum "$EXE" | cut -c1-16) built $(date -r "$EXE" '+%F %T')" > "$LOG"
EXE="$EXE" RUN=F1 nice -n 10 bash "$L/tools/pinned.sh" bash "$L/tools/leg.sh" ref:raw:85 ref:raw:65 ref:raw:100 >> "$LOG" 2>&1
for t in 85 65 100; do
  echo "=== ref-raw-$t against v1.18.5's" >> "$LOG"
  python -X utf8 "$L/tools/same_leg.py" "$L/legs/F1/ref-raw-$t" "$V/ref-raw-$t" >> "$LOG" 2>&1
  echo "same-exit=$?" >> "$LOG"
  echo "fit time: this build $(cut -d'|' -f1 "$L/legs/F1/ref-raw-$t/time.txt" 2>/dev/null) ; v1.18.5 $(cut -d'|' -f1 "$V/ref-raw-$t/time.txt" 2>/dev/null)" >> "$LOG"
done
echo "LEGS_DONE $(date '+%F %T')" >> "$LOG"
