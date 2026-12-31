# Classic after fishing, paid advances and formed attacks

## Frozen comparison

On 31 December 2026, before the first game, freeze the policies
below. The question is whether the combined changes improve
Classic over [the defended metal release](CLASSIC_RELEASE_CLAIMS.md).
The human game on that map used an earlier build. It motivates
the tests and contributes no matches to this comparison.

| Role | Revision | Reason |
| --- | --- | --- |
| Current | `3098eb7f38` | Includes [fishing routes](CLASSIC_FISHING_TRIPS.md), [tower exits](CLASSIC_TOWER_EXITS.md), [paid advances](CLASSIC_INTERRUPTED_ADVANCE.md), [training sites](CLASSIC_TRAINER_APPROACH.md), [recruit expiry](CLASSIC_RECRUIT_EXPIRY.md), [reserve troops](CLASSIC_RESERVE_COLUMNS.md), [siege](CLASSIC_ESCORT_PURCHASES.md) and [recalls](CLASSIC_ALARM_RECALL.md) |
| Previous | `2b8e411853` | The release compared with the game-seven policy on seeds 59601–59632 |
| Fixed | `a42fb5d22b` | The same [paid baseline](CLASSIC_PAID_UPGRADES.md) used there |

Keep the paid PGO executable, data, permissions, configuration
and scoring from the release comparison. The executable SHA-256
is `aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.
The data and language stamps are `a278a638706f95e4` and
`78dadc79d9427c8b`. All players use ordinary Classic reports
and garrison credit. They pay for upgrades. Log deposits and
spending. Start in Prehistoric with random civilizations on
61001–61032, 16 Low and 16 High. Run the previous mirror,
replace one side at a time and play both sides against the fixed
opponent. Preserve every game through victory or minute 300.

Count wins less losses on both sides of each map against the
previous policy. Report actual wins, losses and unfinished games
at 150, 210 and 300. Treat the map as one observation. Keep ties
and use zero margin for unfinished games. Show resource splits,
mean, median, map sign test, leave-one-map-out range and
descriptive map bootstrap intervals. Keep the fixed comparison
separate. Flag any invalid blocks, preserve the original records
and distinguish any corrected reruns.

At matched times check delivered metal, income net of stock
growth, banked wood, land workers, army, worker deaths and
military exchange both raw and adjusted for production. Inspect
the largest losses. Also check age arrivals, actual siege at
departure, home recalls and whether armies reached enemy
workers and buildings. These help interpret the outcome. The
predefined test of strength remains the map margin at minute 300.

## Result on the frozen maps

The release won 30, lost 25 and left seven open against the
defended metal release. The difference is uncertain. Seven maps
favoured the new release, three favoured the previous one and
**all 21 ties were split decisions**. Counting wins without
switching seats would have given two very different answers.
As player one it went 20–7 with four open. As player two it
went 10–18 with three open.

Keep [all 160 games](results/classic_pace_release_columns_games.csv).
The previous opponent exceeded its Lua instruction budget on
61010 at 16,278,461 ms. Exclude the entire block of five from
the comparison, including the other four completed games.
A [separate replay with the budget fix](CLASSIC_TURN_BUDGET.md)
gave the previous opponent a win and produced a split decision
on that map. Folding those two seats in would give 31–26 with
seven open. The table uses the original 31 clean maps throughout.
An open game contributes zero even when a side has no workers.

| Opponent | Minute | Wins | Losses | Open | Better / tied / worse maps |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 6 | 3 | 53 | 4 / 26 / 1 |
| Previous | 210 | 23 | 18 | 21 | 10 / 15 / 6 |
| Previous | 300 | 30 | 25 | 7 | 7 / 21 / 3 |
| Fixed | 150 | 9 | 2 | 51 | 7 / 24 / 0 |
| Fixed | 210 | 25 | 7 | 30 | 16 / 15 / 0 |
| Fixed | 300 | 32 | 11 | 19 | 18 / 13 / 0 |

| Opponent at 300 | Low W / L / open | High W / L / open | Mean | Median | Sign test | 95% bootstrap | Omit any map |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 13 / 14 / 3 | 17 / 11 / 4 | +0.081 | 0 | 0.34375 | −0.048 to +0.226 | +0.050 to +0.117 |
| Fixed | 15 / 6 / 9 | 17 / 5 / 10 | +0.339 | +0.5 | 0.00000763 | +0.226 to +0.452 | +0.317 to +0.350 |

A [map margin](results/classic_pace_release_columns_margins.csv) is the
mean of the two results, each worth +1, 0 or −1. The two-sided
sign test drops tied maps. The [outcome table](results/classic_pace_release_columns_outcomes.csv)
uses 10,000 resamples of whole maps with replacement, seed 48001.
The 15 Low and 16 High maps give little precision within either
split. See [both sides of the open games](results/classic_pace_release_columns_open.csv).
The fixed comparison establishes an advantage over the older
policy. It cannot resolve the size of this particular release's gain.

## What changed at matched times

Compare each game against the previous policy with its own seat
of the previous mirror through their last common half-minute
sample. Average the two changes on a map before computing medians.
The 62 substitutions give 31 map observations. Keep
[the paired inputs](results/classic_pace_release_columns_cases.csv),
[per-seat changes](results/classic_pace_release_columns_seats.csv) and
[all measures](results/classic_pace_release_columns_measures.csv).

| Metric | Previous | Current | Mean change | Median change | Maps up / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Food delivered | 84,589 | 88,679 | +4,090 | +5,860 | 20 / 11 |
| Iron delivered | 24,585 | 25,203 | +618 | +470 | 18 / 13 |
| Gold delivered | 24,260 | 25,261 | +1,001 | +191 | 16 / 15 |
| Metal delivered | 48,845 | 50,464 | +1,619 | +436 | 17 / 14 |
| Wood delivered | 45,433 | 45,022 | −411 | −1,351 | 12 / 19 |
| Banked wood | 16,137 | 15,898 | −239 | +590 | 17 / 14 |
| Deliveries less stock growth | 135,305 | 139,073 | +3,768 | +1,521 | 17 / 14 |
| Land workers | 114.2 | 120.9 | +6.7 | −2.5 | 14 / 17 |
| Army | 60.1 | 65.2 | +5.1 | +3 | 17 / 14 |
| Worker combat deaths on land | 138.6 | 141.3 | +2.6 | +17 | 17 / 14 |
| Military exchange | −25 | −1,698 | −1,673 | +233 | 16 / 15 |
| Exchange adjusted for production | −733 | −12 | +721 | +1,261 | 17 / 14 |
| Adjusted after stock growth | −80 | −267 | −187 | +818 | 18 / 13 |

The increase in deliveries came from food and metal. The extra
wood in the median bank is a reason to check spending separately.
Average and median give opposite readings on surviving workers and
military exchange. None of these figures alone establishes that
the new combat decisions are stronger.

At minute 90 all 62 matched seats were still available. Average
metal was up 302, deliveries less stock growth up 854 and land
workers up five. At minute 150 only 44 seats remained. See
[the samples](results/classic_pace_release_columns_progress.csv) and
[time splits](results/classic_pace_release_columns_gains.csv).
Both policies reached Bronze in all 62 paired observations,
with a median seven seconds earlier for the new one. By the earlier
of minute 150 or the common end, 59 reached Dark on each policy,
54 versus 52 reached Middle, and 42 versus 44 reached Renaissance.
For the [map averages](results/classic_pace_release_columns_timing.csv)
a missing [arrival](results/classic_pace_release_columns_arrivals.csv)
takes the observation limit. The paired median includes only seats
where both arrived.

The three negative maps had different failure patterns.

* On 61014 both sides lost. Player one lost 25,625 more in raw
  exchange and had 101 fewer land workers. Player two finished
  21,967 metal and 150 workers behind its mirror.
* On 61015 player one lost 257 additional workers in combat
  and had 14,130 less metal. Player two held 16 more troops
  and delivered 7,818 more metal but ran out of time.
* On 61018 player one reached the cap with 18,243 less metal.
  Player two lost despite improving raw exchange by 1,445.
  It had 90 fewer workers and 6,245 less metal.

These are differences from the same seat in the mirror. A loss
can itself cause a large decline in income and employment.

## Formed attacks

Count land attack requests through the matched sample, then follow
the units named at departure. A roster needs ten full minutes of
observation for the combat rows. The same gun or soldier may serve
in more than one attack. The first two columns below are totals
of events or roster observations.

| Measure | Previous | Current |
| --- | ---: | ---: |
| Attack requests | 433 | 500 |
| Departures | 206 | 302 |
| Departures with at least two guns | 168 | 258 |
| Stalled requests | 110 | 89 |
| Army recalls | 25 | 36 |
| Separate raids sent | 1,145 | 1,049 |
| Departures observed for ten minutes | 196 | 283 |
| Troops on those rosters | 6,132 | 8,674 |
| Guns that dealt damage / guns | 415 / 453 | 666 / 745 |
| Roster deaths | 3,854 | 5,322 |
| Enemy workers killed | 1,729 | 2,665 |
| Buildings destroyed | 1,029 | 1,730 |
| Of those, towers / farms | 202 / 401 | 302 / 732 |
| Raw military exchange | +25,105 | +29,490 |

See [requests](results/classic_pace_release_columns_requests.csv),
[orders](results/classic_pace_release_columns_orders.csv),
[ten-minute rosters](results/classic_pace_release_columns_marches.csv)
and [map totals](results/classic_pace_release_columns_summary.csv).
Departures per request rose from 48% to 60%. Buildings destroyed
per observed departure rose from 5.25 to 6.11. Kill credit follows
the original units after upgrades and changes of task. The totals
describe exposure and include overlapping observation windows.

### Which soldiers had artillery support?

Use [the contact reader](../../tools/classic_ai/pilots/recovery/column_support.py)
on the [tower casualties](results/classic_pace_release_columns_towers.csv).
A first pass gives 689 and 1,079 roster deaths to enemy towers,
exactly matching the combat counters. For a unique count, keep
each actual victim ID and death time just once per game, associated
with the latest qualifying departure. This removes 14 and 33 overlaps.
The first five rows partition these deaths. The last two describe
hits during the preceding 30 seconds and may overlap.

| Siege damage by the departing guns | Previous | Current |
| --- | ---: | ---: |
| No guns departed | 137 | 195 |
| All guns already dead | 96 | 102 |
| At least one alive, no hit yet | 33 | 171 |
| Last hit more than 30 seconds ago | 24 | 33 |
| At least one hit in the last 30 seconds | 385 | 545 |
| Recent hit within 12 tiles of the casualty | 415 | 551 |
| Recent hit on the killing tower | 100 | 141 |

A projectile can hit after its gun dies. A hit anywhere counts
for recent activity, even against a different target. A gun is
considered alive until its recorded death. This cannot tell us
whether an order was attempted or whether a shot missed.

One game accounts for 82 of 171 deaths before the first hit.
On 61027 as player one, 45 units departed with two catapults
near minute 110. Towers killed 41 within ten minutes. Neither
gun hit anything. This side still won, so selecting investigations
only from losses would have missed it. The factory route warrants
a separate replay. The next [release comparison](CLASSIC_RELEASE_BATTERIES.md)
was frozen before that investigation.
