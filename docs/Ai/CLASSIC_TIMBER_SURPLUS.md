# Why the town kept cutting wood

## Decision

Keep the current job allowance. A smaller allowance saved wood but also
cut food and military production in the short tests. Keep the
[paid crew upgrades](CLASSIC_WORKING_TOOLS.md) and the
[first granary rule](CLASSIC_FIRST_GRANARY.md). Both sides of every
comparison here pay for upgrades.

## Three different worker counts

The [log reader](../../tools/classic_ai/supply.py) distinguishes
the actual crew, planned assignments and the jobs used to recruit.
For a recorded Classic player, run

```sh
python3 -I tools/classic_ai/supply.py game.log --player 2 > supply.csv
python3 -I tools/classic_ai/supply.py game.log --player 2 --mines > patches.csv
```

* `gather_wood` counts workers on wood at the census. An idle worker
  who cannot find another job may take a tree.
* `want_wood` comes from the assignment plan. The usual limit is 15.
* `jobs_wood` helps set `jobs_land_target`. While a town has less than
  1,000 wood, [the hiring rule](../../data/ai/classic_lua/resource.lua)
  counts active cutters up to four crews, or 60 jobs. It drops to 15
  once wood recovers. A larger temporary crew can therefore justify
  more hiring. Reaching the lower target leaves existing workers alive.
  A town also counts its resource patches, staffed or available fields,
  hunt and twelve spare jobs for repairs, construction and replacements.
* `gold_open` and `iron_open` count spare places on patches marked open
  by dispatch. They exclude full sites, danger, unreachable sites
  and unsupported outposts. An empty site list gives zero when a
  report includes the limit. A missing report, an omitted site or
  a missing limit leaves the total blank. The reader keeps the
  observation times and joins only in the same 30-second interval.

In the original Game 6 human seat, the minute 150 sample had 44 on
wood and 48 on iron, with 19,688 wood in stock. Replaying the start
with restricted Classic and two computer opponents produced 30 on
wood and 30 on iron, with 10,881 wood. At the final mine report
five iron sites were full with six orders each. Of the next three
listed, two had enemies and one lacked cover. Two more were omitted.
The same replay had 24 working gold orders. These are different
games on the same start. The human log has no AI plans for that seat.

## Could the cutters move to better jobs?

Use the 48 changed seats from the paid crew confirmation, following
each to its own end. These [observations by seat](results/classic_pace_cutters_jobs.csv)
describe the opportunities in those games. Each row covers the
half-open interval from `start` to `stop`, starting at Copper or
minute 45, whichever is later. The averages use available observations
in each interval. The hiring review usually runs once a minute.
`mean_got_wood` uses differences in cumulative collection over five
minutes, while `mean_bill_wood` uses the recorded gross charges.

For the last three columns below, require known field availability
and both mine reports with no sites omitted. Count the extra cutters
above 15 only while stock is at least 2,000. At each observation, cap
the number of people a job could take by the extra crew size. Sum
those places, then divide by the total extra cutters over the same
observations. A worker present at ten checks counts ten times. These
figures describe capacity. A particular worker can still face an
unsafe route, and a free field can be too far away.

| Minutes | Complete checks | Checks with extra cutters and wood | Potential places at mines | At finished fields | At either |
| --- | ---: | ---: | ---: | ---: | ---: |
| 75–90 | 1,392 | 301 | 0.3% | 4.7% | 5.0% |
| 90–120 | 2,702 | 1,929 | 0.9% | 7.1% | 8.0% |
| 120–150 | 2,213 | 2,093 | 1.1% | 18.7% | 19.8% |
| 150–210 | 3,421 | 3,154 | 1.9% | 34.7% | 36.3% |
| 210–300 | 3,214 | 2,364 | 1.3% | 49.8% | 50.8% |

Between minutes 90 and 120, there were 86,793 extra cutter observations
and only 789 open mining places that could take one. In that interval
the median qualifying town had 64 cutters and 7,862 wood. Median wood
collected over the last five minutes was 2,861 against 765 in payments.
More field vacancies appear in longer games. Those towns can also have
enough food already. Check food expenditure and safe routes before
sending a cutter there.

## Tests of a smaller allowance

Start in Prehistoric, change only the alternating seat on 53101–53108
and play for 120 minutes. On odd seeds switch seat two. The
[duel pairs](results/classic_pace_cutters_duels.csv) compare each
trial directly with the working tools policy. The unchanged opponent
is the first granary release. Stop at the last common sample of each
pair, including 53107, a loss for both versions. The other seven games
remain open. `used` means deposits less positive growth of each stock.
A negative raw exchange change means we lost ground in military cost.
The adjusted exchange scales the loss by production less stock growth.

Limit the number of jobs credited to cutters from Bronze while stock
is under 1,000. Keep all earlier hiring, assignment rules, normal
replacement jobs and the twelve spare positions. No worker is ordered
to stop. The trials count 30 jobs (`two`) or 45 (`three`) instead of
60. Each can still count fewer jobs when fewer cutters are active.

| Trial | Changed | Extra wood left in stock | Food | Iron | Army | Production less stock growth | Raw exchange, mean / median | Adjusted exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Two crews | 6 / 8 | −41.0% | −6.8% | −1.1% | −4.5% | −2.1% | −1,389 / −30 | −1,948 / −234 |
| Three crews | 5 / 8 | −12.5% | −4.0% | +0.5% | −2.2% | −2.0% | −1,170 / 0 | −1,351 / 0 |

