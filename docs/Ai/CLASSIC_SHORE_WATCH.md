# How much warning do cutters get when a ship fires?

After detecting a ship, Classic now [looks for safe trees inland](CLASSIC_INLAND_WOOD.md).
It checks the actual gathering target and keeps an existing safe
trip. These tests explain when the watch should raise an alarm.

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
All enemy kills of land workers rose from 1,634 to 1,680 on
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

## Limit the interruption

Classic now checks whether a visible ship's attack times the damage
factor against a citizen could remove the exposed cutter's current
HP. It also keeps recalled workers off new wood jobs for up to
three minutes while the town has 1,250 wood and enough cutters.
They remain available for other work. A shot in range need never
actually fire. The estimate ignores armour and the ship's present
target.

In the first five games I tried [the damage test](results/classic_shore_shot_crews.csv)
and [the wood pause](results/classic_shore_pause_crews.csv) separately.
The damage test produced 25 accepted orders, the pause 42. With
both, the affected crews can change, as can the clock of the first
withdrawal.

| Rule | Starts | Orders | Moves | Distinct cutters | Ship kills of cutters, original → trial |
| --- | ---: | ---: | ---: | ---: | ---: |
| Watch and pause | 32 | 63 | 156 | 140 | 166 → 60 |
| Require a lethal shot as well | 14 | 29 | 88 | 87 | 155 → 34 |

The [first comparison](results/classic_shore_rest.csv) used both
Prehistoric schedules. See the [orders](results/classic_shore_rest_crews.csv)
and [kills](results/classic_shore_rest_contacts.csv). Exactly 14
starts issued a recall. I replayed these against their original
controls with both conditions. Each comparison stops at its own
last common sample.

The [second comparison](results/classic_shore_lethal.csv) changed
nine games. Five remained identical through the end. Of the 29
people in the [first crews](results/classic_shore_lethal_crews.csv)
12 died in combat in five minutes in the original games and five
after recall. Two more workers entered buildings after the move.
In that time they delivered 600 wood in the original and
128 with the new rule. Other deliveries went from zero to 34.
In the [full games](results/classic_shore_lethal_contacts.csv)
total enemy kills of workers dropped from 2,585 to 2,477.

At ten minutes [the nine changed games](results/classic_shore_lethal_windows.csv)
had 222 civilian deaths versus 347 and military exchange gained
1,810 in total. Only seven have twenty minutes of follow-up.
Civilian deaths still fell there, 471 to 369, but exchange fell
by 11,885. Far from town, military deaths rose from 203 to 325.
See also the [broader watch](results/classic_shore_rest_windows.csv).
Use the full games to check the cost of moving workers. Among
the 14 the mean changed by +10.7 workers, −4.9 soldiers, +188 raw
exchange, −152 exchange adjusted for income with stored wood
discounted and −92 economic margin excluding wood. All five
median changes were zero. Seat one on 3920 went from timeout to
loss. Seat two on 3927 went from loss to timeout.

The first crew reader counted removals at coordinates
`−10000, −10000` as deaths. Some are citizens used for
building upgrades. Rechecking the eight forest and shore reports
against the original logs changed five rows. The tables now record
on-map deaths, confirmed enemy kills and off-map removals
separately. In the broader watch with a work pause, five-minute
deaths in the first crews fell from 12 to two. Six other people
went off the map.

The contact report could also count a garrison entry if a worker
still had a named enemy attacker. Rechecking all three contact
tables changed the totals for workers, woodcutters and ship kills
across all occupations. Ship kills of woodcutters stayed unchanged
in every row. The separate land combat score already filtered
off-map events. The contact tables record the excluded events
with a named opponent in the `off_map` column.

To repeat the pilots apply `shorehit` or `shorerest` after
`shorescan` on the five starts with a move in the earlier watch
test. For the larger run apply `safequay` directly to the same
control, then add `quayhit` for the lethal shot rule. Use the
three readers above on each pair. The campaign patches preserve
the frozen harness and are separate from the live Lua.
