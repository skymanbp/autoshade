#!/usr/bin/env bash
# v1.19.0, after bump_1190.py --write and the release commit (from rel1185/release-1185/post_bump_1185.sh).
# No local three-lane battery is run (the suite runs on the online runners). This reads what the bump can change
# and nothing else (user rule 2026-10-13: run what was touched):
#  - no "1.18.5" survives where a release-identity string lives; the mentions that remain are history, listed;
#  - no 待填 survives in the live docs the release touches;
#  - Cargo.toml and Cargo.lock agree (cargo metadata --offline rewrites nothing);
#  - the release notes carry one Gates section;
#  - check_docs (no transcript: its test-count rows SKIP), check_doc_drift, audit_i18n, the font check; the
#    Python suite under scripts/;
#  - the version string's readers, built in the Workshop lane (D:/Projects/.worktrees/autoshade/workshop/wire, its
#    target from wire-lane/env.sh), which must stand on the release commit first, clean but for its own untracked
#    src/pair/dump.rs - the script refuses otherwise: the command-line program's own tests (clap's --version) and the
#    three contract programs; by module the library's `xmp::` and `eval::` (the sidecar's payload names its writer by
#    this version; the eval record carries it) and `update::` (the request names this version, and a tag is compared
#    with it); every test of the desktop window (About shows the version, the update row compares with it).
#    grep `CARGO_PKG_VERSION` on 9aa8686: src/eval.rs, src/update.rs, src/xmp/payload.rs, the window's About page,
#    and clap's own --version - nothing in workshop::, custom::, formula:: or pair:: reads it, so they are not run here.
# The library's changed modules and clippy on both feature sets were run on the last code commit (local_1190.sh);
# the bump changes no Rust source.
# No shared cargo lock (the owner's rule of 2026-11-30: AutoShade runs in parallel, heads-up messages only); pinned
# to logical processors 8-15, -j 2, nice 10, no paid key. The two folders of real Lightroom material are gone (their
# nine tests left in 9aa8686) and are not named. No calibration folder and no weights folder are offered. A build is
# not started under 8000 MB of commit room.
# usage: post_bump_1190.sh      -> release-1190/postbump/*.log
set -u
L=/d/Projects/.worktrees/autoshade/rel1190
LANE=/d/Projects/.worktrees/autoshade/workshop/wire
PIN=$L/release-1190/tools/pinned.sh
REPO=/d/Projects/autoshade
OLD=1.18.5; NEW=1.19.0
B=$L/release-1190/postbump
mkdir -p "$B"
cd "$REPO" || exit 9
echo "postbump start $(date +%T) tree $(git rev-parse --short HEAD), $(git status --short | wc -l) dirty"
if [ "$(git rev-parse HEAD)" != "$(git -C $LANE rev-parse HEAD)" ]; then
  echo "postbump STOPPED: the lane is on $(git -C $LANE rev-parse --short HEAD), the release commit is $(git rev-parse --short HEAD) - move the lane first"; exit 4
fi
if [ -n "$(git -C $LANE status --porcelain | grep -v '^?? src/pair/dump.rs$')" ]; then echo "postbump STOPPED: the lane's tree is not clean"; exit 4; fi

echo "== release-identity places (expect only history)"
git grep -n "${OLD//./\\.}" -- Cargo.toml Cargo.lock site .github/ISSUE_TEMPLATE/bug_report.yml README.md docs/DEEP_DIVE.md docs/TECH_STACK.md | cut -c1-150
echo "== ?v= keys on the site: $(git grep -o "?v=$OLD" -- site | wc -l) are $OLD, $(git grep -o "?v=$NEW" -- site | wc -l) are $NEW"
LIVE="docs/RELEASE_NOTES_v$NEW.md docs/ROADMAP.md README.md docs/ARCHITECTURE.md docs/TECH_STACK.md docs/USER_MANUAL.md docs/MODULES.md docs/DEEP_DIVE.md site"
echo "== 待填 left in the live docs: $(git grep -c '待填' -- $LIVE | awk -F: '{s+=$2} END {print s+0}')"
git grep -n '待填' -- $LIVE | cut -c1-150
echo "== Cargo.toml / Cargo.lock"; grep -m1 '^version' Cargo.toml; grep -A1 '^name = "autoshade"$' Cargo.lock | grep version
before=$(sha256sum Cargo.lock | cut -c1-16); cargo metadata --offline --format-version 1 > /dev/null 2>&1
echo "cargo metadata rc=$? lock unchanged: $([ "$before" = "$(sha256sum Cargo.lock | cut -c1-16)" ] && echo yes || echo NO)"
echo "== release notes: Gates sections: $(grep -c '^## Gates' "docs/RELEASE_NOTES_v$NEW.md")"

