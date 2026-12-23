#!/usr/bin/env bash
# v1.19.4 (from local_1193.sh): the local checks on the release CODE commit, in the repository's own tree
# (D:/Projects/autoshade, its own target folder), after branch `layers` was fast-forwarded into main. The tree must
# stand on the commit named by $WANT with nothing changed. This release changed the library (a recipe's second
# develop layer, and the renderer that draws it), the desktop window and the documents, so all eight steps are run.
# No shared cargo lock (the owner's rule of 2026-11-30: AutoShade runs in parallel, heads-up messages only); pinned
# to logical processors 8-15, -j 2, nice 10, four test threads, no paid key in the environment, no graphics card.
# One step at a time, in the order given; nothing else that compiles, and no reference fit, may run beside it
# (a library test compile takes about 3.6 GB, a reference fit's helper 11.5 GB of private memory).
# WANT is the tip of main right after the fast-forward and push, program and documents together: the commit the online
# run is made on. main stays there until the documents' count step (ORDER.md).
# usage: WANT=<code commit> local_1194.sh <step>...
#   lib       the library modules this release changed since v1.19.3, by name (workshop:: has tests that refuse
#             under about 1.8 GB of free memory: such a red is the machine's, see rerun_lane_1194.sh)
#   gui       every test of the desktop window
#   cli       the command line's own tests
#   contract  the three contract test programs under tests/ (pair_cli_json also builds the command-line program,
#             target/debug/autoshade.exe: the NEW side of the old-against-new picture comparison)
#   clippy    both feature sets, test code included
#   names     the names the three Windows test programs list (and their ignored ones) -> names/*-1194.txt
#             (needs the lib, gui and cli steps' logs)
#   docs      check_docs, check_doc_drift, audit_i18n, the font check, the Python suite under scripts/
#   calib     the lib step's list (LIB_MODS) again with the calibration photos' folder set, and four names of the
#             fit's -> calib.log; then the command line's own tests again with it set -> calib-cli.log. The lib and
#             cli steps leave AUTOSHADE_FIT_CALIBRATION_DIR unset, and there a test that needs the photos (in render,
#             pipeline, segment, xmp, store and the command line) returns early and reads `ok` like any other: no skip
#             line reaches their logs. So a green lib or cli step says nothing about those tests; this step does.
#             It is refused before any step of the call starts if a file those tests read is missing (CALIB_FILES).
#             segment's one starts the Python segmenter on the processor; if a workshop:: test then refuses for free
#             memory, run that name again alone.
# Output: release-1194/local/<step>.log and one line per step in release-1194/local/summary.log. The `red=` of the
# ALL_DONE line counts the whole summary.log, earlier calls included.
# For rerun_lane_1194.sh (not needed by hand): LOCAL_TREE, LOCAL_TARGET, LOCAL_OUT, LOCAL_THREADS name another
# tree, target folder, output folder and thread count; LOCAL_ONLY="<test name>..." runs those names alone in the
# lib, gui or cli step, into <step>-only.log, so the step's full log is kept.
R=/d/Projects/.worktrees/autoshade/rel1194
OUT=${LOCAL_OUT:-local}
O=$R/release-1194/$OUT
PIN=$R/release-1194/tools/pinned.sh
SUM="$O/summary.log"
THREADS=${LOCAL_THREADS:-4}
ONLY=${LOCAL_ONLY:-}
if [ -n "${LOCAL_TARGET:-}" ]; then export CARGO_TARGET_DIR="$LOCAL_TARGET"; else unset CARGO_TARGET_DIR; fi
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
export AUTOSHADE_DATA_DIR="D:\\Projects\\.worktrees\\autoshade\\rel1194\\release-1194\\$OUT\\data"
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
[ -n "${WANT:-}" ] || { echo "local_1194.sh STOPPED: WANT=<the release's code commit> is not set"; exit 4; }
[ $# -ge 1 ] || { echo "usage: WANT=<code commit> local_1194.sh <step>...   (lib gui cli contract clippy names docs calib)"; exit 2; }
mkdir -p "$O" "$O/data" "$O/calib-data" "$R/release-1194/names"
cd "${LOCAL_TREE:-D:/Projects/autoshade}" || exit 2
say() { echo "$(date +%H:%M:%S) $*" >> "$SUM"; }
free() { powershell -NoProfile -Command "[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB,1)" | tr -d '\r'; }
res() { echo "$(grep -aE '^test result' "$1" | tr -d '\r' | tr '\n' ' ') $(tail -n 1 "$1") compiles:$(grep -ac 'Compiling autoshade' "$1") errors:$(grep -acE '^error' "$1") red:[$(grep -aE '^test .* FAILED' "$1" | sed -E 's/^test ([A-Za-z_:0-9]+) .*/\1/' | tr '\n' ' ')]"; }
HEAD_NOW=$(git rev-parse --short HEAD)
CHANGED=$(git status --porcelain)
if [ "$(git rev-parse HEAD)" != "$(git rev-parse --verify --quiet "$WANT^{commit}")" ] || [ -n "$CHANGED" ]; then
  echo "local_1194.sh STOPPED: tree is $HEAD_NOW with $(echo -n "$CHANGED" | grep -c .) changed files, wanted $WANT clean"; exit 4
fi
# The library modules this release changed since v1.19.3 (git diff --name-only v1.19.3..HEAD -- src, outside
# src/bin): checked against the tree at run time, so a module added later is not silently left out.
# fit_zoned is there by three test names and not as a module: its long toy fits take hours and run online on the
# code commit, and what changed in it is only which mask rasters are deleted when a candidate loses
# (detail.rs, entry.rs, regions.rs now ask both layers of the kept recipe). The three are the release rule itself
# (entry.rs), the detail stage's restore-and-release (detail.rs), and the test that runs the semantic regions'
# release loop (regions.rs; it does not assert on the released files). Two more were added with the change itself
# (2026-12-22): the detail stage and the region sweep each leave the raster of a NESTED layer alone (detail/tests.rs,
# tests.rs), which is what the two changed lines of detail.rs and regions.rs are for.
LIB_MODS="advisor:: face:: library:: paste:: pipeline:: recipe:: render:: segment:: serve:: store:: workshop:: xmp:: fit_zoned::tests::release_unselected_rasters_keeps_exactly_what_the_kept_recipe_references fit_zoned::detail::tests::the_detail_stage_restores_a_released_raster_only_when_it_ships fit_zoned::tests::semantic_regions_select_independent_modes_and_worst_confidence fit_zoned::detail::tests::the_detail_stage_leaves_the_raster_of_a_nested_layer fit_zoned::tests::a_region_sweep_leaves_the_raster_of_a_nested_layer"
for m in $(git diff --name-only v1.19.3..HEAD -- src | grep -v '^src/bin/' | grep -v '^src/\(main\|cli_[a-z]*\|lib\|tests\)\.rs$' | sed -E 's#^src/##; s#\.rs$##; s#/.*##; s#^fixtures$#recipe#' | sort -u); do
  case " $LIB_MODS " in *" $m::"*) ;; *) echo "local_1194.sh STOPPED: module $m changed since v1.19.3 and is not in LIB_MODS"; exit 5;; esac
