# When a waiting army can defend a crew

A formation that is waiting to fill its open training slots already
has soldiers. On 57920 seat 2 a 25-unit army was still waiting by
town during an attack on workers about 20 tiles away. A patrol
rule that checked only groups on active assignments missed it.

## Dispatch rule

Let one nearby army respond to a worker hit, including a fatal
first strike. Start in Copper. Require the actual shooter to be
visible, close to the worker and outside the normal 12-tile home
guard radius. Leave home threats, escorts, crossings, Wonders and
existing fights alone. Skip approaches and goals exposed to an
armed ship or building. Respect an existing guard covering the
shooter. Require six members and at least as many members as visible
local ground opponents. These are headcounts, not combat odds.

Active patrols may respond within 16 tiles. A waiting formation at
home may respond within 25. Use a defense order at the victim's
location. Keep the formation, paid units and empty slots together.
Restore the old rally location when the alert ends, the threat moves
away or a more central danger takes priority. A responder remains
assigned to that alert until it clears or the group is gone. Watch
for a second raid during an uninterrupted alert.

## Selected cases

Keep the patrol rule `8704801e6e` and add waiting formations in
`96693b9e84`. Replay six selected cases with the same reference
opponent until minute 140. Check the first dispatch of a **waiting**
formation against the first different command. All six matched.
Counting from the first dispatch of any kind would start 57908 seat 2
over 16 minutes early because both players had already sent a patrol.

| Time from dispatch | Citizen combat deaths | Within ten tiles | Matched to the shooter |
| --- | ---: | ---: | ---: |
| One minute | 22 → 17 | 17 → 14 | 4 → 2 |
| Five minutes | 28 → 18 | 17 → 14 | 4 → 2 |
| Through minute 140 | 414 → 305 | 142 → 168 | 4 → 2 |

The six seats had 16.8 more troops on average at twenty minutes,
median 17.5. Metal deliveries rose 91 per seat. Of 999 extra
resources delivered, 984 were wood. At the shared finish, deposits
less stock growth rose 2,296 per seat and raw military exchange
rose 278 on average but fell 1,258 at the median. On 57916 the
first damage to the shooter came after 14.6 seconds instead of
60.9, yet losses near that site by the finish rose from 42 to 85.
Measure both the immediate defense and what happened after the
army went home.

See the [windows](results/classic_pace_worker_relief_pilot_windows.csv),
[matched finishes](results/classic_pace_worker_relief_pilot_effects.csv)
and [economic samples](results/classic_pace_worker_relief_pilot_economy.csv).

## Registration for 58101–58124

Compare `230ea4f357` with `e04fb1f5dd`. Both use the paid Hafts and
local hunting rules. The comparison includes the patrol and waiting
rules together and excludes a group assigned to defend a Wonder.
Play Small Continental from Prehistoric on the pinned PGO build, both
seats and one reference mirror per map, through victory or minute 300.

1. At the first different order identify the first responder and the
   incoming attack. Check whether a dispatch actually changed an order.
   Count deaths to that shooter, within ten tiles, and elsewhere in
   the next minute, at five minutes and through the common finish.
   Keep cases with less follow-up separate.
2. Primary measures are citizen combat deaths near the first incident
   through five minutes and across the town through twenty. Check
   military losses, remaining soldiers, economic activity, iron and
   gold at the same horizons. Count returns to rally separately from
   dispatches. Check whether other work was displaced.
3. Give equal weight to every map, including unchanged pairs. Report
   150, 210 and 300-minute results, means, medians, uncertainty and
   sensitivity to either extreme. Separate raw military cost from
   exchange adjusted for relative production.

## Result on the 24 new maps

**Use the nearby defender.** The clearest gain was keeping a working
economy through a long game. A quick response helped in the first
ten minutes. A later raid could still wipe out the crew.

Of 48 tested seats, 47 had a [first response](results/classic_pace_relief_attacks.csv).
Each had a prior hit with the same time, source, victim and position
in both games. In 36 the formation was still recruiting. In 11 it
was on duty. In 46 cases the first different order was an attack
on the dispatch tick. On 58106 seat 2 the first changed attack
came 16.344 seconds later. No decision changed on 58107 seat 1.
Of [270 dispatches](results/classic_pace_relief_dispatch.csv), 243
used a waiting army and 236 recorded a return to the old rally
point. A change of mission can end the assignment without a return.

| From the first dispatch | Deaths within ten tiles | Elsewhere | All citizen deaths | To the named attacker |
| --- | ---: | ---: | ---: | ---: |
| One minute | 84 → 78 | 18 → 20 | 102 → 98 | 11 → 10 |
| Five minutes | 131 → 111 | 95 → 88 | 226 → 199 | 12 → 12 |
| Ten minutes | 179 → 136 | 237 → 189 | 416 → 325 | 15 → 12 |
| Twenty minutes | 231 → 257 | 500 → 458 | 731 → 715 | 16 → 16 |
| Last common sample | 1,484 → 1,052 | 4,881 → 3,468 | 6,365 → 4,520 | 16 → 16 |

