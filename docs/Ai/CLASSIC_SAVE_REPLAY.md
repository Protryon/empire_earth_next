# Preserving combat and movement across Classic saves

## Bow damage after an attack improvement

A save made at 121 minutes on seed 804 changed a single hit
more than 16 game minutes later. Classic had already bought
the attack improvement. The loaded game returned the level
but calculated the new attack in a different order. This can
happen when an improvement, an epoch change and a civilization
bonus affect the same class.

At 8,232,398 ms P2's Composite Bow (33560208) hit P1's
Longbow (16789291) for **15** in continuous play and **14**
from the 0.299 save. The unit and world checksums first
differed at 8,233,196 ms. The AI and RNG still matched.
The same discrepancy occurred with the earlier group scripts.

World dumps from an exact 102-minute continuation and the
121-minute reload showed the difference already present just
after loading. The player 2 attack field was `19.500002` in
play and `19.5` on reload. An earlier save replayed exactly
through this fight because it preceded the relevant changes.

## What changed in the save

[Save 0.300](../../crates/ee_sim/src/units/saving/world_save/mod.rs) adds
a count to each player's existing rules record and 52 bytes
for each class with a purchased improvement. The fields are
the class number, area effect, attack, leadership, range, sight,
speed and six armor values. The save stores the bits of the
floating point fields. After the load rebuilds the tech tree,
classes and improvements, it restores those fields. The usual
range and speed setters also update the dependent values.

Older games still load. A 0.299 file missing this precision
still gives 14 for that hit in the new reader. Loading the
earlier 0.299 save and writing a new 0.300 save at minute 121
gave 15 and matched all 1,146 continuation checks through
8,240,036 ms. The reader tests cover truncated records,
out-of-range class numbers, nonfinite numbers, old records and
a damage rounding case.

## Replay checks

Both players ran Classic from Pre. The 0.299 and 0.300
executables produced byte-identical uninterrupted traces on
795 and 804, 10,544 checks per game. The first 0.300 checks
at `f540575408` were as follows. A row counts only the
checks after the save. The windows overlap.

| Seed | Save time in ms | Checks matched | End in ms |
|---|---:|---:|---:|
| 795 | 7,260,206 | 2,035 | 9,000,131 |
| 804 | 2,700,232 | 7,376 | 9,000,131 |
| 804 | 6,120,491 | 3,368 | 9,000,131 |
| 804 | 7,260,206 | 2,035 | 9,000,131 |

With the faster simulator at `aa31a60a73` and the
[town search](CLASSIC_TOWN_SEARCH.md) enabled for both
sides, all 21,088 checks still matched. Both minute 121
saves replayed to 150. On 763 the search started at
11,397,779 ms. A save at 11,415,506 ms preserved the pairs
and matched 63 further checks through the win at 11,469,371 ms.
All 13,432 checks from Pre matched the earlier full game with
the search enabled for P2 only.

## Performance on the same battles

The [eight timings](results/classic_pressure_reloadspeed.csv) compare
release executables `f540575408` and `aa31a60a73` using the
same 0.300 minute 121 saves, scripts and tracing. Each seed
ran on two adjacent logical CPUs, one process per version.
The second pass swapped their CPU assignments. Other games
were running concurrently. All eight runs matched 2,035
checks each. These are summed seconds for four runs per
executable. Throughput gain uses old seconds divided by new
seconds, minus one.

| Measure | Before | After | Throughput gain |
|---|---:|---:|---:|
| Game only, 795 | 160.57 | 126.12 | 27.3% |
| Game only, 804 | 173.00 | 138.14 | 25.2% |
| Game only, combined | 333.57 | 264.26 | 26.2% |
| Including startup and load | 434.87 | 310.71 | 40.0% |
| Child CPU seconds | 428.75 | 306.23 | 40.0% |

This saved 20.8% of the time spent simulating and 28.6% of
the measured wall time including startup. The latter depends
on how much of the run goes into loading. A full game from
Pre has a different balance. The comparison includes the
whole performance merge.

## Reproduction

