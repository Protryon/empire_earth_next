# Refresh the tower class on conversion

## A refusal with 24,431 stone in the bank

On 56002 seat two at 14,724,071 ms, the game replaced the World War I
towers with Digital towers. At 14,741,513 ms the AI tried to buy a
World War I tower. The command failed with `cannot_afford` while
the player held 24,431 stone. The class on the order was already
obsolete. A quarry crew cannot fix that refusal.

The [recruit renewal comparison](CLASSIC_CONVERSION_REQUESTS.md)
provided 48 full candidate games on 24 fresh maps, seeds 56001–56024.
Follow the [tower IDs](CLASSIC_TOWER_HISTORY.md) through the entire
game. Count one conversion per new class per player, then look for
an older class in subsequent tower commands, including commands
later in the same simulation step.

* [206 conversions](results/classic_pace_refresh_conversions.csv)
  changed 2,299 buildings. After 107 of those conversions the AI
  still sent at least one obsolete construction order. The log also
  contains 90 queue entries for older tower classes.
* [488 construction attempts](results/classic_pace_refresh_refusals.csv)
  in 43 seats on 23 maps used older classes. All 488 were refused
  with `cannot_afford`. All balances were at least 175 stone, the
  listed price on these seats. The median was 2,639.5 and 351 had
  at least 1,000. Some attempts were retries of the same request.
* The median attempt came 8.21 seconds after conversion, the latest
  19.61 seconds. `active_ms` in the conversion table is the first
  matching `tower.stats` report. Its timing also depends on the
  tower inspection schedule. Leave it blank if the report never came.

This detects conversions with a recorded replacement. Research while
a town has no towers needs a separate check.

## First strategy decision after replacement

The ordinary technology lookup can reuse an answer for 30 seconds.
[Strategy](../../data/ai/classic_lua/strategy.lua) now passes the
replacement events to [the technology cache](../../data/ai/classic_lua/units.lua)
before selecting its active tower line. When the replacement is
a different guard tower, discard both the in-memory timestamp and
the saved snapshot. The normal lookup reads the new technology
state once for the batch. The same lookup supplies the other plans
in that step. There is no new research, discount or building grant.

[The regression test](../../tools/classic_ai/conversion_requests_tests.lua)
replaces eight towers, counts one refresh and checks that a soldier
conversion and a duplicate tower event cause no further reads.
[Live tower reports](CLASSIC_GUARD_REPORTS.md) independently measure
actual protection at the deposit.

## Eight replays chosen for frequent refusals

Replay the affected side of each [game](results/classic_pace_refresh_replay.csv)
from Prehistoric with the same opponent. Compare `dfd97227e5` with
`f3ab2814b7`. Pick one seat per map with frequent stale orders.
The maps are selected for this failure. They cannot estimate a win
rate. The independent tower survey joined the release afterward.

The first conversion time, class and count match in all eight pairs.
Through the [last common sample](results/classic_pace_refresh_windows.csv),
the previous version had 38 [conversions](results/classic_pace_refresh_events.csv)
and 101 [obsolete orders](results/classic_pace_refresh_attempts.csv).
The change produced 36 conversions and no obsolete orders. Queueing
the wrong tower fell from 17 to zero. Even through each game's
[individual finish](results/classic_pace_refresh_audit.csv) the
count of obsolete orders fell from 140 to zero.

Count a [paid foundation](results/classic_pace_refresh_orders.csv)
only after the first matching conversion. Follow the tower through
subsequent upgrades. A shot means the tower dealt damage. A loss can
include an unfinished foundation.

| From first conversion | Paid, previous → refresh | Completed | Dealt damage | Lost |
| --- | ---: | ---: | ---: | ---: |
| Five minutes | 4 → 6 | 4 → 3 | 0 → 0 | 0 → 0 |
| Ten minutes | 14 → 17 | 11 → 13 | 0 → 1 | 0 → 0 |
| Common finish | 100 → 108 | 98 → 103 | 66 → 61 | 16 → 31 |

