#!/usr/bin/env bash
# v1.19.0 (2026-11-30, from rel1185/release-1185/local/merged.sh): the local checks on the release CODE commit, in
# the Workshop lane's tree (D:/Projects/.worktrees/autoshade/workshop/wire, its target from wire-lane/env.sh),
# which must stand on the commit named by $WANT with nothing changed. No shared cargo lock (the owner's rule of
# 2026-11-30: AutoShade runs in parallel, heads-up messages only); pinned to logical processors 8-15, -j 2, nice
# 10, four test threads, no paid key in the environment, no graphics card. The two Lightroom folders are gone and
# are not named (their nine tests left in 9aa8686).
# usage: WANT=<short sha> local_1190.sh <step>...
#   lib       the library modules this release changed since v1.18.5, by name, and the store's three names that
#             exist on Windows only (the online runners are Linux and macOS)
#   gui       every test of the desktop window
#   cli       the command line's own tests
#   contract  the three contract test programs under tests/ (the two repro ones and pair_cli_json, new in 4a9b0d1)
#   clippy    both feature sets, test code included
#   names     the names the three Windows test programs list (and their ignored ones) -> names/*-1190.txt
#   docs      check_docs, check_doc_drift, audit_i18n, the font check, the Python suites under scripts/ and python/
#   calib     the tests that stand aside unless the calibration photos are named, for what this release touched
#             (render:: and the four that read the photos' saved recipe), as wire-lane/calib_gated.sh ran them
# Output: release-1190/local/<step>.log and one line per step in release-1190/local/summary.log.
R=/d/Projects/.worktrees/autoshade/rel1190
O=$R/release-1190/local
PIN=$R/release-1190/tools/pinned.sh
SUM="$O/summary.log"
source D:/Projects/.worktrees/autoshade/workshop/wire-lane/env.sh   # CARGO_TARGET_DIR, the lane's data dirs, cd to the tree
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1190\release-1190\local\data'
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
mkdir -p "$O" "$O/data" "$R/release-1190/names"
cd D:/Projects/.worktrees/autoshade/workshop/wire || exit 2
say() { echo "$(date +%H:%M:%S) $*" >> "$SUM"; }
free() { powershell -NoProfile -Command "[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB,1)" | tr -d '\r'; }
res() { echo "$(grep -aE '^test result' "$1" | tr -d '\r' | tr '\n' ' ') $(tail -n 1 "$1") compiles:$(grep -ac 'Compiling autoshade' "$1") errors:$(grep -acE '^error' "$1") red:[$(grep -aE '^test .* FAILED' "$1" | sed -E 's/^test ([A-Za-z_:0-9]+) .*/\1/' | tr '\n' ' ')]"; }
HEAD_NOW=$(git rev-parse --short HEAD)
# src/pair/dump.rs is the lane's own untracked file and the only change allowed.
CHANGED=$(git status --porcelain | grep -v '^?? src/pair/dump.rs$')
if [ "$HEAD_NOW" != "${WANT:-}" ] || [ -n "$CHANGED" ]; then echo "local_1190.sh STOPPED: tree is $HEAD_NOW with $(echo -n "$CHANGED" | grep -c .) changed files, wanted ${WANT:-<unset>} clean"; exit 4; fi
# The library modules this release changed since v1.18.5 (git diff --name-only v1.18.5..HEAD -- src, outside
# src/bin): checked against the tree at run time, so a module added later is not silently left out.
LIB_MODS="advisor:: config:: custom:: decode:: denoise:: describe:: eval:: fit_zoned::limits formula:: generative:: image_endpoint:: library:: pair:: paste:: pipeline:: rationale:: recipe:: render:: retouch:: serve:: store:: web:: workshop:: xmp::"
WIN_ONLY="store::tests::a_clear_marker_that_cannot_be_consumed_fails_the_resolution store::tests::network_and_device_paths_are_refused_lexically store::tests::one_file_spelled_two_ways_is_one_develop_key"
for m in $(git diff --name-only v1.18.5..HEAD -- src | grep -v '^src/bin/' | grep -v '^src/\(main\|cli_[a-z]*\|lib\|tests\)\.rs$' | sed -E 's#^src/##; s#\.rs$##; s#/.*##' | sort -u); do
  case " $LIB_MODS " in *" $m::"*|*" $m::"[a-z]*) ;; *) echo "local_1190.sh STOPPED: module $m changed since v1.18.5 and is not in LIB_MODS"; exit 5;; esac
