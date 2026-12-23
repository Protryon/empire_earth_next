# Which improvements repeat on new maps?

We first compared [hospital placement and build limits](CLASSIC_HOSPITAL_SITES.md)
and a [short first move after a raid](CLASSIC_RAID_EXITS.md) on
1169–1184. This page covers the next 16 maps, 1185–1200. Each
starts in Prehistoric on Low, Classic against Classic. Seat 1
gets eight maps and seat 2 gets eight. The control plays
`a0f71d8ec4` on both sides. Each trial changes one policy on
one side. All use the same simulation version and random
civilizations. We also ran each change on the High playtest map.

## A hospital near the guard

The first policy looks near town before searching around
gathering sites. The second does that and limits the number
requested in regular games to one. In both sets of 16, the
guard actually used the new sites, and one hospital avoided
most starts at remote resource centers. A healthy visit means
the soldier reached at least 90% HP. Several visits can belong
to one guard.

| New 16 maps through the earlier shared sample | Current | Placement | Placement and limit of one |
| --- | ---: | ---: | ---: |
| Hospital starts | 104 | 98 | 17 |
| Lost completed / sites to enemy | 31 / 8 | 25 / 11 | 1 / 1 |
| Individual guards sent | 39 | 107 | 68 |
| Visits | 41 | 148 | 98 |
| Ended at 90% HP | 28 | 66 | 48 |
| Ended on timeout | 13 | 74 | 46 |
| Net HP change on visits ending alive | +2,190 | +5,746 | +3,731 |
| Soldier deaths | 2,964 | 2,942 | 3,001 |
| Citizen combat deaths | 937 | 998 | 880 |
| Buildings lost | 775 | 861 | 672 |
| Workers left | 2,070 | 2,011 | 2,147 |
| Soldiers left | 920 | 715 | 607 |
| Enemy workers left | 1,861 | 1,994 | 1,920 |
| Enemy soldiers left | 569 | 657 | 627 |
| Deposited | 1,634,513 | 1,619,917 | 1,648,111 |
| Construction spending | 263,134 | 261,813 | 234,851 |
| Spending on soldiers | 355,518 | 345,418 | 350,177 |
| Military exchange | −4,290 | −16,615 | −23,500 |

Thirteen seats reached both Bronze and Dark in each run. By
minute 150 the control won one, lost two and left 13 unfinished.
Placement alone lost two and left 14 unfinished. With the limit
of one the AI lost one and left 15 unfinished.

Across the two sets of 16, the limit of one reduced hospital
starts from 214 to 31, lifted healthy visits from 40 to 113,
and saved 67 citizens in combat. Its towns deposited 65,643
more, had 230 more workers and lost 94 fewer soldiers. Their
armies still had 185 fewer soldiers left at the matched samples
and military exchange worsened by 12,325. Raw deposits include
resources the town may never use. Exchanges count both armies'
losses at list prices and leave out worker losses.

| Trial | Matched positions | Spending | Hospitals | Treatments |
| --- | --- | --- | --- | --- |
| `wardlive` | [Scores](results/classic_pressure_checknear.csv) | [Purchases](results/classic_pressure_checknear_spend.csv) | [Orders](results/classic_pressure_checknear_orders.csv) | [Visits](results/classic_pressure_checknear_care.csv) |
| `wardsolo` | [Scores](results/classic_pressure_checkcare.csv) | [Purchases](results/classic_pressure_checkcare_spend.csv) | [Orders](results/classic_pressure_checkcare_orders.csv) | [Visits](results/classic_pressure_checkcare_care.csv) |

## Did the cutoffs change the result?

We extended every hospital game with a different result at minute
150 and both policies and control on 1200. That last map had the
largest drop in soldiers with the limit of one. Each of the
[six extensions](results/classic_pressure_checkend.csv) repeated all
10,544 recorded ticks of its earlier run. Times show the winning
or losing seat's clock in minutes and seconds.

| Seed | Current | Placement | Placement and limit of one |
| --- | --- | --- | --- |
| 1191 | Lost 144:48 | Lost 144:48 | Lost 150:04 |
| 1195 | Won 137:47 | Won 155:44 | Won 153:41 |
| 1200 | Won 160:59 | Won 167:03 | Won 204:24 |

On 1191 the single remaining worker did not last five more
seconds. On 1195 the enemy was already out of soldiers. On
1200, the AI with one hospital had 35 soldiers at the limit
against 151 in control. It eventually won with 121, over 43
minutes later than control. These three maps explain 197 of
the 313 missing soldiers at the matched samples. They give
no evidence of a change in winners. Slower wins still matter.
The other unfinished games remain unscored.

## Did the raid result repeat?

The [first move straight home](CLASSIC_RAID_EXITS.md) from
Copper won 1195 about eight minutes earlier. Both versions won
that game and lost 1188 and 1191. Twelve histories changed.
After the first movement decision, deployments are no longer
paired by roster.

