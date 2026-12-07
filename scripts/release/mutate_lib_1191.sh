#!/usr/bin/env bash
# v1.19.1: break the library's new rules (mutate_lib_1191.py), run the tests that guard them, restore.
R=/d/Projects/.worktrees/autoshade/rel1191
O=$R/release-1191/local; PIN=$R/release-1191/tools/pinned.sh
cd "$R/v1190" || exit 2
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1191\v1190-target'
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1191\release-1191\local\data-mut'
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
mkdir -p "$O/data-mut"
python -X utf8 $R/release-1191/mutate_lib_1191.py apply > "$O/mut-lib.log" 2>&1 || { echo "MUT_LIB_DONE apply failed" >> "$O/mut-lib.log"; exit 3; }
env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN \
  cargo test --offline -j 2 --lib -- tests_refs develop_reference_tests generative::reference --test-threads 2 > "$O/mut-lib-tests.log" 2>&1
echo "EXIT=$?" >> "$O/mut-lib-tests.log"
python -X utf8 $R/release-1191/mutate_lib_1191.py restore >> "$O/mut-lib.log" 2>&1
python -X utf8 $R/release-1191/mutate_lib_1191.py expect "$O/mut-lib-tests.log" >> "$O/mut-lib.log" 2>&1
grep -aE "^test result|^error" "$O/mut-lib-tests.log" | tr -d '\r' >> "$O/mut-lib.log"
echo "MUT_LIB_DONE" >> "$O/mut-lib.log"
