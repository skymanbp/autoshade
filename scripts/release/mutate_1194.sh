#!/usr/bin/env bash
# v1.19.4 (from mutate_1193.sh): break the rules this release adds, one stage script at a time, in a clean detached
# copy of the code commit (rel1194/mut, its own target folder rel1194/mut-target), run the tests that round aims at
# by name, note which went red, put the tree back with git checkout, and go on to the next. What the rounds are and
# which tests each aims at is mutate_1194.py's table. Library and window tests both: this release changed both.
# usage: WANT=<code commit> mutate_1194.sh [round...]
#        default: BASE (every aimed test on the clean tree, all green), then every round of the table
# Refuses to start while a stage script has no row in the table. A break whose text no longer occurs in the code is
# named in the log and counted as a failure of its round; the round's other breaks still run.
# -> local/mut-<round>.log, local/mut-<round>-{lib,gui}.log, everything in local/mut-summary.log; exit 0 only if
#    every round went as aimed. post_bump_1194.sh reads the same copy afterwards, so it is kept until then.
set -u
R=/d/Projects/.worktrees/autoshade/rel1194
O=$R/release-1194/local; PIN=$R/release-1194/tools/pinned.sh
PY="python -B -X utf8 $R/release-1194/mutate_1194.py"
: "${WANT:?mutate_1194.sh: WANT=<the code commit> is not set}"
full=$(git -C /d/Projects/autoshade rev-parse --verify --quiet "$WANT^{commit}") || { echo "mutate_1194.sh STOPPED: no commit $WANT"; exit 4; }
[ -d "$R/mut" ] || git -C /d/Projects/autoshade worktree add --detach "$R/mut" "$full" || exit 4
cd "$R/mut" || exit 2
if [ "$(git rev-parse HEAD)" != "$full" ] || [ -n "$(git status --porcelain)" ]; then
  echo "mutate_1194.sh STOPPED: $R/mut is $(git rev-parse --short HEAD) with $(git status --porcelain | grep -c .) changed files, wanted $WANT clean"; exit 4
fi
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1194\mut-target'
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1194\release-1194\local\data-mut'
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
mkdir -p "$O/data-mut"
$PY collect || exit 5
$PY table || exit 5
restore() { git checkout --quiet -- . && [ -z "$(git status --porcelain)" ]; }
# Room in memory before each build (see local_1194.sh's room): MIN_FREE_MB (default 4000) available on two looks
# 20 s apart, waited for as long as it takes, said once in the round's log.
room() {
  local ok=0 said=0 a
  while [ $ok -lt 2 ]; do
    a=$(powershell -NoProfile -Command "(Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory).AvailableMBytes" | tr -d '\r')
    if [ "${a:-0}" -ge "${MIN_FREE_MB:-4000}" ]; then ok=$((ok + 1)); else
      ok=0
      [ $said = 0 ] && echo "$(date +%T) waits: only ${a:-?} MB of memory available (a build starts at ${MIN_FREE_MB:-4000})" >> "$1"
      said=1
    fi
    [ $ok -ge 2 ] || sleep 20
  done
}
trap 'restore || echo "TREE NOT RESTORED: $R/mut" | tee -a "$O/mut-summary.log"' EXIT
ROUNDS=${*:-BASE $($PY rounds | tr -d '\r')}
echo "== $(date '+%F %T') mutation rounds on $(git rev-parse --short HEAD): $ROUNDS" >> "$O/mut-summary.log"
wrong=""
for r in $ROUNDS; do
  log="$O/mut-$r.log"; ok=1
  : > "$log"
  if [ "$r" != BASE ]; then
    $PY apply "$r" >> "$log" 2>&1; rc=$?
    case $rc in
      0) ;;
      6) ok=0 ;;                                   # some text did not apply: named in the log, the rest is run
      *) echo "MUT_${r}_DONE apply failed ($rc)" >> "$log"; cat "$log" >> "$O/mut-summary.log"
         wrong="$wrong $r"; restore || exit 4; continue ;;
    esac
    git diff --stat | tail -n 1 >> "$log"
  fi
  for k in lib gui; do
    names=$($PY names "$r" $k | tr -d '\r')
    [ -n "$names" ] || continue
    case $k in lib) kind=(--lib) ;; gui) kind=(--features gui --bin autoshade-gui) ;; esac
    tests="$O/mut-$r-$k.log"
    room "$log"
    # shellcheck disable=SC2086
    $RUN cargo test --offline -j 2 "${kind[@]}" -- $names --test-threads 2 > "$tests" 2>&1
    echo "EXIT=$?" >> "$tests"
    $PY expect "$r" $k "$tests" >> "$log" 2>&1 || ok=0
    grep -aE "^test result|^error|^EXIT" "$tests" | tr -d '\r' >> "$log"
  done
  if ! restore; then echo "MUT_${r}_DONE restore failed" >> "$log"; cat "$log" >> "$O/mut-summary.log"; exit 4; fi
  echo "MUT_${r}_DONE $([ $ok = 1 ] && echo as-aimed || echo NOT-AS-AIMED), tree restored" >> "$log"
  cat "$log" >> "$O/mut-summary.log"
  [ $ok = 1 ] || wrong="$wrong $r"
done
echo "MUT_ALL_DONE rounds not as aimed: ${wrong:-none}" | tee -a "$O/mut-summary.log"
[ -z "$wrong" ]