Use a fresh Bash shell at the repository root. Set `old`,
`fixed` and `fast` to absolute release `ee-sim` paths for
`caa65b9f5c`, `f540575408` and `aa31a60a73` respectively.
Use the same `build/data-root` throughout.

```bash
set -euo pipefail
work=$(mktemp -d)
runner=$work/run299
mkdir -p "$runner"
git archive e362e762cc data/ai data/db data/lang tools | tar -xf - -C "$runner"
export EE_AI_EXP=deposits,spending
use_classic() {
    base=$work/classic-$1
    mkdir -p "$base/lib"
    git archive "$1":data/ai/classic_lua | tar -xf - -C "$base"
    git show "$1":data/ai/lib/groups.lua >"$base/lib/groups.lua"
}
check_game() {
    local bin=$1 label=$2 seed=$3 seconds=$4
    shift 4
    mkdir -p "$work/$label"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$work/$label/$seed" \
        --exe "$bin" --seed "$seed" --seconds "$seconds" --incumbent "$base" \
        --random-civ --verify-save-at-ms "$@"
}
use_classic 9c7ba6631f
check_game "$fixed" fixed 795 9000 7260000
check_game "$fixed" fixed 804 9000 2700000 6120000 7260000
use_classic 7abc1c2273
for n in 795 804; do
    check_game "$fast" fast "$n" 9000 7260000
    cmp "$work/fixed/$n/ticks" "$work/fast/$n/ticks"
done
check_game "$fast" fast 763 12600 11415000
```

The original failure can be reproduced separately. Expect a
failed verification after the 1,137 matching checks.

```bash
use_classic 9c7ba6631f
check_game "$old" old 804 9000 7260000
```

For the timings, keep `fixed` saves and script directories
from the successful checks above. Run the following command
on Linux with logical CPUs 4, 5, 12 and 13 available.

```bash
python3 -I - "$runner" "$work" "$fixed" "$fast" <<'PY'
import json, os, resource, sys
from pathlib import Path
from types import SimpleNamespace
runner, work, *bins = map(Path, sys.argv[1:])
sys.path.insert(0, str(runner / "tools/classic_ai"))
import local_duel as duel
import sim_oracle as oracle
for repeat in range(2):
    jobs = []
    for i, cpu in enumerate((4, 5, 12, 13)):
        pid = os.fork()
        if pid:
            jobs.append(pid)
            continue
        os.sched_setaffinity(0, {cpu})
        seed = (795, 804)[i // 2]
        exe = bins[(i + repeat) % 2]
        src = work / "fixed" / str(seed)
        out = work / f"timing-{repeat}-{cpu}"
        out.mkdir()
        args = SimpleNamespace(seed=seed, seconds=9000, exe=exe, data="build/data-root")
        duel.simulate(args, out, src / "scripts", load=src / "checkpoint-7260000.sav")
        c = resource.getrusage(resource.RUSAGE_CHILDREN)
        saved = oracle.tick_lines(src / "ticks")
        played = oracle.tick_lines(out / "ticks")
        assert oracle.load_difference(saved, played)[0] == "ok" and len(played) == 2035
        r = json.loads((out / "report.json").read_text())
        print(repeat, cpu, seed, exe, r["wall_seconds_game"], r["wall_seconds"],
              round(c.ru_utime + c.ru_stime, 2), c.ru_maxrss, flush=True)
        sys.exit(0)
    statuses = [os.waitpid(pid, 0)[1] for pid in jobs]
    assert statuses == [0] * len(jobs)
PY
```

## Citizen movement without a purchased level

The siege tests uncovered another ordering problem, this time on
Continental seed 1846 in seat two. The old simulator and a new
build at `e7db05a8d4` agreed on the uninterrupted battle. All three
late saves disagreed with it on the first communication tick after
loading. The random stream and AI decisions still matched at that
check.

At game time 12,130,286 ms all 767 units agreed on position and
unit checksum at load. Nine positions changed relative to the
uninterrupted run on the first 57 ms physics step. Matching the
2,100 upgrade records by player and class exposed these differences
in both of player two's citizen classes (32 and 480).

