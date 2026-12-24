# Training replacements while saving for the next age

**The army was often idle with money and a request in hand.**
On 1469 P1 the [earlier second boat](CLASSIC_DOCK_CLEARANCE.md)
brought Copper forward by over 26 minutes. By the end of four
games the new opening left the player with only 105 land
soldiers in total. The two tests here raised that to 144 and
159. Both also reduced deaths among the player's citizens.
Neither resolved a game by 150 minutes.

This is [one selected map](CLASSIC_ROLL_DEVELOPMENT.md#train-from-excess-income-at-idle-producers),
using Copper offsets 0, 1, 5 and 10. A [separate
test](CLASSIC_ROLL_DEVELOPMENT.md#test-replacement-training-away-from-the-selected-dock)
uses ordinary docks.

## Where the queue went empty

In all eight games the extra log of [production checks](results/classic_roll_replacement_checks.csv)
reproduced the previous commands, events and ticks. It checked
waiting unit classes and available producers about every 15
game seconds, subject to the script budget. A single unfilled
request can appear many times.

| Minutes | Opening | Checks | No military unit in production | Idle, request ready but blocked by budget | Also fits the forecast |
| --- | --- | ---: | ---: | ---: | ---: |
| 90–105 | Ordinary | 236 | 3 | 0 | 0 |
| 90–105 | Dock cleared | 236 | 127 | 53 | 39 |
| 105–120 | Ordinary | 232 | 7 | 0 | 0 |
| 105–120 | Dock cleared | 232 | 130 | 96 | 71 |

In every blocked observation in this table, the budget held
the full cost of the pending age. For each resource divide
the remaining shortfall by the most recent 60 updates of
income. Use the longest of those waits. If any shortfall
has no income, skip the purchase. Otherwise only draw on
the reserve if a positive wait stays unchanged after paying.
These are opportunities before the remaining order checks.

## What the AI bought

Both pilots run after the ordinary queue and emergency
defense in Bronze through Middle. They require the ordinary
land economy, at least twelve workers including boats, an advance underway
in the AI's plan with the full cost reserved, no military unit
in production, a free producer and an existing request for a
regular land combatant. They leave food for two citizens.

* `recruit` buys at most one unit and subtracts it from the
  request when training succeeds.
* `measured` also limits the price in each resource drawn
  below the reserve to half its measured income.

At minute 93.53 on offset zero the player needed 1,937 food,
1,376 gold and 1,311 iron. The respective incomes were 325,
113 and 90. Iron would take 14.57 income periods, the longest.
A Horseman at 60 food and 60 gold still left iron slowest.
The half-income rule rejected the 60 gold charge and chose
a Chariot Archer at 60 wood and 45 gold.

The [257 receipts](results/classic_roll_replacement_payments.csv)
match individual accepted orders, techs and unit classes.
One stock reading differed from the amount implied by the
order and its reported price, with 50 less food on hand.
All purchases passed the rule even with the stock at
purchase. This is a check of the estimate. Actual incomes
and the next orders change it.

## Results at 150 minutes

The [game table](results/classic_roll_replacement_games.csv)
uses the same clock across all twelve trials. The control
in every column below already clears the launch. The
[army reports](results/classic_roll_replacement_land.csv)
use the last Classic view before each quarter hour and count
training and raids from minute 45. Ships enter the overall
army and military losses. They are excluded from the land
force in Classic's view.

| Total across four games | No change | Recruit | Measured |
| --- | ---: | ---: | ---: |
| Extra orders | 0 | 132 | 125 |
| Land soldiers before minute 120 | 74 | 94 | 76 |
| Land soldiers before minute 150 | 105 | 144 | 159 |
| Weakest land army at that last report | 1 | 7 | 20 |
| Reports facing stronger opposition | 43 | 9 | 17 |
| Of those, no land soldiers | 25 | 2 | 2 |
| Citizens ordered | 462 | 465 | 459 |
| Soldiers dispatched on raids | 184 | 84 | 104 |
| All military units remaining | 167 | 201 | 216 |
| Military losses at list price | 63,745 | 67,550 | 70,960 |
| Enemy military losses less own | −7,660 | −13,275 | −15,555 |
| Own citizen combat deaths | 194 | 149 | 157 |
| Enemy citizen combat deaths | 135 | 128 | 144 |
| Workers left | 489 | 547 | 545 |
| Total deposits | 384,789 | 390,526 | 391,522 |
| Deposit lead after losses | −166,901 | −165,448 | −151,477 |
| Games reaching Middle | 2 | 3 | 3 |

On ordinary draws, Dark arrived at minute 108.07, 113.13
and 113.42 respectively. On the other three offsets the
largest delay was 21 seconds and one roll gained nearly
two minutes. The measured rule improved the adjusted
deposit lead in three games. On offset ten it cost 5,215
and the army finished larger. The trade merits checking on
new maps because military losses rose, outgoing raids fell
and this town was still behind on every roll.

## Does the army last?

After reviewing the first 150 minutes we [followed every
game through minute 300](results/classic_roll_replacement_extended.csv).
All 126,528 earlier ticks and 892,907 recorded events matched
their originals. No game finished. These are totals over
four games with ships included.

| At 300 minutes | No change | Recruit | Measured |
| --- | ---: | ---: | ---: |
| Own workers | 458 | 397 | 432 |
| Enemy workers | 578 | 567 | 536 |
| Own army | 169 | 152 | 231 |
| Enemy army | 353 | 257 | 353 |
| Buildings | 576 | 597 | 592 |
| Largest age deficit | 4 | 4 | 2 |

Only the capped purchases kept the overall army gain. Their
margin of 62 units depended heavily on offset one, where the
count went from 32 to 97. On offset five the same player ended
with 81 workers versus 139 under the ordinary budget and 52
without the extra cap. The common opening and four offsets
show one repeatable problem with the queue. They do not
establish a general defense improvement.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The control games and their
longer runs are the ones from the dock study. Only the
passive observation also needs the original opening.

```bash
campaign_arm late spears all roll-passage roll-late
campaign_arm yield econ all roll-leaving
campaign_arm allarmy army all forcewatch roll-force
campaign_arm recruit units all roll-recruit
campaign_arm measured units all roll-recruit roll-measured
for off in 00 01 05 10; do
    cp "$scripts/rngyield$off/econ.lua" "$scripts/rnglate$off/"
    cp -R "$scripts/rnglate$off" "$scripts/rngfastarmy$off"
    cp "$scripts/rngallarmy$off/army.lua" "$scripts/rngfastarmy$off/"
    for ar in recruit measured; do
        cp -R "$scripts/rnglate$off" "$scripts/rngport$ar$off"
        cp "$scripts/rng$ar$off/units.lua" "$scripts/rngport$ar$off/"
    done
    for ar in allarmy fastarmy; do
        run_game "$work/army" "rng$ar$off" 1469 1 9000
    done
    run_game "$work/haven_full" "rnghome$off" 1469 1 9000
    for ar in late portrecruit portmeasured; do
        run_game "$work/haven_full" "rng$ar$off" 1469 1 9000
        run_game "$work/haven_full_long" "rng$ar$off" 1469 1 18000
    done
done
python3 -I "$p/copper_resupply.py" "$work/haven_full" "$work/army" 1469 "$work/portBuy.csv"
arms=(1469 --offsets 0 1 5 10 --arm late:spears,econ --arm portrecruit:spears,econ,units
    --arm portmeasured:spears,econ,units --versus late)
python3 -I "$p/copper_panel.py" score "$work/haven_full" "$work/armyTrial" "${arms[@]}"
python3 -I "$p/copper_recruits.py" "$work/haven_full" "$work/armyTrial"
python3 -I "$p/copper_scores.py" "$work/haven_full" "${arms[@]}" --training \
    --longer "$work/haven_full_long" > "$work/armyLong.csv"
```