Totals count combat deaths of land citizens after the alarm tick.
All 47 alarms have the full [twenty minutes of follow-up](results/classic_pace_relief_windows.csv).
The [final window](results/classic_pace_relief_finish.csv) stops at
the last common census. For an unknown or ambiguous killing blow,
count the death and leave its source unmatched. Recheck one pair
with `tools/classic_ai/worker_batteries.py OLD NEW --relief --seat 1 --through-ms T`,
using the two game logs and the pair's sample time in milliseconds.

The [two planned comparisons](results/classic_pace_relief_impact.csv)
were less certain than the long-game result. Including zero for the
unchanged seat, the five-minute local mean was −0.42 deaths, median
zero, 95% interval −1.08 to +0.19. Across town at twenty minutes
the mean was −0.33, median +0.25, interval −3.67 to +3.08. At five
minutes the army was 0.8 larger on average, metal was down 6, net
use up 23 and military losses down 57 in resource cost. At twenty
minutes the corresponding changes were −1.1, +16, −253 and −173.

The late reversal near the first alarm deserves attention. On 58101
seat 1 the first army went back to rally after 27 seconds. More than
thirteen minutes later the same area came under attack from Catapults
and Cataphracts. By minute twenty the local death count was 37 versus
9. On 58102 seat 2 it was 32 versus 15 after Phalanxes joined the
attack. The first attacker alone explains little of the difference.
Check who is still available to cover the **next** attack.

## Whole games and spending

| Minute | Wins | Losses | Unresolved |
| --- | ---: | ---: | ---: |
| 150 | 8 | 3 | 37 |
| 210 | 16 | 13 | 19 |
| 300 | 21 | 16 | 11 |

The [72 games](results/classic_pace_relief_games.csv) give
[48 paired comparisons](results/classic_pace_relief_effects.csv).
The mirror contributes two opposite perspectives. Its final counts
are 22 wins, 22 losses and four unresolved. The new rule reduced
losses, and more games reached the limit. The [result margin](results/classic_pace_relief_outcomes.csv)
at minute 300 improved on six maps and fell on two, with 16 ties.
The interval on the mean includes zero.

| Change at shared finish | Mean | Median | 95% interval | Mean after removing either extreme |
| --- | ---: | ---: | ---: | ---: |
| Land citizen combat deaths | −38.4 | −50.3 | −59.8 to −15.4 | −44.2 to −34.3 |
| Land workers | +24.3 | +24.8 | +9.3 to +39.0 | +21.6 to +27.4 |
| Troops | +3.4 | +4.5 | −9.6 to +15.6 | +1.0 to +7.5 |
| Iron and gold delivered | +2,435 | +2,352 | +1,251 to +3,692 | +2,039 to +2,699 |
| Deliveries less stock growth | +4,857 | +2,780 | +664 to +9,396 | +3,454 to +5,795 |
| Military exchange | −872 | −1,174 | −2,273 to +590 | −1,189 to −640 |
| Exchange adjusted for income less stored wood | +105 | −684 | −1,790 to +2,087 | −287 to +460 |

The [summary](results/classic_pace_relief_summary.csv) weights each
map equally after averaging the two seat changes. Intervals resample
maps 10,000 times. Citizen losses fell on 20 of 24 maps and metal
rose on 19. Our military losses fell 1,087 in resource cost. The
other side lost 1,959 less, so raw exchange worsened. The better
economy offsets that on average, with a negative median.

The [spending records](results/classic_pace_relief_payments.csv) show
where the resources went. At the shared finish the mean increase in
gross spending was 4,962. Age payments rose 4,857 and research 1,065.
Citizen payments fell 744 and troop payments fell 232. The median
troop change was +1,324. These are recorded payments, including
replacements. Refunds, passive income and stock changes make this a
different measure from deliveries less stock growth. On 58116 seat 1
the new side collected 8,890 food from automated farms beyond the
worker receipts. The table marks the shared finish with 300 and the
two shorter windows with minutes after the first changed order.

Most of the improvement came [close to home](results/classic_pace_relief_jobs.csv).
Deaths within 16 tiles fell from 3,760 to 2,219. Across the whole map
deaths while mining metal fell from 1,167 to 910 and deaths while
cutting wood from 1,425 to 958. Jobs and locations overlap.

## Interaction with surplus woodcutters

