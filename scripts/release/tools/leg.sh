#!/usr/bin/env bash
# rel1190/release-1190 (copied from rel1185/tools/leg.sh; the lane folder and the tree of the sidecar scripts changed - the workshop branch before its merge - and nothing else): one zoned reverse fit per spec with a given program, then the recipe rendered at the size the
# validation round of v1.18.0 read (legs/V17 in the rel1180 lane), so the two can be compared byte for byte.
# From rel1180/tools/leg.sh, with these differences: the sidecar scripts come from the main tree (the code the
# release shipped), the fit is not nice'd and is timed, an existing leg is never overwritten, no paid key is in
# the environment, and the graphics card is not used. Run it through rel1180/tools/pinned.sh (logical
# processors 8..15). Add AUTOSHADE_FIT_SERIAL=1 in front for the one-after-the-other order.
# usage: EXE=<cli> RUN=<name> leg.sh spec...   spec = pair:start[:strength]
#        (p36..p41|ref):raw, p42:raw|master; strength 65/85/100 (default 85)
set -u
LANE=/d/Projects/.worktrees/autoshade/rel1190/release-1190
TREE=/d/Projects/.worktrees/autoshade/workshop/wire
FIX=/d/Projects/.worktrees/_fixtures/fit-calibration
MASTER="$LOCALAPPDATA/AutoShade/masters/$(ls "$LOCALAPPDATA/AutoShade/masters" | grep '\.denoise\.png$' | head -n 1)"
export AUTOSHADE_FIT_CALIBRATION_DIR="$(cygpath -w "$FIX")"
export AUTOSHADE_WEIGHTS_DIR='D:\Models\autoshade'
export TEMP="$(cygpath -w "$LANE/tmp")" TMP="$(cygpath -w "$LANE/tmp")"
export CUDA_VISIBLE_DEVICES=-1 AUTOSHADE_FIT_TRACE=1
unset OPENAI_API_KEY ANTHROPIC_API_KEY AUTOSHADE_ANALYSIS_API_KEY VENICE_API_KEY
for s in SEGMENT EMBED DESCRIBE CORRESPOND DENOISE DEPTH FACE; do
  export "AUTOSHADE_${s}_SCRIPT=$(cygpath -w "$TREE/python/$(echo "$s" | tr 'A-Z' 'a-z').py")"
done
export AUTOSHADE_DENOISE_RAW_SCRIPT="$(cygpath -w "$TREE/python/denoise_raw.py")"
room() { powershell -NoProfile -Command "\$m = Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory; [math]::Round((\$m.CommitLimit - \$m.CommittedBytes)/1MB)" | tr -d '\r'; }
"$EXE" --version | tr -d '\r'
for spec in "$@"; do
  IFS=: read -r p start t <<< "$spec"; t=${t:-85}
  st="0.$t"; [ "$t" = 100 ] && st="1.0"
  D=$LANE/legs/$RUN/$p-$start-$t
  if [ -e "$D" ]; then echo "refused: $D exists (a leg is never overwritten; pick another RUN)"; continue; fi
  r=$(room); if [ "$r" -lt 8000 ]; then echo "refused: $p under 8000 MB of commit room ($r MB)"; continue; fi
  mkdir -p "$D/data" "$D/out"
  export AUTOSHADE_DATA_DIR="$(cygpath -w "$D/data")"
  case $p in
    ref) src=$FIX/source.arw; tgt=$FIX/target.jpg; neg=();;
    p42) tgt=$FIX/p42-target.png; if [ "$start" = master ]; then src=$MASTER; neg=(--negative "$FIX/p42.arw"); else src=$FIX/p42.arw; neg=(); fi;;
    *) src=$FIX/$p.arw; tgt=$FIX/$p-target.jpg; neg=();;
  esac
  t0=$(date +%s); echo "start $p $start $t $(date '+%F %T') (commit room $r MB)"
  ( cd "$D/out" && "$EXE" match --zoned --strength "$st" "${neg[@]}" -o "$D/out/matched.json" "$src" "$tgt" > "$D/match.log" 2>&1; echo "match-exit=$?" >> "$D/match.log" )
  t1=$(date +%s)
  DEV="$(ls -d "$D"/data/develops/*/ | head -n 1)"
  edge=1000; [ $p = p42 ] && edge=1536
  ( cd "$DEV" && "$EXE" apply "$src" recipe.json --long-edge $edge --out "$D/render$edge.png" > "$D/apply.log" 2>&1; echo "apply-exit=$?" >> "$D/apply.log" )
  echo "== $p $start $t: fit $((t1 - t0)) s | $(grep -m1 -o 'look error [0-9.]* → [0-9.]*' "$D/match.log") | $(tail -n1 "$D/match.log") $(tail -n1 "$D/apply.log") | $(date '+%T')" | tee "$D/time.txt"
done
echo all-done
