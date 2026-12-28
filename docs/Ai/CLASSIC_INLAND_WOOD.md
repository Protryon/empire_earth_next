# Moving cutters away from a warship

A worker at a threatened tree can go straight to another tree.
First check that the ship could kill a cutter with one shot and
that the [local withdrawal rule](CLASSIC_SHORE_WATCH.md) has
found a route home. Try the new tree for each member of that
crew. Give anyone left a single move order home. The rest of
the economy can still put that worker on another job.

## Measuring the original crew

The [crew reader](../../tools/classic_ai/pilots/recovery/inland_cutters.py)
matches each new job to an accepted gather order for that worker
and tree on that tick. For a partial move it matches the remainder
to a separate accepted order home. Check simulation ticks up to the
first different assignment and compare the **same worker IDs**.
A first wood deposit may be carried cargo. The second deposit is
better evidence that the worker kept cutting. Count off-map
removals separately from deaths.

The [first trials](results/classic_inland_trials.csv) use nine
starts with a coastal alarm on the earlier lethal-shot rule
(`quayhit`). Only some found new jobs. Read each line as a
[paired comparison](results/classic_inland_crews.csv) of the
people in the first affected group on those starts. The two
numbers show returning home followed by going inland. Each
observation covers ten minutes of play.

| Search | Games | Workers | Deaths | Repeated wood deliveries, people | Wood | Other deposits |
| --- | ---: | ---: | --- | --- | --- | --- |
| [Another stand](../../tools/classic_ai/pilots/campaign/woodturn.patch) | 8 | 25 | 8 and 5 | 13 and 23 | 634 and 1,170 | 216 and 108 |
| [Closer to town](../../tools/classic_ai/pilots/campaign/woodcore.patch) | 7 | 22 | 4 and 10 | 12 and 15 | 578 and 995 | 266 and 105 |
| [Short walks and hauls](../../tools/classic_ai/pilots/campaign/woodroute.patch) | 7 | 22 | 4 and 4 | 12 and 15 | 578 and 1,125 | 266 and 266 |
| [Wait before redirecting again](../../tools/classic_ai/pilots/campaign/woodonce.patch) | 8 | 25 | 8 and 6 | 13 and 20 | 634 and 930 | 216 and 222 |
| [Outside coastal range](../../tools/classic_ai/pilots/campaign/wooddry.patch) | 4 | 13 | 3 and 8 | 9 and 8 | 424 and 375 | 0 and 0 |
| [Coastal range plus a shorter haul](../../tools/classic_ai/pilots/campaign/woodbank.patch) | 6 | 15 | 1 and 5 | 10 and 8 | 480 and 495 | 197 and 201 |
| [Inside the core](../../tools/classic_ai/pilots/campaign/woodgrove.patch) | 3 | 12 | 2 and 2 | 6 and 5 | 278 and 326 | 95 and 181 |

## Later alarms and new danger

The workers exposed to later alarms can differ between games.
For a separate check follow each person from their first alarm
for three full minutes. Count each person once. The control had
seven deaths among 87 observed workers. Another stand had 17
among 101. Ranking by the walk and haul had 17 among 126 and
raised the total alarm count from 29 to 52. Of 87 people sent
directly to trees on their first alarm, 24 received a different
gather order within 30 seconds.

The short move into the core kept the trip to 20 tiles, required
a working drop site within eight tiles, checked for nearby armed
enemies and sought a tree farther from the known shore on the
same sea. It preserved a margin beyond the ship's current range.
Fifteen people went to new trees. None received another gathering
destination within 30 seconds. Six of the 96 people followed
after any move died. Across these nine starts the [naval
contact totals](results/classic_inland_contacts.csv) stayed at
33 woodcutters killed by ships. Use [the order time](results/classic_inland_orders.csv)
to follow the rest of the game, including casualties outside the
crew.

## Should a lone worker stay put?

On [five starts](results/classic_shore_pairs.csv) where the
usual rule had recalled someone alone, require
[at least two cutters](../../tools/classic_ai/pilots/campaign/quaypair.patch)
before recalling anyone. Compare against the original policy
without a watch. The [first crews](results/classic_shore_pairs_crews.csv)
lost four instead of eight in five minutes. All games still
timed out. The usual watch made 20 moves involving 54 worker
orders on these starts. Requiring a pair raised these counts to
26 and 95. Removing small orders can change who faces the next
volley. See the [fighting](results/classic_shore_pairs_orders.csv)
and [ship contacts](results/classic_shore_pairs_contacts.csv).

## Reproduce

Use the opponents and seats in [the shoreline study](CLASSIC_SHORE_WATCH.md).
Apply each trial to `quayhit`, except that `woodonce` follows
`woodturn` and `wooddry` follows both. Compare `quaypair`
against `nearhull` or `hullswap` on the indicated seat.
Pass the runs directory, output file and paired scores to
`inland_cutters.py` for the direct moves or `cutter_cover.py`
for the minimum crew trial. Split repeated starts by policy.
Use `shore_contacts.py` and `defense_reach.py` for both.
The campaign scripts are in [pilots/recovery](../../tools/classic_ai/pilots/recovery).

## Adding standing archers to the control

Use the nine starts with accepted recalls among the 32 games
on [the combined bow line](CLASSIC_BOW_LINE.md). These are
selected cases with an opportunity to intervene. The opponents
and seats are fixed within each pair. Earlier battles have
changed where the crews and enemy troops are, so these are
different comparisons from the earlier nine.

[The same people](results/classic_inland_bow_crews.csv) over
the first ten minutes of each intervention give these totals.
With the strict coastal test, two of the 22 still received
orders home when the new stand filled or no order was available.

