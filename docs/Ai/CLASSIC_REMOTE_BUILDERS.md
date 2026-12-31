# When to give up a distant building site

In game 7 Red sent 26 construction orders to one Bronze tower at
(63, 68). Nineteen citizens died with that job as their last known
order before contact. The tower still had its original hit point
at the end. A Temple, a University and a Barracks nearby accounted
for twelve, three and two more such deaths. The losses started on
the route around (77, 55). The attackers did not need to visit
each site.

## Policy

From Copper outside Deathmatch, track individual builders sent more
than eight tiles to untouched buildings outside the 16-tile home area.
Keep normal help on the first trip. If a trip ends in a combat death
or an accepted recall, limit further long approaches in the area to
one at a time. After two failures at the **same building ID** within
the existing repeat-loss window, give up that foundation. At the
decision, require all of the following.

* We own the building. It still has one hit point and has no pending
  order, active traveler or other worker targeting it.
* It is a separately ordered structure. Leave walls, gates and
  individual farm plots alone.
* The simulation accepts the cancellation. Record the exclusion only
  on success.

Nearby buildings can share a dangerous route. Keep the ordinary
temporary exclusion on the exact site. Within six tiles of it, let
local builders work and require an armed tower in range or two
nearby guards at rest or on patrol for new long trips. Try a home
site for civic and military production buildings. A changed plan
alone cannot make the approach safe. A recall counts against the
site but gives no evidence of an ambush elsewhere on the route.

The [checks](../../tools/classic_ai/builder_safety_tests.lua) cover
ownership, work already started, a busy site, refused cancellation,
two overlapping jobs and guarded reentry. Four fixtures use the
reported game 7 dispatch and loss times. They approximate positions
from the death coordinates and assume clear departures. They test
the next order, not the outcome of a replay against the player.

## Fresh comparison planned before running

Use 56701–56724, both seats and an unchanged mirror per map.
Compare `640124de7c` with `fa18467cc0` from Prehistoric through
the end or 300 minutes. Keep maps with identical orders. Check when
the first order changes, the building involved, recalls, retirements
and any replacement orders. Count all construction orders, deaths
linked to those jobs, deaths to towers and the worst sites at the
common finish. An untouched site is identifiable from a recorded
loss at one hit point. Show total job deaths too, since still-standing
sites and cancellations can differ between strategies.

Measure the cost of reacting too soon through tower completions,
farm use, metal deliveries, military strength and production. Check
civilian losses, raw military exchange, exchange adjusted for income,
spending and outcomes at minutes 150, 210 and 300. Average seats
on each map and show mean, median and the effect of omitting one
map. Keep the selected failures separate from the fresh sample.

## Repetition in the logs

Use the [building orders](../../tools/classic_ai/worker_orders.py)
with `--foundations`. Count the original accepted building IDs and
link repairs to those IDs. A death counts when the most recent
known job before contact was on that building, including a recall
that arrived too late. Some of these are repairs to already completed
buildings. The enemy can kill a worker long before the worker reaches
the foundation. This measure cannot prove what caused each death.

On [three playtests](results/classic_pace_builders_playtest_jobs.csv),
look for sites that had at least three orders and were eventually
recorded lost with one hit point and construction unfinished.
They account for eight of 23 builder deaths for Red in game 5,
27 of 44 for Yellow in game 6, and 34 of 40 for Red in game 7.
In [the individual records](results/classic_pace_builders_playtest_sites.csv)
the two deaths at the game 7 Barracks are outside that filter.

On the [48 earlier seats](results/classic_pace_builders_control.csv)
at `dfd97227e5`, 5,516 building IDs received 9,960 orders. Of 787
builder deaths, 192 were at sites eventually lost at one hit point.
Only six such sites received at least three orders. They account
for 163 deaths, 160 on 56024 P2. Averages alone obscure this case.
One Archery Range at (68,76) received 162 orders and lost 158 builders,
including 73 killed by towers. It never got past one hit point.

### Selected builder trials

