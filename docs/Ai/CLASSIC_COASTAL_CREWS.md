# When a ship hits a boat near land

Classic can keep a shore crew working when a ship hits a boat
away from town. We kept this change for the immediate behavior of
the affected workers. The full games gave mixed military results.

## Which workers leave

Classic already withdraws a smaller group near home.
From Copper outside Deathmatch, when the victim is a boat and a
warship's range is known, a worker still runs if within four tiles
of the victim. Between four and eight tiles, a worker runs only if
within the attacker's range plus two tiles, measured from where it
fired. This allows for movement after the hit. The position can go
stale during the 30-second alert. A later attack can create its own
zone, and any overlapping zone can still pull a worker.

We kept the other rules. Near town the recall still reaches four
tiles. Missing weapon data or an older save with an ordinary wide
zone gives the previous eight. A hit on a citizen, soldier or
warship still creates the old zone. The economy still avoids new
jobs within ten tiles. Boat orders are unchanged.

The [Lua regression](../../tools/classic_ai/pilots/recovery/coastal_crews_tests.lua)
exercises both boundaries, garrisoned workers, a second danger
zone, a hit on a citizen, older memory and the pre-Copper and
Deathmatch rules. Distances use integer coordinates and hundredths
of a tile. An early trial stored a floating point square from Lua's
power operator. The save check rejected it. We discarded those
trials and used integer multiplication. A new save at 3,437,415 ms
on 1115, inside the first changed alert, verified all 121 subsequent
tick records. Its uninterrupted run matched the longer game.

## Checking the first decision

We matched each retreat to a successful move and its actual worker
IDs. The first differing move had to remove a subset of workers
within 31.1 seconds of a wide naval zone, allowing one AI step after
the zone's nominal lifetime. The first changed tick had to follow
that order within one second. We then counted the **same people**
in both histories even if they later changed jobs. A withdrawal
can be useful even if the worker survives in both games.

In [16 Prehistoric starts](results/classic_pressure_beachcrew.csv), 11
games changed. At the [first changed order](results/classic_pressure_beachfirst.csv)
in each, a total of 59 workers kept their assignments.

| Those 59 workers | Existing | Revised |
|---|---:|---:|
| Deposited in one minute | 45 | 383 |
| Combat deaths in one minute | 1 | 0 |
| Deposited in ten minutes | 2,763 | 3,258 |
| Combat deaths in ten minutes | 2 | 1 |

On 1111 alone, 21 workers accounted for 363 of the 495 additional
resources after ten minutes. On 1107, eight workers deposited 99
less. Across the full matched intervals there were 1,282 danger
recalls with 3,066 selections before, 1,162 with 2,815 selections
after. These totals include other alerts and repeat selections.
The regular log identifies naval zones and their radius. The
extra observer in the earlier replays also identifies the victim.

## Game results and limitations

All comparisons are Classic against Classic. We changed only the
designated seat and scored both sides through the last shared sample
for each pair. Citizen deaths are land combat deaths. Deposits
exclude starting resources. Military exchange is enemy military
replacement cost lost minus our own. Positive changes in deaths
mean more deaths.

| Trial | Games | Changed | Citizen deaths | Military deaths | Workers | Army | Deposits | Enemy deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [Always four tiles for boats](results/classic_pressure_coastboats.csv) | 4 | 4 | +38 | +29 | −67 | +76 | +4,166 | −22,035 | +1,085 |
| [Also check ship range](results/classic_pressure_coastshot.csv) | 4 | 3 | −44 | −44 | +16 | +72 | +5,827 | −14,369 | +4,905 |
| [Range check in four more towns](results/classic_pressure_shoreline.csv) | 4 | 2 | −58 | −42 | +67 | −7 | +17,517 | −304 | +5,140 |
| [Prehistoric starts](results/classic_pressure_beachcrew.csv) | 16 | 11 | +8 | +65 | +37 | −33 | +18,292 | +6,530 | −7,620 |

The first two rows share positions. The blunt four-tile version
cost 50 extra citizens on 1084. The range check left that game
unchanged. Extending the rule to a hit on a warship gave identical
results on those four replays, so we kept it specific to boats.
The [first](results/classic_pressure_coastfirst.csv) and
[second](results/classic_pressure_shorefirst.csv) replay groups were
selected for naval activity. Two games, 1077 and 1103, account for
more than the entire reduction of 102 citizen deaths there.

