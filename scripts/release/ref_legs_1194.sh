#!/usr/bin/env bash
# v1.19.4 (from ref_legs_1190.sh): the reference pair fitted at 0.85, 0.65 and 1.0, one fit after another, on
# logical processors 8..15 and without the graphics card (tools/leg.sh). The reverse fit's solve did not change in
# this release: a fit still writes a one-layer recipe, and a one-layer recipe must render as v1.19.3 renders it. So
# the recipe, every mask and the render must be the same bytes from the old program and the new.
#   base   fits with v1.19.3's program, named in BASE_EXE and checked to answer --version 1.19.3
#   new    fits with the program named in EXE, then compares each fit with the base legs (tools/same_leg.py)
# WHICH OLD PROGRAM: the local RELEASE-profile build of tag v1.19.3, BASE_EXE="$(cat names/cli-release-1193.txt)"
# (build_release_cli_1194.sh builds it and writes that file; the test-profile build of names_1193.sh is too slow for a
# fit, an hour and more a leg). The new program is the same script's build of the code commit, and only two builds of
# one compiler and one profile can be compared byte for byte: the published v1.19.3 was built online by another compiler, and its pictures
# of fitted cards differ from a local build of the same code (read at 8 bits, one level in 8 to 32 samples). The installed
# (published) program is used only when INSTALLED=1 says so, and the log then says what its comparison is worth.
# usage: RUN=<name> BASE_EXE=<the local v1.19.3 program> ref_legs_1194.sh base [85 65 100]
#        RUN=<name> INSTALLED=1 ref_legs_1194.sh base [85 65 100]
#        RUN=<name> BASE=<the base run's name> EXE=<new program> ref_legs_1194.sh new [85 65 100]
#        -> legs/<RUN>/ref-raw-{85,65,100}, logs/legs-<mode>-<RUN>.log; exit 0 only if every fit ended well (and,
#        in new mode, is the same as its base). A strength is named only to fill in a leg that was refused.
# Never beside a build: a fit's helper takes 11.5 GB of private memory for about the first twelve minutes of each
# leg. While this script runs, the flag rel1194/FIT_RUNNING stands (the lane's job.sh waits on it); a killed run can
# leave it behind, so look after a stop. The script refuses while a rustc runs (WITH_RUSTC=1 to
# override, when the memory was looked at); tools/leg.sh refuses a fit under 8000 MB of commit room.
set -u
L=/d/Projects/.worktrees/autoshade/rel1194/release-1194
MODE=${1:-}; shift || true
[ $# -ge 1 ] && LEGS=$* || LEGS="85 65 100"
stop() { echo "ref_legs_1194.sh STOPPED: $*"; exit 4; }
: "${RUN:?ref_legs_1194.sh: RUN=<name of this run> is not set}"
[ "$RUN" != V1193 ] || stop "RUN=V1193 is the partial leg of an aborted run; pick another name"
for t in $LEGS; do
  case $t in 85|65|100) ;; *) stop "unknown strength $t";; esac
  [ ! -e "$L/legs/$RUN/ref-raw-$t" ] || stop "legs/$RUN/ref-raw-$t exists; a leg is never overwritten, pick another RUN"
