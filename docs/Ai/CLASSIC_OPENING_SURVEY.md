# Find food before the town falls behind

## Why compare the other seat?

Four losses on 3562, 3563, 3564 and 3566 became
[four victories](results/classic_opening_sides.csv)
when the two scripts traded seats. The winning position stayed
the same even on the Carthage mirror. Civilization and map
positions go together in this experiment. Choosing maps where
one script lost also biases the comparison. This is a diagnostic
for the opening.

At [40 minutes](results/classic_opening_sides_40.csv) Classic on
the losing side had 47, 63, 58 and 68 land workers respectively.
On the winning side it had 100, 108, 82 and 94. The losing seats
had taken 15, 17, 23 and 15 citizen combat deaths. The winners
had taken none. The remainder of the gap includes differences in
hiring. The `workers` column already excludes fishing boats.

The experiment uses `8630744d23` against `a45d2e32fc`, pre-architecture
Classic. The original seats reproduced all 8,710, 8,182, 9,805 and
11,336 recorded checks respectively. Use the
[generation comparison](CLASSIC_GENERATIONS.md) with a three-hour
limit, High on 3563 and 3564, Low on 3562 and 3566. The result
column of an earlier sample still reports the eventual result.

## How far should the town search?

Subsequent tests start from `bb9f697fee`, including the correction
to [land production](CLASSIC_LAND_ORDERS.md). An observation of
explored berry bushes on 3560–3591 left all 4,512 simulation checks
unchanged in the first two minutes. Twelve towns saw berries by
29 seconds, 14 in seconds 30–59 and six later. On the slowest six,
a wider search brought in 76 extra food by minute ten and cut
137 seconds off the average time to Stone.

For the [first screen](results/classic_opening_directions.csv)
use 3560–3575. Start with the same ten-second assignment check.
Test a second worker on the far side, then up to four different
destinations on the same land. Use only free citizens, within
twelve tiles of the town, with the usual threat checks. End the
search on the first unsafe destination or failed order. Independently
delay the extra moves to the 25–40 or 40–60 second interval.
All differences here are trial less reference. Lead includes both
players' deposits and military losses and removes additional wood
left in stock. See the [accounting method](CLASSIC_STOCKPILES.md).

| Search | Seconds to first food | Food at 10 min | Seconds to Stone | Mean lead at 30 min | Median lead |
| --- | ---: | ---: | ---: | ---: | ---: |
| Two workers | −15 | +54 | −16 | −91 | +26 |
| Four at first review | −10 | +35 | −38 | +212 | +103 |
| Extra workers at 25–40 s | −11 | +33 | −5 | +75 | 0 |
| Extra workers at 40–60 s | −8 | +21 | −15 | +109 | 0 |

Include another 16 starts with the resource setting reversed in
the same seat, plus 16 more maps at 3576–3591. Across these
48 comparisons of the four-worker rule, 32 distinct positions,
the mean and median lead improvements were +240 and +162. With
all wood omitted they were +187 and +142.

### Change the first check

Issuing orders immediately at initialization can change the other
player's civilization choice. Discard those runs. Start the first
check 1.5 seconds after initialization, on the next available update
(2,102 or 2,613 ms). Compare both civilization names and all their
upgrades on each side. The [48 earlier starts](results/classic_opening_early.csv)
match on those fields. On 47 of them Classic sent four workers.
The other sent one.

| Measure at 30 minutes or earlier | Mean change | Median | Improved / tied / worse |
| --- | ---: | ---: | ---: |
| First actual food credit, seconds | −23 | −16 | 35 / 0 / 13 |
| Stone, seconds | −37 | −22 | 33 / 0 / 15 |
| Land workers | +2.3 | +2 | 29 / 4 / 15 |
| Soldiers | +1.0 | +1 | 26 / 3 / 19 |
| Lead less stored wood | +278 | +258 | 32 / 0 / 16 |
| Lead without any wood | +283 | +255 | 33 / 0 / 15 |

Removing the best pair leaves +249 on the first lead measure.
The alternative `followsearch` waits until 20–30 seconds and
only expands the search when berries remain undiscovered.
It gave +130 on average and a zero median.