Repeat 57901–57906 with alternating seats, starting with player one,
through minute 120. Compare the later cutter change `056916279f`
against the same scripts plus the defender rule `65681ca4ee`, facing
the fixed reference from the cutter study. All six had a reassignment.
In the [first ten minutes](results/classic_pace_relief_repeat_windows.csv)
citizen deaths fell from 52 to 31. Only five pairs had twenty minutes
after the alarm. The [whole games](results/classic_pace_relief_repeat.csv)
all hit the limit, with 51 more deaths in total, 21 fewer soldiers
per seat and raw exchange down 1,878. Metal was almost unchanged
and use rose 897 per seat. The short result is a warning about follow-up
attacks. Recheck the interaction on new maps 58301–58324 against
the matching cutter control. Keep both the unchanged seat and the
bad outcomes in the report.

## How far do the guards get?

Replay the six waiting cases with an extra observation at dispatch
review. The [identity checks](results/classic_pace_worker_watch_observer.csv)
match 59,058 ticks, 407,049 events and 88,218 commands after removing
1,137 observer messages. The [38 dispatches](results/classic_pace_worker_watch_arrivals.csv)
include 35 waiting formations and three patrols. At some point in
25 dispatches the number of troops within twelve tiles reached
half the original headcount. At eight tiles that happened in 16
dispatches. These counts can include reinforcements.

The assignment ended in under 25 seconds in 19 of the 38 cases.
For example, at minute 81 in 57920 seat 2, 15 members of a 16-unit
group targeted the shooter. Only two got within twelve tiles of
the workers before the recall 24.6 seconds later. One of two
nearby citizen deaths to that shooter came after recall. Five-minute
windows overlap across dispatches, so use one incident per seat
when comparing casualty counts.

## What if the guard stays while the raiders are visible?

In `2277406162` let waiting guards hold their site after the alarm
clears if a ground enemy remains within eight tiles or weapon range.
End the assignment if the town needs them, the route becomes exposed
or there are fewer than six defenders or fewer defenders than nearby
opponents. Normal training and town alert decisions continue.

Across the same six selected seats, [five first holds](results/classic_pace_worker_watch_first.csv)
coincided with the first changed order. One seat played identically.
Count losses from that decision, which can come well after the army
first moves.

| Time after hold | Pairs | Nearby deaths | Elsewhere | Total | To first shooter | Enemy citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 minute | 5 | 2 → 2 | 0 → 1 | 2 → 3 | 1 → 3 | 0 → 0 |
| 5 minutes | 5 | 30 → 18 | 11 → 16 | 41 → 34 | 3 → 4 | 10 → 3 |
| 20 minutes | 3 | 36 → 13 | 17 → 13 | 53 → 26 | 1 → 1 | 32 → 34 |
| Through minute 140 | 5 | 75 → 50 | 58 → 36 | 133 → 86 | 3 → 4 | 88 → 106 |

At the [common finish](results/classic_pace_worker_watch_effects.csv),
all five changed seats lost fewer citizens. Including the unchanged
seat, workers rose 9.5 on average and military exchange improved by
2,335, but deposits less stores fell 1,928. The [short windows](results/classic_pace_worker_watch_windows.csv)
show the risk of tying up the guard. Count both the other work
left undone and the worker losses prevented.

Run `59bdef42ea` against the same `e04fb1f5dd` reference on
58101–58124. Apply the registration above to both. Compare them
directly at the first hold as well as against the common reference.
Check the reference games agree and count untouched seats. Look for
fewer deaths within ten tiles after five minutes and across the town
after twenty, plus any loss in army, income and exchange.

## Result for the extra hold

Keep the original recall. In [72 games](results/classic_pace_worker_watch_games.csv)
the version that stayed put won 23, lost 17 and timed out eight
times. The [scores against the mirror](results/classic_pace_worker_watch_outcomes.csv)
include the benefit of sending troops in the first place. To isolate
staying longer, compare against the version that already sends troops.

Verify that both sets of reference games match and use the earlier
finish of the two candidate games for each seat. Count one first
hold per affected seat. All 21 [first holds](results/classic_pace_worker_watch_firsts.csv)
on 17 maps coincide with the first changed command. The other 27
seats played identically. The [direct comparison](results/classic_pace_worker_watch_pairs.csv)
changed four results. One loss became a win. Three unfinished games
became one win and two losses. The margin rose from +5 to +6.

| Minutes after order | Deaths within ten tiles | Elsewhere | Total |
| --- | ---: | ---: | ---: |
| 1 | 22 → 22 | 11 → 6 | 33 → 28 |
| 5 | 84 → 96 | 48 → 46 | 132 → 142 |
| 10 | 154 → 175 | 130 → 134 | 284 → 309 |
| 20 | 213 → 242 | 365 → 271 | 578 → 513 |

