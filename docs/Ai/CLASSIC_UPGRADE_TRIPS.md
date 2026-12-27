# When a town upgrade strands the crew

Classic was sending citizens to the same doorway every few seconds.
On 1100 the Town Center had nine occupants and six vacancies. Of
636 accepted attempts at that occupancy, the first citizen started
at (22,60) on 570 of them. The entrance target was (17,58). On
1101 a settlement stayed one short, with 152 of 215 attempts
starting at (84,64) for (90,68). The game accepted the orders.
Acceptance did not mean another citizen actually got inside.

From Copper, the land economy that hires for available jobs now
pauses retries after two minutes with the same number of vacancies
and at least 20 accepted trips led by someone within ten tiles.
It keeps the upgrade selected and can send another crew once a
minute. A change of target or free space restarts the count. The
two upgrade stages have separate counters. A settlement needed to
get the first town is exempt. Early ages, deathmatch, islands and
planets retain their previous decisions. Look for `promote.wait`
in a playtest log. Existing saves can initialize this state on use.

The [settlement follow-up](CLASSIC_TOWN_TRAFFIC.md#counting-arrivals)
measures what happened when an order in progress could reset this
timer. The timer now counts changes in occupancy. Pending orders still
reserve seats.

## What changed

The [orders by seat](results/classic_pressure_doorcounts.csv) cover both
players after minute 60 in consecutive Pre starts. On 1073–1120
there were 5,576 accepted orders for 993 targets and 7,440 worker
selections including repeats. Only 13 targets exceeded 20 orders.
On 1121–1136 that was seven of 297. High volume alone includes
ordinary trips from distant jobs and upgrades with steady progress.

[Two cases](results/classic_pressure_entrycrew.csv) isolate the first
pause. The observer reproduced the original ticks. Orders and
worker IDs also agree up to the pause. Count all accepted trips to
that target from the pause through minute 149. For deposits and
deaths, take distinct workers sent there in the next minute of the
original game and follow the same IDs on both sides for ten minutes.

| Seed and seat | Near / prior orders | Orders after pause | Worker selections | People | Deposits | Killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1100 P1 | 30 / 42 | 594 → 26 | 1,223 → 56 | 26 | 124 → 751 | 0 → 1 |
| 1101 P2 | 21 / 30 | 185 → 11 | 185 → 11 | 8 | 150 → 330 | 0 → 0 |

Neither site resumed taking deposits or showed another linked
off-map removal after the pause. This frees workers for other jobs.
It leaves the underlying access problem open. A removal soon after
a trip is only a clue to entry, since workers can leave the map for
other reasons.

In [three full starts](results/classic_pressure_nearentry.csv) selected
for repeated orders, both policies reached Bronze three times with
one win and two unfinished games at 150 minutes. At the last common
samples, land citizen combat deaths held at 53, military losses fell
from 709 to 686, workers rose from 514 to 515, and the standing
army rose from 219 to 232. Deposits rose 2,597 to 400,128 and the
opponent gained 3,638. Military exchange improved from −8,815 to
−4,270. Citizen losses moved in opposite directions on the two
affected maps, four fewer on 1100 and four more on 1101.

All [16 further games](results/classic_pressure_foamdoors.csv) had identical
tick files, with 15 reaching Bronze, five wins, one loss and ten
unfinished. This is evidence of limited impact in normal games.
It provides no win-rate estimate for the fix. On 1100 a save
during the pause at 7,350,836 ms replayed all 1,929 remaining ticks.

## Why distinguish short trips

* [An early pause](results/classic_pressure_doorhold.csv) after 45 seconds
  and eight orders changed all five tests. It cost 24 workers and
  seven soldiers at the cutoff despite seven fewer citizen deaths.
* [Waiting longer](results/classic_pressure_doorcool.csv) reduced disruption.
  [Clearing the assignment](results/classic_pressure_doorcrew.csv) allowed
  immediate reselection of a stalled site, with 69 orders after the
  pause on 1101 versus 11 when keeping it selected. The
  [two-minute rule](results/classic_pressure_doorblock.csv) left 1077 and
  1118 unchanged. But on [1104](results/classic_pressure_doorplan.csv) it
  cost a win by the cutoff, and on [1129](results/classic_pressure_foampause.csv)
  it added 26 citizen deaths. In the latter case the three workers
  in the first-minute cohort all died versus one originally.
* A [five-minute delay](results/classic_pressure_doorcycle.csv) let both
  distant crews continue. By the [full cutoff](results/classic_pressure_slowdoors.csv)
  the three towns had eight more dead citizens, ten fewer workers
  and 20 fewer troops, with 664 more deposits. On 1101
  [one later trip](results/classic_pressure_doorwait.csv) coincided with nine
  wood deposited at the settlement and a worker leaving the map.
* On 1104 and 1129 none of the first 59 and 23 attempts began
  nearby. Requiring nearby starts [keeps those trips](results/classic_pressure_entrants.csv)
  and intervenes earlier on 1100 and 1101. The decision uses only
  visible worker and building state.

## Reproduction

Reuse the controls from [blades and branch60](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction) and
[foam](CLASSIC_GUARD_TARGETS.md#reproduction). Load
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction) and
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction).
Prepare overlays from this revision. Run Lua with the game modules
available from the repository root.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base e3ad66656c
branch60 "$work/canopy" entrances 'doorwatch doorhold doorcool doorleave doorplan doorcycle doornear' '1100 1 149' '1101 2 149' '1104 2 142'
branch60 "$work/canopy" entrances doorview '1100 1 124' '1101 2 139' '1104 2 139'
for tag in doorplan doorcycle doornear;do
    save=7350000
    if [[ $tag == doorcycle ]];then save=7540000;fi
    play_pressure "$work/canopy" "$tag" 1100 1 9000 "$save"
    play_pressure "$work/canopy" "$tag" 1101 2 9000
    play_pressure "$work/canopy" "$tag" 1104 2 9000
    case $tag in
        doorplan) label=doorplan ;;
        doorcycle) label=slowdoors ;;
        doornear) label=nearentry ;;
    esac
    sea_score "$label" "$tag" "$work/canopy/selfplan" "$work/canopy/$tag" civ "" 1100 1101 1104
