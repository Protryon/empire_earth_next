# Sending a land army when it is ready

## Decision and limits

A town can have enough troops to attack well before the next
scheduled date. A scheduled order can also expire with only a few
soldiers in place. Test whether the force that can actually leave
town earns more than the scheduled army.

The candidate at `864caf0aba` applies to the Standard Prehistoric
land opening with Spearmen and hiring from real jobs. The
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