The [other seats](results/classic_opening_reverse.csv) on the
first 16 maps were less favorable. Food arrived 13 seconds sooner
on average. The lead improved 27 on average and 140 at the median.
Excluding wood completely gave −32 and +13. Army size fell 1.1.
On 3560 the reference had yet to reach Stone when the trial reached
it at 26:32. On the other 15 pairs Stone came 11 seconds earlier
on average and 15 sooner at the median.

## Separate timing, scouting and production

Changing the first assignment time shifts the later checks too.
On 3560–3591, keep the same seat, stock and script across the
following three tests. Numbers are means apart from the last column.

| First check | First food, s | Stone, s | Land workers | Army | Lead | Median lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [One worker, shift the schedule](results/classic_opening_first_worker.csv) | −8 | −42 | +1.5 | +1.3 | +99 | +21 |
| [Four, shift the schedule](results/classic_opening_early.csv) | −23 | −43 | +1.7 | +1.0 | +241 | +239 |
| [Four, keep the later checks](results/classic_opening_one_check.csv) | −21 | −36 | +2.5 | +0.5 | +256 | +234 |

Earlier work accounts for much of the Stone improvement here.
The wider search still gathers more food early, with or without
the scheduling change.

Check [two independent purchases](results/classic_opening_purchases.csv)
on four selected slow Low starts, 3562, 3561, 3569 and 3566.
Allowing the first citizen purchase before the normal 30-second
activation helped two positions and hurt two. Added to four
scouts it cost ground on all four. Training a dog while covering
nine citizens instead of eleven hurt all three changed games with
four scouts. Carthage could already afford the dog on 3566. Leave
the starting production queue alone.

## Follow the same starts beyond Stone

The [80-minute sample](results/classic_opening_80.csv) covers those
four slow starts and eight consecutive starts on 3576–3583.
The first four were chosen because of a problem. Keep them separate
when judging likely performance on new maps.

| Trial | Starts | Mean lead | Median lead | Mean without wood | Median without wood |
| --- | --- | ---: | ---: | ---: | ---: |
| Four at normal time | Four slow | +5,990 | +5,813 | +3,146 | +2,462 |
| Four at normal time | Eight consecutive | +3,052 | −1,148 | +2,281 | +1,313 |
| Four early | Four slow | +5,072 | +5,021 | +3,225 | +2,724 |
| Four early | Eight consecutive | +5,709 | +2,789 | +5,466 | +5,095 |

Across all twelve the earlier version gained 13.6 workers and
3.6 troops on average. Civilian combat deaths fell 2.3. Military
exchange changed −9 at the mean and +140 at the median. Adjusting
military losses for relative economic strength after excluding
stored wood gave +497 and +664. On 3562 the early opening had
more food delivered by minute 60. Its army then collapsed under
attack. It lost 59 citizens in the last twenty minutes and finished
12 workers behind. Check the defense separately.

On the original four losses, draw one or five extra numbers in
both scripts at the ten-second scouting decision. These are
[repeats of four maps](results/classic_opening_rolls.csv). The
first wider search gained on 3562 and 3566 and lost on 3563
and 3564 with both offsets. Its mean and median changes were
+8,141 and +9,705 with one draw and +5,294 and +4,509 with five.
For the first decision require matching tick histories up to
that time, a matching original scout order and identical draws
in the two repeats.

## The gap between herds

On 3593 with Low stock the wider search left the town with two
depleted hippos and no sighting of ostriches. At minute twelve
it had twelve food gatherers against 23 in the old opening.
The [test at a depleted herd](results/classic_opening_search_herd.csv)
sends one available citizen to check fog beyond the animal while
six hunters are still there. Use the same land and a twelve-tile
limit from the animal, within eighteen of the town. Eight tiles
missed the opportunity. On 3593 the move at 532,347 ms found
ostriches by second 563. The first assignment followed by second
624. By minute 30 the town had 1,135 more food delivered and 19
extra land workers. The other three pairs stayed unchanged.

The [long repeat](results/classic_opening_herd_long.csv) improved
the lead 123,754 and cut civilian deaths by 53 relative to the
wider search alone. Both games ran to the time limit. This is
a selected recovery. Against the original, single-worker opening
the [same search](results/classic_opening_herd.csv) ran only on
3565, 3580 and 3593 out of 48 maps. Average lead fell 21 and
the median stayed zero. Keep this as a diagnostic.

## Reproduce the opening tests

