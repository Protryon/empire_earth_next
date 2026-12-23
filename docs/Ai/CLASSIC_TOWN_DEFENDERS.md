# A hospital near the guard and the cost of rebuilding

Classic now requests at most one hospital in regular games. From
Copper onward it tries a safe site with room around it within 12
tiles of town. If space is tight it checks the footprint on rings
5 through 11. The existing search around centers remains available.
The change leaves existing hospitals and Deathmatch alone.

In the [first 16 games](CLASSIC_HOSPITAL_SITES.md) and
[16 more maps](CLASSIC_HOME_HOSPITALS.md) this reduced starts
from 214 to 31 and increased visits ending at 90% health from
40 to 113. Across the shared samples the AI had 230 more workers,
deposited 65,643 more and lost 67 fewer citizens in combat and
94 fewer soldiers. It also had 185 fewer soldiers left and gave
up 12,325 in military exchange. Two extended victories took longer.
The repeatable gain is access to healing at lower construction cost.
These games cannot establish a win rate improvement.

## Can a second check for emergency spending help?

We retested the [emergency order rules](CLASSIC_EMERGENCY_QUEUES.md)
on top of the hospital. Each of 1185–1200 starts in Prehistoric
on Low with random civilizations, Classic against Classic. Seat
`1 + (seed % 4) // 2` changes. Both sides otherwise use
`a0f71d8ec4` on simulator `21cd0102dd`. Scores use the earlier
shared sample in each pair. A deposit counts even when never spent.

With fewer than four defenders and a stronger threat, `lastcare`
allows a further purchase if the next epoch is distant, using
up to half of recent income per reserve material, even the
slowest one. Only 1194 and 1199 changed. They made 17 and 7
extra purchases. In the ten minutes after the first order, views
with no soldiers fell from 35 to 2. Citizen combat deaths fell
from 39 to 23 and deposits rose from 18,626 to 20,111.

By the matched endpoints this saved five citizens at the cost
of nine more soldier deaths, 19 fewer workers, 27 fewer soldiers,
one fewer advance, 1,429 fewer deposits and 1,970 less military
exchange. Net advantage rose 2,741. Both versions lost one and
left 15 undecided by minute 150. Ignoring ships from Bronze in
the emergency check (`dockcare`) produced identical tick histories
to `lastcare` on all 16. Both spending changes remain experiments.

| Comparison | Results | Spending | Other evidence |
| --- | --- | --- | --- |
| One hospital to `lastcare` | [Positions](results/classic_pressure_townplus.csv) | [Costs](results/classic_pressure_townplus_spend.csv) | [Orders](results/classic_pressure_townplus_orders.csv) |
| `lastcare` to `dockcare` | [Positions](results/classic_pressure_townport.csv) | [Costs](results/classic_pressure_townport_spend.csv) | Same ticks |
| Original to `dockcare` | [Positions](results/classic_pressure_townfresh.csv) | [Costs](results/classic_pressure_townfresh_spend.csv) | [Starts](results/classic_pressure_townfresh_orders.csv) and [visits](results/classic_pressure_townfresh_care.csv) |

Against the original, the combined version raised visits from
41 to 95 and healthy visits from 28 to 44. Citizen combat deaths
fell from 937 to 875, soldier deaths rose from 2,964 to 3,010,
workers rose from 2,070 to 2,128 and troops fell from 920 to 580.
Buildings lost fell from 775 to 664. Deposits rose from 1,634,513
to 1,646,682 while military exchange fell from −4,290 to −25,470.

## High resources on the playtest map

On continental seed 1323416794 P1 plays `6f249e5364` with
the playtest perks and P2 plays Rome. The short control and
one-hospital games repeated the tick histories through minute
150 of the [longer runs](CLASSIC_HOME_HOSPITALS.md).

