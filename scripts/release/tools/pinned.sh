#!/usr/bin/env bash
# rel1180: run a command confined to the round's half of the machine (user ruling 2026-11-11 04:25: logical
# processors 8..15, mask 0xFF00). The shell pins ITSELF before it starts the command, so the command and
# everything it starts inherit the mask (a build's compiler processes included). usage: pinned.sh <command...>
set -u
MASK=${PIN_MASK:-0xFF00}
powershell -NoProfile -Command "(Get-Process -Id $(cat /proc/$$/winpid)).ProcessorAffinity = [IntPtr]$MASK" \
  || echo "pinned.sh: the mask was not set"
exec "$@"
