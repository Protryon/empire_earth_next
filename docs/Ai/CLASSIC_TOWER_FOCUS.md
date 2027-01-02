# Finish one tower under overlapping fire

At `9808cbdb9a`, keep the current visible, armed target while it is
within reach of the centre of the battery. The old rule could start
over each time an escort was hit by another tower. Keep the ordinary
priority when picking the first tower or when the current target is
out of range. A close sortie still interrupts the attack. Losing
sight, changing the objective and going 25 seconds without reducing
the target's health still end or suspend fire.

Keep this change for the initial attack. Test what the formation
does **after the first tower falls** separately. The early advantage
in survival fades as the attack advances into the next line of fire.

## Twenty repeated attacks

The [columns](CLASSIC_RELEASE_COLUMNS.md) and
[artillery](CLASSIC_RELEASE_BATTERIES.md) comparisons showed 347
quick returns to the same target in 43 formations. Count A → B → A
when the first two targets are different guard towers on the same
task and objective, A is in range at the switch, and each interval
is at most 25 seconds. A long sequence can contain many overlapping
returns. Count the formation once when measuring combat.

Select every substituted seat with one such switch by minute 122.
Replay from Prehistoric through minute 135 or defeat. Keep the same
opponent and supporting Lua. Compare `0757413707` with `3098eb7f38`
on 11 seats and `b1c58ad14c` with `a2c3e6b0c6` on nine seats. These
20 choices span 19 seeds. In all 20 the first changed command was at
a tower switch. In five seats it came before the particular return
that selected the seat. Measure from that first decision. The checks
cover 137,552 prior state samples and 166,253 records.

Follow the departing roster, including replacements on upgrade.
Attribute kills from actual finishing blows. For the original tower,
also record whether anyone destroyed it. Follow upgrades of the
tower on 61723 and 61730. For example, the original ID suggests
10 versus 14 targets down at two minutes. The buildings themselves
give 11 versus 15.

| Cumulative totals, previous → current | 1 min | 2 min | 5 min | 10 min |
| --- | ---: | ---: | ---: | ---: |
| New aiming orders logged | 131 → 19 | 174 → 32 | 207 → 54 | 224 → 73 |
| Quick returns | 68 → 0 | 91 → 0 | 99 → 0 | 99 → 0 |
| Original tower destroyed | 6 → 10 | 11 → 15 | 13 → 16 | 14 → 17 |
| Towers destroyed by group | 9 → 14 | 17 → 21 | 25 → 31 | 30 → 35 |
| All buildings destroyed by group | 10 → 19 | 24 → 43 | 44 → 68 | 59 → 84 |
| Enemy workers killed | 21 → 24 | 42 → 53 | 82 → 114 | 111 → 139 |
| Gun damage to all targets | 30,962 → 35,613 | 49,536 → 57,795 | 91,367 → 101,312 | 107,390 → 123,836 |
| Own deaths | 113 → 74 | 192 → 147 | 290 → 276 | 388 → 398 |
| Of those, guns | 13 → 10 | 20 → 19 | 37 → 34 | 46 → 46 |
| Of those, killed by towers | 60 → 37 | 102 → 78 | 128 → 116 | 157 → 173 |
| Raw military exchange | −4,290 → −1,665 | −5,840 → −3,120 | −5,805 → −3,520 | −5,975 → −3,395 |

At two minutes, 15 groups dealt more gun damage and five dealt less.
The mean extra damage was 413 and the median was 262. Ten groups
lost fewer soldiers, four lost more, six tied. Omit the largest
saving of 13 and the other groups still saved 32. The raw exchange
improved by a mean of 136 and a median of 150. The total remains
negative. More tower kills do not by themselves make an attack cheap.

At ten minutes, the original tower had killed 19 troops instead of
43. The other tower involved in the switch had killed 63 instead of
55. Across all towers the group took 16 more losses. The formation
can finish a tower and then advance too quickly. Test regrouping
behind the guns again before the next tower.

## Across the town

