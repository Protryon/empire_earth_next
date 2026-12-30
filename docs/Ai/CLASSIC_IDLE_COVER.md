# Wait near a tower after the forest crew is full

[The surplus wood rule](CLASSIC_SURPLUS_WOOD.md) reduced woodcutting
deaths but left more citizens idle. Some remained outside defended
territory after a job ended. An idle death can also be a worker killed
on the way to a new job. Track the worker and the orders separately.

## Policy under test

On a survey when the fallback wood assignment is paused and the
10,000 wood rule is active, [the economy](../../data/ai/classic_lua/econ.lua)
can ask [dispatch](../../data/ai/classic_lua/dispatch.lua) for one move.
Every regular job has priority. Leave busy workers and citizens inside
16 tiles of home alone. Leave a worker under an armed tower alone too.
Try an existing tower with at least half health within 16 tiles and
closer to town. Check danger, reachability and the normal road rules
before moving the worker to the home side. Keep no reservation on the
citizen. [Focused checks](../../tools/classic_ai/idle_cover_tests.lua)
exercise those restrictions and a refused move.

## Test registered before 56201–56224

An exploratory pilot of `28174ae808` selected eight games with deaths
outside town and a surviving army. All eight changed. Net land citizen
deaths fell 321, with six seats improving. Military exchange was
+3,025 at the median and −3,308 on average, most affected by a loss
on 55710 and an unfinished game on 55724. This selection favors a
new rule even if changing the random sequence is all it does.

Compare `ed349f239e` against `a1458c579b` with the same tower history
and distant mine rule. Play both seats and an earlier-policy mirror
from Prehistoric to minute 300. Check the first different command
against the first reported cover move. Count repeats, later work
orders, deposits and deaths. Compare deaths in both towns at the
same times after the first move, including deaths of nearby workers,
death while moving and death at home. Keep assignments distinct
from actual deliveries.

Average both seat changes per map through the last common sample.
Include unchanged seats. Report workers still idle, army, metal,
net resources spent, land citizen losses and both measures of military
exchange. Show mean, median and the effect of omitting each extreme.
Check finishes at 150, 210 and 300 minutes. A move to wait should
preserve workers without keeping an increasing share out of work.

## Decision

**Enabled for idle citizens.** The first worker was much more likely
to survive and could take productive work again. Two large later
home collapses left the overall worker and economy comparison weaker.
Treat this as a local survival gain. The idle time and income costs
still need investigation.

The [selected seats](results/classic_pace_cover_pilot.csv) had
[331 cover moves](results/classic_pace_cover_pilot_moves.csv).
Use the [72 new games](results/classic_pace_cover_games.csv) below
for the comparison. The 24 maps each have a reference mirror and
one candidate game in each seat. The [opening check](results/classic_pace_cover_opening.csv)
found 34 changes across 20 maps. Every first different command was
a cover move at the reported time, between 91.8 and 200.7 minutes.
The median was 116.0 minutes. Compare the [same citizen](results/classic_pace_cover_first.csv)
at that instant, before later differences can change who is available.

| Complete follow-up | Pairs | Attacked | Killed | Next job | Delivery |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 minutes | 34 | 8 → 0 | 6 → 0 | 23 → 18 | 2 → 0 |
| 5 minutes | 33 | 11 → 2 | 9 → 0 | 24 → 25 | 8 → 10 |
| 10 minutes | 32 | 14 → 4 | 11 → 2 | 25 → 27 | 13 → 18 |

The nine five-minute deaths in the reference occurred on seven maps.
A job means an accepted gather, building, repair, garrison or wall
order. A delivery needs an actual deposit by that worker. At five
minutes, six of the jobs on each side were garrison orders. Metal
deliveries by these workers went from five to one even as their
total deliveries rose.

There were [1,018 moves](results/classic_pace_cover_moves.csv) by 705
distinct citizens, including 254 moves during a home alarm. Three
moves had a second order to the same destination within one minute.
Of the 938 with five minutes left, 690 were followed by a job,
187 by a deposit and 31 by a combat death. A worker can appear more
than once. These later moves have no exact mirror comparison.

## The rest of the town

[Both towns at equal times](results/classic_pace_cover_windows.csv)
show how the response changed as the games diverged. Each window
starts at the first move. Keep seats with the entire interval.
Deaths near the first worker are within ten tiles of the starting
location. Idle counts are snapshots of the whole economy.

| Minutes | Seats | All land citizen deaths | Nearby deaths | Idle | Metal delivered |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 | 33 | 183 → 182 | 71 → 76 | 543 → 565 | 63,921 → 63,869 |
| 10 | 32 | 364 → 372 | 131 → 107 | 577 → 668 | 121,530 → 121,294 |
| 20 | 32 | 742 → 692 | 248 → 213 | 591 → 598 | 246,243 → 244,888 |
| 40 | 27 | 1,043 → 1,152 | 332 → 291 | 577 → 586 | 415,308 → 412,059 |
| Common end | 34 | 4,537 → 4,809 | 960 → 859 | 463 → 543 | 1,356,285 → 1,319,518 |

Across the [48 seat pairs](results/classic_pace_cover_effects.csv),
[land citizen deaths](results/classic_pace_cover_jobs.csv) rose
from 8,910 to 9,182. Of the 272 net extra deaths, two comparisons
alone contributed +328 on 56203 seat 1 and +240 on 56205 seat 1.
At home those seats had +257 and +227 deaths. At ten minutes after
their first cover moves the two changes in total deaths were −1 and
−19. At forty minutes they were +68 and zero. Both unfinished games
became losses. Keep both in the results.

[Map differences](results/classic_pace_cover_summary.csv) average
the two seats first, then include every map, even unchanged ones.
The last columns show the mean after removing the lowest or highest
map for each measure.

| Change | Mean | Median | Omit lowest | Omit highest |
| --- | ---: | ---: | ---: | ---: |
| Workers | −1.0 | 0 | +2.2 | −3.3 |
| Army | −2.6 | −0.25 | +0.4 | −5.3 |
| Land citizens killed | +5.7 | 0 | +11.0 | −0.9 |
| Military exchange | +205 | 0 | +1,239 | −266 |
| Exchange adjusted for income less stored wood | −159 | 0 | +1,168 | −534 |
| Gold and iron deposited | −766 | −23.75 | −359 | −1,101 |
| Food deposited | −1,768 | 0 | −906 | −2,832 |
| Resources used | −949 | +62.5 | +115 | −1,442 |

The [results](results/classic_pace_cover_outcomes.csv) were 8 wins,
8 losses and 32 unfinished at 150 minutes, 15/13/20 at 210 and
19/20/9 at 300. The final map comparison improved two, tied 19 and
worsened three. Neither a single map nor the final score explains
the lower income. In particular the mean metal deficit survives
removing either extreme. Check whether idle workers can stay close
to working drops when several towers qualify.
