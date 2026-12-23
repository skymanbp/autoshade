#!/usr/bin/env bash
# v1.19.4: the command-line program built locally under the RELEASE profile, for the reference fits only.
# Why: the fits compare an old program with a new one byte for byte, so both must come from one compiler and one
# profile. The test-profile build that local_1194.sh and names_1193.sh leave (target/debug/autoshade.exe: opt-level
# 2 with debug assertions, incremental) is too slow for a fit: on 2026-12-22 one leg was still solving after an
# hour, where a published program needs about twenty minutes. So the fits take this build on both sides; the
# picture comparison (pictures_1194.py), which only renders, keeps the test-profile pair.
# usage: TREE=<source tree> [TARGET=<its target folder>] build_release_cli_1194.sh <label>
#   -> <target>/release/autoshade.exe, its path in names/cli-release-<label>.txt, the build in local/release-cli-<label>.log
# One build at a time and never beside a reference fit (ORDER.md); pinned to logical processors 8-15, nice 10.
set -u
R=/d/Projects/.worktrees/autoshade/rel1194
label=${1:?usage: TREE=<tree> [TARGET=<dir>] build_release_cli_1194.sh <label>}
: "${TREE:?TREE=<source tree> is not set}"
O=$R/release-1194/local; mkdir -p "$O" "$R/release-1194/names"
if [ -n "${TARGET:-}" ]; then export CARGO_TARGET_DIR="$TARGET"; else unset CARGO_TARGET_DIR; fi
cd "$TREE" || exit 2
[ -z "$(git status --porcelain)" ] || { echo "build_release_cli_1194.sh STOPPED: $TREE has changed files"; exit 4; }
log="$O/release-cli-$label.log"
echo "start $(date '+%F %T') tree $TREE at $(git rev-parse --short HEAD)" > "$log"
env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 \
  bash "$R/release-1194/tools/pinned.sh" cargo build --offline --release -j "${JOBS:-3}" --bin autoshade >> "$log" 2>&1
rc=$?; echo "end $(date '+%F %T')" >> "$log"; echo "EXIT=$rc" >> "$log"
exe="$(cygpath -m "${TARGET:-$TREE/target}")/release/autoshade.exe"
[ $rc = 0 ] && [ -f "$exe" ] || { echo "build_release_cli_1194.sh: NOT BUILT (cargo exit $rc)"; tail -n 5 "$log"; exit 1; }
export AUTOSHADE_DATA_DIR="$(cygpath -w "$R/release-1194/tmp/legs-data")"; mkdir -p "$R/release-1194/tmp/legs-data"
echo "$exe" > "$R/release-1194/names/cli-release-$label.txt"
echo "built $label: $exe | $("$exe" --version | tr -d '\r') | sha256 $(sha256sum < "$exe" | cut -c1-16) | commit $(git rev-parse --short HEAD) | $(date '+%T')" | tee -a "$O/summary.log"
