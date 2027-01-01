# Why Blue had to wait for farms

In the [nine game eight rematches](CLASSIC_GAME_8_REMATCHES.md#does-yellow-need-carthage),
**food limited Blue's Copper payment in all nine games.** Yellow reached
Copper an average of 8.4 minutes sooner, with a median lead of 7.1
minutes. Two thirds of the difference in the rate of food deliveries
while saving came from land. Enemy raids also hit Blue harder.
These are three starting positions on the same map. They cannot tell
us how often this happens on other maps.

## What took the time?

Use the Prehistoric start with Classic `9dd62fbcf9` in all three seats.
Keep ordinary vision and paid garrisons. Blue uses the player's seven
bonuses. Vary Red and Yellow as in the rematches. HBY has the original
packages and HHH gives all three players Blue's package.

| Blue minus Yellow | Mean minutes | Median minutes | Blue later |
| --- | ---: | ---: | ---: |
| Request for Copper | +2.34 | +1.10 | 6/9 |
| Time from request to payment | +6.14 | +6.08 | 9/9 |
| Arrival in Copper | +8.42 | +7.14 | 9/9 |

Use the strategy's request, the accepted research command and the
actual age change. Measure each player's income between its own request
and payment. Average the nine rates, giving each game equal weight.

| While saving for Copper | Blue | Red | Yellow |
| --- | ---: | ---: | ---: |
| Food delivered per minute | 191.9 | 207.1 | 275.8 |
| From land | 106.4 | 133.4 | 162.3 |
| From fishing | 85.5 | 73.7 | 113.6 |
| Games limited by food | 9 | 5 | 5 |
| Games limited by gold | 0 | 4 | 0 |
| Games limited by iron | 0 | 0 | 4 |

At payment Blue had on average 10 food, 743 gold and 427 iron
left over. It ordered 35.9 citizens and lost 21.8 to enemies during
the saving interval. Yellow ordered 39.8 and lost 2.9. The longer
Blue has to wait, the more time an opponent has to raid.

In HHH Blue requested Copper at 33:12, 48 seconds before Yellow.
Blue earned 3,140 food in 16:39 and used 1,550 outside the age
payment. Yellow earned 3,236 in 11:00 and used 1,650 outside it.
Both paid 1,584 food. There is little evidence here for excessive
food spending by Blue. In HBY Blue used 2,300 food outside the
payment and lost 33 citizens during the wait. Yellow used 1,540
and lost none. The cost of rebuilding matters too.

| HBY | Copper reached | First report of unfinished fields | Six staffed fields |
| --- | ---: | ---: | ---: |
| Blue | 56:22 | 56:30 | 61:00 |
| Yellow | 43:16 | 43:30 | 50:30 |

[Orders and field reports](results/classic_pace_food8_advances.csv)
give game times in milliseconds. Field reports are sampled and can lag
the actual start. The [resource accounts](results/classic_pace_food8_prices.csv)
use the paid prices from `cp spend`. For each resource take the first
delivery snapshot after its final shortfall, using the order if already
funded and the payment as an upper bound. The latest determines the
bottleneck. The exact instant between snapshots is unknown.
`other_net` is opening stock plus receipts minus the price and closing
stock. It includes other credits. Red's gold on HBH has a residual
of −21, so avoid treating it as a purchase breakdown.

## What could Blue hunt?

At minute 40 the nine games averaged 18.7 citizens gathering from
animals for Yellow and 1.2 for Blue. At minute 60, Yellow averaged
15.4 farmers to Blue's 3.7. By then the total food gap averaged
4,129 (median 4,361), with 3,253 from land. Every one of the
[486 five-minute observations](results/classic_pace_food8_seats.csv)
reconciles cumulative food with land and boat deliveries. The crew
report is the nearest half-minute observation within 15.5 seconds.
`enemy` counts citizen deaths attributed to either opponent.

Replay HHH with an observer on each resource refresh near the beginning
of a game minute. The replay matched [all 5,351 checks and 7,913 commands
and samples](results/classic_pace_food8_observer.csv) through minute 76.
At 40:09 Blue had 24 people and boats assigned to food, exactly what
it requested. Twelve worked bushes and twelve fished in the nearest
crew report. Five eligible goats had 602 food left. All five were
outside the 45-tile circle around town. At 50 minutes the eligible
animals outside the circle still held 882 food. No one was assigned
to them. At 55 minutes nine workers had orders on four of them.

The [animal records](results/classic_pace_food8_animals.csv)
and [eligibility counts](results/classic_pace_food8_eligibility.csv)
apply the existing search. A live animal must be reachable on land,
near a built drop site, allowed by the current home policy and clear
of local enemy influence and recent herd losses. Each worker must
still have a safe route. A herd may become unsafe after dispatch.
An assigned worker can therefore remain on an ineligible target.
The food planner uses a separate 45-tile count for new hunting jobs.
A free slot near an outpost can be invisible to that count.

## Reading old and new logs

On the PGO build used in these comparisons, `cp food hunt` includes
every citizen with an attack goal. The tables above use
`hunt_report - attack` to isolate gather goals on animals. This
also removes attacks on live prey. Earlier logs cannot recover the
latter from these two fields.

Since `443b23ded5`, the [report](../../crates/ee_sim/src/ai/next_trace.rs)
checks the attack target against the same animal family used for
citizen losses. `hunt` includes gathering from animals and attacking
animals. `hunt_attack` counts the second group. Use
`hunt - hunt_attack` for the comparable gathering count and
`attack - hunt_attack` for other attack goals, including unresolved
targets. The change affects reporting only. The frozen PGO comparisons
continue to use the old log format.
