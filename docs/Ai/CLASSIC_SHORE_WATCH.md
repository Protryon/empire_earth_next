# How much warning do cutters get when a ship fires?

In seven selected Classic games ships killed **198** woodcutters.
Only 43 of those workers had received an accepted individual gather
order in the previous 90 seconds. Only 24 had taken an earlier enemy
hit in the previous 30 seconds. A single shot could kill everyone
at the same tree. On 3877 at 9,841,451 ms the same Galleon hit and
killed five cutters together. Four of the hits removed 65 HP each.

The [hit report](results/classic_shore_watch_hits.csv) matches
every one of the 198 deaths to damage in the same tick. In 139
cases the last recorded hit removed at least 65 HP. In 122 cases
another cutter died to the same launcher in that tick. These sets
overlap. The report uses confirmed enemy kills with wood as the
worker's recorded job. The broader civilian score uses its own
land combat filter.

## Three possible interventions

* Check for a visible warship covering a new tree. Above the normal
  wood surplus try another stand or decline the job. This changed
  two games, with one alternative and four declined assignments.
* Wait for a surviving cutter to take damage from a ship. Bring
  back up to four active cutters within three tiles. The town
  needs at least 1,250 wood, a clear way home and a destination
  farther from the shooter. This changed three games. Only one of
  the nine workers in these first crews would have died within
  five minutes. All nine survived the move.
* Check visible armed ships about every four seconds, before
  waiting for a hit. Search within 48 tiles of home. When a cutter
  is in weapon range plus 1.5 tiles, try the same local move.
  Require at least eight cutters above the wood target. Leave the
  rest of the workforce in place. Both movement tests start in
  Bronze and allow at most one order every twelve seconds.

The [crew comparison](results/classic_shore_watch_crews.csv) matches
an accepted move, destination, IDs and clock before following those
same people in both games for five minutes. The first two columns
below give deaths in the first affected crews for the third rule.

| Map and seat | Original | Watch | Total workers moved, including repeats | Distinct workers |
| --- | ---: | ---: | ---: | ---: |
| 3877 seat 2 | 4 / 4 | 1 / 4 | 7 | 4 |
| 3884 seat 1 | 0 / 3 | 0 / 3 | 5 | 5 |
| 3927 seat 2 | 4 / 4 | 0 / 4 | 11 | 11 |
| 3925 seat 2 | 2 / 4 | 0 / 4 | 8 | 8 |
| 3927 seat 1 | 0 / 4 | 0 / 4 | 95 | 61 |

The 19 people delivered 210 wood in both versions. With the watch
they also delivered 49 of other resources. The first move on 3877
came 2.964 seconds after the five simultaneous deaths. A warning
can still save people from the next shot.

Across the five changed games, [the first ten minutes](results/classic_shore_watch_windows.csv)
saw civilian deaths fall in all five, from 144 in total to 99.
Military exchange rose from −14,040 to −9,260. After 20 minutes
civilian deaths were 300 and 224 and exchange improved by 3,260.
Enemy civilian deaths fell from 29 to 21.

## Where losses moved

Across the [paired games](results/classic_shore_watch.csv)
the watch reduced ship kills of woodcutters from 198 to 87.
All enemy kills of land workers rose from 1,656 to 1,706 on
the same clocks. On 3925 the watch cut naval cutter losses
from 15 to zero but the town finished with four workers and
no army, down from 107 and 40. After minute 139.5 enemy Grenadiers
killed 87 workers against eight in the original. On 3927 seat two
a loss became a timeout with five workers and ten soldiers left.
The late land defeats need separate treatment.

One concern is repeated withdrawals. The first ship on 3927
seat one was a Byzantine Galley. This town issued 36 of the 46
orders. Test whether the weapon could plausibly kill a worker
and whether to delay extra wood assignments for the same IDs.

## Reproduce

Use [the town pressure schedules](CLASSIC_RELIEF_POSTS.md) with
`7fff29b408` as the candidate control. Keep the corresponding
opponent for each map. Use 3877 seat two, 3884 seat one, both
seats of 3927, 3926 seat one and 3925 seat two. Include a second
3877 game with [bowready](CLASSIC_BOW_SCREEN.md) followed by
[bowfinish](../../tools/classic_ai/pilots/campaign/bowfinish.patch)
on both sides of the comparison for that candidate seat. The
opponent remains unchanged. This yields seven observations on
five selected maps.

Apply the [pilot patches](../../tools/classic_ai/pilots/campaign/)
`seaeyes`, `shorecrew` and `shorescan` separately. The second 3877
trial labels are `seawake`, `shorebow` and `shoreearly`.
Use the same paired panel as input to
[shore_contacts.py](../../tools/classic_ai/pilots/recovery/shore_contacts.py),
[defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
and, for the two movement policies,
[cutter_cover.py](../../tools/classic_ai/pilots/recovery/cutter_cover.py).
Keep the second 3877 comparison in a separate input panel. Each
report takes the run directory, output CSV and input panels in order.
