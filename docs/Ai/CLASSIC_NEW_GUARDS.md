# Early Copper guards and Temple spending on fresh maps

**Keep the ordinary guard budget.** In the [three selected
towns](CLASSIC_COPPER_GUARDS.md) earlier guards had saved
298 citizens over twelve games. On 16 new maps they saved
21 in the first ten minutes after the order changed and
lost 171 more later. The Temple rule had no effect on
these maps.

Use Classic with the single hospital on both sides, a
Prehistoric start and the [registered offsets](CLASSIC_ROLL_PROTOCOL.md)
0, 1, 5 and 10 at Copper. Maps 1545–1560 alternate seats
in pairs. All three policies played 64 games apiece with
the same ordinary controls. All finished with 12 wins,
four losses and 48 games unresolved at 150 minutes.
Neither comparison had a one-sided timeout.

## When early training helped

The [guard test](CLASSIC_ROLL_DEVELOPMENT.md#repeat-earlier-training-on-new-maps)
relaxes one check below four soldiers. Keep the income
requirement of twice the price of each resource spent
from savings. Allow more than one income period to close
the remaining gap. Only five of the [64 pairs](results/classic_roll_guards_fresh_games.csv)
changed orders. In those pairs the first changed guard
was a Horseman, a Simple Bowman or a Spearman.
The [receipts](results/classic_roll_guards_fresh_starts.csv)
report the available soldiers, the price of the resource
drawn from savings and income at that first change.

| Map, seat and offset | First change in minutes | Change in Bronze time in minutes | Change in citizen deaths over ten minutes | Change later |
|---|---:|---:|---:|---:|
| 1546 P2 +5 | 73.87 | +5.16 | −9 | +54 |
| 1549 P1 +1 | 83.49 | +5.69 | −4 | +44 |
| 1549 P1 +5 | 79.76 | +3.04 | +1 | +43 |
| 1551 P2 +0 | 65.82 | −1.90 | 0 | −9 |
| 1557 P1 +5 | 74.05 | +1.98 | −9 | +39 |

In the [ten minutes after each first change](results/classic_roll_guards_fresh_decisions.csv)
regular troop orders rose from 61 to 84. Out of 98 reports
per policy, threats without soldiers fell from 46 to 24.
Reports with threat exceeding friendly strength went from
76 to 78. In the [loss trace](results/classic_roll_guards_fresh_losses.csv)
41 citizens died in the first two minutes under the ordinary
rule and 40 under the candidate. In the first ten minutes
the count fell from 116 to 95. After that interval it rose
from 359 to 530. Deaths in town alone rose from 85 to 201
in that later period.

## Why changing one draw matters

| All games at each map's common cutoff | Ordinary | Early guards |
|---|---:|---:|
| Emergency defenders paid for in Copper | 10 | 52 |
| Reached Bronze | 60 | 60 |
| Citizen deaths | 3,296 | 3,446 |
| Enemy citizen deaths | 3,494 | 3,531 |
| Workers | 8,544 | 8,419 |
| Soldiers | 2,861 | 2,796 |
| Military units lost | 11,629 | 11,728 |
| Military exchange | +18,800 | +25,845 |
| Deposits | 5,927,635 | 5,888,761 |
| Adjusted deposit lead | +109,007 | +71,635 |

See the [exposure before payment](results/classic_roll_guards_fresh_exposure.csv)
and [whole-map comparisons](results/classic_roll_guards_fresh_spread.csv).
Only 1551 changed at zero extra draws, saving nine
citizens. Across all draws 1551 was the only active map
with fewer deaths. Every active map lost workers on
average. The mean change in the adjusted lead was −584
per game, ranging from −726 to −290 when omitting a map.
The approximate whole-map 95% interval spans −1,451 to
+96. The mean of each map's worst lead fell 1,794.
The average worst citizen toll rose 5.3. The [rule for a
larger screen](CLASSIC_ROLL_DEVELOPMENT.md#repeat-earlier-training-on-new-maps)
required fewer than four active maps. Exactly four changed.

## Which defenses failed later?

Replay just these five pairs with a passive production log.
The [ten replays](results/classic_roll_guards_fresh_danger.csv)
match every tick and gameplay event of their original games
after dropping the added reports. Examine the ten minutes
before each side's own worst later two-minute interval.
These intervals are selected after observing losses and
can fall at very different times. They cannot establish
the cause of a difference between policies.

* On 1549 P1 +1 the largest loss was 45 citizens to Knights
  beginning at minute 134.34. The last regular reports
  showed two soldiers in Bronze against 85 in the Middle
  Ages. The attacking side had a raid and an ordinary attack
  at the town. A shared killer class cannot identify a
  single party.
* The [gold surveys](results/classic_roll_guards_fresh_gold.csv)
  show no assigned gold workers in four reports leading up
  to that loss. The last [training check](results/classic_roll_guards_fresh_choices.csv)
  showed 15,989 food, 8,879 wood, 15 stone, 33 gold and 670
  iron. A Phalanx costing 30 food and 30 iron had an idle
  producer and a request, but failed the budget. Another
  building was training one with three land orders waiting.
* Across all ten windows, 206 of 388 checks showed fewer
  than four soldiers, greater enemy strength, an affordable
  requested class with an idle producer and no requested
  option within budget. All 206 had a request drawing on
  full age savings. In 190 no building was training a land
  soldier, and 169 had no military order in production or
  waiting. In another check we counted 14 observations of
  [one active land producer and an available alternative](CLASSIC_ROLL_DEVELOPMENT.md#train-in-a-second-building-when-one-queue-is-full).
  The two conditions can overlap. Repeated checks can
  describe the same outstanding requests.

## Temple spending

The [gold rule](CLASSIC_TEMPLE_ROLLS.md) limits certain
Temple orders while the AI has no gold crew and is short
of gold for Bronze. It had produced two extra Bronze
arrivals on older cases. In the [new games](results/classic_roll_offerings_games.csv)
all 64 offsets matched their controls. The [decision](results/classic_roll_offerings_decisions.csv)
and [loss](results/classic_roll_offerings_losses.csv)
files therefore contain only headers. The [map differences](results/classic_roll_offerings_spread.csv)
are zero. This triggered the [next 16 maps](CLASSIC_ROLL_DEVELOPMENT.md#check-the-gold-rule-on-fresh-maps)
to measure how often the rule has a chance to act.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Leave the 150-minute games
intact. The ten observer runs repeat the five changed pairs.

```bash
campaign_arm garrison units all roll-earlyguard
campaign_arm offerings units all mintgate
bank=$work/early_fresh
for n in {1545..1560}; do
    for off in 00 01 05 10; do
        for arm in home garrison offerings; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
for arm in garrison offerings; do
    out=$work/earlyG
    if [[ $arm == offerings ]]; then out=$work/earlyA; fi
    python3 -I "$p/copper_temple.py" "$bank" "$out" {1545..1560} --arm home --arm "$arm:units"
    python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" \
        --pair "$bank" "$out/games.csv" home "$arm" --plan > "$out/plan"
    test ! -s "$out/plan"
    python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" \
        --orders --base home --roots "$bank"
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/spread.csv"
done
out=$work/earlyG
python3 -I "$p/copper_pace.py" "$bank" "$out" "$out/games.csv" --first
campaign_arm heads army all forcewatch roll-force roll-observe roll-front
campaign_arm queues units all roll-estimate roll-queues
campaign_arm watchguard units all roll-estimate roll-queues roll-earlyguard
for off in 00 01 05 10; do
    cp -R "$scripts/rngheads$off" "$scripts/rngfrontline$off"
    cp "$scripts/rngqueues$off/units.lua" "$scripts/rngfrontline$off/"
    cp "$scripts/rngheads$off/army.lua" "$scripts/rngwatchguard$off/"
done
for case in 1546:05 1549:01 1549:05 1551:00 1557:05; do
    n=${case%:*}
    for arm in frontline watchguard; do
        run_game "$work/guard_choices" "rng$arm${case#*:}" "$n" "$((1+n%4/2))" 9000
    done
done
python3 -I "$p/copper_guard_choices.py" "$bank" "$work/guard_choices" "$out"
cmp "$work/earlyG/games.csv" docs/Ai/results/classic_roll_guards_fresh_games.csv
cmp "$work/earlyG/decisions.csv" docs/Ai/results/classic_roll_guards_fresh_decisions.csv
cmp "$work/earlyG/exposure.csv" docs/Ai/results/classic_roll_guards_fresh_exposure.csv
cmp "$work/earlyG/losses.csv" docs/Ai/results/classic_roll_guards_fresh_losses.csv
cmp "$work/earlyG/spread.csv" docs/Ai/results/classic_roll_guards_fresh_spread.csv
cmp "$work/earlyG/starts.csv" docs/Ai/results/classic_roll_guards_fresh_starts.csv
cmp "$work/earlyG/danger.csv" docs/Ai/results/classic_roll_guards_fresh_danger.csv
cmp "$work/earlyG/choices.csv" docs/Ai/results/classic_roll_guards_fresh_choices.csv
cmp "$work/earlyG/gold.csv" docs/Ai/results/classic_roll_guards_fresh_gold.csv
cmp "$work/earlyA/games.csv" docs/Ai/results/classic_roll_offerings_games.csv
cmp "$work/earlyA/decisions.csv" docs/Ai/results/classic_roll_offerings_decisions.csv
cmp "$work/earlyA/losses.csv" docs/Ai/results/classic_roll_offerings_losses.csv
cmp "$work/earlyA/spread.csv" docs/Ai/results/classic_roll_offerings_spread.csv
```
