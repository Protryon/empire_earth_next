# Classic workers trapped at an unfinished settlement

On [503 p2 in the production pilot](CLASSIC_PRODUCTION.md#four-fresh-maps)
a wood drop site tied up 61 citizens. This happened in an AI match.
The third human playtest never showed a comparable spike. Classic
peaked at 14 citizens building or repairing in that log.

## Why the usual cancellation missed it

At 85:11.477 Classic placed settlement 33556247 at (35,74), beside
wood at (35,73). At 85:31.997 five builders were within three tiles.
At 109:01.721 there were 61. The team reported no stalled builders
at any of 49 inspections. The settlement had one of 3,000 HP at
every inspection and received zero deliveries.

The [gather goal](../crates/ee_sim/src/units/gather.rs) can send a
non-farm gatherer to help with [nearby unfinished storage](../crates/ee_sim/src/units/world.rs)
while returning a load. The AI issued only 15 repair orders to
this site. Counting those orders misses workers joining on their
own. The original [build manager](../data/ai/classic_lua/build.lua)
waited for an explicit stall signal that never came.

## Comparing the options on the same save

The new rule requires a placed, unfinished Settlement or Town
Center at exactly one HP and at least eight citizens actively
building it within three tiles for a full minute of consecutive
checks. Losing any condition resets the timer. Classic cancels
that foundation, marks the spot with its existing ten-minute
exclusion and lets the workers return to their own jobs. The log
records `build.blocked` with the building, position, count and
elapsed milliseconds. Ordinary construction and repairs keep
their existing rules.

The original run matched through 7,737 ticks. Restoring the
85-minute save and adding a crew observer matched all 1,754
remaining ticks. The [trial rows](classic_build_crew.csv) cover
the same 25 minutes on that save. Each difference is for seat
two against the unchanged control. Positive losses mean more
deaths. Deliveries exclude refunds. Every moving variant sent
only builders in the indicated tiles toward town.

| Action | Interventions | Land deaths | Army deaths | Buildings lost | Gathering at end | Army at end | Wood delivered | All delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Observe | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Move center tile | 22 | +13 | −7 | +5 | +30 | +15 | +4,963 | +2,795 |
| Include four neighbors | 3 | +1 | −19 | +5 | +61 | +25 | +7,078 | +6,675 |
| Include diagonals too | 2 | +1 | −13 | −1 | +57 | +8 | +6,438 | +6,534 |
| Cancel foundation | 1 | −4 | −3 | +2 | +59 | +51 | +7,524 | +6,743 |

Moving only workers on the exact tile never opened the store.
Including the four neighbors yielded a first delivery at 89:32.594.
Including the diagonals freed the footprint earlier. Two moves
of 12 builders each allowed progress to 970 HP and the first
delivery at 88:40.496.

At 86:55.103 the cancellation trial freed the crew with 17 in
range after 61.56 seconds. The 80-wood refund is separate from
the 7,524 additional wood delivered. Food deliveries fell by
1,279 and the opponent delivered 5,917 fewer total resources.
Military exchange improved by 1,535. The relative balance
after deliveries and losses improved by 15,595. Removing the
observer reproduced every tick of this trial.

Choose the single cancellation. It releases the crew promptly
without repeated move orders, including in cases where the
footprint cannot be cleared. This one example estimates the
cost of the failure on 503. It gives little evidence about how
often the rule helps elsewhere.

[Recreate the save and trials](CLASSIC_SUPPLY_TESTS.md#checking-a-stuck-drop-site).
