# Fill gaps in the map before scouting farther away

The [Copper tower comparison](CLASSIC_FRONTIER_TOWERS.md) produced
an instructive loss of ground on 58618 seat two. In both replays
the opening dog visited the same 18 survey destinations, last at
(46,90), and died at 32:55. By minute 65 each reported the same
five iron deposits, including two already full and two controlled by
enemies. A sixth at (53,93) appeared on the reference report at 66
and the new report at 98½. Both put workers on it quickly. Earlier
discovery is worth testing separately from staffing.

## The change

When an existing land explorer needs orders in Copper or Bronze,
count assigned miners. If either metal has fewer than three full
crews and the town has no threat or home alarm, try the same local
survey as the opening dog. Use an unexplored grid point on connected
land within 40 tiles of the town. Skip recent destinations, known
enemies, recent danger and unreachable destinations. If the first
candidate fails, use ordinary exploration.

No new purchases or worker orders. The scout knows there is a
shortfall. It has no knowledge of the positions of unseen resources.
The printed resource identifies which crew is shorter. It says
nothing about the contents of the destination.

## Selected games

From the [reference supply reports](results/classic_pace_scan_opportunities.csv)
on 58601–58624, select a seat if a metal site appeared more than
seven minutes after Copper and before minute 105 within 45 tiles
of town, subsequently had at least three workers by minute 120 and
there had been an accepted single-unit exploration order from Copper
before Dark and up to first report. This screen includes possible
worker and ship orders. The policy applies only to land explorers.
Check all seven starts, including those with no opportunity to
redirect a scout. Play to 120 minutes on the new Copper rules.

The [three accepted moves](results/classic_pace_scan_moves.csv)
changed two seats. The other five matched. Below are the first
[reports and staffing times](results/classic_pace_scan_mines.csv)
for the selected iron sites. Times are in minutes. A tower counts
when its reported range covers the site. The earlier appearance of
a deposit in the resource manager requires discovery and access.
The report cannot identify which unit first saw that tile.

| Seed and seat | First report | Six workers | Tower | Iron from site | Total iron | Reached Middle |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 58618 P2 | 98.5 → 72.5 | 103 → 72.5 | 105.5 → 75.5 | 779 → 2,565 | 9,970 → 11,951 | 113.9 → 101.9 |
| 58623 P1 | 75 → 54 | 77 → 55 | 80 → 63.5 | 2,184 → 3,175 | 11,562 → 13,952 | 106 → 101.7 |

Across [all seven seats](results/classic_pace_scan_pilot.csv)
the mean changes were +750 metal, +2,185 resources used, +1,379
military exchange and +1,662 after accounting for relative income
and stored wood. Worker deaths fell by 3.43 per seat and military
count fell by 0.71. **Every median change was zero.** These cases
were selected for the presence of an exploitable deposit. Compare
[all sites](results/classic_pace_scan_sites.csv) with the target.

On 58618 seat two, the army count at 120 fell from 95 to 45. From
the [first changed command](results/classic_pace_scan_windows.csv)
until the common cutoff the smaller remaining army had lost 154
soldiers against 136, but killed 234 instead of 168. Enemy workers
killed rose from six to 88 and own workers lost fell from 21 to
three. Military exchange went from −680 to +3,895. On 58623 the
army count rose from 49 to 94. Own worker losses fell from eight
to two, but enemy worker losses also fell, from 174 to 114.
Exchange went from −2,630 to +2,445. All seven games were still
running at the cutoff.

## Independent comparison on 58901–58924

Compare `9943aecba5` with `762aeef39a` under the same
[settings](CLASSIC_FRONTIER_TOWERS.md). Keep the Copper tower and
guard assignment rules on both sides. Leave the new push and
spare producer trials out. Use one reference mirror and both
trial seats against the reference per new map. Start in Prehistoric
and stop at the result or minute 300.

Check the first different order, which deposits were reported and
when, active crews, tower cover, first deliveries, wood storage and
actual credited metal through minutes 90 and 120. Distinguish
earlier appearances from previously unused mines. Check discarded
destinations as well as successful trips. Count changes out of
all 48 seats. Report all wins and losses at 150, 210 and 300,
paired by seat on each map. Average the seats before estimating
means, medians, intervals and the effect of leaving out one map.
Use the common cutoff for citizen deaths, military strength and
exchange, resource use and exchange adjusted for income. Do not
preselect on the presence of a late deposit in this comparison.