| Field | During play | Rebuilt on load |
|---|---:|---:|
| Maximum velocity | 0.65000004 | 0.65 |
| Acceleration | 1.5600002 | 1.5600001 |

All 16 improvement levels were one. The earlier fix stored direct
stats only after an improvement purchase. That missed speed changes
from other bonuses. The save now includes a class if its maximum
velocity differs from its base class **or** it has a purchased
level. Loading the existing stats record restores the exact speed
and recalculates the acceleration and turning coefficients using
the same setter as gameplay. No file layout or version changed.
Previous saves still load. Missing bits in an older save cannot
be recovered by this change.

| Requested time in ms | Actual save in ms | Previous bytes | New bytes | Matching checks after reload |
|---:|---:|---:|---:|---:|
| 12,130,000 | 12,130,286 | 458,498 | 459,088 | 6,891 |
| 16,650,000 | 16,650,671 | 494,614 | 495,176 | 1,604 |
| 17,200,000 | 17,200,572 | 461,368 | 461,926 | 952 |

All three runs reached the 300-minute limit. They cover overlapping
parts of one battle. The uninterrupted run matched all 21,096
checks of the original simulation and all 187,522 original log
lines after removing the six extra `next.save` entries.

To reproduce, keep the original `9f9899cd14` AI tree and harness
with the [group order pilot](CLASSIC_SIEGE_RETURNS.md). Apply
`roll-member-orders.patch` to the private `lib/groups.lua`
overlay. Use `copper_roll.py` on `main.lua` with `00` to log the
Copper transition without adding draws. No siege purchase or
withdrawal overlay is active. With the private overlay as `arm`
and the executable under test as `exe`, run

```bash
EE_AI_EXP=deposits,spending python3 -I tools/classic_ai/local_duel.py "$job/original" \
    --seed 1846 --exe "$exe" --seconds 18000 --random-civ \
    --candidate "$arm" --candidate-seat 2 \
    --verify-save-at-ms 12130000 16650000 17200000
```

The [regression test](../../crates/ee_sim/src/units/saving/world_save/world_save_tests.rs)
exercises both the adjacent speeds and a class that should be omitted.
It checks acceleration, angular acceleration and inverse speed after
the deferred rules are applied.

## Checking the recordings before scoring

The [local Classic duel runner](../../tools/classic_ai/local_duel.py)
checks both players' ordered `EE-AI` records against the independent
simulation trace before scoring a new or reused match. It strips the
trace prefix and line endings. Both players must appear. Profiling
timings and simulation hashes have separate formats. Keep comparing
ticks when checking a replay.

This caught a write failure in a 150-minute match on seed 1956.
The process completed and the final sample was present, but the game
log diverged at player event 61,361. Rerunning with room for both
files reproduced all 10,544 ticks and every trace line apart from
profiling timings. Discard incomplete recordings and repeat the same
inputs before comparing AI policies. Agreement only checks the events
recorded in both streams.

## First delivery after loading

In a game five rehearsal, the raw simulation trace contained a
15-food deposit on the first tick after loading. The game file
omitted it and the first income sample was zero. The stock already
included the food. All communication tick checksums matched.

The game used to open the file after updating units. Opening the
queue clears the sample counters, so even a deposit made during
that first update could disappear from the totals. The game now
opens the file and writes the roster before running the timers
and units. As before, it takes the economic sample after unit
updates and before AI decisions. A rewind of more than a second
starts a new file.

Both the [save check](../../tools/classic_ai/local_duel.py) and
[changed trials](../../tools/classic_ai/local_trial.py) compare
the resumed file against that run's own player events. Only the
leading `next.load` messages at time zero are specific to the trace.
They have a separate check against each player's saved script and
AI memory. A short replay can finish before both players act.
A fresh match still has to record both.

