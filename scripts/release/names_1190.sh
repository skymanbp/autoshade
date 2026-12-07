#!/usr/bin/env bash
# v1.19.1: the names the three Windows test programs listed at v1.19.0, made again (the lists kept from that
# release were deleted with its scratch folder). A detached tree at the tag, its own target folder, nothing run:
# the programs are built and asked for their lists. -> names/{lib,cli,gui}-{names,ignored}-1190.txt
R=/d/Projects/.worktrees/autoshade/rel1191
N=$R/release-1191/names; O=$R/release-1191/local; PIN=$R/release-1191/tools/pinned.sh
mkdir -p "$N" "$O"
cd /d/Projects/autoshade || exit 2
[ -d "$R/v1190" ] || git worktree add --detach /d/Projects/.worktrees/autoshade/rel1191/v1190 v1.19.0 > "$O/v1190-tree.log" 2>&1
cd "$R/v1190" || exit 2
export CARGO_TARGET_DIR='D:\Projects\.worktrees\autoshade\rel1191\v1190-target'
RUN="env -u OPENAI_API_KEY -u AUTOSHADE_ANALYSIS_API_KEY -u ANTHROPIC_API_KEY -u VENICE_API_KEY nice -n 10 bash $PIN"
echo "$(date +%T) v1190 names: tree $(git rev-parse --short HEAD)" >> "$O/summary.log"
for k in lib cli gui; do
  case $k in lib) A="--lib";; cli) A="--bin autoshade";; gui) A="--features gui --bin autoshade-gui";; esac
  $RUN cargo test --offline -j 2 $A --no-run > "$O/v1190-$k.log" 2>&1; echo "EXIT=$?" >> "$O/v1190-$k.log"
  exe=$(grep -aoE 'Executable unittests [^ ]+ \(([^)]+)\)' "$O/v1190-$k.log" | sed -E 's/.*\(([^)]+)\)/\1/' | tr '\\' '/' | tail -n 1)
  if [ -z "$exe" ] || [ ! -f "$exe" ]; then echo "$(date +%T) v1190 names $k: NOT BUILT" >> "$O/summary.log"; continue; fi
  "$exe" --list 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-names-1190.txt"
  "$exe" --list --ignored 2>/dev/null | tr -d '\r' | grep -aE ': test$' | sed -E 's/: test$//' | sort > "$N/$k-ignored-1190.txt"
  echo "$(date +%T) v1190 names $k: $(wc -l < "$N/$k-names-1190.txt") listed, $(wc -l < "$N/$k-ignored-1190.txt") ignored" >> "$O/summary.log"
done
echo "$(date +%T) V1190_NAMES_DONE" >> "$O/summary.log"
