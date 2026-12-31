# Stop retrying vanished dock foundations

The [blocked boat](CLASSIC_FIRST_BOAT.md) was stuck in a finished
dock. Here the order for the dock itself succeeded, then the
one-hit-point foundation disappeared before the builder could report
a problem. Classic had a retry limit for stalled sites. These orders
bypassed it. On 55808 P1 the town ordered 69 docks by minute 100.

## Earlier games

Check the first 100 game minutes or the earlier finish on each of
384 previous starts. Track the order receipt by building ID and
exclude known deletions. Of 1,341 accepted dock starts, 97 recorded
a loss within one second with one hit point and no completion.
This happened to 17 players. Four had at least three such losses
at one coordinate. One player accounts for 65 of the 97. The
records establish that the foundations vanished. They do not
explain the engine's decision at each site.

## Change

After an accepted dock order, remember its ID and position until
the next construction pass. Check once, before the planner can
cancel any stalled building. An absent foundation counts as one
failure at that coordinate. A surviving one stays in the normal
construction process. Two failures there, including any combination
of missing and stalled foundations, temporarily exclude sites within
two tiles. The existing ten-minute window runs from the first
failure. A permanently blocked launch site retains its longer
exclusion. No resources, buildings or builders are granted.

This live check can include a real enemy kill before the next
pass. That is a reason to look for another site too. It is a wider
test than the one-second definition in the historical counts.
`dock.missing` in the playtest log includes the ID and position.

## Replay checks

All starts below use the same simulator and map setup within a
comparison, with one side of Classic changed and the other held
fixed. The four selected starts are 55716 P1, 55808 P1, 55810 P2
and 56120 P1. The effect on rare repeat orders is the question.
This sample cannot establish a general win rate.

* On 55808 P1 and 55810 P2, use the older `7ba62b169f` against
  `f093576a0d` and substitute `d636920a60`. At minute 100 the
  first seat had 69 → 6 starts and the other 8 → 4. Together the
  immediate losses fell from 69 to five. Both towns reached Bronze.
  An initial run had the wrong starting policy in the overlay.
  The numbers here use the corrected run. The commands and simulation
  samples of the two trial replays matched across the two runs.
* On all four starts, use `3329c32aa0` against `be0fd3d5c1` and
  substitute `8fd9d647d1`. This pilot included the distant builder
  work. Starts fell from 41 to 25. Immediate losses fell from 14 to
  four. On 56120 P1, Bronze came 11½ minutes earlier. At minute 100
  this seat had 47 soldiers against 23 instead of 97 against 43.
  Across the four towns, the mean food gain of 1,554 came almost
  entirely from this one town. The median was −2.5.
* For the final check, use `3e3e92b977` against the same
  `be0fd3d5c1` and substitute `fea4b0d390`. Measured at 100
  minutes, starts fell from 42 to 31, immediate losses from 15
  to five. The benefit concentrated on 56120 P1, where the first
  boat appeared at minute 20 instead of 31½. On 55716 P1 the town
  instead started **one more** dock, with two immediate losses in
  each version.

| Change per seat on the final check | Mean | Median |
| --- | ---: | ---: |
| Bronze time in minutes | −2.88 | 0 |
| Army | −15 | −6.5 |
| Land citizens killed by the opponent | +5 | +4.5 |
| Deposited gold and iron | +207.25 | +19 |
| Deposited food | +2,060 | +472.5 |
| Deposits less ending stocks | −823.25 | −654 |

Keep the retry check. A town should be able to try another shore
when its orders repeatedly disappear, even though better fishing
does not guarantee a stronger army at a particular minute.
The army deficits were 50 on 56120 P1 and 14 on 55716 P1.
The other two armies were larger by a combined four soldiers.
All eight towns had reached Bronze by minute 74. No general strength
gain is claimed.

[Historical orders and losses](results/classic_pace_docks_history.csv),
[paired seat counts](results/classic_pace_docks_seats.csv) and
[first different commands](results/classic_pace_docks_orders.csv)
give the underlying checks. Times are in game milliseconds.
`worst` counts immediate losses at the most affected coordinate.
`missing` counts receipts absent on the following pass.
`blocked` counts exits flagged by the separate first-boat check.
`used` is total deposits less stocks. Both towns start with the
same resources in each pair. Refunds can affect this measure.

## Stop returning an idle builder to an untouched port

Two later games showed a different failure. The port still existed
at one hit point. On 56711 seat 1 a Navy Yard at (60,11) drew 185
orders, the last more than 83 game minutes after the first. Its
builder kept stopping at (61,15). A distance check from the corner
missed a worker close to the footprint. On 56718 seat 1 a worker
could also alternate between two nearby positions.

The [purchasing check](../../data/ai/classic_lua/purchasing.lua)
now watches accepted nearby assignments to both a Dock and a Navy
Yard. Count a failure once, when the same builder returns idle to
either of the last two starting tiles. Clear the count on a new
position or change of builder. Only release the foundation after
three failures, with no other active or reserved crew. It must
still belong to the player, be unfinished, have one hit point and
have no pending work. A captured or boarded worker cannot count as
a return. Keep the existing exclusion around that site for the same
building class. See the [builder checks](../../tools/classic_ai/builder_safety_tests.lua).

### Two selected pairs

Compared `1a732a9d6b` including `ba10ea4d92` with `3720e23b8a` on
the same two starts from the [remote builder study](CLASSIC_REMOTE_BUILDERS.md).
Kept the opponent fixed. Both policies include the wall survey change.
An earlier replay against a version without that change is excluded.
Follow each pair through its last common sample. Count accepted
construction and repair orders by foundation ID, including subsequent
work on any replacement. Check the Navy Yard's actual production by
matching accepted single-producer training and research orders.

| Seat 1 | Port orders | Initial sites and replacements | Worker losses tied to those orders | Yard research / training orders |
| --- | ---: | ---: | ---: | ---: |
| 56711 | 189 → 11 | 5 → 6 | 0 → 0 | 0 / 0 → 2 / 2 |
| 56718 | 284 → 49 | 7 → 9 | 2 → 0 | 0 / 0 → 2 / 1 |

* On 56711 the first change was to release that same Navy Yard
  at 172.17 minutes after five orders. Its replacement accepted
  research at 199.75 and training at 247.92.
* On 56718 the first change released the Dock at (92,72) after
  24 orders at 149.80 minutes. Previously it drew 53 orders and
  was destroyed at one hit point. Later a Navy Yard on the same
  tile was released after 12 orders. A different yard accepted
  research at 274.34 and training at 276.94.
* In a separate check `12f9f70ee6` preferred another tile for a
  different type of port. The next Navy Yard stalled one tile
  away at (92,71). Total orders were 61 instead of 60. Keep the
  class-specific check alone.

The first two paired games went from wins at 254 and 281 minutes
to unfinished at 300. Ten minutes after the first release the newer
armies were five and six larger, respectively. At the common finish
they were 68 and 107 smaller. Military exchange changed by +8,960
and −11,580, and citizen deaths by zero and +63. Eliminating a
reproducible loop is useful. These selected games do not establish
a strength gain or whether further naval production was worthwhile.

[Port and producer records](results/classic_pace_ports_sites.csv),
[local comparisons](results/classic_pace_ports_local.csv) and
[whole games](results/classic_pace_ports_effects.csv) use
`quickturn821` for the class-specific rule and `quickquay838`
for the second check. The two variants share controls.

With the final ownership and boarding checks (`ef362d6a64`), both
300-minute reruns matched the class-specific trial on every one of
42,192 tick records, 62,265 command records and 2,404 samples.
Both outcomes and end times matched.
