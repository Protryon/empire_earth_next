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

## Opening experiments

Keep both changes below off. They gave two useful leads for a different
problem. The town can lose farm jobs when wild food remains available,
and two sensible construction priorities can each expect the same wood.
The 12 other openings start from the previous release comparison's
61701 through 61712, seat one on odd seeds and seat two on even seeds.
They use the frozen comparison permissions and a single changed seat.

### Count outlying herds

In Stone and Copper, if the local search found no game and no citizens
were hunting, count the animals already eligible in the wider search.
Leave checks on the job and route intact. Run this in all three Classic
seats on the nine civilization combinations above. The new count fired
for Blue in all nine and also for Yellow in one. These are nine ways to
play the same map, with shared terrain and some identical opponents.

| Blue's deposits or workers | Minute | Mean change | Median change |
| --- | ---: | ---: | ---: |
| Food | 50 | +73 | 0 |
| Food | 60 | +106 | +5 |
| Food | 70 | −53 | −227 |
| Food | 85 | −987 | −1,199 |
| Farm workers | 85 | −6.1 | −6 |
| Metal | 85 | +429 | +167 |
| Army | 85 | +1.9 | −5 |

The immediate order can work. In HHH six hunters received new orders
at 40:04 and 40:14. Five IDs had comparable citizen activity on both
sides. In ten minutes they delivered 165 food instead of 30 but no
metal instead of 171. Exclude the sixth ID because it referred to a
different object in the control. This is a delivery audit. It cannot
attribute the town's later changes to the individual hunters.

At minute 85 food was lower in seven games, farm staffing lower in
seven and enemy kills of Blue's citizens higher in six. On all 12
other starts, the commands, samples and simulation checks stayed
identical through 82 minutes. The search is too specific to explain
a general weakness.

[Paired commands](results/classic_pace_trials8_animal_pairs.csv) ·
[Search results](results/classic_pace_trials8_animal_flags.csv) ·
[Blue over time](results/classic_pace_trials8_animal_counts.csv) ·
[Changes](results/classic_pace_trials8_animal_summary.csv) ·
[Worker deliveries](results/classic_pace_trials8_deliveries.csv)

### Protect the last half of the Copper payment

Return to the original hunt policy. Change only Blue's spending.
With 60 land workers, six assigned to each metal, positive food income
and no home alarm, stop making an exception for a new citizen if the
remaining food income target is within half the cost of Copper and
the usual forecast cannot refill the reserve. Recheck each turn.
HBY keeps the original packages, HHH equalizes them and HYB swaps
the two opponents' packages.

| Setup | Rule | Copper reached | Six staffed fields | Twelve staffed fields |
| --- | --- | ---: | ---: | ---: |
| HBY | Original | 56:22 | 61:00 | 67:31 |
| HBY | Protect food | 54:40 | 59:31 | 81:01 |
| HHH | Original | 50:56 | 60:00 | 62:30 |
| HHH | Protect food | 49:53 | 57:00 | 65:30 |
| HYB | Both | 57:58 | 61:30 | 66:30 |

This moved Copper forward on the playtest map. It changed four of
12 other starts. Across all 12 the mean arrival was two seconds
later and the median unchanged. All four changed seats had spent
less by minute 82. The average across all 12 was 1,100 less and
2.7 fewer troops, with no median change to either.

