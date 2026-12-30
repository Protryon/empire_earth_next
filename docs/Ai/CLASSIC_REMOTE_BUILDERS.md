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
