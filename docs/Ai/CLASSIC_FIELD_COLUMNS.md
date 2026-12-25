# What to send with the guns

An attack with a small escort usually needed more infantry first. Once
it had 15 other troops, adding one more gun and infantry together gave
the best exchange and cleared the most positions in our trial.
The [follow-up with ranged recruits](CLASSIC_RANGED_ESCORTS.md)
compares seven options for groups that targeted a tower.

## Try the forces that actually marched

We took the [36 land groups](results/classic_field_columns.csv) with
ranged siege from the [standing force experiment](CLASSIC_STANDING_FORCE.md).
These are the troops in the departure records, including survivors
of earlier battles and units from older ages. We kept the original mix
and order within the front and gun ranks. Every unit started at full
health. These fights isolate composition. They do not reconstruct the
original march, terrain, upgrades, opposing army or formation.

Each group faced two guard towers and 13 defenders in front of a
barracks. The defenders used four riders, five line soldiers and four
shooters of the period. One site had nine wall sections. We ran both
seats at each site and used the same terrain and frontage for all four
versions of the group. Classic controlled both sides for five minutes.
The defender could flank the guns. The three additions each used up to
two engines' list price. The infantry were Phalanxes or Pikemen. Only
Renaissance left any change, less than one soldier.

### Two engines' worth of reinforcements

The [main comparison](results/classic_field_escorts.csv) covers 33
departures. One repeated the same deployment. This leaves 32 distinct
forces in four settings each, or 128 comparisons. A clear requires a
surviving attacker after the fall of the guard and both towers. Killing
the barracks is a separate outcome. Total exchange counts military and
building losses at list prices. The median is the change against the
original force in each matched setting.

| Reinforcements | Clear | Barracks lost | Guns lost / sent | Military exchange | Total exchange | Median change |
|---|---:|---:|---:|---:|---:|---:|
| None | 38 | 25 | 204 / 268 | −72,250 | −52,835 | 0 |
| Infantry | 85 | 55 | 146 / 268 | −19,535 | +23,870 | +385 |
| One gun plus infantry | 80 | 54 | 224 / 396 | −31,995 | +8,620 | +230 |
| Two guns | 65 | 49 | 338 / 524 | −76,655 | −41,240 | −150 |

In the [individual fights](results/classic_field_encounters.csv),
infantry improved total exchange 95 times and hurt it 32 times. Adding
two guns improved it 47 times and hurt it 79 times. More infantry did
cost lives. The reinforced groups lost 1,672 members against 1,329
originally. The 128 positions share game seeds and source armies, so
these counts describe the sampled matchups.

| Original troops other than ranged engines | Settings | Clears as sent | Add infantry | Split | Add guns |
|---|---:|---:|---:|---:|---:|
| 0–9 | 56 | 6 | 24 | 23 | 13 |
| 10–14 | 24 | 7 | 18 | 13 | 12 |
| 15 or more | 48 | 25 | 43 | 44 | 40 |

For the largest escorts the split took 30 barracks, matching two guns
and beating infantry by two. It improved median total exchange by 445,
against 240 for infantry and 55 for guns. The exact threshold still needs
testing. The next check is how often an attack can actually borrow
those soldiers without leaving its workers exposed or losing a good raid.

### Friendly fire

The other [three forces](results/classic_field_splash.csv) used Stone
Throwers or Ballistae. All three already had at least 15 other troops.
They cleared all 12 settings before any reinforcements. Two more guns
improved the number of barracks taken from five to nine. Adding infantry
saved eight of the 16 original engines and gave the best total exchange.

In these [48 encounters](results/classic_field_blasts.csv), the attacking
side dealt 40,564 damage to itself, with 79 lethal hits. The previous
death records had no last attacker for 45 and still remembered a hostile
unit for 34. Twenty-one encounters had at least one unexplained loss.
The engine now records same-owner damage separately as `combat own_hit`
when AI tracing is enabled. The scorer requires a matching loss on that
tick before it credits a lethal hit to friendly fire. Both units must
belong to the deployment and the weapon must be able to cause friendly
damage. A projectile can even hit its own launcher. Enemy damage and
first contact exclude these hits. Unit losses still count in exchange.

