# Does an early Hand Axe pay for itself?

**Keep the early purchase experimental.** The cutters did
their jobs faster, and the army traded well on 11 of 12
maps where orders changed. The AI collected less metal and
its opponents got more resources. Check whether early
mining lets the AI keep the immediate wood gain.

## Conditions

Expand the [short test](CLASSIC_HAND_AXE.md) to Low
Continental seeds 1545–1560 from Prehistoric. Both seats use
Classic from `21cd0102dd`. The same player on each map
gets zero, one, five or ten extra draws on reaching Copper
in both arms. The [early check](../../tools/classic_ai/pilots/recovery/roll-axe.patch)
can propose Hand Axe every 30 seconds during Copper when
there are at least 16 cutters. Normal research continues.
The same purchase must fit the age budget and leave 150
food and 100 wood at selection and at payment.

These are 16 development maps including the four already
examined. For each map, measure both sides and all offsets
at their last shared sample through minute 150. Finish
comparisons use the individual game outcomes separately.

## Did it solve the shortage?

The AI made and [paid for](results/classic_roll_axe_full_research.csv)
38 special requests. All changed orders. Ordinary research
bought Hand Axe in 17 of 64 games. With the extra check
there were [43 purchases](results/classic_roll_axe_full_timber.csv).
The other 26 pairs matched in ticks and recorded events
after accounting for the draw receipts.

Restrict this table to the 38 affected pairs. For the
[delivery windows](results/classic_roll_axe_full_rates.csv)
use the special payment time in both games. Leave two
minutes for research before the second ten-minute window.
Pool amounts and assigned worker time. For trip length take
the median of game medians.

| Measure | Ordinary | Early check |
| --- | ---: | ---: |
| Wood carried in preceding ten minutes | 68,248 | 68,248 |
| Wood carried in following window | 73,680 | 87,147 |
| Wood per assigned worker-minute in following window | 6.13 | 7.36 |
| Median full trip in following window | 119.8 s | 104.0 s |
| [Copper samples](results/classic_roll_axe_full_wood.csv) below 100 wood | 729 / 2,163 | 593 / 2,171 |
| [Food delivered](results/classic_roll_axe_full_supplies.csv) through the common sample | 1,463,378 | 1,478,097 |
| Wood delivered | 1,055,279 | 1,059,296 |
| Gold delivered | 393,327 | 376,940 |
| Iron delivered | 415,508 | 406,876 |

The early wood gain was real. The remaining wood difference
at the common sample was only 4,017. The combined gold and
iron shortfall was 25,019. Every affected pair reached
Bronze in both games. Mean timing was 4.6 seconds later
and the median difference was seven seconds earlier.

## Where the final scores differ

The [matched games](results/classic_roll_axe_full_games.csv)
give the following changes. The lead counts actual deliveries
less replacement costs on our side, minus the same quantity
for the opponent. Positive military exchange means enemy
troop losses cost more to replace. Average the four draws
per map before taking the median. The changed-pair median
describes the affected games only.

| Early minus ordinary | Mean of 64 | Median map | Median changed pair |
| --- | ---: | ---: | ---: |
| Resource lead | −1,429 | −58 | −3,045 |
| Military exchange | +538 | +436 | +1,173 |
| Citizen combat deaths | +1.47 | 0 | +1 |
| Enemy citizen combat deaths | −9.34 | −1.13 | −2 |
| Citizens remaining | −3.05 | 0 | −2 |
| Army remaining | +0.73 | 0 | +2 |

With only the [normal draw](results/classic_roll_axe_full_spread.csv)
the military result would have been −841. The mean over
all four draws stays positive after [omitting any one
map](results/classic_roll_axe_full_influence.csv), from +399
to +721. The resource result stays negative from −1,920
to −640. The map bootstrap interval for the lead still
includes zero. The single [extended game](results/classic_roll_axe_full_extensions.csv)
on 1559 P2 with ten extra draws ended in a win at 170.65
minutes. Both arms then had 12 wins, four losses and 48
games still open at their cutoff.

### Food and losses

Of the 94 additional citizen deaths, [73 occurred when
food was strong](results/classic_roll_axe_full_summary.csv)
using the [five-minute measure](CLASSIC_FOOD_LOSSES.md).
The change was −32 in well-fed Copper and +105 in
well-fed Bronze and later. The remaining +21 split into
−10 in Copper and +31 later. There were no changes before
Copper. Lowering the weight of well-fed casualties alone
would miss the decline of 195 workers still present and
the additional 82,431 deliveries by the opponent. Our
own deliveries were down 3,728. These are totals over
matched samples. They do not identify the cause of every
later death.

### How much pressure did the AI put on the other economy?

