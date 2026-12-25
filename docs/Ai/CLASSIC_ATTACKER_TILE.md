# A woodcutter chooses a different tree after loading

On seed 968 an enemy Phalanx hit a citizen and died almost
immediately. More than 24 minutes later the citizen entered a
building. The unit still carried a reference to the Phalanx.
This made two separate issues visible. A reload could change
the attacker's visibility, and a transfer into a building
could count as a loss on the way to a tree.

## A single different order

We ran Low Classic against itself from Prehistoric, saved at
6,480,446 ms and played to minute 119. All three builds
`ba093cef04`, `2e1a94c3c9` and `d4b53524c7` had identical
uninterrupted traces. On each reload 587 communication checks
matched before the first difference. At 6,983,186 ms only the
unit and overall checksums differed.

| Time in ms | What happened |
|---:|---|
| 5,461,970 | Phalanx 33555364 hits citizen 16777387 near 70,67. |
| 5,464,820 | A guard tower kills the Phalanx. |
| 6,480,446 | The save includes the dead attacker as a unit referenced by a survivor. |
| 6,910,568 | Classic sends 16777387 to tree 332. |
| 6,913,646 | The same citizen gets an order to enter building 16779862. |
| 6,913,760 | The citizen leaves the map. Both logs retain the previous attacker's name. |
| 6,913,874 | Only uninterrupted play sends a killer ID to the script and records a loss for 332. |
| 6,976,631 | Another worker dies. Only the original game now counts two recent losses at 332. |
| 6,982,388 | Classic sends 16780588 to tree 365 in continuous play and 332 on reload. |
| 6,982,901 | The worker has different waypoints and positions. |

A [death event](../../crates/ee_sim/src/ai/units_events.rs)
can give Classic the enemy's ID only when the AI can see
the attacker's tile. The raw death trace reports the previous
attacker separately. The original game still had the last
tile at 70,67. A [loaded ghost](../../crates/ee_sim/src/units/saving/world_save/mod.rs)
had the saved coordinates but an empty tile reference.
The loader restored the reference only for exhausted resources.

`013c27381a` restores that reference for a dead attacker as
well. The ghost stays invalid and outside the tile's unit
list. Missing tiles and off-map coordinates stay unlinked.
The [regression test](../../crates/ee_sim/src/units/saving/world_save/world_save_tests.rs)
failed on the earlier loader and passed with the change.
The bytes already in a 0.300 save are sufficient.

## What the loss counter measured

[Scoring](../../tools/classic_ai/territory_rows.py) already
separates off-map removals from combat deaths. Across
[both seats](results/classic_pressure_treealarms.csv) of
[32 original games](CLASSIC_HOME_ORDERS.md),
1,193 of 5,487 citizen removals were off the map. Of those,
130 carried an enemy's name. Nine of the 852
`cutters.loss` messages came from those removals.
Of 523 warning deadlines, four lasted longer than the pair
of most recent on-map losses justified. Four of 2,165
accepted redirects came during that extra time, all on 968.
This calculation holds later losses and orders fixed.
Changing the first order can also change the rest of the game.

## Checks after the fix

The patched build played all three old files through
7,140,506 ms with 772 matching checks each. All six new
files matched too. The uninterrupted controls with the
old scripts and the [new crew rule](CLASSIC_HOME_ORDERS.md)
produced identical traces of 8,369 checks. The loader
restores the original tree order, including the earlier
warning. [The subsequent change to Classic](CLASSIC_TREE_HANDOFF.md)
clears the wood order when the entire crew takes a garrison job.

| New save in ms | Matched checks | Classic scripts |
|---:|---:|---|
| 5,400,581 | 2,035 | Full post |
| 6,480,446 | 772 | Full post |
| 6,840,401 | 351 | Full post |
| 6,900,251 | 281 | Full post |
| 6,960,101 | 211 | Full post |
| 6,480,446 | 772 | Full post plus the crew and return rules |

## Reproduction

Use the Bash setup through `check_game` in the
[save regression](CLASSIC_SAVE_REPLAY.md#reproduction).
Set `bin` to the directory with release executables named
`ee-sim-<commit>`. Use the runner from `e362e762cc` for all
saves. The three original executables should each fail at
the same check. The final loop below uses their existing
saves and compares against their original traces.

```bash
use_classic d4b53524c7
fixed=$bin/ee-sim-013c27381a
for rev in ba093cef04 2e1a94c3c9 d4b53524c7; do
    if check_game "$bin/ee-sim-$rev" "$rev" 968 7140 6480000 >"$work/$rev.log" 2>&1; then
        echo "expected the original divergence"
        exit 1
    fi
    grep -F "differs (7597, 587, ['oos', 'units'])" "$work/$rev.log"
done
check_game "$fixed" post 968 7140 6480000
check_game "$fixed" bracket 968 7140 5400000 6840000 6900000 6960000
use_classic 17d6711a3e
check_game "$fixed" crews 968 7140 6480000
for label in post bracket crews; do
    cmp "$work/d4b53524c7/968/ticks" "$work/$label/968/ticks"
done
cat >"$work/old_save.py" <<'PY'
import argparse
import sys
from pathlib import Path

runner, source, executable, dest = map(Path, sys.argv[1:])
sys.path.insert(0, str(runner.resolve() / "tools/classic_ai"))
import local_duel as duel

args = argparse.Namespace(seed=968, seconds=7140, exe=executable.resolve(), data="build/data-root",
                          civ=None, opponent_civ=None)
dest.mkdir(parents=True)
save = source / "checkpoint-6480000.sav"
resumed = duel.simulate(args, dest, source / "scripts", load=save)
original = duel.copper.read_result(source)
duel.copper.check_load(source, dest, 6480446, seats=(1, 2), engines=duel.ENGINES)
checks = duel.copper.compare(source, dest)
for field in ("game_ms", "outcome", "winners"):
    assert original[field] == resumed[field], field
print(source, "matched", checks, "checks through", resumed["game_ms"])
PY
for rev in ba093cef04 2e1a94c3c9 d4b53524c7; do
    python3 -I "$work/old_save.py" "$runner" "$work/$rev/968" "$fixed" "$work/reload-$rev"
done
```

Use the [full-game controls](CLASSIC_HOME_ORDERS.md#reproduction)
for the warning table. The reader checks which worker left
the map, both update phases, the 90-second repeat window,
the 120-second warning and each accepted gather order.

```bash
p=tools/classic_ai/pilots/recovery
python3 -I "$p/cutter_losses_tests.py"
python3 -I "$p/cutter_losses.py" --warnings "$work/live/selfplan/"{945..960} \
    "$work/pines/selfplan/"{961..976} >"$work/treealarms.csv"
cmp "$work/treealarms.csv" docs/Ai/results/classic_pressure_treealarms.csv
```
