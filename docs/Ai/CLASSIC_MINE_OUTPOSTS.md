# Should a remote mine get guards or a withdrawal order?

A mine guard used five healthy soldiers. In most of the matched
games those same soldiers would have left on a raid. Withdrawing
the workers saved more lives at the mine, but much of their new
work went into surplus wood. Neither broad intervention earned
a place in the default strategy.

## Choosing the games

Start with the [64-game survey](CLASSIC_MINE_REPLACEMENTS.md).
Count deaths attributed to mining after Stone more than 25 tiles
from town, with zero guards within ten tiles and an army of at
least 18. The first four seeds below had the most such deaths.
The next four include one of the ties at six. This is a deliberately
difficult sample with unequal exposure in the original survey.

| Seed | 3600 | 3607 | 3656 | 3649 | 3651 | 3663 | 3596 | 3595 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Prior deaths | 33 | 23 | 12 | 10 | 9 | 9 | 7 | 6 |
| Resources | High | High | High | Low | Low | Low | High | High |

Replay both sides from Prehistoric for up to three hours with the
Classic scripts at `4c400bc082` and the same profile-guided Rust
simulator throughout. Keep the opponent fixed. Change seat one on
even seeds and seat two on odd seeds. Both use normal visibility.
The [paired scores](results/classic_mine_outposts.csv) use the
earlier complete sample when a game ends early. Each side's result
comes from its own finish. Timeouts count separately.

## What the guard displaced

After the strategy layer assigns the town's forces, detach five
healthy soldiers near home if at least eleven stay and the army
has 24 or more. Use a mine 16–36 tiles from town with at least
four actual workers, few defenders and no nearby threat. Stand
slightly on the home side. Return on a separate alarm, superior
enemy numbers or loss of the crew. Review the post after six
minutes.

Seven games sent a guard. One sent its first at minute 179, leaving
six complete ten-minute comparisons. The [first deployments](results/classic_mine_guard_duty.csv)
track the same 30 soldier IDs and the first guarded site. A later
upgrade with a different ID falls outside this count. A soldier
can appear in several rows of the following table.

| Following ten minutes | Ordinary assignments | Guard |
| --- | ---: | ---: |
| Soldiers on a new raid roster | 25 | 17 |
| Soldiers who scored a hit | 19 | 12 |
| Soldiers lost | 4 | 0 |
| Miners killed at this site | 6 | 6 |
| Town civilian combat deaths | 25 | 22 |
| Military exchange | −1,730 | −605 |
| Lead excluding wood | +10,239 | +12,290 |

On 3607 the five guards reached the post. They withdrew at
3,640.58 seconds as the enemy force grew. The first miner at that
site died about 78 seconds later than in the control. Both towns
lost six miners at that site within five minutes of dispatch.

Civilian deaths at the common sample fell on six maps and were
unchanged on two. Two of three wins became timeouts. The mean
gain in lead excluding wood was 2,492 and the median was 10.
Without the large gain on 3649 the mean was −2,782. More surviving
soldiers can mean fewer fights.

## Withdrawing the exposed workers

Starting in Copper, consider an outlying metal patch with at least
three assigned workers within six tiles. Require four visible land
attackers within eleven tiles, one within eight, fewer than three
local guards and more than twice as many attackers as guards.
Check each worker's route for reachability, tower fire and visible
attackers. Send up to six home and mark the site dangerous. A
worker with no clear route keeps its orders.

The [first withdrawals](results/classic_mine_evacuations.csv)
compare the **same workers** from the moment of the first accepted
move. The command, destination and ordered roster must agree with
the log. For a single worker the command contains its ID. Multiple
workers need a matching members record. Each pair must agree on
all recorded ticks before the intervention, or throughout if it
never happens. Count later deliveries under any job. Some were
already carrying resources when the raid began.

