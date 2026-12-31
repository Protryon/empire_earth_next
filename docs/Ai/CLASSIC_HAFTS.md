# Buy Hafts for one full stone crew

The [quarry study](CLASSIC_QUARRY_STAFFING.md) found that the AI
often had a tower request and enough workers for one quarry but too
little stone. We matched the spending decisions in those runs to the
live price, staffed mines and research purchases. Each report is a
sample about 30 seconds apart. Repeated samples in one town count
as one trajectory for inference.

Of 1,259 Copper and Bronze samples with a staffed metal outpost
lacking both a tower and an order at the site, no more immediate
alarm or danger, and less than one tower price, 735 had a queued
guard. In 556 the town had six or more stone workers and no Hafts
purchase yet. Only 191 of the 735 had an open quarry job with
staffing already at or above the wanted number. Simply raising
the target cannot supply a new job when the available quarries
are full.

Hafts costs 50 wood and 75 food before civilization adjustments.
It improves the gathering interval for stone. Classic can already
purchase it through ordinary research. The productive crew rule
starts in Copper and normally waits for 12 workers. Test a threshold
of six for Hafts alone. Retain the higher rank for iron and gold,
the ordinary budget, the military emergency check and the threshold
for later stone technology. Use the actual research order.

## Selected cases

The four seats with the most qualifying queued observations before
Hafts were 56313 P2, 56318 P2, 56314 P2 and 56320 P1. Replace
`327899c62b` with `cfd3187f0e` on just that seat against the same
opponent as the quarry trial. All four first differences were Hafts
orders. At 20 minutes from the order, stone deliveries went from
2,607 to 3,113 and completed new towers from eight to nine. At
40 minutes stone went from 5,441 to 6,728, completions from 13
to 19 and worker deaths from 78 to 68. The army at that point fell
from 327 to 263, food deliveries fell from 94,509 to 87,115 and
the long-run raw military exchange fell on all four seats. One
win became an open game. These cases justify testing an economic
effect and checking its military cost on other maps.

## Registration for 56801–56824

Use the prior mirror at `a847ea817b` and `f5aeb018a3` in each seat
against the prior, all beginning in Prehistoric. Hold the games
through the end or 300 minutes. Keep unchanged seats and flag
any first change other than a Hafts order. Report both payment
times, stone deliveries, timing and number of tower foundations
and completions, pending guards short of stone and observed
coverage of metal crews in the following 5, 10, 20 and 40 minutes.
Compare army and civilian losses, food, metal, and Bronze timing.
Pay special attention to displacement of a military order and the
number of active stone workers.

Use the same paired whole-game measures as the quarry study.
Score wins, losses and open games at 150, 210 and 300 minutes.
Report mean and median of the map pairs and the change after
omitting each extreme, including both raw exchange and exchange
relative to usable production. Report a local gain separately
from any evidence of a stronger opening or stronger game.

## Decision on 24 fresh maps

Buy Hafts with one working quarry. The most repeatable result was
time to stone. **All 21 changed seats delivered a tower price sooner.**
The median saving was 37.8 seconds. Over the next 40 minutes, completed
towers rose from 129 to 142 and losses while mining gold or iron fell
from 80 to 30. The game results were close. A stronger army overall
and fewer exposed miners matter more for this decision than the single
win margin.

### What was paid for

Of 48 seats, 21 on 15 maps issued a different order. In every one the
first different trial command was successful research of Hafts (2050).
The median order was at 58.3 minutes. Fourteen crews had six workers,
three had seven, two had eight and the last two had ten and eleven.
Nineteen reference players also bought it, a median 14.5 minutes later.
Two never bought it. Across all 48 seats, purchases in Copper rose
from 24 to 36.

In 20 pairs the first technology spending report after the decision
showed 75 more food and 50 more wood spent. In the other pair, 56808
seat 1, the reference bought Hafts about ten seconds later in the
same accounting interval. This is an ordinary purchase.

* At the first change, two reference seats also trained a soldier
  missing from the trial orders. On 56818 seat 2 the same producer
  queued a Phalanx 10.2 seconds later. On 56802 seat 2 no equivalent
  Javelin order appeared before the common finish.
* On 56823 seat 1 an improvement also disappeared. A command with
  the same first parameter came 564 seconds later on a different
  object. That does not establish that the original order was filled.
* All 21 changed pairs reached Bronze. The mean arrival was 1.5
  seconds earlier and the median 12.3 seconds earlier. Twelve were
  earlier, seven later and two unchanged. The extremes were 63
  seconds earlier and 158 later.

### Funding and coverage

Take the last quoted tower price before research. Seventeen cost
175 stone, four cost 148. Start counting fresh stone at the research
order and ignore earlier stores for the first two rows below. The
balance row uses the first logged stock at or above the price. A
build is the first accepted order for a new tower anywhere. For
completion, follow new orders through changes in tower class.

