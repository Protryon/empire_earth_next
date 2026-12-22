#!/bin/zsh
# The epoch-preload hitch run (branch handoff/epoch-preload-hitch-wip), from that branch's checkout root:
#   docs/handoff/2026-12-20/scripts/run_epoch.sh OUTDIR [ENV=...]
# baseline: EE_PRELOAD_OLD=1 EE_TMP_EPOCH=15:1:2,3,4   fixed: EE_TMP_EPOCH=15:1:2,3,4
# Build first: EE_XBUILD_OUT=$PWD/build/xb /opt/homebrew/bin/python3.12 -I tools/xbuild.py game -j 8
out=$1; shift
while pgrep -x ee-aoc >/dev/null; do sleep 2; done
env "$@" /opt/homebrew/bin/python3.12 -I tools/harness/posix_game.py --exe $PWD/build/xb/macos-arm64/game/ee-aoc \
  --data $PWD/build/data-root --exercise ai-game --config graphics.texture_resolution=4 \
  --play-seconds 80 --out ${out:A} 2>&1 | tail -3
