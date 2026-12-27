# Keeping an exit for woodcutters

On 2958, one settlement received 231 garrison orders. A worker at
(62,22) led 186 of them. Tracking the accepted command showed him
moving six hundredths of a tile and going idle again within three
seconds. He was **stuck at the forest**. The settlement he was being
sent to was across town at (74,34).

Two earlier orders explained the [repeated starting positions](results/classic_wood_origins.csv).
At 3,043,513 ms Classic placed a wood settlement at (55,21), closing
the last side of (57,22). At 4,401,998 ms it put its first siege
factory at (62,20), closing the exit at (62,22). The first trap held
two workers and the second three. The observer following the trip
reproduced all 7,737 state checks. The build-time observer reproduced
5,632 checks on 2958 and 2960 together.

## Where the decision belongs

When [choosing a close wood drop](../../data/ai/classic_lua/econ.lua)
or fitting the first [hospital or siege factory](../../data/ai/classic_lua/build.lua)
into a crowded town, test the walkable area on each side with the
foundation removed from consideration. Keep the normal site search
with a margin. Only the tight placements need the extra check.

Reject a tight candidate if it would separate up to 12 land tiles
from a larger open side. Try another candidate in the same search.
Use only the player's explored terrain. Stop expanding a component
once it reaches 13 tiles, an open area already visited, or unknown
terrain. A small island with no larger open side is insufficient
evidence. The search uses four neighbours and the player's current
land regions. It can miss a larger enclosure and does not predict
future construction, diagonal movement or felling. Mine, berry and
farm rules are unchanged.

Look for `classic_lua build.exit` in playtest logs. It records the
class, rejected origin, first tile of a closed area and tile count,
at most once per minute. A [focused test](../../tools/classic_ai/wood_exit_tests.lua)
covers all four sides, fog, map edges, the search limit and a tree
being cut. The [factory test](../../tools/classic_ai/production_site_tests.lua)
checks that the next ring is still tried.

## Three hours on the eight busiest maps

Select the eight highest garrison command counts under `gateactual`
in the [40-map survey](results/classic_town_full_traffic.csv).
Compare the subsequent default with the exit check, keeping the
[scouting fix](CLASSIC_SCOUT_LOSSES.md) active in both arms. The
[orders](results/classic_wood_tight_orders.csv) count accepted
garrison commands. A selection counts one worker in one command,
including repeats. The [site audit](results/classic_wood_tight_sites.csv)
found ten different rejected class and tile combinations in the
rate-limited messages across six starts.

| Seed | Garrison orders | Peak at one destination | Idle citizens, minutes 80–100 |
|---|---:|---:|---:|
| 2958 | 557 → 22 | 231 → 10 | 3.55 → 0.15 |
| 2960 | 232 → 38 | 99 → 16 | 3.23 → 0.65 |
| 2947 | 122 → 36 | 48 → 18 | 0.97 → 0.17 |
| 2948 | 101 → 27 | 34 → 12 | 1.35 → 0.70 |
| 2943 | 86 → 86 | 16 → 16 | 1.98 → 1.98 |
| 2965 | 83 → 83 | 28 → 28 | 1.18 → 1.18 |
| 2933 | 55 → 31 | 24 → 17 | 0.12 → 0.12 |
| 2938 | 42 → 30 | 13 → 17 | 0.90 → 0.90 |

Together 1,278 orders became 353, 2,311 selections became 371 and
seven destinations with more than 40 orders became zero. The
[game scores](results/classic_wood_tight.csv) include one win and
seven unfinished games under each policy. Net advantage improved on
three maps, fell on three and was unchanged on two. Removing 2948,
the largest gain, leaves a mean gain of 1,590.

| Per-game change | Mean | Median |
|---|---:|---:|
| Own deposits | +3,097 | +201 |
| Net resource advantage | +9,212 | 0 |
| Raw military exchange | +997 | +433 |
| Exchange adjusted for deposits | +2,757 | +377 |
| Our / enemy land citizen combat deaths | −8 / +13.8 | 0 / +11 |
| Workers / soldiers at the comparison time | −0.5 / −20 | 0 / −11.5 |

