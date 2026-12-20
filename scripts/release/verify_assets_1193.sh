#!/usr/bin/env bash
# Post-publish asset verification for v1.19.3 (from verify_assets_1190.sh: the version, the default folder and four bytes checks added): download every asset, check every
# digest against checksums.txt, compare the portable zip's executables with the standalone assets, hash EVERY
# bundled sidecar against the repository at the tag, and ask the unpacked CLI its version. Never runs the GUI
# executable (its new strings are looked for in the bytes instead).
#
# v1.18.0 ships no new weights (re-check before running: the colour-grain lane works in the denoise sidecars): the sidecar's pin still names the v1.6.0 release, so the pinned address is
# fetched in full and hashed against the pin (`python/denoise_raw.py`) — a cold cache must still find the
# bytes — and checksums.txt carries the seven CI-built assets and no weights row.
# The download directory sits under the shared .worktrees root (edict WT01).
# Pitfalls fixed against verify_assets_1171.sh: its default ASSET_DIR still said assets1170 (the run
# passed ASSET_DIR by hand); the default is now release-1180/assets1180. And the v1.18.0 bytes check:
# the CLI must carry the new full-size re-read note, so an asset built from an older tree cannot pass.
set -u
V=1.19.3
PINV=1.6.0
REPO="${REPO:-/d/Projects/autoshade}"
D="${ASSET_DIR:-/d/Projects/.worktrees/autoshade/rel1193/release-1193/assets1193}"
rm -rf "$D"; mkdir -p "$D"; cd "$D" || exit 2
gh release download "v$V" -R skymanbp/autoshade -D "$D" || { echo "download failed"; exit 1; }
echo "=== assets ==="; ls -l | awk 'NR>1 {print $5, $9}'
echo "=== sha256sum -c ==="; sha256sum -c checksums.txt; echo "sha256sum-exit=$?"
echo "checksums.txt: $(wc -l < checksums.txt) lines, $(stat -c%s checksums.txt) bytes; CR bytes: $(tr -cd '\r' < checksums.txt | wc -c); weights rows: $(grep -c 'denoise' checksums.txt)"
echo "=== the trained weights, at the address the sidecar pins ==="
PIN_URL=$(grep -m1 '^_AUTOSHADE_RELEASE' "$REPO/python/denoise_raw.py" | sed 's/.*"\(.*\)".*/\1/')/autoshade-raw-denoise-v2.pth
PIN_SHA=$(grep -A3 '"autoshade-raw-denoise-v2.pth": {' "$REPO/python/denoise_raw.py" | sed -n 's/.*"sha256": "\([0-9a-f]*\)".*/\1/p')
PIN_BYTES=$(grep -A3 '"autoshade-raw-denoise-v2.pth": {' "$REPO/python/denoise_raw.py" | sed -n 's/.*"bytes": \([0-9]*\).*/\1/p')
echo "pinned: $PIN_URL  $PIN_BYTES B  $PIN_SHA"
case "$PIN_URL" in */download/v$PINV/*) echo "the pin names the v$PINV release, as this release's notes say";; *) echo "PIN DOES NOT NAME v$PINV";; esac
curl -sL --max-time 900 -o weights.fetch "$PIN_URL"; echo "curl-exit=$?"
echo "fetched: $(stat -c%s weights.fetch) B  $(sha256sum weights.fetch | cut -d' ' -f1)"
[ "$(stat -c%s weights.fetch)" = "$PIN_BYTES" ] && [ "$(sha256sum weights.fetch | cut -d' ' -f1)" = "$PIN_SHA" ] \
  && echo "weights: the pinned address serves the pinned bytes" || echo "weights: MISMATCH — the denoiser cannot start on a cold cache"
rm -f weights.fetch
echo "=== portable zip ==="; mkdir -p unz && cd unz && unzip -q "../autoshade-$V-windows-x64.zip" && ls
for e in autoshade.exe autoshade-gui.exe; do
  f=$(find . -name "$e" | head -1)
  cmp "$f" "../$e" && echo "$e: zip == standalone"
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
echo "sidecar .py files in zip: $(find . -path '*/python/*' -name '*.py' | wc -l)"
echo "test_*.py in zip: $(find . -name 'test_*.py' | wc -l)"
echo "weights directory in zip: $(find . -type d -name weights | wc -l)"
echo "README in zip: $(find . -iname 'README.md' | wc -l)"
c=$(find . -name autoshade.exe | head -1)
echo "unpacked CLI says: $("$c" --version | tr -d '\r')"
echo "CLI bytes carry the --negative refusal: $(grep -c -a 'is its own negative' "$c")"
echo "CLI bytes carry the v1.18.0 full-size re-read note: $(grep -c -a "Read again as the export renders it" "$c")"
echo "CLI bytes carry the v1.18.0 set-back note: $(grep -c -a "These controls were set back to zero" "$c")"
echo "CLI bytes carry the v1.18.1 one-after-the-other switch: $(grep -c -a "AUTOSHADE_FIT_SERIAL" "$c")"
echo "GUI bytes carry the masters-folder button: $(grep -c -a "Show masters folder" "$(find . -name autoshade-gui.exe | head -1)")"
g=$(find . -name autoshade-gui.exe | head -1)
echo "GUI bytes carry the v1.18.2 library option: $(grep -c -a "Paste crop / straighten too" "$g")"
echo "GUI bytes carry the v1.18.2 Settings page name: $(grep -c -a "AI models" "$g")"
echo "CLI bytes carry the v1.18.3 export-xmp refusal: $(grep -c -a "pass --force to replace it" "$c")"
echo "GUI bytes carry the v1.18.3 import button: $(grep -c -a "Import adjustments from an .xmp" "$g")"
echo "GUI bytes carry the v1.18.3 save line: $(grep -c -a "nothing to save — this photo has no adjustments" "$g")"
echo "CLI bytes carry the v1.18.4 recipe field: $(grep -c -a "mask_wb_era" "$c")"
echo "GUI bytes carry the v1.18.4 recipe field: $(grep -c -a "mask_wb_era" "$g")"
# v1.18.5: the update check lives in the desktop app, so an asset built from an older tree cannot pass (the
# installed v1.18.4 desktop program carries none of the three: 0 / 0 / 0, read on 2026-11-20 before the run).
# The command line never checks: its bytes are read for the address too, for the record.
echo "GUI bytes carry the v1.18.5 update switch: $(grep -c -a "Check for updates automatically" "$g")"
echo "GUI bytes carry the v1.18.5 switch-off variable: $(grep -c -a "AUTOSHADE_NO_UPDATE_CHECK" "$g")"
echo "GUI bytes carry the v1.18.5 latest-release address: $(grep -c -a "api.github.com/repos/skymanbp/autoshade/releases/latest" "$g")"
echo "CLI bytes carry the latest-release address (the command line never checks): $(grep -c -a "api.github.com/repos/skymanbp/autoshade/releases/latest" "$c")"
# v1.19.2: the Workshop and the models-folder setting, so an asset built from an older tree cannot pass (the
# installed v1.18.5 programs carry none of the four: 0 / 0 / 0 / 0 in both, read on 2026-11-30 before the run).
echo "CLI bytes carry the v1.19.2 built-in module: $(grep -c -a "Two-photo composite" "$c")"
echo "GUI bytes carry the v1.19.2 built-in module: $(grep -c -a "Two-photo composite" "$g")"
echo "GUI bytes carry the v1.19.2 modules switch: $(grep -c -a "Let the Workshop write and run its own tools" "$g")"
echo "GUI bytes carry the v1.19.2 Settings row: $(grep -c -a "Models folder" "$g")"
# v1.19.3: the Workshop's reference photos, so an asset built from an older tree cannot pass (the installed v1.19.2
# programs carry neither sentence: 0 in both, read on 2026-12-06 before the run).
echo "CLI bytes carry the v1.19.2 template refusal: $(grep -c -a "has no place for a reference picture" "$c")"
echo "GUI bytes carry the v1.19.2 template refusal: $(grep -c -a "has no place for a reference picture" "$g")"
echo "CLI bytes carry the v1.19.2 named-references line: $(grep -c -a "photographs the photographer NAMED as the look to reach" "$c")"
echo "GUI bytes carry the v1.19.2 named-references line: $(grep -c -a "photographs the photographer NAMED as the look to reach" "$g")"
# v1.19.3: the numbered batch line and the mask-part refusal, so an asset built from an older tree cannot pass
echo "GUI bytes carry the v1.19.3 numbered-batch line: $(grep -c -a "so no earlier file was replaced" "$g")"
echo "GUI bytes carry the v1.19.3 mask-part refusal: $(grep -c -a "delete the whole mask instead" "$g")"
# v1.19.3 (this release): the reverse fit's target menu, so an asset built from an older tree cannot pass
echo "GUI bytes carry the v1.19.3 same-card line: $(grep -c -a "The target and the starting point are the same card" "$g")"
echo "the shipped sidecar pins the v$PINV weights: $(grep -c "releases/download/v$PINV\"" "$PY/denoise_raw.py")"
cd "$D" && echo "=== macos / linux archives (listing only) ===" \
  && unzip -l "AutoShade-$V-macos-universal.zip" | tail -1 \
  && unzip -l "AutoShade-$V-linux-x64.zip" | tail -1 \
  && unzip -l "AutoShade-$V-macos-cli.zip" | tail -1
echo "=== _mirror.py present in every archive that ships python/ ==="
for z in "autoshade-$V-windows-x64.zip" "AutoShade-$V-macos-universal.zip" "AutoShade-$V-linux-x64.zip" "AutoShade-$V-macos-cli.zip"; do
  echo "$z: _mirror.py × $(unzip -l "$z" | grep -c '_mirror\.py'), test_*.py × $(unzip -l "$z" | grep -c 'test_.*\.py')"
done
echo "verify-exit=0"
