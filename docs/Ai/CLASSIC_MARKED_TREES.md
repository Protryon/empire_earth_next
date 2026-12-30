# Stop sending citizens back to a tree after two deaths

The first job search already tries another stand after a pair of
woodcutters dies. When it cannot find a safe local stand, it can fall
back to the original tree. [Fire from a ship](CLASSIC_INLAND_WOOD.md)
already has its own response. Check what happens when land units
are killing workers and the town has wood to spare.

## What happens after the order

Take the [48 earlier replays](CLASSIC_TRAINING_FORECAST.md). Match
a `cutters.offer` with no alternative to the actual gather command for
that worker and tree. Keep the first such trip per worker, where the
last regular sample has at least 1,250 wood and there are two full
minutes left. The sample can precede the command by 30 seconds.

The [689 workers](results/classic_pace_tree_survey.csv) came from
18 seats. Within two minutes 280 died to the other player and 236
of those still had a wood task. Only 66 delivered any wood before
their next different order or the end of the two minutes. All their
wood deliveries together were worth 1,065. A delivery can include a
load carried from a previous tree. Deaths include a worker who
changed tasks. Keep the two measures separate.

## What to try

At `4a9f883cf4` keep the existing warning after two losses at a
tree within 90 seconds. It lasts two minutes. Try the usual nearby
replacement first. If that fails in a land economy with at least
1,250 wood and more than the personality's surplus, look up to 60
tiles from town, more than 16 from the marked tree and within 18
of a usable drop. Keep the reachability and travel checks. Skip the
job when the wider search also fails. The same worker can take
a different job. Neither a single death nor a shortage of wood
triggers this new restriction. The [tests](../../tools/classic_ai/coast_tests.lua)
also cover the naval case.

Use four [selected replays](results/classic_pace_tree_selected.csv)
with many of those returns. At the first change of command take the
[exact same workers](results/classic_pace_tree_selected_workers.csv)
in both games. Include all original fallbacks to marked trees on
that tick with an accepted gather command. Follow the workers through
later job changes. The first order column can include a stop before
the next gather command.

| Within the next | Deaths, original | Deaths, wider search | Wood, original | Wood, wider search | All deliveries, original | All deliveries, wider search |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Two minutes | 6 | 3 | 30 | 45 | 30 | 45 |
| Ten minutes | 8 | 4 | 165 | 375 | 241 | 620 |

There were ten workers in all, six from 54001. That loss became
an open game. The other three games hit the limit with either rule.
At the common sample two towns had more citizen deaths and two
had fewer. Production after changes in stock ranged from a loss of
27,397 on 54004 to a gain of 22,775 on 54001. The [resource
manager](../../data/ai/classic_lua/resource.lua) reports only one
`cutters.raid` per tree per step. Counts of diagnostic lines cannot
measure the number of workers saved.

## Independent comparison

Freeze the wider search on `9bd3b9ebf7` and play 54701–54724.
Use the [release comparison](CLASSIC_ROLL_PROTOCOL.md), the same
PGO simulator, Standard, Medium, Small Continental, Prehistoric
start, 600 population, random civilizations and twelve Low and
twelve High starts. Use a Classic mirror and change each seat in
turn. Keep the 300-minute limit. Check the same ten-minute worker
outcome and report the number of contributors. Count completed
windows separately. Measure town deaths, production after stock,
both forms of military exchange and the per-map margin. Keep the
full comparison separate from the four selected games.

## What happened on the fresh maps

The wider search changed 15 of 48 seats across 13 maps. Follow the
[same 31 workers](results/classic_pace_tree_workers.csv) ordered to
a marked tree at the first changed command. All have two minutes
of observation and 30 have ten. A death counts regardless of the
worker's task when hit. Do not label an incomplete window a survival.

| Window | Workers | Deaths before → after | Wood before → after | All deliveries before → after |
| --- | ---: | ---: | ---: | ---: |
| Two minutes | 31 | 13 → 7 | 105 → 75 | 105 → 75 |
| Ten minutes | 30 | 24 → 19 | 646 → 300 | 807 → 611 |

Four maps saved workers and one lost more during the first two
minutes. By ten minutes, 54719 accounted for four of the five net
saves. Deliveries increased on six maps and fell on three, including
a loss of 356 on 54705. In the earlier four-game sample the workers
produced more as well as dying less. Only the survival result held.

Across all 24 maps the [outcome margin](results/classic_pace_tree_outcomes.csv)
was unchanged on every map at all three horizons. There were 18 wins,
18 losses and 12 unfinished games at the limit. Mean changes per seat
at a common time were 1.5 fewer citizen deaths, 2.25 fewer workers,
724 less spent, 846 worse raw military exchange and 1,143 worse
exchange adjusted for production after allowing for stored wood.
All five median map changes were zero. See the
[summary](results/classic_pace_tree_summary.csv),
[seat measures](results/classic_pace_tree_effects.csv) and
[games](results/classic_pace_tree_games.csv).

Keep this version experimental. Getting off a dangerous tree helped
in the immediate fight. The next test should track whether the
worker reaches a safe, productive job, especially when there is
already enough wood. Repeating the same search farther from home
leaves most of the exposed group dead within ten minutes.