| First ten minutes on eight maps | Stay on current orders | Send home |
| --- | ---: | ---: |
| Original workers dead out of 34 | 22 | 5 |
| Original workers making a delivery | 26 | 31 |
| Same metal delivered by those workers | 995 | 114 |
| All their deliveries excluding wood | 1,025 | 609 |
| Town civilian combat deaths | 71 | 40 |
| Town gold | 10,947 | 9,272 |
| Town iron | 10,197 | 10,043 |
| Town wood | 21,421 | 23,384 |
| Wood paid for orders | 18,403 | 18,533 |
| Lead excluding wood | +13,756 | +10,342 |

Deliveries cover the exact window. Spending uses whole billing
periods with their endpoints in the table. On 3663 the six rescued
miners all delivered wood. Town payments for wood rose by 415.
On 3607 the town collected 885 more wood but paid 30 less.
Reporting the deliveries alone hides that difference.

The shorter withdrawal aimed up to eleven tiles along the longer
axis toward town. It changed three of the first four games. On
3607 it saved the same six miners. Two of them delivered something
other than wood within ten minutes. All six did so when sent home.

## When another force is close

The observation-only `minerisk` replay matched every recorded
tick on all eight maps. On 3600 the five attackers never came
within the workers' estimated danger ranges while a safe exit was
available. Nine healthy soldiers stood within sixteen tiles,
none within ten. Over ten minutes all five workers survived in
the control and delivered 405 gold. Sending them away cost one
life and left just 15 in deliveries excluding wood.


The [next 28 pairs](results/classic_mine_rescue_scores.csv)
separate the size of the retreat, closing the site and waiting
for actual contact. [Crew outcomes](results/classic_mine_rescues.csv)
use the same move checks as above. Different triggers can select
different workers and different times. Compare each to its own
control.

* `coverminers` skips retreat when soldiers within sixteen tiles
  match the attackers. It avoided the false alarm on 3600 and held
  the win on 3596. It won four games against three. Civilian deaths
  still rose 25.8 on average, with a median reduction of 0.5.
  Mean lead excluding wood fell 14,679, median 5,549.
* `firmminers` also requires three clear routes. In four games
  (3656, 3595, 3663, 3607) 20 selected workers died in the
  control against four in the trial. Dropping the extra danger
  zone in `noblock` produced identical simulation ticks to
  `firmminers`. Existing danger and enemy checks still applied.
* `mineconvoy` sent eight surplus troops to the midpoint of a
  retreat in one of the four games. On 3607 they reached the post
  and left with all eight. The first withdrawal still saved the
  same six workers. The win became a timeout.

## Wait until an assigned miner is hit

`hitcrew` reviews the strategy layer's existing combat reports
instead of polling three seconds apart. An assigned worker must
have been hit or killed near the patch. Keep the sixteen-tile
defender check and require safe routes for at least two workers.
Ordinary alarms handle the site.

| Ten minutes from the first order on seven maps | Control | On hit |
| --- | ---: | ---: |
| Original crew dead out of 27 | 27 | 15 |
| Original crew making a delivery | 5 | 13 |
| Their deliveries excluding wood | 65 | 149 |
| Town civilian combat deaths | 102 | 47 |
| Town gold and iron | 17,576 | 17,628 |
| Wood paid for orders | 15,192 | 15,696 |
| Lead excluding wood | +19,064 | +19,641 |

At twenty minutes the original workers delivered 65 versus 550
excluding wood. The gap in town civilian deaths narrowed to
106 versus 79. The two eight-game runs each had three wins
and five timeouts. 3649 became a win and 3607 a timeout.

| Full-game effect across eight maps | Mean | Median |
| --- | ---: | ---: |
| Civilian combat deaths | +8.6 | −3 |
| Workers | −1.4 | −4.5 |
| Army | −0.4 | −1.5 |
| Military exchange | +689 | −128 |
| Exchange relative to production after wood storage | −25 | −526 |
| Lead after wood storage | −112 | +97 |
| Lead excluding wood | −120 | −1,063 |

The civilian mean is sensitive to 3595. Set aside its 89 extra
deaths and the mean falls to −2.9. Keep the outlier in the
reported score. At the first withdrawal on that map the crew
lost four of five workers and the town lost six civilians versus
eleven in the control within ten minutes. The later reversal
merits a separate investigation.