The [restricted checks](results/classic_pace_cutters_pressure.csv)
replace only Blue. It has neither automatic garrison filling nor
unrestricted vision. In the eight 400-population games on 52401–52408
through minute 150, the two-crew trial cut stored wood by 25.8%.
Armies fell from 470 to 355 troops in total. On the median map the
army was smaller by 11. Civilian deaths rose from 808 to 843, though
the median map had three fewer. Iron fell 1.0% and gold fell 0.2%.

The same trial was encouraging on the 600-population Game 6 start.
At minute 150 it had 27 civilian deaths instead of 73, 30,978 iron
instead of 30,162, 25,416 gold instead of 23,839 and 226 troops
instead of 184. At 120 its army had been far smaller, 80 instead
of 129. The shortfall and the other pressure games argue against
applying that limit across the board.

## Competing for wood in Copper

The early Hand Axe trial (`plot`) lets that order spend wood held
for a new plot after Irrigation finishes, with at least 24 cutters and
eight staffed fields. The other conditions on research still apply.
One of eight games changed. On 53108 the order moved from 2,063 to
537 seconds after Copper. The army at 120 grew by 16 but production
less stock growth fell 4,605 and Dark moved from 85.43 to 90.85.

Four diagnostic repeats on 53101–53104 matched the original commands
and ticks. On 53104, between the first and last review with 24 cutters
and eight staffed fields, the home alert was active and the price
affordable on all 54 reviews. On 53103 the town often lacked wood.
The first batch of diagnostic logs had a Lua error displaying an
empty queue. It was discarded and rerun with the trace corrected.

The `alert` test allows Hand Axe under a home alert in Copper, with
Irrigation complete, at least twelve troops and sixteen cutters.
Require 150 food and 100 wood left after payment and the usual budget
checks. Only 53104 changed. The purchase moved from 1,172 to 82
seconds after Copper. Production less stock growth rose 5,201 but the
town lost 24 more civilians and reached Dark 12.84 minutes later.
Keep both exceptions experimental. Each of the 32 switched seats
across these four trials still bought Irrigation within five minutes
of reaching Copper.

## Paying for Town Centers with cutters

In `donors`, a Bronze or later town with surplus wood, at least twenty
cutters and no home alarm can send nearby cutters into a settlement.
Use idle workers first and respect assignment and route checks. The
hiring queue can stay open for a promotion by an active mining crew.
In `active`, also require a patch with at least five assigned miners
within squared distance 20 of the settlement. Only Blue changes and
automatic garrison filling remains disabled. This tests the real cost
of taking a citizen away from production.

| Trial | Changed games | Orders for cutters | Linked removals | Iron | Gold | Citizen deaths | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Donors | 4 / 8 | 45 | 38 | +1.8% | roughly level | +5.8% | +3.2% |
| Working mine required | 1 / 8 | 13 | 10 | −1.5% | −1.7% | +2.1% | −11.5% |

The [dispatch table](results/classic_pace_cutters_donations.csv)
counts people on accepted orders, including repeat trips. A linked
removal happens within two minutes and before that worker's next
garrison order. It suggests arrival without proving it. The original
store can disappear on promotion. Follow miners whose last delivery
of that metal in the preceding five minutes went to that store.
Compare the bonus with their first delivery of the same metal from
30 to 330 seconds after dispatch. `matched` counts those returning,
`higher` counts larger bonuses and `new_store` counts changed IDs.
The final four columns only cover the original store in the minute
on either side of dispatch.

At 90.18 minutes on 52401, five cutters left for settlement 16777400.
All five had linked removals. Seven iron miners returned to a different
building ID, each with a 25% bonus in place of zero. Across the full
trial, 32 of the 45 cutter orders went to sites with no such recent
miner. Filtering for active miners kept the first success but changed
only 52401, which finished with 17 more civilian deaths. On the
Game 6 start the broad rule left every command unchanged. Keep the
selection rule experimental.

## Cover before a miner walks out

The `patrol` trial lets strategy use four healthy soldiers from the
remaining pool for a known gold or iron patch 40 to 78 tiles from
town. Require 32 troops in total, twelve other defenders near home,
24 cutters, 1,000 wood and no home alert. The patch must be reachable,
unworked and clear of known enemy influence, recent danger and tower
fire. Use a normal defend order. The miners still require actual cover
at the site. Release the patrol on danger, a home alert, casualties,
a depleted site or a time limit.

On 53109–53116 the rule changed no commands through minute 120.
These were the eight further duel pairs in the table. On the
Game 6 start Blue tried twice for iron patch 121. It started at 126.53
with 31 other defenders near home. A hit near home five seconds
later triggered a recall at the next review, 31 seconds after departure.
The second group left at 130.12 with 30 others near home. It encountered
enemy influence and turned back after 118 seconds. The additional
trace matched both commands and ticks. Neither attempt sent miners.
The trial finished with 30,081 iron versus 30,162. At minute 135 the
army was 24 larger and at 150 it was 77 smaller. The direct failure
was to secure a safe job. A future test should start with a nearby
force or a defensible staging point and check home warnings as soon
as the patrol leaves.
