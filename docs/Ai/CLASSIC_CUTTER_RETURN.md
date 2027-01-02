# Returning to a stand after losing woodcutters

On map 56006 the second player had over 5,000 wood and sent 23 people
back to tree 395 in the first second after the danger warning expired.
A worker can walk into fire on a detour even if the tree and the
straight line to it look safe.

## Default behavior

From Bronze onward in a standard game, a town with more wood than its
existing surplus threshold can wait before sending a crew outside its
core territory. The same two recent losses that trigger a search for
a safer tree now let the worker take another job if no alternative is
available. After the two-minute warning, let one worker go first. The
rest can go when that worker is gathering within two tiles of the tree
without having taken a hit on the way.

A refused order leaves the first trip available. Another worker can
take over if the first is idle or reassigned. A further loss early in
the trip renews the warning. The check only applies while the town
has wood to spare. It leaves existing crews at work and keeps the
usual checks for danger from the coast. No map knowledge is added.

## What happened on the way back

The five development starts included two seats on one map. Waiting
alone increased woodcutter deaths. With a single worker checking the
trip too, woodcutter deaths fell from 471 to 443 and land citizen
deaths fell from 2,166 to 1,950. We set these starts aside.

For the independent check, play Classic from Prehistoric on maps
57101–57124. Each map has one previous-policy mirror and two trials
changing one seat at a time. Both opponents use `a847ea817b` in the
mirror. The candidate is `8d60ae2ad1`, the same gameplay as the
registered `b5f108a192`. The version integrated with the newer cutter
rescue logic is `f386da816b`. The 72 games test the original change.

Six of 48 seat comparisons changed orders, on six different maps.
Start the clock at the first different order. Follow the first
affected tree in both games. All six pairs ran another five minutes,
four another ten and none another twenty. The last column below
stops at the earlier finish in each pair.

| Total over six towns | First two minutes | First five minutes | Through common finish |
| --- | ---: | ---: | ---: |
| Workers ordered to that tree | 63 → 20 | 107 → 72 | 156 → 90 |
| Died before a wood delivery on the first assignment | 13 → 0 | 17 → 5 | 50 → 27 |
| Delivered wood during that assignment | 6 → 0 | 10 → 15 | 10 → 16 |
| Crew deaths including later jobs | 48 → 1 | 73 → 34 | 142 → 77 |
| All woodcutter deaths in town | 40 → 28 | 74 → 38 | 213 → 128 |
| All land citizen deaths in town | 151 → 120 | 287 → 255 | 648 → 640 |
| Town wood deliveries | 540 → 435 | 1,380 → 1,275 | 2,415 → 2,400 |

There were 21 orders to those trees on the first changed tick before
the change and one after. Count each worker once per tree. A new job
ends the first assignment. A wood credit in that interval counts as
a delivery and could include wood already carried. Deaths here are
land citizens killed by the enemy. The town totals use actual deposit
events from the changed tick. The separate economic samples use the
surrounding periodic reports and can differ slightly at the edges.

## Limits and decision

Keep the change for the reduction in repeated losses at a dangerous
job with surplus wood. The gain narrows across the town. At five
minutes the six towns had 13 more workers alive, seven fewer soldiers
and 418 less metal income. By the common finish they had 44 fewer
workers, 21 fewer soldiers and 1,114 less metal income. Raw military
exchange declined by 1,865 in total over that interval. The change
does not establish a general economic or military advantage.

No result changed. The two trial seats together went 5–5 with 38
open games at minute 150, 16–16 with 16 open at 210 and 19–19 with
ten open at the limit of 300. Averaging the two seats per map and
including all unchanged maps gives mean changes of −0.92 workers,
−0.44 soldiers, −23 metal, +89 resources used and −57 raw military
exchange. Each median is zero. Results by map and sensitivity to
omitting a map are in the tables below.

* [Games](results/classic_pace_cutter_return_games.csv),
  [order changes](results/classic_pace_cutter_return_orders.csv),
  [time limits](results/classic_pace_cutter_return_times.csv) and
  [score](results/classic_pace_cutter_return_score.csv)
* [Matched positions](results/classic_pace_cutter_return_cases.csv)
  and [map averages](results/classic_pace_cutter_return_measures.csv)
* [Tree warnings](results/classic_pace_cutter_return_signals.csv),
  [workers](results/classic_pace_cutter_return_workers.csv),
  [site totals](results/classic_pace_cutter_return_site.csv) and
  [town samples](results/classic_pace_cutter_return_effects.csv).
  In the last two tables 300 denotes the common finish.
