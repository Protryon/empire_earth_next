# Classic against the game 3 version

The rematch uses two sets of Classic scripts, including each
version of `lib/groups.lua`. The [playtest](CLASSIC_GAME_3.md)
used `6f249e5364`. Here "current" means `a0f71d8ec4`, through the
[emergency defender](CLASSIC_DEFENDER_INCOME.md). Both ran on
the same simulator, `21cd0102dd`. The games all start in
Prehistoric. The [previous comparison](CLASSIC_PLAYTEST_RECHECK.md)
used a different set of scripts, simulator and Low maps.

## The High map

On Continental 1323416794, P1 has the local player limits,
Expansionism and all six spear bonuses. P2 is Byzantine Rome.
These are free-running AI matches. P1 never has to repeat the
human attacks or the decisions it made against the other version.

| Rome against playtest P1 | Playtest Rome | Current Rome |
| --- | ---: | ---: |
| Staffed / completed farms at minute 91 | 1 / 15 | 19 / 19 |
| Gold delivered from 91 to 120 | 45 | 2,723 |
| All deliveries from 91 to 120 | 10,723 | 18,792 |
| Bronze | Still Copper at 150 | 82:59 |
| Dark | Still Copper at 150 | 115:10 |
| Workers at 150 | 5 | 76 |
| Soldiers at 150 | 2 | 14 |
| P1 soldiers at 150 | 152 | 79 |
| Land citizens killed in combat by 150 | 232 | 104 |
| Soldiers lost | 231 | 206 |
| Deposits | 45,933 | 68,274 |
| Military exchange | −130 | +5,370 |
| Raids / town attacks | 3 / 0 | 3 / 1 |
| Extended result | Defeat at 155:39 | Still playing at 240 |

Current Rome's [25-unit attack](results/classic_pressure_sunhigh_push.csv)
turned back after taking casualties. At minute 240 Rome had 99
workers and 32 soldiers against 243 and 117. This is a recovery
with a lot still to do. In the [150-minute scores](results/classic_pressure_sunhigh.csv)
and [extension](results/classic_pressure_sunlong.csv), `control` is
playtest Rome. The extension's paired columns stop at the last
shared sample, just before the original Rome fell. Use `cap_*`
for the surviving side's later position.

Changing P1 alone gave a different answer. Current P1 reached
Bronze at 59:10 and won at 135:17. Playtest P1 reached Bronze
at 74:05 and remained in play at 150. With both seats current,
P1 reached Bronze at 60:59 and Rome at 84:30. The [four pairings](results/classic_pressure_sunseats.csv)
use the simulator report for age times, rounded down to whole
seconds here. The paired score files use the traces and can
differ by a fraction of a second.

| Detail | Change Rome | Change P1 |
| --- | --- | --- |
| Positions | [P2](results/classic_pressure_sunhigh.csv) | [P1](results/classic_pressure_sunplayer.csv) |
| Income windows | [P2](results/classic_pressure_sunhigh_econ.csv) | [P1](results/classic_pressure_sunplayer_econ.csv) |
| Purchases | [P2](results/classic_pressure_sunhigh_spend.csv) | [P1](results/classic_pressure_sunplayer_spend.csv) |
| Distant deaths | [P2](results/classic_pressure_sunhigh_crew_losses.csv) | [P1](results/classic_pressure_sunplayer_crew_losses.csv) |
| Town attacks | [P2](results/classic_pressure_sunhigh_push.csv) | [P1](results/classic_pressure_sunplayer_push.csv) |

The [granary sites](results/classic_pressure_sunhigh-sites.csv) and
[spending through the earlier defeat](results/classic_pressure_sunlong_spend.csv)
also cover P2.

## Low with the seats reversed

For seeds 1153–1168 each version takes each seat once against
the other. At 150 minutes current Classic had three wins and
two defeats. We extended all 27 unfinished games to 240 minutes
and compared each entire original tick history with the start
of its extension. A time limit is an unfinished game.

The [extended results](results/classic_pressure_sunfinal.csv) give current
Classic five wins, four defeats and 23 unfinished games. All
284,688 original tick records for the 27 extensions matched.
Current won on 1154, 1157, 1158, 1162 and 1163. It lost on
1156, 1160, 1162 and 1168. Both players won as P1 on 1162.

Among the 23 unfinished games, current Classic led in worker count
in three, army count in ten and military strength in nine. It
was ahead in age in eight, level in five and behind in ten. On
1161 current P1 still had 244 soldiers against five. On 1165
current P1 had no workers against 243. Neither is a confirmed
victory. The rematch gives little evidence for a win-rate gain.

In these head-to-head games current Classic reached Bronze by
minute 90 in 27 seats against 25 for the playtest version. The
matched comparison below gives a larger difference because the
opponent is held at current Classic on both sides of that test.