Include everyone on both sides from the first altered order. For
production-adjusted exchange use deposits less stock growth, with
zero as the lower bound on funding. Omit a pair from that measure
if the adjustment is undefined. The two-minute adjustment therefore
has 18 pairs. The following values are total changes and the median
paired change in parentheses.

| Minutes | Pairs | Living army | Own worker deaths | Raw exchange | Adjusted exchange | Deposits less stock growth |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 20 | +37 (+1) | +4 (0) | +2,920 (+210) | −889 (+70) | −9,530 (0) |
| 5 | 20 | +7 (−2) | +4 (0) | +2,075 (+43) | +6,779 (+188) | −5,913 (+44) |
| 10 | 20 | −70 (−0.5) | −15 (0) | −650 (−43) | +4,250 (−110) | +10,103 (+337) |
| 20 | 18 | −94 (−5) | −30 (−1) | −6,135 (−700) | −1,371 (−264) | +1,999 (−35) |

These are selected engagements. For a separate whole-game comparison
use `9808cbdb9a` against `ebd7415ea5` on 62501–62524, alternating
pairs of Low and High starts. Follow the paid PGO settings of the
[fields release](CLASSIC_RELEASE_FIELDS.md). Use the previous policy
in both seats and then substitute each seat separately. Include
unchanged seats and score open games at zero after minute 300.
Report errors separately. Use the two seats together for the map
mean and median. Measure how often the first change is at an
overlapping defense, then check the ten-minute exchange, worker
losses, army and deposits less stock growth.

## Controlled encounters and records

On the [six-age panel](../../tools/classic_ai/battles/bombardment.py)
use the `ages` schedule, 300 seconds, and the same Classic files as
the new comparison. The candidate changes only
[the choice of target](../../data/ai/classic_lua/siege.lua).
Only one of 48 matched positions changed orders. In that Imperial
battle with four guns the escort lost four more soldiers for no
additional towers. The other 47 pairs had identical attack orders.
Synthetic results give little coverage of the live decision here.
[Lua tests](../../tools/classic_ai/siege_tests.lua) cover the first
volley, a second shooter, range, timeout, tower removal and a sortie.

[Returning fire](results/classic_pace_focus_switches.csv) ·
[Formations](results/classic_pace_focus_teams.csv) ·
[Replay checks](results/classic_pace_focus_checks.csv) ·
[Attacks](results/classic_pace_focus_attacks.csv) ·
[Casualties](results/classic_pace_focus_casualties.csv) ·
[Town windows](results/classic_pace_focus_windows.csv) ·
[Effects](results/classic_pace_focus_effects.csv) ·
[Six-age battles](results/classic_pace_focus_ages.csv)

Times in the logs are milliseconds. In the town table 300 means
the earlier endpoint of the replay and its control. In the attack
table 300 means five minutes. `aim` counts the start of a target
assignment, which may include more than one shot. `fell` follows the
tower through an upgrade. Columns beginning with `first_id` describe
the original IDs only. In the effects table the two omission columns
give totals excluding the numerical maximum and minimum respectively.

## Three upgraded Bronze towers

Repeat each of 72 starting positions with the two siege controllers.
Use the baseline from `6c4e5e7d48` and the siege change from
`9808cbdb9a`. The defender paid for extra tower range before
the first order in all 144 fights. Match adjacent rows by their
initial fingerprint and stop after six minutes.

| Seed | Phalanxes | Width | Gap | Catapult lead | Positions with different orders |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1225 | 30 | 10 | 16 | 0 | 6 / 24 |
| 1226 | 36 | 12 | 14 | 3 | 6 / 24 |
| 1227 | 30 | 8 | 16 | 4 | 5 / 24 |

Each row crosses two, four or six Catapults with both orientations,
a wall of nine sections or open ground, and a garrison or no
garrison. The garrison has five Bronze spear cavalry, five short
swords and five simple bowmen. Each position has a barracks behind
the towers. An earlier attempt at the third row with a gap of 12
allowed damage before release. Exclude that entire set.

