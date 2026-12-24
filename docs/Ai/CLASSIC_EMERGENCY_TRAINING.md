# When should Classic stop buying replacement soldiers?

**The income rule protected citizens early on seven of
eight maps. The benefit did not last.** In the ten
minutes after the first extra order the towns lost 66
fewer citizens. By the shared cutoff they had lost 115
more. The [next trials](CLASSIC_ROLL_DEVELOPMENT.md#stop-buying-replacements-when-the-town-is-safe)
use the same budget and change when the AI stops spending.

## How much protection does the budget buy?

We [registered eight other maps](CLASSIC_ROLL_DEVELOPMENT.md#test-replacement-training-away-from-the-selected-dock)
after the [first replacement trial](CLASSIC_REPLACEMENT_TRAINING.md).
Play Classic against Classic from Prehistoric on 1545–1552,
P1 on remainders zero and one modulo four and P2 otherwise.
Use offsets zero, one, five and ten at Copper. No changes
to fishing boats or docks. Count the last sample common to
every policy and offset on one map through 150 minutes.
Check results separately to the end of each game.

From Bronze through Middle, while advancing and the
military queue is idle, `recruit` can buy a requested
soldier at an idle building if it leaves two citizens'
food and the purchase leaves the projected wait for the
next age unchanged. Project from current income. `measured`
also limits the price of any resource spent below the
reserve to half its recent income. Routine orders and
emergency relief still come first.

Each trial changed 30 of 32 games. On each side 27 first
payments fell before the common cutoff, all in Bronze.
The control for each window starts at the same game time
as that trial's first payment. The two rules first act at
different times in some games. Reports sum repeated views
of the same army. An exposed town has a positive threat
and no soldiers. An outmatched one has less strength than
the reported threat.

| First ten minutes | Control | Recruit | Control | Measured |
| --- | ---: | ---: | ---: | ---: |
| Observations | 523 | 523 | 523 | 523 |
| Exposed | 66 | 3 | 65 | 4 |
| Outmatched | 118 | 56 | 124 | 66 |
| Mean soldiers per observation | 24.4 | 27.9 | 24.1 | 27.3 |
| Citizens killed by the enemy | 207 | 141 | 198 | 173 |
| Enemy citizens killed | 88 | 120 | 83 | 120 |
| Deposits | 255,489 | 259,099 | 254,796 | 255,218 |

The [paired windows](results/classic_roll_training_exposure.csv)
cover the first ten minutes or the remaining time to cutoff
if shorter. For [map comparisons](results/classic_roll_training_effects.csv)
an opening with no activation by the cutoff contributes zero
difference. That gives equal weight to all four offsets on
all eight maps. Resample maps together with all their
offsets 10,000 times, as in the [protocol](CLASSIC_ROLL_PROTOCOL.md).

For `recruit` the first-window death count improved on seven
maps and tied on the eighth. The average difference was
−2.06 citizens per game with a descriptive 95% interval
of −3.56 to −0.91. Leaving out any one map gave −2.36 to
−1.39. Offset zero alone suggested −3.12. On six maps the
direction actually reversed between individual offsets.
For `measured` the mean difference was −0.78 with an
interval of −2.06 to +0.66.

## Where did the gain go?

The [payment audit](results/classic_roll_training_payments.csv)
matched 947 and 828 additional-rule purchases to accepted
training orders. These are purchases through the new rule.
They can replace a later routine order. In 7 and 11 cases
respectively, other spending on the same update changed the
available stock. Every purchase still passed its own income
test using the balance at the order. Neither test foresaw
later changes in income, requests or losses.

The first regular quarter-hour report after purchase showed
655 → 758 land soldiers in total with `recruit` and
625 → 731 with `measured`. Across subsequent reports after
the first ten minutes, totals went from 79,244 to 71,897
soldier observations and 79,082 to 67,408 respectively.
The summed threat also grew, by 22% and 41%. More troops
went raiding and more were lost. The deposit change alone
misses the military cost.

| Through the shared cutoff across 32 games | Ordinary | Recruit | Measured |
| --- | ---: | ---: | ---: |
| Soldiers at last regular report | 1,080 | 957 | 977 |
| Army including ships at cutoff | 1,389 | 1,151 | 1,194 |
| Raid dispatches in soldiers, regular reports | 4,350 | 4,949 | 4,754 |
| Military units lost | 5,761 | 6,263 | 6,148 |
| Military exchange | +5,810 | −14,365 | −19,070 |
| Citizen training orders in units, regular reports | 3,665 | 3,699 | 3,657 |
| Friendly / enemy citizen deaths | 1,835 / 1,620 | 1,950 / 1,860 | 1,856 / 1,895 |
| Workers | 4,073 | 4,005 | 4,033 |
| Deposits | 2,999,977 | 2,990,494 | 2,988,747 |
| Adjusted deposit lead | −149,534 | −144,074 | −112,705 |
| Reached Bronze / Dark / Middle | 32 / 27 / 16 | 32 / 26 / 14 | 32 / 26 / 13 |

[Regular reports](results/classic_roll_training_land.csv)
start with the period from minute 45 to 60 and end at the
last complete quarter hour. The [game table](results/classic_roll_training_games.csv)
also counts orders and losses outside those periods.
Among 25 affected pairs with both Dark arrivals recorded,
the delay averaged 1.68 minutes with [recruit](results/classic_roll_training_recruit_windows.csv)
and 1.91 with [measured](results/classic_roll_training_measured_windows.csv).
In one more pair for each policy only the control reached
Dark by cutoff. One pair each reached neither.

For [recruit](results/classic_roll_training_recruit.csv) and
[measured](results/classic_roll_training_measured.csv) the
average change in adjusted deposit lead was +171 and
+1,151 per game. Both map intervals cross zero. Offset
zero alone gave −980 and −2,466. The measured military
exchange was worse on six maps. Removing any one map still
left a loss of 270–923 resources per game.

On 1552 P1 offset zero the control won at 146.65 minutes.
The two [extensions](results/classic_roll_training_extensions.csv)
verified the original game histories and recovered wins
at 150.12 and 156.74. All three policies ended with five
wins, no losses and 27 unresolved games. The broad rules
remain experimental.

## Can the town get a defender when ships are in production?

These are separate [two-map diagnostic trials](CLASSIC_ROLL_DEVELOPMENT.md#does-the-dock-count-as-a-land-defender)
following the [mine study](CLASSIC_METAL_SUPPLY.md).
Use 1593 P1 and 1595 P2, offsets zero, five and ten. All
18 games ran to 150 minutes. Keep the ordinary budget
through Copper and apply each rule only in Bronze.

The [queue check](../../tools/classic_ai/pilots/recovery/roll-split.patch)
counts land soldiers in production and waiting. In
[landguard](../../tools/classic_ai/pilots/recovery/roll-landguard.patch)
only those block emergency relief. In
[standin](../../tools/classic_ai/pilots/recovery/roll-standin.patch)
ordinary relief is unchanged. When outmatched with fewer
than four soldiers and none in production or waiting,
try another regular soldier if no pending land request
can be filled. Use an idle producer, the regular budget
and the cheapest choice leaving food for two citizens.

* On 1593 roll zero `landguard` changed a single order.
  A Bronze frigate was the only military production in
  the previous report. At minute 125.56 the AI trained
  a short sword unit. In the next ten minutes citizen
  deaths fell from 41 to 10. The town was exposed on
  18 of 20 reports, up from nine. The summed threat
  fell 64%. The replay shows what the queue check
  allowed. It gives little evidence that the soldier
  caused the smaller civilian toll.
* `standin` placed [nine orders](results/classic_roll_land_defenders.csv)
  in three games. Four paid for Phalanxes and five
  for Simple Bowmen. On 1595 roll five the first
  Bowman cost 40 wood and 30 gold at minute 114.52.
  The town had 33 gold, below the Horseman's price
  of 60 food and 60 gold, and four iron. The preceding
  report showed a Phalanx and a frigate. At the time
  of the order only one non-soldier remained in the queue.

Over the three changed games, exposure in the
[first ten minutes](results/classic_roll_land_exposure.csv)
fell from 14 to 10 reports out of 59 while citizen
deaths rose from 112 to 132. Later, exposure fell from
71 to 31 reports out of 146. At the same times the
number of reports with vacant nearby iron sites fell
from 38 to 22. Twenty-nine of those 40 fewer exposed
reports came from 1595 roll five alone.

| Six [games](results/classic_roll_land_games.csv) per policy | Ordinary | Landguard | Standin |
| --- | ---: | ---: | ---: |
| Citizens killed | 886 | 853 | 848 |
| Workers at cutoff | 399 | 429 | 442 |
| Army left | 108 | 93 | 106 |
| Dark arrivals | 2 | 3 | 3 |
| Iron delivered | 56,824 | 57,539 | 57,076 |
| Military exchange | +29,090 | +31,440 | +27,625 |
| Adjusted deposit lead | −315,374 | −309,384 | −307,078 |

Both need [new maps](CLASSIC_ROLL_DEVELOPMENT.md#follow-the-emergency-purchases-on-other-coasts).
These towns were selected for losses. The repeated samples
describe the same battles and are not independent trials.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Keep ordinary docks and
the same hospital play in all seats. The Python scripts
run from the repository root.

```bash
campaign_arm recruit units all roll-recruit
campaign_arm measured units all roll-recruit roll-measured
campaign_arm landguard units all roll-estimate roll-split roll-landguard
campaign_arm standin units all roll-estimate roll-split roll-standin
for n in {1545..1552} 1593 1595; do
    seat=$((1 + n%4/2))
    if (( n < 1593 )); then
        bank=$work/early_fresh
        arms=(home recruit measured)
        offsets=(00 01 05 10)
    else
        bank=$work/landers
        arms=(home landguard standin)
        offsets=(00 05 10)
    fi
    for off in "${offsets[@]}"; do
        for arm in "${arms[@]}"; do run_game "$bank" "rng$arm$off" "$n" "$seat" 9000; done
    done
done
score_training() {
    local folder=$1 out=$2 left=$3 right=$4
    shift 4
    local bank=$work/$folder long=$work/${folder}_long
    python3 -I "$p/copper_panel.py" score "$bank" "$out" "$@" --arm home \
        --arm "$left:units" --arm "$right:units" --versus home
    test "$(wc -l < "$out/later.csv")" -eq 1
    follow() {
        python3 -I "$p/copper_outcomes.py" "$long" \
            --pair "$bank" "$out/games.csv" home "$left" \
            --pair "$bank" "$out/games.csv" home "$right" "$@"
    }
    follow --plan > "$out/plan"
    while read -r n seat i arm; do
        printf -v off '%02d' "$i"
        run_game "$long" "rng$arm$off" "$n" "$seat" 18000
    done < "$out/plan"
    if [[ -s $out/plan ]]; then follow > "$out/extensions.csv"; fi
}
score_training early_fresh "$work/armAll" recruit measured {1545..1552} --offsets 0 1 5 10
score_training landers "$work/landBase" landguard standin 1593 1595 --offsets 0 5 10
python3 -I "$p/copper_recruits.py" "$work/early_fresh" "$work/armAll"
python3 -I "$p/copper_training_windows.py" "$work/armAll" home recruit measured
python3 -I "$p/copper_defenders.py" "$work/early_fresh" "$work/armAll" home recruit measured --spread
for name in recruit measured; do
    python3 -I "$p/copper_stability.py" home "$name" "$work/armAll/games.csv" > "$work/armAll/$name.csv"
done
python3 -I "$p/copper_defenders.py" "$work/landers" "$work/landBase" home landguard standin
```
