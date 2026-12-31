# Let a cutter finish a trip until another job is ready

These are experimental builds. The [earlier transfer
study](CLASSIC_CUTTER_TRANSFERS.md) tried the same idle-first idea
at `3daf66ff1f`. Food deposits fell 9.3% across 24 maps and the
army shrank. Check whether a town can still start new granaries
and fill fields as demand changes. The second policy gives a
cutter the first available job even when idle workers could take
it, leaving those workers available for construction.

## Work order

Classic can want another miner or farmer while every remaining
deposit is full or unsafe. Calling an active cutter home to fill
that opening can lead to a second order to gather at the very
same tree. The [single-worker test](CLASSIC_GATHER_RESETS.md)
showed how an extra stop can destroy a haul. Exempting active
cutters from reassignment altogether [cost games](CLASSIC_REASSIGNMENTS.md).

In the [economy](../../data/ai/classic_lua/econ.lua), offer a
productive surplus cutter to an actual vacancy after the idle
workers get first choice. Leave the current job and position
counted at the old site until a new gather order succeeds. A
missing or unsafe job and a rejected order all leave the cutter
at work. Drop that offer at the end of this assignment pass. A
fallback job, boat trip or unfinished field cannot take it.

Use the existing limit on workers changing jobs. Retain wood
demand and one extra cutter. Skip workers already escaping shore
fire. The change starts in Copper for the ordinary land economy.
The assignment tests in `tools/classic_ai/cutter_jobs_tests.lua` on the trial branches
exercise the full pass, including the order receipt and both sites'
worker counts.

## Six selected trials

Compare `2f751e9ad7` with `3e3e92b977` against the same
`5303cb261f` opponent on 56902 P1, 56905 P2, 56907 P2, 56913 P1,
56920 P2 and 56922 P1. These starts were available from the gold
and metal studies. They end at 130 minutes or earlier victory.

In the first twenty minutes after the first change, stops went
from 817 to 166. Stops immediately followed by the same gathering
job went from 364 to 41. Of these, repeats within twelve seconds
without a deposit fell from 222 to 31. These comparisons use the
[accepted order history](../../tools/classic_ai/pilots/recovery/job_reassignments.py).
The engine can pick another tree on its own.

| At the last common sample | Mean change | Median | Pairs higher / lower |
| --- | ---: | ---: | ---: |
| Food | +3,301 | +3,129 | 4 / 2 |
| Wood | −1,585 | −2,027 | 2 / 4 |
| Gold | +1,352 | +1,269 | 5 / 1 |
| Iron | +1,830 | +1,249 | 4 / 2 |
| Deposits less stores | +10,347 | +7,991 | 6 / 0 |
| Workers | +26.8 | +30 | 5 / 1 |
| Army | +6.2 | +14.5 | 5 / 1 |
| Land citizen deaths | −17.7 | −14 | 3 / 3 |
| Military exchange | +5,132 | +5,125 | 6 / 0 |
| Exchange adjusted for income less stores | +7,890 | +6,355 | 6 / 0 |

At 56907 P2 an early loss became an unfinished game. Five pairs
stayed unfinished. At 56920 P2 the army shrank by 61 despite
improved exchange. These examples warrant fresh games.

## Comparison on 57901–57924

Run `071396c2e1` against `e14da131e0` with one reference mirror
and each replacement seat. Play Small Continental, balanced,
Medium, random civilizations, Standard Prehistoric, alternating
pairs of Low and High, through victory or minute 300. Keep the
PGO binary, game data, language and trace selection fixed.

* Confirm that first orders change in Copper or later. At twenty
  minutes after that change compare accepted stop and gather orders,
  repeats to the same site, and repeats without intervening deposits.
  Count all pairs again at their common finish.
* The main strategic measure is deposits less stores at common
  time. Separate each resource, metal and wood retained. Also check
  each town at fixed clocks, progress to Bronze and later ages,
  workers, civilian losses by job, army and raw and adjusted exchange.
* Keep all starts. Compare outcomes through minutes 150, 210 and
  300, map means and medians, uncertainty and the effect of removing
  either extreme. Inspect losses of army or sustained production even
  where other measures improve.

## Does the next job go to a cutter or an idle citizen?

The initial test changes both the stop order and the order in
which workers get a new job. Separate those decisions. In
`30fbfff04d`, offer still working cutters first. They originally
came from the end of the wood list. Skip this group for unfinished
farms, ferries and fallback jobs. Keep active cutters on the wood
list until the game accepts their transfer. Do not increase the
limit on workers changing jobs.

Use the six selected starts above again. Against the original
control, giving cutters first choice reduced rapid unpaid repeats
from 222 to 44 over the first twenty minutes. At equal time, it
improved iron plus gold in all six games and lost fewer citizens in all six. Five pairs finished at the time limit
in both runs. The defeat in the sixth became an unfinished game.

