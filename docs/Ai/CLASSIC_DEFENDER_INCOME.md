# Train a defender while the expensive resource catches up

Classic can now train a requested land fighter when the town is
under attack and the next age is waiting for a different resource.
There is no new army target or discount. The usual production pass,
including citizen requests, runs first. This is a narrow exception to
the full reserve that Classic normally protects after ordering an age.

## Why calling the army did so little

The army manager counts citizen losses in nine-tile regions. On
loss 21 it looks for a land army with an assigned task that is
eligible to respond. In [four hard defenses](results/classic_pressure_callouts.csv)
after Copper the observers counted 410 losses in that code. Only
12 had an eligible group and 11 had one within 30 tiles. All seven
times the threshold was reached there were **zero** eligible troops.
Lowering the trigger would still leave most of those attacks
unanswered.

The two observers match the original game ticks. The
[production observer](../../tools/classic_ai/pilots/recovery/forcewatch.patch)
samples about every 15 seconds subject to the script budget.
Of 822 observations, 459 had fewer than eight troops and more
threat than army strength. In 265 no military production was paid
for. Of those, 249 protected a full reserve. In 129 there was at
least one ordinary land request with an idle producer, usable tech,
sufficient cash and a budget veto. Only eight observations passed
the added income checks for those requests. These are repeated
observations. The actual order also depends on worker count,
population room, citizen food and live availability at the producer.

On 1132 P1, at 4,710,824 ms, the Barracks had 14 Spearman requests.
The army numbered five and no military unit was being trained.
Gold was at 413 of 1,320 and coming in at 15 per income period.
A Spearman cost 30 food and 30 iron. At that instant iron was
still too low to cover the gap quickly. At 4,799,060 ms the army
was gone, iron income was 167 and the town paid for a Spearman.
Gold stayed at 428.

## Spending rule

The [production manager](../../data/ai/classic_lua/units.lua) requires
all of the following.

* From Copper, use the economy that hires for open jobs. Exclude
  Deathmatch, islands and planets. Require 12 workers, fewer than
  eight soldiers, a stronger threat than the army, population room
  and zero paid military training anywhere.
* The next age must be ordered with a full reserve. At least one
  resource would still be short after three periods of current
  income. Income measures recent deliveries over 60 AI updates,
  approximately one game minute. It is a forecast, so a lost mine
  or another purchase can still delay the age.
* Take an existing request in queue order that ordinary payments
  would deny and that would spend part of the reserve. Use the
  army's existing filter for mobile land fighters. A Samson has
  the soldier category and the siege role. It remains eligible for
  normal production.
* Require two citizens' food left in the decision's stock estimate.
  For **every** resource being spent below its target, recent income
  must both cover the entire gap after paying and equal at least
  twice the unit price in that resource. A slow resource cannot
  satisfy this test. Other purchases may use unreserved stock.
* Check technology and affordability again and use only a free
  producer. Stop after one accepted training order. Decrement the
  existing request once. Another order is possible when no military
  training is left. There is no extra timer or saved state.

In a playtest, `relief.train` follows an accepted training receipt.
It identifies the class, army size, age, the first slow resource,
and the first reserve resource used with its price and income.
The [reader](../../tools/classic_ai/pilots/recovery/budget_alarms.py)
checks the technology, receipt, price limit and first changed tick.
Receipts establish payment. They cannot establish where the new
soldier eventually fought.

## Screening at minute 60

The [earlier approach](CLASSIC_DEFENSE_FUNDING.md) could spend the
reserve repeatedly while demand stayed high. On [two new maps](results/classic_pressure_incometry.csv)
the broader `lastready` made 129 extra purchases and the income rule
made four. Relative to the same controls the former cost 65 more
soldiers and 1,790 military exchange. With the income rule it was
16 more soldiers and 1,770 better exchange. Citizen combat deaths
fell by 116 and 102 respectively.

[Six more windows](results/classic_pressure_incomelater.csv) and
[four older maps](results/classic_pressure_incomeextra.csv) produced mixed
results, including 14 more dead citizens on the older four.
[Six early replays](results/classic_pressure_earlyloans.csv) verified the
receipt trace. The [cleaner implementation](results/classic_pressure_reservepay.csv)
and its [orders](results/classic_pressure_guardpay.csv) reproduced all 12
initial tick histories. This version still admitted siege infantry.
[Restricting the role](results/classic_pressure_linepay.csv) changed only
1135 and the first purchase became a Bowman. Over the 12 windows
there were 105 fewer citizen deaths, 44 more military deaths, 23 more
workers, 19 fewer soldiers and 3,488 more deposits. Two positions
never bought an emergency unit. [Per-order details](results/classic_pressure_linepayorders.csv)
stop at the common cutoff or ten minutes after the first purchase
for the immediate effects.