done
# ... and because fit_zoned passes that check on three names only, the files changed in it must be the ones the
# names answer for. Anything else there needs its own tests named in LIB_MODS first.
for f in $(git diff --name-only v1.19.3..HEAD -- src/fit_zoned.rs src/fit_zoned); do
  case "$f" in
    src/fit_zoned/detail.rs|src/fit_zoned/detail/tests.rs|src/fit_zoned/entry.rs|src/fit_zoned/regions.rs|src/fit_zoned/tests.rs) ;;
    *) echo "local_1194.sh STOPPED: $f changed since v1.19.3 and no test named in LIB_MODS answers for it"; exit 5;;
  esac
done
# The calibration folder and the files the tests of the calib step read in it (branch layers, 2026-12-22):
# calibration_corpus (src/fit/look.rs) wants the first four or answers None; source.arw is read by pipeline, the
# command line and fit_zoned::self_consistency, p36 by xmp, p38 and p39 by render's canvas_start, p36..p42 by its
# as_shot, tint/ by its local_effects_and_hsl. A missing one makes its test return early and read `ok`.
CALIB=D:/Projects/autoshade/fixtures/fit-calibration
CALIB_FILES="neutral.jpg target.jpg fitted.recipe.json sky-mask.png source.arw p36.arw p37.arw p38.arw p39.arw p40.arw p41.arw p42.arw
  tint/p39-flat.jpg tint/p39-tint-073.jpg tint/p39-tint-035.jpg tint/acr-none.jpg tint/acr-hue000.jpg tint/acr-hue060.jpg
  tint/acr-hue120.jpg tint/acr-hue180.jpg tint/acr-hue240.jpg tint/acr-hue300.jpg tint/acr-sat025.jpg tint/acr-sat100.jpg"
