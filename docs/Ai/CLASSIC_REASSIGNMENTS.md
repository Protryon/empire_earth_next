# Which workers get stopped before delivery?

A cutter can lose progress when the economy stops it and then immediately
sends it back to the same tree. We found 4,646 rapid repeats without a
deposit on 20 starts. Skipping the stop for active cutters reduced that
count to 545. The opening four games gained 56,948 resources per game
after excluding new wood stock. On the next 16 the mean fell by 9,537
and three additional games were lost. Keep testing when to interrupt a
worker. The broad change remains an experiment.

## Orders

The [single-worker experiment](CLASSIC_GATHER_RESETS.md) showed that a
stop can delay a delivery. The [new audit](../../tools/classic_ai/pilots/recovery/job_reassignments.py)
follows each worker through accepted individual and group commands, deaths
and deposits. It checks each team's scored sample and the tested seat's
Copper time and deposited amount. The eligible window starts when the
tested player reaches Copper and ends at the pair's common sample.

A repeat requires a stop and an accepted individual gather on the same
update, to the same target as the last accepted gather. A move, repair,
new job, death or an older outstanding stop breaks the association. A
rapid repeat is within 12 seconds of the last gather with no intervening
deposit. This allows one ten-second economy review and some scheduling
delay. Count the first repeat as one. The engine can change a worker's
actual target after a command. These are order counts across all
resources. A missed deposit cannot be inferred from a single repeat.

| [20 matched starts](results/classic_reassignment_orders.csv) | Crew control | Skip the stop for active cutters |
|---|---:|---:|
| Stops including group members | 12,108 | 2,739 |
| Individual gather orders | 29,133 | 28,011 |
| Stop then gather | 10,972 | 2,161 |
| Same target | 6,105 | 646 |
| Rapid repeats without a deposit | 4,646 | 545 |
| Fourth or later in a row | 1,818 | 45 |
| Longest run | 26 | 9 |

## Where the resources went

The [paired scores](results/classic_reassignment_flow.csv) compare
`woodflow` against `bothland`. Both versions still offer surplus
cutters to other jobs. The trial skips the stop if the cutter is
gathering on a target and isn't waiting. New orders can still replace
the old one. The net lead subtracts military, worker and support losses
on both sides and [excludes growth in wood stocks](CLASSIC_STOCKPILES.md).
Each cell gives the mean and median change per game.

| Maps | Adjusted net lead | Gold delivered | Iron delivered | Wood spent |
|---|---:|---:|---:|---:|
| First four | +56,948 / +56,838 | +2,416 / +2,201 | +1,314 / +444 | +3,907 / +3,865 |
| Next eight | −13,021 / −3,898 | −2,512 / −449 | −1,151 / +189 | −513 / +677 |
| Last eight | −6,052 / −11,717 | −1,216 / −431 | −864 / −530 | +484 / +660 |
| All 20 | +3,760 / +12,568 | −1,008 / −243 | −543 / +148 | +770 / +1,454 |

* Across all 20 games, wood added to stock fell by 2,870 per game on
  average and food deposits rose by 901. Twelve games gained on adjusted
  net. Excluding all wood deliveries gave +1,837 / +19,407. Excluding
  growth in all five stocks gave +2,289 / +5,672.
* Military exchange improved by 140 / 1,413, or 48 / 2,685 relative to
  income with added wood discounted. Citizen combat deaths rose by 14
  on average and fell by five at the median. Enemy citizen combat deaths
  rose by seven on average and 14 at the median.
* Three wins, one loss and 16 timeouts became three wins, four losses
  and 13 timeouts. Map 3004 became a win. Map 3005 went from a win
  to a loss and lost 186,697 in net lead. Maps 3001 and 3009 went
  from timeouts to losses. Even without the large loss on 3005, the
  follow-up maps split almost evenly. Treat the direct reduction in
  repeated orders separately from the uncertain military outcome.

## When the previous order was recent

