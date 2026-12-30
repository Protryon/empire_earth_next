# Sending a land army when it is ready

**Default from Copper with `ee2a9dd7e9`.** Classic assembles a regular
army while it can cover home, waits for the escort and checks again
before leaving. It can withdraw a request if the group stalls, loses
too many soldiers or faces a home alarm. The opening and its hiring
schedule stay in place until Copper. See the
[combined trial](#copper-on-24-new-maps) for the decision.

## Decision and limits

A town can have enough troops to attack well before the next
scheduled date. A scheduled order can also expire with only a few
soldiers in place. Test whether the force that can actually leave
town earns more than the scheduled army.

The candidate at `864caf0aba` applies to the Standard Prehistoric
land opening with Spearmen and hiring from real jobs. Access to the
Spearman is enough. No discount or Expansionism is required. The
[strategy](../../data/ai/classic_lua/strategy.lua) keeps a regular
land formation separate from a raid on workers and from a push by a
town with a large advantage. The clock that scheduled regular
attacks also paused some citizen orders. The candidate takes that date
out of [hiring](../../data/ai/classic_lua/purchasing.lua). The first
random draw is consumed so earlier decisions remain comparable.

* From Copper, check the alarm, existing orders and available troops.
  Count distinct armed soldiers at least half healthy within 20 tiles
  of home. Require 12 at normal population caps. Only one column
  assembles at a time. Require twice as many available for a second
  while an intact column is in the field. This check measures who is
  present, without promising to leave all of them behind.
* Until Bronze, avoid a regular attack on a known fortified opponent
  unless the game ends in Copper. The smaller raids can still seek
  exposed workers. From Bronze through Industrial, allow an existing
  order for a producible siege pair to hold a column at home when it
  knows the enemy has fortifications.
* The [army](../../data/ai/classic_lua/army.lua) checks the actual
  roster. Two thirds of the requested strength by headcount is enough,
  rounded up and bounded by the minimum and 30. A ten-minute wait
  without progress can cancel an unfilled order. Elapsed time cannot
  launch it. Recheck the minimum and the alarm before setting off.
  Existing raids, pushes and naval movement have their own rules.

## Development evidence

On 54501–54516 change the first seat on odd maps and the second on
even ones. Compare with `8597944240` against the unchanged gun
upgrade opponent `9bd3b9ebf7`. Use minute 120 or the earlier end.
Refine the idea on the first eight starts and repeat on the next
eight. The release trial below includes the later Fortress fix on
both sides.

| Common end, changed seat | Mean change | Median change | Better / worse |
| --- | ---: | ---: | ---: |
| Army | +10.0 | +5 | 9 / 7 |
| Land workers | +14.81 | +7 | 11 / 5 |
| Citizen deaths in combat | −4.38 | +1 | 7 / 9 |
| Military exchange | +2,659 | +3,522.5 | 11 / 5 |
| Exchange adjusted for production and stores | +3,982 | +5,909 | 12 / 4 |
| Deposits less growth in stores | +6,355 | +3,951 | 13 / 3 |

[Seat results](results/classic_pace_columns_pilot.csv) and
[age progress](results/classic_pace_columns_pilot_ages.csv) include
all 16 comparisons. The first order changed before Bronze on every
map. The gains cannot all be credited to siege. Both runs had
14 games still open at the cutoff. The candidate had two wins,
the reference one win and one loss.

[Regular orders](results/classic_pace_columns_pilot_orders.csv) and
[first departing rosters](results/classic_pace_columns_pilot_marches.csv)
show what the change actually did. A regular departure means the first
recorded march for an ordinary land attack. A release log alone misses
groups that filled every slot. Counts are appearances, so the same
survivor can leave again later.

| Regular attacks | Scheduled | Ready |
| --- | ---: | ---: |
| Towns sending one or more | 14 | 11 |
| Departures | 48 | 21 |
| Soldiers leaving | 727 | 633 |
| Median group size | 12 | 30 |
| Departures with fewer than 12 | 9 | 0 |
| Departures with 30 or more | 4 | 16 |
| Departures with two or more engines | 16 | 17 |
| Departures with ten minutes to observe | 41 | 14 |
| Soldiers observed for ten minutes | 606 | 421 |
| Those killed | 414 | 183 |
| Those killed by towers | 63 | 27 |
| Towers destroyed | 6 | 21 |
| Enemy citizens killed | 92 | 110 |
| Military exchange | −7,485 | +7,570 |

Combat rows use only departures with a complete ten-minute window.
The [raids and pushes](results/classic_pace_columns_pilot_raids.csv)
use the active group lifetime. Keep those totals separate. On 54502
the town cancelled formations at 14 of 16 and 29 of 30 ready.
Its raids killed 94 more enemy citizens, including 32 extra current
or recent miners. On 54503 a home alarm repeatedly prevented a new
formation. Five trial towns never launched a regular column. Check
for failure to apply pressure even if exchange improves.

## Confirmation specified before opening 55001–55024

Compare `aaf7a2736e` with `5303cb261f`. For each fresh map play the
reference mirror and two games with only one seat changed, with the
other seat on the same reference. Use the pinned PGO executable and
the Prehistoric land settings from [town readiness](CLASSIC_TOWN_READINESS.md).
Alternate resource levels and keep each seat's civilization constant
within a map. Run through 300 minutes. Count an open game as zero and
keep both seats together when computing the map margin.

The primary question is whether regular attacks improve raw military
exchange in the first ten minutes after departure without losing the
ability to finish games. Include towns with zero departures in map
totals. Compare soldiers lost per appearance, casualties from towers,
towers and enemy citizens killed, deployments and towns that never
depart. Report whole-game win margin, timeouts and both military
exchange measures. Check workforce, advancement, food and metals,
army remaining and resources used. The main failure modes are
waiting forever for siege, leaving the town undefended, and an
apparent improvement from simply avoiding combat. Report the
means and medians and identify concentrated gains or collapses.

## Results on the 24 fresh maps

The regular attacks were larger and the opening exchange improved.
The remaining problem was getting enough attacks out. Fourteen of
48 towns sent no regular column, up from two. The comparison includes
those towns. Raids and pushes could still leave.

| Regular land attacks at the same point in each pair | Scheduled | Ready |
| --- | ---: | ---: |
| Towns sending at least one | 46 | 34 |
| Departures | 271 | 111 |
| Soldiers leaving, counting repeat appearances | 4,062 | 3,177 |
| Median size | 12 | 30 |
| Median minutes to departure among groups leaving | 4.02 | 7.46 |
| Fewer than 12 | 85 | 0 |
| At least 30 | 21 | 69 |
| At least two engines | 98 | 87 |
| Complete ten-minute windows | 256 | 98 |
| Soldiers in those windows | 3,944 | 2,878 |
| Soldiers lost | 2,574 (65.3%) | 1,746 (60.7%) |
| Soldiers lost to towers | 362 | 348 |
| Siege lost | 201 | 106 |
| Opposing towers destroyed | 109 | 129 |
| Opposing citizens killed | 1,356 | 1,197 |
| Military exchange in those windows | −20,385 | +28,275 |

See the [orders](results/classic_pace_columns_orders.csv) and
[departures](results/classic_pace_columns_marches.csv). More of each
group survived, although the risk **from towers per soldier** rose.
Deaths to towers went from 9.2% to 12.1% of observed appearances.
Do not add overlapping windows to the full-game score. The
[other operations](results/classic_pace_columns_operations.csv)
recorded 840 versus 780 raids and 66 versus 82 pushes. The raids
killed 2,448 versus 2,695 opposing citizens.

### How much the towns gained

Compare each changed seat with the same seat in the reference mirror
at the last common sample. Average the two changes on each map before
counting signs or taking a median across maps. The first changed order
preceded Bronze in all 48 comparisons. The effects include hiring.
[Bronze](results/classic_pace_columns_ages.csv) was reached by the
common sample in 46 towns versus 43.

| Change | Mean | Median map | Maps higher / lower |
| --- | ---: | ---: | ---: |
| Raw military exchange | +2,395 | +1,268 | 20 / 4 |
| Exchange adjusted for production excluding retained wood | +3,455 | +2,374 | 20 / 4 |
| Army remaining | +13.8 | +18.8 | 17 / 7 |
| Workers | +7.4 | +2.8 | 12 / 11 |
| Citizen deaths in combat | +14.4 | +23.3 | 16 / 8 |
| Gold and iron delivered | +2,505 | +431 | 13 / 11 |
| Deliveries less the increase in stock | +2,947 | +2,974 | 14 / 10 |

The [24 map estimates](results/classic_pace_columns_summary.csv)
and [paired seats](results/classic_pace_columns_effects.csv) give
different medians. The median individual seat spent 363 less.
Among the [72 games](results/classic_pace_columns_games.csv) the
changed sides went 9–9 with 30 open at minute 150, 16–14 with 18
open at 210, and 19–18 with 11 open at 300. Three maps favored the
change at the limit, two favored the reference and 19 had the same
margin. The [outcome intervals](results/classic_pace_columns_outcomes.csv)
span zero. The evidence supports a better exchange. It does not
establish a higher chance of winning.

### Where the losses occurred

The [job counts](results/classic_pace_columns_jobs.csv) show 689
additional deaths in total across 48 seats. Of those, the net change
within 16 tiles of town was 85. The increase between 17 and 25 tiles
was 312 and the increase farther away was 292. Woodcutting rose by
264, idle by 370 and fighting by 175. Mining gold or iron fell by
66, quarrying by 64 and farming by 74. The jobs describe what the
worker was doing, without explaining why the worker died.

In the [ten minutes after each trial departure](results/classic_pace_columns_exposure.csv)
there were 565 citizen deaths, compared with 752 in the same intervals
of the reference. Overlapping intervals count once. At home those
numbers were 39 and 247. This is a timing check. The trial chose
when to attack and the reference could be at war elsewhere.

A single town, seat 2 on 55009, lost 888 versus 222 citizens, almost
the whole net increase. From minute 180 to 210, 301 deaths were
logged on wood duty, including 266 to Grenadiers. The town had
15,281 wood at minute 180 and 16,564 at 205. A worker needed a
different job even if a nearby tree had just become available.
Excluding that seat still leaves genuine losses elsewhere. On 55013
seat 1 and 55005 seat 2, two games open at the limit in the reference
became losses. Those two towns sent one regular column between them.

### Failed requests

The trial canceled 1,561 requests. Of those, 88 stalled and 67 met a
home alarm. The other 1,406 were below the minimum. On 55013 seat 2,
1,142 of these short requests came from one town alone. Its enemy
had one military unit, no citizens and one unfinished building at
minute 180. A one-soldier request matched that low strength estimate
and failed the minimum of twelve on the next review.

Requiring a known destination alone left all 1,142 short requests
in place. Test a second rule when the estimated force is too small.
Take a complete squad from the ready soldiers at home if the required
guard can stay. Otherwise issue no new request for that group. Track
the seat separately from the original 24 maps.

## Check the combined opening and placement rules

A new trial uses the [mine towers](CLASSIC_OUTPOST_TOWERS.md). In 16
development pairs the all-age policy lost metal in 12 and lost more
citizens in 14. Hiring first differed during Stone. The old hiring
rule periodically reduced the eligibility of citizen orders before
an attack. Discarding the date changed that rule too. Keep the opening
intact through Stone and switch on reaching Copper. In the same 16
comparisons the new variant had higher metal deliveries in ten, fewer
citizen deaths in seven, equal losses in three and higher losses in six.
The median time ahead improved by 5.1 age-minutes. The median army
was 13.5 lower. These are development results.

On 55201–55224 test `ee2a9dd7e9` against `3a4e01b26d`. Play one
mirror and both changed seats to 300 minutes, keeping every result.
Verify the first changed order against the Copper transition. Do not
include the woodland experiment or the offshore patrol. Check when
armies leave, their size, tower kills, losses, paid metal and the two
exchange measures. Use victory, army still available, workforce and
control of metal to interpret the tactical result. Report both centers
of the paired map distribution and inspect the lowest quarter.

## Which parts survived the opening tests

The [16 maps played both ways](results/classic_pace_columns_copper_opening.csv)
used the same seat against the same opponent up to minute 120.
Both policies share a reference. Measure to the earlier endpoint
in each pair. The endpoints differ on 54510 and 54515. The earliest
changed order was at 26.6 minutes with the early switch and 43.0
minutes with the Copper switch. The latter's median army was still
smaller at minute 120. Waiting for larger groups can cost reinforcement
time. The [age comparison](results/classic_pace_columns_copper_opening_ages.csv)
adds the time gained from reaching Dark and each subsequent age.
An advance contributes from the moment it finishes until the common
endpoint, even if the next age is also reached.

### Finishing orders

The [four selected cases](results/classic_pace_columns_copper_requests.csv)
show why the guard and the destination both matter. Using a squad
already available at home stopped short requests, but on 55017
seat 2 it still left 563 orders. The combined version checks for a
known building that dispatch will allow. If the ordinary request is
too small, it can use existing soldiers only when an additional full
guard is available. Across the four pairs this cut 2,921 land orders
to 22 and 2,897 short cancellations to zero at common endpoints.
The two wins and two timeouts stayed the same. The
[separate patrol test](CLASSIC_NAVAL_SURVIVORS.md) identified what was
left offshore in both timeouts. The later fix for mixed orders
preserves ships, aircraft and their counter choices when a land
contingent is too small.

### Combining changes on main

The comparison below uses the land policy in `ee2a9dd7e9` on the
earlier release. The version on main also includes quarry reports and
the separate patrol change. Replaying 55206 seat 1, 55205 seat 2 and
55213 seat 1 with the combined policy matched every one of 45,362
simulation checks and 79,973 command records through their endpoints.
This verifies those runs only. The patrol can change games in which
an enemy ship survives the fall of the town.

## Copper on 24 new maps

Adopt the Copper policy. Formed attacks lost fewer soldiers per
departure roster and destroyed more towers. The typical town had a
larger workforce and delivered more metal. There were fewer direct
attacks on workers. Retain that loss of pressure as a separate issue.

All [72 games](results/classic_pace_columns_copper_games.csv) ran
with the same simulator, a Prehistoric start and the ordinary resource
costs. The comparison uses one reference mirror and both changed
seats on each map. The [first different command](results/classic_pace_columns_copper_gate.csv)
came after the recorded Copper transition in all 47 changed seats,
a median of 8.52 minutes later. On 55218 seat 1 the town never
reached Copper by the common endpoint and gave the same orders.
There were no simulation differences before a changed command.

| Minutes | Wins | Losses | Still open | Maps ahead / tied / behind |
| --- | ---: | ---: | ---: | ---: |
| 150 | 7 | 7 | 34 | 2 / 20 / 2 |
| 210 | 12 | 9 | 27 | 4 / 19 / 1 |
| 300 | 21 | 16 | 11 | 6 / 17 / 1 |

The [final margin](results/classic_pace_columns_copper_outcomes.csv)
was +10.4 percentage points counting open games as zero. The 95%
map bootstrap interval runs from zero to +20.8 points. The two-sided
sign test over the seven nonzero maps gives 0.125. The finish counts
are encouraging. They leave considerable uncertainty about win rate.

### What changed in battle

The [orders](results/classic_pace_columns_copper_orders.csv) include
all towns, including nine trial towns with no regular attack against
two in the reference. Compare each [departure](results/classic_pace_columns_copper_marches.csv)
with other regular land departures. Count soldiers again if they
survive and leave again. Follow the roster and its upgrades for the
first ten minutes only if the common endpoint permits a complete
window. The two sets of departures can differ in age, enemy and
opportunity.

| Regular attacks | Scheduled | From Copper |
| --- | ---: | ---: |
| Towns sending one or more | 46 | 39 |
| Departures | 332 | 172 |
| Soldiers leaving | 5,632 | 5,168 |
| Median size | 13 | 30 |
| Median minutes assembling | 4.04 | 5.89 |
| Fewer than 12 | 71 | 0 |
| At least 30 | 38 | 121 |
| With at least two siege weapons | 118 | 135 |
| Complete ten-minute windows | 316 | 158 |
| Soldiers in those windows | 5,388 | 4,904 |
| Soldiers killed | 3,744 (69.5%) | 2,775 (56.6%) |
| Killed by towers | 746 | 642 |
| Siege lost | 217 of 343 | 172 of 385 |
| Towers destroyed | 142 | 155 |
| Enemy citizens killed | 1,741 | 1,580 |
| Military exchange | −60,155 | −41,985 |

[Raids](results/classic_pace_columns_copper_operations.csv) went
from 991 to 950 and killed 2,816 citizens against 3,143. Of those,
578 versus 650 were currently or recently mining metal. Pushes by a
stronger army fell from 81 to 59. These counts cover active parties
and use different windows from the regular attacks. Do not add the
exchange totals across those windows.

### Towns and production

Measure the [two seats](results/classic_pace_columns_copper_effects.csv)
through the same last sample as their reference, then take their
average on each map. Each row's lowest quarter is the mean of its six
lowest maps. For deaths a high value is worse. The
[distribution](results/classic_pace_columns_copper_summary.csv) also
includes individual seat medians, intervals and the mean after dropping
either extreme map.

| Change | Mean | Median map | Higher / lower | Lowest quarter |
| --- | ---: | ---: | ---: | ---: |
| Military exchange at unit cost | +2,021 | +1,234 | 14 / 10 | −6,826 |
| Exchange adjusted for income less retained wood | +2,275 | +1,239 | 16 / 8 | −6,200 |
| Workers | +10.7 | +14 | 15 / 9 | −42.9 |
| Army | +1.25 | +1 | 12 / 12 | −35.1 |
| Citizen deaths in combat | +1.4 | +0.25 | 12 / 12 | −107.2 |
| Food delivered | +7,571 | +290 | 14 / 10 | −16,599 |
| Gold and iron delivered | +1,072 | +1,623 | 15 / 9 | −7,657 |
| Deliveries excluding wood | +9,150 | +2,795 | 14 / 10 | −24,351 |
| Wood in store | −2,356 | −1,487 | 10 / 13 | −11,080 |
| Deliveries less growth in stock | +2,631 | +999 | 14 / 10 | −11,879 |

The mean metal gain came from gold (+1,167). Iron fell by 95 on
average and rose by 239 on the median map. Even after removing the
best map, mean combined metal stayed positive at +209. The same
check gives +1,099 raw and +1,069 adjusted exchange. The intervals
for all three measures cross zero. On 55213 the two sides moved
sharply in opposite directions. Metal improved by 60,982 in seat 1
and fell by 47,211 in seat 2. Citizen deaths fell by 713 in seat 1
and rose by 549 in seat 2. Keep both observations.

By the matched endpoint [Bronze](results/classic_pace_columns_copper_ages.csv)
had arrived in 46 towns against 47. Both policies reached Dark in
42. Summing the time gained from Dark and every subsequent age gave
+40.4 age-minutes on average and +13.1 on the median map, ahead on
15 and behind on nine.

There were [9,954 citizen combat deaths](results/classic_pace_columns_copper_jobs.csv)
against 9,887. At home, within 16 tiles, the count fell from 3,403
to 3,307. Woodcutting fell from 3,817 to 3,558 and mining metal from
1,513 to 1,471. Idle losses rose from 1,004 to 1,199 and farming
from 1,431 to 1,645. Jobs describe the worker at death. They do
not isolate the effect of a change in assignments.

### What to test next

* In the [ten minutes following trial departures](results/classic_pace_columns_copper_exposure.csv)
  the towns lost 973 citizens, including 97 at home. The same
  intervals of the reference lost 1,666 including 652 at home.
  Overlaps count once. The trial controls the timing, so this is
  a check for obvious gaps in defense.
* Of 205 cancellations, 124 were stalled and 80 met a home alarm.
  The only short cancellation started at minute 204.8 with 19
  requested in seat 1 on 55210. It had 11 of the required 12 at
  minute 207.1. There was no repeat of the earlier flood of requests.
  Check whether the nine towns without departures could have sent
  an effective battery or were right to hold.
* The same land group sometimes switched [destinations](results/classic_pace_columns_copper_destinations.csv)
  by at least 12 tiles within 15 seconds. Of 1,009 such orders,
  930 returned to the place immediately before the last order.
  The reference had 351 returns in 384 switches. These are orders,
  not paths. Compare actual results in the first fight before
  changing how the survivors resume their march. See the
  [follow-up on 24 fresh maps](CLASSIC_ATTACK_ROUTES.md).

See [who worked the contested deposits](CLASSIC_MINE_CONTROL.md)
after these attacks and how the result changed when the army aimed
directly at an enemy drop site.

## Checking a playtest

The [column reader](../../tools/classic_ai/pilots/recovery/column_orders.py)
follows each regular land attack with a commission in the log. Run it
once per computer player. Omit the time limit to read to the end.

```sh
python3 -I tools/classic_ai/pilots/recovery/column_orders.py game.log --player 2 --through-ms 7200000
```

* `requested` is the size of the subgroup at the time of the order.
  `held` counts soldiers already assigned and `slots` counts vacancies.
  If the policy transfers spare troops later, `transferred` gives their
  total and `guard` gives the minimum nearby reserve at transfer.
* `wait_gun_ms` is the first report of a wait for artillery.
  `release_ms` marks the end of recruitment when pending slots were
  dropped. A filled group can still go back to defend home.
* Count only a `sent` row as a departure. `soldiers` is the number
  on the first actual march. The roster can span multiple log lines.
  An open row lacks a recorded departure or cancellation by the cutoff.
  A request already active before logging started cannot be reconstructed.
* `orders` counts recorded attacks on a territory or location.
  `rapid` counts changes of at least 12 tiles in at most 15 seconds.
  `returns` counts those changes that immediately restore the preceding
  target. A new order alone gives no measure of distance walked.

For the [paired Copper comparison](results/classic_pace_columns_commissions.csv),
the reader matched the independent roster and order checks for all
788 requests in 96 seat observations. It recovered 504 departures with
10,800 soldier appearances. The earlier policy sent 332 groups from
398 requests. The new one sent 172 from 390, released 124 stalled
formations, recalled 80 for home defense and released one with too
few troops. Thirteen had no final decision observed. These counts
exclude independent raids and pushes.

See [the eight requests in Game 7](results/classic_pace_columns_playtest.csv)
for an example from the older policy. Red ordered 79 and 90 soldiers
and sent 12 and ten. Its two later orders have no recorded departure.
Yellow ordered 52, 65, 93 and 121, then sent five, 12, 12 and 33.
Red had three territory or location orders from two marching groups.
Neither player produced a rapid reversal in this sample.