The first 576 cases ran on the optimized simulator. We repeated the
528 ordinary cases on that build and the 48 splash cases on a build
with the new trace. All 544,320 prior timestamped AI records matched,
including the simulation checks, after ignoring the new records and
normalizing generated script slot names. The scorer counted each of
16 duplicate battles only once.

## Following orders while the guns are occupied

A soldier with a temporary assignment can have no ordinary target.
The group still treats that as a reason to check whether anyone can
advance. The [experiment](../../tools/classic_ai/pilots/recovery/escort_trials/checkBusy.patch)
skipped that check for soldiers who already had orders for the step.
The question was whether these checks delayed an attack.

We kept the regular siege controller and gave the alternative group
controller to the attacking side. The private copy of the regular
controller reproduced all 72 pilot replays including actions and
checks. We then tested each distinct attack with the original roster
and the two-engine budget spent on infantry. The baseline was the
same 300-second set used above.

Across [256 pairs](results/classic_group_controller.csv), the change
cleared 120 positions against 123, lost 355 guns against 350 and
destroyed 78 rear barracks against 80. The mean change in total
exchange was −33 per fight and the median was zero. Almost all the
loss came from the [original rosters](results/classic_group_rosters.csv).
Keep the current behavior. This test doesn't establish that issuing
fewer movement orders would help.

## Reproduce

Use a simulator with the friendly fire trace. The [roster reader](../../tools/classic_ai/battles/columns.py)
also accepts a verified game panel, both seat directories and the
policy name with `extract PANEL BANK1 BANK2 POLICY OUT.csv`.
It checks the member IDs and epoch at each departure.

```bash
b=tools/classic_ai/battles
rosters=docs/Ai/results/classic_field_columns.csv
out=$(mktemp -d)
for kind in ordinary splash; do
    python3 -IB "$b/columns.py" prepare "$rosters" "$out/$kind.json" --weapons "$kind"
    python3 -IB "$b/run.py" "$out/$kind" --exe "$exe" --jobs 2 --seconds 300 --replay "$out/$kind.json"
    python3 -IB "$b/columns.py" report "$rosters" "$out/$kind" --weapons "$kind"
done

# The two tested compositions, with one pair per distinct deployment.
python3 -IB - "$b" "$out/ordinary.json" "$out/controllers.json" <<'PY'
import json, sys
from dataclasses import replace
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from scenarios import Battle
seen, games = set(), []
for row in json.loads(Path(sys.argv[2]).read_text()):
    game = Battle.read(row)
    if game.label in ("actual", "infantry") and game.encounter() not in seen:
        seen.add(game.encounter())
        games.extend([row, replace(game, order="groups").record()])
assert len(seen) == 256
Path(sys.argv[3]).write_text(json.dumps(games))
PY
trials=tools/classic_ai/pilots/recovery/escort_trials
git show 27927bb664:data/ai/lib/groups.lua >"$out/groups.lua"
patch -F0 "$out/groups.lua" <"$trials/checkBusy.patch"
python3 -IB "$b/run.py" "$out/groups" --exe "$exe" --jobs 2 --seconds 300 \
    --replay "$out/controllers.json" --trial-groups "$out/groups.lua"
python3 -IB "$b/report.py" "$out/groups" --orders classic groups \
    --metrics clear rear_kill guns_lost tower_to_escort guards_lost military_net total_net
```

`by_screen.csv` contains the totals. `by_column.csv` has one row per
distinct encounter. Its column index is zero-based within the selected
subset. For larger, purpose-built armies see the
[fixed-budget comparisons](CLASSIC_TOWN_BATTERIES.md).
