# Would earlier woodcutting research help in Copper?

**Hand Axe sped up cutting on 1559.** It changed only two
of the eight selected games. Both had the same opening
through the purchase. Widen the test before judging its
effect on age timing or defense.

## How often the towns were short

Use the 64 [ordinary games](results/classic_roll_wood_stocks.csv)
from the [mining comparison](CLASSIC_MINING_FULL.md) and
its common cutoff for each map. The [age table](results/classic_roll_wood_controls.csv)
counts half-minute reports with at least 15 land citizens.
A town that stays in an age longer contributes more samples.
The purchase column counts reports after payment, including
the time spent researching.

| Age | Reports | Mean cutters | Under 100 wood | At least 1,000 food | Paid for Hand Axe |
| --- | ---: | ---: | ---: | ---: | ---: |
| Copper | 3,161 | 29.6 | 43.5% | 57.5% | 3.4% |
| Bronze | 3,003 | 44.6 | 22.3% | 83.9% | 14.8% |
| Dark | 2,572 | 50.3 | 5.8% | 94.7% | 21.3% |

In 1,346 of those Copper observations the player had at
least ten cutters, less than 100 wood and no purchase yet.
In 900 other observations, across 52 games, there were at
least 16 cutters, at least 250 food and at least 200 wood
before buying Hand Axe. The raw stock check leaves out
the epoch reserve, producer queues and research schedule.

## When the AI could pay

The [pilot](../../tools/classic_ai/pilots/recovery/roll-axe.patch)
checks in Copper every 30 seconds. With 16 cutters the
100 food and 100 wood purchase must leave at least 150
food and 100 wood and satisfy the existing age budget.
The same margins apply at dispatch. The standard research
manager keeps running. Both arms use ordinary mining.

Take the [four maps](CLASSIC_ROLL_DEVELOPMENT.md#wood-in-copper)
with the most low-wood reports under the ten-cutter condition
from Copper onward. Test zero and five draws in the same
rotating seat. All six games on 1546, 1558 and 1560 matched
their controls through the end. On 1560 with five draws
both arms bought the upgrade in Bronze.

On 1559 P2, both offsets [paid](results/classic_roll_axe_research.csv)
at 46.51 minutes and left 817 food and 240 wood. In the
ten minutes before payment each side carried 915 wood
in 61 loads. Start the next [ten-minute measurement](results/classic_roll_axe_rates.csv)
two minutes after paying.

| Extra draws | Carried wood, ordinary → pilot | Per assigned minute | Median full trip |
| ---: | ---: | ---: | ---: |
| 0 | 1,125 → 1,320 | 6.27 → 7.11 | 121.3 → 105.6 s |
| 5 | 1,125 → 1,275 | 6.29 → 7.02 | 121.4 → 106.0 s |

Compare [wood stock](results/classic_roll_axe_wood.csv)
through Copper. Across the two affected games, under-100
reports fell from 74 to 58 out of 88 on each side. The
two trials placed one fewer citizen training order apiece
in the first ten minutes of Copper. Bronze came 46 seconds
later on zero draws and 42 seconds earlier on five draws.

At the shared cutoff on 1559, [wood delivered](results/classic_roll_axe_timber.csv)
rose by 1,725 and [food](results/classic_roll_axe_supplies.csv)
by 9,435. Iron fell by 1,802. All four runs ended in wins.
The [lead after losses](results/classic_roll_axe_games.csv)
moved by −6,039 on zero draws and +2,794 on five. A single
map cannot establish an effect across openings. Keep this
pilot inside the wider development set.

## Reproduction

Start with the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Reuse any identical
completed controls if they are still available.

```bash
campaign_arm axe research all roll-axe
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/axeFirst
for n in {1545..1560}; do
    for off in 00 01 05 10; do
        run_game "$bank" "rnghome$off" "$n" "$((1+n%4/2))" 9000
    done
done
for n in 1546 1558 1559 1560; do
    for off in 00 05; do
        run_game "$bank" "rngaxe$off" "$n" "$((1+n%4/2))" 9000
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1546,1558,1559,1560} --offsets 0 5 --arm home --arm axe:research --versus home
python3 -I "$p/copper_outcomes.py" "$long" --pair "$bank" "$out/games.csv" home axe --plan > "$out/plan";cat "$out/plan"
python3 -I "$p/copper_stability.py" home axe "$out/games.csv" > "$out/spread.csv"
test ! -s "$out/plan"
python3 -I "$p/copper_mining.py" "$bank" "$out" --trial axe --wood
mkdir -p "$work/timberBaseline"
awk -F, 'NR==1||$3=="home"' docs/Ai/results/classic_roll_mining_full_games.csv > "$work/timberBaseline/games.csv"
python3 -I "$p/copper_supplies.py" "$bank" "$work/timberBaseline"
python3 -I "$p/copper_supplies.py" "$bank" "$work/axeFirst"
cmp "$work/timberBaseline/wood.csv" docs/Ai/results/classic_roll_wood_controls.csv
cmp "$work/timberBaseline/supplies.csv" docs/Ai/results/classic_roll_wood_stocks.csv
cmp "$work/axeFirst/games.csv" docs/Ai/results/classic_roll_axe_games.csv
cmp "$work/axeFirst/research.csv" docs/Ai/results/classic_roll_axe_research.csv
cmp "$work/axeFirst/rates.csv" docs/Ai/results/classic_roll_axe_rates.csv
cmp "$work/axeFirst/timber.csv" docs/Ai/results/classic_roll_axe_timber.csv
cmp "$work/axeFirst/supplies.csv" docs/Ai/results/classic_roll_axe_supplies.csv
cmp "$work/axeFirst/wood.csv" docs/Ai/results/classic_roll_axe_wood.csv
cmp "$work/axeFirst/spread.csv" docs/Ai/results/classic_roll_axe_spread.csv
```
