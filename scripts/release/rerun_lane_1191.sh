#!/usr/bin/env bash
# v1.19.1: the two local steps that were red in the repository's own tree for reasons of the machine, run again in
# a lane tree on the same commit (as v1.19.0's local checks ran: a tree with no .env and no local settings beside
# it). lib: the six workshop tests that refused for free memory (the composite needs about 1802 MB; 421-1585 MB
# were free while the machine was full), by their three modules. gui: every test of the desktop window.
R=/d/Projects/.worktrees/autoshade/rel1191
O=$R/release-1191/local; PIN=$R/release-1191/tools/pinned.sh; SUM=$O/summary.log
cd "$R/v1190" || exit 2
git checkout --detach b3c6b67 > "$O/lane-tree.log" 2>&1
[ "$(git rev-parse --short HEAD)" = "b3c6b67" ] && [ -z "$(git status --porcelain)" ] || { echo "rerun_lane STOPPED: lane tree is not b3c6b67 clean" >> "$SUM"; exit 4; }
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1191\v1190-target'
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1191\release-1191\local\data-lane'
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
mkdir -p "$O/data-lane"
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
free() { powershell -NoProfile -Command "[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB,1)" | tr -d '\r'; }
res() { echo "$(grep -aE '^test result' "$1" | tr -d '\r' | tr '\n' ' ') $(tail -n 1 "$1") red:[$(grep -aE '^test .* FAILED' "$1" | sed -E 's/^test ([A-Za-z_:0-9]+) .*/\1/' | tr '\n' ' ')]"; }
echo "$(date +%T) BEGIN lane gui head $(git rev-parse --short HEAD) free GB $(free)" >> "$SUM"
$RUN cargo test --offline -j 2 --features gui --bin autoshade-gui -- tests:: --test-threads 4 > "$O/gui-lane.log" 2>&1; echo "EXIT=$?" >> "$O/gui-lane.log"
echo "$(date +%T) lane gui: $(res "$O/gui-lane.log")" >> "$SUM"
echo "$(date +%T) BEGIN lane lib free GB $(free)" >> "$SUM"
$RUN cargo test --offline -j 2 --lib -- workshop::tests_multi workshop::tests_pair workshop::tests_tools --test-threads 1 > "$O/lib-lane.log" 2>&1; echo "EXIT=$?" >> "$O/lib-lane.log"
echo "$(date +%T) lane lib: $(res "$O/lib-lane.log") needs-lines:$(grep -ac 'needs about' "$O/lib-lane.log")" >> "$SUM"
echo "$(date +%T) RERUN_LANE_DONE" >> "$SUM"