## Full Pre games

Run the ten cases where a purchase changed play from the beginning,
and keep a separate consecutive 16-seed check and a check of three
older cases. For each seed compare the same seat against the same
opponent. Count losses, deposits, workers and army at the last common
sample. Keep the actual result of each game separately. Military
exchange is enemy military training cost lost less our own.

| Games to 150 minutes | Bronze | Land citizen deaths | Military deaths | Workers | Army | Deposits Δ | Military exchange Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [10 selected](results/classic_pressure_lineagain.csv) | 8 → 10 | 1,522 → 1,377 | 1,858 → 1,721 | 668 → 918 | 66 → 122 | +17,033 | +32,480 |
| [16 consecutive](results/classic_pressure_linefull.csv) | 15 → 15 | 518 → 498 | 3,225 → 3,206 | 2,101 → 2,119 | 985 → 994 | +3,172 | −1,365 |
| [3 earlier cases](results/classic_pressure_payold.csv) | 2 → 2 | 307 → 287 | 452 → 452 | 260 → 269 | 28 → 28 | +6,887 | +2,340 |

On the [ten selected maps](results/classic_pressure_linereceipts.csv),
28 extra orders were accepted. During the first ten minutes after
each initial order, army reports with no soldiers fell from 41
of 195 to 27 of 195. Citizen combat deaths went from 151 to 144,
and deposits from 60,461 to 61,608. The total army in the final
reports of those ten minutes was 91 versus 95. Most of the apparent
benefit came later. Two defeats became unfinished games at minute
150. No new win was observed.

On the [fresh maps](results/classic_pressure_lineorders.csv), only 1146
changed. P2 trained a Pilum with spare gold while waiting for iron.
In ten minutes citizen deaths fell from 19 to 11 and deposits fell
by 335. Across these 16 starts both versions had one win, two losses
and 13 unfinished games. Seed 1145 ended in defeat at 52:25 before
the requested minute-60 checkpoint. Its uninterrupted repeat kept
the same ticks and the defeat is included. The other 15 controls
have verified restarts. The [older comparison](results/classic_pressure_payoldreceipts.csv)
changed 889, a map where a previous budget had cost the town Bronze.
Here the age timing was identical at 4,796,894 ms and the first
extra order came later, at 6,030,260 ms. These use current scripts
and a common simulator, so the old numbers are context only.

## What happened after the cutoff

The [initial rule](results/classic_pressure_paidagain.csv) cost a third
town a game at minute 146. [Its first defender](results/classic_pressure_paidreceipts.csv)
was a Samson. The [16-game check](results/classic_pressure_paidfull.csv)
and [its payments](results/classic_pressure_paidorders.csv) reproduced the
ordinary-fighter version there. In the [longer comparison](results/classic_pressure_paylater.csv)
the Samson game was the only changed history between the two rules.

We extended the three changed outcomes, the worst citizen loss
and the single fresh intervention to 210 minutes. Each replay
preserved its original tick history. In [these five games](results/classic_pressure_linelater.csv)
the same-seat comparisons had 113 fewer citizen deaths and 20 fewer
military deaths, 169 more workers, 22 more troops, 21,317 extra
deposits and 19,440 better military exchange. [The first purchases](results/classic_pressure_latereceipts.csv)
are the same as at minute 150. These extensions overlap the samples
above.

| Seed | Control | Income rule |
| --- | --- | --- |
| 1078 | Lost at 190:50 | Lost at 208:13 |
| 1122 | Lost at 144:40 | Lost at 184:02 |
| 1132 | Lost at 147:10 | Still playing at 210 |
| 1135 | Lost at 168:19 | Lost at 177:45 |
| 1146 | Still playing at 210 | Still playing at 210 |

On 1078 the town lost 106 extra citizens by minute 150 and reached
Bronze nearly 16 minutes later. In both games the last gold miner
left and the next update with a full release spent 1,005 of 1,024
gold, including 975 for Priests and Prophets. The two extra
Spearmen used food and iron. The gold collapse also affects the
control, and does not establish why the results diverged. Treat
prepayment of training queues as a separate question.