None of the stale orders occurred in the first ten minutes after
the first conversion. The initial change was usually a different
worker assignment. Refreshing all technology also exposes prices
and availability for other purchases sooner. The first change in
all eight games followed a tower conversion, before Bronze.

| At the common finish | Mean change | Median change |
| --- | ---: | ---: |
| Workers | −19.9 | −14.5 |
| Army | −41.5 | −31 |
| [Land worker combat deaths](results/classic_pace_refresh_deaths.csv) | +15.1 | −7.5 |
| Gold and iron delivered | −2,501 | −2,382 |
| Spending | −18,867 | −10,024 |
| Military exchange | −2,423 | −6,725 |
| Exchange adjusted for income and stored wood | −7,513 | −5,364 |

Two wins, one loss and five unfinished games became three wins,
one loss and four unfinished games. Seven of eight armies were
smaller at equal time. Keep the correction and test the cost of
refreshing unrelated purchases separately.

## Fresh comparison

Use 56501–56524, both seats and a reference mirror. Compare
`0bddae5c01` with `82eef932e5`. Keep the live tower reports on
both sides, the same opening and 300-minute cap. Check for stale
orders after actual conversions and check the first command before
and after each first upgrade. Count paid foundations and completions,
the first ten and twenty minutes of recruitment and worker changes,
then compare army, economy and both exchanges at equal time. Keep
both directions of large swings and the 150, 210 and 300 minute
results.

## Findings on 56501–56524

Retain the conversion fix. It removed obsolete orders and 35 more
towers hit enemies. Two outcomes got worse and none improved. The [72 games](results/classic_pace_conversion_games.csv)
ran at `007df07ec8`, which has the same Classic scripts as the
registered `82eef932e5`, against `0bddae5c01`. The first conversion
matched in time, class and number of towers on all 48 paired seats.
All first order changes followed it.

### Which orders went through

[Through the earlier finish](results/classic_pace_conversion_receipts.csv),
the reference sent 322 obsolete orders in 36 seats. The new policy
sent zero. It had 18 refusals on current classes, all
`cannot_place` on 56506 P2. Counting each [whole game](results/classic_pace_conversion_whole_games.csv)
instead gives 372 obsolete orders over 39 seats and 73 stale queue
entries on the reference, zero of each after the fix.

Count towers ordered after the first conversion. Track a structure
through later age changes. A hit counts when the tower inflicted
damage. A lost foundation can be incomplete.

| Time after conversion | Paid | Finished | Hit an enemy | Lost |
| --- | ---: | ---: | ---: | ---: |
| 5 minutes | 38 → 37 | 20 → 18 | 0 → 0 | 0 → 0 |
| 10 minutes | 93 → 91 | 64 → 64 | 3 → 2 | 0 → 0 |
| Earlier finish | 572 → 670 | 543 → 600 | 319 → 354 | 238 → 304 |

### Did the extra towers displace recruitment?

[Spending and strength](results/classic_pace_conversion_recruiting.csv)
show little evidence of that in the opening twenty minutes.
There was almost no difference in completed tower count early.
Soldier spending actually rose. More soldiers died and the army
was smaller. These averages include every seat. A spending entry
counts what the player paid in the periodic category log. The
military loss calculation uses list prices.

| Difference per seat | Ten minutes | Twenty minutes |
| --- | ---: | ---: |
| Land workers | +1.40 | +3.25 |
| Soldier spending | +16 | +178 |
| Military deaths | +0.90 | +1.60 |
| Army count | −1.12 | −1.90 |
| Military exchange | −92 | −209 |

At twenty minutes the corresponding map medians were +0.5 workers,
+127.5 spending, +0.25 deaths, −2.75 army and −180 exchange.
Read stocks and units at the sample nearest each horizon. The
opening row is the last sample at or before conversion. Spending
and losses accumulate from conversion to the closing sample.

### Later costs