| Actual save in ms | First update in ms | Delivery in both records and first sample | Matching checks through 405,655 ms |
|---:|---:|:---|---:|
| 276,123 | 276,180 | Player 2, 15 food | 152 |
| 308,506 | 308,563 | Player 1, 15 wood | 114 |
| 363,046 | 363,103 | Player 2, 15 food | 50 |

These windows overlap. The uninterrupted game matched all 476
checks of the earlier executable. Its log matched too after
excluding messages from two extra save requests. The first save
also kept its delivery when seat two switched to the
[berry settlement trial](CLASSIC_BERRY_SETTLEMENTS.md). The
trial and control matched for 97 checks before the strategy changed.

To reproduce, set `out` to an empty directory and `exe` to the
simulator with the logging fix. The script uses the Classic files
from the original benchmark, including the zero-draw marker in
seat two.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
mkdir -p "$out/seat2"
git archive dcf594d996 data/ai/classic_lua | tar -C "$out" -xf -
base="$out/data/ai/classic_lua"
python3 -IB tools/classic_ai/pilots/recovery/copper_roll.py \
    "$base/main.lua" "$out/seat2/main.lua" 0
python3 -IB tools/classic_ai/local_duel.py "$out/game" --exe "$exe" \
    --seed 336257649 --seconds 405 --resources high \
    --incumbent "$base" --candidate "$out/seat2" --candidate-seat 2 \
    --opponent-civ "Kingdom of Israel" --local-player-limits \
    --verify-save-at-ms 276000 308400 363000
python3 -IB - "$out/game" <<'PY'
import json
from pathlib import Path
import sys

src = Path(sys.argv[1])
full = (src / "game.log").read_text().splitlines()
for at, ms, seat, got in [(276000, 276180, 2, "15/0/0/0/0"),
                          (308400, 308563, 1, "0/15/0/0/0"),
                          (363000, 363103, 2, "15/0/0/0/0")]:
    run = src / f"resume-{at}"
    assert json.loads((run / "verified.json").read_text())["at_ms"] + 57 == ms
    rows = (run / "game.log").read_text().splitlines()
    drop, = [r for r in rows if r.startswith(f"EE-AI {ms} p{seat} - deposit ")]
    sample, = [r for r in rows if r.startswith(f"EE-GAME {ms} p{seat} sample ")]
    assert drop in full and " amount=15 " in drop and f" got={got} " in sample
    assert rows[0].startswith("EE-GAME 0 p0 start ") and rows.index(drop) < rows.index(sample)
PY
```

## Changing the other seat after a save

An experiment about the defender can reveal a problem with the
attacker. On map 2773 the defender sent five riders into a group
of 29. The attackers destroyed a wall and lost track of the gap
while fighting the riders. Replaying a different defense also
changed which units reached the wall. We needed to test the
attacker against the original five riders.

[The local trial runner](../../tools/classic_ai/local_trial.py)
now distinguishes two seats. `--control-seat` identifies the player
whose scripts were changed when making the save. It defaults to
`--candidate-seat`, the player to change in this trial. For example,
keep a seat-two economy experiment and change only seat one's siege
script. Use the same executable, data, working tree and logging
options as the original duel. The trial directory must be new.

```bash
python3 -IB tools/classic_ai/local_trial.py "$trial" \
    --exe "$exe" --source "$source" --at-ms "$requested_ms" \
    --control-seat 2 --control "$saved_overlay" \
    --candidate-seat 1 --candidate "$new_siege"
```

If the duel used a common `--incumbent`, pass it here too. The
runner verifies the original seat and script hashes against the
checkpoint. It checks the final manifest and both players' scripts
before starting the simulation. A replacement must change the
selected player and leave the other player unchanged. Shared AI
files stay in place. An experiment with a private `lib/groups.lua`
continues to use a seat-specific module.

[Matched replay scoring](../../tools/classic_ai/pilots/recovery/replay_panel.py)
checks the save against its uninterrupted control, then checks
the scripts, events preceding the decision, random draws and
observation clocks in each branch. A game that ends in victory
can have a different end time. Both games must finish every
requested observation window. A short time limit on just one
branch still invalidates the comparison.
