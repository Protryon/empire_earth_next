# How much of the army can the economy replace?

**Keep the existing home guard.** Gold limited replacement in 24
of 27 first departures, iron in three. The median cost of the
formation was 405 seconds of production of the limiting resource.
For eleven departures the slowest resource took at most six minutes.
The other sixteen took longer.

## How to read the estimates

These are the first 18 maps of the [reserve study](CLASSIC_RESERVE_COLUMNS.md).
On 28 of 36 seats strategy drew from local reserves and 27 of those
first groups left. The [estimates](results/classic_pace_guard_quote.csv)
price the actual marching roster at list cost. For each resource
divide its cost by deposits per minute over the preceding one or
five minutes. The largest ratio sets the time. This ignores stored
wealth, other spending, training queues and individual discounts.
A missing departure has a blank estimate. Later columns show changes
from the mirror at the indicated minute after the transfer. The 300
column uses the common end. A retrospective association with
replacement time can reflect the strength of the economy itself.

## A larger guard for an expensive army

Test the decision *before* a transfer. Where the remaining guard
would be below 18 instead of 12, quote the current troops outside
buildings plus the intended transfers using Classic's live prices
and recent income. If the quote exceeds 360 seconds or a required
income is zero, leave the reserves at home for this review. Units
can still arrive through training. Strategy reviews the group again
without imposing a fixed departure time.

Six deliberately expensive cases. Five used `050f30ceee` against
`1a739fec0e`, facing the original `b3e1a46c8b` opponent. On 60710
the first trial hit the duplicate age bug. Drop that run and use
`2752230316` against `572401c73a`, applying the same age fix to
both policies. The opponent stays fixed. Stop at minute 177 or
game end. In the [six comparisons](results/classic_pace_guard_checks.csv)
the first change always followed the first
[withheld transfer](results/classic_pace_guard_delay.csv).
These are exploratory replays on known cases.

| Result | Ordinary guard | Larger guard |
| --- | ---: | ---: |
| Minutes of delay to the next attack, median | 0 | 0.38 |
| First departing troops | 173 | 175 |
| Ranged siege among them | 17 | 17 |
| Troops lost in ten minutes | 139 | 126 |
| Ranged siege lost | 14 | 9 |
| Military exchange credited to the group | −10,000 | −4,110 |
| Enemy buildings destroyed | 16 | 22 |
| Towers among those buildings | 3 | 3 |
| Enemy workers killed | 19 | 7 |

The [attacks](results/classic_pace_guard_attack.csv) each have
a full ten minutes from their own departure and follow upgrades and
reassignments. Only one of the 14 lost [weapons](results/classic_pace_guard_guns.csv)
in the ordinary groups died to a tower. Twelve still had four or
more escorts alive when they died. Check how many were nearby
and whether they could reach the attacker before adding more troops.

The [whole-town comparison](results/classic_pace_guard_town.csv)
starts at the same transfer decision for both policies. At ten
minutes military exchange improved by 336 on average, median 220.
At twenty minutes the mean fell by 628 and the median by 1,403.
At the common end four towns had fewer workers despite a mean
gain of 27. Worker deaths fell by 20 on average, median 17.5 fewer.
Two attacks waited 109 and 540 extra seconds, the others 8 to
36 seconds. Preserving more weapons is worth pursuing directly.
Holding back scarce troops also delayed pressure and did little
to cut the number of stalled groups (six to five).

## Roster audit

Rechecked the subgroup suffix on all 143 published reserve orders,
58 four-weapon orders and 70 purchase orders. All were land orders.
A separate interim analysis had included air and submarine requests
among land starts on seeds 60701–60718 and 60801–60818. Filtering
those from the sampled games removed 398 and 339 starts. No march,
cancellation, transfer or combat observation changed across the
1,623 contact windows. Each battle contributes up to three windows.
The independent comparison uses both seats on all eligible maps,
including games where the transfer never happens.