## Reproducing the tests

Use the [campaign patches](../../tools/classic_ai/pilots/campaign)
in order from the listed parent. Start from the Classic files at
`4c400bc082`. Keep the same [PGO engine](CLASSIC_GUIDED_BUILDS.md)
with death positions, Continental map, balanced Classic players,
normal visibility, deposits and spending logs, checkpoint records
and 10,800-second cap. Use the roles and stocks above. Use
`dispatch_panel.py` for the common sample, then
[stone_profile.py](../../tools/classic_ai/pilots/recovery/stone_profile.py)
to combine the paired scores.

| Parent | Next patches, each applied separately |
| --- | --- |
| Original | `watchmines`, `pullminers` |
| `pullminers` | `nearminers`, `minerisk`, `coverminers` |
| `coverminers` | `firmminers` |
| `firmminers` | `noblock`, `mineconvoy` |
| `noblock` | `hitcrew` |

Use [mine_posts.py](../../tools/classic_ai/pilots/recovery/mine_posts.py)
for `watchmines` and [mine_returns.py](../../tools/classic_ai/pilots/recovery/mine_returns.py)
for worker interventions. Each accepts the run root, a new output
CSV and one or more paired dispatch score files. Blank windows
had insufficient observation time or no intervention. A zero
is an observed outcome.


## Matched test on the four new withdrawals

On the independent 3664–3679 panel, the order fired in 3664,
3674, 3676 and 3677. In the first ten minutes the 11 selected
workers lost ten lives versus five and delivered 75 versus 211
outside wood. All four games finished with fewer workers and a
lower lead outside wood. 3664 lost despite saving both workers.

To separate the order from later events, replay **all four** with
one and four extra draws for the tested seat in both branches at
the start of the same `militia.flee` callback. Use the original
occupation, stocks and opponent. Freeze the order. Compare the
same IDs at ten and twenty minutes, tracking deliveries, metal,
civilian combat deaths, military exchange, enemy production and
net excluding all wood. Extend to forty minutes to locate any
reversal. A repeatable loss of military pressure or town income
would warrant a narrower rule even if fewer miners die.
Keep zero, one and four draws separate, then average by map.
These conditional trials answer what happens at those four decisions.

### The miners survive but the whole town still struggles

The [untouched sixteen](results/classic_mine_hit_panel.csv) had one
win in either branch, six losses becoming seven and nine timeouts
becoming eight. Twelve entire games matched. The mean change in the
lead excluding all wood was −5,691, the median zero. Across the four
decisions, early gold went from 4,235 to 4,264 and iron from 3,300
to 3,659. The same ten minutes saw 68 civilian combat deaths become
60, but military exchange fell from +640 to −1,175.

[Matched results](results/classic_mine_perturbations.csv) cover
exactly three continuations of each decision. Each row below sums
the four pairs. Deliveries count all nonwood resources dropped
off by the original crew. Exchange and lead are changes for the
whole town measured from the intervention. Lead excludes **all**
wood.

| Extra draws | Dead by 10m | Workers paid by 10m | Deliveries by 10m | Exchange change at 20m | Lead change at 40m |
| --- | --- | --- | --- | --- | --- |
| 0 | 10 → 5 | 3 → 7 | 75 → 211 | −5,330 | −10,659 |
| 1 | 8 → 5 | 4 → 7 | 90 → 197 | −2,525 | −5,198 |
| 4 | 8 → 4 | 3 → 8 | 90 → 257 | −6,455 | −23,193 |

Averaging the three trajectories on each map first gives four
observations. At ten minutes the mean change in lead was +26,
median +102. At twenty it was −1,172, median −978, with all four
maps lower in military exchange. At forty the mean was −3,254,
median −3,058. All four map means were lower. 3677 accounted for
much of the later home economy damage. The other three opponents
earned more on average. These games do not identify a cause for
the reversal. They do show why counting the evacuees alone is
insufficient. Keep this outpost order experimental. Test holding
the nearby approach with a coherent guard before a wider recall.

