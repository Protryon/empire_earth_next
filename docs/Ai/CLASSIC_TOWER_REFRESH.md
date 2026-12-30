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
