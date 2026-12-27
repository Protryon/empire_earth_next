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
