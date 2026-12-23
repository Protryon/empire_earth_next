# The first order out of a raid

Classic's land raids withdraw when the combined hit points
times attack of visible soldiers and armed buildings within ten
tiles exceeds 150% of the group's own strength. That order clears
its target list and immediately starts a forced move home. The
[earlier return experiment](CLASSIC_RAID_RETURNS.md) changed how
long the party went without routing after the commander noticed
the retreat. This test changes the very first move.

## How much was lost coming home?

In [16 Classic games](results/classic_pressure_raidfight.csv) starting
in Prehistoric, both sides used `a0f71d8ec4`. From Copper onward
we tracked 251 raids. The rosters killed 712 citizens, including
81 working gold or iron or whose latest deposit within five
minutes was metal. There were 198 withdrawal orders, 194 raids
ended with a completed escape and 11 raids were still open at the
cutoff. Returning in the log means the soldier was still in the
party when it was released. It does not require every soldier to
stand at the rally point.

| Fighting by raid members | Own soldiers lost | Enemy soldiers killed | Own cost | Enemy cost | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before withdrawal or no withdrawal | 764 | 779 | 57,705 | 58,270 | +565 |
| After the order | 165 | 19 | 12,830 | 1,465 | −11,365 |
| Whole raid | 929 | 798 | 70,535 | 59,735 | −10,800 |

Exchange is the enemy's military replacement cost lost less
our own. Citizen and building damage, missed work and the rest of
the army matter separately. We stop counting a party when it
disbands or the observation ends.

## Was it right to leave?

We [observed 83 orders](results/classic_pressure_raidpressure.csv)
in 14 selected windows from minute 60. All repeated the original
tick history through the stop. Each observation also matched the
group number, time and both strength estimates in the original
game. These parties lost 108 soldiers worth 9,040 after recall.

* Adding all other friendly soldiers within eight tiles would
  change four decisions. Restrict that to soldiers attacking
  and it changes three. Require them to attack the same visible
  opposition and it changes two.
* Without armed buildings, 65 parties would have stayed.
  Counting only buildings whose weapon range reached at least
  one party member at that instant would change 11 orders.
  That distance check says nothing about their next position.
* Only two orders came within 24 tiles of home.

These counts overlap. They describe the decision at that moment.
We did not simulate a world without the defending buildings.

## Ten costly withdrawals

We saved just before each raid and checked that each replay had
the same simulation history as the longer control. We compared
the first deployment in each branch, including the exact initial
roster, phase and dispatch time. Two different seats on 1159
account for two of the ten raids. Some of the other maps also
appear in the 83 observations above.

* `farraid` widens the warning from ten tiles to twelve for a
  moving land raid from Copper in regular games. Only 1158
  [changed its withdrawal](results/classic_pressure_raidlookout.csv).
  Leaving 133 seconds sooner saved five soldiers but gave up
  11 citizen kills, nine buildings and one soldier kill.
* `raidhead` skips the route around known towers on the first
  forced move out. The normal 14-tile limit and all later
  waypoint choices stay in place. `raidfirst` removes its print.
* `raidspread` keeps the routed waypoint and offsets it for each
  soldier by up to six tiles on each axis. When the point is
  invalid, unreachable or the command fails, that soldier gets
  the ordinary order. Both movement rules require a land raid
  marked `same_land`. This includes early spear parties using
  that flag. Neither changes the decision to withdraw.

| Same 208 dispatched | Current | Earlier warning | First move toward home | Separate destinations |
| --- | ---: | ---: | ---: | ---: |
| Released alive | 104 | 111 | 107 | 115 |
| Enemy citizens killed | 37 | 26 | 37 | 38 |
| Enemy buildings destroyed | 34 | 25 | 34 | 34 |
| Own soldiers lost | 96 | 91 | 93 | 85 |
| Enemy soldiers killed | 33 | 32 | 32 | 29 |
| Soldiers lost after recall | 53 | 52 | 50 | 42 |
| Enemy soldiers killed after recall | 7 | 6 | 6 | 3 |
| Military exchange after recall | −4,240 | −3,730 | −4,100 | −3,655 |

The survivors and losses need not add to 208. The roster tracks
replacements during the attack as well as the original soldiers.
Each movement comparison kept the withdrawal times unchanged.
Separate destinations got the most soldiers back. Over the whole
window they also had 13 extra citizen deaths and military exchange
improved by 3,600. Moving straight toward home left citizen deaths
unchanged, saved 97 soldiers, improved military exchange by 7,360
and cost 935 deposits. This includes fighting outside the raid.

