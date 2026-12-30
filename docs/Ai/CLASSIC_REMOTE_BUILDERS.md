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