Each trial starts from the same earlier code on 56001 P2, 56012 P1,
56019 P1 and 56024 P2. Compare the two policies through the earlier
finish or 300 minutes. The paired clock can differ from one row to
the next. The final two-seat check uses only 56019 P1 and 56024 P2.

| Change | Builder orders | Recalls | Builder deaths | Of which to towers | Towers finished | All civilian combat deaths |
| --- | --- | --- | --- | --- | --- | --- |
| Track long approaches | 1,313 → 1,086 | 45 → 158 | 272 → 76 | 75 → 9 | 87 → 79 | 1,434 → 1,325 |
| Also release untouched sites | 1,428 → 1,097 | 49 → 79 | 280 → 84 | 75 → 4 | 94 → 82 | 1,475 → 1,440 |
| Retry near home | 1,428 → 1,214 | 49 → 111 | 280 → 104 | 75 → 9 | 94 → 87 | 1,475 → 1,504 |
| Include remote Granaries and drops | 1,427 → 1,058 | 49 → 49 | 280 → 82 | 75 → 2 | 93 → 83 | 1,471 → 1,422 |
| Keep the full first crew | 1,359 → 1,035 | 49 → 48 | 263 → 106 | 75 → 2 | 82 → 73 | 1,273 → 1,572 |
| Release idle helpers, two seats | 823 → 561 | 44 → 18 | 237 → 48 | 75 → 1 | 50 → 43 | 1,163 → 755 |

In the full first crew trial, the Range fell to three orders and
zero deaths. Still, the four seats together lost 452 woodcutters
versus 176 before. They had 59 fewer workers per seat, spent
5,806 less on average and delivered 1,520 less metal. Both versions
had two losses and two open games. On 56019 P1, a new order failed
to go to a Town Center under repair because a University helper
had already finished a brief visit between surveys. Releasing that
idle worker restored the repair. The larger test uses the first crew
policy with separate tracking for adjacent jobs. The idle helper fix
and the Dock trial below were added separately.

See [matched seats](results/classic_pace_builders_pilot.csv),
[construction](results/classic_pace_builders_pilot_jobs.csv),
[other jobs](results/classic_pace_builders_pilot_losses.csv),
[towers](results/classic_pace_builders_pilot_orders.csv) and the
[selected building IDs](results/classic_pace_builders_pilot_sites.csv).
The last table retains sites with ten orders, three deaths or a Dock
in the Dock trial. In the construction tables `workers` counts deaths
at repeated untouched sites. In the matched seats it is the live
workforce.

### A different reason to stop sending workers

Two Docks passed reachability checks but never gained a hit point.
A worker next to the shore received the same repair repeatedly,
returned to idle and never moved. The AI now checks the worker,
the tile, the exact Dock ID and the response to three accepted
commands. It allows one failure per command. It waits if another
builder has a live target or a reserved trip. Only an untouched
friendly foundation can be released. A refused command, new
worker, different tile, work in progress or completed Dock fails
the test. After successful cancellation, avoid that shore position.

On 56009 P2 the Dock at (16,67) drew 303 orders through minute 300,
then 36 in the new trial before cancellation at minute 183.7.
On 56015 P2 the Dock at (86,61) drew 76 orders, then six before
cancellation at minute 121.2. The selected Docks went from two
builder deaths to zero. The commands on 56004 P2 and 56016 P1 did
not change. The last one still had a Dock with 23 orders.
Across the four tests Dock orders fell from 428 to 92. All builder
deaths rose from 46 to 50 and land citizen deaths from 537 to 728.
Outcomes were unchanged. This fixes repeated work but gives no
assurance of better fishing or a stronger late economy.

### Game 7 map checks

We also tested the map and civilizations through minute 150.
The first pair used a scripted approximation of Blue that stalled
in Copper. The other pairs used Classic `fa18467cc0` as Blue with the
recorded civilization bonuses. None recreates the player's decisions.
Red and Yellow always change together.