| P2 by minute 150 | Epoch | Workers | Troops | Deposits | Citizen combat deaths | Costs |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Original | Dark | 76 | 14 | 68,274 | 104 | Control |
| [One hospital](results/classic_pressure_ready_benchsolo.csv) | Middle | 96 | 38 | 74,815 | 117 | [Costs](results/classic_pressure_ready_benchsolo_spend.csv) |
| [Extra orders alone](results/classic_pressure_ready_benchhelp.csv) | Dark | 80 | 15 | 69,429 | 96 | [Costs](results/classic_pressure_ready_benchhelp_spend.csv) |
| [Combined with ship check](results/classic_pressure_ready_benchfull.csv) | Bronze | 87 | 21 | 67,889 | 112 | [Costs](results/classic_pressure_ready_benchfull_spend.csv) |

The combined policy bought four emergency javelins between
101:03 and 103:38. Each used 30 gold while gold was the slow
resource. One hospital alone reached Middle at 138:43.
A different order can change the rest of the game. The delay
cannot all be attributed to those 120 gold.

## Reproduction

Use the [16 paired controls and High scripts](CLASSIC_HOME_HOSPITALS.md#reproduction)
and the [emergency experiments](CLASSIC_EMERGENCY_QUEUES.md#reproduction)
including the same runner and `21cd0102dd` simulator. Run from
the repository root in Bash. The short High runs use the same
old P1 in all four games. The outputs omit the `classic_pressure_`
prefix.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
export EE_AI_EXP=deposits,spending
group_base a0f71d8ec4
for pair in "lastfour lastcare" "dockfour dockcare"; do
    read -r source tag <<<"$pair"
    cp -r "$work/scripts/wardsolo" "$work/scripts/$tag"
    cp "$work/scripts/$source/classic_lua/units.lua" "$work/scripts/$tag/classic_lua/"
    for n in {1185..1200}; do
        play_pressure "$work/finals" "$tag" "$n" "$((1+(n%4)/2))" 9000
    done
done
group_base 6f249e5364
for spec in "lastfour benchhelp" "dockcare benchfull"; do
    read -r source tag <<<"$spec"
    cp -r "$work/scripts/benchincome" "$work/scripts/$tag"
    cp -r "$work/scripts/$source/classic_lua/." "$work/scripts/$tag/classic_lua/"
done
for tag in benchincome benchsolo benchhelp benchfull;do
    play_pressure "$work/sendout" "$tag" 1323416794 2 9000
done
out="$work/townplus"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/wardsolo/$n" "$work/finals/lastcare/$n");done
args=(--label lastcare --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
python3 -I "$p/budget_alarms.py" --urgent --games "$out.csv" "$work/finals/wardsolo" "$work/finals/lastcare" >"${out}_orders.csv"
out="$work/townport"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/lastcare/$n" "$work/finals/dockcare/$n");done
args=(--label dockcare --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
out="$work/townfresh"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/selfplan/$n" "$work/finals/dockcare/$n");done
args=(--label dockcare --module build.lua --module civ.lua --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
opts=(--scores "$out.csv" "$work/finals/selfplan" "$work/finals/dockcare")
python3 -I "$p/hospital_orders.py" "${opts[@]}" >"${out}_orders.csv"
python3 -I "$p/guard_care.py" "${opts[@]}" >"${out}_care.csv"
d="$work/sendout"
n=1323416794
for tag in benchsolo benchhelp benchfull;do
    args=(--label "$tag" --pair "$d/benchincome/$n" "$d/$tag/$n")
    if [[ $tag != benchhelp ]];then args+=(--module build.lua --module civ.lua);fi
    if [[ $tag != benchsolo ]];then args+=(--module units.lua);fi
    out="$work/ready_$tag"
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
done
for tag in benchsolo benchincome;do
    ticks="$d/$tag/$n/ticks"
    cmp -n "$(wc -c <"$ticks")" "$ticks" "$work/wardsun/$tag/$n/ticks"
done
```
