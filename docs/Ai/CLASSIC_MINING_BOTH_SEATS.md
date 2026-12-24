# Earlier mining from both seats

**Classic received 14.2% more gold and iron on the 16 fresh maps.**
The combined amount rose on 14 maps and tied on two. The
lead after replacing lost units rose by 3,886 per game and
3,341 on the median map. The main cost was losing more
troops to towers. Wins came sooner in some games. We saw
no additional wins after extending the six disputed results.

Carry the rule forward with the [live balance check](CLASSIC_RESEARCH_PAYMENT.md).
One of 309 special purchases here spent part of the wood
reserve. Measure that correction [separately](CLASSIC_ROLL_PROTOCOL.md#live-balance-check-for-earlier-mining)
before changing the default.

## What changed

The [frozen test](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check)
uses the [named upgrades](CLASSIC_MINING_REPLAY.md) from
Bronze on. With at least eight workers on a metal, Classic
can request a mining upgrade when gold is scarce. It must
still afford the upgrade, preserve the epoch budget and
have 150 food and 100 wood left. Other research uses its
ordinary rules. Hand Axe was a [separate trial](CLASSIC_JOINT_REPEAT.md).

Both players started as ordinary Classic in Prehistoric
on Low Continental maps 1617–1632 with random civilizations.
In the trial only the measured seat used earlier mining.
Play both seats with 0, 1, 5 and 10 extra random draws at
Copper. The two [ordinary zero-draw controls](results/classic_roll_ore_confirm_controls.csv)
agree on both ticks and commands. Compare all eight games
in each map and seat at their last common report up to
150 minutes. Use whole maps as the independent observations.
The [128 pairs](results/classic_roll_ore_confirm_games.csv)
include all early defeats and all 39 pairs with no change.

## Do the miners bring more back?

| Material | Paid upgrades, ordinary → trial | Carried before bonuses | Credited after bonuses | Mean gain per game |
| --- | ---: | ---: | ---: | ---: |
| Gold | 11 → 156 | 1,041,636 → 1,182,372 | 1,131,074 → 1,298,804 | +1,310 |
| Iron | 10 → 154 | 1,200,973 → 1,352,335 | 1,304,526 → 1,482,646 | +1,392 |
| Both | 21 → 310 | 2,242,609 → 2,534,707 | 2,435,600 → 2,781,450 | +2,702 |

The [purchases](results/classic_roll_ore_confirm_research.csv)
include all 309 special requests. Five waited over a minute.
One ordinary purchase in each policy left 79 wood on 1621.
The special request that broke the rule was Metal Working
on 1628, P2, ten extra draws. An earlier training order in
the same turn left 162 wood and mining used 100 of it.
The [live check](CLASSIC_RESEARCH_PAYMENT.md#what-if-training-comes-first)
delayed that payment by three seconds and kept 107 wood.

Use the [same ten minutes](results/classic_roll_ore_confirm_rates.csv)
for both policies starting two minutes after the trial
first paid for that metal. Median gold carried per assigned
worker minute rose from 5.63 to 6.69 in 87 complete pairs.
Iron rose from 5.70 to 6.63 in 86. Over the ten minutes
before the purchase the rates were 5.60 versus 5.55 and
5.72 versus 5.65 respectively. Median intervals between
consecutive full loads of 15 to the same store fell from
149.8 to 127.3 seconds for both metals. Keep the short
games in the [full totals](results/classic_roll_ore_confirm_metals.csv).

## How much depended on the draw?

The [last column](results/classic_roll_ore_confirm_spread.csv)
compares the worst of four draws under each policy for
each map and seat, then averages the differences. For
deaths use the highest count. For metals sum gold and
iron before selecting the lowest draw.

| Measure | Ordinary total | Mining total | Mean change | Change in weakest draws |
| --- | ---: | ---: | ---: | ---: |
| Gold plus iron | 2,435,600 | 2,781,450 | +2,702 | +2,454 |
| All deliveries | 10,429,098 | 10,931,500 | +3,925 | +3,341 |
| Delivery lead after losses | −469,866 | +27,584 | +3,886 | +3,091 |
| Citizens killed by the enemy | 7,769 | 7,644 | −0.98 | −2.94 |
| Workers left | 14,238 | 14,513 | +2.15 | +2.41 |
| Army left | 5,484 | 6,942 | +11.39 | +5.41 |
| Military exchange | +85,200 | −28,280 | −887 | −1,042 |

* Combined metal rose in 84 pairs and fell in five.
  The median pair gained 2,150 and the median map 3,229.
  Mean gains were 2,502 from P1, 2,902 from P2 and 2,553
  on ordinary draws alone. The 95% whole-map interval
  was +1,874 to +3,473. [Dropping one map](results/classic_roll_ore_confirm_influence.csv)
  left +2,540 to +2,882.
* The lead after losses rose in 64 pairs and fell in
  25. The median pair gained only 79. The median among
  the 89 changed pairs gained 2,923. P1 gained 4,335
  on average, P2 gained 3,438 and ordinary draws gained
  3,848. Twelve maps improved, two fell and two tied.
  The 95% interval was +2,053 to +5,848 and omitting one
  map left +3,267 to +4,185. The direction reversed
  across draws in 16 of 32 map and seat combinations.
* Giving [surplus food](CLASSIC_FOOD_SURPLUS.md) half
  credit on both sides for income and losses leaves
  +3,249 on average. Giving it no credit leaves +2,611
  on average, +1,992 on the median map and zero on the
  median pair. The [mean gain](results/classic_roll_ore_confirm_results.csv)
  remains at least 2,124 after dropping any one map.

## What did the extra troops do?

Classic lost 918 more soldiers worth an extra 124,795.
The opponent lost 298 more worth 11,315. Enemy towers
accounted for 88,850 more of our losses, while our towers
killed 27,140 less. That accounts for **115,990** of
the 113,480 decline in exchange. All other causes together
improved by 2,510. This attribution identifies where to
look for waste. A tower kill alone cannot tell us whether
the attack was worthwhile.

Classic launched 1,403 raids versus 1,336. Opponents
lost 180 completed towers versus 115, 1,407 farms versus
1,288, 336 town buildings versus 275 and 3,053 completed
buildings excluding barriers versus 2,585. They also lost
722 more citizens and received 51,578 fewer resources.
Our own completed losses fell from 3,068 to 2,839.
[Orders](results/classic_roll_ore_confirm_sorties.csv)
and receipts do not show how much of that damage any
one assault caused.

## When did the advantage disappear?

On 1617 the mean lead fell 86 despite 1,183 extra metal.
On 1622 it fell 599 despite 3,145 extra metal. P1 lost
4,019 on average there and P2 gained 2,821. The worst
pair was 1622 P1 with one extra draw. Our deliveries rose
771 but the opponent received 17,752 more. Military
exchange improved 725 and the lead fell 17,806.

The [citizen totals](results/classic_roll_ore_confirm_food_summary.csv)
also hide reversals. Seven maps improved and seven worsened.
1626 and 1629 alone saved 229 lives. Counting each game's
own food supply, 69 fewer died outside surplus and 56
fewer during it. [Matching the two food states](results/classic_roll_ore_confirm_food_paired.csv)
instead gives 52 more deaths when both had surplus,
30 fewer when only one did and 147 fewer when neither did.

On 1624 P1 with one extra draw, deaths rose from 131 to
245. Both lost ten citizens in the ten minutes after
the first change. [Later losses](results/classic_roll_ore_confirm_losses.csv)
rose from 61 to 175, including 144 on the move versus 42.
The worst burst killed 39, of whom 33 fell to longswords.
Only two of the 175 were [assigned to metal](results/classic_roll_ore_confirm_places.csv).
On the same map and seat with ten extra draws, deaths
fell from 145 to 81.

## Were workers moving to new jobs?

On the bad draw, 142 of the 144 moving victims had
received a withdrawal order most recently. In the
worst two minutes 38 of 39 were moving on a militia
withdrawal. Of these, 13 had been ordered to the same
destination twice and 18 had been redirected, 17 by
more than twelve tiles. In the log the hit at (35,61)
sent 40 of 64 nearby workers to (46,43). Just 5.757
seconds later the hit at (36,56) sent 43 of 65 to
(24,59). Thirty-two workers received both orders.

The [order histories](results/classic_roll_ore_confirm_orders.csv)
match each victim to the final accepted command. Use
the [same twelve-second limit](CLASSIC_RETREAT_ORDERS.md)
between consecutive withdrawals. Across all 89 changed
pairs after the first ten minutes, the ordinary AI lost
1,152 workers on the move, including 1,050 following
withdrawals. Earlier mining lost 1,032, including 928
following withdrawals. Of 137 deaths after a redirect
of more than twelve tiles in these mining games, 39
were on the one draw above. Across these games deaths
after a turn back fell from 31 to 28 but the bad draw
alone accounted for 19 of those 28.

These counts describe the orders before death. A raid
can force a retreat and kill workers even if running
was their best chance. Simply [suppressing turns](CLASSIC_RETREAT_TURNS.md)
has already performed poorly. Check whether large groups
can get to safety on their own side of an attack.

Both policies still had frequent collapses. At the
common cutoff 25 ordinary games and 24 mining games had
fewer than 20 workers and fewer than ten troops. The
one crossing was 1629 P1 with five extra draws, four
workers versus 21 with just one soldier in each game.

## Progression and results

All 108 Copper and 89 Bronze arrival times matched.
Among games in which both players being compared reached
the age, take the median of the paired time gains.

| Age | Reached, ordinary → mining | Matched | Earlier | Later | Median minutes saved |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dark | 83 → 83 | 82 | 52 | 12 | 0.71 |
| Middle | 71 → 73 | 69 | 59 | 9 | 2.80 |
| Renaissance | 44 → 58 | 43 | 40 | 2 | 5.22 |

By 150 minutes ordinary Classic won 16, lost 20 and
left 92 undecided. Earlier mining won 20, lost 20 and
left 88 undecided. Extend only games where the other
policy finished. Five ordinary games and one mining
game then won, all with matching prefixes. This leaves
**21 wins, 20 losses and 87 unresolved under each rule**.
The other 87 pairs did not run to 300 minutes.

## Reproduction

Use a fresh directory and the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the definition of `game`, with the [guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of `7284b8dc55` for `exe`. Keep the traces. These are
the frozen games with the original balance check.

```bash
for n in {1617..1632}; do
    for s in 1 2; do
        for off in 00 01 05 10; do
            for tag in home mining; do
                game "$work/mining$s" "rng$tag$off" "$n" "$s" 9000
            done
        done
    done
done
game "$work/mining1_long" rnghome05 1617 1 18000
game "$work/mining1_long" rnghome10 1621 1 18000
game "$work/mining1_long" rnghome10 1625 1 18000
game "$work/mining2_long" rnghome05 1629 2 18000
game "$work/mining2_long" rngmining10 1629 2 18000
game "$work/mining2_long" rnghome10 1632 2 18000

bank="$work/mining"
out="$work/finalMining"
for s in 1 2; do
    for ((n=1617; n<=1632; n+=2)); do
        python3 -I "$p/copper_confirm.py" score "${bank}$s" "$s" "$n" "$((n+1))" --trial mining \
            --longer "${bank}${s}_long" > "$work/finalmining${s}_$n.csv"
    done
done
python3 -I "$p/copper_confirm.py" join mining "$out" "$work"/finalmining[12]_*.csv --seeds {1617..1632} --controls "${bank}1" "${bank}2"
python3 -I "$p/copper_mining.py" "${bank}1" "$out" --trial mining --second "${bank}2"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --roots "${bank}1" "${bank}2"
python3 -I "$p/copper_loss_places.py" "${bank}1" "$out" --second "${bank}2"
python3 -I "$p/copper_surplus.py" "$out" --study mining "${bank}1" "$out/games.csv" home - --second "${bank}2"
python3 -I "$p/copper_food_losses.py" "$out/food" --study mining "${bank}1" "$out/games.csv" home - --second "${bank}2"
python3 -I "$p/copper_supplies.py" "${bank}1" "$out" --payments --crews --second "${bank}2"
python3 -I "$p/copper_sorties.py" "${bank}1" "$out" --second "${bank}2"
cmp "$work/finalMining/controls.csv" docs/Ai/results/classic_roll_ore_confirm_controls.csv
cmp "$work/finalMining/games.csv" docs/Ai/results/classic_roll_ore_confirm_games.csv
cmp "$work/finalMining/spread.csv" docs/Ai/results/classic_roll_ore_confirm_spread.csv
cmp "$work/finalMining/influence.csv" docs/Ai/results/classic_roll_ore_confirm_influence.csv
cmp "$work/finalMining/losses.csv" docs/Ai/results/classic_roll_ore_confirm_losses.csv
cmp "$work/finalMining/places.csv" docs/Ai/results/classic_roll_ore_confirm_places.csv
cmp "$work/finalMining/supplies.csv" docs/Ai/results/classic_roll_ore_confirm_supplies.csv
cmp "$work/finalMining/payments.csv" docs/Ai/results/classic_roll_ore_confirm_payments.csv
cmp "$work/finalMining/wood.csv" docs/Ai/results/classic_roll_ore_confirm_wood.csv
cmp "$work/finalMining/sorties.csv" docs/Ai/results/classic_roll_ore_confirm_sorties.csv
cmp "$work/finalMining/pairs.csv" docs/Ai/results/classic_roll_ore_confirm_pairs.csv
cmp "$work/finalMining/results.csv" docs/Ai/results/classic_roll_ore_confirm_results.csv
cmp "$work/finalMining/food/summary.csv" docs/Ai/results/classic_roll_ore_confirm_food_summary.csv
cmp "$work/finalMining/food/food.csv" docs/Ai/results/classic_roll_ore_confirm_citizens.csv
cmp "$work/finalMining/food/paired.csv" docs/Ai/results/classic_roll_ore_confirm_food_paired.csv
cmp "$work/finalMining/research.csv" docs/Ai/results/classic_roll_ore_confirm_research.csv
cmp "$work/finalMining/rates.csv" docs/Ai/results/classic_roll_ore_confirm_rates.csv
cmp "$work/finalMining/metals.csv" docs/Ai/results/classic_roll_ore_confirm_metals.csv
python3 -I "$p/copper_casualties.py" "$out/paths.csv" "$out/games.csv" --orders --roots "${bank}1" "${bank}2"
cmp "$out/paths.csv" docs/Ai/results/classic_roll_ore_confirm_orders.csv
```