## What changed in the same seat

For each mixed game replace the playtest player with current
Classic. Leave its current opponent, map, civilizations, engine
and settings alone. Use the earlier last sample within 150 minutes.
The 16 current self-play controls each contribute both seats, so
these 32 comparisons share games and the opponent can react.
In the Low pairs, `control` is current. The playtest side is
`benchgame3` in the [first seating](results/classic_pressure_sunfirst.csv)
and `benchopp` in the [other](results/classic_pressure_sunopp.csv).

| Totals across the matched seats | Playtest | Current |
| --- | ---: | ---: |
| Bronze by minute 90 | 25 | 30 |
| Bronze by cutoff | 28 | 31 |
| Dark by cutoff | 27 | 30 |
| Citizens killed in combat on land | 2,572 | 1,690 |
| Of those, 25 or more tiles away | 658 | 349 |
| All land worker losses | 3,318 | 2,475 |
| Soldiers lost | 7,071 | 6,518 |
| Military exchange | −24,510 | −2,915 |
| Workers left | 6,224 | 4,004 |
| Soldiers left | 1,532 | 1,681 |
| Raids | 442 | 335 |
| Town attacks / units sent | 18 / 584 | 25 / 745 |
| All deposits | 4,118,967 | 3,426,842 |
| Food | 1,491,206 | 1,394,713 |
| Wood | 1,613,364 | 1,022,281 |
| Stone | 215,674 | 206,803 |
| Gold | 401,691 | 403,054 |
| Iron | 397,032 | 399,991 |
| Wood remaining | 943,554 | 411,652 |
| Food remaining | 450,789 | 467,047 |

The smaller workforce matters. [Worker time](results/classic_pressure_suntime.csv)
fell from 610,034 to 480,928 minutes. Combat deaths per thousand
worker-minutes fell from 4.22 to 3.51. The distant deaths with
repair as the previous job fell from 177 to 65. Spending on
citizens fell from 458,090 to 308,450. These measures cannot
isolate how much came from safer jobs, fewer replacements or
fewer workers exposed in the first place.

Wood accounts for 591,083 of the 692,125 drop in deliveries.
Minutes spent cutting wood fell 38%. Deposits per woodcutter-minute
rose from 6.46 to 6.59. The difference in wood left over was
531,902, about 90% of the wood delivery gap. A large stock across
many towns can coexist with shortages in individual games. Current
Classic also spent 102,953 less wood. The
spending and deposit traces measure different flows. Neither
includes every source of change in inventory.
Gold and iron held up, spending on advances rose from 751,372 to
792,452, and military exchange improved by 21,595 in replacement
costs. The opponent lost fewer citizens too.

Total building losses fell from 1,967 to 1,509, including a fall
from 525 to six unfinished Settlement removals without an enemy
last hit. Completed building losses rose from 892 to 991. The [breakdown by last
hit](results/classic_pressure_sunbuilt.csv) separates completed buildings,
foundations and removals without an enemy last hit. Hospitals
account for 40 of the 93 extra completed buildings with an enemy
last hit. Town Centers rose from 10 to 31 and houses from 32
to 52. A last hit does not establish why a site was lost.

| Other matched evidence | First seating | Opposite seating |
| --- | --- | --- |
| Intervals | [First](results/classic_pressure_sunfirst_windows.csv) | [Opposite](results/classic_pressure_sunopp_windows.csv) |
| Spending | [First](results/classic_pressure_sunfirst_spend.csv) | [Opposite](results/classic_pressure_sunopp_spend.csv) |
| Previous jobs | [First](results/classic_pressure_sunfirst_crew_losses.csv) | [Opposite](results/classic_pressure_sunopp_crew_losses.csv) |
| Attacks | [First](results/classic_pressure_sunfirst_push.csv) | [Opposite](results/classic_pressure_sunopp_push.csv) |

## Reproduction