The 16 new maps used 1105–1120 and the seats from the
[backup defender test](CLASSIC_BACKUP_DEFENDERS.md).
Both policies reached Bronze 16 times and Dark 15 times.
Middle fell from nine to eight at the cutoff.
Food deposits rose by 8,812. Map 1115 added 23,011 deposits and
saved 52 citizens. The other 15 together deposited 4,719 fewer
resources and lost 60 more citizens. See also
[spending](results/classic_pressure_beachcrew_spend.csv).

At 150 minutes the incumbent had two wins and the new policy one,
with all other games unfinished. On 1110 Classic had 164 workers
and 55 soldiers against eight workers and two soldiers at the cap.
Extending this game reproduced every tick through 150 minutes and
ended in victory at 158:02, compared with 142:15 before. That
delay and the weaker exchange deserve attention. The extension
does not change the fixed-cutoff score. This test supports a more
selective withdrawal. It does not establish a higher win rate.

## Reproduction

Use [branch60 and blades](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction),
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction) and
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction). Build the
overlays from this revision. Reuse the original self-play controls.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base 258c8fd9c8
branch60 "$work/blades" seaescape 'coasthitwatch coastboats' '1076 1 146' '1077 1 142' '1084 1 140' '1088 1 145'
branch60 "$work/blades" shotrange 'coastshot coastguard' '1076 1 146' '1077 1 142' '1084 1 140' '1088 1 145'
field_score coastboats seaescape coastboats 1076 1077 1084 1088
field_score coastshot shotrange 'coastshot coastguard' 1076 1077 1084 1088
args=()
for n in 1076 1077 1084 1088; do
    args+=(--group "$work/seaescape/"{coasthitwatch,coastboats}/"$n" "$work/shotrange/"{coastshot,coastguard}/"$n")
done
python3 -I "$p/coastal_crews.py" "${args[@]}" >"$work/coastfirst.csv"
group_base e3ad66656c
branch60 "$work/canopy" shoreline 'shorelinewatch shoreline' '1096 1 142' '1102 2 140' '1103 1 146' '1092 2 143'
field_score shoreline shoreline shoreline 1096 1102 1103 1092
args=()
for n in 1096 1102 1103 1092; do args+=(--group "$work/shoreline/"{shorelinewatch,shoreline}/"$n"); done
python3 -I "$p/coastal_crews.py" "${args[@]}" >"$work/shorefirst.csv"
group_base 53d0f81f6d
shade=$work/shade
for n in {1105..1120}; do play_pressure "$shade" beachcrew "$n" "$((1+(n%4)/2))" 9000; done
sea_score beachcrew beachcrew "$shade/selfplan" "$shade/beachcrew" militia "" {1105..1120}
python3 -I "$p/coastal_crews.py" --direct "$work/beachcrew.csv" "$shade/selfplan" "$shade/beachcrew" >"$work/beachfirst.csv"
play_pressure "$work/shorecheck" beachcrew 1115 2 3540 3437000
play_pressure "$work/shorecheck" beachcrew 1110 2 11700
python3 -I - "$work" <<'PY'
import json,sys
from pathlib import Path
base=Path(sys.argv[1])
for n in (1110,1115):
    existing=base/'shade/beachcrew'/str(n)
    repeated=base/'shorecheck/beachcrew'/str(n)
    short,long=(existing,repeated) if n==1110 else (repeated,existing)
    ticks=(short/'ticks').read_bytes()
    assert ticks and (long/'ticks').read_bytes().startswith(ticks)
    if n==1110:
        result=json.loads((repeated/'report.json').read_text())
        assert result['winners']==[2] and result['game_ms']==9482351
    else:
        check=json.loads((repeated/'resume-3437000/verified.json').read_text())
        assert check['at_ms']==3437415 and check['ticks']==121
print("Checked the active recall save and the extended match")
PY
for name in coastboats coastshot coastfirst shoreline shorefirst beachcrew{,_spend} beachfirst; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/coastal_crews_tests.py"
lua "$p/coastal_crews_tests.lua" "$work/scripts/beachcrew/classic_lua/militia.lua"
```