Use the [campaign patches](../../tools/classic_ai/pilots/campaign)
in an isolated copy of the candidate. Use the same PGO simulation
and reference Classic in both seats of a pair. These are fresh
Continental Small starts, Medium Balanced without cheats, with
`deposits,spending` logging. Use High when the seed divided by four
has remainder zero or three and Low otherwise. Use seat one on even
seeds. Reverse stock only for `swapped`. For the opposite position
use `--reverse-seats` when running and reporting. The pilot that
selects both settings uses the seed list in its table.

* `landstart`, `basefirst` and `landpaid` are the unchanged control
  at 30, 80 and 180 minutes. `openobs` logs visibility. Apply
  `twoscout`, `fanscout`, `fansecond`, `fanthird`, `afterone`,
  `earlyqueue` or `ninedog` alone. The alternative loop in
  `spread` replaces the recursive `fanscout` pilot. They matched
  all 2,112 opening checks on each of the four slow starts.
* `spreadfirst` uses `spread` for 80 minutes. On top of `spread`
  apply one of `afterfour`, `leadout`, `followsearch`, `fastqueue`,
  `widedog`, `surveyherd` or `surveyring`. The corresponding longer
  runs use `headstart` for `afterfour`, `scoutonce` for `leadout`
  and `wildrange` for `surveyring`. Use `herdcheck` for observations.
  Use `fieldsurvey` on the unchanged opening.
* For the ten-second roll test apply `homebase1` on the control and
  `homewide1` on `spread`. For five draws change the loop count to
  five on both arms. Score with the original unperturbed recording
  available as `landstart`.

```sh
python3 -IB tools/classic_ai/dispatch_panel.py "$runs" scores.csv \
    --report-only --seeds 3560 3561 3562 3563 --labels landstart afterfour
python3 -IB tools/classic_ai/pilots/recovery/opening_search.py \
    --opening "$runs" starts.csv scores.csv
python3 -IB tools/classic_ai/pilots/recovery/opening_search.py \
    --opening --reference landstart --draws 1 "$runs" repeats.csv roll_pairs.csv
```

## What survives a longer game?

For `leadout` add [3592–3607](results/classic_opening_last16.csv)
and [the opposite seats on 3560–3575](results/classic_opening_reverse_once.csv)
to the original 32. All 64 pairs kept both civilization choices
and all upgrades. Across 48 maps the 30-minute lead improved on
38 starts, with mean +186 and median +153. Excluding all wood
gave 37 improvements, +142 and +106. Land workers rose 1.9 on
average and two at the median. Median army change was zero.
The 63 complete Stone comparisons gained 27 seconds on average
and 12 at the median. On 3560 in the other seat, the trial reached
Stone at 24:26 and the control had yet to arrive at 30 minutes.

On [eight consecutive 80-minute starts](results/classic_opening_once_80.csv),
`scoutonce` improved the lead with and without wood on six.
Less stored wood, the mean was +5,597 and the median +3,805.
With no wood they were +4,511 and +2,600. Raw military exchange
fell 781 on average but improved 90 at the median. The corresponding
relative changes were −189 and +625.

On the original four losses also compare one against four scouts
at the same earlier time. Apply the one-draw patches above to
`afterone` and `afterfour`, replacing the two times with 2,102
and 2,613 ms and using `--reference afterone`. On this
[repeat](results/classic_opening_first_draw.csv) widening the
search gained on two and lost on two. Extra civilian deaths
averaged 19.5. Four maps are too few for a conclusion.

The [ten-second search at minute 80](results/classic_opening_regular_80.csv)
on 3592–3607 gave +4.9 workers and −3.2 troops. The lead split
eight to eight and fell 845 on average. At the [last common
sample](results/classic_opening_regular_end.csv) the wider
search had two wins and two losses by the three-hour cap,
against six wins and two losses. The mean and median lead fell
19,252 and 6,099. Removing all wood still gave −17,782 and
−8,340. Median military exchange fell 2,660 raw and 3,725
relative to the economies. On 3600 the wider search reached
Stone 141 seconds earlier but lost 274 additional civilians.
Do not promote the ten-second version.

## Check the raid target before buying more troops