At [equal time](results/classic_pace_conversion_effects.csv) each
seat spent an estimated 924 more on average, including the effect
of refunds. It lost an additional 1,211 in military replacement
cost and inflicted an additional 170. The [map summaries](results/classic_pace_conversion_summary.csv)
give the full range of tradeoffs.

| Difference per seat | Mean | Median of maps | Mean leaving out one map |
| --- | ---: | ---: | ---: |
| Army count | −8.1 | −6 | −9.7 to −4.5 |
| Military exchange | −1,041 | −973 | −1,483 to −128 |
| Exchange adjusted for income excluding stored wood | −1,327 | −864 | −1,874 to −178 |
| Land citizen combat deaths | +10.2 | +0.25 | +4.5 to +14.2 |
| Iron and gold delivered | −700 | +44.5 | −1,026 to −197 |
| Deliveries less stock | +924 | +1,902 | +138 to +2,267 |

[Results](results/classic_pace_conversion_outcomes.csv) at 150,
210 and 300 minutes were 11–11 with 26 open, 21–20 with seven open,
and 22–24 with two open. The reference ended 23–23 with two open.
The final map score change averaged −0.042, median zero, paired
interval −0.104 to zero, sign test p = 0.5. Two changes account for it.

* On 56516 P1 a win became an unfinished game. At the earlier
  finish the town still had 154 workers. The exchange lead fell
  from 44,990 to 910, with 31 fewer army units.
* On 56521 P1 an unfinished game became a loss. At minute 200 the
  town had lost all its land workers and had one army unit left.
  The reference still had 140 workers and 119 in its army.

Refreshing the technology snapshot also changes when other purchases
see new information. Compare a narrower check separately. The
smaller armies deserve investigation even though reverting to
invalid orders would mask the problem.

## Does refreshing only the towers protect the army?

Keep the full refresh. The two problem games still had the same
outcomes when only the old and new tower classes got fresh answers.
The narrower check improved production soon after orders diverged,
but those gains did not consistently survive another attack.

Compare `007df07ec8` (previous) with `9e33c6b570` (current). Use
the same opponent as above and eight selected seats on seven maps,
including both losses of ground. These starts include both seats
on 56521. Here each seat has one vote. The earlier 24-map comparison
remains the independent test of the full refresh.

* [Order receipts](results/classic_pace_tower_timing_orders.csv)
  show zero obsolete orders and zero stale queue entries in both
  versions across 30 and 32 conversions through individual finishes.
* For twenty minutes [from the first conversion](results/classic_pace_tower_timing_conversion.csv)
  just one pair diverged. On 56516 P1 the narrow policy had one
  more worker and one more soldier despite spending 260 less on
  training troops. Six pairs eventually diverged, 16 to 69 minutes
  after conversion.
* Five pairs still had twenty minutes [after their first different
  order](results/classic_pace_tower_timing_after.csv). In those
  five the narrow version gained 13 land workers on average
  (median 14) and delivered 1,192 more resources (median 941).
  All five gained on both measures. The army grew by 11.8 on
  average (median 12), with four gains and one loss.

| At the [common finish](results/classic_pace_tower_timing_finish.csv) across all eight | Mean change | Median |
| --- | ---: | ---: |
| Workers | −23.4 | 0 |
| Army | −2.8 | 0 |
| Land citizen combat deaths | +22.4 | 0 |
| Iron and gold delivered | +2,161 | +42 |
| Deliveries less stores | +3,809 | −263 |
| Military exchange | −1,514 | −2,710 |
| Exchange adjusted for income less stores | +1,049 | −76 |

On 56509 P2 a loss became an unfinished game. Every other result
held. The full refresh had left 56516 P1 unfinished and lost
56521 P1. The narrow policy had 37 fewer troops in the first and
never changed an order in the second. On 56502 P1 and 56520 P1
it lost another 180 and 112 citizens respectively. Checking only
the towers cannot account for both earlier reversals. Compare
reinforcement and defense in the affected towns before changing
when the rest of the plans learn about research.