| Blue | Red and Yellow change | Builder orders | Recalls | Sites released by the new rule | Builder deaths |
| --- | --- | --- | --- | --- | --- |
| Script | Earlier control to builder trial | 490 → 467 | 9 → 36 | 0 | 8 → 5 |
| Classic | Earlier control to builder trial | 426 → 456 | 8 → 26 | 2 | 10 → 2 |
| Classic | Quarry policy to combined builder change | 410 → 467 | 5 → 19 | 0 | 4 → 3 |

The earlier controls were `fa18467cc0` and `4ef513be3e`, with
`90740eba6c` as the trial. The third pair was `a847ea817b` against
`5944e128fa`. A separate attempt to place unprotected training
buildings nearer home before any failure (`43f548b87b`) matched
all 26,287 commands and 903 samples of the combined version.
It had no demonstrated effect here. See the
[site counts](results/classic_pace_builders_map_totals.csv)
and [economies](results/classic_pace_builders_map_samples.csv).

## Fresh result and default

The 24 scheduled maps completed all 72 games. The comparison isolates
the distant crew rule (`90740eba6c` with the original policy change
`640124de7c`). The default also includes the separately tested idle
helper and Dock fixes above. The comparison does not measure their
combined effect on win rate.

The orders changed in 44 of 48 seats on 22 maps. In 36 seats the
first change recalled the recorded builder, 35 by moving and one by
stopping. Eleven had been heading to an Archery Range, nine to
Barracks, six to a University, six to a Stable, three to a Siege
Factory and one to a Tank Factory. In the other eight cases the
first difference was a missing or changed repair order.

The [assignment counts](results/classic_pace_builders_fresh_assignments.csv)
link repairs and deaths through 4,373 changes of tower ID on upgrade.
The earlier tables above use the older reader. Compare policies
within each table. A recall can leave the worker exposed and a repair
can be to a completed structure. Neither a recall nor a linked death
proves a site was impossible to reach.

| Through the last common sample | Earlier | Crew rule |
| --- | ---: | ---: |
| Distinct construction jobs by original building ID | 5,367 | 5,304 |
| Accepted orders on those jobs | 11,329 | 11,035 |
| Recalls linked to those jobs | 38 | 420 |
| Deaths linked to those jobs | 578 | 467 |
| Of those, killed by towers | 14 | 12 |
| Unfinished sites recorded lost at 1 HP | 253 | 307 |
| Builder deaths linked to those sites | 42 | 13 |
| Such sites with at least three orders | 16 | 5 |
| Orders on those repeated sites | 150 | 26 |
| Builder deaths linked to those repeated sites | 23 | 4 |
| Paid tower starts | 917 | 899 |
| Towers completed from those starts | 883 | 867 |
| Towers observed firing | 589 | 568 |
| Land citizens killed in combat across all jobs | 7,952 | 7,074 |

Builder deaths fell on 15 maps, rose on seven and tied on two.
The mean change per seat was −2.31, median −1.50. Dropping any one
map gives −2.85 to −1.85. See the [repeated sites](results/classic_pace_builders_fresh_lost_sites.csv).
One hit point at loss alone does not show progress before the loss.

The price was more unfinished work. At 18,215 samples per policy,
the mean unfinished count rose from 2.66 to 3.07 and the fraction
of completed farm plots staffed went from 606,001 / 715,513 (84.7%)
to 602,489 / 716,392 (84.1%). These are pooled counts over time,
so long games count more. Only [17 sites](results/classic_pace_builders_fresh_released.csv)
were explicitly released under the new rule. Fourteen had another
start of the same class, nine within five minutes. These could
include independent orders. The next jobs took 34 orders with two
linked deaths. [Jobs with at least 50 orders](results/classic_pace_builders_fresh_retries.csv)
include completed structures and ships that can receive repairs.
They need checking against the actual job history.

### Economy and combat

These are changes at the same clock within each seat, averaged
across both seats before computing the map summaries. The range
omits one map at a time.