| Matched comparison | Current | Change first move |
| --- | ---: | ---: |
| Own citizen combat deaths | 937 | 949 |
| Soldier deaths | 2,946 | 2,896 |
| Own workers / soldiers left | 2,070 / 910 | 2,047 / 698 |
| Enemy workers / soldiers left | 1,894 / 570 | 1,902 / 731 |
| Deposits | 1,619,608 | 1,625,096 |
| Military exchange | −2,830 | −20,830 |
| Raids from Copper | 168 | 140 |
| Enemy citizens killed by raiders | 330 | 385 |
| Of those, recent metal workers | 50 | 77 |
| Enemy buildings destroyed by raiders | 115 | 127 |
| Own soldiers lost after recall | 97 | 92 |
| Enemy soldiers killed after recall | 25 | 19 |

The second set reversed the metal worker loss and army findings
from 1169–1184. Across both, deaths after recall totaled 212
with either order. Retain the normal route. See the [positions](results/classic_pressure_checkraid.csv),
[spending](results/classic_pressure_checkraid_spend.csv),
[raids](results/classic_pressure_checkraid_raid_parties.csv) and
[major attacks](results/classic_pressure_checkraid_push.csv).

## The High playtest map

These are free-running games on 1323416794. Rome plays P2 for
four hours against the [game 3 version](CLASSIC_GAME3_REMATCH.md)
in P1. Each change starts on its own from `a0f71d8ec4`. The other
AI responds to it. Only placement alone lost before the limit,
at 221:36. Its control below stops at the same sample. Times
are game minutes and seconds.

| Rome | Current to 221:30 | Placement | Current to 240 | Limit of one | Raid order |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bronze | 82:59 | 82:59 | 82:59 | 82:08 | 82:59 |
| Dark | 115:10 | 122:11 | 115:10 | 117:37 | 138:55 |
| Middle | 158:40 | 157:28 | 158:40 | 138:43 | 168:48 |
| Deposits | 109,493 | 88,307 | 120,065 | 131,433 | 99,360 |
| Citizen combat deaths | 240 | 360 | 328 | 353 | 385 |
| Soldiers lost | 307 | 295 | 337 | 359 | 354 |
| Workers left | 94 | 0 | 99 | 64 | 1 |
| Soldiers left | 11 | 2 | 32 | 5 | 1 |
| P1 workers left | 241 | 237 | 243 | 243 | 242 |
| P1 soldiers left | 123 | 90 | 117 | 210 | 189 |
| Military exchange | +8,075 | +21,625 | +7,815 | −2,215 | +8,360 |

Placement alone improved the exchange and left Rome without
a workforce. The single hospital gained 11,368 deposits and
advanced to Middle 19:57 sooner. The player still lost 25 extra
citizens in combat and left P1 with 93 extra soldiers. None of
the three versions had a guard visit that ended healthy here.
Placement sent three guards, all lost. The one-hospital and
raid games had no guard orders. The construction decisions
can still affect the outcome without those visits.

| High run | Both players | Purchases | Treatment | Raids |
| --- | --- | --- | --- | --- |
| Placement | [Scores](results/classic_pressure_sunnear.csv) | [Spending](results/classic_pressure_sunnear_spend.csv) | [Visits](results/classic_pressure_sunnear_care.csv) | [Parties](results/classic_pressure_sunnear_raids.csv) |
| Limit of one | [Scores](results/classic_pressure_sunsolo.csv) | [Spending](results/classic_pressure_sunsolo_spend.csv) | [Visits](results/classic_pressure_sunsolo_care.csv) | [Parties](results/classic_pressure_sunsolo_raids.csv) |
| Raid order | [Scores](results/classic_pressure_sunraid.csv) | [Spending](results/classic_pressure_sunraid_spend.csv) | [Visits](results/classic_pressure_sunraid_care.csv) | [Parties](results/classic_pressure_sunraid_raids.csv) |

## Reproduction

