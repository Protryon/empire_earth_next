# Who keeps killing workers before anyone returns fire?

In Game 7 Blue's catapults and trebuchets killed 102 citizens
whose final hits can be matched to individual guns. **58 were
additional kills before the defending player damaged the same
gun**. By then the fight could be inside the town. Only 17 of
those 58 followed an initial death more than twelve tiles out.

| [Game 7](results/classic_pace_worker_fire_playtest.csv) | Matched deaths to Blue | Extra before reply, all weapons | Extra before reply, catapults | Extra before reply, trebuchets |
| --- | ---: | ---: | ---: | ---: |
| Red | 236 | 111 | 20 | 13 |
| Yellow | 179 | 56 | 0 | 25 |

Nine deaths in the whole game could not be attributed to a single
source. See also [mine staffing and tower coverage](CLASSIC_GAME_7.md).

## How to reproduce the count

Run `python3 tools/classic_ai/worker_fire.py ~/game-7.log` to get
one row per sequence. The [reader](../../tools/classic_ai/worker_fire.py)
joins a land citizen death to a positive hostile damage receipt
at the same millisecond using both owners and the exact victim
ID. If more than one shooter qualifies, count that death as
unmatched. Exclude off-map losses, player deletions and neutral
killers. The [tests](../../tools/classic_ai/worker_fire_tests.py)
exercise shared tiles, tied timestamps and absent receipts.

* Start with one shooter's first matched kill. Follow the same
  unit for at most five minutes within ten tiles of that victim.
  A kill beyond either limit opens a new sequence. The time and
  location stay fixed until then. Use each death once.
* A reply requires positive damage from the defending player
  to the same attacker. A hit in the starting tick counts. An
  attack order, a hit on another unit of that type or an ally's
  shot does not. The previous hit time is available separately.
* Count deaths strictly before the first reply. Subtract the
  initial victim, with a floor of zero. This identifies repeated
  damage. It cannot establish whether the enemy was visible, whether
  a unit could get there in time or how many deaths were preventable.
  The last observation of the log can end a window early.

## Two sets of Classic mirrors

Use both players in the original reference games. Seeds
56601–56624 used `720cc39785`, and 57401–57424 used `3720e23b8a`.
Each panel played 24 Small Continental maps from Prehistoric
for up to 300 minutes. Across both, 17,461 deaths could be
[matched to a source](results/classic_pace_worker_fire_attribution.csv)
and 313 could not.

Select sequences starting in Copper or later, at a recorded
town distance of 13 to 25 whole tiles, with the killer logged
as a soldier. This includes siege weapons. Use the
[artillery list](../../tools/classic_ai/artillery.py) to group
ranged land guns. Assign a sequence to the location of its first
loss even if the following victims moved closer to home.

| [Per-map results](results/classic_pace_worker_fire_panels.csv) | Maps with repeats | Matched deaths | Extra before reply | Mean extra | Median extra | Maximum extra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 56601 all soldiers | 24 | 3,318 | 1,018 | 42.4 | 32.5 | 245 |
| 56601 ranged artillery | 21 | 605 | 360 | 15.0 | 9 | 100 |
| 56601 trebuchets | 17 | 393 | 245 | 10.2 | 5 | 61 |
| 57401 all soldiers | 24 | 3,684 | 1,319 | 55.0 | 44 | 184 |
| 57401 ranged artillery | 23 | 875 | 527 | 22.0 | 17 | 72 |
| 57401 trebuchets | 21 | 609 | 392 | 16.3 | 11.5 | 52 |

In [sequences with three or more deaths before a reply](results/classic_pace_worker_fire_guns.csv),
trebuchets account for 226 extra kills on 16 maps in the first
panel and 348 on 20 maps in the second. These are subsets of
the totals above. Only 38 and 99 of **all** extra artillery kills
started with three or more defending soldiers within ten tiles.
The ten-tile counts come from the simulation log. The AI has
to make its decisions from its own sight and reports.

Two questions follow. Can the defenders identify a gun outside
the usual search area once it shoots? When there is a local
patrol, will it stay near the workers until the danger passes?
The [mine rally experiments](CLASSIC_RALLY_MINES.md) show why
simply assembling a larger force near the town is insufficient.