On 3594 Low the town was at (38,39). The first forage sighting in
the resource survey was (34,44) at 122 seconds. On the same start
four early workers split the search and a citizen was gathering
by the first half-minute sample. On the eight surveyed starts
3563, 3594, 3564, 3562, 3571, 3566, 3603 and 3606 the first
sightings came after 41, 122, 40, 163, 31, 71, 21 and 81 seconds.
These are times of resource checks. For `homeatlas` apply
[herdcheck](../../tools/classic_ai/pilots/campaign/herdcheck.patch)
to the control. All 1,760 tick checks per start matched `landstart`.

With the [nearest worker](../../tools/classic_ai/pilots/campaign/nearscout.patch)
for each of the first four directions instead of the first free
worker, the [32 starts](results/classic_opening_closest.csv)
reached Stone 51 seconds earlier on average and 36 earlier at
the median than the normal opening. Average land workforce was
2.4 larger by minute 30. With stored wood removed the mean lead
rose 110, the median only 4.5. Without any wood the changes were
+91 and +1. On top of `leadout` the extra saving was 15 seconds,
but the lead lost 146 on average and 69 at the median. This is
a comparison of two ways to choose workers on the same 32 maps.

On three of the sixteen original `landpaid` starts there was no
raid by minute 40. On 3594 and 3606 the town was short of
soldiers. On 3599 High it had ten, enough for seven to raid an
exposed work site. The [sighting probe](../../tools/classic_ai/pilots/campaign/foundplace.patch)
shows why the group waited. At 1,303 seconds an eligible
sighting at (54,46) was still in memory. At 1,333 seconds it had
expired. The two remaining positions at (46,41) and (49,33) were
reachable and open to dispatch. The tower check ruled them out.
At 1,366 seconds only the town was eligible, which requires a pool
of sixteen. A replacement scout would have needed to find a new
target. The first dog was alive until 1,444 seconds.

Run `foundplace` on the unmodified control on 3599, 3594, 3603,
3606, 3563, 3562, 3571 and 3566. All eight matched the first
2,534 tick checks of their controls. The corrected log at
`e8fcae705a` reports `state=no_outpost have=10 need=16` in that
situation and preserves the same 2,534 checks on 3599. The
army still waits for a valid target or a larger force.

## Early searches and later spending

Keep 3592–3607 together and compare the first extra worker check
with a permanent shift to later reviews. `startline` is `afterfour`
and `fastsurvey` is `leadout`. The first reached Copper earlier
on 15 of 16 maps. Both reached Bronze on all sixteen, versus 15
in the control. Compare Bronze times only where both sides reached it.

| Trial | Mean and median seconds to Copper, change | Mean and median seconds to Bronze, change | Land workers at 80, change | Troops at 80, change | Lead excluding wood at 80, mean and median change |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Shift all checks](results/classic_opening_shift_80.csv) | −181 / −123 | −78 / +15 | +3.1 | −0.8 | +220 / −339 |
| [One earlier check](results/classic_opening_once_more_80.csv) | −86 / +30 | −83 / −94 | +13.6 | −5.0 | +1,132 / +1,601 |

At three hours the control had six wins, two losses and eight
timeouts. [Shifting all checks](results/classic_opening_shift_end.csv)
gave three wins, three losses and ten timeouts. Mean and median
lead less stored wood improved by 2,524 and 798. With all wood
removed the improvements were 3,038 and 5,274. The mean excluding
the best map fell by 5,080 even without wood.

[One earlier check](results/classic_opening_once_end.csv) gave
four wins, one loss and eleven timeouts. The lead less stored
wood improved 3,293 on average but lost 5,361 at the median.
The same figures without any wood were +1,392 and −11,212.
Raw military exchange changed −1,211 and −3,718, relative
exchange +195 and −4,038. The same control can have different
end scores across these comparisons because each pair stops
at its own last common sample.

### Where extra income went

At minute 80 the one extra check yielded 942 more food, 162
more gold and six less iron on average. The [payment records](results/classic_opening_payments.csv)
show mean increases of 563 for citizens, 447 for buildings, 382 for
soldiers and 256 for epochs. Spending on boats fell 129, unit
improvements 90 and technologies 80. Replacement cost of lost
military rose 263. Most of the additional wood delivered was
still in stock, up 176 out of 186.

[Accepted training](results/classic_opening_recruits.csv) moved
from 357 to 206 ordinary Simple Bowmen, 95 to 185 Horsemen
and 9 to 59 Chariot Archers. Macemen rose from 92 to 137.
The report keeps deaths at the class at death. Do not divide
them by orders to estimate survival. A soldier can upgrade,
a queue can still be training and a new order can arrive late.

