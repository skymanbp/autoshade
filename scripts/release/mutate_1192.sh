#!/usr/bin/env bash
# v1.19.2: break the rules this release adds (mutate_1192.py), round by round, run the tests that guard them,
# restore after every round. Library rounds L1..L3 (`--lib`), window rounds GA, GB (`--features gui --bin`).
# usage: mutate_1192.sh [rounds...]   (default: BL L1 L2 L3 BG GA GB; BL/BG = the clean baseline)
R=/d/Projects/.worktrees/autoshade/rel1192
O=$R/release-1192/local; PY="python -X utf8 $R/release-1192/mutate_1192.py"
cd "$R/mut" || exit 2
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1192\mut-target'
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1192\release-1192\local\data-mut'
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
mkdir -p "$O/data-mut"
trap '$PY restore >> "$O/mut-summary.log" 2>&1' EXIT
ROUNDS=${*:-BL L1 L2 L3 BG GA GB}
for r in $ROUNDS; do
  log="$O/mut-$r.log"; tests="$O/mut-$r-tests.log"
  $PY apply "$r" > "$log" 2>&1 || { echo "MUT_${r}_DONE apply failed" >> "$log"; exit 3; }
  case $r in
    L*|BL) kind=(--lib) ;;
    G*|BG) kind=(--features gui --bin autoshade-gui) ;;
  esac
  # shellcheck disable=SC2046
  env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 \
    cargo test --offline -j 2 "${kind[@]}" -- $($PY names "$r") --test-threads 2 > "$tests" 2>&1
  echo "EXIT=$?" >> "$tests"
  $PY restore >> "$log" 2>&1 || { echo "MUT_${r}_DONE restore failed" >> "$log"; exit 4; }
  $PY expect "$r" "$tests" >> "$log" 2>&1
  grep -aE "^test result|^error|^EXIT" "$tests" | tr -d '\r' >> "$log"
  echo "MUT_${r}_DONE" >> "$log"
  cat "$log" >> "$O/mut-summary.log"
done
echo "MUT_ALL_DONE" >> "$O/mut-summary.log"