## Follow the difficult start to the result

Repeat 58618 P2 through 300 minutes. The [short and long
replays](results/classic_pace_scan_verified.csv) match through
minute 120 on both sides. The control and the new scout match
for the first 4,745 recorded ticks, 3,403 commands and 270 player
samples before the move at 67:23.

The [control](results/classic_pace_scan_replay.csv) timed out.
The new scout won at 250:39. At 250:30 it had 64 more workers,
three more troops, 99 fewer civilian combat deaths and 8,228 more
metal. Deposits rose 56,722, but most of that remained in storage.
Resources used rose only 1,035. Military exchange rose from −2,560
to +21,145. Exchange adjusted for usable income rose 31,687.

The two versions in this comparison both include the experimental
second tower on working mines. The [vacant mine decision](CLASSIC_FRONTIER_TOWERS.md)
retains the reference priority for working mines. Recheck the scout
on that policy before combining them.

## Fresh results

Leave this particular survey off. It changed three of 48 seats.
Four destinations were accepted. Each point became explored 9–50
seconds later, with the scout getting within four tiles. The log
cannot tell which unit revealed the point. The rule discarded
one further destination because of an enemy. The extra position
traces matched all commands and samples through minute 120 on
those three starts.

At minutes 90 and 120 the trial had **four more reported deposits**
across the changed seats. None had a paying crew or a tower by
minute 120. The four that were absent from the reference by then
were at least 30 tiles from any of that player's new destinations.
Even the nearest deposit first reported after a survey order was
17 tiles away. This evidence does not attribute a discovery to
the scout.

| Seat at minute 120 | Reported mines | Mines delivering | Metal change | Wood in storage change | Resources used change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 58901 P1 | 7 → 8 | 5 → 5 | +205 | +15 | −4,377 |
| 58905 P2 | 8 → 11 | 6 → 6 | +650 | +1,586 | +1,048 |
| 58908 P2 | 11 → 11 | 7 → 7 | +15 | +13 | +4,244 |

Totals use all metal receipts. The unassigned portion, 37 to 69
per seat, was identical in each pair. Through minute 90 the metal
differences were +72, −129 and zero in the same order.

| Cutoff | Wins | Losses | Unresolved | Mean change in win rate | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| 150 | 5 | 5 | 38 | 0 | 0 |
| 210 | 18 | 20 | 10 | −4.2 points | 0 |
| 300 | 24 | 23 | 1 | +2.1 points | 0 |

At 300 the interval for the paired win rate change spans −6.25 to
+12.5 points. 58908 P2 went from a loss at 297:12 to a win at
293:22, with no new paying mine at 120. On 58905 P2 an open
game became a loss at 170:06. On 58901 P1 a loss at 254:35
became a loss at 171:29.

The common-end map means were +102 metal, +181 used, −421 wood
stored, −1.9 workers, +1 military, +3.8 civilian combat deaths,
−233 military exchange and +218 for exchange adjusted for
production after stock growth. All medians were zero. Removing
one map gives a mean metal change between −364 and +301 and
a mean use change between −635 and +541. This is weak evidence
for the exploration rule. A better test would ask which reachable
and defensible jobs are still unknown and whether the scout can
reveal one soon enough to put a crew there.

[Decisions and discards](results/classic_pace_scout_recheck_destinations.csv) ·
[Survey orders](results/classic_pace_scout_recheck_orders.csv) ·
[Receipts](results/classic_pace_scout_recheck_timing.csv) ·
[Site history](results/classic_pace_scout_recheck_sites.csv) ·
[First changes](results/classic_pace_scout_recheck_starts.csv) ·
[Short windows](results/classic_pace_scout_recheck_windows.csv) ·
[Final reports](results/classic_pace_scout_recheck_endpoints.csv) ·
[Games](results/classic_pace_scout_recheck_games.csv) ·
[Matched seats](results/classic_pace_scout_recheck_effects.csv) ·
[Outcomes](results/classic_pace_scout_recheck_outcomes.csv) ·
[Estimates](results/classic_pace_scout_recheck_summary.csv)
