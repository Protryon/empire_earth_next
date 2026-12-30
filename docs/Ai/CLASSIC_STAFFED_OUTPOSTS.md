# Guard a working outpost before the first raid

The town sometimes stops asking for more towers even when the stone
is available and three or more citizens are working an exposed mine.
An idle construction pass can cover this crew before a raid.

In a selected pilot on an earlier version, three sites changed. In
the first twenty minutes, miners killed near those sites fell from
nine to zero and metal delivered rose from 2,662 to 3,039. At forty
minutes deliveries were 6,025 and 5,908. At the common finish they
were 17,164 and 15,079. One town lost the mine later. Keep both the
early protection and the later loss in view.

## Rule

On the Prehistoric land plan from Copper, try a paid first guard on
an otherwise unused construction pass. Give the empty mine claim
first choice. Require at least three assigned workers at an iron or
gold deposit ten or more tiles from home, a nearby drop, a reachable
site, no known nearby danger and an objective eligible for dispatch.
Keep the normal spending limits, require room for two towers in the
budget, and buy only one. A queued or unfinished guard, an attack
on home or a busy construction pass takes priority. A failed attempt
reserves neither the citizen nor the site.

## Registration for 56401–56424

Compare `9ed93dde27` against `82eef932e5` in each seat, with the
prior mirror on each map, from Prehistoric to game end or minute
300. Both versions include the immediate tower refresh, recruit
renewals and the limit on surplus wood.

1. Trace the first changed command to the extra tower order. Check
   payment, builder survival, completion, coverage and actual hits.
   Count extra orders and the ordinary orders they displace.
2. For that mine, compare both players' credited loads, crew size,
   incoming attacks and nearby losses after five, ten, twenty,
   forty and eighty minutes, and at the common finish. Report
   windows with complete follow-up separately. Track home and other
   outposts, including woodcutters killed away from the selected site.
3. Show equal-time army, workers, spending, metal, raw exchange and
   exchange adjusted for production. Keep unchanged seats, average
   both seats on a map and report means, medians and sensitivity to
   dropping one map. Score results at 150, 210 and 300 minutes.
   Evaluate mine protection directly even if a few long games swing
   the comparison.

## What changed on the fresh maps

Make the paid first guard the default. It protected the opening
of work on these sites and reduced long gaps in coverage. Keeping
the resource after the enemy sends an army remains a separate task.

All 72 games finished without script errors or drift. Fourteen
of 48 seats on 13 maps changed. Every first different command
ordered the extra tower. The first change came at minute 59.9
and the median was 142.4. Only one occurred before Bronze. This
reaches late mining more often than the early frontier.

The treasury paid 3,392 stone over 20 extra orders, four at 148
and sixteen at 175. On 56410 P1 the first order came 0.8 seconds
before victory and after the last paired sample. It counts as a
purchase only. From the first difference to equal time on the
other seats, normal tower orders held at 24 on both versions.
Total completed towers in those intervals rose from 21 to 36.
The 15 finished extras registered 290 hits including upgrades.
All nine first orders with five minutes available finished.
Three of the builders died later, after their tower was complete.

| Complete follow-up | Sites | Nearby miner deaths, prior → new | Credited gold and iron, prior → new | Opponent at the same patch |
| --- | ---: | ---: | ---: | ---: |
| 5 min | 9 | 12 → 1 | 1,739 → 1,995 | 0 → 0 |
| 10 min | 8 | 13 → 5 | 3,338 → 3,713 | 0 → 0 |
| 20 min | 7 | 13 → 6 | 6,156 → 6,774 | 30 → 255 |
| 40 min | 5 | 13 → 14 | 8,745 → 8,638 | 60 → 255 |
| 80 min | 3 | 6 → 14 | 14,407 → 9,703 | 0 → 450 |
| Last common sample per pair | 13 | 13 → 25 | 32,440 → 26,165 | 420 → 4,751 |

Each window starts at the new order in both games. Rows have
different membership. Credited loads use the worker's resource
target and actual drop-off. The crew count printed on placement
can be one lower after the builder leaves the mine. Across all
48 seats, reports of metal sites ten or more tiles out with at
least three workers, no tower in range and no pending coverage
for at least two minutes fell from 3,806 to 3,650. The subset
with two towers' worth of stone and no observed home alarm,
local danger or other tower order fell from 467 to 357. These
are repeated half-minute observations of active patches.

### Where the late losses came from

On 56416 P1 and 56419 P2 the old planner also bought the same
tower at the same place, 240 and 15 seconds later respectively.
Together those two patches account for 8,884 fewer delivered
resources by the end. The remaining eleven accounted for 2,609
more. A change of timing can divert the rest of the game.

The loss on 56419 P2 came about 26 minutes earlier. It accounts
for 195 of the 207 additional land citizen deaths. Within that
seat, deaths at metal jobs fell by five while idle deaths rose by
136 and farm deaths rose by 45. Between game minutes 165 and 191
the town placed 140 citizen orders while losing its base. Check
where replacements emerge and how the army handles the siege.

### Paired results

Each row averages both seats on each map first. The last column
is the range of means obtained by leaving out each map in turn.

| Change at equal time | Mean | Median | Leave one map out |
| --- | ---: | ---: | ---: |
| Workers | −2.0 | 0 | −2.5 to −0.5 |
| Army | +1.4 | 0 | +0.3 to +2.1 |
| Land citizen deaths | +4.3 | 0 | +0.3 to +4.9 |
| Delivered metal | −273 | 0 | −351 to −78 |
| Spending | −0.04 | 0 | −327 to +245 |
| Raw military exchange | +1,505 | 0 | +972 to +1,608 |
| Exchange adjusted for usable income | +1,514 | 0 | +993 to +1,625 |

At minute 150 the prior had 9 wins and 9 losses, the new version
8 wins and 9 losses. At 210 the counts were 15 and 15 versus 15
and 16. At 300 all seats had the same result, 19 wins, 19 losses
and 10 time limits on each version.

### Earlier and later pilots

The first pilot above used `83877ec8b9`. A second pilot used
`da76bd2721` on the quarry staffing version. We selected four
seats with especially long uncovered periods despite spare stone.
All were already wins. At the four first affected mines, 378 of
378 reports after the order lacked an armed tower in range in
the control, versus 14 of 376 in the pilot. All 14 had an unfinished
tower in range. Delivery at 20 minutes fell from 5,217 to 5,043.
Nearby miner deaths rose from zero to six. Even here, range alone
does not establish safe access or improve every exchange.

### Tables

* [Runs](results/classic_pace_staffed_games.csv), [paired seats](results/classic_pace_staffed_effects.csv), [map results](results/classic_pace_staffed_outcomes.csv) and [summary](results/classic_pace_staffed_summary.csv)
* [Payments](results/classic_pace_staffed_charges.csv), [all construction after the change](results/classic_pace_staffed_construction.csv), [first sites](results/classic_pace_staffed_sites.csv), [coverage](results/classic_pace_staffed_cover.csv) and [loads and combat](results/classic_pace_staffed_windows.csv)
* [Ages](results/classic_pace_staffed_ages.csv), [worker losses](results/classic_pace_staffed_losses.csv) and [military parties](results/classic_pace_staffed_parties.csv)
* [Pilot games](results/classic_pace_staffed_pilot.csv), [local windows](results/classic_pace_staffed_pilot_windows.csv), [later pilot coverage](results/classic_pace_staffed_late_cover.csv) and [orders](results/classic_pace_staffed_late_charges.csv)