The [budget tool](../../tools/classic_ai/pilots/recovery/early_budget.py)
verifies the spending clock, reconciles all five resources to the
matched panel and checks the cost of recorded military deaths.
Supply both 80-minute panels from `dispatch_panel.py`.

```sh
python3 -IB tools/classic_ai/pilots/recovery/early_budget.py "$runs" spending.csv \
    --units units.csv shifted_80.csv once_80.csv
```

### Test the Copper preference

[Observe](../../tools/classic_ai/pilots/campaign/prefwatch.patch)
the epoch choice on 3595, 3597, 3600 and 3602 with `fastsurvey`.
Use High on 3595 and 3600, Low on 3597 and 3602. Three chose
Macemen, the other chose Horsemen. A [second trace](../../tools/classic_ai/pilots/campaign/bowtrace.patch)
on those three recorded prices and outstanding orders. All seven
observations matched 5,632 checks each against their original
games. Two additional probes with reversed starting resources
failed on the first check and are excluded.

The [partial substitution](../../tools/classic_ai/pilots/campaign/coppersupport.patch)
at ordinary replenishment never fired in three full games. On
3602 there were already 37 unpaid military orders at the first
Copper review. Another [test at the choice of favorite](../../tools/classic_ai/pilots/campaign/copperfocus.patch)
could afford a Bowman in lieu of the Maceman on 3602. On 3597
the ordinary Bowman was already obsolete. On 3595 there were only
six gold. Keep the original random draws in both trials.

On 3602 the town paid for three Bowmen within nine seconds.
At [minute 80](results/classic_opening_choice_80.csv) the trial
had reached Bronze, fielded 64 troops against the control's six,
and lost eight fewer workers in combat. Its lead without wood
rose 1,328 despite a military exchange 840 worse. That position
still trailed the enemy by 9,084. The control timed out and the
[trial lost](results/classic_opening_choice_end.csv) with 121
more citizen deaths in combat at the common sample. A single
changed game supports investigating how the army spends the
advantage. It does not establish a better preference.

### Cover different sides of town

On top of `leadout` use the [opposite direction](../../tools/classic_ai/pilots/campaign/otherbank.patch)
for each second worker. This is an `away` preference in the fog
search, with the usual distance limit and dangerous ground
excluded. On [48 starts](results/classic_opening_opposite_search.csv)
it improved the minute-30 lead on 33, with or without wood.
Against `landstart` the changes without wood were +200 mean
and +311 median. Against `leadout` the changes were +24 and
zero. The larger effect is from the early group search.

### Follow the wider search through the first fleet

Compare `landpaid` with `bothways` on 3592–3607. Apply `spread`,
`leadout`, then `otherbank`. The second panel uses the same change on
top of the [Copper defense](CLASSIC_COPPER_ALARMS.md), `guardbronze`
against `twinwatch` on 3608–3623. The defense happens after Stone.
Each pair uses the same place on the map and the same starting goods.

Across [32 openings](results/classic_early_food_80.csv) first food
arrived 28 seconds earlier on average and Stone 35 seconds earlier.
Workers delivered 46 less iron before Stone on average. Iron fell
on twenty starts, stayed the same on six and rose on six. At minute
80 land workers had delivered 599 more food and boats 144 more.
Gold and iron were down 88 and 129. The lead excluding added wood
stocks moved +245 at the mean and −711 at the median. Excluding all
wood gave +155 and −567. The two panels went in opposite directions.

| Change in lead excluding wood | Mean | Median | Improved |
| --- | ---: | ---: | ---: |
| 3592–3607, minute 80 | +2,826 | +3,605 | 10/16 |
| 3608–3623, minute 80 | −2,516 | −4,473 | 5/16 |
| 3592–3607, [last common sample up to three hours](results/classic_early_food_end.csv) | +7,059 | +16,718 | 9/16 |

The first panel had six wins in each arm and losses fell from
two to one. The [four selected crises](results/classic_early_food_crises.csv)
repeat the comparison with Copper defense on both sides. On 3594
the new opening still had 137 workers at three hours, and the
control fell at minute 109. On 3596 it lost 174 more citizens and
ended with none. The two openings with earlier scouting on each
of these two maps gave identical histories with either Copper
budget, all 12,650 ticks. The change came before that decision.

