# Choosing a reserve against a siege

**Test the composition in play, especially in Dark Age.** Against 46
forces that actually marched in earlier Classic games, changing a few
purchases improved the cost exchange by 126 on average and 60 at the
median. The simple alternative of always buying archers gained 99 and
60. The adaptive rule struggled in Bronze. There is a reason to test
scouted purchases and a reason to keep the fixed-archer comparison.

This is an independent test of the [Age of AI purchasing idea](CLASSIC_AGE_OF_AI_TACTICS.md).
It uses deployments in the real simulator. It does not yet test whether
a town can afford or produce those troops in time.

## Make the choice before the battle

Each town has a barracks, two towers, three infantry per rider and a
fixed mobile budget. Compare keeping that army with three trades.
Seven line troops cost as much as six archers or six javelin throwers
of the chosen era. Four riders pay for eight more infantry. All four
alternatives share the same cleared ground, enemy, facing and initiative.
The footprint includes any vacancies. Prices sum the resources at
face value. Food, metal, wood, training time and population space can
have different values in play.

The [estimate](../../tools/classic_ai/battles/reserve_choice.py) uses
the [unit and family tables](../../tools/classic_ai/battles/scenarios.py)
and [weapon table](../../data/db/dbweapontohit.csv) to estimate direct
hits on level ground. Use the target weapon's row and the source
weapon's column, apply both percentages before armor, round to the
nearest integer and allow a minimum hit of one on susceptible targets.
Divide by reload time. Compare the [damage calculation](../../crates/ee_sim/src/combat/mod.rs)
and [lookup](../../crates/ee_sim/src/combat/damage.rs).

For each mobile class, average damage per second over the opposing
units it can hurt. Multiply by class count. Estimate the delay to fire
from the enemy's longest range using each class's range and speed,
weighted by its damage rate. Divide the time the enemy needs to destroy
the defenders by the time the defenders need to destroy the enemy.
Each time is the firing side's approach delay plus the target's total
health divided by the firing side's damage rate. Choose the highest
ratio. Ties keep the first option, starting with the standing mix.

This ranks complete equal-price rosters. Upstream compares a batch
added to an existing force and normalizes the marginal gain by cost.
The estimate omits upgrades, terrain, target priorities, minimum
range, splash, body blocking, movement while shooting and tower fire.
The battle itself includes the towers and the game's actual combat
rules. An estimated ratio above one is no guarantee of holding.

## Results

Each battle lasts 195 game seconds. The score is attacker cost lost
minus defender cost lost, including buildings. Positive changes favor
the defender. The comparison is always with the standing mix at the
same price. Each setting has four battles. Swapping seats tests order
sensitivity on the same ground.

| Attacks | Settings | Mean gain | Median gain | Better / same / worse | Towers lost | Enemy guns destroyed |
|---|---:|---:|---:|---:|---:|---:|
| Earlier reserve tests | 64 | +225 | +165 | 38 / 2 / 24 | 7 → 4 | 232 → 235 |
| Six fresh formations | 48 | +522.5 | +240 | 33 / 0 / 15 | 38 → 28 | 150 → 161 |
| Recorded Classic marches | 92 | +126 | +60 | 49 / 12 / 31 | 7 → 8 | 168 → 167 |

The first row reuses 256 [guard battles](CLASSIC_GUARD_MIX.md) as a
development sample. Freeze the estimates, then run 192 fresh battles
using two new maps, opposite facings, two budgets and both seats.
The [choices and outcomes](results/classic_reserve_choice.csv) include
all four alternatives. The score columns reverse the original guard
table's attacker perspective. The estimate uses no battle result.

| New attack | Selected change | Mean gain | Always buy archers |
|---|---|---:|---:|
| Swordsmen with bows | Javelins | +104 | −622 |
| Phalanxes, javelins and riders | Archers | +456 | +456 |
| Mounted escort with bows | More infantry | +22 | +40 |
| Chariots and phalanxes | Archers | +1,026 | +1,026 |
| Pikemen with Longbows | Longbows | +752 | +752 |
| Knights, pikemen and Longbows | Longbows | +774 | +774 |

