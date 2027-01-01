# Classic with defended mines, war rafts and upgraded artillery

## Frozen comparison

On 31 December 2026, before the first run, choose 32 fresh starts,
61701–61732, and keep the five games per map from the
[previous comparison](CLASSIC_RELEASE_COLUMNS.md). Use the
same paid PGO executable, data stamps, Classic permissions, random
civilizations, Prehistoric start and alternating pairs of Low and
High resources. The paid baseline remains fixed. Compare these
revisions together on this panel.

| Role | Revision |
| --- | --- |
| Current | `a2c3e6b0c6` |
| Previous | `3098eb7f38` |
| Fixed | `a42fb5d22b` |

Run a previous mirror, a substitution of each seat against the
previous opponent and both seats against the fixed opponent. End
on defeat or 300 game minutes. Keep all results, including ties,
early endings and towns that never use any new feature. Preserve
interrupted games and identify those maps separately.

The primary comparison uses wins minus losses from the two games
against the previous policy per map at minute 300. A draw or an
unfinished game contributes zero. Report win, loss and open
counts at minutes 150, 210 and 300, map signs, mean, median,
sensitivity to removing each map, a two-sided sign test and a
descriptive bootstrap interval over maps. Report the fixed opponent
and resource splits separately.

Compare each changed seat with the same seat in the previous
mirror through their last common sample. Average both seat
differences before summarizing maps. Show worker deaths, workers,
military strength and army size, metal, receipts by resource,
unspent wood, spending, raw exchange and exchange adjusted for
income. Review the worst losses and age transitions.

Use the following measures to interpret the result. They are
secondary and overlap.

* Compare fishing receipts and enemy kills of fishing boats
  through minute 90. Count [priority purchases](CLASSIC_WAR_RAFT.md)
  and actual launches on the current side.
* Check assignments at [covered mines](CLASSIC_GUARDED_METAL.md),
  new tools and metal receipts. Standard permissions still grant
  garrison credit. The [paid crew comparison](CLASSIC_MINE_CREWS.md)
  studies the setting without grants separately.
* Count batteries, live conversions to [Trebuchets](CLASSIC_TREBUCHETS.md),
  escort upgrades and holds for the [Middle Age](CLASSIC_MARCH_TIMING.md).
  Measure tower losses, buildings destroyed and own troop losses
  over complete ten-minute intervals from departure. Include
  towns with no departures when counting how often armies launch.
* Check whether the new policy keeps the game running without
  interruptions. Show the original errors and any corrected runs
  separately.

This measures the whole release, including the other changes since
`3098eb7f38` in the [release ledger](CLASSIC_RELEASES.md).
Use the individual studies to isolate decisions.

## Result on the frozen maps

The release won **35–20 with nine games open** against the previous
release at minute 300. Nine maps favored it over both seats, none
favored the previous release and 23 tied. All 160 games finished
their assigned runs without an AI error. No map needed a rerun or
an exclusion. The fixed opponent also lost more often.

| Opponent | Minute | Wins | Losses | Open | Maps ahead / tied / behind |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 10 | 6 | 48 | 6 / 24 / 2 |
| Previous | 210 | 29 | 15 | 20 | 14 / 15 / 3 |
| Previous | 300 | 35 | 20 | 9 | 9 / 23 / 0 |
| Fixed | 150 | 13 | 3 | 48 | 11 / 20 / 1 |
| Fixed | 210 | 33 | 10 | 21 | 20 / 11 / 1 |
| Fixed | 300 | 37 | 14 | 13 | 18 / 13 / 1 |

At minute 300 the mean result per seat against the previous release
was +0.234 and the map median was zero. The two-sided map sign test
gave p = 0.00391. The descriptive 95% bootstrap interval was +0.109
to +0.375. Removing any one map left the mean between +0.210
and +0.242. Against the fixed opponent, the mean was +0.359,
median +0.5 and interval +0.219 to +0.500.

| Opponent at 300 | Resources | Wins | Losses | Open | Maps ahead / tied / behind |
| --- | --- | ---: | ---: | ---: | ---: |
| Previous | Low | 19 | 7 | 6 | 7 / 9 / 0 |
| Previous | High | 16 | 13 | 3 | 2 / 14 / 0 |
| Fixed | Low | 21 | 4 | 7 | 12 / 4 / 0 |
| Fixed | High | 16 | 10 | 6 | 6 / 9 / 1 |

High remains a less convincing result. A tied map can include two
decisive games won from opposite positions. The [open games](results/classic_pace_batteries_open.csv)
also vary widely. On 61712 in seat one the new policy had 17 workers
and six soldiers at the limit. The previous opponent had 133 and 61.
Both unfinished games on 61709 ended with more troops on the new side.

[Games](results/classic_pace_batteries_games.csv) ·
[Map scores](results/classic_pace_batteries_margins.csv) ·
[Outcomes](results/classic_pace_batteries_outcomes.csv)

## Same seat at the last common sample

The previous and current columns average the 64 seats. The change
columns summarize 32 maps, each averaging the changes in both seats.
A positive worker death difference is worse.

