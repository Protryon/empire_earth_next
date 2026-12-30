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