done
unset OPENAI_API_KEY ANTHROPIC_API_KEY AUTOSHADE_ANALYSIS_API_KEY VENICE_API_KEY
export CUDA_VISIBLE_DEVICES=-1
# leg.sh gives each fit a data folder of its own; this one is for the --version calls before that
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1194\release-1194\tmp\legs-data'
mkdir -p "$L/logs" "$L/tmp/legs-data"
whole() { # a leg that fitted and rendered
  [ "$(tail -n 1 "$1/match.log" 2>/dev/null)" = "match-exit=0" ] && [ "$(tail -n 1 "$1/apply.log" 2>/dev/null)" = "apply-exit=0" ] \
    && [ -s "$1/render1000.png" ] && ls "$1"/data/develops/*/recipe.json > /dev/null 2>&1
}
NOTE=""
case $MODE in
  base)
    if [ "${INSTALLED:-}" = 1 ]; then
      [ -z "${BASE_EXE:-}" ] || stop "BASE_EXE and INSTALLED=1 are both given; pick one"
      EXE=$(cygpath -u "$LOCALAPPDATA")/Programs/AutoShade/autoshade.exe
      NOTE="note: this base is fitted by the INSTALLED program (built online by another compiler): a byte comparison with a local build is NOT expected to hold"
    else
      EXE=${BASE_EXE:-}
      [ -n "$EXE" ] || stop "BASE_EXE=<the local release-profile build of v1.19.3> is not set (\"\$(cat names/cli-release-1193.txt)\", from build_release_cli_1194.sh); INSTALLED=1 takes the installed program instead"
    fi
    [ -f "$EXE" ] || stop "no program at $EXE"
    v=$("$EXE" --version | tr -d '\r'); [ "$v" = "autoshade 1.19.3" ] || stop "$EXE answers '$v', not 1.19.3" ;;
  new)
    : "${EXE:?ref_legs_1194.sh new: EXE=<the new command-line program> is not set}"
    : "${BASE:?ref_legs_1194.sh new: BASE=<the base run to compare with> is not set}"
    [ -f "$EXE" ] || stop "no program at $EXE"
    [ "$BASE" != "$RUN" ] || stop "BASE and RUN are the same run"
    for t in $LEGS; do whole "$L/legs/$BASE/ref-raw-$t" || stop "the base leg legs/$BASE/ref-raw-$t is missing or did not end well"; done ;;
  *) echo "usage: RUN=<name> ref_legs_1194.sh base|new [85 65 100]   (new also needs BASE= and EXE=)"; exit 2 ;;
esac
if [ -z "${WITH_RUSTC:-}" ] && tasklist //FI "IMAGENAME eq rustc.exe" 2>/dev/null | grep -qi 'rustc.exe'; then
  stop "a rustc is running; a fit beside a build ran this machine out of memory on 2026-12-22 (WITH_RUSTC=1 to override)"
fi
FLAG=/d/Projects/.worktrees/autoshade/rel1194/FIT_RUNNING
touch "$FLAG"; trap 'rm -f "$FLAG"' EXIT
LOG=$L/logs/legs-$MODE-$RUN.log
echo "begin $(date '+%F %T') mode $MODE run $RUN exe $EXE sha256 $(sha256sum < "$EXE" | cut -c1-16) built $(date -r "$EXE" '+%F %T')" >> "$LOG"
[ -z "$NOTE" ] || echo "$NOTE" | tee -a "$LOG"
specs=""; for t in $LEGS; do specs="$specs ref:raw:$t"; done
# shellcheck disable=SC2086
EXE="$EXE" RUN="$RUN" nice -n 10 bash "$L/tools/pinned.sh" bash "$L/tools/leg.sh" $specs >> "$LOG" 2>&1
good=0; all=0
for t in $LEGS; do
  all=$((all + 1)); A=$L/legs/$RUN/ref-raw-$t
  if ! whole "$A"; then echo "=== ref-raw-$t: DID NOT END WELL (or was refused; see above)" >> "$LOG"; continue; fi
  if [ "$MODE" = base ]; then good=$((good + 1)); continue; fi
  B=$L/legs/$BASE/ref-raw-$t
  echo "=== ref-raw-$t against $BASE's (v1.19.3)" >> "$LOG"
  out=$(python -X utf8 "$L/tools/same_leg.py" "$A" "$B" 2>&1); rc=$?
  printf '%s\nsame-exit=%s\n' "$out" "$rc" >> "$LOG"
  # exit 1 is also what a Python error ends with, and what differing notes or a differing writer line give: the only
  # difference accepted here is the leg's own folder in the paths out/matched.json names.
  if [ "$rc" = 0 ] || { [ "$rc" = 1 ] && grep -q '^identical:' <<< "$out" && ! grep -qE '^ +(DIFFERS|wording|stamp) ' <<< "$out"; }; then
    good=$((good + 1)); echo "ref-raw-$t: SAME" >> "$LOG"
  else
    echo "ref-raw-$t: NOT THE SAME" >> "$LOG"
  fi
  echo "fit time: this build $(cut -d'|' -f1 "$A/time.txt") ; base $(cut -d'|' -f1 "$B/time.txt")" >> "$LOG"
done
echo "LEGS_DONE $(date '+%F %T') mode $MODE run $RUN good $good of $all" | tee -a "$LOG"
[ "$good" = "$all" ]
