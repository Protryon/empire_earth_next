# Getting new citizens out of a blocked town

## What went wrong

A town can train into a pocket that the path check says is
connected. On [game eight's map](CLASSIC_GAME_8.md), Red's worker
33555060 appeared at (95, 59) with trees on three sides and its
own town center on the fourth. The worker accepted 228 gather
orders and 15 garrison orders, died at 94:06 and made no delivery.
A change of job was never going to open an exit.

Classic now checks a jobless citizen who is idle on the same tile
on two successive employment scans. It looks for a small enclosure
touching its own working town center or Capitol. The search follows
four edges from each open square and stops after nine squares or
three tiles in either direction. If there is an open route out, the
ordinary job search takes over.

* Give the producer a new rally point on the opposite side once.
  Check the destination and the next tile for dry land, reach and
  known threats. If the order fails the producer remains eligible.
* Have the stranded worker cut a boundary tree, preferring one
  with open land behind it. Let up to three work on the same tree.
  Leave them on the job during routine reassignment, construction
  and garrison recruitment while they are cutting it.
* With no suitable tree, use a bordering mine only if it still needs
  miners. A full six-worker mine keeps its existing crew. Use the
  normal dispatch and gathering checks for both jobs.

This change is in Classic's employment logic. It does not modify
pathfinding, how the simulator creates units, the cost of hiring,
or the permissions for reports and garrison credit.

## Replaying game eight

Use the recorded lobby with Classic in Blue's seat. The opponent
policies have the ordinary permissions. Replay the game-eight AI
`e01b328c62` against that version with just the affected employment,
garrison and resource changes. All 3,012 tick checks, 2,848 command
receipts and 258 samples matched up to the first new orders at
42:47.835. Red changed the town's rally to (95, 62) and sent
33555060 to the tree at (96, 59). The first delivery was at 44:46.
By 112:30 the worker had received four gather orders, no garrison
orders and delivered 540 wood in 36 trips.

| Red through 112:30 | Original | With exits |
| --- | ---: | ---: |
| Citizens receiving at least 20 orders before first delivery | 3 | 0 |
| Orders to those citizens before first delivery | 476 | 0 |
| Citizens in that group with zero deliveries | 1 | 0 |
| Boats receiving at least 20 orders before first delivery | 5 | 0 |
| Orders to those boats before first delivery | 232 | 0 |
| Boats in that group with zero deliveries | 5 | 0 |
| Most orders before first delivery | 243 | 11 |
| All successful gather and garrison assignments | 1,754 | 1,014 |
| All deliveries | 4,859 | 5,618 |
| Total credited | 77,408 | 88,970 |
| Gold and iron credited | 16,123 | 17,147 |

The original eight counted everyone with a gather or garrison
order. Five of them were fishing boats. Their outcomes changed
later in the game. The exit rule only gives jobs to citizens.
Land receipts improved by 11,231 and fishing by 331.

The table cuts receipts off at exactly 6,750,000 ms. The next
half-minute sample is 56 ms later and includes another 15 wood.
At 65 minutes Red had 131 workers on land and 44 military against
110 and 35. At 112:30 it had 106 and **one** against 62 and two.
Both armies were overwhelmed. Another Red town by an iron mine
needed intervention at 113:48 in the same trial. Several workers
there still received repeat orders between trips. Watch their
output as well as the order counts.

### Separating the rally from the cutting

A separate pair used the [paid crew pilot](CLASSIC_MINE_CREWS.md)
with enemy reports enabled and automatic garrison credit off.
Both sides of the comparison could cut a way out and stop retrying
a failed approach to the garrison. Only one could change the town's
rally. The histories matched to 38:01.815. Logging positions and
training at one-second intervals reproduced the uninstrumented
commands, samples and tick checks through minute 65.

The ten hires observed at this town with cutting alone all first
appeared on (95, 59). With the rally change the first worker was
already trapped. The next ten appeared on the far side. By minute
65 the first cohort had delivered 998 resources including 38 metal.
The second had delivered 601 including 361 metal. One died in
combat and two entered the same garrison. Total metal for Red was
5,678 versus 5,915 at 65 and 16,030 versus 16,065 by 112:30.
Keep the difference in cohort size and the small long-run gap
in mind.

[New hires](results/classic_pace_worker_exits_hires.csv) ·
[All three seats](results/classic_pace_worker_exits_game.csv) ·
[Advances](results/classic_pace_worker_exits_ages.csv)

## Seven starts with repeated assignments

Among the first 12 completed mirrors of 59101–59124, take all seven
seats in which a single worker led at least 20 gather or garrison
orders by minute 90 before delivering. This screen used the first
member of a selection. In the following results we count **every**
member of each accepted order, including orders in a group. A
worker whose first delivery falls beyond the cutoff counts as
having made no delivery by then. All seven comparisons run through
105 minutes. Three matched through the cutoff. The original screen
and table include fishing boats.

| Mirror seed and seat | Workers with 20+ orders before first delivery | Assignments to these workers before delivery | Total receipts change | Metal receipts change |
| --- | ---: | ---: | ---: | ---: |
| 59104 P1 | 6 → 1 | 1,929 → 29 | +9,373 | +309 |
| 59106 P2 | 24 → 0 | 4,232 → 0 | +30,723 | +2,906 |
| 59109 P1 | 4 → 1 | 81 → 20 | −3,979 | −608 |
| 59110 P2 | 8 → 0 | 912 → 0 | +15,692 | +2,597 |
| All seven | 75 → 35 | 8,088 → 983 | +51,809 | +5,204 |

Separating land jobs, 70 citizens became 33 with high retry counts.
Their assignments before delivery fell from 7,927 to 883. Five
boats became two. Citizens accounted for 51,800 of the 51,809
additional credits. The [breakdown by worker
kind](results/classic_pace_worker_exits_jobs.csv) reconciles to
every assignment, delivery and receipt in the original tables.

In the group with 20 or more assignments the number making no
delivery fell from four to zero. For **all** workers, assignments
fell from 16,649 to 9,476 while deliveries rose from 36,043 to
39,334. Mean credited resources rose 7,401 per seat, median zero.
Mean metal rose 743, median zero. At the last common population
sample the mean army change was +6.4, median zero. Own civilian
deaths through the cutoff fell by 11 overall, including **13 extra**
on 59110. This sample deliberately includes unusual failures.

* On 59104 one worker had 524 orders and no deliveries on a sliver
  of shore between water, the town center and an iron deposit.
  The rally moved first. When a job opened on the bordering iron,
  the worker took it. The same citizen made 32 deliveries worth 608
  iron on 29 assignments.
* On 59106 a row of trees blocked a larger area behind the mine.
  The first trapped worker's 299 orders fell to five and three
  deliveries became 44. The first deposit moved from minute 98 to
  minute 31.
* On 59109 the first rally order preceded the first assignment to
  the worker that triggered the screen. No matching post-change
  worker is assumed. On 59110 the matched worker earned **less**
  by minute 105 even though the side earned more.

[Screen](results/classic_pace_worker_exits_selection.csv) ·
[Individuals](results/classic_pace_worker_exits_detail.csv) ·
[All workers per seat](results/classic_pace_worker_exits_sides.csv)

The side table uses the common population sample at `ms` for
staffing, stock and army. The delivery and assignment columns use
individual receipts up to `end`. Group membership is checked against
the order receipt. A citizen consumed by a promotion is counted
separately from a combat death. To inspect a Prehistoric start
recorded with `EE_AI_EXP=deposits`, run

```sh
python3 tools/classic_ai/pilots/recovery/worker_retries.py --player 2 --minutes 105 game.log
```

The report's `kind` separates citizens from fishing boats.
A class on a deposit, a death record or a specific boat or cutter
trace can identify a worker. Garrison jobs also identify a citizen.
Where a gather order shares a target with a known fishing boat but
lacks a direct identification, it is marked `fish_order`.
Unidentified workers remain `unknown`. Keep these rows when
reconstructing totals.

The selected trials compare `d07deaa3c7` against the prior policy
from the range study. Its Classic scripts match `973d991d80`.
Check the first exit time against the previous commands and
samples before comparing individual workers.

## Check on unselected maps

Run Classic against itself from Prehistoric on fresh seeds
59301–59324. Freeze `973d991d80` against `d07deaa3c7` with the
ordinary permissions in both seats. Play one unchanged mirror
and change each seat separately. Use the same PGO simulator,
start files and 300 minute cap as the [range queue test](CLASSIC_RANGE_QUEUES.md).

* At the earlier of minute 105 and each pair's common end, count
  workers receiving at least twenty accepted gather or garrison
  orders before their first delivery. Include those never delivering.
  Report the number of such workers, assignments to them before
  delivery, their worst individual count and how many never deliver.
  Include every seat, even when the rule never fires.
* Find the first rally or exit order. Check the previous commands,
  compare credited resources for the worker already present, then
  check all workers to catch a transfer of the problem. Track the
  number of metal miners and the total metal actually deposited.
* At the common end, compare resources used, army, both measures
  of military exchange, civilian deaths and outcomes at 150, 210
  and 300 minutes. Show map means and medians, with both seats
  counted together. Large late swings merit inspection even when
  they trace to a single order.

Repeated orders are a screen. Short jobs, recalls, worker deaths
and garrison entries can all interrupt a productive trip. The
specific failure here requires the extra position and terrain checks.

## Results on 59301–59324

All 72 games completed the protocol. With the original opponent
fixed, compare each changed seat to the same seat in the mirror.
The table counts workers through minute 105 or the earlier end.
One map ended sooner. Fourteen of the 48 seats had a changed
order by this point.

| Both seats from all 24 maps | Original | Exit handling |
| --- | ---: | ---: |
| Workers with 20+ orders before a first delivery | 54 | 40 |
| Of these, confirmed citizens / boats / unknown | 37 / 4 / 13 | 25 / 5 / 10 |
| Still no delivery by the cutoff | 32 | 17 |
| Of these, confirmed citizens | 18 | 6 |
| Orders before first delivery for the 20+ group | 5,193 | 1,320 |
| Highest count for one worker | 445 | 62 |
| All gather and garrison assignments | 60,152 | 55,880 |
| All deliveries | 244,942 | 246,206 |
| Credited resources | 3,956,447 | 3,976,701 |
| Credited gold and iron | 967,385 | 971,224 |
| Metal miners at the common sample | 1,695 | 1,714 |
| Civilian combat deaths | 2,201 | 1,966 |

Two starts account for the entire change in the 20+ group. P1 on
59301 dropped from five workers to zero. P1 on 59303 dropped from
ten to one. That last worker was a fishing boat. The median change
in this count across maps is zero. The mean resource gain per seat is
422, with eight maps higher and three lower. The other 13 tied.

In nine seats, an identified worker received the first exit order.
The same 13 workers on the two sides made 281 versus 347 deliveries
and earned 4,343 versus 5,385. Eight earned more, five less.
They got 822 versus 178 gather and garrison orders. The other five
first interventions changed a rally without naming a worker.
Do not match subsequent hires by ID after the games split.

### What happened after the first order

By game end 35 seats had a different order. All 377,873 command
and sample records before those interventions matched their
corresponding mirror. Twenty starts first moved only the rally,
ten changed the rally and gave a worker an exit job, and five
gave just the job. Count only workers known at that first event.
The following windows start at that moment in each game. They
include late attacks after minute 105, so they answer a different
question from the table above.

| First intervention | First two minutes | First ten minutes | First twenty minutes |
| --- | ---: | ---: | ---: |
| Complete pairs | 35 | 35 | 33 |
| Identified workers making a delivery | 4 → 11 | 13 → 17 | 13 → 16 |
| Resources they credited | 60 → 188 | 776 → 1,313 | 1,618 → 2,438 |
| Their combat deaths | 2 → 3 | 8 → 7 | 6 → 6 |
| Civilian combat deaths within 12 tiles | 50 → 48 | 272 → 333 | 460 → 480 |
| All civilian combat deaths | 136 → 122 | 637 → 725 | 1,158 → 1,133 |

Two raids accounted for more than the 61 additional nearby deaths
at ten minutes. At **59308 P1**, deaths near the exit rose from
three to 43. Of the 43, only four had received an exit job,
34 made deliveries after the intervention and 41 had no friendly
soldier recorded when they died. Vikings killed 25. This game
also had the [tree that stayed untouched](CLASSIC_STALLED_CUTTERS.md).
The frozen panel predates that fix.

At **59311 P1**, local losses rose from 30 to 60. Three were
assigned exit jobs. They received 31 such orders between them.
38 of the 60 died idle and 25 had yet to deliver. A recent gather
order was the last recorded worker command in three of the 60
cases, counting orders within thirty seconds. Neither raid shows
that the first cutters themselves explain the loss of the workforce.
Watch the army's ability to protect the crew, lost production and
the availability of safe jobs as separate problems.

### Later results

| Current against previous | Wins | Losses | Open | Maps ahead / tied / behind |
| --- | ---: | ---: | ---: | ---: |
| Minute 150 | 10 | 8 | 30 | 2 / 22 / 0 |
| Minute 210 | 15 | 15 | 18 | 2 / 20 / 2 |
| Minute 300 | 20 | 21 | 7 | 0 / 23 / 1 |

Only 59318 P2 changed final category, from a win to unfinished.
The two-sided sign test has one non-tie. The effect of clearing
exits on the chance of winning remains uncertain.

| Change at the last common sample, averaged within map | Mean | Median |
| --- | ---: | ---: |
| Land workers | −1.3 | −0.5 |
| Army | +1.4 | 0 |
| Gold and iron | +558 | +24 |
| Deposits used | +2,410 | +680 |
| Wood put into stock | −268 | −70 |
| Civilian combat deaths | +9.0 | +2.2 |
| Military exchange | +116 | −135 |
| Exchange relative to production less stock growth | +338 | −491 |

Keep the worker fix. It specifically improved the two severe
blockages and reduced the number of repeated orders. Losses later
in the games deserve their own check. In particular, there were
231 extra civilian losses on 59323 P2, whose first changed order
came after minute 191. The release comparison includes the later
woodcutting and Copper changes.

[All jobs](results/classic_pace_passage_jobs.csv) ·
[Worker categories](results/classic_pace_passage_types.csv) ·
[Named workers](results/classic_pace_passage_members.csv) ·
[First decisions](results/classic_pace_passage_first.csv) ·
[Nearby deaths](results/classic_pace_passage_risk.csv) ·
[Games](results/classic_pace_passage_games.csv) ·
[Paired samples](results/classic_pace_passage_effects.csv) ·
[Map changes](results/classic_pace_passage_summary.csv) ·
[Outcomes](results/classic_pace_passage_outcomes.csv)