| Evidence | First cases | More cases |
| --- | --- | --- |
| Earlier warning | [4 seats](results/classic_pressure_raidfield.csv) | [6 seats](results/classic_pressure_raidfieldmore.csv) |
| Movement, first raid | [4 seats](results/classic_pressure_raidlegs.csv) | [6 seats](results/classic_pressure_raidlegsnext.csv) |
| Movement, whole window | [4 seats](results/classic_pressure_raidmotion.csv) | [6 seats](results/classic_pressure_raidmotionnext.csv) |

## Six other seats from minute 60 to 120

We tried [both orders](results/classic_pressure_raidfurther.csv) on six
seats outside those ten. Three histories changed. With the
straight first move, citizen deaths fell by 56 and deposits rose
16,143. Military deaths rose by 24. With separate destinations,
citizen deaths fell by 11 and military deaths rose by 25. Those
towns lost two age advances in total. The [raid histories](results/classic_pressure_raidfurtherparties.csv)
have five deployments in the original windows, 23 with the
straight first move and 14 with separate destinations. The
additional raids make these totals unsuitable for comparing
the escape odds of the original soldiers.

## Sixteen Prehistoric starts

On 1169–1184 we ran both sides from the start with Classic
`a0f71d8ec4` and changed a single seat in each trial. Each seat
gets eight maps. We keep the actual game result to minute 150,
and compare the armies, economy, costs and raids at the earlier
stop for each pair. An early win can shorten an observation by
half an hour, so each column has its own matched control.

| Matched totals | Current | Straight first move | Current | Only from Copper |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / unfinished | 0 / 2 / 14 | 1 / 2 / 13 | 0 / 2 / 14 | 1 / 2 / 13 |
| Own citizens lost in combat | 1,003 | 844 | 1,003 | 870 |
| Own soldiers lost | 3,145 | 3,088 | 3,182 | 2,994 |
| Workers left | 1,849 | 1,984 | 1,831 | 1,933 |
| Soldiers left | 584 | 626 | 666 | 789 |
| Enemy workers left | 2,126 | 2,274 | 2,062 | 1,986 |
| Enemy soldiers left | 847 | 771 | 828 | 754 |
| Own buildings lost | 617 | 710 | 623 | 615 |
| Deposited | 1,570,000 | 1,617,452 | 1,597,564 | 1,646,082 |
| Military exchange | −9,595 | −5,805 | −6,435 | −10,760 |
| Raids from Copper | 125 | 101 | 125 | 123 |
| Soldiers sent / released alive | 2,665 / 2,021 | 2,544 / 2,067 | 2,665 / 2,090 | 2,784 / 2,291 |
| Enemy citizens killed by raiders | 379 | 225 | 408 | 331 |
| Of those, recent metal workers | 73 | 34 | 83 | 36 |
| Enemy buildings destroyed by raiders | 126 | 66 | 121 | 132 |
| Own soldiers lost after recall | 112 | 74 | 115 | 120 |

Ten of the 14 changed games with `raidfirst` first differed
before the candidate reached Copper. It won 1171 in minute 119
and cost the enemy less labor across all maps. `raidlate` adds
the regular Copper-or-later condition. All 11 changed games
first differed after the candidate reached Copper. It won 1184
in minute 134. Both candidates still lost 1177 and 1178.

The later rule looks promising for home strength. We also
wanted an easier escape for the raid itself. In the later test
losses after recall rose by five and the raiders killed 47 fewer
metal workers. The matched deployments here can differ in size,
destination and opposition once the first command changes.
Keep the order experimental and check it on new maps.

| Rule | Towns | Investment | Raids | Major attacks |
| --- | --- | --- | --- | --- |
| `raidfirst` | [Seats](results/classic_pressure_raidmarch.csv) | [Spending](results/classic_pressure_raidmarch_spend.csv) | [Rosters](results/classic_pressure_raidmarch_raid_parties.csv) | [Orders](results/classic_pressure_raidmarch_push.csv) |
| `raidlate` | [Seats](results/classic_pressure_raidlater.csv) | [Spending](results/classic_pressure_raidlater_spend.csv) | [Rosters](results/classic_pressure_raidlater_raid_parties.csv) | [Orders](results/classic_pressure_raidlater_push.csv) |

## Reproduction