In Bash from the repository root use the [previous rematch
setup](CLASSIC_PLAYTEST_RECHECK.md#reproduction) through its
`group_base` and `copy_side` definitions, with `play_pressure`,
`set_base`, the frozen `e362e762cc` runner, current readers and a
fresh work directory. For every run use the same release
simulator built at `21cd0102dd`. Save controls and their verified
minute-60 replays for the subsequent trials. The outputs below
omit the `classic_pressure_` prefix.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base a0f71d8ec4
copy_side benchincome
copy_side benchearly
group_base 6f249e5364
copy_side benchgame3
copy_side benchopp
for tag in selfplan benchincome benchearly; do
    seat=2
    if [[ $tag == benchearly ]]; then seat=1; fi
    play_pressure "$work/sunhigh" "$tag" 1323416794 "$seat" 9000
done
for tag in selfplan benchincome; do
    play_pressure "$work/sunlong" "$tag" 1323416794 2 14400
    first="$work/sunhigh/$tag/1323416794/ticks"
    cmp -n "$(wc -c <"$first")" "$first" "$work/sunlong/$tag/1323416794/ticks"
done
group_base a0f71d8ec4
play_pressure "$work/sunmirror" selfplan 1323416794 2 9000
for n in {1153..1168}; do
    play_pressure "$work/earn" selfplan "$n" "$((1+(n%4)/2))" 9000 3600000
    for tag in benchgame3 benchopp; do
        seat=$((1+n%2))
        if [[ $tag == benchopp ]]; then seat=$((3-seat)); fi
        play_pressure "$work/earn" "$tag" "$n" "$seat" 9000
        if grep -q '"outcome": "time-cap"' "$work/earn/$tag/$n/report.json"; then
            play_pressure "$work/sunextra" "$tag" "$n" "$seat" 14400
        fi
    done
done
dir="$work/sunhigh"
tag=benchincome
file="$work/sunhigh"
args=(--label "$tag")
for m in army build civ econ explore ferry main militia research resource sea spears trial_groups tune units walls; do
    args+=(--module "$m.lua")
done
for n in 1323416794; do
    args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$file.csv" --sites "$file-sites.csv"
python3 -I "$p/matched_spending.py" --pre-jobs control "${args[@]}" >"${file}_spend.csv"
inputs=(--scores "$file.csv" "$dir/selfplan" "$dir/$tag")
python3 -I "$p/crew_losses.py" "${inputs[@]}" >"${file}_crew_losses.csv"
python3 -I "$p/push_orders.py" "${inputs[@]}" >"${file}_push.csv"
n=1323416794
python3 -I "$p/economy_windows.py" --seat 2 --game before "$dir/selfplan/$n/game.log" --game after "$dir/$tag/$n/game.log" --window 0 4320 --window 0 4800 --window 0 5460 --window 0 7200 --window 5460 7200 --window 7200 9000 >"${file}_econ.csv"
dir="$work/sunhigh"
tag=benchearly
file="$work/sunplayer"
args=(--label "$tag")
for m in army build civ econ explore ferry main militia research resource sea spears trial_groups tune units walls; do
    args+=(--module "$m.lua")
done
for n in 1323416794; do
    args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$file.csv"
python3 -I "$p/matched_spending.py" --pre-jobs control "${args[@]}" >"${file}_spend.csv"
inputs=(--scores "$file.csv" "$dir/selfplan" "$dir/$tag")
python3 -I "$p/crew_losses.py" "${inputs[@]}" >"${file}_crew_losses.csv"
python3 -I "$p/push_orders.py" "${inputs[@]}" >"${file}_push.csv"
n=1323416794
python3 -I "$p/economy_windows.py" --seat 1 --game before "$dir/selfplan/$n/game.log" --game after "$dir/$tag/$n/game.log" --window 0 4320 --window 0 4800 --window 0 5460 --window 0 7200 --window 5460 7200 --window 7200 8100 >"${file}_econ.csv"
out="$work/sunlong"
positions=()
for n in 1323416794; do positions+=(--pair "$work/sunlong/selfplan/$n" "$work/sunlong/benchincome/$n");done
args=(--label benchincome --module army.lua --module build.lua --module civ.lua --module econ.lua --module explore.lua --module ferry.lua --module main.lua --module militia.lua --module research.lua --module resource.lua --module sea.lua --module spears.lua --module trial_groups.lua --module tune.lua --module units.lua --module walls.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" --pre-jobs control "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
d="$work"
python3 -I - "$p" "$d" >"$work/sunseats.csv" <<'PY'
from pathlib import Path
import sys,json
sys.path.insert(0,sys.argv[1])
import economy_windows,window_pairs,rematch_breakdown
base=Path(sys.argv[2])
order=("sunhigh/selfplan","sunhigh/benchearly","sunhigh/benchincome","sunmirror/selfplan")
folders=[base/k/"1323416794" for k in order]
configs=[json.loads((f/"config.json").read_text()) for f in folders]
earlier,current=configs[0]["common"],configs[3]["common"]
assert earlier!=current and configs[0]["candidate"] is None and configs[3]["candidate"] is None
rows=[]
for folder,cfg in zip(folders,configs,strict=True):
    ref={k:v for k,v in configs[0].items() if k not in ("common","candidate","candidate_seat")}
    assert {k:v for k,v in cfg.items() if k not in ("common","candidate","candidate_seat")}==ref
    assert cfg["local_player_limits"] and cfg["opponent_civ"]=="Byzantine Rome"
    sides=[cfg["common"]]*2
    if cfg["candidate"]:
        sides[cfg.get("candidate_seat",1)-1]=cfg["candidate"]
    labels=[("earlier","current")[[earlier,current].index(code)] for code in sides]
    report=json.loads((folder/"report.json").read_text())
    for seat in (1,2):
        phases=report["epoch_ms"][str(seat)]
        for r in economy_windows.windows(folder/"game.log",seat,[(0,4320),(0,5460),(0,7200),(0,8100)]):
            rows.append(dict(seat=seat,p1=labels[0],p2=labels[1],result=rematch_breakdown.result(report,seat),
                             clock_ms=report["game_ms"],bronze_ms=phases[3] if len(phases)>3 else None,
                             dark_ms=phases[4] if len(phases)>4 else None,**r))
assert len({(r["p1"],r["p2"]) for r in rows})==4
window_pairs.write(sys.stdout,rows)
PY
dir="$work/earn"
tag=benchgame3
file="$work/sunfirst"
args=(--label "$tag")
for m in army build civ econ explore ferry main militia research resource sea spears trial_groups tune units walls; do
    args+=(--module "$m.lua")
done
for n in 1153 1154 1155 1156 1157 1158 1159 1160 1161 1162 1163 1164 1165 1166 1167 1168; do
    args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$file.csv"
python3 -I "$p/matched_spending.py" --pre-jobs trial "${args[@]}" >"${file}_spend.csv"
inputs=(--scores "$file.csv" "$dir/selfplan" "$dir/$tag")
python3 -I "$p/crew_losses.py" "${inputs[@]}" >"${file}_crew_losses.csv"
python3 -I "$p/push_orders.py" "${inputs[@]}" >"${file}_push.csv"
python3 -I "$p/economy_windows.py" "${inputs[@]}" --window 0 2700 --window 2700 4500 --window 4500 6000 --window 6000 6600 >"${file}_windows.csv"
dir="$work/earn"
tag=benchopp
file="$work/sunopp"
args=(--label "$tag")
for m in army build civ econ explore ferry main militia research resource sea spears trial_groups tune units walls; do
    args+=(--module "$m.lua")
done
for n in 1153 1154 1155 1156 1157 1158 1159 1160 1161 1162 1163 1164 1165 1166 1167 1168; do
    args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$file.csv"
python3 -I "$p/matched_spending.py" --pre-jobs trial "${args[@]}" >"${file}_spend.csv"
inputs=(--scores "$file.csv" "$dir/selfplan" "$dir/$tag")
python3 -I "$p/crew_losses.py" "${inputs[@]}" >"${file}_crew_losses.csv"
python3 -I "$p/push_orders.py" "${inputs[@]}" >"${file}_push.csv"
python3 -I "$p/economy_windows.py" "${inputs[@]}" --window 0 2700 --window 2700 4500 --window 4500 6000 --window 6000 6600 >"${file}_windows.csv"
d="$work/earn"
python3 -I - "$p" "$d" "$work" >"$work/suntime.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import granary_pairs,window_pairs,economy_windows
base,out=map(Path,sys.argv[2:])
pairs=[(out/(name+".csv"),base/"selfplan",base/tag)
       for name,tag in (("sunfirst","benchgame3"),("sunopp","benchopp"))]
rows=[]
for pair in granary_pairs.score_pairs(pairs):
    for score,log in pair:
        seat=int(score["seat"])
        end=int(score["last_sample_ms"])
        _,_,sides,_=economy_windows.local_duel.read(log)
        samples=sides[seat]
        i=next(i for i,d in samples.items() if d["ms"]==end)
        activity=lambda k:economy_windows.activity(samples,0,i,k)
        rows.append(dict(seed=score["seed"],seat=seat,policy=score["policy"],end_ms=end,
                         workers=score["workers"],citizen_deaths=score["land_combat_deaths"],
                         worker_minutes=activity("workers"),army_minutes=activity("army"),
                         food_minutes=activity("gather_food"),wood_minutes=activity("gather_wood"),
                         gold_minutes=activity("gather_gold"),iron_minutes=activity("gather_iron"),
                         deliveries=score["deposited"],wood=score["deposited_wood"]))
window_pairs.write(sys.stdout,rows)
PY
d="$work/earn"
args=(--scores "$work/sunfirst.csv" "$d/selfplan" "$d/benchgame3"
      --scores "$work/sunopp.csv" "$d/selfplan" "$d/benchopp")
python3 -I "$p/rematch_breakdown.py" "${args[@]}" >"$work/sunbuilt.csv"
d="$work/earn"
args=(--scores "$work/sunfirst.csv" "$d/selfplan" "$d/benchgame3"
      --scores "$work/sunopp.csv" "$d/selfplan" "$d/benchopp")
python3 -I "$p/rematch_breakdown.py" "${args[@]}" --extended "$work/sunextra" --seconds 14400 >"$work/sunfinal.csv"
```