| First event | Pairs | Mean seconds before / after | Median change in seconds | Earlier / tied / later |
| --- | ---: | ---: | ---: | ---: |
| One price delivered | 21 | 259.4 / 220.7 | −37.8 | 21 / 0 / 0 |
| Two prices delivered | 21 | 490.0 / 421.6 | −52.7 | 19 / 0 / 2 |
| Balance reaches price, starting short | 19 | 176.2 / 125.9 | −9.4 | 17 / 2 / 0 |
| First order | 21 | 234.0 / 239.4 | −9.2 | 16 / 2 / 3 |
| First completion | 21 | 370.4 / 362.7 | −17.8 | 14 / 2 / 5 |

The first order was later on average. In the largest delay, 56802
seat 2, the player already had 331 stone and needed 175. There
were armed towers at all six metal sites and both quarries. The
next towers were at farms after an alarm. On 56813 seat 2, the
reference ordered a tower after 58 seconds. The trial paid 175 for
range after 55 seconds, improving four existing towers, then ordered
a guard for five miners after 460 seconds. Keep the range purchase.

Every pair had 40 minutes of follow-up. Count a staffed metal site
when at least three workers are assigned to a deposit at least ten
tiles from home. Each report samples the current sites and records
whether any pending guard is short of stone. A single mine can appear
in several reports. Sum counts over seats in each arm.

| Minutes | Stone delivered | New orders | Completed | Reports short | Uncovered site observations | Enemy kills of land workers | Of which metal miners |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 4,636 → 5,323 | 21 → 27 | 15 → 14 | 85 → 77 | 231 → 224 | 17 → 8 | 2 → 0 |
| 10 | 10,675 → 11,633 | 43 → 46 | 32 → 39 | 161 → 132 | 339 → 323 | 46 → 27 | 12 → 0 |
| 20 | 23,081 → 25,492 | 83 → 86 | 72 → 75 | 264 → 207 | 433 → 370 | 174 → 105 | 26 → 8 |
| 40 | 52,638 → 56,989 | 135 → 147 | 129 → 142 | 431 → 268 | 461 → 385 | 492 → 283 | 80 → 30 |

The 40-minute totals come from 1,648 reports in each arm. Staffed
metal observations were virtually unchanged at 7,590 and 7,588.
Uncovered sites without a planned tower fell from 334 to 263.
Mean assigned quarry workers per report rose from 8.87 to 9.02.
Reports with a funded guard still pending rose from 300 to 400.
These are town requests. Only four of those 400 reports had any
staffed metal site without a guard or foundation in range. Do not
count the other 396 as stalled work on exposed mines.

Among the 263 uncovered site observations with no planned tower,
247 had less stone in store than one tower cost, down from 315 of
334. Of those 247, 203 were in Copper. Of the remaining 16 with
enough stone, 11 had no town request and five had a request.
Three of the five received an outpost order within four seconds.
The next question is how early a town can staff a quarry and which
purchases compete for that first tower.

| Minutes | Food delivered | Metal delivered | Land workers | Army | New infantry, archers and cavalry | New siege units |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 38,595 → 38,767 | 27,474 → 27,599 | 2,688 → 2,697 | 645 → 660 | 71 → 64 | 2 → 2 |
| 10 | 83,259 → 83,016 | 55,763 → 56,110 | 2,954 → 2,967 | 681 → 695 | 235 → 202 | 2 → 2 |
| 20 | 192,367 → 191,969 | 117,422 → 118,626 | 3,490 → 3,462 | 969 → 976 | 1,024 → 832 | 16 → 31 |
| 40 | 478,439 → 484,341 | 253,672 → 255,394 | 3,552 → 3,641 | 1,244 → 1,323 | 2,405 → 2,041 | 68 → 70 |

Workers exclude boats. The army columns count living forces at the
last sample. New orders count accepted units by class using the
queue increase. The 40-minute army grew in 14 of the 21 pairs while
16 queued fewer ordinary troops. A standing force and the number
trained over a period answer different questions.

### Full games

Compare each seat to the same side of the mirror at the last common
sample, then average both seats per map. Intervals resample 24 maps
10,000 times. The last column shows the range of means obtained by
dropping any one map. Later fights can change every measure.