In the [300-minute extension](results/classic_pressure_lastpaygame.csv),
1132 still had 100 units against 255 at the cutoff. On 1146 the
same player lost at 262:52 with the rule and 279:04 without it.
Survival at a cutoff can conceal a later loss. These tests support
a narrow way to buy emergency coverage and give no evidence of an
increase in wins. A save from 1132 at 4,810,631 ms, shortly after
the first payment, replayed all 9,111 remaining ticks to the
210-minute cutoff.

## Reproduction

Use Bash from the repository root. Use the setup and control games
for [branch60 and blades](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction),
[foam](CLASSIC_GUARD_TARGETS.md#reproduction),
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction) and
[sea_score](CLASSIC_FISHING_SEAS.md#reproduction).
Use the overlays and analysis scripts from this revision.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base f08cefafd3
branch60 "$work/foam" alarms 'alarmwatch alarmforcewatch' '1132 1 122' '1122 1 115' '1131 1 93' '1136 2 131'
branch60 "$work/foam" costed lastready '1132 1 122' '1122 1 115'
branch60 "$work/foam" earned earncrew '1132 1 122' '1122 1 115' '1123 1 127' '1124 2 129' '1134 1 127' '1135 1 122'
group_base f08cefafd3
branch60 "$work/foam" costed 'incomeone' '1132 1 122' '1122 1 115' '1131 1 93' '1136 2 131' '1123 1 127' '1124 2 129' '1134 1 127' '1135 1 122'
group_base 53d0f81f6d
branch60 "$work/shade" costed 'incomeone' '1116 1 128' '1115 2 119'
group_base e3ad66656c
branch60 "$work/canopy" costed 'incomeone' '1100 2 118'
group_base 258c8fd9c8
branch60 "$work/blades" costed 'incomeone' '1078 2 121'
group_base f08cefafd3
branch60 "$work/foam" earned 'paidguard payline' '1132 1 122' '1122 1 115' '1131 1 93' '1136 2 131' '1123 1 127' '1124 2 129' '1134 1 127' '1135 1 122'
group_base 53d0f81f6d
branch60 "$work/shade" earned 'paidguard payline' '1116 1 128' '1115 2 119'
group_base e3ad66656c
branch60 "$work/canopy" earned 'paidguard payline' '1100 2 118'
group_base 258c8fd9c8
branch60 "$work/blades" earned 'paidguard payline' '1078 2 121'
field_score incometry costed 'lastready incomeone' 1132 1122
field_score incomelater costed incomeone 1131 1136 1123 1124 1134 1135
field_score incomeextra costed incomeone 1116 1115 1100 1078
field_score reservepay earned paidguard 1132 1122 1131 1136 1123 1124 1134 1135 1116 1115 1100 1078
field_score linepay earned payline 1132 1122 1131 1136 1123 1124 1134 1135 1116 1115 1100 1078
d="$work/alarms"
args=()
for n in 1132 1122 1131 1136;do
    args+=(--observe "$d/alarmwatch/$n" "$d/alarmforcewatch/$n")
done
python3 -I "$p/budget_alarms.py" "${args[@]}" >"$work/callouts.csv"
d="$work"
args=()
for n in 1132 1122 1123 1124 1134 1135;do
    cmp "$d/costed/incomeone/$n/ticks" "$d/earned/earncrew/$n/ticks"
    args+=("$d/earned/earncrew/$n")
done
python3 -I "$p/budget_alarms.py" --saved "${args[@]}" >"$work/earlyloans.csv"
d="$work"
args=()
for n in 1132 1122 1131 1136 1123 1124 1134 1135 1116 1115 1100 1078;do
    cmp "$d/costed/incomeone/$n/ticks" "$d/earned/paidguard/$n/ticks"
    args+=("$d/earned/paidguard/$n")
done
python3 -I "$p/budget_alarms.py" --saved "${args[@]}" >"$work/guardpay.csv"
d="$work"
args=()
for n in 1132 1122 1131 1136 1123 1124 1134 1135 1116 1115 1100 1078;do
    if [[ $n != 1135 ]];then cmp "$d/earned/paidguard/$n/ticks" "$d/earned/payline/$n/ticks";fi
    args+=("$d/earned/payline/$n")
done
python3 -I "$p/budget_alarms.py" --saved "${args[@]}" >"$work/linepayorders.csv"

group_base f08cefafd3
for tag in paidguard payline;do
    play_pressure "$work/foam" "$tag" 1132 1 9000
    play_pressure "$work/foam" "$tag" 1122 1 9000
    play_pressure "$work/foam" "$tag" 1123 1 9000
    play_pressure "$work/foam" "$tag" 1124 2 9000
    play_pressure "$work/foam" "$tag" 1134 1 9000
    play_pressure "$work/foam" "$tag" 1135 1 9000
done
group_base 53d0f81f6d
for tag in paidguard payline;do
    play_pressure "$work/shade" "$tag" 1116 1 9000
    play_pressure "$work/shade" "$tag" 1115 2 9000
done
group_base e3ad66656c
for tag in paidguard payline;do
    play_pressure "$work/canopy" "$tag" 1100 2 9000
done
group_base 258c8fd9c8
for tag in paidguard payline;do
    play_pressure "$work/blades" "$tag" 1078 2 9000
done
group_base 9f1c0f53a4
for n in {1137..1152};do
    seat=$((1+(n%4)/2))
    at=3600000
    if [[ $n == 1145 ]];then at="";fi
    play_pressure "$work/entry" selfplan "$n" "$seat" 9000 "$at"
    for tag in paidguard payline;do play_pressure "$work/entry" "$tag" "$n" "$seat" 9000;done
done
for tag in selfplan payline;do
    play_pressure "$work/funded" "$tag" 879 2 9000
    play_pressure "$work/funded" "$tag" 889 1 9000
    play_pressure "$work/funded" "$tag" 890 1 9000
done
for tag in selfplan paidguard payline;do
    group_base f08cefafd3
    at=""
    if [[ $tag == payline ]];then at=4810000;fi
    play_pressure "$work/paylate" "$tag" 1122 1 12600
    play_pressure "$work/paylate" "$tag" 1132 1 12600 "$at"
    play_pressure "$work/paylate" "$tag" 1135 1 12600
    group_base 258c8fd9c8
    play_pressure "$work/paylate" "$tag" 1078 2 12600
    group_base 9f1c0f53a4
    play_pressure "$work/paylate" "$tag" 1146 2 12600
done
out="$work/paidagain"
positions=()
for n in 1132 1122 1123 1124 1134 1135;do positions+=(--pair "$work/foam/selfplan/$n" "$work/foam/paidguard/$n");done
for n in 1116 1115;do positions+=(--pair "$work/shade/selfplan/$n" "$work/shade/paidguard/$n");done
for n in 1100;do positions+=(--pair "$work/canopy/selfplan/$n" "$work/canopy/paidguard/$n");done
for n in 1078;do positions+=(--pair "$work/blades/selfplan/$n" "$work/blades/paidguard/$n");done
args=(--label paidguard --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
out="$work/lineagain"
positions=()
for n in 1132 1122 1123 1124 1134 1135;do positions+=(--pair "$work/foam/selfplan/$n" "$work/foam/payline/$n");done
for n in 1116 1115;do positions+=(--pair "$work/shade/selfplan/$n" "$work/shade/payline/$n");done
for n in 1100;do positions+=(--pair "$work/canopy/selfplan/$n" "$work/canopy/payline/$n");done
for n in 1078;do positions+=(--pair "$work/blades/selfplan/$n" "$work/blades/payline/$n");done
args=(--label payline --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
sea_score paidfull paidguard "$work/entry/selfplan" "$work/entry/paidguard" units "" {1137..1152}
sea_score linefull payline "$work/entry/selfplan" "$work/entry/payline" units "" {1137..1152}
sea_score paylater paidguard "$work/paylate/selfplan" "$work/paylate/paidguard" units "" 1122 1132 1135 1078 1146
sea_score linelater payline "$work/paylate/selfplan" "$work/paylate/payline" units "" 1122 1132 1135 1078 1146
sea_score payold payline "$work/funded/selfplan" "$work/funded/payline" units "" 879 889 890
d="$work"
python3 -I "$p/budget_alarms.py" --games "$work/paidagain.csv" "$d/foam/selfplan" "$d/foam/paidguard" --also "$d/shade/selfplan" "$d/shade/paidguard" --also "$d/canopy/selfplan" "$d/canopy/paidguard" --also "$d/blades/selfplan" "$d/blades/paidguard" >"$work/paidreceipts.csv"
d="$work"
python3 -I "$p/budget_alarms.py" --games "$work/lineagain.csv" "$d/foam/selfplan" "$d/foam/payline" --also "$d/shade/selfplan" "$d/shade/payline" --also "$d/canopy/selfplan" "$d/canopy/payline" --also "$d/blades/selfplan" "$d/blades/payline" >"$work/linereceipts.csv"
d="$work/entry"
for n in {1137..1152};do
    if [[ $n == 1145 ]];then cmp "$d/selfplan/$n/ticks" "$d/paidguard/$n/ticks";else test -s "$d/selfplan/$n/resume-3600000/verified.json";fi
done
python3 -I "$p/budget_alarms.py" --games "$work/paidfull.csv" "$d/selfplan" "$d/paidguard" >"$work/paidorders.csv"
d="$work/entry"
for n in {1137..1152};do
    if [[ $n == 1145 ]];then cmp "$d/selfplan/$n/ticks" "$d/payline/$n/ticks";else test -s "$d/selfplan/$n/resume-3600000/verified.json";fi
done
python3 -I "$p/budget_alarms.py" --games "$work/linefull.csv" "$d/selfplan" "$d/payline" >"$work/lineorders.csv"
d="$work"
python3 -I "$p/budget_alarms.py" --games "$work/linelater.csv" "$d/paylate/selfplan" "$d/paylate/payline" >"$work/latereceipts.csv"
d="$work"
python3 -I "$p/budget_alarms.py" --games "$work/payold.csv" "$d/funded/selfplan" "$d/funded/payline" >"$work/payoldreceipts.csv"
for tag in selfplan paidguard;do
    for n in 1122 1132 1135;do
        f="$work/foam/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
for tag in selfplan paidguard;do
    for n in 1078;do
        f="$work/blades/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
for tag in selfplan paidguard;do
    for n in 1146;do
        f="$work/entry/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
for tag in selfplan payline;do
    for n in 1122 1132 1135;do
        f="$work/foam/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
for tag in selfplan payline;do
    for n in 1078;do
        f="$work/blades/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
for tag in selfplan payline;do
    for n in 1146;do
        f="$work/entry/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paylate/$tag/$n/ticks"
    done
done
d="$work"
for n in {1137..1152};do
   cmp "$d/entry/paidguard/$n/ticks" "$d/entry/payline/$n/ticks"
   if [[ $n != 1146 ]];then cmp "$d/entry/selfplan/$n/ticks" "$d/entry/payline/$n/ticks";fi
done
for n in 1132 1122 1123 1124 1134;do cmp "$d/foam/paidguard/$n/ticks" "$d/foam/payline/$n/ticks";done
for n in 1116 1115;do cmp "$d/shade/paidguard/$n/ticks" "$d/shade/payline/$n/ticks";done
for n in 1100;do cmp "$d/canopy/paidguard/$n/ticks" "$d/canopy/payline/$n/ticks";done
for n in 1078;do cmp "$d/blades/paidguard/$n/ticks" "$d/blades/payline/$n/ticks";done
for n in 1122 1132 1078 1146;do cmp "$d/paylate/paidguard/$n/ticks" "$d/paylate/payline/$n/ticks";done
for n in 879 890;do cmp "$d/funded/selfplan/$n/ticks" "$d/funded/payline/$n/ticks";done
test -s "$d/paylate/payline/1132/resume-4810000/verified.json"
for tag in selfplan payline;do
    group_base f08cefafd3
    play_pressure "$work/paydecide" "$tag" 1132 1 18000
    group_base 9f1c0f53a4
    play_pressure "$work/paydecide" "$tag" 1146 2 18000
done
for tag in selfplan payline;do
    for n in 1132 1146;do
        f="$work/paylate/$tag/$n/ticks"
        cmp -n "$(wc -c <"$f")" "$f" "$work/paydecide/$tag/$n/ticks"
    done
done
out="$work/lastpaygame"
positions=()
for n in 1132 1146; do positions+=(--pair "$work/paydecide/selfplan/$n" "$work/paydecide/payline/$n");done
args=(--label payline --module units.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"
for name in callouts incometry incomelater incomeextra earlyloans reservepay guardpay linepay linepayorders paidfull paidfull_spend paidorders paidagain paidagain_spend paidreceipts paylater paylater_spend lineagain lineagain_spend linereceipts linefull linefull_spend lineorders linelater linelater_spend latereceipts payold payold_spend payoldreceipts lastpaygame lastpaygame_spend;do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/budget_alarms_tests.py"
lua "$p/budget_alarms_tests.lua" "$work/scripts/paidguard/classic_lua/units.lua"
lua "$p/budget_alarms_tests.lua" "$work/scripts/payline/classic_lua/units.lua" line
```
