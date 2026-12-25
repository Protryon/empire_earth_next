#!/usr/bin/env bash
# The game gates: live runs of the test-profile game (Windows, and Linux under Xvfb), one after the other:
#   tour       main menu, settings tabs, a random map, 120 s of play, the rendering checks, F3 (pause and resume)
#   controls   a random map with the mouse and the keys: units selected by a box, orders to units, a house built by
#              its hot key and a barracks by its button, the camera scrolled and zoomed
#   screens    the way through a single player game's screens, in three parts: menus (pause menu, settings, chat log),
#              save (saved, overwritten, loaded, listed), second (exit, summary, a second game, resign)
#   editor     the scenario editor, with a test game (an army's move, patrol and attack ground orders), and the campaign editor
#   ai game    a seeded 2-AI Hard game to the time cap; both computers play the lobby's Classic (classic_lua, the AI
#              that the manifest marks "classic")
#   lan game   two instances through the LAN page (tools/harness/lan_game.py)
# Each prints "RESULT PASS ..."; the AI game must also reach "outcome time-cap" with both computer players alive
# (alive_computers [2, 3]). The script ends "GATES PASS" when all of them pass; a failed run does not stop the next.
#
# Build the test profile first: python -I tools/build_game.py --test-profile. EE_GATES_EXE names another program.
# The driver is tools/harness/fixture_game.py: the game's own UI fixture and telemetry, its game log, the harness clock
# through PlatSim. It reads no memory by offset and hooks no symbol or import.
#
# --iced: the iced UI visual parity gate after the toolkit (docs/progress/iced-phase3-plan.md, "The parity gate after
# the toolkit"): tools/iced_compare.py --reference runs iced live (and with blank glyphs) for --exercise tour, iced and
# won and checks every milestone against the frozen references in tests/iced_references (parity against frozen A with
# the manifest's limits: tolerance 8, 2% total or an approved text-only exception, non-text at most its frozen value
# + 0.10; drift against frozen B: non-text 0.10%, text 0.20%). No limit is given here: they are the manifest's, and
# tools/iced_compare_tests.py's ratchet (run first) fails any loosening without an Owner-approved: line. Writes
# report.md and report.json under build/gates/iced_compare/{tour,iced,won}.
# REQUIRED merge check for every merge touching iced (crates/ee_iced, crates/ee_game/src/iced_ui, or iced harness/gate
# tooling): run `tools/gates.sh --iced` and state its result in the merge message.
#
# --legacy: the debugger harness (game_session.py: record layouts, mangled names, the time shim on the Win32
# imports), retired from the gates on 2026-12-03 (not required; kept until its guards move to the fixture driver), on the same open tree. Pass: "STOP <windowed session complete> reached",
# outcome time-cap.
#
# Data: build/data-root, which `tools/fetch_data.py` makes from the media releases (`--without textures-4x` will do);
# else a tree built from the two installs (build/open_data/tree); else, in a worktree, the main checkout's
# build/data-root. The game gets this checkout's data/db, data/lang and data/ai in every case. EE_GATES_TREE names
# another tree (no spaces in the path; EE_GATES_TREE_OPEN, its old name, too). Logs: build/gates/ (EE_GATES_LOG_DIR).
#
# Slot: the gates run in one harness slot (tools/harness/slot.py: the stage, mutex and ports of slot K, beside other
# slots' sessions). Without EE_HARNESS_SLOT the script takes the first free slot itself (waiting for one) and holds it
# for all its sessions; EE_HARNESS_SLOT=K runs in slot K (taken by the caller).
cd "$(dirname "$0")/.." || exit 1
if [ -n "${PYTHON:-}" ]; then
  P="$PYTHON"
elif command -v python >/dev/null 2>&1; then
  P=python
else
  P=python3
fi
if [ "$(uname -s)" = "Linux" ] && [ -z "${DISPLAY:-}" ] && command -v xvfb-run >/dev/null 2>&1; then
  XVFB_RES="1280x1024x24"
  if [ "$1" = "--iced" ]; then XVFB_RES="1280x960x24"; fi
  # winit prefers Wayland if the parent shell advertises both display servers.
  unset WAYLAND_DISPLAY WAYLAND_SOCKET
  exec xvfb-run -a -s "-screen 0 $XVFB_RES" bash tools/gates.sh "$@"
fi
if [ -z "$EE_HARNESS_SLOT" ]; then
  exec "$P" -I tools/harness/slot.py run --owner "gates:$(git rev-parse --abbrev-ref HEAD 2>/dev/null)" -- bash tools/gates.sh "$@"
fi
echo "== harness slot $EE_HARNESS_SLOT"
# Pin the binary across the Xvfb and slot re-execs, including paths with spaces.
# Parallel verification runs can select a private log directory.
LOG_DIR="${EE_GATES_LOG_DIR:-build/gates}"
mkdir -p "$LOG_DIR"
EXE=()
if [ -n "${EE_GATES_EXE:-}" ]; then
  EXE=(--exe "$EE_GATES_EXE")
  echo "== executable $EE_GATES_EXE"
fi
TREE="${EE_GATES_TREE:-$EE_GATES_TREE_OPEN}"
if [ -z "$TREE" ]; then
  MAIN="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")"
  for t in build/data-root build/open_data/tree "$MAIN/build/data-root"; do
    if [ -d "$t/Data/Models" ]; then TREE="$t"; break; fi
  done
fi
if [ ! -d "$TREE/Data" ]; then
  echo "no game data${TREE:+ in $TREE}: python -I tools/fetch_data.py --without textures-4x"
  echo "GATES FAIL"; exit 1
