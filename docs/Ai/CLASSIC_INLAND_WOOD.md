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
