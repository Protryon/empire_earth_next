# Pull an exposed soldier back to its approaching gun

On 61017 a tower hit the vanguard when the first gun was about
30 tiles away. Classic already gives a hit soldier eight seconds
of cover if a gun is within 15 tiles of the tower. Try extending
that order to a moving column. Leave the rest of the army and
the gun alone.

## Check on fresh maps

Freeze `25f6ce26aa` against `ef9a59ed5f` on 61801–61824. Use the
paid PGO simulation, ordinary Classic permissions, Prehistoric
starts and the same settings as the [archer sample](CLASSIC_HOME_ARCHERS.md).
Play one previous mirror and two substitutions per map through
defeat or minute 300, alternating Low and High in pairs of maps.
Keep all seats, including those with no change. If a run fails,
report it separately and exclude the complete map from the
matched comparisons.

The primary test is whether soldiers in the same departing
formation survive the next two minutes with less damage from
towers while the guns get to fire. Count hits by each gun, gun
damage, the first exposed soldier's survival, deaths attributed
to towers and total losses. Also check the first minute and
minutes five and ten, including completed buildings, enemy
citizens and military exchange. Follow the original IDs through
upgrades. Keep incomplete windows separate. Verify the first
changed move uses the new condition. Report common-end economy,
both forms of military exchange and results at 150, 210 and 300.

The current limit of 15 stays in place for stationary guns,
raids and other missions. Beyond that limit through 32 tiles,
the gun must be moving toward the tower and must outrange and
be able to damage it. The soldier goes to a reachable point
four tiles ahead of the gun. No order is sent to the gun.
The extra movement can leave the escort farther from the fight
than planned. Check whether fewer early casualties translate
into sustained fire. A ten-minute reversal needs investigating
even if the two-minute comparison looks good.

## Decision on the longer withdrawal

**Keep the 15-tile rule.** The extended move protected the first
soldier. It also put him a long walk from the fight. The median
straight-line move was 15.45 tiles over 14 contacts on the fresh maps.
Five fewer first victims died after two minutes, while deaths in
their formations rose by 15. Seven formations lost more soldiers and
two lost fewer. At ten minutes the guns dealt less damage in nine
fights and more in four.

### What changed between samples?

Two earlier pilots on `3098eb7f38` changed orders in seven of twelve
selected starts. After two minutes tower deaths fell from 27 to 11
and total deaths fell from 55 to 34. By ten minutes deaths were up
from 153 to 159. The first pilot included a movement trace. Both
tried the same withdrawal distance.

On the fresh sample, 14 of 48 candidate seats on twelve maps changed
orders. Every first change matched a withdrawal to a gun farther than
15 and at most 32 tiles from the firing tower. Check matching roster
IDs and both departures before attributing the next ten minutes to
the group. All windows were complete. Keep the same soldier and gun
identities through upgrades.

Each cell gives the previous rule followed by the extended rule.
Tower damage counts incoming hits on the formation. Guns firing
counts individual guns that hit an enemy. Gun damage counts all
targets. First deaths counts the first exposed soldier per fight.

| Minutes | First deaths | Tower deaths | All deaths | Tower damage | Guns firing | Gun hits | Gun damage | Guns lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 10 → 4 | 16 → 12 | 30 → 24 | 6,609 → 5,776 | 23 → 29 | 62 → 67 | 11,642 → 12,953 | 2 → 2 |
| 2 | 10 → 5 | 19 → 19 | 35 → 50 | 7,395 → 9,638 | 39 → 39 | 284 → 262 | 41,489 → 42,873 | 3 → 3 |
| 5 | 13 → 9 | 43 → 35 | 192 → 207 | 15,470 → 15,542 | 40 → 40 | 746 → 591 | 108,197 → 87,829 | 13 → 21 |
| 10 | 13 → 10 | 52 → 53 | 309 → 287 | 19,927 → 21,976 | 40 → 40 | 974 → 744 | 145,798 → 111,572 | 33 → 32 |

| Minutes | Completed buildings destroyed | Towers destroyed | Citizens killed | Raw exchange | Median exchange change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 4 → 8 | 1 → 3 | 10 → 15 | −1,590 → −1,035 | +60 |
| 2 | 14 → 22 | 6 → 8 | 26 → 40 | −590 → +40 | +52.5 |
| 5 | 67 → 54 | 12 → 13 | 102 → 109 | +3,360 → −365 | +7.5 |
| 10 | 96 → 73 | 18 → 20 | 204 → 193 | +3,060 → +40 | −185 |

Two cases matter for interpretation.

* On 61820 seat two incoming tower damage rose by 2,312 at two
  minutes. Removing this case reverses the total to −69. The median
  across all fourteen fights was −5.5. This one case cannot account
  for the higher death toll. Only four of the 15 extra deaths came
  from it. At two minutes, losses to other attackers rose from 16
  to 31.
* On 61824 seat one, 23 fewer troops died by ten minutes. The total
  across all fights fell by 22 and the median change was zero. In
  that attack the formation destroyed two buildings instead of 13.
  It lost both guns in either version. Without this result the
  ten-minute change in gun damage is still −24,430.