| Measure | Previous | Current | Mean change | Median change | Higher / lower |
| --- | ---: | ---: | ---: | ---: | ---: |
| Land workers | 107.7 | 131.9 | +24.2 | +27.5 | 24 / 8 |
| Land worker combat deaths | 149.2 | 109.8 | −39.4 | −51.5 | 9 / 23 |
| Army | 53.6 | 71.6 | +18.0 | +8.8 | 24 / 8 |
| Strength | 2,880,405 | 3,150,469 | +270,065 | +196,818 | 19 / 13 |
| Food | 77,433 | 82,310 | +4,877 | +3,811 | 21 / 11 |
| Gold | 21,051 | 22,614 | +1,562 | +838 | 20 / 12 |
| Iron | 21,346 | 22,948 | +1,602 | +1,525 | 24 / 8 |
| Combined metal | 42,398 | 45,562 | +3,164 | +2,725 | 22 / 10 |
| Stone | 9,681 | 10,702 | +1,021 | +1,020 | 27 / 5 |
| Wood | 39,860 | 41,194 | +1,334 | +1,009 | 19 / 13 |
| Stored wood | 13,598 | 14,403 | +805 | +532 | 17 / 15 |
| Deposits less stock growth | 119,792 | 125,620 | +5,827 | +6,593 | 24 / 8 |
| Military exchange | −1,246 | +1,893 | +3,138 | +1,616 | 18 / 14 |
| Exchange adjusted for income | −3,073 | +4,998 | +8,071 | +4,418 | 21 / 11 |
| Relative exchange excluding wood stock growth | −3,057 | +5,173 | +8,230 | +4,762 | 21 / 11 |
| Relative exchange excluding all stock growth | −2,415 | +2,823 | +5,239 | +2,191 | 21 / 11 |

The original label on the last row said wood. The calculation
deducted growth across all five resources. For each one, subtract
only positive growth up to the amount delivered. Both versions of
the calculation favor the release. See the
[seat values](results/classic_pace_batteries_bank.csv) and
[map estimates](results/classic_pace_batteries_bank_summary.csv).

Extra receipts excluding wood averaged 9,062. Total deposits grew by
10,395 and stock growth by 4,568. Deposits less stock growth estimate
spending out of new income. In raw combat, own
losses fell by 1,749 and enemy losses rose by 1,389. The strategic
comparison values losses relative to the economies funding replacements.

[Paired observations](results/classic_pace_batteries_cases.csv) ·
[Seat differences](results/classic_pace_batteries_seats.csv) ·
[Map statistics](results/classic_pace_batteries_measures.csv)

### Where the lead appears

At minute 60 the new policy had 4.4 more land workers and 401 more
food deposited per seat, but 2.8 fewer troops and 77 less metal.
By minute 75 both deficits had reversed. The average gains were
2.2 troops and 193 metal. At 120 they were 9.5 troops and 661 metal.
Only 25 maps still had both matched seats then. Later observations
increasingly select games that stayed competitive.

For each seat, stop the age clock at 150 minutes or the earlier end.
Count a missing arrival at that limit. In seconds, positive means faster.

| Age | Previous arrivals | Current arrivals | Mean seconds | Median seconds |
| --- | ---: | ---: | ---: | ---: |
| Stone | 64 | 64 | 0 | 0 |
| Copper | 64 | 64 | −50 | −32 |
| Bronze | 63 | 64 | +48 | +23 |
| Dark | 58 | 58 | +147 | +13 |
| Middle | 45 | 49 | +210 | +95 |
| Renaissance | 39 | 40 | +154 | +51 |
| Imperial | 23 | 26 | +135 | +21 |
| Industrial | 9 | 14 | +101 | 0 |

The Copper delay is a cost worth tracking. On these maps, the later
metal and food gains came with a recovery in the Bronze timing.

[Age pairs](results/classic_pace_batteries_arrivals.csv) ·
[Timing](results/classic_pace_batteries_timing.csv) ·
[Common samples](results/classic_pace_batteries_progress.csv) ·
[Changes by minute](results/classic_pace_batteries_gains.csv)

### Outliers worth replaying

* Both positions on 61721 lost ground relative to the mirror. Across
  seats this was the worst metal result (−7,512) and raw exchange
  (−12,198). Seat one still won against the previous opponent.
  Seat two lost, with 174 additional worker deaths and 6,242 less metal.
* On 61715 seat two lost 284 more workers in combat and deposited
  12,093 less metal. Seat one won with no increase in worker deaths.
* On 61730 seat one delivered 13,776 less metal and spent just 259
  less. Seat two delivered 26,024 more metal with 813 fewer worker
  deaths, yet lost 6,745 in raw exchange relative to the mirror.
  Both games reached the limit. The median worker gain and death
  reduction across maps survive this large swing.

## What changed in the water

By 90 minutes, the two sides' fishing boat losses went from roughly
equal to a net advantage of 117 for the new AI. **Its own losses
increased.** Look at both sides before giving the fleet a defensive job.
Use the shorter matched sample for three seats that ended before 90.