| Per seat | Mean change | Median | Higher / lower maps | 95% interval | Drop one map |
| --- | ---: | ---: | ---: | ---: | ---: |
| Land workers | +14.5 | 0 | 10 / 5 | +2.3 to +27.6 | +11.3 to +17.4 |
| Army | +8.8 | +0.8 | 13 / 2 | +0.6 to +17.3 | +6.7 to +11.2 |
| Land citizen combat deaths | −38.6 | −3.2 | 2 / 12 | −63.3 to −17.4 | −41.0 to −31.1 |
| Iron and gold | +1,545 | +127 | 12 / 3 | −247 to +3,573 | +828 to +2,067 |
| Deposits less stock growth | +635 | 0 | 10 / 5 | −3,172 to +5,174 | −1,063 to +1,650 |
| Military exchange | +1,169 | 0 | 8 / 7 | −1,440 to +3,961 | +328 to +1,772 |
| Production-adjusted exchange | +1,302 | 0 | 8 / 7 | −2,359 to +4,970 | +370 to +2,285 |

Mean stone deliveries rose by 572. Stored wood fell by 510. Own
military losses at list price fell by 758 and enemy losses rose
by 412. The two seats on 56816 moved in opposite directions.
Seat 1 lost a win, 138 workers and 99 troops. Seat 2 gained a win,
152 workers and 101 troops. On 56802 and 56807 the second seat went
from defeat to unfinished. On 56813 seat 1 a win became unfinished.

At minutes 150, 210 and 300 the trial had 5/5/38, 16/13/19 and
20/19/9 wins, losses and unfinished seats. The reference finished
21/21/6. There is no clear improvement in wins.

### Evidence

* [Research and crew](results/classic_pace_hafts_research.csv),
  [first command lists](results/classic_pace_hafts_orders.csv),
  [payments and later orders](results/classic_pace_hafts_payment.csv)
  and [time to stone](results/classic_pace_hafts_stone.csv).
* [Quarry and mine observations](results/classic_pace_hafts_quarries.csv)
  at 5, 10, 20 and 40 minutes. The row marked 300 uses the common
  finish. [Combat losses by job](results/classic_pace_hafts_jobs.csv),
  [uncovered sites](results/classic_pace_hafts_missing.csv) and
  [town requests](results/classic_pace_hafts_requests.csv).
* [Games](results/classic_pace_hafts_games.csv),
  [paired seats](results/classic_pace_hafts_effects.csv),
  [outcomes](results/classic_pace_hafts_outcomes.csv)
  and [map statistics](results/classic_pace_hafts_summary.csv).

## Check with local hunting enabled

Replay 56801 P1, 56802 P2, 56807 P2 and 56810 P1 through 135
minutes on the pinned data with the local hunting policy in both
tested seats. Compare `b648213685` and `e04fb1f5dd` against the same
opponent. Three changed. In all three, the first tower price arrived
sooner and so did the first tower order, by 15, 55 and 139 seconds
respectively. In 40 minutes the number of new towers completed in
those three seats went from 17 to 21, short reports from 58 to 42,
and deaths while mining gold or iron from seven to six. All land
worker losses in those windows rose from 59 to 67.

All four games in each version remained open at the cap. The three
changed seats finished with 21, five and 73 fewer workers. In 56810
the first 40 minutes saw just three additional deaths but by the cap
there were 53 more. The army in the four pairs was smaller by 8.5
on average. Mean military exchange improved by 3,338. These cases
were selected from the earlier comparison for their first-tower
timings. The stone and tower effect held on the new policy. The
large gains in surviving workers did not. Retain the purchase and
check defense separately on new maps.

[Paired replays](results/classic_pace_hafts_replay.csv),
[stone](results/classic_pace_hafts_replay_stone.csv),
[guard observations](results/classic_pace_hafts_replay_guards.csv)
and [jobs](results/classic_pace_hafts_replay_jobs.csv).

## Can Hafts start while Copper is already paid for?

Try the same six workers in Stone only after Copper is paid
(`c0451e091d`), then try three (`60dc65001d`). Compare each with
`e04fb1f5dd` through minute 95 on six selected seats from the
same maps. The three and six worker versions played
[identically](results/classic_pace_hafts_early_identity.csv).
Extra logging reproduced each game after dropping the observer lines.

Of [27 budget reviews](results/classic_pace_hafts_early_quotes.csv),
19 protected Irrigation, six lacked food and one lacked wood.
These are repeated observations. Even a crew of one can appear
in the log because the quote is checked separately from eligibility.

Only 56802 P1 [changed an order](results/classic_pace_hafts_early_effects.csv).
Hafts moved 345 seconds earlier, just eight seconds before
[Copper](results/classic_pace_hafts_early_ages.csv). The town gathered
190 stone in five minutes instead of 133. Its next
[tower order](results/classic_pace_hafts_early_stone.csv) came
104 seconds earlier and construction finished 88 seconds earlier.
Both versions completed six towers in 40 minutes and gathered
2,185 stone by the last shared sample. Bronze arrived 80 seconds
later and the final army fell from 82 to 60.

Keep the six-worker rule from Copper. The earlier window had little
room to help without competing with Irrigation.