Use [rosters](results/classic_roll_axe_full_parties.csv)
from Copper onward and match the lethal hit by attacker
and victim during the life of each party. Count miners
by work at death or their last positive delivery in the
preceding five minutes. A party that disbands releases its
survivors. They may still be far from home. The
[game totals](results/classic_roll_axe_full_sorties.csv)
include zero rows for games with no such launches.
All figures below cover the 38 affected pairs.

| Outcome | Ordinary | Early check |
| --- | ---: | ---: |
| Rostered raids | 282 | 289 |
| Raids that dealt damage | 265 | 266 |
| Soldiers sent on those 282 or 289 raids | 6,131 | 6,295 |
| Citizens killed by active raids | 884 | 554 |
| Of those, active or recent miners | 180 | 143 |
| Raid military exchange | −5,650 | +8,735 |
| Town attacks with rosters | 10 | 14 |
| Citizens killed by those town attacks | 63 | 32 |

The 330 fewer raid kills are concentrated on two maps.
On 1545 there were 135 fewer and on 1559 there were
200 fewer. The remaining maps together gained five.
Counting all enemy citizen losses, including fighting
outside these rosters, those maps account for 461 of
the 598 fewer kills. Map 1549 had the worst change in
resource lead with a combined −53,040. It is worth
separating lost opportunities to hit a mine from the
immediate effect on cutters in the [combined test](CLASSIC_ROLL_DEVELOPMENT.md#does-mining-complement-an-early-hand-axe).

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions, including `run_game`.
Completed matching games can be reused.

```bash
campaign_arm axe research all roll-axe
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/axeWhole
for n in {1545..1560}; do
    for off in 00 01 05 10; do
        for arm in home axe; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1545..1560} --offsets 0 1 5 10 \
    --arm home --arm axe:research --versus home
python3 -I "$p/copper_outcomes.py" "$long" --pair "$bank" "$out/games.csv" home axe --plan > "$out/plan"
while read -r n seat off arm; do
    run_game "$long" "$(printf 'rng%s%02d' "$arm" "$off")" "$n" "$seat" 18000
done < "$out/plan"
python3 -I "$p/copper_outcomes.py" "$long" --pair "$bank" "$out/games.csv" home axe > "$out/extensions.csv"
python3 -I "$p/copper_stability.py" home axe "$out/games.csv" > "$out/spread.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial axe
python3 -I "$p/copper_mining.py" "$bank" "$out" --trial axe --wood
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home axe
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_supplies.py" "$bank" "$out"
python3 -I "$p/copper_sorties.py" "$bank" "$out"
python3 -I "$p/copper_food_losses.py" "$work/axeFood" --study axe "$bank" "$out/games.csv" home -
cmp "$work/axeWhole/games.csv" docs/Ai/results/classic_roll_axe_full_games.csv
cmp "$work/axeWhole/spread.csv" docs/Ai/results/classic_roll_axe_full_spread.csv
cmp "$work/axeWhole/influence.csv" docs/Ai/results/classic_roll_axe_full_influence.csv
cmp "$work/axeWhole/extensions.csv" docs/Ai/results/classic_roll_axe_full_extensions.csv
cmp "$work/axeWhole/research.csv" docs/Ai/results/classic_roll_axe_full_research.csv
cmp "$work/axeWhole/rates.csv" docs/Ai/results/classic_roll_axe_full_rates.csv
cmp "$work/axeWhole/timber.csv" docs/Ai/results/classic_roll_axe_full_timber.csv
cmp "$work/axeWhole/supplies.csv" docs/Ai/results/classic_roll_axe_full_supplies.csv
cmp "$work/axeWhole/wood.csv" docs/Ai/results/classic_roll_axe_full_wood.csv
cmp "$work/axeWhole/sorties.csv" docs/Ai/results/classic_roll_axe_full_sorties.csv
cmp "$work/axeWhole/parties.csv" docs/Ai/results/classic_roll_axe_full_parties.csv
cmp "$work/axeWhole/structures.csv" docs/Ai/results/classic_roll_axe_full_structures.csv
cmp "$work/axeWhole/losses.csv" docs/Ai/results/classic_roll_axe_full_losses.csv
cmp "$work/axeWhole/casualties.csv" docs/Ai/results/classic_roll_axe_full_casualties.csv
cmp "$work/axeFood/food.csv" docs/Ai/results/classic_roll_axe_full_food.csv
cmp "$work/axeFood/episodes.csv" docs/Ai/results/classic_roll_axe_full_episodes.csv
cmp "$work/axeFood/paired.csv" docs/Ai/results/classic_roll_axe_full_paired.csv
cmp "$work/axeFood/summary.csv" docs/Ai/results/classic_roll_axe_full_summary.csv
```
