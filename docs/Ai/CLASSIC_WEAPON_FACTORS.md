# What one weapon can do to a particular target

Lua can now call `ai.damage(attacker_type, target_type)` with two class
names or IDs. The result is the target family's percentage multiplier.
A phalanx and a Sampson both get 100% against a Bronze tower, but only
one can hurt the defenders. A tower gets just 12% against the catapult,
which gets 300% in return.

| Attacker | Citizen | Horseman | Catapult | Bronze tower | Barracks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sampson | 0 | 0 | 0 | 100 | 100 |
| Simple bowman | 100 | 100 | 100 | 25 | 20 |
| Phalanx | 100 | 140 | 100 | 100 | 33 |
| Ram | 0 | 0 | 0 | 100 | 100 |
| Catapult | 100 | 100 | 100 | 300 | 150 |
| Bronze tower | 100 | 100 | 12 | 100 | 12 |

This helps explain the [early tower fights](CLASSIC_SAMPSONS.md).
An escort must handle the guards. To estimate an actual hit, also
apply the [weapon matchup](../../data/db/dbweapontohit.csv) to the
attack strength before armor. A bow against a phalanx gets 100% from
the family table and another 150% from the weapon matchup. The
[reserve test](CLASSIC_RESERVE_CHOICE.md) uses both factors.
Projectile travel, range, reload, movement, repair and difficulty
also affect the outcome. Measure actual combat before
using a prediction to buy units or cancel a raid.

## What changes

[Upstream](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/crossing.c#L99-L133)
looks up each weapon against the transport. The [Lua port](../../data/ai/ageofai/crossing.lua)
already tries this query. When it scans a crossing it now gets the
actual percentage. Remembered ships still contribute half the
estimated rate. Older builds use the previous ship roles and
`ai.can_hurt`. The [crossing test](../../tools/classic_ai/battles/crossing_damage_tests.lua)
checks both paths. Classic later started using the family modifier for
[new target choices](CLASSIC_MIXED_TARGETS.md) in mixed land battles.
[Recruitment](CLASSIC_TABLE_STARTS.md) uses the target's recommended
counter kinds.

The [binding](../../crates/ee_sim/src/ai/units_more.rs) reads the same
[base table](../../crates/ee_sim/src/combat/damage_table.rs) as
`ai.can_hurt`, with the same call budget. The target's family selects
the row. The attacker's ammunition selects the column. The loader
scales integer percentages by 0.01, so the query rounds back to the
nearest integer. Unknown or disabled classes, scenario flare targets,
absent ammunition and out-of-range indices give zero. Query class
types here, never live unit handles. No enemy units are enumerated.

## Reproduce the check

Set `exe` to the new Linux EE-SIM binary and `out` to a fresh output
directory. Run at the repository root with the base data staged at
`build/data-root`.

```bash
set -euo pipefail
python3 -IB tools/classic_ai/battles/weapon_factors.py "$out" --exe "$exe"
```

The [survey](../../tools/classic_ai/battles/weapon_factors.py) chooses
one enabled representative per ammunition value and target family from
[objects](../../data/db/dbobjects.csv), plus flares and example units.
It derives percentages from [the family table](../../data/db/dbfamily.csv)
and checks both functions by class name and numeric ID. Both seats
completed **4,288 pairs each** in the PGO build, covering 67 attackers
by 64 targets, all 63 ammunition values including the missing value
and all 58 families. The run separately checked all 38 disabled
classes and invalid inputs. The first survey used a disabled swordsman
as a representative. The simulator correctly rejected it, and the
survey now uses an enabled representative for that column.