The two policies each destroyed 215 of 216 towers and 62 barracks,
lost 360 troops and lost 196 troops specifically to towers. Catapult
losses fell from 27 to 26. One extra wall section fell. Military
exchange rose from 16,920 to 17,160 across the 72 fights. These
starts leave very little room to knock down more towers. The larger
effect in the campaign came from fights selected for repeated
switches between live targets.

[Starting positions and outcomes](results/classic_pace_focus_posts.csv)

[Results on 24 fresh maps](CLASSIC_THREE_RECHECKS.md#tower-focus)

## Independent games with overlapping fire

Finishing the current target helped in the first two minutes. Ten
minutes later the same formations had given up their lead in
survivors. They were still ahead in military exchange and damage to
the town. Keep `9808cbdb9a`.

On 62501–62524 against `ebd7415ea5`, the two substitutions per
map gave 20 wins, 16 losses and 12 time limits. Five maps favored
the change, one favored the previous version and 18 tied. The mean
margin per map was +0.083, the median zero and the two-sided sign
test gave 0.219. The result supports the tactical finding without
settling the win rate.

Seventeen of 48 substituted seats changed play across 15 maps.
Match the first different order and follow the departing roster.
Sixteen groups kept firing at a guard tower. On 62506 seat two
the battery stayed with an 88 mm anti-aircraft gun instead of
turning to a guard tower. Include all 17 engagements here.
That last group accounts for 3,645 of the 10,140 gain in military
exchange at two minutes. Excluding it would leave the same
45-soldier improvement.

| Minutes from the first change | Own losses | Killed by towers | Towers destroyed | Enemy workers killed | Exchange before / after | Mean / median gain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 215 / 170 | 105 / 75 | 7 / 11 | 25 / 30 | −10,485 / −345 | +596 / +390 |
| 5 | 303 / 271 | 133 / 116 | 10 / 17 | 65 / 120 | −12,845 / −2,265 | +622 / +390 |
| 10 | 325 / 334 | 145 / 149 | 14 / 18 | 113 / 179 | −9,960 / −830 | +537 / +390 |

Exchange subtracts own military cost lost from the opposing cost
destroyed by these soldiers. Count a finished building or a worker
when the last hit came from the departing roster. A soldier can
change groups later. For broader strategy include both fronts.
By ten minutes **all** own units had killed 389 workers against 402
before, and the home towns had lost 53 workers against 77. Whole-army
exchange improved by 4,815 in total. Adjusting for relative production
gave +3,330 with gross deposits and −1,118 after inventory growth.
At the last common sample the map mean and median were +1,255 and
zero for raw exchange, +2,049 and zero for exchange adjusted for
production after inventory growth.

[Matched orders](results/classic_pace_rear_guard_focus.csv) ·
[Combat by roster](results/classic_pace_rear_guard_focus_roster.csv) ·
[Both fronts](results/classic_pace_rear_guard_focus_towns.csv) ·
[Complete games and measures](CLASSIC_TOWER_RECALL.md#three-independent-comparisons)

## Can the escort find a safer place to wait?

Use the same three layouts with an upgraded tower line described
above. Each alternative has 72 pairs with six minutes of follow-up.
Check whether a point behind the gun is still under fire from a
different tower. The first version changed individual withdrawals
as well as the group rally. The second kept the individual escape
order intact.

| Choice | Different orders | Force deaths | By towers | Guns lost | Towers down | Barracks destroyed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | — | 318 | 172 | 23 | 209 | 58 |
| Also change the individual withdrawal | 32 | 328 | 179 | 23 | 208 | 59 |
| Rally only | 16 | 318 | 172 | 23 | 208 | 59 |

All three cleared 65 positions, lost one and reached the limit in
six. In two selected full-game attacks on 62511 and 62522 the rally
alone saved four soldiers by two minutes but none by five. The
formations then had the same eight worker kills and their combined
exchange fell from −715 to −1,560. Keep the existing rally.

[All battles](results/classic_pace_rear_guard_battles.csv) ·
[Field checks](results/classic_pace_rear_guard_rally.csv) ·
[Both formations](results/classic_pace_rear_guard_rally_roster.csv)