done
for STEP in "$@"; do
  say "BEGIN $STEP head $HEAD_NOW free GB $(free)"
  case "$STEP" in
    lib)
      $RUN cargo test --offline -j 2 --lib -- $LIB_MODS $WIN_ONLY --test-threads 4 > "$O/lib.log" 2>&1; echo "EXIT=$?" >> "$O/lib.log"
      say "lib: $(res "$O/lib.log")" ;;
    gui)
      $RUN cargo test --offline -j 2 --features gui --bin autoshade-gui -- tests:: --test-threads 4 > "$O/gui.log" 2>&1; echo "EXIT=$?" >> "$O/gui.log"
      say "gui: $(res "$O/gui.log")" ;;
    cli)
      $RUN cargo test --offline -j 2 --bin autoshade -- tests:: --test-threads 4 > "$O/cli.log" 2>&1; echo "EXIT=$?" >> "$O/cli.log"
      say "cli: $(res "$O/cli.log")" ;;
    contract)
      $RUN cargo test --offline -j 2 --test repro_deleted_version_resurrection --test repro_version_names_follow_their_number --test pair_cli_json -- a_ the_ pair_cli_json --test-threads 4 > "$O/contract.log" 2>&1; echo "EXIT=$?" >> "$O/contract.log"
      say "contract: $(res "$O/contract.log")" ;;
    clippy)
      $RUN cargo clippy --offline -j 2 --all-targets -- -D warnings > "$O/clippyA.log" 2>&1; echo "EXIT=$?" >> "$O/clippyA.log"
      $RUN cargo clippy --offline -j 2 --features gui --all-targets -- -D warnings > "$O/clippyB.log" 2>&1; echo "EXIT=$?" >> "$O/clippyB.log"
      say "clippy warnings/errors: default=$(grep -acE '^(warning|error)' "$O/clippyA.log") $(tail -n 1 "$O/clippyA.log") gui=$(grep -acE '^(warning|error)' "$O/clippyB.log") $(tail -n 1 "$O/clippyB.log")" ;;
    names)
      # The test programs are the ones the lib, cli and gui steps just ran: each log names its program.
      N=$R/release-1190/names
      for k in lib cli gui; do
        exe=$(grep -aoE 'Running unittests [^ ]+ \(([^)]+)\)' "$O/$k.log" | sed -E 's/.*\(([^)]+)\)/\1/' | tr '\\' '/' | tail -n 1)
        if [ -z "$exe" ] || [ ! -f "$exe" ]; then say "names $k: NOT BUILT (no test program named in $k.log)"; continue; fi
        "$exe" --list 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-names-1190.txt"
        "$exe" --list --ignored 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-ignored-1190.txt"
        say "names $k: $(wc -l < "$N/$k-names-1190.txt") listed, $(wc -l < "$N/$k-ignored-1190.txt") ignored ($(basename "$exe"))"
      done ;;
    docs)
      export AUTOSHADE_CENSUS_ROOT='D:\Photography\Raw'
      python -X utf8 scripts/check_docs.py > "$O/py-check_docs.log" 2>&1; echo "check_docs rc=$?" >> "$O/py-check_docs.log"
      python -X utf8 scripts/check_doc_drift.py > "$O/docdrift.log" 2>&1; echo "doc_drift rc=$?" >> "$O/docdrift.log"
      python -X utf8 scripts/audit_i18n.py > "$O/i18n.log" 2>&1; echo "i18n rc=$?" >> "$O/i18n.log"
      python -X utf8 scripts/subset_gui_fonts.py --check > "$O/fonts.log" 2>&1; echo "fonts rc=$?" >> "$O/fonts.log"
      CUDA_VISIBLE_DEVICES= python -W error::RuntimeWarning -m unittest discover -s scripts -p 'test_*.py' > "$O/py.log" 2>&1; echo "python(scripts) rc=$?" >> "$O/py.log"
      # python/ changed since v1.18.5 (the models folder: _weights.py and every sidecar's weights line), so its
      # suite runs too: CPU, the real weights in the models folder
      ( cd python && CUDA_VISIBLE_DEVICES= AUTOSHADE_WEIGHTS_DIR='D:\Models\autoshade' python -W error::RuntimeWarning -m unittest discover -s . -p 'test_*.py' ) > "$O/pyside.log" 2>&1; echo "python(python) rc=$?" >> "$O/pyside.log"
      for f in py-check_docs docdrift i18n fonts py pyside; do
        say "docs $f: $(grep -ah ' rc=\|^Ran \|^OK\|^FAILED\|claims:\|finding\|check OK\|keys' "$O/$f.log" | tr -d '\r' | tr '\n' ' ' | cut -c1-300)"
      done ;;
    calib)
      ( export AUTOSHADE_FIT_CALIBRATION_DIR='D:\Projects\.worktrees\_fixtures\fit-calibration' \
               AUTOSHADE_WEIGHTS_DIR='D:\Models\autoshade' \
               AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1190\release-1190\local\calib-data'
        echo "start $(date +%T) head $HEAD_NOW, changed files $(echo -n "$CHANGED" | grep -c .)" > "$O/calib.log"
        $RUN cargo test --offline -j 2 --lib -- render:: fit_zoned::self_consistency \
          confidence_separates_calibration_recipes_by_evidence_spend \
          calibration_strong_r2c0_survives_derivation_and_changed_sky_does_not \
          local_quality_gate_passes_every_accepted_fixture_zone \
          --nocapture --test-threads 4 >> "$O/calib.log" 2>&1
        echo "EXIT=$? $(date +%T)" >> "$O/calib.log"; echo "CALIB_DONE" >> "$O/calib.log" )
      say "calib: $(res "$O/calib.log")" ;;
    *) say "unknown step $STEP"; echo "EXIT=9" >> "$SUM" ;;
  esac
  say "END $STEP"
done
say "ALL_DONE $* head $HEAD_NOW red=$(grep -ac 'FAILED\|EXIT=[1-9]\|rc=[1-9]\|NOT BUILT' "$SUM")"