case " $* " in *" calib "*)
  [ -d "$CALIB" ] || { echo "local_1194.sh STOPPED: calib: there is no calibration folder at $CALIB"; exit 6; }
  missing=""; for f in $CALIB_FILES; do [ -s "$CALIB/$f" ] || missing="$missing $f"; done
  [ -z "$missing" ] || { echo "local_1194.sh STOPPED: calib: the calibration folder $CALIB lacks$missing"; exit 6; } ;;
esac
# the tests that said they did not run (their output must not be captured: --nocapture)
skips() { echo "skipped:[$(grep -aoE '(SKIPPED |skipped: )[^:]*' "$1" | tr -d '\r' | sed -E 's/^(SKIPPED |skipped: )//' | sort -u | tr '\n' ';')]"; }
# Room in memory before a step that compiles (a library test compile takes about 3.6 GB): on 2026-12-22 a compile
# that started beside another session's test run left the machine 1.0 GB free while its owner was using it. So each
# such step starts only with MIN_FREE_MB (default 4000) available on two looks 20 s apart; it waits as long as that
# takes and says once in summary.log that it waited.
room() {
  local ok=0 said=0 a
  while [ $ok -lt 2 ]; do
    a=$(powershell -NoProfile -Command "(Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory).AvailableMBytes" | tr -d '\r')
    if [ "${a:-0}" -ge "${MIN_FREE_MB:-4000}" ]; then ok=$((ok + 1)); else
      ok=0
      [ $said = 0 ] && say "$1 waits: only ${a:-?} MB of memory available (a step starts at ${MIN_FREE_MB:-4000})"
      said=1
    fi
    [ $ok -ge 2 ] || sleep 20
  done
}
for STEP in "$@"; do
  case "$STEP" in lib|gui|cli|contract|clippy|calib) room "$STEP" ;; esac
  say "BEGIN $STEP head $HEAD_NOW free GB $(free)${ONLY:+ only: $ONLY}"
  TAG=${ONLY:+-only}
  case "$STEP" in
    lib)
      # shellcheck disable=SC2086
      $RUN cargo test --offline -j 2 --lib -- ${ONLY:-$LIB_MODS} --test-threads "$THREADS" > "$O/lib$TAG.log" 2>&1; echo "EXIT=$?" >> "$O/lib$TAG.log"
      say "lib$TAG: $(res "$O/lib$TAG.log")"
      # a filter that matches nothing is not an error to the test program: each fit_zoned name must have run
      if [ -z "$ONLY" ]; then for t in $LIB_MODS; do
        case "$t" in *::) ;; *) tr -d '\r' < "$O/lib.log" | grep -aqE "^test $t \.\.\. (ok|FAILED)" || say "lib: NOT RUN $t" ;; esac
      done; fi ;;
    gui)
      # shellcheck disable=SC2086
      $RUN cargo test --offline -j 2 --features gui --bin autoshade-gui -- ${ONLY:-tests::} --test-threads "$THREADS" > "$O/gui$TAG.log" 2>&1; echo "EXIT=$?" >> "$O/gui$TAG.log"
      say "gui$TAG: $(res "$O/gui$TAG.log")" ;;
    cli)
      # shellcheck disable=SC2086
      $RUN cargo test --offline -j 2 --bin autoshade -- ${ONLY:-tests::} --test-threads "$THREADS" > "$O/cli$TAG.log" 2>&1; echo "EXIT=$?" >> "$O/cli$TAG.log"
      say "cli$TAG: $(res "$O/cli$TAG.log")" ;;
    contract)
      $RUN cargo test --offline -j 2 --test repro_deleted_version_resurrection --test repro_version_names_follow_their_number --test pair_cli_json -- a_ the_ pair_cli_json --test-threads "$THREADS" > "$O/contract.log" 2>&1; echo "EXIT=$?" >> "$O/contract.log"
      say "contract: $(res "$O/contract.log")" ;;
    clippy)
      $RUN cargo clippy --offline -j 2 --all-targets -- -D warnings > "$O/clippyA.log" 2>&1; echo "EXIT=$?" >> "$O/clippyA.log"
      $RUN cargo clippy --offline -j 2 --features gui --all-targets -- -D warnings > "$O/clippyB.log" 2>&1; echo "EXIT=$?" >> "$O/clippyB.log"
      say "clippy warnings/errors: default=$(grep -acE '^(warning|error)' "$O/clippyA.log") $(tail -n 1 "$O/clippyA.log") gui=$(grep -acE '^(warning|error)' "$O/clippyB.log") $(tail -n 1 "$O/clippyB.log")" ;;
    names)
      # The test programs are the ones the lib, cli and gui steps just ran: each log names its program.
      N=$R/release-1194/names
      for k in lib cli gui; do
        exe=$(grep -aoE 'Running unittests [^ ]+ \(([^)]+)\)' "$O/$k.log" 2>/dev/null | sed -E 's/.*\(([^)]+)\)/\1/' | tr '\\' '/' | tail -n 1)
        if [ -z "$exe" ] || [ ! -f "$exe" ]; then say "names $k: NOT BUILT (no test program named in $k.log)"; continue; fi
        "$exe" --list 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-names-1194.txt"
        "$exe" --list --ignored 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-ignored-1194.txt"
        say "names $k: $(wc -l < "$N/$k-names-1194.txt") listed, $(wc -l < "$N/$k-ignored-1194.txt") ignored ($(basename "$exe"))"
      done ;;
    docs)
      export AUTOSHADE_CENSUS_ROOT='D:\Photography\Raw'
      python -X utf8 scripts/check_docs.py > "$O/py-check_docs.log" 2>&1; echo "check_docs rc=$?" >> "$O/py-check_docs.log"
      python -X utf8 scripts/check_doc_drift.py > "$O/docdrift.log" 2>&1; echo "doc_drift rc=$?" >> "$O/docdrift.log"
      python -X utf8 scripts/audit_i18n.py > "$O/i18n.log" 2>&1; echo "i18n rc=$?" >> "$O/i18n.log"
      python -X utf8 scripts/subset_gui_fonts.py --check > "$O/fonts.log" 2>&1; echo "fonts rc=$?" >> "$O/fonts.log"
      CUDA_VISIBLE_DEVICES= python -W error::RuntimeWarning -m unittest discover -s scripts -p 'test_*.py' > "$O/py.log" 2>&1; echo "python(scripts) rc=$?" >> "$O/py.log"
      for f in py-check_docs docdrift i18n fonts py; do
        say "docs $f: $(grep -ah ' rc=\|^Ran \|^OK\|^FAILED\|claims:\|finding\|check OK\|keys' "$O/$f.log" | tr -d '\r' | tr '\n' ' ' | cut -c1-300)"
      done ;;
    calib)
      # the docs step exports AUTOSHADE_CENSUS_ROOT; left set, xmp's census test would read the owner's whole library
      ( unset AUTOSHADE_CENSUS_ROOT
        export AUTOSHADE_FIT_CALIBRATION_DIR="${CALIB//\//\\}" \
               AUTOSHADE_WEIGHTS_DIR='D:\Models\autoshade' \
               AUTOSHADE_DATA_DIR="D:\\Projects\\.worktrees\\autoshade\\rel1194\\release-1194\\$OUT\\calib-data"
        echo "start $(date +%T) head $HEAD_NOW, changed files $(echo -n "$CHANGED" | grep -c .)" > "$O/calib.log"
        # shellcheck disable=SC2086
        $RUN cargo test --offline -j 2 --lib -- $LIB_MODS fit_zoned::self_consistency \
          confidence_separates_calibration_recipes_by_evidence_spend \
          calibration_strong_r2c0_survives_derivation_and_changed_sky_does_not \
          local_quality_gate_passes_every_accepted_fixture_zone \
          --nocapture --test-threads "$THREADS" >> "$O/calib.log" 2>&1
        rc=$?; echo "end $(date +%T)" >> "$O/calib.log"; echo "EXIT=$rc" >> "$O/calib.log"
        echo "start $(date +%T) head $HEAD_NOW" > "$O/calib-cli.log"
        $RUN cargo test --offline -j 2 --bin autoshade -- tests:: --nocapture --test-threads "$THREADS" >> "$O/calib-cli.log" 2>&1
        rc=$?; echo "end $(date +%T)" >> "$O/calib-cli.log"; echo "EXIT=$rc" >> "$O/calib-cli.log" )
      # A name in skipped:[] read nothing. Expected there, for want of other material than the calibration folder:
      # "census rotation losses" and "env_mask_brush_sample_..." (xmp), and segment's "linked_plane_path_is_refused"
      # where this account may not make a link. Any other name is a calibration test that did not run.
      say "calib: lib $(res "$O/calib.log") $(skips "$O/calib.log") | calib-cli: $(res "$O/calib-cli.log") $(skips "$O/calib-cli.log")" ;;
    *) say "unknown step $STEP"; echo "EXIT=9" >> "$SUM" ;;
  esac
  say "END $STEP"
done
say "ALL_DONE $* head $HEAD_NOW red=$(grep -ac 'FAILED\|EXIT=[1-9]\|rc=[1-9]\|NOT BUILT\|NOT RUN' "$SUM")"