To reproduce, use the [withdrawal report](results/classic_mine_hit_workers.csv)
as the reference for [mine_perturbations.py](../../tools/classic_ai/pilots/recovery/mine_perturbations.py).
Supply the runs root, reference and output, then one `--panel COUNT CSV`
per matched score file. Use zero for the original sixteen and one
and four for the replays. For those replays, add the extra draws
with `decision_rolls.alter` and the `flee` hook to each policy at
`at_ms`. Stop after the next whole minute plus 41 minutes. Check
matching prefixes, script changes, actual draw values, time, site
and worker IDs before measuring a complete window.

## Sending the first workers to a distant mine

The [restricted Blue rematch](CLASSIC_GAME_6_REMATCH.md)
found 18 assignments to the same distant stone deposit, with
no stone returned and 12 workers lost within three minutes.
A short closure after a pair of deaths on the same road cannot
prevent the first six workers from taking the risk together.

In the first 62 available unmodified Prehistoric mirrors from
the farm crew trial, there were 3,144
enemy-attributed land worker deaths with stone, gold or iron
as the reported job. For 955 the last accepted individual gather
order before the recorded hit was at most three minutes before
death and no delivery of that mineral followed the order. 947
had no intervening delivery at all. For 741 of the 955, at least
three distinct workers received orders to that target within
30 seconds on either side of the worker's order. For 622, two
or more previous workers on the same kind of job had died after
orders to the same target. These counts describe the losses.
They cannot give the failure rate over all dispatches. The last
individual order may have been superseded by a group action or
an automatic change of target. The two missing mirrors at this
point were 50145 and 50146.

### Trial rule

Try `e70caa2e3c` against `48db663dad`. Let two people start
a long walk to an unguarded mine. Wait until one is gathering
at the site before sending more. Apply the rule beyond 25 tiles
from town, for new gather orders to gold, iron or stone more
than 12 tiles from the worker. Keep nearby work and current jobs
open. A miner gathering from that deposit within four tiles, a
completed armed tower covering the deposit within nine tiles,
or two armed soldiers with at least half health within ten tiles
and a land route release the limit. Keep existing danger and
dispatch checks. Skip Deathmatch. Check both job selection and
the actual command. The rule lives in dispatch, with no change
to purchases, worker demand or saved state.

### First comparison