done
group_base 258c8fd9c8
branch60 "$work/blades" entrances 'doorwatch doorhold doorplan' '1077 1 123'
group_base 53d0f81f6d
branch60 "$work/shade" entrances 'doorwatch doorhold doorplan' '1118 2 136'
group_base f08cefafd3
branch60 "$work/foam" entrances 'doorwatch doorplan doorleave doorview doorcycle doornear' '1129 1 149'
for tag in doorplan doornear;do
    for n in {1121..1136};do
        play_pressure "$work/foam" "$tag" "$n" "$((1+(n%4)/2))" 9000
    done
done
sea_score foampause doorplan "$work/foam/selfplan" "$work/foam/doorplan" civ "" {1121..1136}
sea_score foamdoors doornear "$work/foam/selfplan" "$work/foam/doornear" civ "" {1121..1136}
field_score doorhold entrances doorhold 1100 1101 1104 1077 1118
field_score doorcool entrances 'doorcool doorleave' 1100 1101 1104
field_score doorblock entrances doorplan 1100 1101 1104 1077 1118
field_score doorcycle entrances doorcycle 1100 1101 1104 1129
field_score entrants entrances doornear 1100 1101 1104 1129
d="$work"
python3 -I "$p/promotion_delays.py" --controls "$d/blades/selfplan/"{1073..1088} "$d/canopy/selfplan/"{1089..1104} "$d/shade/selfplan/"{1105..1120} "$d/foam/selfplan/"{1121..1136} >"$work/doorcounts.csv"
d="$work/entrances"
args=()
for n in 1100 1101 1104 1077 1118;do
    args+=(--pair "$d/doorwatch/$n" "$d/doorhold/$n")
done
for n in 1100 1101 1104;do
    cmp "$d/doorplan/$n/ticks" "$d/doorcool/$n/ticks"
    test -s "$d/doorview/$n/ticks"
    cmp -n "$(wc -c <"$d/doorview/$n/ticks")" "$d/doorview/$n/ticks" "$d/doorplan/$n/ticks"
    for tag in doorplan doorleave;do args+=(--pair "$d/doorwatch/$n" "$d/$tag/$n");done
done
for n in 1077 1118;do cmp "$d/doorplan/$n/ticks" "$d/doorwatch/$n/ticks";done
python3 -I "$p/promotion_delays.py" "${args[@]}" >"$work/doorcrew.csv"
d="$work/entrances"
args=()
for n in 1100 1101;do args+=(--pair "$d/doorwatch/$n" "$d/doorcycle/$n");done
cmp "$d/doorview/1129/ticks" "$d/doorplan/1129/ticks"
for tag in doorplan doorleave;do args+=(--pair "$d/doorwatch/1129" "$d/$tag/1129");done
python3 -I "$p/promotion_delays.py" "${args[@]}" >"$work/doorwait.csv"
d="$work/entrances"
args=()
for n in 1100 1101;do
    cmp "$d/doorplan/$n/ticks" "$d/doornear/$n/ticks"
    args+=(--pair "$d/doorwatch/$n" "$d/doornear/$n")
done
for n in 1104 1129;do
    for tag in doornear doorcycle;do cmp "$d/doorwatch/$n/ticks" "$d/$tag/$n/ticks";done
done
python3 -I "$p/promotion_delays.py" "${args[@]}" >"$work/entrycrew.csv"
d="$work"
for n in 1100 1101;do cmp "$d/canopy/doorplan/$n/ticks" "$d/canopy/doornear/$n/ticks";done
for tag in doornear doorcycle;do cmp "$d/canopy/selfplan/1104/ticks" "$d/canopy/$tag/1104/ticks";done
for n in {1121..1136};do cmp "$d/foam/selfplan/$n/ticks" "$d/foam/doornear/$n/ticks";done
python3 -I - "$d/canopy" <<'PY'
import json,sys
from pathlib import Path
for name, start, stamp, samples in (("doornear", 7350000, 7350836, 1929), ("doorcycle", 7540000, 7540646, 1707)):
    game = Path(sys.argv[1]) / name / '1100'
    record = json.loads((game / f'resume-{start}/verified.json').read_text())
    assert (record["at_ms"],record["ticks"]) == (stamp,samples)
    waits = [int(l.split()[1]) for l in (game/'game.log').read_text(errors="replace").splitlines()
             if " p1 next next.print classic_lua promote.wait " in l]
    assert len(waits)==1 and waits[0]<stamp<waits[0]+60000
PY
for n in doorcounts doorhold doorcool doorblock doorcrew doorwait doorcycle entrants entrycrew doorplan doorplan_spend foampause foampause_spend slowdoors slowdoors_spend nearentry nearentry_spend foamdoors foamdoors_spend;do
    cmp "$work/$n.csv" "docs/Ai/results/classic_pressure_$n.csv"
done
python3 -I "$p/promotion_delays_tests.py"
lua "$p/promotion_delays_tests.lua" "$work/scripts/doornear/classic_lua/civ.lua"
```