### Whole games

All 72 runs completed without AI errors. The candidate went 7–8 with
33 open games at 150, 15–17 with 16 open at 210 and 18–21 with nine
open at 300. Three maps fell behind and none improved at 300
(two-sided sign p = 0.25). The three were 61801, 61815 and 61824.
Low finished 10–11 and High 8–10. Include unchanged games when
averaging each map across seats.

At matched times the means were −6 land workers, −4 troops, −180
metal, −2,161 total use, −264 raw military exchange and −1,260
military exchange adjusted for relative spending. Net advantage
after stock growth averaged −5,459. One map improved on that
measure and eleven declined. All seven medians were zero.

The next test shortens the retreat. When the gun is still walking,
try a point four tiles beyond tower range toward the gun. First
replay the eleven changed cases before minute 114. Measure the
same first soldier, all formation deaths and damage to towers.
Save the three late cases for a separate check.

### Tables

[Pilot checks](results/classic_pace_approach_pilots.csv) ·
[Visible orders](results/classic_pace_approach_triggers.csv) ·
[Formations](results/classic_pace_approach_contacts.csv) ·
[Deaths to towers](results/classic_pace_approach_losses.csv) ·
[Paired fresh fights](results/classic_pace_approach_tactical.csv)

The series `long2154` and `range2217` are the earlier pilots.
`meet2242` is the 24-map trial. Times are milliseconds. The loss
table follows the original group through ten minutes. The trigger
table covers the first two minutes and can include unrelated troops.
Match the first withdrawal on time, seat, map and group.

[Games](results/classic_pace_approach_games.csv) ·
[Outcomes](results/classic_pace_approach_result.csv) ·
[Map margins](results/classic_pace_approach_maps.csv) ·
[Open seats](results/classic_pace_approach_open.csv) ·
[First changes](results/classic_pace_approach_change.csv) ·
[Matched samples](results/classic_pace_approach_samples.csv) ·
[Seat effects](results/classic_pace_approach_seats.csv) ·
[Map statistics](results/classic_pace_approach_effect.csv)

## Stop four tiles beyond tower range

In a follow-up, send the first soldier caught by the tower back
only as far as its range plus four tiles, along the line to the
approaching gun. Leave the gun moving. This tests whether the
length of the withdrawal cost the attack its support. Compare
`1b79f5f237` with the original `ef9a59ed5f` on the fourteen
affected seats above. This selection favors situations where a
different move is possible. Keep it separate from the map scores.

Eleven replays ran to defeat or minute 124. The last three, both
sides of 61820 and the first side of 61824, needed a longer window
and ran to defeat or minute 300. On 61807 the order never changed.
Twelve changed at the same instant as the longer move. On 61824
the shorter rule applied 4.104 seconds earlier. Start each window
at its actual first difference and match the departing soldiers
and the first person hit. All thirteen fights have ten minutes
of follow-up.

| Minutes | First soldier dead | Tower losses | All losses | Damage from towers | Gun hits | Gun damage | Towers destroyed | Raw exchange |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 10 → 2 | 16 → 11 | 30 → 23 | 6,636 → 5,440 | 60 → 60 | 11,079 → 9,750 | 1 → 2 | −1,590 → −635 |
| 2 | 10 → 2 | 19 → 19 | 35 → 43 | 7,372 → 9,485 | 272 → 215 | 39,449 → 36,675 | 5 → 7 | −590 → 275 |
| 5 | 12 → 7 | 39 → 33 | 166 → 179 | 14,094 → 14,459 | 701 → 533 | 102,486 → 85,185 | 11 → 12 | 3,830 → −2,290 |
| 10 | 12 → 11 | 48 → 40 | 279 → 266 | 18,839 → 19,746 | 931 → 822 | 140,701 → 132,826 | 17 → 20 | 3,910 → 3,105 |

The extra move kept eight of the first victims alive for two
minutes. Both troops lost under the new orders also died within
two minutes under the previous orders. The rest of the
formation lost 41 troops, up from 25. Removing the largest
increase still leaves four more total deaths. Raw exchange
improved in nine fights and fell in three. Its mean gain of
67 drops to a small loss when the best fight is removed.

Ten minutes after the move, the formation had lost thirteen fewer
soldiers, all accounted for by one fight. Guns did less damage
in eight fights and more in four. The columns destroyed three
more towers but 32 fewer completed buildings overall, with fewer
buildings in ten fights. They killed 152 workers, down from 195.
Keep the existing distance limit. Try bringing the other troops
within tower range back with the first soldier while the guns
close the distance.

[Replay checks](results/classic_pace_edge_checks.csv) ·
[Order details](results/classic_pace_edge_moves.csv) ·
[Column windows](results/classic_pace_edge_columns.csv) ·
[Tower casualties](results/classic_pace_edge_deaths.csv) ·
[Paired changes](results/classic_pace_edge_totals.csv)

The last two columns in the changes table give totals after
omitting the greatest and smallest numerical change. The first
death field in the column table is a time in milliseconds when
observed, blank if still alive at the end of that window.