| Rule | Workers | Deaths | At least two wood deposits | Wood | Other deposits |
| --- | ---: | --- | --- | --- | --- |
| [Beyond coastal range](../../tools/classic_ai/pilots/campaign/archdry.patch) | 22 | 10 and 4 | 2 and 11 | 90 and 630 | 576 and 396 |
| [One inland group per three minutes](../../tools/classic_ai/pilots/campaign/archspace.patch) | 22 | 10 and 5 | 2 and 10 | 90 and 570 | 576 and 434 |
| [Short move into the core](../../tools/classic_ai/pilots/campaign/archgrove.patch) | 6 | 3 and 2 | 0 and 4 | 15 and 225 | 294 and 75 |

Longer trips changed eight games. Of 94 cutters sent directly
to a new tree on their own first alarm with a full three minutes
to follow, 13 got a different gathering target within 30 seconds.
By the end of that window, three had delivered food, two iron
and one gold after the change. Seven delivered nothing. Across all
workers followed after their first alarm, deaths rose from six
among 129 to 13 among 123. Seven of the latter deaths came on
3882, where land forces reached other groups of workers.

### The rest of the town

The [wider fighting](results/classic_inland_bow_orders.csv)
starts at the first change on each map. Counts through ten minutes
sum the complete windows, with controls first. Means use all
[nine pairs](results/classic_inland_bow.csv) at their last common
sample. Ship kills of cutters come from the [contact report](results/classic_inland_bow_contacts.csv).

| Rule | Civilian deaths in ten minutes | Military exchange in ten minutes | Cutters killed by ships over the game | Mean workers left, change | Mean lead change excluding wood |
| --- | --- | --- | --- | ---: | ---: |
| Beyond coastal range | 194 and 249 | −8,755 and +1,580 | 63 and 71 | −19.2 | −5,018 |
| Space out moves | 194 and 265 | −8,755 and −3,245 | 63 and 72 | −12.0 | −7,090 |
| Move into the core | 18 and 39 | +725 and +2,340 | 63 and 63 | −0.8 | +240 |

The short route only changed three games. It avoided the large
loss on 3923. In the spaced version of the long route a land
attack killed 21 other cutters in the first five minutes on that
map. Other jobs were also exposed. On 3920, for example, 24
farmers and 12 iron workers died in the same interval.

### Who came to replace a crew?

For three minutes after an alarm, remember the firing position
of the last ship. If the next tree is still covered, try a
different stand or skip the extra trip. Keep the usual job
count and allow a new assignment if the stock or the number of
cutters falls short. A [separate reader](../../tools/classic_ai/pilots/recovery/shore_refills.py)
matches the first warning to workers who received accepted
orders to that tree in the control. Count how long each person
remained on the map, including idle time. The [worker report](results/classic_inland_replacements.csv)
keeps on-map deaths and garrison removals separate. A warning
logs a search. The number of workers ordered to the tree can
be much smaller.

On 3877, four workers sent back to tree 609 died to the same
Imperial Battleship in under 20 seconds. With the pause on top of
the spaced rule, none went straight back. All four got orders
to tree 706 about 21 seconds later. They delivered 180 wood
before land units killed them between 408 and 422 seconds after
the first warning. The four had 1,661 seconds on the map instead
of 56 seconds in that ten-minute window.

Another 19 workers received orders to tree 609 during the same
window. Eleven delivered wood and 14 were killed by Grenadiers.
Two workers sent directly to an inland tree later died to a
different ship. One got the order at (55,35), made three wood
deposits and died at (71,33). The safety of the tree does not
establish that the worker's whole route stays safe.

Use [four starts](results/classic_inland_guards.csv) with
repeated alarms. Compare each pause with its own direct orders
without the pause. All games timed out. Below are means over
four for the last common sample and total
[ship kills of cutters](results/classic_inland_guard_contacts.csv).

| Candidate | Ship kills | Workers | Civilian deaths | Raw exchange | Adjusted exchange less stored wood | Lead excluding wood |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Spaced with pause](../../tools/classic_ai/pilots/campaign/archrest.patch) | 59 and 36 | +14.8 | −18.0 | +1,005 | +923 | +1,325 |
| [Short with pause](../../tools/classic_ai/pilots/campaign/archsafe.patch) | 53 and 42 | −19.5 | +15.0 | +1,744 | +1,955 | +2,378 |
| [Short and check every coast](../../tools/classic_ai/pilots/campaign/groveall.patch) | 53 and 42 | −19.5 | +15.0 | +1,744 | +1,955 | +2,378 |
| [Spaced and check every coast](../../tools/classic_ai/pilots/campaign/archall.patch) | 59 and 36 | +9.5 | −10.8 | +2,888 | +2,591 | +2,273 |

Checking every known coastline gave the same ticks on the four
short routes. On the longer routes the check could already change
the crew before the first blocked replacement. Omit that combined
variant from the paired worker report. Keep the [town-wide
windows](results/classic_inland_guard_orders.csv) for all four
rules. In the first ten minutes the spaced pause cost 39 lives
across three changed games. The same pause with a shorter trip
saved 35 across three changed games. Longer results reverse
both comparisons.

### Reproduce the later comparisons

Apply `archdry` or `archgrove` separately to `4140d84d2d`.
The longer chain adds `archspace`, then `archrest`, then
`archall`. The short chain adds `archsafe` then `groveall`.
Use the policies, opponent schedules and seats in the paired
files. Each return game uses the opposite seat. Run the reader
on the comparison before joining policy tables. The short rule
logs one warning per tree per update while the longer rule logs
each search.
