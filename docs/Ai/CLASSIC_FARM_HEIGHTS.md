# Two arrows reached the same farm early after loading

While testing [worker recalls under ship fire](CLASSIC_RECALLS.md),
we tried to resume a Classic mirror on Small Continental 479.
Two different 0.292 saves diverged minutes after loading. We
excluded both from AI comparisons. This is separate from the
[missing danger grid](CLASSIC_DANGER_SAVES.md), which changed
an AI decision on the first tick after loading.

## Stepping back from the first bad checksum

With the same scripts in both seats, a different Composite Bow
archer hit player one's farm 16778626 at (40,59) in each case.
Both arrows landed three physics steps early, 171 ms in this game.
All times are game milliseconds. The matching ticks column counts
communication ticks after loading and before the first mismatch.

| Actual save | Matching ticks | First bad checksum | Archer | Hit uninterrupted | Hit after load |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 7,350,836 | 147 | 7,477,376 | 33563107 | 7,472,873 | 7,472,702 |
| 7,500,461 | 655 | 8,061,341 | 33563102 | 8,061,056 | 8,060,885 |

In each case the random state, simulation checksum and unit digest
disagreed. The AI digest still matched. A third save at 7,440,611
repeated the first early impact. At 7,472,645, the last physics
step before that impact, the arrow and farm had matching unit
state. The collision meshes differed.

A trace of random draws starting at 7,471,500 showed why comparing
only the random state at the end of each turn can miss the cause.
The same draw went to projectile 33564654 in continuous play and
33564657 after loading. By 7,476,521 a Chariot Archer elsewhere
had a different remaining timer. Its command then changed in only
one run. Investigating that archer alone would miss the farm.

## Why the shape changed

Player one tried to build Settlement 16786220 at (39,58) at
6,383,204. The order stalled and Classic abandoned the foundation
at 6,387,308. Between the state dumps at 6,382,121 and 6,383,831,
four terrain samples around the farm changed as follows.

| Mesh point | Earlier elevation | Later elevation |
| --- | ---: | ---: |
| (40,59) | 0.0175 | 0 |
| (40,60) | 0.3214 | 0 |
| (41,59) | 0.2171 | 0 |
| (41,60) | 0.5741 | 0 |

