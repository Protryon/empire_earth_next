# When Classic sends an army away from home

In the second human playtest, Classic sent no dedicated raids. Two
regular land groups left town with four and eight soldiers. The third
was down to a single Bowman at its first attack order. The soldier
continued defending his town. See the [individual orders and hits](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack).

We tested whether a busy town should postpone attacks. The
[recovery comparison](CLASSIC_RECOVERY.md#what-happened-after-minute-95)
defines the opening, scripts, costs and signs for the exchanges.
The playtest map uses Classic on **both** sides from Prehistoric.
The human orders cannot be recovered from the game log.

- [The current default](#the-default-after-the-trials) pauses new
  raids for one minute when workers flee a larger force near home.
  The [16-map comparison](#what-changed-on-the-16-maps) shows the
  cost in buildings and the effect on citizen losses.
- [Keep soldiers home during an evacuation](#keeping-soldiers-home-during-a-withdrawal)
  compares raids and early releases of regular attack groups.
- [Run to the end](#surviving-the-next-attack) checks what survived
  beyond the minute 95 and 110 samples.
- [Measure the attack groups](#what-the-attack-groups-actually-did)
  distinguishes orders, departures and damage on 16 other maps.
- [Finish the current fight](#finishing-a-fight-at-the-deadline) tests
  a change at the ten-minute deadline.

The [first-order roster](#combat-before-the-first-sample) records
combat that would otherwise be missed between samples.

See [reproduction commands](CLASSIC_RECOVERY_TESTS.md) for scripts,
seeds and save checks.

## Keeping soldiers home during a withdrawal

Both trials used the same alarm. From Copper, Classic remembered a
withdrawal within 24 tiles of town when more than four workers had
to flee, more than four raiders were present and the raiders
outnumbered the available soldiers. The militia had already judged
that a fight would go badly. A fresh evacuation renewed the warning
for one ordinary raid interval, 60 seconds. Neither trial changed
recruitment prices or the budget for an advance.

The [attack report](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack)
distinguishes two orders. These examples are from the Classic mirror
on the playtest map. The human match had different orders.

- **Raid** (`raid_rest`) paused new parties drawn from the pool of
  free soldiers. It left an existing raid alone. At 64:50.166 the
  militia sent 25 workers home while 38 raiders faced 28 available
  soldiers. At 65:00 the threat near town was 43,244 against a total
  army strength of 33,039. At 65:30 the threat reading was zero.
  The control sent 31 of 33 soldiers on a raid at 65:26.600.
  The trial sent 31 at 65:52.137. The raids ended with 24 and
  30 members respectively. The next land attack group got its first
  order with 13 soldiers in the control and 30 in the trial.
- **Partial army** (`march_rest`) kept the usual raids but delayed the
  early release of an incomplete land attack group. The full group
  could still go, and the ordinary ten-minute deadline still applied.
  At 70:51.176 nine workers fled 24 raiders with nine soldiers
  available. The control released group 15 at 71:01.949. The trial
  released it at 71:51.197 with 12 members. Eleven received the first
  attack task at 72:21.977.

| Playtest defender | Base | Raid | Partial army |
| --- | ---: | ---: | ---: |
| Land workers at 95 min | 70 | 175 | 165 |
| Citizen combat deaths by 95 min | 201 | 88 | 100 |
| Land workers at 110 min | 39 | 114 | 167 |
| Military units at 110 min | 7 | 7 | 9 |
| Buildings at 110 min | 53 | 95 | 91 |
| Raids sent | 7 | 7 | 7 |
| Citizen combat deaths | 280 | 221 | 166 |
| Military units lost | 116 | 124 | 126 |
| Buildings lost | 77 | 38 | 48 |
| Resources gathered | 49,046 | 59,835 | 52,960 |
| Military strength left | 3,402 | 4,395 | 17,068 |
| Opposing strength left | 777,453 | 990,738 | 1,927,496 |
| Military exchange | +2,705 | +2,580 | +2,520 |
| Net production advantage | −43,330 | −27,555 | −33,818 |

All three defenders were still in Copper at minute 110. The raid
delay saved 113 citizens through minute 95. Over the next 15 minutes
the trial lost 133 in battle, compared with 79 in the control. We
extended the comparison from the start to check how long each
workforce could survive.

Both saves were made before the first changed decision on this map.
The raid run saved at 3,925,181 ms and matched all 3,130 remaining
checksums. The partial army run saved at 4,260,011 ms and matched
all 2,737. Both restored both players' script memories.

### Pressure on other maps

We selected maps where an evacuation came shortly before a raid
or an early release. For each comparison we matched the evacuation
to the move order and checked the first order the warning delayed.
All five comparisons changed. Neither side deferred a Granary.
On 241, 274 and 277 seat two ran `09e9c10871`. On 283 and 286
it ran `12ce4966ac`. The seat one control used `2a8b35ede9`.

| Seat one | Raid base | Raid delay | Partial army base | Partial army delay |
| --- | ---: | ---: | ---: | ---: |
| Seeds | 241, 274, 283 | same | 277, 286 | same |
| Wins / losses / time limits | 0 / 0 / 3 | 0 / 0 / 3 | 0 / 0 / 2 | 0 / 1 / 1 |
| Reached Bronze | 2 | 2 | 2 | 1 |
| Resources gathered | 408,492 | 418,599 | 129,941 | 110,490 |
| Land workers left | 463 | 490 | 265 | 130 |
| Citizen combat deaths | 464 | 430 | 389 | 435 |
| Within 12 tiles of home | 219 | 232 | 238 | 254 |
| Military units lost | 650 | 579 | 307 | 293 |
| Buildings lost | 140 | 110 | 197 | 191 |
| Military strength left | 909,138 | 344,707 | 5,000 | 74,520 |
| Opposing strength left | 979,441 | 1,650,076 | 2,389,116 | 2,463,571 |
| Military exchange | +5,760 | +10,910 | +4,370 | +4,340 |
| Net production advantage | +49,272 | +72,171 | −210,464 | −229,671 |

The raid delay reduced citizen deaths on all three maps. On 241
the town kept its age lead and still had the stronger army, but
its advantage fell from 715,434 against 31,035 to 199,119 against
11,910. On 274 the town stayed in Copper with one military unit.
On 283 it reached Middle instead of Dark but still faced a much
stronger army. These results warranted a separate 16-map check.

Keep the existing early release. On 277 delaying it cost the town
an advance and 135 extra civilian deaths. On 286 the trial lost at
145:01 while the control survived to 150:00. The comparison for
286 stops at 145:00. The other four pairs reached 150:00.

### Surviving the next attack

For the [extended comparison](results/classic_recovery_endgame.positions.csv),
we reran the playtest map from Prehistoric to 150 minutes. Seat one
kept `2a8b35ede9`. Seat two used `745f0526b8` alone or with either
delay. No Granary was deferred. Each run agreed with its shorter
counterpart through minute 110, including the control's continuation
from the minute 65 save.

The figures use the last shared sample at **143:30**. Classic in
seat one won the control game three seconds later. The two trials
ran to the limit.

| Seat two | Control | Raid delay | Partial army delay |
| --- | ---: | ---: | ---: |
| Land workers left | 1 | 6 | 37 |
| Military units left | 0 | 0 | 2 |
| Opposing military units | 154 | 177 | 142 |
| Buildings left | 9 | 35 | 66 |
| Citizen combat deaths | 460 | 457 | 454 |
| Military units lost | 131 | 143 | 142 |
| Buildings lost | 152 | 142 | 104 |
| Resources gathered | 52,096 | 69,899 | 68,014 |
| Military exchange | +9,895 | +11,950 | +6,345 |
| Net production advantage | −102,059 | −80,604 | −85,040 |

At 150:00 the two survivors had seven and nine land workers and
no army. All three defenders stayed in Copper. The extra time bought
by delaying departure did little to save the workforce. We also checked
which soldiers were still fighting when the order came.

## What changed on the 16 maps

We ran the raid test on 296–311 with `745f0526b8` in seat one as
the control and `2a8b35ede9` in seat two throughout. In the
[full comparisons](results/classic_recovery_validation.positions.csv) and
[90-minute samples](results/classic_recovery_validation_90.positions.csv)
use the `raid_rest` rows. Both sides start in Prehistoric. Each pair
uses the same civilizations and starts. The numbers below sum seat
one at the last shared sample through 150 minutes.

| Seat one | Control | Raid delay |
| --- | ---: | ---: |
| Wins / losses / time limits | 2 / 1 / 13 | 2 / 1 / 13 |
| Reached Bronze | 12 | 12 |
| Resources gathered | 1,657,568 | 1,660,900 |
| Land workers left | 2,590 | 2,677 |
| Citizen combat deaths | 2,167 | 2,112 |
| Within 12 tiles of home | 673 | 659 |
| Military units lost | 2,641 | 2,623 |
| Buildings lost | 1,032 | 1,062 |
| Of those, farms | 460 | 472 |
| Military strength left | 6,939,935 | 7,159,392 |
| Opposing strength left | 6,466,550 | 6,618,714 |
| Military exchange | −3,655 | −8,030 |
| Net production advantage | −177,007 | −170,867 |
| Raids sent | 131 | 128 |

Fourteen pairs had identical checksums throughout. Even on the two
that changed, the positions matched through 90 minutes. The earlier
CSV retains later epoch times and final positions in the `cap_*`
columns.

- On **304** the militia evacuated 33 workers facing eight raiders
  with three soldiers nearby. The control sent 14 soldiers away
  3.363 seconds later at 92:46.508. With the pause, the next raid
  left at 103:27.758. The warning lasts a minute, but the opportunity
  to form a party can take longer to return. At 123 minutes the
  trial had 144 land workers against 212. At 150 minutes it had
  223 against 136. Citizen deaths fell from 405 to 351. The town
  lost 27 more buildings and finished with six military units
  against 23, though their combined strength was higher.
- On **311** the control sent 30 soldiers at 146:12.758. The trial
  sent 32 just 5.130 seconds later. Citizen deaths fell from 57 to
  56 and military losses fell from 257 to 236. Three more buildings
  were lost.

### Changing the other seat

We selected [four pairs](results/classic_recovery_other_seat.positions.csv)
where withdrawals in seat two preceded a raid after Copper. This
screen included withdrawals outside town. Seat one stayed on
`745f0526b8`. We applied just the raid change to `2a8b35ede9` in
seat two, keeping its older Granary code. Read the `enemy_*` columns.
On 298, 305 and 311 the checksums never changed.

On **307** the last warning before the first raid came at 61:31.655.
The control sent 15 soldiers at 61:41.870. The trial sent 17 at
62:32.945. By 150 minutes citizen combat deaths fell from 291 to
128, including a drop from 168 to 15 near town. The trial had 237
land workers against 72, gathered 91,182 resources against 57,910
and lost 47 buildings against 54. It lost 255 military units against
158 and stayed in Bronze while the control reached Dark. Both games
ran to the time limit.

## What the attack groups actually did

The [human game](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack)
had no dedicated raids. The small land groups came from the regular
army. To see how typical this was, we read [all 178 land attack
plans](results/classic_recovery_groups.csv) in the 16 Granary verification
games. We counted each map once, both seats. The same 32 players
also sent 321 dedicated raids, including at least one raid from
29 of the 32. Those parties are separate from the table.

Of the 178 plans, 157 had a full ten minutes before the last economy
sample for that player. Of those, 137 received an attack order.
Their median goal was 66 soldiers. Median membership at the first
order was 12. No group had its full original complement when ordered.
We count the soldiers held plus open slots in the land subgroup.
The overall selection also includes naval or air units.

| Observations in the 137 groups with orders | 1 to 8 soldiers | 9 or more |
| --- | ---: | ---: |
| Groups | 35 | 102 |
| Waited at least ten minutes | 35 | 22 |
| Lost troops before the order | 14 | 24 |
| Fighting at the last sample before the order | 7 | 2 |
| Confirmed departure from home | 30 | 100 |
| Sampled in combat on attack | 33 | 102 |
| Center within eight tiles of target | 8 | 44 |
| Damage within eight tiles of target | 12 | 50 |
| HP traced near target | 32,392 | 174,129 |
| Total HP traced | 59,915 | 646,226 |

Classic [releases a partial group](CLASSIC_AI_CAMPAIGN.md#land-attack-experiment)
with at least 12 members after three minutes if it is out of combat
and home is clear. That happened for 81 of the 137 groups. On 305,
group 27 was released before ten minutes but finished gathering
afterward. At the ten-minute deadline Classic cancels the remaining
slots even if the group is still fighting. A short attack can fall
between roster samples. Two of the small groups had no roster,
so we could not attribute damage to them.

## Finishing a fight at the deadline

From Copper, `finish_fight` left fewer than 12 land soldiers on
defense after their ten-minute recruitment deadline while their
group still reported fighting. They could march as soon as the
fight ended. Explicit location orders, Wonders and fleets kept
their ordinary behavior.

All four [pressure tests](results/classic_recovery.positions.csv) reached
the rule once. The last observation before the delay was three
to four seconds old. Distances measure group center to rally point
in that sample.

| Map | Group | Members held | Already lost | Distance in tiles | First order in control | First order with delay |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 235 | 33 | 1 | 1 | 42.6 | 120:33.758 | Emptied on defense |
| 267 | 41 | 1 | 1 | 26.2 | 120:33.758 | Emptied on defense |
| 280 | 30 | 2 | 3 | 6.1 | 107:04.244 | 107:30.920 |
| 284 | 18 | 1 | 10 | 22.8 | 116:16.232 | 116:32.648 |

The four towns lost 515 citizens in battle against 529 in the
controls. Military losses rose from 695 to 721. Income rose from
419,744 to 427,333 but the military exchange fell from −2,025 to
−6,805. On 267 both towns had no land workers at the shared
138:00 sample. The control reached the time limit. The trial lost
at 138:25. The other three pairs reached 150:00.

Only the group on 280 was close to home. Its delay of 26.7 seconds
left one soldier to receive the order. The town finished with
28 military units against six in the control and gathered 6,798
more resources. On 235 the defender was already fighting over
40 tiles from home, within three tiles of the control's first
offensive objective. A group's defense assignment says little about
its current position.

### Holding only nearby defenders

A narrower trial (`local_fight`) required the group center to be
within 12 tiles of town and at least one active target. We tried
[seat one](results/classic_recovery.positions.csv) on 280, 298 and 303 and
[seat two](results/classic_recovery_close_seat.positions.csv) on 297 and 302.
For seat two we changed only the order rule on `2a8b35ede9`. The
control and trial columns refer to the seat that changed.

| Map | Last shared sample | Citizen deaths, control → trial | Resources gathered, control → trial | Outcome |
| --- | ---: | ---: | ---: | --- |
| 280 | 150:00 | 54 → 49 | 148,479 → 154,286 | Both reached the time limit |
| 297 | 150:00 | 357 → 370 | 75,002 → 64,014 | Only the control reached Bronze |
| 298 | 144:30 | 352 → 400 | 61,539 → 57,534 | Trial lost at 144:36, control reached the limit |
| 302 | 126:00 | 156 → 173 | 39,038 → 38,634 | Loss moved from 129:45 to 126:02 |
| 303 | 150:00 | 301 → 301 | 124,877 → 124,877 | No holds, identical checksums and game logs |

On 280 this let the two defenders leave together after 7.182 seconds.
On 298 group 22 had one soldier left after five losses. The control
ordered it to attack at 85:02.756 and the trial kept it on defense
until it died. At the last shared sample the control still had
28 land workers and the trial had one. We kept the ordinary deadline
and added a way to see what these small groups do immediately after
an order.

## The default after the trials

In `5645fad958` Classic pauses **new raids** for one raid interval
after an outnumbered evacuation near home. It continues to direct
raiders already in the field. Distant mining raids do not renew
the warning. Regular attack groups retain both their early release
and their ten-minute deadline.

Across the three selected pressure cases, 16 verification games and
four tests in the other seat, this rule changed play in six pairs.
They were 241, 274, 283, 304, 311 and 307. In each pair the town
lost fewer citizens in battle and finished with a higher value for
assets plus stock. The other 17 pairs had identical checksums. None
of the six changed pairs ended before 150 minutes. These are tests
of the decision in different situations. They share maps and use
different opponents, so they cannot establish a change in win rate.

| Seat with the warning, six affected pairs | Control | Raid delay |
| --- | ---: | ---: |
| Citizen combat deaths | 1,217 | 965 |
| Within 12 tiles of town | 508 | 354 |
| Land workers left | 900 | 1,179 |
| Resources gathered | 702,370 | 749,081 |
| Asset value plus stock | 424,004 | 477,166 |
| Military units lost | 1,302 | 1,310 |
| Buildings lost | 322 | 315 |
| Military strength left | 1,137,892 | 833,704 |
| Opposing strength left | 3,333,627 | 4,069,194 |
| Military exchange | +6,160 | +1,655 |
| Net production advantage | −154,032 | −78,554 |
| Raids sent | 53 | 57 |

Seed 307 alone accounts for 163 of the 252 fewer deaths. The
military exchange worsened, and the opposing army often remained
much stronger. The worker advantage justified this short pause.
Nothing here establishes that Classic can repel a prolonged siege.

### What survived between orders

The [30-second observations](results/classic_recovery_windows.csv) start
at the first sample after the decision that changed play and stop
at the last shared sample. For the raid comparison the decision is
the dispatch in the control. For the two deadline rules it is the
hold in the trial. Each row covers one seat in one game. The
`mean_working` column includes units gathering at sea. Counts such
as `no_strength` measure samples, so a zero-strength reading does
not imply there were no military units.

- On **304** the trial averaged 158.6 gatherers against 146.1 over
  115 samples, but military strength averaged 57,589 against 73,854.
  Its stronger final army hides the cost during the recovery.
- On **307** the trial averaged 189 land workers against 86.6
  over 177 samples. It went from 59 samples with zero military
  strength to seven. Neither army in that seat overtook its
  opponent during those samples.
- On **1627443** Classic defended the playtest town with an average
  of 114.6 workers against 66.4 over 157 samples. Even with the pause
  it had zero military strength in 34 samples. This separate pair
  is excluded from the six above.

## Combat before the first sample

Starting at `ec47e65b65` Classic records who is in the land group
when it gets its first attack task after gathering. The
[attack report](CLASSIC_LOCAL_DUEL.md#check-whether-classic-sent-an-attack)
credits hits by these soldiers until the next sample, a change of
task, the group emptying or 31 seconds, whichever comes first. The
`on_order` numbers are separate from the older sample counts.

On 298 the first order for group 22 targeted (58,53). The only
remaining soldier, 16778309, dealt three hits of 3 HP around (52,74).
The group emptied at 85:29.432 before its first attack sample.
Another 3 HP hit arrived 285 ms later and was excluded. The order
sent one soldier toward an objective. All nine credited points of
damage were near home.

For the first check we added only the roster to `745f0526b8` in
seat one on 298, 303, 310 and 311. All 42,176 simulation checksums
and 281,886 existing AI and game events agreed. The comparison
omits roster and checkpoint messages. Fifteen orders had 168
members in total. Between the first orders and the next observations
we counted 75 HP of damage, 18 near the original targets. On 298
a save at 85:00.476 restored both players' script memory and matched
all 4,561 remaining checksums and every subsequent roster.

We then ran `5645fad958` on all 16 maps against the same scripts
without first-order logging. Each pair used the new raid timing.
All 154,901 checksums and 1,040,560 existing game and AI events
matched. All 69 first attack orders in seat one had complete unit
lists, with 823 entries across the groups. The only group missing
from the periodic samples was group 22 on 298. The first-order
lists accounted for 1,650 HP before the next observations, 694
within eight tiles of the objective. These 16 games include the
four maps used for the first check.

The save on 304 is a test of the new rule. The evacuation occurred
at 92:43.145, the save at 92:44.741 and the control dispatch at
92:46.508. On reload both players' script memories matched, as did
all 4,018 remaining checksums and every subsequent roster. The
warning survived the save.