Use the 8 new Continental starts 50701–50708 in
[the coverage runner](../../tools/classic_ai/coverage_check.py),
Prehistoric, Medium difficulty, Small map, alternating Standard
supply, through 110 minutes. Keep the two Deathmatch controls
50709–50710 separate. Match the opponent's civilization to the
mirror. Repeat all three games on each map with profiling, using
the same PGO executable, grants and checks as the
[local builder test](CLASSIC_SPACE_FARMS.md#local-builder-confirmation-plan).
Report failures and exclude the entire affected map.

Primary outcome is the number of those short, unpaid mining
deaths through 110 minutes. Include quiet seats and report mean,
median, signs, and range on dropping a map after averaging both
seats. Inspect the orders and deliveries of the first affected
crew, including its other work. Also count all enemy-attributed
worker deaths, metal and stone delivered to storage, land workers,
army, spending, Bronze timing, raw and relative exchange.
Check whether lost stone actually reduced defensive construction.
A useful result should save workers beyond a single map and
preserve production. This is an initial screen for a larger test.
Report any trial after earlier losses separately from this one.

### Comparing the pause with a smaller first crew

Use a separate challenger, `c5b458928a`, against the **same**
unchanged mirror on 50701–50710. It leaves the first crew alone.
Record a worker's last known mineral assignment at death, before
the militia clears it. Require a known enemy killer, an on-map
death and a target outside 25 tiles. Two such deaths tied to
one patch within 90 seconds pause assignments to that patch for
ten minutes. Workers within four tiles can still take it. A
covering tower or two soldiers, as above, allow new assignments
while present. Other nearby resources stay eligible. This policy
also skips Deathmatch.

Score these separately under the same rules. Both compare to
the same mirror, so the two results are correlated. On the first
different order to gather, follow the workers sent to that
target in the original in the next 30 seconds. Count the same IDs
in both games over five minutes, even when other work intervenes.
If there is no such order at the first difference, report that
case separately. Count the full-game short losses with
[mine_approach.py](../../tools/classic_ai/pilots/recovery/mine_approach.py).
Use the entire available window for a game that ends before
110 minutes and compare both sides through their common time.

The Game 6 start is development evidence for both policies.
The first changed command followed 1,294 matching commands with
the smaller group, 4,084 with the pause. All three seats had
the same starting bonuses in each replay. At 90 minutes the
columns show Blue in the unmodified rematch and each separate
test.

| Measure | Original | Two first | Pause |
| --- | ---: | ---: | ---: |
| Orders to the stone at (89,80) | 18 | 19 | 16 |
| Dead within three minutes of those orders | 12 | 7 | 6 |
| Stone credited before each next individual order | 0 | 171 | 76 |
| Worker combat losses | 34 | 23 | 24 |
| Land workers alive | 150 | 137 | 140 |
| Army | 119 | 57 | 93 |
| Stone credited across the town | 2,588 | 2,090 | 2,869 |
| Gold and iron credited | 18,385 | 19,248 | 17,049 |
| Military replacement cost | 7,650 | 13,125 | 12,450 |

The pause blocked six orders between 57m36s and 58m06s. In
the original the six workers delivered 276 food in ten minutes.
With the pause they delivered 133 iron, 60 wood and 15 food.
Two died elsewhere in that interval instead of none. Counting
only losses at the mine would hide those costs.

The early advantage in the other replay also proved temporary.
At minute 60 the smaller group run had 70 army against 15 in
the original. It asked to advance to Dark with 33 food at
76m55s instead of 2,085 food at 89m02s. Between
minutes 75 and 90 the purchase reports counted 780 deferrals
on food reserves instead of two. These include repeated checks.
Military spending was 4,680 versus 9,880. This points to a
separate budget question. A change to the first mine order
cannot isolate the reason for an army shortfall 50 minutes later.

## Measuring new assignments

**Check other mines of the same resource before replacing several
dead workers.** The elevated risk shows up close to home too. A
recent loss predicts trouble, but it cannot tell us whether switching
a particular worker to another job will help.

### What we could observe

Use the 64 [farm mirrors](CLASSIC_FIELD_SHELTER.md#group-results)
at `3e586b94b2`, including 50145 and 50146. Use both towns
only in the original game on each map. Identify each gold, iron
and stone deposit from the initial world, since a centre can combine
several resources. The counts of starting centres by mineral and
the counts of actual deposits differed on 23 maps.

To reconstruct the [1,135 deposits](results/classic_mine_starting_sites.csv),
repeat the opening with the same PGO simulator and `--dump-at`
at 1,000 ms. Record the ID and tile of each placed, live neutral
with positive amount and resource and class pairs 4/38, 5/50 and
6/224. Match each AI town position to its starting capital within
four tiles. Across all 64 repeats, verify both player openings,
script hashes, the first 36 simulation checks and all 74 commands
before four seconds. The positions are for scoring. The running
AI never receives the map dump.

[Mine starts](../../tools/classic_ai/pilots/recovery/mine_starts.py)
takes a log, the sites file, seed, player and end time in game
milliseconds. Start at an accepted individual gather order for one
of these sites. Skip subsequent orders **by the same worker** for
three minutes so one death cannot count repeatedly. The next
accepted order after that interval can start another observation.
Keep the initial job even if the worker switches. The
[assignment counts](results/classic_mine_starts.csv) split by
map, seat, distance from the initial town, previous deaths and
whether a delivery was observed recently. Of 31,491 starts,
30,959 had a complete window. Of these, 9,833 switched targets,
328 followed another recent order to that same mineral patch,
and 26 involved hits that predated the order and ended in death.

Follow the same ID for three minutes. A loss here is an on-map
death attributed to the enemy with **no delivery of that
resource** in the interval. A delivery can come from another
source of the same mineral. Old cargo can also count. This
question differs from tracing the last job backward from a
miner's death. Of 1,310 workers killed in complete windows,
1,273 returned none of the requested mineral.

### How often workers died without delivering

Use only earlier enemy kills linked to the same deposit by the
mining job at the hit. The middle column has a death within the
last ten minutes but no recent pair. A pair means two deaths at
most 90 seconds apart, with the second less than ten minutes old.
Ignore a death in the same millisecond as the order.

| Distance from town | No recent kill | Recent kill | Recent pair |
| --- | ---: | ---: | ---: |
| Up to 16 tiles | 271/16,556 (1.6%) | 76/867 (8.8%) | 148/1,060 (14.0%) |
| Over 16 to 25 | 176/4,742 (3.7%) | 33/550 (6.0%) | 131/836 (15.7%) |
| Over 25 | 227/4,779 (4.8%) | 45/467 (9.6%) | 166/1,102 (15.1%) |
| All | 674/26,077 (2.6%) | 154/1,884 (8.2%) | 445/2,998 (14.8%) |

After a pair within 25 tiles, losses were 178/819 (21.7%) where
no one had recently delivered and 101/1,077 (9.4%) otherwise.
At outposts they were 91/612 (14.9%) and 75/490 (15.3%).
Link a positive delivery in the preceding three minutes to the
worker's latest solo gather order, requiring the same resource.

### Other assignments at the same time

Compare with another worker in the same town sent to **a
different mine of the same resource** with no such kill in
ten minutes. Use the nearest order in time before or after,
average exact ties, allow reuse and group results by map.
The [paired counts](results/classic_mine_alternative.csv)
include fractional comparison totals from ties. Use
`--match-ms 90000` for the middle row. These intervals are
exploratory and share data.

| Maximum time apart | Matches | Maps | After pair | Other mine | Mean delivered after pair / other |
| --- | ---: | ---: | ---: | ---: | ---: |
| Same step | 150 | 41 | 14.7% | 8.0% | 3.61 / 5.49 |
| 90 seconds | 1,095 | 57 | 14.5% | 3.9% | 3.53 / 6.09 |
| 180 seconds | 1,392 | 59 | 14.4% | 3.2% | 3.63 / 6.20 |

For 90 seconds the average map difference was 9.8 percentage
points, median zero, 26 maps higher, 27 tied, four lower. Removing
the largest difference left 8.8 points. Matching by **site and
epoch** instead gives a different answer. On 2,170 matched starts
the loss rate after a pair was 14.1% versus 18.9% among earlier
or later orders with no recent loss at that same site, weighting
each site, seat and epoch by its number of paired-risk starts.
This comparison selects dangerous mines, including the workers
whose deaths first identified the danger. It cannot establish
that a ten-minute closure saves workers. The other-mine comparison
also cannot show whether that other mine was open to the same
worker. Test an actual choice before changing dispatch.

## Results for first crews and paused mines

**Leave the first crew alone.** Every one of the 30 workers in
the first affected groups survived five minutes under both
policies. The smaller first group lost more newly assigned miners
in seven of eight games. Waiting for two deaths before acting
saved five of 16 people in the affected groups, but often sent
them to a different kind of work. Keep the pause as a trial and
test a second deposit of the same mineral.

The [40 seat comparisons](results/classic_mine_approach.csv)
cover 50701–50710. Each map used one mirror and two seats for
each challenger. All 50 games ran again with callback metering.
The ten mirrors and their repeats are shared. No script errors,
command or simulation check mismatches in the repeats. The highest
step charge was 1,580,383 and the highest micro charge was 133,275.
The four control seats were unchanged for each challenger.

Compare the 16 Standard seats through the earlier finish in each
pair. With the smaller first group, player two won both trials on
50705, at 99.2 and 95.6 minutes. Everything else reached 110.
This is why some totals for the unchanged mirror differ. The
original is `a` and the challenger is `b` in the file. For each
trial use a separate checkout of `48db663dad` and apply just
[the smaller crew patch](../../tools/classic_ai/pilots/recovery/mine_outpost_early.patch)
or [the pause patch](../../tools/classic_ai/pilots/recovery/mine_outpost_pause.patch).
Both include their dispatch tests.

| Through common time | Original | Smaller crew | Original | Pause |
| --- | ---: | ---: | ---: | ---: |
| Short unpaid mining deaths | 97 | 115 | 97 | 104 |
| Of those, at least two earlier losses | 75 | 84 | 75 | 81 |
| Mining deaths | 282 | 299 | 283 | 292 |
| All worker deaths to the opponent | 755 | 878 | 760 | 737 |
| Citizen hires ordered | 3,036 | 3,129 | 3,066 | 3,056 |
| Land workers | 2,241 | 2,201 | 2,265 | 2,281 |
| Iron and gold delivered | 271,989 | 272,859 | 278,513 | 278,759 |
| Stone delivered | 69,936 | 70,571 | 71,243 | 69,347 |
| All nonwood deliveries | 847,271 | 821,740 | 865,692 | 865,368 |
| Stone spent | 54,947 | 55,151 | 55,517 | 55,901 |
| Accepted guard tower orders | 234 | 231 | 236 | 237 |
| Towers in last census | 203 | 198 | 202 | 208 |
| Army | 843 | 743 | 854 | 822 |
| Spending on soldiers | 266,015 | 261,782 | 272,703 | 273,563 |
| Military exchange | +900 | +845 | 0 | −1,910 |
| Exchange adjusted for gross income | +107 | −2,391 | 0 | −4,868 |
| Reached Bronze | 13 | 13 | 13 | 13 |

For deaths within three minutes of an order without a delivery
of that mineral, average the two seat differences within each
map. Positive means more deaths. The smaller crew added 1.125
per seat, median 1.25, seven higher, one lower, two-sided sign
p = 0.070. Dropping one map gave +0.29 to +2.07. For the pause
it was +0.44, median zero, one higher, six ties, one lower,
p = 1, range −0.57 to +1.07. The mean change in minutes to
Bronze, capped at the common time, was −0.90 and +0.14
respectively. No evidence that the lower stone receipts in the
pause group cost tower orders. These counts use build receipts
for guard tower classes. A census includes survivors of earlier
fighting. There were no accepted wall starts in these games.
Exchange here uses the older gross credits including refunds.
The delivery rows are actual deposits.

### Where the first workers went

The first different command was a gather order in all 11 affected
seats for the smaller group and all three for the pause. All
five-minute windows were complete. Two other seats logged pause
checks without changing any commands. The first logged hold can
follow the changed order because logging is rate limited.

| Same IDs for five minutes | Original | Smaller crew | Original | Pause |
| --- | ---: | ---: | ---: | ---: |
| People | 30 | 30 | 16 | 16 |
| Killed | 0 | 0 | 6 | 1 |
| Deliveries of originally requested mineral | 255 | 60 | 90 | 0 |
| All nonwood deliveries | 375 | 375 | 105 | 225 |
| Wood | 0 | 90 | 15 | 105 |
| All deliveries | 375 | 465 | 120 | 330 |

With the pause, deaths in the affected crew fell from three to
zero on 50703 seat two and from three to one on 50705 seat one.
Nobody died either way in the third crew on 50708. Each crew
delivered more in total. On 50708 it delivered no stone instead of
90 and that seat had 25 army instead of 69 at the end.

On 50703 short losses across town fell from nine to one.
On 50705 they rose from 27 to 42 despite **18 fewer deaths across
all jobs**. After the first change from gold 238 to iron 310,
the nearby pair of deposits 309 and 310 accounted for 26 short
losses instead of 12. The workers could still walk into the same
fight. Omitting 50705 changes the pause comparison from seven
more short deaths to eight fewer. A separate concern is that
the original 90 stone came entirely from the quietest of the three
crews. The sample is too small to say the pause usually prevents
useful mining.

### A second mine for the same order

After [two rapid losses](#measuring-new-assignments) the next
worker could try a different deposit of the same kind. Leave
workers on the job, keep the original top priority resource
and keep the original destination as a fallback. Try this on **new
maps**. Replacing miners and stopping work have different costs.

Compare `49f915aa2c` against `2e68df45a0`. At two on-map
deaths with a known enemy, within 90 seconds on one mineral
assignment, prefer an alternative for ten minutes. Allow the
original within four tiles and for workers already gathering
there. Require a spare position on a reachable active patch
of the same resource with a working drop site within eight tiles
or someone already assigned. Avoid alternatives with a known
loss in the last ten minutes. Keep claim, route and threat checks,
the same home boundaries, and a walk no longer than the original
or twelve tiles, whichever is greater. Choose the nearest eligible
alternative. The worker at the head of a batch selects the
destination. The other workers still pass their individual travel
checks. Never redirect a ferry search or change purchasing.

Run `MINE_CHOICES` on 51301–51310. Keep the same settings and
meter checks as 50701–50710, including two Deathmatch controls.
The first eight are fresh Continental starts for 110 minutes.
Record the first change, require that a preference led to a
different gather order and trace the original workers sent within
30 seconds to the same site. Compare the same people for five
minutes. Keep every match in the town totals. Report quiet seats,
changes without an identifiable crew and incomplete windows.
The primary check is fewer deaths of these workers after the
change. Also measure the requested mineral, any deliveries,
unpaid losses across town, population, army and time to Bronze.
Require improvement on multiple maps and more than one affected
crew before considering confirmation. A quiet screen is evidence
about how often a choice exists.

### Results for the second mine

Keep the original assignment rule. On one of eight maps, an
alternative saved three of five miners in their first five
minutes. **It saved nobody on the other seven.** On another
map the original crew worked safely, the switch cost all 75
of its deliveries, and the town took eleven extra minutes
to reach Bronze. That last difference includes the rest of
the game after the first order.

The [replay patch](../../tools/classic_ai/pilots/recovery/mine_redirect.patch)
changed orders in four of 16 Standard seats. In each, the
first different command was an accepted order for the same
worker, at the same time as the preference. All four follow-up
windows reached five minutes. The other twelve seats and all
four Deathmatch controls kept their original commands. All
30 games matched their instrumented repeats. The peaks were
1,600 instructions at initialization, 1,173,151 in strategy
and 127,585 in the fast callback.

| Map and seat | Original and alternative | Sent to alternative out of original crew | Deaths | Requested mineral | All deliveries |
| --- | --- | ---: | ---: | ---: | ---: |
| 51301 P1 | Gold 227 → 230 | 5 of 5 | 5 → 2 | 0 → 38 | 0 → 53 |
| 51305 P2 | Gold 224 → 148 | 2 of 5 | 0 → 0 | 57 → 76 | 91 → 76 |
| 51307 P1 | Stone 232 → 234 | 2 of 4 | 0 → 0 | 30 → 0 | 75 → 0 |
| 51308 P1 | Gold 218 → 217 | 1 of 5 | 0 → 0 | 75 → 79 | 75 → 79 |
| Total | | 10 of 19 | 5 → 2 | 162 → 193 | 241 → 208 |

Of the three crews observed for ten minutes, deaths were
five in each policy. A fourth miner died on 51301 and a first
on 51308 with the alternative. The 51305 order came too late
for that check. Across all 16 Standard seats, short unpaid
losses fell from 135 to 128. Without 51301 the difference was
one. Credited metal fell on all four affected maps. Its total
went from 266,515 to 264,914. Final land workers went from
2,297 to 2,264 and the army from 1,003 to 995.

The [seat table](results/classic_mine_redirect.csv) records
`a` for the original and `b` for the alternative. For example,
`b5_asked` is what the same original workers delivered of the
requested resource in the next five minutes. `to_other` counts
workers ordered to the alternative within 30 seconds.
`recent` and `pairs` reconstruct ten minutes of losses and
consecutive deaths at most 90 seconds apart from the job at
the fatal hit. Pairs can overlap. The live rule uses the
assignment at death. A missing window is blank.
