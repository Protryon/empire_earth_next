# Which mine orders can actually be filled?

[Attacks on mines](CLASSIC_MINE_REPLACEMENTS.md) turned up repeated
reassignments to wood before miners had delivered. A shortage is a
comparison between a list and a target. It does not tell us whether
the next idle worker can reach a safe, unoccupied position.

## Inspecting the remaining queue

The [vacancy log](results/classic_mine_vacancies.csv) contains 221
observations after ordinary assignment when an idle worker remained
and a target crew was still short. These are assignment passes. The
same job can appear many times. Tracking was restricted to 3611,
3622 and 3627 at 80 minutes and 3657, 3599, 3606 and 3604 at three
hours. The extra reporting preserved all 67,496 ticks in the
[diagnostic replays](CLASSIC_MINE_REPLACEMENTS.md#what-was-the-replacement-worth).

The search examines sites in active resource centres. Check whether
the enemy occupies a nearby region, the amount left, the assigned
limit, recent danger, reachability from the first worker and the
route from that worker. Each deposit receives only its first
applicable reason. Eligible deposits count under `available`. A
single pass can include several different reasons.

| First worker's options | All remaining requests | With at least 1,000 wood |
| --- | ---: | ---: |
| Only the reach check blocked otherwise viable sites | 57 | 44 |
| Only the route check blocked them | 48 | 21 |
| Only recent danger blocked them | 35 | 29 |
| Recent danger and reachability | 2 | 1 |
| At least one eligible site | 26 | 7 |
| No active candidate outside enemy regions | 53 | 0 |
| **Total** | **221** | **102** |

## Check the next deposit in the same centre

The original search picks the first deposit with room and a clear
route, then checks danger, claim boundaries and reachability. If
those checks reject it, the search moves to a different centre.
`orechoice` makes the checks on each mineral deposit. It keeps
the centre order, mining limit, route rules and two passes for
claimed and other ground.

[15 comparisons](results/classic_mine_choices.csv) include the
seven inspected games and another eight through minute 80. Only
four changed. The [same first worker](results/classic_mine_slots.csv)
in each pair had the following results over ten minutes. The last
column measures the later change in lead excluding all wood at
the common cutoff. Positive means better for the tested player.

| Map | Mineral | Delivered by that worker | Worker killed | All civilian losses | Raw exchange | Later lead |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 3622 | Stone | 30 → 15 | 0 → 1 | 16 → 20 | −530 → −650 | −4,600 |
| 3627 | Gold | 0 → 15 | 0 → 0 | 9 → 10 | +420 → +420 | −586 |
| 3599 | Gold | 0 → 15 | 0 → 1 | 7 → 10 | +600 → +1,460 | +29,377 |
| 3616 | Gold | 0 → 0 | 0 → 0 | 1 → 1 | +1,390 → −140 | −1,678 |

Three of the four workers made a matching delivery within five
minutes, compared with zero in control. Two died in the next five.
Total civilian deaths in the four ten-minute windows rose from
33 to 41. The large later gain on 3599 came with 24 additional
civilian deaths on our side and 72 on the opponent's. The test
keeps the search separate from the default. A neighboring deposit
can still be inside the area being raided even if it passes the
single-site checks.

## Check a different worker

The first worker can be on another island or behind a blocked
route. `passline` tries up to three more idle workers, checks each
route and subtracts accepted jobs before considering an island
expedition. In [seven games and three follow-ups](results/classic_mine_worker_ends.csv)
the same crew was often already being served in the last pass,
which considers idle citizens individually.

On the seven maps, [six had substitutions](results/classic_mine_alternate_workers.csv).
On five of those six the existing fallback issued the same first
accepted order to the same worker at the same millisecond. Exact
matches account for 46 of 67 orders in all. The later orders
include changed game states. There is no evidence of extra mineral
deliveries by the first worker. Across the six ten-minute windows,
the same workers deposited 120 units of the mineral in both versions.
Town deaths rose by 18, all on 3622. By the last sample the trial
lost 79 extra civilians on 3622 and 68 fewer on 3606.

On the three shorter games, trying the next worker on top of
`orechoice` produced a single change to the paired scores. On
3611 the worker made the same 30 stone in ten minutes and the
lead excluding all wood fell 260 at 80 minutes. Keep the two
changes available separately for future tests. In particular,
an accepted order from the first pass does not demonstrate a
new opportunity by itself.

## Repeat the comparison

Use the [campaign overlays](../../tools/classic_ai/pilots/campaign)
on the same 025a419b87 scripts as the earlier mine study. Add
`claimscan`, `orechoice` and `passline` separately to `mineledger`.
For `oreteam` apply `passline` on top of `orechoice`. On the additional
eight games apply `orechoice` to `guardbronze` without the extra
logging and name it `orefield`.

Use [mine_slots.py](../../tools/classic_ai/pilots/recovery/mine_slots.py)
with a fresh output name. The search trace does not count
unaccepted proposals. It requires identical ticks until the first
accepted proposal or throughout if no such order was found.
`same` counts deliveries by that ID of the mineral over the
whole window. `uninterrupted` ends at the first later accepted
solo gather order. Neither traces individual pieces of cargo.
`also_in_control` and `first_in_control` count exact matches for
the same site, worker and millisecond, independent of which pass
sent them.

```sh
reader=tools/classic_ai/pilots/recovery/mine_slots.py
python3 -B "$reader" inspect runs vacancies.csv mineledger claimscan \
    3657 3599 3606 3604 3611 3622 3627
python3 -B "$reader" crew.alternate runs choices.csv alternate-panel.csv
python3 -B "$reader" crew.local runs workers.csv workers-panel.csv
```

## Should hiring and assignment use the same capacity?

Classic hires for occupied and usable jobs. Workers still on a
dangerous patch count toward that total. The allocation pass counts
other places differently, including some that an idle worker cannot
reach. We compared [three limits](results/classic_mine_capacity.csv)
using the earlier `guardbronze` opponent setup. Apply `patchcount` to
that baseline, then `patchceiling` or `patchclosed` separately to
`patchcount`. All changes start in Stone.

| Rule | Games | Civilian deaths | Raw exchange | Lead excluding stored wood growth | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| Use hiring count for every mineral | 3 | +38 / +19 | −1,060 / −620 | −5,753 / −3,774 | −4,077 / −2,633 |
| Only lower capacity with at least 1,000 wood | 7 | −27 / −3 | +808 / 0 | +6,796 / −317 | +6,812 / −330 |
| Only lower capacity, at any wood stock | 11 | +1.5 / 0 | −456 / 0 | −934 / 0 | −923 / 0 |

Cells show mean and median change at the common cutoff. All pairs
timed out. The first and third rows use 80-minute games. The second
adds four three-hour games to the first three maps. All four long
games were interrupted near the end. Replaying with the same
configuration and script hashes reproduced all 48,550 recorded
ticks exactly and finished every pair.

On 3606 alone the high-stock rule saved 191 civilians and gained
51,189 excluding all wood. Set that map aside and the mean falls
to −585. The full hiring rule could *increase* the planned crew
on a patch under attack. On 3611 for instance the Stone planner
counted no jobs on stone at minute 30, while the hiring rule counted
six workers already there. The capped variants avoid this increase.
The broader cap still added an average of 218 wood deliveries in
resource units, including 132 extra in stock. None became a default.