export AUTOSHADE_CENSUS_ROOT='D:\Photography\Raw'
python -X utf8 scripts/check_docs.py > "$B/checkdocs.log" 2>&1; echo "check_docs rc=$?" >> "$B/checkdocs.log"
python -X utf8 scripts/check_doc_drift.py > "$B/docdrift.log" 2>&1; echo "doc_drift rc=$?" >> "$B/docdrift.log"
python -X utf8 scripts/audit_i18n.py > "$B/i18n.log" 2>&1; echo "i18n rc=$?" >> "$B/i18n.log"
python -X utf8 scripts/subset_gui_fonts.py --check > "$B/fonts.log" 2>&1; echo "fonts rc=$?" >> "$B/fonts.log"
CUDA_VISIBLE_DEVICES= python -W error::RuntimeWarning -m unittest discover -s scripts -p 'test_*.py' > "$B/py.log" 2>&1; echo "python(scripts) rc=$?" >> "$B/py.log"

room=$(powershell.exe -NoProfile -Command "\$p=Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory; [int]((\$p.CommitLimit-\$p.CommittedBytes)/1MB)" | tr -d '\r')
echo "== commit room before the builds: $room MB"
if [ "${room:-0}" -lt 8000 ]; then echo "postbump STOPPED: commit room under 8000 MB, no build started"; exit 3; fi
source D:/Projects/.worktrees/autoshade/workshop/wire-lane/env.sh   # CARGO_TARGET_DIR and the lane's data dirs; cd to the lane
cd "$LANE" || exit 9
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1190\release-1190\postbump\data'
export CUDA_VISIBLE_DEVICES=-1 RAYON_NUM_THREADS=8
unset AUTOSHADE_FIT_CALIBRATION_DIR AUTOSHADE_WEIGHTS_DIR AUTOSHADE_LR_PACK AUTOSHADE_LR_PAYLOAD_FIXTURES
mkdir -p "$B/data"
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
$RUN cargo test --offline -j 2 --bin autoshade -- tests:: --test-threads 4 > "$B/cli.log" 2>&1; echo "cli rc=$?" >> "$B/cli.log"
# the three contract programs by name (the repro pair's four tests start `a_` or `the_`; pair_cli_json's one is
# named after its program); the doc-tests number 0 and no Rust source changes in the bump, so they are left to the
# online run
$RUN cargo test --offline -j 2 --test repro_deleted_version_resurrection --test repro_version_names_follow_their_number --test pair_cli_json -- a_ the_ pair_cli_json --test-threads 4 > "$B/contract.log" 2>&1; echo "contract rc=$?" >> "$B/contract.log"
$RUN cargo test --offline -j 2 --lib -- xmp:: eval:: update:: --test-threads 4 > "$B/lib-version.log" 2>&1; echo "lib-version rc=$?" >> "$B/lib-version.log"
$RUN cargo test --offline -j 2 --features gui --bin autoshade-gui -- tests:: --test-threads 4 > "$B/gui.log" 2>&1; echo "gui rc=$?" >> "$B/gui.log"
for f in checkdocs docdrift i18n fonts py cli contract lib-version gui; do
  echo "== $f: $(grep -ah '^test result\| rc=\|^Ran \|^OK\|^FAILED\|claims:\|panicked\|^error\|^FAIL \|finding\|check OK' "$B/$f.log" | tr -d '\r' | tr '\n' ' ' | cut -c1-420)"
done
echo "postbump-done $(date +%T)"
