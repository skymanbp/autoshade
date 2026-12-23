#!/usr/bin/env bash
# Post-publish asset verification for v1.19.4 (from verify_assets_1193.sh): download every asset, check every digest
# against checksums.txt, compare the portable zip's executables with the standalone assets, hash EVERY bundled
# sidecar against the repository at the tag, ask the unpacked CLI its version, and look in the bytes of both programs
# for sentences only recent versions carry, so an asset built from an older tree cannot pass. Never runs the GUI
# executable.
#
# v1.19.4 ships no new weights (nothing under python/ differs from v1.19.3 on branch layers at dd1746f, 2026-12-22;
# re-read `git diff --stat v1.19.3 v1.19.4 -- python` before running): the sidecar's pin still names the v1.6.0
# release, so the pinned address is fetched in full and hashed against the pin (`python/denoise_raw.py`) - a cold
# cache must still find the bytes - and checksums.txt carries the seven CI-built assets and no weights row.
# The download directory sits under the shared .worktrees root (edict WT01) and is emptied first.
# usage: verify_assets_1194.sh 2>&1 | tee logs/verify-assets.log        (needs the published release and tag v1.19.4)
# Ends `verify-exit=0`, or the number of checks that did not hold; each of those lines starts `WRONG`.
set -u
V=1.19.4
PINV=1.6.0
REPO="${REPO:-/d/Projects/autoshade}"
D="${ASSET_DIR:-/d/Projects/.worktrees/autoshade/rel1194/release-1194/assets1194}"
export AUTOSHADE_DATA_DIR='D:\Projects\.worktrees\autoshade\rel1194\release-1194\tmp\verify-data'
mkdir -p /d/Projects/.worktrees/autoshade/rel1194/release-1194/tmp/verify-data
WRONG=0
wrong() { echo "WRONG: $*"; WRONG=$((WRONG + 1)); }
rm -rf "$D"; mkdir -p "$D"; cd "$D" || exit 2
gh release download "v$V" -R skymanbp/autoshade -D "$D" || { echo "download failed"; exit 1; }
echo "=== assets ==="; ls -l | awk 'NR>1 {print $5, $9}'
echo "=== sha256sum -c ==="; sha256sum -c checksums.txt; rc=$?; echo "sha256sum-exit=$rc"; [ $rc = 0 ] || wrong "a digest differs from checksums.txt"
echo "checksums.txt: $(wc -l < checksums.txt) lines, $(stat -c%s checksums.txt) bytes; CR bytes: $(tr -cd '\r' < checksums.txt | wc -c); weights rows: $(grep -c 'denoise' checksums.txt)"
echo "=== the trained weights, at the address the sidecar pins ==="
PIN_URL=$(grep -m1 '^_AUTOSHADE_RELEASE' "$REPO/python/denoise_raw.py" | sed 's/.*"\(.*\)".*/\1/')/autoshade-raw-denoise-v2.pth
PIN_SHA=$(grep -A3 '"autoshade-raw-denoise-v2.pth": {' "$REPO/python/denoise_raw.py" | sed -n 's/.*"sha256": "\([0-9a-f]*\)".*/\1/p')
PIN_BYTES=$(grep -A3 '"autoshade-raw-denoise-v2.pth": {' "$REPO/python/denoise_raw.py" | sed -n 's/.*"bytes": \([0-9]*\).*/\1/p')
echo "pinned: $PIN_URL  $PIN_BYTES B  $PIN_SHA"
case "$PIN_URL" in */download/v$PINV/*) echo "the pin names the v$PINV release";; *) wrong "the pin does not name v$PINV";; esac
curl -sL --max-time 900 -o weights.fetch "$PIN_URL"; echo "curl-exit=$?"
echo "fetched: $(stat -c%s weights.fetch) B  $(sha256sum weights.fetch | cut -d' ' -f1)"
if [ "$(stat -c%s weights.fetch)" = "$PIN_BYTES" ] && [ "$(sha256sum weights.fetch | cut -d' ' -f1)" = "$PIN_SHA" ]; then
  echo "weights: the pinned address serves the pinned bytes"
else
  wrong "weights: MISMATCH - the denoiser cannot start on a cold cache"
fi
rm -f weights.fetch
echo "=== portable zip ==="; mkdir -p unz && cd unz && unzip -q "../autoshade-$V-windows-x64.zip" && ls
for e in autoshade.exe autoshade-gui.exe; do
  f=$(find . -name "$e" | head -1)
  if cmp "$f" "../$e"; then echo "$e: zip == standalone"; else wrong "$e: the zip's is not the standalone asset"; fi
done
PY=$(dirname "$(find . -path '*/python/*' -name 'segment.py' | head -1)")
n=0; bad=0
for p in $(cd "$REPO" && git ls-tree --name-only "v$V" python/ | grep '\.py$' | grep -v '/test_' ); do
  b=$(basename "$p"); n=$((n+1))
  if [ ! -f "$PY/$b" ]; then echo "$b: MISSING FROM THE ZIP"; bad=$((bad+1)); continue; fi
  z=$(sha256sum "$PY/$b" | cut -d' ' -f1); r=$(cd "$REPO" && git show "v$V:$p" | sha256sum | cut -d' ' -f1)
  [ "$z" = "$r" ] && echo "$b: zip == tag ($(echo "$z" | cut -c1-12))" || { echo "$b: DIFFERS zip $z tag $r"; bad=$((bad+1)); }
done
echo "sidecars at the tag: $n; mismatched or missing in the zip: $bad"
if [ "$n" = 0 ] || [ "$bad" != 0 ]; then wrong "sidecars: $bad of $n"; fi
echo "sidecar .py files in zip: $(find . -path '*/python/*' -name '*.py' | wc -l)"
echo "test_*.py in zip: $(find . -name 'test_*.py' | wc -l)"
echo "weights directory in zip: $(find . -type d -name weights | wc -l)"
echo "README in zip: $(find . -iname 'README.md' | wc -l)"
c=$(find . -name autoshade.exe | head -1)
g=$(find . -name autoshade-gui.exe | head -1)
said=$("$c" --version | tr -d '\r'); echo "unpacked CLI says: $said"
[ "$said" = "autoshade $V" ] || wrong "the CLI does not say $V"
# carries <file> <CLI|GUI> <version> <text>: the text is in the program's bytes. The version is the first of
# v1.17.0 .. v1.19.3 whose sources carry the text (git grep at each tag, 2026-12-22).
carries() {
  local k; k=$(grep -c -a -F -- "$4" "$1")
  echo "$2 bytes carry the $3 text \"$4\": $k"
  [ "$k" -gt 0 ] || wrong "$2 lacks \"$4\""
}
# Texts of earlier versions. Each was read in the installed v1.19.3 program of its kind on 2026-12-22 (count above
# 0) and still stands in the sources of branch layers.
carries "$c" CLI v1.17.0 "is its own negative"
carries "$c" CLI v1.18.0 "Read again as the export renders it"
carries "$c" CLI v1.18.0 "These controls were set back to zero"
carries "$c" CLI v1.18.1 "AUTOSHADE_FIT_SERIAL"
carries "$g" GUI v1.17.0 "Show masters folder"
carries "$g" GUI v1.18.2 "Paste crop / straighten too"
carries "$g" GUI v1.18.2 "AI models"
carries "$c" CLI v1.18.3 "pass --force to replace it"
carries "$g" GUI v1.18.3 "Import adjustments from an .xmp"
carries "$g" GUI v1.18.3 "nothing to save — this photo has no adjustments"
carries "$c" CLI v1.18.4 "mask_wb_era"
carries "$g" GUI v1.18.4 "mask_wb_era"
carries "$g" GUI v1.18.5 "Check for updates automatically"
carries "$g" GUI v1.18.5 "AUTOSHADE_NO_UPDATE_CHECK"
carries "$g" GUI v1.18.5 "api.github.com/repos/skymanbp/autoshade/releases/latest"
echo "CLI bytes carry the latest-release address (the command line never checks; for the record): $(grep -c -a -F "api.github.com/repos/skymanbp/autoshade/releases/latest" "$c")"
carries "$c" CLI v1.19.0 "Two-photo composite"
carries "$g" GUI v1.19.0 "Two-photo composite"
carries "$g" GUI v1.19.0 "Let the Workshop write and run its own tools"
carries "$g" GUI v1.19.0 "Models folder"
carries "$c" CLI v1.19.1 "has no place for a reference picture"
carries "$g" GUI v1.19.1 "has no place for a reference picture"
carries "$c" CLI v1.19.1 "photographs the photographer NAMED as the look to reach"
carries "$g" GUI v1.19.1 "photographs the photographer NAMED as the look to reach"
carries "$g" GUI v1.19.2 "so no earlier file was replaced"
carries "$g" GUI v1.19.2 "delete the whole mask instead"
carries "$g" GUI v1.19.3 "The target and the starting point are the same card"
# This release: the two layers of a develop. The installed v1.19.3 programs carry none of these (0 in both, read on
# 2026-12-22). The long one is the export's loss line for the manual layer, in the library, so in both programs;
# the last is a button of the window. If a text was reworded after 2026-12-22, take the new one from the tag.
carries "$c" CLI v1.19.4 "the manual layer (the adjustments made over the finished picture)"
carries "$g" GUI v1.19.4 "the manual layer (the adjustments made over the finished picture)"
carries "$c" CLI v1.19.4 "manual_layer"
carries "$g" GUI v1.19.4 "Edit on top of this look"
pins=$(grep -c "releases/download/v$PINV\"" "$PY/denoise_raw.py"); echo "the shipped sidecar pins the v$PINV weights: $pins"
[ "$pins" -gt 0 ] || wrong "the shipped sidecar does not pin the v$PINV weights"
cd "$D" && echo "=== macos / linux archives (listing only) ===" \
  && unzip -l "AutoShade-$V-macos-universal.zip" | tail -1 \
  && unzip -l "AutoShade-$V-linux-x64.zip" | tail -1 \
  && unzip -l "AutoShade-$V-macos-cli.zip" | tail -1
echo "=== _mirror.py present in every archive that ships python/ ==="
for z in "autoshade-$V-windows-x64.zip" "AutoShade-$V-macos-universal.zip" "AutoShade-$V-linux-x64.zip" "AutoShade-$V-macos-cli.zip"; do
  k=$(unzip -l "$z" | grep -c '_mirror\.py')
  echo "$z: _mirror.py × $k, test_*.py × $(unzip -l "$z" | grep -c 'test_.*\.py')"
  [ "$k" -gt 0 ] || wrong "$z has no _mirror.py"
done
echo "verify-exit=$WRONG"
[ "$WRONG" = 0 ]