We narrowed the exception to cutters still gathering the same tree
they accepted in the last 12 seconds, with no reassignment or wait.
[Rapid repeats](results/classic_reassignment_recent_orders.csv) fell
from 2,364 to 228. The [four paired games](results/classic_reassignment_recent.csv)
lost 16,114 on adjusted net on average and 18,121 at the median.
All four lost ground on military exchange and two wins became timeouts.
Use `woodrecent` over `bothland` on 2960, 2958, 3000 and 3005,
alternating High and Low. These were selected from the earlier games.

## Other trials

* [Offer cutters after idle workers](results/classic_reassignment_offer.csv)
  keeps the current roster slot unless a replacement job succeeds.
  [Rapid repeats](results/classic_reassignment_offer_orders.csv) fell
  from 3,253 to 191. The [adjusted lead](results/classic_reassignment_offer_costs.csv)
  rose 2,492 on average and fell 9,717 at the median. Two of eight
  gained. Both versions won twice.
* [Cut the hiring allowance](results/classic_reassignment_hire.csv)
  from 15 woodcutters to one mining crew at Bronze with at least
  2,000 wood. Added wood fell by 3,597 on average, but food deliveries
  fell by 5,078. All four games lost ground on adjusted net and raw
  military exchange.
* [Review mining every 30 seconds](results/classic_reassignment_research.csv)
  even after requesting a mining technology, in place of waiting five
  minutes. The [adjusted change](results/classic_reassignment_research_costs.csv)
  was −11,875 / −17,091 over four maps. Three delivered more gold
  and three more iron. Wood spending fell on all four.
* At minute 70 on 3005 the trial had five soldiers against 66 with
  2,557 food, 1,319 gold and 1,026 iron while saving for Bronze.
  We tried ordering defenders from idle producers under a home alert
  until the field and queue held 16, leaving food for two citizens.
  [At minute 80](results/classic_reassignment_relief_80.csv) this
  saved 20 citizens in combat and left seven extra soldiers. Bronze
  slipped from minute 79 to 101. The [full games](results/classic_reassignment_relief.csv)
  on 3001 and 3005 both ended in earlier defeats. A limit of eight
  extra defenders per epoch [retained some early benefit](results/classic_reassignment_limit_80.csv)
  on 3005 but [both games still ended earlier](results/classic_reassignment_limit.csv).
  The early scores use the same games as the final scores.

## Separating placement and crew selection

On the last eight maps, [placement alone](results/classic_stock_more_placement.csv)
changed adjusted net by +1,992 / 0, with five ties.
[Adding the crew rule](results/classic_stock_more_crews.csv) changed it
by −14,834 / −28,250 and turned two wins into timeouts. It removed
[all 39 conflicting selections](results/classic_stock_more_orders.csv).
These results break down the last eight from the [24-map comparison](CLASSIC_STOCKPILES.md).
The order correction remains in place.

## Replay

Use the [crew setup](CLASSIC_CREW_ORDERS.md#replay) from Prehistoric
for 10,800 seconds, with even seeds in seat one and odd seeds in seat
two. The first four seeds in order are 2960, 2958, 2948 and 2947.
The next eight are 3000, 3001, 3003, 3002, 3004, 3005, 3007 and
3006. Add eight to each of those for the last eight. Alternate High
and Low within each list, beginning with High. The offer trial used
the first seven and 2943 on Low. Keep the earlier common horizon
for every comparison, even when several trials reuse a control.

Apply the [campaign patches](../../tools/classic_ai/pilots/campaign)
to the tested seat only. Use `openland` for `quickore`. Apply
`bankwood`, `realjob` and `woodflow` separately to `bothland`.
For the emergency trials add `woodesc` to `woodflow`, then
`woodguard8` to that combination. Both compare against `woodflow`.
For the short scores use `--at-seconds 4800`. To check accepted
orders from the same samples, keep deposit and spending traces.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/job_reassignments.py" "$runs" "$scores" reassignments.csv
python3 -IB "$p/site_orders.py" "$runs" "$scores" sites.csv
```