Use the [rematch setup](CLASSIC_GAME3_REMATCH.md#reproduction)
including the `sunlong/benchincome` High game, `play_pressure`,
the pinned runner and `21cd0102dd` simulator. Prepare the
[site rules](CLASSIC_HOSPITAL_SITES.md#reproduction) and the
[raid rule](CLASSIC_RAID_EXITS.md#reproduction) with this revision.
Run from the project root in Bash. The output files below omit
the `classic_pressure_` prefix.
bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
export EE_AI_EXP=deposits,spending
group_base a0f71d8ec4
for n in {1185..1200}; do
    seat=$((1+(n%4)/2))
    for tag in selfplan wardsolo wardlive raidlate; do
        play_pressure "$work/finals" "$tag" "$n" "$seat" 9000
    done
done
for spec in '1191 wardsolo' '1195 wardsolo' '1195 wardlive' '1200 selfplan' '1200 wardsolo' '1200 wardlive'; do
    read -r n tag <<<"$spec"
    play_pressure "$work/finalextra" "$tag" "$n" "$((1+(n%4)/2))" 14400
done
mkdir -p "$work/wardsun"
cp -r "$work/sunlong/benchincome" "$work/wardsun/benchincome"
group_base 6f249e5364
for spec in 'wardlive benchward' 'wardsolo benchsolo' 'raidlate benchretreat'; do
    read -r source tag <<<"$spec"
    cp -r "$work/scripts/benchincome" "$work/scripts/$tag"
    cp -r "$work/scripts/$source/classic_lua/." "$work/scripts/$tag/classic_lua/"
    play_pressure "$work/wardsun" "$tag" 1323416794 2 14400
done
out="$work/checkcare"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/selfplan/$n" "$work/finals/wardsolo/$n");done
args=(--label wardsolo --module build.lua --module civ.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/hospital_orders.py" --scores "$out.csv" "$work/finals/selfplan" "$work/finals/wardsolo" >"${out}_orders.csv"
python3 -I "$p/guard_care.py" --scores "$out.csv" "$work/finals/selfplan" "$work/finals/wardsolo" >"${out}_care.csv"
out="$work/checknear"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/selfplan/$n" "$work/finals/wardlive/$n");done
args=(--label wardlive --module build.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/hospital_orders.py" --scores "$out.csv" "$work/finals/selfplan" "$work/finals/wardlive" >"${out}_orders.csv"
python3 -I "$p/guard_care.py" --scores "$out.csv" "$work/finals/selfplan" "$work/finals/wardlive" >"${out}_care.csv"
out="$work/checkraid"
positions=()
for n in 1185 1186 1187 1188 1189 1190 1191 1192 1193 1194 1195 1196 1197 1198 1199 1200; do positions+=(--pair "$work/finals/selfplan/$n" "$work/finals/raidlate/$n");done
args=(--label raidlate --module trial_groups.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/raid_parties.py" --returns --recent-work --scores "$out.csv" "$work/finals/selfplan" "$work/finals/raidlate" > "${out}_raid_parties.csv";wc -l "${out}_raid_parties.csv"
python3 -I "$p/push_orders.py" --scores "$out.csv" "$work/finals/selfplan" "$work/finals/raidlate" > "${out}_push.csv";wc -l "${out}_push.csv"
out="$work/sunnear"
positions=()
for n in 1323416794; do positions+=(--pair "$work/wardsun/benchincome/$n" "$work/wardsun/benchward/$n");done
args=(--label benchward --module build.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

extra=(--scores "$out.csv" "$work/wardsun/benchincome" "$work/wardsun/benchward")
python3 -I "$p/guard_care.py" "${extra[@]}" >"${out}_care.csv"
python3 -I "$p/raid_parties.py" --returns --recent-work "${extra[@]}" >"${out}_raids.csv"
out="$work/sunsolo"
positions=()
for n in 1323416794; do positions+=(--pair "$work/wardsun/benchincome/$n" "$work/wardsun/benchsolo/$n");done
args=(--label benchsolo --module build.lua --module civ.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

extra=(--scores "$out.csv" "$work/wardsun/benchincome" "$work/wardsun/benchsolo")
python3 -I "$p/guard_care.py" "${extra[@]}" >"${out}_care.csv"
python3 -I "$p/raid_parties.py" --returns --recent-work "${extra[@]}" >"${out}_raids.csv"
out="$work/sunraid"
positions=()
for n in 1323416794; do positions+=(--pair "$work/wardsun/benchincome/$n" "$work/wardsun/benchretreat/$n");done
args=(--label benchretreat --module trial_groups.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

extra=(--scores "$out.csv" "$work/wardsun/benchincome" "$work/wardsun/benchretreat")
python3 -I "$p/guard_care.py" "${extra[@]}" >"${out}_care.csv"
python3 -I "$p/raid_parties.py" --returns --recent-work "${extra[@]}" >"${out}_raids.csv"
```
python3 -I - "$p" "$work" >"$work/checkend.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import rematch_breakdown as m,window_pairs
d=Path(sys.argv[2])
rows=[]
for n,tag in [(1191,'wardsolo'),(1195,'wardsolo'),(1195,'wardlive'),(1200,'selfplan'),(1200,'wardsolo'),(1200,'wardlive')]:
    seat=1+n%4//2
    a,old,ticks=m.at_end(d/'finals'/tag/str(n),n,seat)
    assert m.result(old,seat)=='cap'
    b,final,later=m.at_end(d/'finalextra'/tag/str(n),n,seat)
    extra=m.continuation(a,ticks,b,later,14400)
    r=dict(seed=n,seat=seat,policy=tag,prefix=len(ticks),extra=extra,result=m.result(final,seat),end_ms=final["game_ms"])
    for who,p in (("",seat),("enemy_",3-seat)):
        side,=(v for v in final["players"] if v["index"]==p)
        for k in ("citizens","army","buildings","epoch","strength"):
            r[who+k]=side[k]
    rows.append(r)
window_pairs.write(sys.stdout,rows)
PY
```