Fixed archers gained 405 on average and 240 at the median on this
set. The rule often chose the same thing. Its direct advantage over
fixed archers was +118 mean and zero median. Most of that difference
came from the swordsmen. These six formations are examples chosen to
stress the rule. Their frequency says nothing about live matches.

## What the scouts can see

For a second check, take all 46 distinct Bronze, Dark and Middle Age
attacks in [the earlier march archive](results/classic_tower_rosters.csv).
Keep each original roster. Match mobile guard spend to the nearest
300 resources, bounded between 1,200 and 3,000. Use era-appropriate
troops at a gap of 16 and width nine. Run both seats, giving 368
more battles. These are new defenses of the recorded formations,
without the original towns or terrain.

| What informed the choice | Mean gain | Median gain | Better / same / worse |
|---|---:|---:|---:|
| All enemy units | +126 | +60 | 49 / 12 / 31 |
| First rank, up to nine escorts | +90 | +22.5 | 47 / 18 / 27 |
| First rank and one gun | +168 | +60 | 48 / 19 / 25 |
| Six randomly sampled members | +113 | +28.8 | 49 / 3 / 40 |
| Always substitute archers | +99 | +60 | 49 / 5 / 38 |
| Always substitute throwers | −8 | 0 | 34 / 15 / 43 |
| Always substitute extra infantry | −151 | −60 | 31 / 9 / 52 |

The [march results](results/classic_reserve_marches.csv) identify the
full pick, front rank and front plus gun with 0/1 flags. The sample
column counts how many of 32 deterministic six-member sightings chose
each variant. Average those choices within each setting before taking
means, medians or signs. These are simulated sightings. They share
the same battles. More samples do not add independent observations.

| Epoch | Settings | All visible mean / median | First rank plus gun mean / median | Fixed archers mean / median |
|---|---:|---:|---:|---:|
| Bronze | 32 | −45 / −60 | +38 / 0 | −92 / −60 |
| Dark | 22 | +400 / +210 | +400 / +210 | +351 / +210 |
| Middle | 38 | +111 / +60 | +144 / +30 | +113 / +60 |

On the recorded attacks, full knowledge beat fixed archers by just
27 resources on average with a median of zero. The advantage of
seeing one gun over seeing the whole army may reflect imperfections
in the estimate. Each extra gun increases firing power even when a
wall, approach angle or crowded firing line limits its shots. Measure
that before making the one-gun approximation permanent.

## Reproduce

Use the [battle runner](CLASSIC_BATTLES.md) with the simulator whose
SHA-256 starts with `ad6d5443232b`, the game data overlay and the
battle scripts from this report. Set `exe` to the absolute binary path
and `out` to a fresh absolute directory. The original campaign used
the Lua scripts at `2fc6ff195d`. The report commands validate the
planned choices, maps, participants, prices and duration.

```bash
set -euo pipefail
b=tools/classic_ai/battles
r=docs/Ai/results
mkdir -p "$out"
python3 -IB "$b/reserve_choice.py" prepare "$out/new.json" "$out/decisions.json"
python3 -IB "$b/reserve_marches.py" "$r/classic_tower_rosters.csv" "$out/partial.json" --prepare "$out/marches.json"
for set_name in new marches; do
    python3 -IB "$b/run.py" "$out/$set_name" --exe "$exe" --jobs 2 --seconds 195 --replay "$out/$set_name.json"
done
python3 -IB "$b/reserve_choice.py" report "$out/new" "$r/classic_guard_rosters.csv" "$out/decisions.json" "$out/new.csv"
python3 -IB "$b/reserve_marches.py" "$r/classic_tower_rosters.csv" "$out/partial.json" --report "$out/marches" --out "$out/marches.csv"
cmp "$out/new.csv" "$r/classic_reserve_choice.csv"
cmp "$out/marches.csv" "$r/classic_reserve_marches.csv"
```