To split food at minutes 30, 40, 60 and 80, run the opening tool
with `--opening --deliveries` on an 80-minute score. Match each
carrier's class to the object table and stop counting at the sample
line. Keep the difference between the game's income tally and the
deliveries in `other_food`. Both analyses use the same half-minute
observations for the army, fleet and workforce.

## An earlier iron worker

Keep the current assignments. A second early iron worker helped the
two-scout opening on the first 16 starts. It added little iron to the
normal opening, and the combination fell behind on fresh maps. In
[16 direct games](results/classic_iron_duels.csv) the combination won
three and lost five against current Classic. Eight reached three hours.

Apply [steelscout](../../tools/classic_ai/pilots/campaign/steelscout.patch)
to `guardbronze` (the [Copper alarm](CLASSIC_COPPER_ALARMS.md)) for the
single change, or to `twinwatch` above for `twinspear`. In the Prehistoric
spearman opening with 15–22 gatherers and under 150 iron, request one
more iron worker. Take one target away from wood if at least 300 wood
is on hand, otherwise from food. The hiring total stays the same.

### Against the fixed opponent

In the [first 16](results/classic_iron_first16.csv), 3608–3623,
`twinspear` gained 2,971 mean and 3,776 median over `twinwatch`
excluding wood at the common sample up to minute 80. It had 15 more
troops and 5.5 fewer civilian combat deaths on average. Against
`guardbronze` the same combination gained 8,832 on the first eight,
lost 7,922 on the next eight, then lost 7,370 on the
[second 16](results/classic_iron_second16.csv), 3624–3639. A drop of
that size across 13 of the last 16 starts is hard to explain with one
bad map.

Both panels split the stocks evenly. Use High when the seed divided
by four leaves remainder zero or three, Low otherwise. Compare each
variant to `guardbronze` on all 32. Entries are changes in the mean and median.

| Measure | Iron alone | Scouts and iron |
| --- | ---: | ---: |
| Iron delivered before Stone | +3.7 / 0 | +3.2 / −7.5 |
| Seconds to Stone | −3.5 / 0 | −8.6 / −16.9 |
| Land food delivered by 40 | −57 / 0 | +79 / +31 |
| Fish delivered by 40 | −34 / 0 | +10 / +10 |
| Workers by 40 | −2.6 / −2 | +0.5 / +0.5 |
| Workers by 80 | +1 / 0 | −7.6 / −10 |
| Troops by 80 | +0.2 / 0 | −0.5 / +3.5 |
| Civilian combat deaths | +4.3 / 0 | +7.8 / +1 |
| Raw military exchange | −378 / 0 | −211 / +195 |
| Income-adjusted exchange excluding stored wood | −557 / 0 | −562 / −81 |
| Lead excluding growth in stored wood | −2,141 / −2,470 | −4,266 / −3,367 |
| Lead excluding all wood | −2,263 / −2,002 | −3,458 / −3,023 |

The combined trial lost ground excluding wood at both stock levels
(−2,408 with 400 opening wood, −4,508 with 750). Treat a missing
minute-80 delivery field as unobserved. Two games ended before that
sample, and the score uses the last common observation of each pair.
Keep the early gain in perspective. The combination reached Stone
about 17 seconds sooner at the median, with half an extra worker and
half an extra soldier at 40. Its later losses deserve a separate look.

### Direct games

Use `classic_generations.py` with label `duelspear` and seeds 3640–3647,
with and without `--at-seconds 4800`. Swap the two controllers on each
map, leaving civilizations, bonuses, starting resources and seats fixed.
`twinspear` is the scored side. These figures are actual leads over
`guardbronze`, unlike the changes against the common opponent above.

| Lead | [Minute 80](results/classic_iron_duels_80.csv) | [End or minute 180](results/classic_iron_duels.csv) |
| --- | ---: | ---: |
| Excluding growth in stored wood, mean / median | −1,527 / −3,897 | −970 / −861 |
| Excluding all wood, mean / median | −1,047 / −758 | +782 / −1,439 |
| Raw military exchange, mean / median | −239 / −280 | +1,500 / +488 |

All 16 games were still running at 80. In the end, averaging both
seats per map gave each opening the larger wood-free lead on four
maps. On 3643 and 3647 the winner flipped with the seats. Late
military success sometimes made up for a weak opening. These games
give little reason to change the default worker split.