These [windows](results/classic_pace_worker_watch_comparison.csv)
start after the hold order and include the last tick of each interval.
The row labeled 300 runs to the earlier finish. At five minutes the
mean change in nearby deaths across all seats was +0.25. At twenty
minutes deaths across the map fell by 1.35 per seat. Resampling maps
gave intervals of −0.44 to +0.96 and −4.00 to +0.90 respectively.
Dropping either extreme map preserves both directions. The apparent
savings were away from the people the guards were sent to protect.
At twenty minutes 13 of the 21 sites lost more people, eight fewer.

| Change at common sample | Mean | Median | 95% interval |
| --- | ---: | ---: | ---: |
| Land citizen combat deaths | −3.0 | 0 | −21.1 to +15.4 |
| Workers | −7.3 | 0 | −19.6 to +3.9 |
| Troops | +1.6 | 0 | −7.4 to +10.3 |
| Iron and gold | +561 | 0 | −1,982 to +3,087 |
| Deposits less stock growth | −1,534 | 0 | −5,824 to +1,805 |
| Military exchange | +730 | 0 | −2,120 to +3,488 |
| Exchange adjusted for income less stored wood | −94 | 0 | −4,192 to +3,791 |

See the [map summary](results/classic_pace_worker_watch_summary.csv)
for all 24 maps. Use differences for signed values such as exchange.
The [six repeats](results/classic_pace_worker_watch_repeat.csv) with
the newer cutter policy compare `397ba5bd88` to `65681ca4ee`. All
hit the minute 120 limit. Only three had a hold. [Twenty minutes
later](results/classic_pace_worker_watch_repeat_windows.csv), nearby
deaths rose from six to 16, total deaths from 44 to 56. Final army
size rose 10.5 per seat, with three fewer citizen deaths in total.
Visible enemies alone tell us little about whether the same workers
are still exposed. Keep the responder eligible for a new assignment.

## Repeat with the newer economy

Keep the cutter changes on both sides. Compare `65681ca4ee` with
`056916279f` on seeds 58301–58324, before the gun screen and the
guard assignment fix. These are the maps used for
[emergency recruitment](CLASSIC_EMERGENCY_RECRUITS.md). The policy
under test here only redirects existing soldiers. No emergency
recruitment was enabled.

Of 48 seats, 46 had a different command. All 46 first changes were
attacks. Each [first response](results/classic_pace_worker_second_attacks.csv)
followed a verified hit shared by both games. Forty-three responders
were waiting for recruits. The first command differed immediately in
45 cases and 20.43 seconds later in one. Across all
[346 responses](results/classic_pace_worker_second_dispatch.csv),
314 were by waiting groups.

| Since first response | Land worker deaths | Within ten tiles | Enemy worker deaths |
| --- | ---: | ---: | ---: |
| Five minutes | 190 → 141 | 91 → 72 | 82 → 79 |
| Ten minutes | 365 → 290 | 165 → 128 | 191 → 158 |
| Twenty minutes | 746 → 613 | 298 → 244 | 391 → 382 |

The [same 46 seats](results/classic_pace_worker_second_windows.csv)
lost fewer workers in the first two windows. At ten minutes only
four of the 75 fewer deaths were directly credited to the original
shooter. Other attackers, later raids and changing work assignments
matter. By twenty minutes military exchange across those seats fell
from +17,220 to +5,050 and net use fell by 42,844. Later gains in
use came after that initial cost.

| At the common finish | Mean change per seat | Median of map changes | 95% map interval |
| --- | ---: | ---: | ---: |
| Land worker deaths | −11.8 | −27.2 | −39.4 to +16.8 |
| Workers | +6.6 | +9 | −8.6 to +21.5 |
| Army | −0.4 | −2.5 | −13.6 to +13.1 |
| Metal deliveries | +1,915 | +2,320 | +334 to +3,560 |
| Deposits less stock growth | +6,274 | +5,522 | +2,698 to +10,205 |
| Military exchange | −1,918 | −1,091 | −5,200 to +1,694 |
| Income-adjusted exchange, discounting stored wood | −854 | −511 | −4,328 to +2,868 |

The two seats without a change count as zero in the
[map estimates](results/classic_pace_worker_second_impact.csv).
Net use improved on 18 of 24 maps. The gain survived leaving out
any single map. Stored wood grew by only 146 more per seat. Logged
[payments](results/classic_pace_worker_second_payments.csv) rose by
5,704, including 3,790 for epochs and 740 for technologies. Soldier
spending rose by 1,018 on average and fell by 608 on the median map.
At 300 minutes the responder had 20 wins, 19 losses and nine open
games. The repeat supports keeping the response for worker survival
and economic use. Military exchange and the chance of winning remain
uncertain.

[Game list](results/classic_pace_worker_second_games.csv) ·
[Seat pairs](results/classic_pace_worker_second_effects.csv) ·
[Map estimates at finish](results/classic_pace_worker_second_summary.csv) ·
[Outcomes](results/classic_pace_worker_second_outcomes.csv) ·
[Loss attribution](results/classic_pace_worker_second_finish.csv)