[Opening verification](results/classic_pace_trials8_opening_pairs.csv) ·
[Other maps](results/classic_pace_trials8_opening_gains.csv) ·
[Budget comparisons](results/classic_pace_trials8_budget_pairs.csv) ·
[Copper payments](results/classic_pace_trials8_budget_orders.csv) ·
[Blue's economy](results/classic_pace_trials8_budget_progress.csv)

### What delayed the second granary?

The HBY replay with a budget observer matched all 4,789 checks and
6,720 commands and samples through minute 68. Blue requested its
second granary at 59:34. At 61:13 the town had 125 wood and the
granary was first in the field queue, but the university still had
first claim. The university started at 61:58. Most of the granary's
90-second budget window had passed. Two ships, Oil Lamp, Hafts and
another building used wood before the granary started at 66:46.
At minute 72 the town reported six empty finished fields blocked
by enemy influence and 24 spare workers.

In another replay renew the field budget when the university appears
while the same granary is waiting. The university kept its priority.
The HBY granary started at 62:38 and the twelfth staffed field
appeared at 65:01. In HHH the extra rule made no difference.
These two tests kept the experimental Copper rule. Separate the
granary change before evaluating it on more maps.

[Field reports and purchase checks](results/classic_pace_trials8_fields.csv)

## Give the queued granary another chance at wood

**Enable this in `6c4e5e7d48`.** The university already had permission
to spend wood set aside for a granary. A successful university start
in Copper now renews the existing 90-second wood reservation if the
same granary project is still queued. The queue still owns one price.
A failed build, a farm plot, a cleared request or a later age cannot
restart the reservation. No age or attack starts because time passed.
The limit releases the wood if the town cannot find a builder or site.

The game eight HBY replay with the experimental Copper rule repeated
all 6,334 checks and 13,846 commands and samples of the polling version
through minute 90. Blue again had twelve farmers at 65:01. This replay
used the same policy in all three seats. The separate duels below kept
the original opponent and omitted the Copper experiment.

### Fourteen selected starts

Replay ten seats on `a2c3e6b0c6` and four on `3098eb7f38` through
minute 89. These include waits seen in the earlier scan and controls.
The two trial builds are `b01ec4cdeb` and `e509aabbb3`. The release
shares one constant for the reservation length. Of twelve seats that
logged `granary.funded`, seven changed a command. The two other seats
ran unchanged. Count each seat here, including both seats on 61714.

* All seven changed games started the waiting granary sooner. The
  mean lead was 156 seconds, median 199 and range 3 to 242. Four
  reached twelve staffed fields earlier and three tied. The median
  lead was 60 seconds. At eighteen fields the median lead was zero.
* In the next ten minutes **all seven had more time working fields
  and all seven delivered more food**. The median change was +15
  farmer-minutes and +130 food. Six spent less overall. By twenty
  minutes, six still led on food and five had larger armies.
* Four advanced to Bronze sooner. The median lead was 14 seconds.
  One game improved by four minutes. At minute 89 six had bigger
  armies. The largest increase in citizen deaths was 13 on 61029.
  The seven combined lost eight fewer. This small sample came from
  an economic bottleneck. It gives little evidence about win rate.

Totals below use the seven changed seats. Start at the successful
university order. The last row uses a fixed game minute. Stock growth
is excluded from use, so hoarding food or wood cannot improve it.

| Window | Food delivered | Food used | Wood delivered | Metal delivered | All use | Workers | Boats | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 minutes | +130 | +117 | −375 | −282 | −1,449 | +10 | −9 | −4 |
| 10 minutes | +746 | −683 | −1,185 | −430 | −2,915 | −13 | −6 | −14 |
| 20 minutes | +1,936 | +4,796 | −2,723 | +425 | +4,378 | +6 | −1 | +24 |
| Minute 89 | +3,275 | −1,261 | +235 | +1,085 | −3,139 | +23 | −4 | +64 |

[HBY rerun](results/classic_pace_plot_wood_rematch.csv) ·
[All fourteen checks](results/classic_pace_plot_wood_checks.csv) ·
[Project and staffing times](results/classic_pace_plot_wood_starts.csv) ·
[Windows](results/classic_pace_plot_wood_windows.csv) ·
[Changed-seat statistics](results/classic_pace_plot_wood_changes.csv) ·
[All seats at minute 89](results/classic_pace_plot_wood_end.csv)

Match by seed, seat and window, then compare previous and current.
Times are milliseconds. The field reports update about every thirty
seconds. Labor integrates the last reported staffing between updates.
Food, timber and plot counts at the signal come from the decision.
The window tables use the latest shared sample and cumulative amounts.
The policy first differs after the shared university purchase.

### Short-run harness correction

The local pilot runner previously copied shared Lua modules from
the opponent unless explicitly testing a change to them. On 61722
seat two this removed [the raid origin correction](CLASSIC_RAID_ORIGIN.md).
At 54:22 the earlier trial omitted an 18-unit raid move, although it
had never used the new field reservation. The runner now takes the
shared files from the same tree as the candidate and checks their
contents when resuming. The frozen full comparisons already verify
each file against its own commit.

The corrected event-driven trial repeated nine of ten 617xx traces
exactly. The tenth was 61722. With the right modules, both the polling
and event versions matched its reference for all 6,264 checks and
10,574 command and sample records. Use these corrected results.

[Old and new pilot comparison](results/classic_pace_plot_wood_retest.csv) ·
[61722 against the original reference](results/classic_pace_plot_wood_support.csv)

### Fresh comparison

Freeze `6c4e5e7d48` against `5d9fd73acf` on 62301–62324.
Use the previous mirror and both candidate seats, Prehistoric starts,
Low and High, the paid PGO engine, ordinary Classic permissions and
the shared 300-minute limit. Report 150, 210 and 300. Give every map
equal weight and both seat changes equal weight within it. Count
unchanged seats as zero. Report means, medians and map signs.

Check the first reservation during Copper, including when no command
changes. Use staffed farmer-minutes over the next ten minutes as
the primary local measure, clipped at the common end. Compare
deliveries, use, hiring, boats, troops, losses, both military exchange
measures and Bronze timing. Show the twenty-minute and common-end costs
alongside the earlier gain.

## Results on the new maps

See [Renew the granary reservation](CLASSIC_CONTINENTAL_TESTS.md#renew-the-granary-reservation)
for the 24-map results, decision and supporting tables.