| First 90 minutes | Previous | Current |
| --- | ---: | ---: |
| Paid fishing boat orders | 1,238 | 1,278 |
| Fishing boat minutes | 53,889 | 56,760 |
| Food deposited by fishing boats | 357,281 | 372,753 |
| Own fishing boats sunk by enemies | 352 | 415 |
| Losses per 100 boat minutes | 0.65 | 0.73 |
| Enemy fishing boats sunk | 348 | 532 |
| Of those, sunk by Stone war rafts | 16 | 70 |

Count a boat at each half-minute sample until the next sample or
cutoff. Fish deposits grew on 23 maps, fell on nine and gained a
median 181 per seat. Enemy boats sunk less own losses improved on
19 maps, worsened on 11 and tied on two. The mirror can contribute
different numbers for opposite seats because each has its own cutoff.

Of 73 fresh Stone war rafts launched on the new side through minute
90, 58 had explore as their first accepted command recorded with
the raft first in the list. Fifty dealt damage. Five hit a unit that
had struck a friendly fishing boat in the previous 60 seconds. This
checks the same attacker ID. It misses deterrence and attacks that
stopped an enemy before it could fire. It covers the original hull,
ending at its replacement on upgrade. There is no equivalent launch
trace on the previous side.

Across the full matched periods the priority rule set money aside in
51 towns and paid in 43. Including ordinary payments, 40 previous and
59 current towns ordered a Stone war raft. Current towns ordered 75
and launched 74. The first order moved from minute 42.4 to 29.4 at
the median of buyers. Full-period fish deposits were 636,627 and
629,888. The early fishing lead did not last.

[Fishing exposure](results/classic_pace_batteries_coasts.csv) ·
[Policy use and payment times](results/classic_pace_batteries_policies.csv)

## Mines and upgrades

In 45 towns, 469 distinct workers received 531 assignments to 79
covered mines after danger. Count each patch once per town. The
policy also withheld assignments in 36 towns. The logs record
orders, so the metal figures above remain the test of actual income.

| Paid research | Previous buyers | Current buyers | Median minute among previous / current buyers |
| --- | ---: | ---: | ---: |
| Hardened Chisel | 62 | 62 | 72.8 / 68.6 |
| Shaft Mining | 46 | 52 | 105.4 / 101.9 |
| Pikeman upgrade | 41 | 50 | 108.0 / 103.9 |
| Trebuchet upgrade | 44 | 52 | 110.1 / 103.2 |

The special purchase for existing siege fired in ten towns, the
escort purchase in eight. Three held a column for Middle and two
logged a departure after research. A whole-release result cannot
settle a decision encountered three times.

## Formed attacks and losses to towers

Both releases sent at least one formed land attack in 55 of 64 towns.
The new policy launched more often from that same total.

| Formed attacks | Previous | Current |
| --- | ---: | ---: |
| Requests | 394 | 400 |
| Stalls | 101 | 70 |
| Departures | 209 | 248 |
| Departures with fewer than two guns | 24 | 36 |
| Departures with at least four guns | 67 | 71 |
| Complete ten-minute observations | 195 | 234 |
| Troops in those observations | 6,113 | 7,249 |
| Of those, guns / guns hitting a target | 537 / 489 | 625 / 544 |
| Troops lost / guns lost | 4,077 / 332 | 3,914 / 321 |
| Buildings destroyed | 1,044 | 1,532 |
| Of those, towers / farms | 211 / 475 | 274 / 725 |
| Enemy citizens killed | 2,010 | 2,850 |
| Raw military exchange | +17,210 | +84,220 |

Count the departing roster for ten minutes after it sets out,
following replacements. These windows can overlap. The raw loss
fraction fell from 66.7% to 54.0% while buildings destroyed per
departure rose from 5.35 to 6.55. The town-wide exchange reported
earlier counts a loss just once.

[Orders](results/classic_pace_batteries_orders.csv) ·
[Requests](results/classic_pace_batteries_requests.csv) ·
[Ten-minute observations](results/classic_pace_batteries_marches.csv) ·
[Map totals](results/classic_pace_batteries_summary.csv)

Use the [contact reader](../../tools/classic_ai/pilots/recovery/column_support.py)
on the [tower casualties](results/classic_pace_batteries_towers.csv).
Keep the most recent qualifying departure for each death. This
removes 12 and 37 overlaps from 786 and 826 roster deaths.

| Status of the departing guns | Previous | Current |
| --- | ---: | ---: |
| None departed | 58 | 106 |
| Already lost all guns | 88 | 48 |
| At least one alive, no hit yet | 65 | 68 |
| Last hit over 30 seconds ago | 40 | 39 |
| Hit a target in the last 30 seconds | 523 | 528 |
| Total unique tower deaths | 774 | 789 |

A hit in the same 30 seconds was within 12 tiles for 554 and 540
victims. The killing tower itself took a hit for 109 and 173.
These last two counts can overlap and include shots in flight.

The most conspicuous remaining problem is leaving without guns.
Three maps account for 64 of 106 such deaths on the new side.
Start with 61706 (28), 61730 (19) and 61717 (17). Both sides of
61706 won their games despite those deaths. Check the actual target,
the available artillery and the next orders before tightening
departure requirements for every attack.