The nine ground heights and 36 crop heights of the existing field
stayed the same across that change. To check this we temporarily
inspected the unit's built collision model and its child through
`with_model`, comparing their local vertex arrays and the terrain
grid at x=38–43 and y=56–62. At 7,472,645 all 42 terrain values
agreed across both games, as did crop variant 0. Rebuilding the
field from this terrain at load had raised the first ground
vertex from 0.11610744 to 0.2767743 and the first crop vertex
from 0.22757179 to 0.3346832. These are local heights. Restoring
the [sway frame](CLASSIC_AI_CAMPAIGN.md#farm-collision-replay-regression)
only fixes horizontal motion.

## What the save retains

Version **0.293** extends the [existing farm effect record](../../crates/ee_render/src/gfx/effect_farm.rs).
It stores the ground and crop elevations separately. The ground
is built when work starts and the crops can be added later.
Each surface has a 32-bit vertex count, one origin height and
one local height per vertex. A zero count means no surface.
There is no crop record without ground. A finished field of the
size above takes 196 additional bytes before compression. A
foundation with just that ground takes 48.

[Repair](../../crates/ee_sim/src/geom/farm.rs) applies the elevations
before computing bounds, installing collision and restoring sway.
The render meshes use the same values. The temporary load state is
then discarded. New construction or a subsequent terrain rebuild
still samples the current map. The [standalone effect reader](../../crates/ee_sim/src/world/effect_store/native_projectiles.rs)
also consumes the heights, including on orphaned effects. It
checks counts, truncated records and nonfinite values before
publishing references to units. The game checks the dimensions
against the field layout on repair.

Older saves still rebuild from the terrain they contain. They
cannot recover a field's earlier elevation. For exact comparisons
start again from Prehistoric or a verified earlier position.

## Validation

Four uninterrupted games from Prehistoric with the new build
matched every byte of the 0.292 tick files, 32,213 communication
ticks. Six new saves matched the original games through the end,
including both Lua memory traces at load, **6,630 resumed ticks**
and the results at the time limits. For 479 all three runs reached
the second hit at 8,061,056. The two that started before the first
hit also reproduced it at 7,472,873.

| Map | Actual save (ms) | Limit (s) | Ticks after load | Bytes at 0.292 | Bytes at 0.293 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 479 | 7,350,836 | 8,250 | 1,052 | 429,014 | 436,039 |
| 479 | 7,440,611 | 8,250 | 947 | — | 360,993 |
| 479 | 7,500,461 | 8,250 | 877 | 356,404 | 363,322 |
| 478 | 4,680,671 | 5,700 | 1,193 | 490,027 | 497,838 |
| 488 | 7,020,806 | 8,100 | 1,263 | 347,607 | 358,334 |
| High 1323416794 | 4,320,716 | 5,430 | 1,298 | 324,940 | 330,406 |

On 479 we also loaded at 7,350,836, saved again at 7,470,536,
then loaded that save and wrote another one at 7,500,461. We
compared each leg with the original game, including a few ticks
after writing the next save. All 145, 38 and 877 ticks matched.
This tests whether repairing a field retains the heights for
the *next* save.

Two 0.291 saves (477 and High) and four 0.292 saves (478, High
and the two failing 479 positions) gave the same 7,016 ticks
as their earlier **reloads**. This verifies compatibility,
including the limits of older records. The 7,440,611 position
was originally generated during a diagnostic replay, so the
table compares sizes only for the five paired starts from Pre.

## Repeat the check

Use the setup in [Reproducing the five positions](CLASSIC_DANGER_SAVES.md#reproducing-the-five-positions)
through the Bash definition of `run_danger_save`. Keep the same
pinned AI, tables, runner and `EE_AI_EXP=deposits,spending`.
Set `sim293` to the absolute path of the release `ee-sim` built
from `473a68916c`. Use `cargo build --release --locked --bin ee-sim`.
The Low games below use the pursuit limit in **both** seats.
The High rematch uses the player's original AI version in seat
one with local limits and the newer version in seat two.

```bash
field_save() {
    local sim=$1 root=$2 seed=$3 end=$4
    shift 4
    python3 -I "$runner/local_duel.py" "$root/$seed" --exe "$sim" \
        --incumbent "$danger/current" --random-civ --seed "$seed" \
        --seconds "$end" --verify-save-at-ms "$@"
}
root="$danger/farmcheck"
field_save "$sim293" "$root" 479 8250 7350000 7440000 7500000 || exit 1
field_save "$sim293" "$root" 478 5700 4680000 || exit 1
field_save "$sim293" "$root" 488 8100 7020000 || exit 1
run_danger_save "$sim293" "$root" 1323416794 4320 5430 || exit 1
```

To reproduce the two failures on 0.292, run each old checkpoint
in its own game. The verifier stops on the first discrepancy.
Use a fresh output directory for each, then check the error
and the raw impact times.

```bash
for at in 7350000 7500000
do
    old="$danger/old-$at"
    if field_save "$sim292" "$old" 479 8250 "$at" 2>"$old.err"; then exit 1; fi
    grep 'differs' "$old.err" || exit 1
    cmp "$old/479/ticks" "$root/479/ticks" || exit 1
    grep -E 'combat hit source=3356310[27] victim=16778626 ' \
        "$old/479/game.log" "$old/479/resume-$at/game.log" "$root/479/resume-$at/game.log" |
        grep -E 'EE-AI (7472|8060|8061)'
done
```

The expected errors are `differs (8615, 147, ['rng', 'oos', 'units'])`
and `differs (8790, 655, ['rng', 'oos', 'units'])`. Use the actual
save time from the `SAVE` message to compare against the uninterrupted
run. For a shorter regression, the [render tests](../../crates/ee_render/src/gfx/effect_farm_tests.rs)
build a farm on a slope, change the slope before growing the crops,
then flatten the map. They cover incomplete and finished fields,
movement after repair, a subsequent rebuild, and malformed records.

```bash
cargo test --locked -p ee_render --lib gfx::effect_farm::tests
cargo test --locked -p ee_sim --test standalone_projectiles native_farms
```
