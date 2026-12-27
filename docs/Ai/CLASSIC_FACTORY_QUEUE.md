# When the first siege factory cannot start

A request for a siege factory can wait through a string of large
infantry raids. Two things went wrong on 3085 High. The purchase
queue repeatedly ran out of attempts before trying the factory,
and the site search kept returning the same blocked anchors.
After the fix, the first battery actually destroyed a tower and
the foundation replacing it. The match also showed why starting
a factory and sustaining an attack need separate tests.

## Follow the order

* Minute 73.7, both runs request a factory. In the old run the
  first construction receipt arrives at 166.4. Between those
  times the site log counts 223 deferrals for wood and 345 failed
  site searches, including 173 that exhausted the search budget.
* Among 91 reviews sampled about a minute apart while waiting,
  78 used all four attempts with no start. At 60 the factory got
  no turn. At 58, the same four requests came first, for a
  barracks, archery range, stable and university.
* With both changes the AI pays 275 wood at 5,301,287 ms for
  factory 33560931 at (56, 91). It buys two Catapults at
  5,345,405 and 5,395,679 ms. Group 33 leaves at 5,946,641 ms
  with six escorts and both engines, 33561097 and 33561174.
  The latter lands the final blow on tower 16777832 at
  6,102,365 ms and on foundation 16778666 at 6,184,217 ms.
* The army later loses 169 soldiers between minutes 114 and
  140. Orders to maintain the field force include 121 Phalanxes,
  requiring 3,630 iron against 4,144 delivered in that window.
  The first breach did not decide the war.

## Two changes

[Purchasing](CLASSIC_PURCHASING.md) keeps the four-attempt limit.
An unsuccessful request goes to the back of its own age queue.
When four failures prevent a complete pass through the ages,
the next review resumes with the following age. A priority retry
for a granary or first siege factory still goes first, counts as
an attempt and gets only one try that review. A start or a complete
pass restores the usual order.

When a land economy with job-based hiring has reached Bronze and
owns no siege factory, the [site search](../../data/ai/classic_lua/build.lua)
first tries the usual rings. A legal anchor can still fail the
footprint and cutter checks. Look from a different center on each
completed unsuccessful ring search. One additional query covers
part of a five by five grid with centers four tiles apart. Check
that the anchor is four to twelve tiles from town, reachable, safe,
clear across the full footprint and leaves room for woodcutters.
A search cut short by its budget keeps its place. A town whose
only factory was destroyed also qualifies.

## Results

[Paired factory receipts](results/classic_factory_first_guns.csv)
cover the first three hours or the earlier finish. Times are game
minutes. Raids count departures after the factory request and before
the accepted foundation. The second number counts departures with
at least twenty units. Guns count purchases at that specific factory
through the shared cutoff. The lead subtracts combat losses and
[unspent wood](CLASSIC_STOCKPILES.md) on both sides.

| 3085 High | Foundation | First gun | Raids while waiting | Guns | Change in lead |
|---|---:|---:|---:|---:|---:|
| Original | 166.4 | 167.3 | 24 / 18 | 1 | 0 |
| Resume skipped queues | 99.0 | 101.8 | 9 / 8 | 8 | −19,955 |
| Search other anchors | 116.9 | 120.0 | 10 / 7 | 5 | −7,306 |
| Both | 88.4 | 89.1 | 5 / 5 | 14 | −35,893 |

All four games ran to time. With both changes the opponent lost
ten more buildings but Classic lost 92 more land troops and had
42 fewer workers at the end. Military exchange fell 20,305 raw
and 23,083 after accounting for relative income less stored wood.
An extra ring from 13 to 18 tiles made no difference with either
queue order. The recorded simulation ticks matched throughout.

On eight other maps the first factory timings were unchanged,
including one map that never requested one. Both players under
test scored two wins, one loss and five unfinished games. Four
maps had identical scores, two improved and two declined.

| Eight checks with both changes | Mean change | Median change |
|---|---:|---:|
| Lead after stored wood | −5,045 | 0 |
| Lead excluding all wood | −4,871 | 0 |
| Military exchange | −2,114 | 0 |
| Exchange at relative income after stored wood | −2,635 | 0 |
| Own worker losses at replacement cost | −600 | 0 |
| Workers still alive | −2.6 | 0 |
| Soldiers still alive | −5.1 | 0 |

The largest decline came on 3066. The first factory fell at
minute 127.2. Its replacement started at 127.3 instead of 128.6,
then accepted its first order at 145.8 instead of 159.1. It took
only one order against three by the cutoff. The queue change on
its own left this game unchanged. On 3086, queue rotation alone
reproduced the combined result. The total worker replacement bill
fell 3,450 but the military trade worsened by 13,355.

## Follow-up trials

[Ordering earlier](results/classic_factory_order.csv) on the first
quiet opportunity with twenty troops and a remembered armed building
at a known enemy town moved the factory request from minute 73.7
to 67.1 on 3085 and from 76.2 to 71.3 on 3066. Both were short
of wood. Each build, hire and all 12,650 recorded ticks matched
the control. More raids now fell into the longer waiting interval
on 3085 even though the actual attack schedule was identical.

[Waiting another minute](results/classic_factory_delay.csv) before
using the grid changed the first gun from minute 89.1 to 90.1 on
3085 and from 85.4 to 87.8 on 3063. On 3065 and 3066 the first
receipts did not change. Their replacement factories did. The mean
change in the lead after stored wood was +5,458, the median +954,
with two maps on either side. Without the best case, 3065, the
mean fell to −2,606. Keep the immediate search. Both variants
are off.

For the delayed grid use `delayyard` over `072b251fca`.
For the early request use `townkit` over `5fe4077630`.
The control for both is `fullcorner`. Neither 3085 nor 3066
activated the [new food scout](CLASSIC_FORAGE_SEARCH.md).
Use 3063 High and 3065 Low for the other delay tests.

## Replay

Use the [same frozen simulator](CLASSIC_FRESH_STRATEGY.md#replay),
Classic opponent `a45d2e32fc`, 10,800 seconds and seat one on even
seeds or two on odd seeds. Start with `51bb236cef`. The control
labels reuse the [opening comparisons](CLASSIC_OPENING_STOCK.md#replay).
Use 3061, 3062, 3083, 3085 and 3086 High and 3064, 3066, 3067
and 3073 Low.

* Apply [these patches](../../tools/classic_ai/pilots/campaign)
  to the tested seat. Compare `agequeue`, `shiftcorner` and
  both together (`fullcorner`, commit `072b251fca`) on 3085.
  The patch combination matches the integrated code for all
  12,650 ticks. Run the combined change on the other eight maps.
* On 3085, `siteview` followed by `queueview` records the
  deferral reasons and the sampled order of attempts. Compare
  the observed and plain simulation ticks. Try `wideworks`
  on both the original and `agequeue`. On 3062, 3066 and 3086
  use `queuecheck` over `agequeue` to trace skipped queues.
* Score with [dispatch_panel.py](../../tools/classic_ai/dispatch_panel.py)
  and pass the paired reports to the factory check. It verifies
  construction against an accepted receipt, tracks purchases by
  producer ID and checks the totals against the factory history.
  A train command can pay for only part of the request.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/factory_progress.py" "$runs" factories.csv "$first" "$second"
lua5.4 tools/classic_ai/granary_queue_tests.lua
lua5.4 tools/classic_ai/production_site_tests.lua
```
