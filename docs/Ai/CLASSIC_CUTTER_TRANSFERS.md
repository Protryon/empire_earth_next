# Give a working woodcutter a destination before stopping work

## What changes

[Releasing a worker's place](CLASSIC_JOB_HANDOFF.md) fixed an error
in the crew count. It left a different problem. If a town wants more
miners than it can safely place, it can stop surplus woodcutters,
fail to place them at any mine, then send them straight back to
their tree. Some get this order every resource review.

At `3daf66ff1f`, [the assignment pass](../../data/ai/classic_lua/econ.lua)
keeps surplus cutters gathering until a different job accepts them.
Idle citizens have first choice. The cutters count against the existing
move allowance, and stay out of fallback orders. This applies from
Copper in the Standard land economy. Keep the previous rules for
cutters leaving naval fire, jobs already waiting for space, boats
and water maps. The [tests](../../tools/classic_ai/cutter_offer_tests.lua)
cover a missing destination, an unsafe trip, refusal, actual transfer,
priority for idle workers and the limit on moves.

## Development observations and risks

On 53101–53116, rapid repeats dropped from 3,074 to 299, falling in
all sixteen seats. A rapid repeat is a stop followed by a new
gather order at the same tick for the same target as the worker's
previous order, within twelve seconds and without a delivery between
orders. Fourth and later repeats fell from 998 to 27.

At twenty minutes after the first command change the median town
had 1.5 more land workers and one extra soldier. At the last common
sample through 120 minutes, the mean worker count was up 3.1% and
citizen deaths down 22.4%. However, the mean army was down 21.3%
despite 3.3% higher soldier payments. The median army difference was
−11. Extra wood deliveries averaged 2,736 per seat, of which 2,630
remained in stores. A busy cutter can still be doing the wrong job.

## Fresh test plan

Use the [release protocol](CLASSIC_ROLL_PROTOCOL.md) against
`ab7e1a8b67` on 53901–53924. Use the fixed PGO simulator, Small
Continental, Medium difficulty, Standard rules, random civilizations,
Prehistoric starts, 600 population per player and twelve Low and twelve
High starts. Play the previous version against itself once per map
and replace each seat in turn. Stop on a result or at 300 game
minutes. Keep unfinished games unresolved.

The primary local outcome is the change in rapid repeats from the
first Copper sample through the last common sample. Confirm both
typical and total repeats fall. Check the longest runs, successful
transfers, overall stop counts and repeated orders as a share of
gather orders. Inspect field staffing, metal, food, wood left over
and citizen losses. Check five and twenty minutes from the first
changed order, 90 and 120 minutes from game start and the last common
sample. Preserve the unaltered control for the entire test.

A credible failure is that the cutters stay on wood while missing
a more useful job, or that the different pace of spending exposes
the army. Check numbers and strength in the field, actual payments,
military losses, raw exchange and exchange relative to production
after stock growth. Check stalls and callback failures. Report the
map-level result with mean, median, weaker quarter, effect of
omitting one map and unresolved games. Require an explanation or
further work if the military shortfall repeats. Keep any follow-up
edits separate from the registered test.

## Where the troops went in development

Compare [paid training and the last sample](results/classic_pace_transfer_dev.csv)
and the [first twenty minutes of changed orders](results/classic_pace_transfer_short.csv)
in the development pairs. Keep the earlier [opponent and seat
schedule](CLASSIC_JOB_HANDOFF.md#farm-and-hiring-alternatives).
The control is the corrected crew with hiring reports. The
[order counts](results/classic_pace_transfer_orders.csv) include
each worker once per accepted stop, even on a group order.

The [death records](results/classic_pace_transfer_losses.csv) show
2,963 military deaths in the control and 3,247 in the trial. Deaths
rose on eleven of sixteen maps. Value each lost unit at its listed
replacement cost. Spending on soldiers rose by 11,757 across the
sixteen seats, while military losses rose by 23,215 in list prices.
The former includes paid trainees and actual discounts. The latter
includes losses at sea.

Of the extra loss value, 17,360 came from units other than ships
within 40 tiles of their own town in fights where both players
were in the same age. That cost rose on ten maps. Losses to towers
fell by 2,625 across the panel, with a median increase of 115.
A definitive cause for the difference in fighting remains open.

Distance bands in the file are up to 20, 21–40 and beyond 40 tiles.
The combat log records the last attacker. The two players' ages
are the ages when the loss occurred. A unit counts toward a small
or formed group if it appeared in an assault departure in the last
ten minutes, split at twenty troops. Other units include local
defenders and units on raids without that departure trace. The column
`under20` counts departures and `marched` counts departing troops.

On the [restricted Game 6 start](results/classic_pace_transfer_pressure.csv)
at 150 minutes both versions had 195 land workers. The trial lost
two citizens to opponents against 50, reached Atomic WWI against
Industrial and had 245 military units against 302. Military strength
was 6.67 million against 6.59 million. Only 55 farms were staffed
against 78. Production less growth in stores reached 160,298 against
142,314, despite food collection falling from 77,930 to 63,624.
This is a single three-player replay.
