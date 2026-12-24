# Paying for a defender when the army is almost gone

**Training from a second building helped one town.
Spending the next age's reserve helped briefly in more
towns.** Neither is ready to ship. The first rule needs
[a frequency check on other maps](CLASSIC_ROLL_DEVELOPMENT.md#check-a-second-producer-away-from-the-selected-towns).
Both reserve rules lost more citizens overall, including
heavier losses near home.

## Two different problems

The [earlier production histories](CLASSIC_NEW_GUARDS.md#which-defenses-failed-later)
showed both empty queues and requests blocked at one
building while another was free. All three experiments
require fewer than four soldiers, at least twelve workers
and greater enemy threat than friendly strength. Routine
orders have priority. Keep food for two citizens.

* [Second producer](CLASSIC_ROLL_DEVELOPMENT.md#train-in-a-second-building-when-one-queue-is-full)
  applies in Bronze when exactly one building has a land
  soldier in active training. Other units can be waiting.
  If none of the requested land soldiers can start at a
  free building, try an affordable substitute. Keep the
  requests. Reserve the largest pending price for each
  resource it would use. Keep the ordinary epoch budget.
* [Income and stock](CLASSIC_ROLL_DEVELOPMENT.md#pay-for-a-defender-before-an-attack-empties-a-town)
  apply to an empty military queue in Bronze or Dark.
  Try to fill one existing request after ordinary relief
  fails. The town is saving the full cost of advancing
  and at least one resource is over three income periods
  short. If the purchase would spend below the goal,
  `earn` requires twice the price in recent income for
  that resource. It waives the requirement to refill
  the entire shortfall in one period. `buffer` can also
  accept six times the price in stock.

Run Classic against Classic from Prehistory on 1546 P2,
1549 P1, 1551 P2 and 1557 P1. These towns were selected
for earlier losses. Use the same 16 controls at 0, 1, 5 and
10 extra draws at Copper. Score the second producer and
the two reserve rules separately. All 64 distinct games
reached the 150-minute limit. No extensions were needed.

## Receipts

[Every second-producer purchase](results/classic_roll_second_defenders.csv)
matched an accepted order. Eight bought a Phalanx, one a
Horseman. Six came on 1549 with one extra draw. At minute
129.75 the town had no soldiers, four military orders
including three land orders, one land soldier in active
production and a blocked request for a Simple Bowman.
A free Barracks started a Phalanx. A paid soldier can
still die before reaching a threatened citizen.

[The reserve audit](../../tools/classic_ai/pilots/recovery/copper_reserve_orders.py)
checked 156 [orders](results/classic_roll_crisis_payments.csv)
against the buyer, time, unit technology, actual payment
receipt and rule. The income arm made 77 additional
purchases through this rule. Of 79 in the stock arm,
20 qualified on income and 59 needed the stock exception.
These are gross purchases, before any displacement of
later orders.

The audit checked the balances at decision and again at
payment. Only one differed. On 1549 P1 with one extra
draw, at 6,679,718 ms, four citizen orders spent 200
food before the Short Sword order. The 30 food and
30 iron payment still qualified. No emergency purchase
in either trial changed eligibility on rechecking.

## What happened after the first different order

The first purchase can occur at different times. Compare
each with its own matching control period. Sum only periods
starting with an actual change. A report counts as exposed
when the town reports a threat and zero soldiers. Reports
from one game measure time in that situation.

| Control → trial | Second producer | Income | Stock |
|---|---:|---:|---:|
| Pairs with new orders out of 16 | 3 | 9 | 9 |
| Citizen deaths in first two minutes | 3 → 2 | 57 → 47 | 41 → 36 |
| Citizen deaths in first ten minutes | 23 → 24 | 140 → 122 | 121 → 110 |
| Exposed reports in first ten minutes | 30 → 24 | 47 → 10 | 45 → 8 |
| Enemy stronger in first ten minutes | 41 → 41 | 104 → 90 | 93 → 77 |
| Citizen deaths after ten minutes | 100 → 71 | 400 → 501 | 437 → 515 |
| Of those, near town | 23 → 10 | 83 → 198 | 93 → 147 |
| Exposed reports after ten minutes | 45 → 9 | 141 → 73 | 144 → 59 |
| Enemy stronger after ten minutes | 80 → 31 | 242 → 254 | 259 → 232 |

More time with at least one soldier did not prevent
severe losses. On 1546 P2 without extra draws, the income
rule saved five citizens in the first two minutes but
lost five more by ten minutes. At minute 147.42 a two-minute
window began in which 42 citizens died, 25 to Pikemen.
The control's largest later window lost 13. On 1549 P1
with five draws, both rules cut first-ten-minute deaths
from seven to two. In the stock trial, a Middle Ages
battleship then accounted for 26 deaths in a single
two-minute window. This is a separate defense problem.
It says little about whether a land defender was the
right purchase in the original fight.

## Whole games

The table includes all unchanged pairs. Completed losses
count attributed removals of finished buildings other
than gates and walls. Military exchange is the opponent's
lost unit cost less ours for military units alone.
Adjusted lead uses actual deposits less replacement cost
for all lost units on both sides.

| Trial minus control across 16 pairs | Second producer | Income | Stock |
|---|---:|---:|---:|
| Friendly citizen combat deaths | −28 | +83 | +67 |
| Enemy citizen combat deaths | −24 | +14 | +36 |
| Workers left | −4 | −68 | −38 |
| Military units left | +25 | −8 | +88 |
| Military units lost | +8 | +124 | +129 |
| Own military cost lost | +2,315 | +13,480 | +17,930 |
| Military exchange | −4,815 | +1,860 | −6,095 |
| Buildings removed | −18 | −3 | +11 |
| Completed losses | −15 | +7 | +20 |
| Of those, farms | −10 | +15 | +15 |
| Deposits | +924 | +1,545 | −8,359 |
| Enemy deposits | +6,111 | −3,748 | −11,890 |
| Adjusted lead | −9,652 | +1,653 | −4,864 |
| Reached Bronze | 0 | 0 | 0 |
| Reached Dark | 0 | 0 | −2 |
| Reached Middle | −1 | −1 | −1 |

The second building changed three games. On 1549 it cost
12 citizens on one draw and saved 39 on five. On 1557
it saved one on ten draws. The ordinary draw alone
would have shown no difference. For the stock trial,
zero draws alone saved nine citizens on four maps.
The full set lost 67 more. Mean worst citizen toll per
map rose by three for the second building, 17.5 for
income and two for stock.

On 1549 with five draws, Dark came at minute 120.31 in
the control, 122.57 with the second building, 133.3 with
income and never by the limit with stock. The control
alone reached Middle. Keep the defense and age results
separate. Four selected maps cannot predict how often
the later losses recur.

## Tables and tests

| Evidence | Second producer | Income and stock |
|---|---|---|
| Games | [32](results/classic_roll_second_games.csv) | [48](results/classic_roll_crisis_games.csv) |
| Later pair cutoffs | [None](results/classic_roll_second_later.csv) | [None](results/classic_roll_crisis_later.csv) |
| Reports | [Exposure](results/classic_roll_second_exposure.csv) and [effects](results/classic_roll_second_effects.csv) | [Exposure](results/classic_roll_crisis_exposure.csv) and [effects](results/classic_roll_crisis_effects.csv) |
| Losses | [Citizens](results/classic_roll_second_losses.csv), [troops](results/classic_roll_second_casualties.csv), [buildings](results/classic_roll_second_structures.csv) | [Citizens](results/classic_roll_crisis_losses.csv), [troops](results/classic_roll_crisis_casualties.csv), [buildings](results/classic_roll_crisis_structures.csv) |
| Map comparisons | [Second](results/classic_roll_second_spread.csv) | [Income](results/classic_roll_crisis_earn.csv) and [stock](results/classic_roll_crisis_buffer.csv) |
| Script checks | [Queue and prices](../../tools/classic_ai/pilots/recovery/second_tests.lua) | [Spending rules](../../tools/classic_ai/pilots/recovery/crisis_tests.lua) |

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Share the same control
games in both comparisons.

```bash
campaign_arm second units all roll-estimate roll-split roll-standin roll-second
campaign_arm earn units all roll-earn
campaign_arm buffer units all roll-earn roll-buffer
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/secondScreen
for n in 1546 1549 1551 1557; do
    for off in 00 01 05 10; do
        for arm in home second; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1546 1549 1551 1557 --offsets 0 1 5 10 \
    --arm home --arm second:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home second "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home second --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home second
for arm in second; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"

bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/crisis
for n in 1546 1549 1551 1557; do
    for off in 00 01 05 10; do
        for arm in earn buffer; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1546 1549 1551 1557 --offsets 0 1 5 10 \
    --arm home --arm earn:units --arm buffer:units --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home earn --pair "$bank" "$out/games.csv" home buffer "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home earn buffer --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home earn buffer
for arm in earn buffer; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_reserve_orders.py" "$bank" "$out"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
cmp "$work/secondScreen/games.csv" docs/Ai/results/classic_roll_second_games.csv
cmp "$work/secondScreen/later.csv" docs/Ai/results/classic_roll_second_later.csv
cmp "$work/secondScreen/exposure.csv" docs/Ai/results/classic_roll_second_exposure.csv
cmp "$work/secondScreen/effects.csv" docs/Ai/results/classic_roll_second_effects.csv
cmp "$work/secondScreen/casualties.csv" docs/Ai/results/classic_roll_second_casualties.csv
cmp "$work/secondScreen/second.csv" docs/Ai/results/classic_roll_second_spread.csv
cmp "$work/secondScreen/structures.csv" docs/Ai/results/classic_roll_second_structures.csv
cmp "$work/secondScreen/defenders.csv" docs/Ai/results/classic_roll_second_defenders.csv
cmp "$work/secondScreen/losses.csv" docs/Ai/results/classic_roll_second_losses.csv
cmp "$work/crisis/games.csv" docs/Ai/results/classic_roll_crisis_games.csv
cmp "$work/crisis/later.csv" docs/Ai/results/classic_roll_crisis_later.csv
cmp "$work/crisis/exposure.csv" docs/Ai/results/classic_roll_crisis_exposure.csv
cmp "$work/crisis/effects.csv" docs/Ai/results/classic_roll_crisis_effects.csv
cmp "$work/crisis/casualties.csv" docs/Ai/results/classic_roll_crisis_casualties.csv
cmp "$work/crisis/earn.csv" docs/Ai/results/classic_roll_crisis_earn.csv
cmp "$work/crisis/buffer.csv" docs/Ai/results/classic_roll_crisis_buffer.csv
cmp "$work/crisis/structures.csv" docs/Ai/results/classic_roll_crisis_structures.csv
cmp "$work/crisis/payments.csv" docs/Ai/results/classic_roll_crisis_payments.csv
cmp "$work/crisis/losses.csv" docs/Ai/results/classic_roll_crisis_losses.csv
```
