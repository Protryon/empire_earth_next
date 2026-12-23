# A Granary order changed on the first tick after loading

While testing [the third playtest map](CLASSIC_GAME_3.md#replaying-with-the-farm-and-militia-changes)
we saved an **AI rematch** at 85:00.476. Both players had the
same Lua memory on reload. At 85:01.217 the second player spent
106 wood on a seven-plot Granary at (39,48) in the resumed game.
In uninterrupted play Classic waited until 85:53.543 to order
the building at (38,52).

The player’s original match had its own [field exclusions](CLASSIC_GAME_3.md#which-farms-were-unsafe).
Those came from regular play. This test isolated an error in the
simulator’s save and reload, using the same map with Classic in
both seats.

For a divergence several minutes after loading, compare the
[separate farm collision case](CLASSIC_FARM_HEIGHTS.md). There the
AI state still agreed at the first different checksum.

## Reading a site before the next scan

At the first decision after the save, both games had a queued
Granary, 198 wood and a producible design. We logged each site
query in [the building planner](../../data/ai/classic_lua/build.lua).
The diagnostic run matched all 5,989 original ticks through 85:05.

| Search around town | Uninterrupted | Reload from 0.291 |
| --- | --- | --- |
| 4–13 tiles, extra margin | No site | No site |
| 14–24 tiles, extra margin | No site | (48,48), 3 plots |
| 4–24 tiles, exact footprint | (53,16), 3 plots | (39,48), 7 plots |

[Placement](../../crates/ee_sim/src/ai/units_bind.rs) reads a sampled
threat grid for a safe search. The game rebuilds it about once a
second. The old per-unit block stored remembered enemies and the
next scan deadline but cleared the grid. A strategy call between
load and that deadline saw no threat. Recalculating early could
also change the answer if enemies had moved since the last scan.

In save version **0.292**, the [game’s player block](../../crates/ee_game/src/gamecpp/persist_parts.rs)
uses the same [danger layers](../../crates/ee_sim/src/ai/units_checkpoint.rs)
as standalone checkpoints. It keeps threat, recent losses and
influence with the existing per-unit record. The game validates
them against the square tile grid while players are still being
loaded. The path manager may be unavailable and the playable
diamond has different dimensions.

The [integration test](../../crates/ee_sim/tests/standalone_ai.rs)
checks the shared encoding, a 3 by 5 mesh on an 8 by 8 grid,
old records, invalid dimensions, an out-of-range threat, and the
next steps before and after a new scan. An unsampled player can
still use the old record. Older files load with their original
behavior. No reader can recover the exact previous scan from a
file that never stored it.

## Validation

We compared two release builds, `e94c1bfb57` and `934919933a`.
All 38,758 uninterrupted ticks agreed between builds. Then we
loaded each **new** save in the new build. All 6,809 resumed
ticks matched the uninterrupted games, including the first
Granary order. The script memory traces and final results also
agreed. Times below are actual simulation times in milliseconds.

| Seed | Save | End | From Pre | After load | Bytes at 0.291 | Bytes at 0.292 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 477 | 6,000,791 | 7,200,356 | 8,439 | 1,403 | 386,472 | 390,340 |
| 486 | 4,050,315 | 5,370,656 | 6,299 | 1,545 | 299,420 | 302,180 |
| 488 | 6,990,026 | 8,040,821 | 9,422 | 1,229 | 417,599 | 421,374 |
| 491 | 5,100,476 | 6,330,821 | 7,422 | 1,439 | 301,469 | 304,287 |
| 1323416794 | 5,100,476 | 6,120,491 | 7,176 | 1,193 | 353,976 | 357,179 |

A separate early save on seed 476 at 55 seconds matched for
81 ticks. To check compatibility we also loaded the five
**0.291** saves in both engines. Each produced identical reload
traces in the two builds, including the earlier divergent game.
Recreate that position from Pre to obtain the missing sample.

```bash
cargo test --locked -p ee_game -p ee_sim --lib --test standalone_ai --test standalone_ai_checkpoint
```

The standard test run passed 7,906 tests with four ignored.
Both standalone AI suites also passed with `ee_sim` at optimization
level one. Compiling the full optimization test harness exceeded
a local memory cap. The simulations above used the normal release
executable.

## Reproducing the five positions

Use Bash from the repository root with the normal `build/data-root`
assets. Set `sim292` to the absolute path of the release `ee-sim`
built with `cargo build --release --locked --bin ee-sim` from
commit `934919933a`. The scripts and tables below stay fixed for both engine
versions. All starts use Medium difficulty and the Prehistoric
epoch on Small Continental.

```bash
export EE_AI_EXP=deposits,spending
danger=$(mktemp -d "$PWD/build/sim/danger.XXXXXX")
git archive 41f896ce67 data/ai data/db data/lang tools | tar -x -C "$danger"
for variant in old:6f249e5364 fixed:113380b130 current:6d348ef447
do
    dir="$danger/${variant%:*}"
    mkdir "$dir"
    git archive "${variant#*:}" data/ai/classic_lua | tar -x -C "$dir" --strip-components=3
done
runner="$danger/tools/classic_ai"
run_danger_save() {
    local sim=$1 root=$2 seed=$3 at=$4 seconds=$5
    local flags=(--incumbent "$danger/fixed" --random-civ)
    if [[ "$seed" == 1323416794 ]]; then
        flags=(--incumbent "$danger/old" --candidate "$danger/current" --candidate-seat 2
               --resources high --opponent-civ "Byzantine Rome" --local-player-limits)
    fi
    python3 -I "$runner/local_duel.py" "$root/$seed" --exe "$sim" --seed "$seed" \
        "${flags[@]}" --seconds "$seconds" --verify-save-at-ms "${at}000"
}
for position in "477 6000 7200" "486 4050 5370" "488 6990 8040" "491 5100 6330" "1323416794 5100 6120"
do
    read -r seed at seconds <<< "$position"
    run_danger_save "$sim292" "$danger/current-saves" "$seed" "$at" "$seconds" || exit 1
done
```

The runner checks script identities, both Lua memory traces,
every resumed communication tick and the result. It writes
`verified.json` only on success. The `LOADED` header precedes
deferred restoration. Compare the simulated ticks with
`sim_oracle.load_difference`, which also accounts for the input
counter restarting at zero.

To reproduce the failure, run `run_danger_save` with the
[earlier executable](CLASSIC_SUPPLY_TESTS.md#four-fresh-maps)
at `e94c1bfb57` and a fresh output directory. The four Low
positions pass. On the High position the expected error is
`differs (5983, 0, ['rng', 'oos', 'units', 'ai'])`. The first
number counts ticks before the resumed segment. The second
counts matching ticks in it.
