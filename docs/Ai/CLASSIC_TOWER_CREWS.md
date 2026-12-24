# Defending a crew under its own towers

**Keep the workers at their jobs when every raider is in range.** In
six towns where this changed the first response, the same 30 workers
deposited 1,077 resources instead of 809 over the next ten minutes or
until the game stopped. The towns lost 22 citizens to enemy action
over that interval, down from 52. The advantage narrowed later and
neither side won an additional game.

## The decision

Classic already counted the strength of nearby towers when deciding
whether to stand and fight. When picking the smallest force to send,
it counted only soldiers, then added enough citizens to make up the
difference. It could order a whole group off a mine to fight a lone
raider standing under a tower.

From Copper on in regular games, the [militia](../../data/ai/classic_lua/militia.lua)
still checks the strength of the raid and dispatches soldiers. It
leaves the civilians alone if all these conditions hold.

* Only one or two raiders are present. The force estimate agrees with
  the visible count.
* Each raider is in range of at least one completed armed tower
  within 12 tiles of the hit. Two towers may cover different targets.
  The check uses the tower's current range, including upgrades.
* Each covering tower can hurt its target. [The last check](../../tools/classic_ai/pilots/recovery/guardshot.patch)
  matters for classes immune to a particular weapon.

Classic can still withdraw a crew when it would lose the fight.
The rule leaves the large-raid response, ship response, earlier ages,
Deathmatch and games with tower support disabled alone. Being in
range does not guarantee that a tower fires at a particular enemy.

## From saved positions

We first limited the number of workers sent under tower cover to
twice the number of raiders, less the soldiers sent. We also tried
leaving the entire crew alone. The four additional positions tested
only the latter. The changes below use matched windows from minute
60 and the same randomized civilizations and opponent in each pair.

| [First four](results/classic_pressure_covertwo.csv) and [next four](results/classic_pressure_covermore.csv) | Citizen combat deaths | Final workers | Final soldiers | Soldiers lost | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| Limit to two per raider, first four | +16 | −11 | −6 | +9 | +4,084 | +2,840 |
| Leave crew alone, first four | −12 | +9 | −6 | +67 | +9,812 | −4,080 |
| Leave crew alone, next four | −47 | −9 | +8 | −20 | +2,610 | +3,000 |

On 1077, 34 fewer citizens died in combat but the town finished
with 28 fewer workers. Workers hired and workers surviving are
different measures. The experiment did not set a new hiring target.

## Sixteen fresh Prehistoric starts

One seat used the new rule against Classic from `e3ad66656c`.
The unchanged pair used that version in both seats. The checks
with [range alone](results/classic_pressure_guardcrew.csv) and with
[range and weapon eligibility](results/classic_pressure_guardshot.csv)
produced identical simulation samples in all 16 games. These are
the same games and count once. The [Lua fixtures](../../tools/classic_ai/pilots/recovery/militia_counts_tests.lua)
include an immune target, a partially covered pair and overlapping
towers.

The [first dispatches](results/classic_pressure_guardshot_first.csv)
account for all six changed games. We followed the IDs of the
workers ordered to attack in the original through the next minute.
Two died before and one after. We also counted what those same
workers deposited, and total citizen combat losses and deposits
for their side, in the next ten game minutes. Seed 1097 had only
174 seconds left. The `eligible` column counts nearby candidates,
not the people actually ordered into combat.

| Seed | Workers kept on the job | Crew deposits before → after | Town losses before → after | Town deposit change |
|---|---:|---:|---:|---:|
| 1095 | 3 | 144 → 177 | 0 → 0 | +326 |
| 1096 | 4 | 155 → 270 | 14 → 1 | +383 |
| 1097 | 8 | 15 → 15 | 14 → 7 | +17 |
| 1100 | 4 | 225 → 150 | 2 → 1 | −15 |
| 1101 | 6 | 195 → 285 | 9 → 6 | +65 |
| 1104 | 5 | 75 → 180 | 13 → 7 | +85 |
| **Total** | **30** | **809 → 1,077** | **52 → 22** | **+861** |

The total combat losses include other workers and subsequent raids.
Only the dispatch itself and the identities of the workers taken off
duty are directly comparable at the decision.

| Across all 16 games, through the earlier end or minute 150 | Before | After |
|---|---:|---:|
| Wins / losses / timeouts | 1 / 1 / 14 | 1 / 1 / 14 |
| Reached Bronze | 15 | 15 |
| Citizen combat deaths | 851 | 846 |
| Workers | 2,109 | 2,117 |
| Soldiers | 992 | 1,019 |
| Soldiers lost | 3,019 | 2,978 |
| Own deposits | 1,594,377 | 1,609,942 |
| Enemy deposits | 1,600,199 | 1,617,891 |
| Military exchange | +14,765 | +1,270 |

The largest reversal came on 1104. All five workers were still alive
after a minute. The last covered fight was at 82:38, four minutes
after the first. By the matched cutoff the town had lost 69 extra
citizens in combat. It lost the game in both versions, 6:46 sooner
with the change. On 1100 our deposits rose by 13,709 and the
opponent's by 23,936. The military exchange deteriorated across
the set because the enemy lost 76 fewer soldiers. The two sides
of that exchange use replacement costs. [Spending](results/classic_pressure_guardshot_spend.csv)
and [the earlier version](results/classic_pressure_guardcrew_spend.csv)
track what the player actually paid. The [range-only dispatches](results/classic_pressure_guardcrew_first.csv)
give the same short-term figures. The evidence supports a specific
improvement to how crews respond under cover. Long-run gains against
an opponent remain uncertain.

## Reproduction

Use the [tower assault setup](CLASSIC_TOWER_ASSAULTS.md#reproduction)
with its `branch60` and `blades` controls, [field_score](CLASSIC_FIELD_SAFETY.md#reproduction)
and [sea_score](CLASSIC_FISHING_SEAS.md#reproduction). Build the
overlays from this revision. The 16 new controls also save and
verify a minute-60 checkpoint for later experiments.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base 258c8fd9c8
blades=$work/blades
branch60 "$blades" covering 'towertwo towernone' '1078 2 145' '1081 1 138' '1082 2 113' '1083 2 140'
branch60 "$blades" covering towernone '1074 2 144' '1075 2 143' '1077 1 142' '1084 1 140'
field_score covertwo covering 'towertwo towernone' 1078 1081 1082 1083
field_score covermore covering towernone 1074 1075 1077 1084
group_base e3ad66656c
canopy=$work/canopy
for n in {1089..1104}; do
    seat=$((1+(n%4)/2))
    play_pressure "$canopy" selfplan "$n" "$seat" 9000 3600000
    for tag in guardcrew guardshot; do
        play_pressure "$canopy" "$tag" "$n" "$seat" 9000
    done
    cmp "$canopy/"{guardcrew,guardshot}/"$n/ticks"
done
for tag in guardcrew guardshot; do
    sea_score "$tag" "$tag" "$canopy/selfplan" "$canopy/$tag" militia "" {1089..1104}
    python3 -I "$p/militia_decisions.py" --covered "$work/$tag.csv" "$canopy/selfplan" "$canopy/$tag" >"$work/${tag}_first.csv"
done
for name in covertwo covermore guard{crew,shot}{,_spend,_first}; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/militia_decisions_tests.py"
lua "$p/militia_counts_tests.lua" "$work/scripts/guardshot/classic_lua/militia.lua" cover
```