| Per seat | Mean | Median | Range of means |
| --- | ---: | ---: | ---: |
| Live land workers | +6.5 | +4.2 | +3.3 to +9.3 |
| Land citizen combat deaths | −18.3 | −5.2 | −23.4 to −12.0 |
| Army count | +6.3 | +7.0 | +4.3 to +9.5 |
| Army strength | −195,416 | +1,146 | −851,318 to +298,534 |
| Military exchange | +602 | +259 | +252 to +980 |
| Exchange adjusted for income excluding stored wood | +1,478 | +668 | +656 to +1,883 |
| Iron and gold delivered | +855 | 0 | +98 to +1,255 |
| Total delivered | +2,442 | −246 | +838 to +3,578 |
| Stored wood | +1,133 | +788 | +521 to +1,431 |
| Deliveries less closing stock | +843 | +228 | −19 to +1,571 |

A larger army did not reliably mean more strength. Much of the
extra gathering stayed in stock. Deliveries less stock only estimate
use, including the effect of refunds. The large swings matter.
56718 P2 had 322 fewer civilian deaths but nine more linked to
construction. On 56723 P1, 228 more civilians died and the workforce
ended 110 smaller.

| Minute | Wins | Losses | Open | Better / tied / worse maps |
| --- | ---: | ---: | ---: | ---: |
| 150 | 5 | 5 | 38 | 1 / 22 / 1 |
| 210 | 14 | 13 | 21 | 4 / 17 / 3 |
| 300 | 19 | 19 | 10 | 3 / 18 / 3 |

Ten individual outcomes changed. Both mean and median final score
change were zero, with a paired interval of −0.104 to +0.104 and a
range of −0.022 to +0.022 after omitting one map. Keep the rule for
cutting repeated trips and worker losses. Watch delayed construction,
especially at defended resources. A win advantage remains unproven.

See [games](results/classic_pace_builders_fresh_games.csv),
[matched clocks](results/classic_pace_builders_fresh_effects.csv),
[map summaries](results/classic_pace_builders_fresh_summary.csv)
and [outcomes](results/classic_pace_builders_fresh_outcomes.csv).

## When did the worker come under fire?

The last construction order may have been minutes before the first
hit. Add `--per-death` to `--foundations`. In a casualty record,
`site.id` is the target of that order. `foundation` is the original
accepted build credited with that death, including work on any
intermediate tower upgrade. This preserves the ID that can be
matched to damage on the building at the time of the order.

On [the paired clocks](results/classic_pace_contact_matched.csv),
count a job as prompt if first contact with the worker followed
the order by at most 30 seconds. Recent damage means a hit on
that target ID less than 30 seconds before the order. These are
diagnostic windows. No timer was added to dispatch. The first
comparison uses all 48 seats from the registered panel.

| Worker deaths with a building order | Previous | Candidate |
| --- | ---: | ---: |
| All linked | 578 | 467 |
| Repair was last | 357 | 303 |
| Reported building at contact | 265 | 217 |
| Contact within 30 seconds | 122 | 118 |
| Contact within 60 seconds | 242 | 218 |
| Target had recent damage | 70 | 81 |
| Recent damage and prompt contact | 24 | 33 |
| Of those, at a guard tower | 10 | 16 |

Most of the reduction came from workers first hit more than a minute
after the order. The overall change was −2.31 per seat, with map
median −1.5 and a range of −2.85 to −1.85 when leaving out one map.
For prompt contact the change was −0.08 and the median zero.
The narrower case of repairing under fire got worse. Inspect whether
those repairs kept a tower alive before suppressing them.

The second comparison replays six selected seats on the newer
policy. Replace `95f159311c` with `0b361fca34` against `fa18467cc0`.
Builder deaths rose from 84 to 110, prompt contact from 19 to 36,
and the overlap with recent damage from seven to ten. At 56718 P2
alone the prompt count went from six to 26. Orders from minute
200 on accounted for four and 25 of those respectively. On the
other five seats prompt deaths fell from 13 to ten. The six seats
averaged +7,055 in military exchange, median +7,355. Civilian
combat deaths rose by 191 in total, including +228 at 56723 P1.
The worst overall worker loss and the worst construction loss
occurred in different games.

The table also gives `burning` for prompt contact with a hit on
the building in the preceding five seconds, and `done` for linked
deaths on buildings recorded as complete at their later loss.
That status cannot tell us whether the building was already
complete when the citizen was sent.
