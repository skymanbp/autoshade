#!/usr/bin/env bash
# For v1.19.4 (from names_1191.sh): what v1.19.4 is compared with, made again from tag v1.19.3 (the lists kept from
# that release went with its scratch folder). A detached tree at the tag, its own target folder.
#   1. the names the three Windows test programs list at v1.19.3 -> names/{lib,cli,gui}-{names,ignored}-1193.txt
#      (the programs are built and asked for their lists; no test is run);
#   2. the command-line PROGRAM of v1.19.3, built by this machine's compiler under the test profile (the contract
#      test pair_cli_json runs it, so building that test builds it) -> its path in names/cli-program-1193.txt.
#      The release compares pictures an old and a new program render, and the published v1.19.3 comes from another
#      compiler, whose pictures of fitted cards differ from a local build's by one level in a few samples.
#      The new side of that comparison is target/debug/autoshade.exe after `local_1194.sh contract`.
# usage: names_1193.sh          one build at a time; never beside another build or a reference fit
# -> names/*-1193.txt, local/v1193-*.log, lines in local/summary.log ending V1193_NAMES_DONE
R=/d/Projects/.worktrees/autoshade/rel1194
N=$R/release-1194/names; O=$R/release-1194/local; PIN=$R/release-1194/tools/pinned.sh
mkdir -p "$N" "$O/data-v1193"
cd /d/Projects/autoshade || exit 2
[ -d "$R/v1193" ] || git worktree add --detach /d/Projects/.worktrees/autoshade/rel1194/v1193 v1.19.3 > "$O/v1193-tree.log" 2>&1
cd "$R/v1193" || exit 2
if [ "$(git rev-parse HEAD)" != "$(git rev-parse 'v1.19.3^{commit}')" ] || [ -n "$(git status --porcelain)" ]; then
  echo "names_1193.sh STOPPED: $R/v1193 is not a clean tree at v1.19.3"; exit 4
fi
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1194\v1193-target'
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1194\release-1194\local\data-v1193'
export CUDA_VISIBLE_DEVICES=-1
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
echo "$(date +%T) v1193 names: tree $(git rev-parse --short HEAD)" >> "$O/summary.log"
for k in lib cli gui; do
  case $k in lib) A="--lib";; cli) A="--bin autoshade";; gui) A="--features gui --bin autoshade-gui";; esac
  $RUN cargo test --offline -j 2 $A --no-run > "$O/v1193-$k.log" 2>&1; echo "EXIT=$?" >> "$O/v1193-$k.log"
  exe=$(grep -aoE 'Executable unittests [^ ]+ \(([^)]+)\)' "$O/v1193-$k.log" | sed -E 's/.*\(([^)]+)\)/\1/' | tr '\\' '/' | tail -n 1)
  if [ -z "$exe" ] || [ ! -f "$exe" ]; then echo "$(date +%T) v1193 names $k: NOT BUILT" >> "$O/summary.log"; continue; fi
  "$exe" --list 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-names-1193.txt"
  "$exe" --list --ignored 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-ignored-1193.txt"
  echo "$(date +%T) v1193 names $k: $(wc -l < "$N/$k-names-1193.txt") listed, $(wc -l < "$N/$k-ignored-1193.txt") ignored" >> "$O/summary.log"
done
$RUN cargo test --offline -j 2 --test pair_cli_json --no-run > "$O/v1193-program.log" 2>&1; rc=$?; echo "EXIT=$rc" >> "$O/v1193-program.log"
P=D:/Projects/.worktrees/autoshade/rel1194/v1193-target/debug/autoshade.exe
rm -f "$N/cli-program-1193.txt"
if [ "$rc" = 0 ] && [ -f "$P" ] && [ "$("$P" --version 2>/dev/null | tr -d '\r')" = "autoshade 1.19.3" ]; then
  echo "$P" > "$N/cli-program-1193.txt"
  echo "$(date +%T) v1193 program: $P sha256 $(sha256sum < "$P" | cut -c1-16)" >> "$O/summary.log"
else
  echo "$(date +%T) v1193 program: NOT BUILT (cargo exit $rc; $P missing or not 1.19.3)" >> "$O/summary.log"
fi
echo "$(date +%T) V1193_NAMES_DONE" >> "$O/summary.log"