| Cutters first at matched time | Mean against original | Median against original | Mean against idle first | Median against idle first |
| --- | ---: | ---: | ---: | ---: |
| Iron plus gold | +2,907 | +2,876 | −160 | +282 |
| Deposits less stores | +6,195 | +4,750 | −4,856 | −3,130 |
| Workers | +42.5 | +39 | +12.8 | +24 |
| Army | +38.8 | +26.5 | +31.8 | +28.5 |
| Civilian combat deaths | −49.2 | −22 | −38.8 | −43 |
| Military exchange | +4,777 | +4,360 | −69 | +638 |
| Exchange adjusted for income less stores | +7,363 | +5,938 | −303 | +1,796 |

Each column uses the earlier end for the two specific policies.
Both versions that kept people at work reached minute 130 in
all six games. The original control lost 56907 before minute 130.
Compare the two directly instead of subtracting columns with
different endpoints.

Military losses were worth 2,664 less and payments for citizens
fell by 1,425 on average against idle first. Those two numbers
cannot identify purchases made to replace losses. In particular
the opponent also lost 2,733 less in military units, and one
game missed a large age payment. Keep separate measures of
spending, deaths, income, progression and army size.

### Second assignment order on the same 24 maps

Compare `2c16ce2927` to `e14da131e0` using the same specification
and seeds as the idle-first version. We had already seen one whole
map from the first test, 57907, when choosing this comparison.
Report all maps and a sensitivity check leaving 57907 out. Check
that the reference games match before comparing the two assignment
orders directly. Score each against the same original opponent and
then score their difference per seat through the earlier finish.
Use all three versions at a shared time for the spending breakdown.

Compare repeated orders, deposits, gold plus iron, civilian deaths
by job, workers, army, payments and military replacement costs.
Show a version of deposits less stocks that also deducts military
losses and the listed food price of killed land citizens. This
quantity cannot distinguish surviving buildings from ones already
destroyed or include the lost time of workers. Report the underlying
components, the three win horizons, separate means and medians and
sensitivity to individual maps.

## Where the difference comes from in the six selected starts

The first [changed orders](results/classic_pace_cutter_order_first.csv)
removed stops for 14 people. Of those, eight had received their
last order only 10.2 seconds earlier. Only one had last deposited
wood, and one had no previous deposit. In eight cases both versions
sent the same person to the same next job. Over the following twenty
minutes, [these people](results/classic_pace_cutter_order_workers.csv)
delivered 1,403 before and 1,197 with idle workers first. Their
deaths rose from three to five. The town's overall improvement
doesn't come from an immediate gain by those 14 workers.

A control at `03e97b18a5` keeps idle workers first and reintroduces
a stop before a confirmed transfer. The [orders over twenty
minutes](results/classic_pace_cutter_order_repeats.csv) count
every stop followed by the same gathering job. The short subset
has at most twelve seconds between orders and no intervening
deposit.

| Assignment | Stops | Same job | Short subset |
| --- | ---: | ---: | ---: |
| Original | 817 | 364 | 222 |
| Idle first | 166 | 41 | 31 |
| Cutters first | 186 | 65 | 44 |
| Stop before transfer | 252 | 32 | 27 |

The [pairwise comparisons](results/classic_pace_cutter_order_selected.csv)
use the earlier finish of each pair. For the next table, end all
four games at the same sample per start. Subtract military losses
at list price and 50 food per land citizen killed by an enemy
from deposits less stores. This is a rough measure of what
remains after losses. The [spending breakdown](results/classic_pace_cutter_order_spending.csv)
also lists actual payments.

| Mean through shared time | Deposits less stores | Military loss | Citizens killed | After losses | Paid for ages |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 80,228 | 22,249 | 99.5 | 53,004 | 20,344 |
| Idle first | 90,576 | 19,941 | 81.8 | 66,543 | 29,782 |
| Cutters first | 86,423 | 17,705 | 50.3 | 66,201 | 27,054 |
| Stop before transfer | 85,151 | 19,542 | 63.5 | 62,434 | 25,668 |

The mean gap between the two direct transfers shrinks from 4,153
to 342 after losses. Cutters first leads in four of six comparisons
after losses, with a median advantage of 2,892. Both improve on
the original in all six starts. Reintroducing a stop gives the
lowest short-repeat count but lowers military exchange in every
pair against idle first.

[Granary decisions](results/classic_pace_cutter_order_granaries.csv)
are a warning. From minutes 90 to 120 the original made 26 requests,
idle first 20, cutters first five and the stop control ten. A town
already farming enough may need fewer requests. Check actual plots,
staffing and food deposits on the independent panel before deciding.
