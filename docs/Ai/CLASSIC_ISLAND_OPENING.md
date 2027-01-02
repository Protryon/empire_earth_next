# Feeding an island town before the first dock

In the first three-player game one town had 24 citizens on iron and
12 on food while it was still trying to reach Stone. No dock could
feed it until the advance. All three towns took 34 to 37 minutes.

## Change

`3c47d6a67c` lets an eligible Classic town on Large or Small Islands
use its existing Prehistoric spearman opening. The early split favors
food, leaves room for wood and limits the first iron crew. The old
wood threshold still chooses between mixed and lean starts. A capital,
an eligible personality, access to Stone and the spearman technology
are required. No perk is required. The island flag stays set. In
particular, the mainland hiring rule stays off. Deathmatch, planets
and starts in Stone or later do not enter this opening.

## What happened

The control was `716ee7084c`. Both sides paid full prices. Each run
changed **every** town together. Same seed, civilization per seat,
difficulty, resource level and duration. We checked the first map,
added two smaller ones and checked two Low starts including Hard.
The first three candidate games used the same behavior before the
comment and fixture cleanup. Replaying all five control games with
the stock module paths reproduced every recorded tick.

| Milestone | Previous mean | New mean | Mean gain | Median paired gain | Earlier |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stone | 36m52s | 21m55s | 14m57s | 14m01s | 11/11 |
| First fishing boat | 42m29s | 24m42s | 17m46s | 13m50s | 11/11 |
| Copper | 55m22s | 46m41s | 8m41s | 8m13s | 10/11 |
| Bronze | 81m32s | 69m53s | 11m39s | 11m17s | 10/11 |

Towns on one map interact. With each of five maps weighted equally,
the average Stone gain was 15m04s and the median was 15m45s.
The Bronze figures were 11m56s and 11m03s. All five map means
improved on both measures. Babylon on 67001 reached Bronze
15m25s later despite an earlier Stone.

| Across 11 towns at minute 90 | Previous | New |
| --- | ---: | ---: |
| Land workers | 1,407 | 1,892 |
| Fishing boats afloat | 179 | 137 |
| Fishing boats launched / lost | 346 / 167 | 266 / 129 |
| Food delivered by fishing boats | 50,110 | 65,699 |
| Gold and iron delivered | 117,165 | 132,162 |
| Deposits less remaining stock | 377,273 | 428,025 |
| Unspent wood | 1,377 | 23,441 |
| Army count including ships | 852 | 748 |
| Land citizens killed by enemies | 7 | 17 |

The fishing fleet grew sooner. By minute 30 there were 100 boats
instead of zero. By minute 60 they had delivered 33,538 food against
11,360. At minute 90 the town with the earlier opening often had
fewer boats left. The economic gain held after removing stock,
including the larger wood reserves. Deposits less stock omits starting
resources and is a proxy for use. Starting resources cancel in each
pair. At minute 90 this measure rose on all five maps by a mean
5,013 and median 3,489 per town using map averages.

## What to watch in a playtest

Keep the opening for the earlier food and metal. These games do
not measure a win rate. The army was smaller and the change did
little for overseas pressure. Small raiding parties put 12 versus
70 troops ashore by minute 90, with the gain on one map. In the
separate main-army crossing log, four landings carrying 37 troops
became two carrying 24 over the full games. Of the new 37 attempts,
17 ended waiting for ships and 13 stopped at defended approaches.
On the three-player map all 11 failed for lack of ships. Check the
order for a transport, the dock that can build it, the reachable
coast and survival after landing separately.

## Records

[Settings](results/classic_pace_island_opening_runs.csv),
[age and launch times in milliseconds](results/classic_pace_island_opening_age.csv),
[per-map changes](results/classic_pace_island_opening_maps.csv),
[town samples](results/classic_pace_island_opening_snap.csv),
[accepted training orders](results/classic_pace_island_opening_units.csv),
[crossing messages](results/classic_pace_island_opening_orders.csv) and
[main-army attempts](results/classic_pace_island_opening_trips.csv).
A positive age value in the map table means seconds earlier. Other
values are new minus previous, with the minute in the metric name.
The boat count reconciles launches and losses in all 88 published
samples. The final 13 minutes of the old 67003 first seat have a
boat-count discrepancy outside these samples. No late boat totals
from that interval are used.