fi
echo "== data $TREE"
DATA="--data $TREE"
# Linux without a graphics card: the software renderer (lavapipe) can draw one frame with anisotropic filtering for ever.
CONFIG=()
if [ "$(uname -s)" = "Linux" ]; then CONFIG=(--config graphics.texture_filtering=1); fi

if [ "$1" = "--iced" ]; then
  FAILED=0
  iced_gate() {   # exercise, data option
    mkdir -p "$LOG_DIR/iced_compare/$1"
    local override=()
    if [ "${#EXE[@]}" -gt 0 ]; then override=(-- "${EXE[@]}"); fi
    "$P" -I tools/iced_compare.py --reference --exercise "$1" --out "$LOG_DIR/iced_compare/$1" $2 "${override[@]}" \
        > "$LOG_DIR/iced_$1.log" 2>&1
    RC=$?
    grep -E "^run |^   RESULT |^COMPARE " "$LOG_DIR/iced_$1.log"
    if [ "$RC" != 0 ]; then FAILED=1; fi
  }
  echo "== iced reference ratchet and hashes"
  if "$P" -I tools/iced_compare_tests.py IcedReferenceRatchetTests > "$LOG_DIR/iced_ratchet.log" 2>&1; then
    echo "   RESULT PASS reference ratchet"
  else
    echo "   RESULT FAIL reference ratchet ($LOG_DIR/iced_ratchet.log)"; FAILED=1
  fi
  echo "== iced parity gate: tour"; iced_gate tour "$DATA"
  echo "== iced parity gate: iced"; iced_gate iced "$DATA"
  # the region limits against this run's real captures: each wrong view (another screen or tab) must fail them
  echo "== iced region limits: real wrong views"
  if EE_ICED_CAPTURES="$LOG_DIR/iced_compare/iced" EE_ICED_REQUIRE_CAPTURES=1 "$P" -I tools/iced_compare_tests.py \
      IcedCompareGateTests.test_wrong_view_fails_every_region_limit > "$LOG_DIR/iced_regions.log" 2>&1; then
    echo "   RESULT PASS region limits"
  else
    echo "   RESULT FAIL region limits ($LOG_DIR/iced_regions.log)"; FAILED=1
  fi
  echo "== iced parity gate: won"; iced_gate won "$DATA"
  if [ "$FAILED" = 0 ]; then echo "ICED GATES PASS"; else echo "ICED GATES FAIL"; exit 1; fi
  exit 0
fi

if [ "$1" = "--legacy" ]; then
  ai() {
    "$P" -I tools/harness/game_session.py --exercise ai-game --ai-players 2 --map-size Small --difficulty Hard \
        --max-game-seconds 600 --time-factor 32 --no-render --seed 2 --pt-rate 40 --timeout 2400000 > "$1" 2>&1
    grep -E "^data:" "$1"
    E=$(grep -o "EVIDENCE .*" "$1" | cut -d' ' -f2)
    "$P" -I -c "import json,sys;s=json.load(open(sys.argv[1]))['summary'];print(sys.argv[2],s['outcome'],s['final_pt'],[p.get('units_lb14') for p in s['players']])" \
        "$E/ai_game.json" "$2" 2>&1 | tail -1
  }
  tour() {
    "$P" -I tools/harness/game_session.py --exercise tour --input-check --play-seconds 120 --timeout 900000 > "$1" 2>&1
    grep -E "^data:|STOP|FAILED|Error" "$1"
  }
  export EE_HARNESS_OPEN_DATA="$TREE"
  echo "== tour, open tree (legacy)"; tour "$LOG_DIR/tour_open.log"
  echo "== ai game, open tree (legacy)"; ai "$LOG_DIR/ai_open.log" "ai open"
  exit 0
fi

FAILED=0
play() {   # name, the result line it must print, the driver and its options
  local log="$LOG_DIR/$1.log" want="$2" start=$SECONDS; shift 2
  echo "== $(basename "$log" .log)"
  "$P" -I "$@" "${EXE[@]}" $DATA "${CONFIG[@]}" > "$log" 2>&1
  grep -E "^data:|(INPUT|RENDER) CHECK|[A-Z]+ PASS|FAIL|^RESULT" "$log"
  if grep -qE "^RESULT PASS $want" "$log"; then
    echo "   $((SECONDS - start)) s"
  else
    echo "   FAILED after $((SECONDS - start)) s: $log"; FAILED=1
  fi
}
DRIVER=tools/harness/fixture_game.py
play tour "tour" $DRIVER --exercise tour --input-check --play-seconds 120 --timeout 900
play controls "random-game" $DRIVER --exercise random-game --seed 5 --ai-players 1 --lobby-check 215=1 \
    --game-speed Standard --box-select --orders --build --scroll-check --play-seconds 30 --timeout 900
for part in menus save second; do
  play "screens_$part" "screens $part" $DRIVER --exercise screens --part $part --timeout 600
done
play editor "editor" $DRIVER --exercise editor --timeout 900
play ai_game "ai-game outcome time-cap .*alive_computers \[2, 3\]" $DRIVER --exercise ai-game --ai-players 2 \
    --map-size Small --difficulty Hard --max-game-seconds 600 --time-factor 32 --no-render --seed 2 --pt-rate 40 \
    --engine-check classic_lua --timeout 2400
play lan_game "lan-game" tools/harness/lan_game.py
if [ "$FAILED" = 0 ]; then echo "GATES PASS"; else echo "GATES FAIL"; exit 1; fi
