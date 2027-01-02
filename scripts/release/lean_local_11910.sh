#!/usr/bin/env bash
# v1.19.10: the lean local checks on the code commit in the repository's own tree (the v1.19.6 way): the contract
# programs, clippy on both feature sets, the changed library modules and the command line's match tests with the
# calibration photos read, and the document checks. The online run on the same commit is the whole battery.
# usage: WANT=<code commit> lean_local_11910.sh <step>...   (contract clippy calib docs)
set -u
S=/d/Projects/.worktrees/autoshade/rel11910/release-11910
O=$S/local; SUM=$O/summary.log
mkdir -p "$O/data"
cd /d/Projects/autoshade || exit 2
[ -n "${WANT:-}" ] || { echo "STOPPED: WANT is not set"; exit 4; }
if [ "$(git rev-parse HEAD)" != "$(git rev-parse --verify --quiet "$WANT^{commit}")" ] || [ -n "$(git status --porcelain)" ]; then
  echo "STOPPED: the tree is not $WANT clean"; exit 4
fi
unset CARGO_TARGET_DIR AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
export AUTOSHADE_DATA_DIR="$(cygpath -w "$O/data")"
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY -u GEMINI_API_KEY nice -n 10 bash $S/tools/pinned.sh"
say() { echo "$(date +%H:%M:%S) $*" >> "$SUM"; }
res() { echo "$(grep -aE '^test result' "$1" | tr -d '\r' | tr '\n' ' ') $(tail -n 1 "$1") red:[$(grep -aE '^test .* FAILED' "$1" | tr -d '\r' | tr '\n' ';')]"; }
room() {
  local ok=0 a
  while [ $ok -lt 2 ]; do
    a=$(powershell -NoProfile -Command "(Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory).AvailableMBytes" | tr -d '\r')
    if [ "${a:-0}" -ge 4000 ]; then ok=$((ok + 1)); else ok=0; say "$1 waits: ${a:-?} MB available"; fi
    [ $ok -ge 2 ] || sleep 20
  done
}
for STEP in "$@"; do
  case "$STEP" in contract|clippy|calib) room "$STEP" ;; esac
  say "BEGIN $STEP head $(git rev-parse --short HEAD)"
  case "$STEP" in
    contract)
      $RUN cargo test --offline -j 2 --test repro_deleted_version_resurrection --test repro_version_names_follow_their_number --test pair_cli_json -- a_ the_ pair_cli_json --test-threads 4 > "$O/contract.log" 2>&1; echo "EXIT=$?" >> "$O/contract.log"
      say "contract: $(res "$O/contract.log")" ;;
    clippy)
      $RUN cargo clippy --offline -j 2 --all-targets -- -D warnings > "$O/clippyA.log" 2>&1; echo "EXIT=$?" >> "$O/clippyA.log"
      $RUN cargo clippy --offline -j 2 --features gui --all-targets -- -D warnings > "$O/clippyB.log" 2>&1; echo "EXIT=$?" >> "$O/clippyB.log"
      say "clippy: default=$(grep -acE '^(warning|error)' "$O/clippyA.log") $(tail -n 1 "$O/clippyA.log") gui=$(grep -acE '^(warning|error)' "$O/clippyB.log") $(tail -n 1 "$O/clippyB.log")" ;;
    calib)
      export AUTOSHADE_FIT_CALIBRATION_DIR='D:/Projects/autoshade/fixtures/fit-calibration'
      # shellcheck disable=SC2086
      $RUN cargo test --offline -j 2 --lib -- ${CALIB_LIB:-pipeline:: custom:: workshop::} --test-threads 4 --nocapture > "$O/calib.log" 2>&1; echo "EXIT=$?" >> "$O/calib.log"
      say "calib lib: $(res "$O/calib.log")"
      $RUN cargo test --offline -j 2 --bin autoshade -- tests:: --test-threads 4 --nocapture > "$O/calib-cli.log" 2>&1; echo "EXIT=$?" >> "$O/calib-cli.log"
      say "calib cli: $(res "$O/calib-cli.log")"
      unset AUTOSHADE_FIT_CALIBRATION_DIR ;;
    gui)
      room gui
      $RUN cargo test --offline -j 2 --features gui --bin autoshade-gui -- tests:: --test-threads 4 > "$O/gui.log" 2>&1; echo "EXIT=$?" >> "$O/gui.log"
      say "gui: $(res "$O/gui.log")" ;;
    docs)
      for c in "scripts/check_docs.py" "scripts/check_doc_drift.py" "scripts/audit_i18n.py"; do
        python -X utf8 "$c" > "$O/$(basename "$c" .py).log" 2>&1; say "$c exit=$? $(tail -n 1 "$O/$(basename "$c" .py).log" | tr -d '\r')"
      done ;;
    *) say "unknown step $STEP" ;;
  esac
done
say "ALL_DONE $*"
