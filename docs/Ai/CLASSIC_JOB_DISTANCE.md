# Which worker should take a vacant plot?

Keep the current choice. Five farmers delivered their first food
18 to 51 game seconds sooner when we picked someone close. In each
case the two workers together brought in exactly as much over the
next three minutes. Saving a walk can still be useful, especially
during a food shortage. This trial answers a narrower question about
swapping **idle workers**, including explorers and gatherers waiting
for a space. It leaves productive workers alone.

## Orders and deliveries

From Copper outside Deathmatch, we looked at the first 12 workers
on the idle list when the first person was over 12 tiles away. We
kept the original check for tower exposure, then checked the new
worker's route for towers and reachability. Distances use squared
tile coordinates. They cannot tell us how long an actual trip takes.

The [observer and swaps](results/classic_pressure_walkfirst.csv) include
the old and new worker IDs, first target, squared distances,
command time, first different simulation sample and both people's
deposits. We checked the two orders against accepted commands for
the **same target** at the first swap. On 1113 the broader farm
rule switched people between nearby plots in the same step. The
first different sample came 12.712 seconds later. The command time
starts the comparison. A load of the intended resource can come
from a later job. Receipts identify the worker and drop site but
do not prove which plot supplied it.

| First swap under the six-tile rule | First load from the selected worker, seconds | Pair deposits in three minutes |
|---|---:|---:|
| 1113, farm | 169 → 118 | 30 → 30 |
| 1116, farm | 140 → 100 | 15 → 15 |
| 1119, farm | 124 → 94 | 30 → 30 |
| 1100, farm | 156 → 114 | 15 → 15 |
| 1092, farm | 146 → 127 | 30 → 30 |
| 1108, farm | Neither delivered food | 0 → 0 |
| 1094, unfinished farm | Neither delivered food | 0 → 0 |
| 1103, quarry | No stone → 11 | 15 → 15 |

On 1103 both people got quarry orders in the new game. Never
attribute the pair's income to the first worker alone. No member
of these eight pairs died in combat during the observation windows.

## Town results

Compare the selected seat with itself from minute 60. Hold the
other Classic, map, civilizations, checkpoint and end sample fixed.
The first three policies require a new squared distance less than
half the old one. The last policy requires a worker within six
tiles and applies to mines, finished farms and construction on
vacant farm plots. Army losses count units. Exchange counts the
opponent's military resources lost less our own.

| Policy and sample | Citizen deaths | Army losses | Workers left | Army left | Deposits | Enemy deposits | Exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Mines, first four](results/classic_pressure_walkcrew.csv) | −22 | +31 | −3 | −24 | −3,774 | −3,314 | +895 |
| [Farms, first four](results/classic_pressure_walkcrew.csv) | −15 | +75 | −27 | +21 | −6,970 | −7,190 | −2,850 |
| [Finished farms, first four](results/classic_pressure_stayclose.csv) | −8 | +55 | −35 | +44 | −9,043 | −860 | −2,245 |
| [Six tiles, first four](results/classic_pressure_stayclose.csv) | −33 | +41 | +22 | +17 | +7,547 | −6,830 | +175 |
| [Six tiles, next four](results/classic_pressure_nearwork.csv) | +33 | −27 | −18 | −9 | −9,938 | −9,471 | +6,320 |
| Six tiles, all eight | 0 | +14 | +4 | +8 | −2,391 | −16,301 | +6,495 |

The six-tile choice ended one epoch lower on 1116. The second
sample includes 77 more deaths on 1094 and 48 fewer on 1103.
These large later changes cannot establish that the farm itself
was unsafe. The immediate paired deliveries failed to show extra
production, so we stopped before spending a fresh 16-game set.
A different question is how to keep a crew on productive work
when two managers issue conflicting orders.

## Reproduction

Use [branch60](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction) and
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction).
Prepare the overlays from this revision.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base 53d0f81f6d
branch60 "$work/shade" worksite 'walkwatch shiftsite shiftfarm stayfield staylocal' '1108 1 106' '1113 1 110' '1116 1 111' '1119 2 112'
group_base e3ad66656c
branch60 "$work/canopy" workaway staylocal '1100 2 120' '1094 1 113' '1092 2 113' '1103 1 115'
field_score walkcrew worksite 'shiftsite shiftfarm' 1108 1113 1116 1119
field_score stayclose worksite 'stayfield staylocal' 1108 1113 1116 1119
field_score nearwork workaway staylocal 1100 1094 1092 1103
a=()
for n in 1108 1113 1116 1119; do
    for tag in walkwatch shiftsite shiftfarm stayfield staylocal; do a+=("$work/worksite/$tag/$n");done
done
for n in 1100 1094 1092 1103;do a+=("$work/workaway/staylocal/$n");done
python3 -I "$p/job_walks.py" "${a[@]}" >"$work/walkfirst.csv"
for name in walkcrew stayclose nearwork walkfirst; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/job_walks_tests.py"
```
