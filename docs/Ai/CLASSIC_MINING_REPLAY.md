# Mining upgrades across the current scripts and a save

The [historical mining rule](CLASSIC_MINING_BUDGET.md)
and its [named implementation](../../tools/classic_ai/pilots/recovery/roll-mining.patch)
made identical decisions on the [four replay maps](results/classic_roll_mining_replay.csv).
All 39,853 simulation ticks and 278,000 gameplay events
matched, including 14 accepted mining orders. The reader
normalizes only the name of the selection message for
the tested seat. The time, technology, assigned workers
and stock on that line must match.

## What changed

The original pilot identifies mining upgrades by numeric
ID. A mod can change those IDs and add epochs. The
candidate uses each technology's data name, compares
the player's named era with Bronze and limits the new
rule to the existing land economy that hires for jobs.
Deathmatch and island or planet economies keep ordinary
research. The [script tests](../../tools/classic_ai/pilots/recovery/ore_tests.lua)
check an added epoch, a reassigned ID and a disabled
land economy. Both versions use the same eight-worker
threshold, food and wood margins, epoch budget and timer.

## The unpaid order

Run the [registered replays](CLASSIC_ROLL_DEVELOPMENT.md#can-the-mining-rule-follow-the-current-scripts)
on `7284b8dc55`, which includes the guard destination
and fishing changes. Use Classic versus Classic from
Prehistory on the ordinary draw. On 1548 P1 the AI
selected Hardened Chisel at 4,968,350 ms and paid at
5,266,916 ms. Saving at 5,100,476 ms caught a real
queue delay. The resumed simulation matched all 4,561
remaining ticks. The [replay check](../../tools/classic_ai/pilots/recovery/copper_mining_replay.py)
also verified the saves on either side of that wait
and a P2 game on 1547. Together the four checkpoints
verified 17,893 resumed ticks and the AI state of
both players on load.

This checks implementation and persistence on those
openings. The [independent comparison](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check)
measures whether paying earlier helps on different maps.

## Reproduction

Run in Bash from the repository root. Keep the player
scripts, data and engine together. The setup through
the end of the `game` function also supports the
separate High map and the independent comparison.

```bash
set -euo pipefail
work=$(mktemp -d)
p=$PWD/tools/classic_ai/pilots/recovery
live=$work/player
src=$work/src
mkdir "$src" "$live"
git archive 7284b8dc55 data/ai data/db data/lang tools | tar -xf - -C "$live"
git archive 7284b8dc55 .cargo Cargo.toml Cargo.lock crates rust-toolchain.toml | tar -xf - -C "$src"
for d in data docs src toolchain tools; do ln -s "$PWD/$d" "$src/$d"; done
(cd "$src" && CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_TARGET_DIR="$work/target" \
    cargo build --release --locked -p ee_game --bin ee-sim)
exe=$work/target/release/ee-sim
export EE_AI_EXP=deposits,spending
cp -R "$live/data/ai/classic_lua" "$work/classic"
mkdir -p "$work/classic/lib" "$work/arms"
cp "$live/data/ai/lib/groups.lua" "$work/classic/lib/"
for arm in home ore mining; do
    if [[ $arm != home ]]; then
        mkdir -p "$work/$arm/classic_lua"
        cp "$work/classic/research.lua" "$work/$arm/classic_lua/"
        (cd "$work/$arm" && git apply --no-index --whitespace=error "$p/roll-$arm.patch")
    fi
    for off in 00 01 05 10; do
        dir=$work/arms/rng$arm$off
        python3 -I "$p/copper_roll.py" "$work/classic/main.lua" "$dir/main.lua" "$off" --focus all
        if [[ $arm != home ]]; then cp "$work/$arm/classic_lua/research.lua" "$dir/"; fi
    done
done
game() {
    local bank=$1 arm=$2 seed=$3 seat=$4 seconds=$5
    shift 5
    local settings=(--random-civ)
    if [[ $seed == 1323416794 ]]; then
        settings=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
    fi
    mkdir -p "$bank/$arm"
    python3 -I "$live/tools/classic_ai/local_duel.py" "$bank/$arm/$seed" \
        --exe "$exe" --seed "$seed" --seconds "$seconds" "${settings[@]}" \
        --incumbent "$work/classic" --candidate "$work/arms/$arm" --candidate-seat "$seat" "$@"
}
for n in 1545 1547 1548 1551; do
    for arm in ore mining; do
        game "$work/check" "rng${arm}00" "$n" "$((1+n%4/2))" 9000
    done
done
game "$work/reload" rngmining00 1547 2 9000 --verify-save-at-ms 5400000
game "$work/reload" rngmining00 1548 1 9000 --verify-save-at-ms 4800000 5100000 5400000
python3 -I "$p/copper_mining_replay.py" "$work/check" "$exe" "$work/miningResume.csv" \
    1545 1547 1548 1551 --resumes "$work/reload"
cmp "$work/miningResume.csv" docs/Ai/results/classic_roll_mining_replay.csv
```
