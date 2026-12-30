# Give a working woodcutter a destination before stopping work

**Trial closed.** The change eliminated most redundant orders.
Food deposits fell on eighteen of twenty-four maps and the median
town had fewer troops. Keep the [worker count correction](CLASSIC_JOB_HANDOFF.md)
and the current assignment policy.

## What changes

[Releasing a worker's place](CLASSIC_JOB_HANDOFF.md) fixed an error
in the crew count. It left a different problem. If a town wants more
miners than it can safely place, it can stop surplus woodcutters,
fail to place them at any mine, then send them straight back to
their tree. Some get this order every resource review.

At `3daf66ff1f`, [the assignment pass](https://github.com/Protryon/empire_earth_next/blob/3daf66ff1f4e18f75ea350245a77f2adb755b046/data/ai/classic_lua/econ.lua)
keeps surplus cutters gathering until a different job accepts them.
Idle citizens have first choice. The cutters count against the existing
move allowance, and stay out of fallback orders. This applies from
Copper in the Standard land economy. Keep the previous rules for
cutters leaving naval fire, jobs already waiting for space, boats
and water maps. The [tests](https://github.com/Protryon/empire_earth_next/blob/3daf66ff1f4e18f75ea350245a77f2adb755b046/tools/classic_ai/cutter_offer_tests.lua)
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

A further development check, labeled `fallback`, let surplus cutters
take otherwise unused mineral jobs. On 53101–53108, rapid repeats
fell from 1,302 to 125, and food deposits rose 4.9%. At the common
endpoint the army fell by 9.9 units on average and 11 at the
median. Military exchange fell 1,174 on average and 1,183 at the
median. That version did not enter confirmation.

## What the fresh maps showed

All [72 games](results/classic_pace_transfer_games.csv) finished
without script errors or simulator drift. The 48 challengers
[won 18, lost 19 and left 11 open](results/classic_pace_transfer_outcomes.csv).
The two seats together favored the trial on three maps, tied on
seventeen and favored control on four. The win margin was −2.1
percentage points, ranging from −6.5 to +2.2 when omitting any
one map. The weakest six averaged −41.7 points. There is no clear
winner by match result.

The assignment change did what it was designed to do.
[From Copper to the last common sample](results/classic_pace_transfer_stops.csv),
rapid repeats fell from 17,805 to 2,177, or 18.0% to 3.2% of gather
orders. The count fell in 45 of 48 seats and on all 24 maps after
averaging the seats. The longest run fell from 29 to 19. The median
seat's longest run fell from nine to three. Fourth and later repeats
fell from 5,951 to 237. Stops fell from 40,303 to 11,746. A stop
followed immediately by a gather at a different target went from
14,657 to 5,644. That last count cannot tell whether the worker
arrived or delivered.

[Five minutes after the first changed command](results/classic_pace_transfer_windows.csv),
towns averaged 11 extra food, ten fewer metal and 0.4 fewer soldiers.
At twenty minutes the changes were +186 food, −66 metal and −1.4
soldiers. Food improved on 33 seats. Check the later
[town samples](results/classic_pace_transfer_towns.csv) to see where
that gain went.

| Previous vs trial at the same clock | Minute 90, 48 seats | Minute 120, 42 seats |
| --- | ---: | ---: |
| Change in land workers | −3.3 | −2.2 |
| Change in woodcutters | +1.0 | +6.5 |
| Change in plots built | −1.8 | −5.5 |
| Change in plots staffed | −2.5 | −6.4 |
| Change in stored wood | +332 | +1,404 |
| Change in stored food | +589 | −1,054 |
| Change in troops | −3.6 | +1.9 |

Most of the staffing gap at minute 120 came from having fewer
plots. During minutes 90–120, [extra granary requests](results/classic_pace_transfer_fields.csv)
fell from 95 to 66. The decision log cited a lack of spare labor
149 times against 89, with the increase concentrated in seven
seats. This is one possible contributor. A different food balance
also changes whether the town wants a granary. In that table
`orders` counts actual `granary.more` requests, other reasons are
sampled from `demand`, `vacant` and `surplus` sum the reported plots
and spare gatherers across samples, and empty counts are zero.

[At the last common sample](results/classic_pace_transfer_effects.csv)
food deposits fell 9.3%. [Across maps](results/classic_pace_transfer_summary.csv)
the mean change was −8,163, the median −2,517 and the lowest
quarter averaged −39,178. Removing any single map left a mean
loss between 5,643 and 9,987. Metal fell 4.7%. Stock growth absorbed
all of the extra wood. Deposits less growth in stores fell 3.6%.
The town had 7.6% fewer land workers, suffered 4.1% more citizen
deaths and had 4.5% fewer troops. The median map had 15 fewer troops.

[Soldier payments](results/classic_pace_transfer_payments.csv) fell
6.4% and total payments fell 4.4%. [Military losses](results/classic_pace_transfer_forces.csv)
actually cost 48,300 less in aggregate, including 44,210 less at
sea. Losses within 40 tiles while level in age rose by 17,740.
Raw military exchange fell 716 on average and 826 at the median.
Exchange relative to production after stock growth fell 1,773
on average and 1,030 at the median.

Keep searching for a narrower way to avoid restarting work at the
same tree. The transfer policy altered which workers were eligible
for fallback assignments and the town's ability to expand its farms.
A cleaner order stream alone does not justify those costs. The trial
was reverted at `357e0eb872` before integration.