Use the [rematch setup](CLASSIC_GAME3_REMATCH.md#reproduction),
including the `earn/selfplan` controls, the same `21cd0102dd`
release simulator and frozen runner, plus
[alert_branch](CLASSIC_EARLY_RESPONSE.md#reproduction) and
[branch60](CLASSIC_TOWER_ASSAULTS.md#reproduction). Run in
Bash from the repository root with the current readers and
prepared scripts. Outputs omit the `classic_pressure_` prefix.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base a0f71d8ec4
branch60 "$work/earn" reservebattle wingwatch '1156 1 103' '1157 2 112' '1164 2 112' '1158 2 130' '1166 1 136' '1167 2 143' '1155 2 112' '1159 1 103' '1154 1 96' '1160 1 108' '1161 1 150' '1153 2 90'
branch60 "$work/earn" wingmirror wingwatch '1159 2 104' '1155 1 96'
branch60 "$work/earn" sprint 'raidhead raidspread' '1168 1 120' '1165 1 120' '1162 2 120' '1163 2 120' '1161 2 120' '1153 1 120'
play_pressure "$work/crest" selfplan 1167 1 8640 7980000
play_pressure "$work/crest" selfplan 1166 1 8220 7560000
play_pressure "$work/crest" selfplan 1158 1 7980 7020000
play_pressure "$work/crest" selfplan 1155 1 6900 6300000
python3 -I "$runner/tools/classic_ai/local_duel.py" "$work/crest/selfplan/1159" \
    --exe "$exe" --seed 1159 --seconds 6300 --incumbent "$base" --random-civ \
    --verify-save-at-ms 4800000 5640000
play_pressure "$work/crest" selfplan 1154 1 4200 3540000
play_pressure "$work/crest" selfplan 1164 1 4980 4320000
play_pressure "$work/crest" selfplan 1160 1 5940 5220000
play_pressure "$work/crest" selfplan 1157 1 5640 4800000
for spec in '1167 2 133 144' '1166 1 126 137' '1158 2 117 133' '1155 2 105 115' '1159 2 94 105' '1159 1 80 92' '1154 1 59 70' '1164 2 72 83' '1160 1 87 99' '1157 2 80 94'; do
    read -r n seat minute stop <<<"$spec"
    src=$work/crest/selfplan/$n
    cmp -n "$(wc -c <"$src/ticks")" "$src/ticks" "$work/earn/selfplan/$n/ticks"
    dest=vanguard
    if [[ $n == 1159 && $seat == 1 ]]; then dest=vanguardtwo; fi
    for tag in farraid raidhead raidspread; do
        alert_branch "$src" "$work/$dest/$tag/$n" "$tag" "$seat" "$((minute*60000))" "$((stop*60))"
    done
done
for n in {1169..1184};do
    seat=$((1+(n%4)/2))
    play_pressure "$work/march" selfplan "$n" "$seat" 9000 3600000
    play_pressure "$work/march" raidfirst "$n" "$seat" 9000
    play_pressure "$work/march" raidlate "$n" "$seat" 9000
done
d="$work/earn/selfplan"
python3 -I - "$p" "$d" >"$work/raidfight.csv" <<'PY'
from pathlib import Path
import sys,csv
sys.path.insert(0,sys.argv[1])
import raid_parties,game_log,window_pairs
def parties():
    for seed in range(1153,1169):
        lines = list(game_log.path_lines(Path(sys.argv[2])/str(seed)/"game.log"))
        for seat in (1,2):
            for a in raid_parties.measure(lines,seat,None,returns=True,recent_work=True):
                yield dict(seed=seed, seat=seat, **a)
window_pairs.write(sys.stdout,list(parties()))
PY
python3 -I "$p/raid_exit.py" --history "$work/raidfight.csv" "$work/reservebattle/wingwatch/1156" "$work/reservebattle/wingwatch/1157" "$work/wingmirror/wingwatch/1159" "$work/reservebattle/wingwatch/1164" "$work/wingmirror/wingwatch/1155" "$work/reservebattle/wingwatch/1158" "$work/reservebattle/wingwatch/1166" "$work/reservebattle/wingwatch/1167" "$work/reservebattle/wingwatch/1155" "$work/reservebattle/wingwatch/1159" "$work/reservebattle/wingwatch/1154" "$work/reservebattle/wingwatch/1160" "$work/reservebattle/wingwatch/1161" "$work/reservebattle/wingwatch/1153" >"$work/raidpressure.csv"
out="$work/raidfield"
args=()
for n in 1167 1166 1158 1155;do
    for t in farraid;do
        f="$work/vanguard/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/raidfieldmore"
args=()
for n in 1159 1154 1164 1160 1157;do
    for t in farraid;do
        f="$work/vanguard/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
for n in 1159;do
    for t in farraid;do
        f="$work/vanguardtwo/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
python3 -I "$p/raid_exit.py" "$work/vanguard/farraid/1167" "$work/vanguard/farraid/1166" "$work/vanguard/farraid/1158" "$work/vanguard/farraid/1155" "$work/vanguard/farraid/1159" "$work/vanguardtwo/farraid/1159" "$work/vanguard/farraid/1154" "$work/vanguard/farraid/1164" "$work/vanguard/farraid/1160" "$work/vanguard/farraid/1157" >"$work/raidlookout.csv"
out="$work/raidmotion"
args=()
for n in 1167 1166 1155 1159;do
    for t in raidspread raidhead;do
        f="$work/vanguard/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
python3 -I "$p/raid_exit.py" "$work/vanguard/raidspread/1167" "$work/vanguard/raidhead/1167" "$work/vanguard/raidspread/1166" "$work/vanguard/raidhead/1166" "$work/vanguard/raidspread/1155" "$work/vanguard/raidhead/1155" "$work/vanguard/raidspread/1159" "$work/vanguard/raidhead/1159" >"$work/raidlegs.csv"
out="$work/raidmotionnext"
args=()
for n in 1158 1154 1164 1160 1157;do
    for t in raidspread raidhead;do
        f="$work/vanguard/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
for n in 1159;do
    for t in raidspread raidhead;do
        f="$work/vanguardtwo/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
python3 -I "$p/raid_exit.py" "$work/vanguard/raidspread/1158" "$work/vanguard/raidhead/1158" "$work/vanguardtwo/raidspread/1159" "$work/vanguardtwo/raidhead/1159" "$work/vanguard/raidspread/1154" "$work/vanguard/raidhead/1154" "$work/vanguard/raidspread/1164" "$work/vanguard/raidhead/1164" "$work/vanguard/raidspread/1160" "$work/vanguard/raidhead/1160" "$work/vanguard/raidspread/1157" "$work/vanguard/raidhead/1157" >"$work/raidlegsnext.csv"
out="$work/raidfurther"
args=()
for n in 1168 1165 1162 1163 1161 1153;do
    for t in raidhead raidspread;do
        f="$work/sprint/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
d="$work/sprint"
python3 -I - "$p" "$d"  >"$work/raidfurtherparties.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import arrivals,territory_rows,game_log,window_pairs
import raid_parties
rows=[]
for seed in [1168,1165,1162,1163,1161,1153]:
    for tag in ["raidhead","raidspread"]:
        path=Path(sys.argv[2])/tag/str(seed)
        cfg,number,start,end=arrivals.source(path)
        seat=cfg["candidate_seat"]
        assert number==seed
        base=territory_rows.control_folder(cfg)
        for label,d in (("control",base),(tag,path)):
            log=game_log.path_lines(d/"game.log")
            for a in raid_parties.measure(log,seat,end,returns=True,recent_work=True):
                rows.append(dict(seed=seed,seat=seat,trial=tag,policy=label,**a))
window_pairs.write(sys.stdout,rows)
PY
out="$work/raidmarch"
positions=()
for n in 1169 1170 1171 1172 1173 1174 1175 1176 1177 1178 1179 1180 1181 1182 1183 1184; do positions+=(--pair "$work/march/selfplan/$n" "$work/march/raidfirst/$n");done
args=(--label raidfirst --module trial_groups.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/raid_parties.py" --returns --recent-work --scores "$out.csv" "$work/march/selfplan" "$work/march/raidfirst" > "${out}_raid_parties.csv";wc -l "${out}_raid_parties.csv"
python3 -I "$p/push_orders.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/raidfirst" > "${out}_push.csv";wc -l "${out}_push.csv"
out="$work/raidlater"
positions=()
for n in 1169 1170 1171 1172 1173 1174 1175 1176 1177 1178 1179 1180 1181 1182 1183 1184; do positions+=(--pair "$work/march/selfplan/$n" "$work/march/raidlate/$n");done
args=(--label raidlate --module trial_groups.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/raid_parties.py" --returns --recent-work --scores "$out.csv" "$work/march/selfplan" "$work/march/raidlate" > "${out}_raid_parties.csv";wc -l "${out}_raid_parties.csv"
python3 -I "$p/push_orders.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/raidlate" > "${out}_push.csv";wc -l "${out}_push.csv"
```