The case for the change is keeping workers mobile. The army shrank
on five of the eight maps. On 2960 Classic advanced another age and
recorded 6,835 more wood in deposits (6,951 more on the broader
economy counter), yet ended with 47 soldiers instead of 140.
Both sides had 18 iron miners through the final half hour. All three
stores on each side credited 19 iron per 15 carried. The Kingdom of
Israel opponent had the iron gathering bonus and reached Industrial
earlier. Our Byzantine Rome player had the farming bonus. A large
food surplus could not pay the iron component of the next army.

## Eight other maps

Use High on 3000, 3003, 3004 and 3007 and Low on 3001, 3002, 3005
and 3006. On these eight starts, selected without using garrison
traffic, there were [no logged exclusions](results/classic_wood_fresh_sites.csv).
The [commands](results/classic_wood_fresh_orders.csv), [scores](results/classic_wood_fresh.csv)
and all 98,097 state checks matched. Including 2943 and 2965 in the
original set gives [119,450 identical checks](results/classic_wood_checks.csv)
on ten unaffected games. Compare both complete `ticks` files byte for
byte and count matching lines.

Over the two sets of eight the mean net change was +4,606, median
zero. Mean adjusted exchange improved by 1,379, with a median of zero.
Each policy had four wins and 12 time limits. These are selected
samples and cannot establish the prevalence of trapped workers.

## What failed and why

* On the first three maps, [rotating a stationary worker](results/classic_wood_repeat.csv)
  cut [orders from 911 to 667](results/classic_wood_repeat_orders.csv).
  [Waiting a minute after two failed trips](results/classic_wood_retry.csv)
  cut [orders to 207](results/classic_wood_retry_orders.csv). Idle
  workers at minutes 80–100 increased on all three with the latter
  rule. The trapped workers still needed a way out.
* [Checking only three trees](results/classic_wood_trees.csv) cut
  [orders to 921](results/classic_wood_trees_orders.csv) on the eight
  maps. On 2958 the [four-hour extension](results/classic_wood_extra.csv)
  went from −41,818 to +33,627 net advantage. Civilian combat deaths fell
  from 83 to 26. Buildings lost rose from 48 to 69 and raids sent fell
  from 41 to 22. Neither run won. This extension tests the prototype.
* On 2960 a settlement at (78,73) closed five tiles between trees
  and the shoreline. The [six-tile check](results/classic_wood_six.csv)
  shifted it to (77,73), trapping seven tiles and
  [raising orders to 673](results/classic_wood_six_orders.csv). The
  [12-tile trial](results/classic_wood_shore.csv) rejected both and
  [brought orders to 38](results/classic_wood_shore_orders.csv).

## Replay

Use the [frozen simulator and opponent](CLASSIC_FRESH_STRATEGY.md#replay)
from Prehistoric for 10,800 seconds. High on 2960, 2948 and 2933,
Low on 2958, 2947, 2943, 2965 and 2938. Even seeds test seat one
and odd seeds seat two. Compare `aa064895e9` as `scoutcrew` to the
exit change in `6afb56a23e` as `openland` on the tested seat only.

For the prototypes start from `7a4ffa8308` as `gateactual` and
apply the named [campaign patch](../../tools/classic_ai/pilots/campaign).
Use `sameworker` and `restart` on 2958, 2960 and 2947. Use `cutexit`
and `pathexit` for the tree and six-tile trials. Repeat `cutexit`
on 2958 for 14,400 seconds as `cutfour` against `town240`. Apply
`shoreexit` over `pathexit` for 2960. For the site traces apply
`townentry` to print each offer and its leading worker. Use
`tripfollow` over that observer on 2958 to follow the blocked trip.
Use `woodplan` alone for the cells around the proposed building.

Use [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py) for
the paired scores. Set `runs` to the game directory and `scores` to
its paired CSV. The scripts below read the trace through the same
sample on both sides. Use new output files.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/town_traffic.py" "$runs" "$scores" traffic.csv
python3 -IB "$p/site_orders.py" "$runs" "$scores" sites.csv
```
