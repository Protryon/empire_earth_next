# Copper defense, fishing and paid research

## Comparison

These trials follow [Irrigation at the first granary](CLASSIC_FIRST_GRANARY.md).
Use the paid rules in both seats. The [short trials](results/classic_pace_working_pilot.csv)
start in Prehistoric on 53101–53116 with alternating changed seats,
using seat two on odd seeds. The eight-map trials use the first eight.
Run through minute 120 and compare at each pair's last common sample.
Seed 53107 ends in a loss on both policies throughout, with different
end times. The rest are open at 120. Each trial reuses the same controls.
Do not add the samples together. The `age3` column caps a missing
Bronze time at the observation limit. The `bronze` column leaves it blank.

The [pressure checks](results/classic_pace_working_pressure.csv) replace
only Blue on 52401–52408, with two unchanged opponents and a population
limit of 400. Automatic garrison filling and unrestricted sight are off
for Blue. Use minute 150, except when 135 is the last common sample.
The Game 6 start (472394349) uses the recorded map, opponents' limits,
civilizations and starting resources, with the same two paid opponents
as the other restricted checks. Keep it separate.

In the pressure table, `*_collected` records the cumulative player statistics,
including the drop-off bonus. `*_credits` includes refunds. For example,
on 52407 the previous policy collected 23,337 gold but received 27,337
in credits. The working tool candidate collected 24,596 and received
24,686. Measuring only the stock increases would reverse the comparison.
Use `used` for production less positive growth of each stock. See
[how to read the town report](CLASSIC_GAME_6_REMATCH.md#distinguishing-food-collection-from-queue-refunds).

## What does a standing Copper reserve cost?

Extend the standing force one age earlier with Spearmen. Charge each
resource against six minutes of its own income. Count paid and fielded
troops, keep three free population places to begin an order, two citizen
food prices after it and the protected Irrigation price. The usual cap
makes room for up to twenty. Buy only at an idle producer.

* `shared_timer` used the normal five-second review clock. Even a town
  that bought nothing could start its first Bronze review at a different
  time. Fourteen duels changed. Treat the results as evidence about that
  whole policy.
* `own_timer` gives Copper a separate clock. Nine duels changed and
  all nine reached Bronze later or missed it. On 53103 Classic bought
  54 standing replacements in Copper. It had 10,682 food and only 75
  iron at 120. The control reached Bronze at 82.28.
* `protect` keeps the next age on time when it is already requested, at
  most two minutes of production away and at least twelve troops remain.
  Skip a purchase that would push the limiting resource past its
  projected arrival. This reached Bronze on 53103 at 84.49. The other
  changed games still took longer too. Mean delay fell from 3.5 to 1.2
  minutes. The median moved from 0.19 to 0.035 minutes.
* `gold_after_shared` kept scarce gold for a later advance on three
  older pressure starts, compared with the shared timer. It first
  changed orders after minute 120. Only 52404 lost fewer workers,
  206 instead of 249. It did not recover an age on the stalled starts.

| 16 duels | Changed | Mean change in army | Mean change in citizen deaths | Raw exchange, mean / median | Adjusted exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Shared timer | 14 | +10.8 | +5.4 | −99 / −365 | +329 / +103 |
| Separate timer | 9 | +3.9 | −2.9 | −702 / 0 | −350 / 0 |
| Protect Bronze | 8 | +3.4 | +6.2 | −828 / 0 | −495 / 0 |

Raw exchange is enemy military cost lost less our own. Adjusted exchange
accounts for each side's production less stock growth. For `protect`,
seven of the eight changed duels lost ground on raw exchange.

| Eight pressure games | Citizens killed | Median change | Mine deaths | Land workers left | Iron collected | Production less stock growth |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous default | 1,228 | 0 | 420 | 837 | 137,563 | 794,917 |
| Shared timer | 869 | −11 | 332 | 969 | 144,281 | 793,118 |
| Protect Bronze | 740 | −1 | 288 | 1,107 | 146,700 | 798,722 |
| Working tools alone | 808 | −42.5 | 306 | 1,075 | 135,827 | 762,066 |

Two rescued positions explain much of the difference for `protect`.
At 150 on 52404 there were 129 land workers instead of three, and
52405 had 137 instead of 15. Those maps avoided 382 of the 488 deaths.
The Game 6 command stream was unchanged with the first reserve.
Testing `combined` with the new research priorities on eight duels
also showed a cost. Its army was smaller by 9.5 on average and 5.5
at the median relative to the previous default. Leave the reserve
experimental. Retest it specifically when the town is exposed to
several active enemies and check whether those defenders survive.

## Fishing boats after Stone

The usual replacement request can wait for a free citizen and unmet
food demand. The `fleet` test let an active fishery replace a boat
independently, up to twelve. It required an idle dock, no idle or
waiting boats, room for a worker, stock for four boats and a known
fishing job within 24 tiles without nearby danger. Wait 90 seconds
after losses and a minute between orders.

Only two of eight short duels changed. One lost twelve more fishing
boats. At 120 minutes, fishing receipts fell by 120 across seven
surviving pairs. The recorded Game 6 start issued exactly the same
commands as before, including twelve initial boats. Enemy ships sank
seven of them between 104 and 125 minutes. A diagnostic replay kept
the same commands and checksums. The first reason given on 150 reviews
was a busy dock 76 times, an idle boat 46 times and a moving boat 28
times. There were fish available every time. None of the selected
fishing jobs was within 24 tiles of its dock. The two observed docks
accepted 48 warship orders from minute 100 to 150. Extra boats would
still face long trips through disputed water. Look at a safe, closer
drop-off and the cost of naval defense before increasing the queue.

The `harbor` test tried a dock near a working cluster of at least
three fishing boats, with room to place it on reachable shore within
30 tiles of town and no known danger nearby. In the Game 6 start five
surveys identified a cluster. None produced a dock request. The commands
were unchanged. Compared with `tools`, one of eight duels changed.
Across seven pairs still running at 120 the total extra fish delivered
was 20 and the boat count did not change. Leave this out.

## Wood for a mine or a new plot?

With `tools` on the Game 6 start, Blue reached Bronze at 62.44 minutes
with 104 food and 20 wood on its first research review. The live price
of Hardened Chisel was 150 food and 100 wood. A trace found 118 reviews
before the order. Four saw enough money and still deferred the order
for the next field. At 64.40 the balance was 184 food and 100 wood.
The two commitments can each reserve the same wood against the other.

The `before_fields` trial lets a newly unlocked metal tool use wood
set aside for a new plot during the two-minute window. It still needs
an eligible crew, a producer, the full price and no home alert.
Irrigation and the first granary retain their priorities.

The short table pairs all versions against the first granary release.
Compare the **current** rows of `tools` and `before_fields` by seed
to isolate this edit. Their shared stop times match. For `harbor`
and `before_fields` in the pressure table, **previous** is `tools`.

* Three of 16 short games changed. Gold rose in all three, iron in
  two. Mean changes across 16 were +173 gold and +141 iron. Two armies
  shrank and one grew, for a mean change of −4.2 units. All three
  median changes were zero. Both mining tools still arrived within
  five minutes in eight seats. Irrigation still met the five-minute
  mark in all 16.
* In the Game 6 start Hardened Chisel moved from 84.19 to 64.40,
  Metal Working from 84.45 to 68.57. Irrigation remained at 44.63.
  Dark moved from 76.5 to 81.4 minutes. At 150, land workers rose
  from 179 to 220, deaths fell from 73 to 49, iron rose from 30,162
  to 31,227 and gold from 23,839 to 25,444. The army was larger at
  120 (213 versus 129) and smaller at 150 (159 versus 184).

Only 52407 changed among the eight pressure trials. At 150 it had
41 fewer land workers, 22 fewer troops and 75 more civilian deaths.
The median change for all eight was zero. This comparison reaches
150 in every pair, so use the `before_fields` rows for both sides.
The earlier comparison against the first granary release stops at
135 for one pair. The contrasting outcomes on 52407 and the Game 6
start leave the cost of postponing new plots uncertain. Keep the
exception out of the default while checking for repeated deferrals.
