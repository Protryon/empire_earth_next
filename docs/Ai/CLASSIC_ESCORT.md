# Keep infantry out of tower fire while the guns work

The [follow-up tests](CLASSIC_SIEGE_ORDERS.md) trace two real attacks
and isolate gun purchases from the changes to infantry orders.

The player in [game four](CLASSIC_GAME_4_WALLS.md) described two separate
orders. Let the guns bring down the towers. If infantry take a hit, bring
them back, protect the guns and advance after the breach. The distinction
matters even when there is a hole in the wall. A second tower may still
cover it.

## Start from the same fight

In a natural Classic game on 1724, the second seat sent 35 raiders,
including a Trebuchet. There were two other attacking parties nearby.
A tower stood at (61, 64) and a wall section at (58, 66). The gun
outranged the tower by two tiles. A normal attack order could still
leave it behind the formation, out of range. The AI on the other side
used [forward towers](CLASSIC_FORWARD_TOWERS.md).

Save at 143:18.281, keep every unit, queue, enemy script and AI memory,
change the attacker's group orders and run to 150:00. The unchanged
continuation matched all 470 remaining checksum samples. Match the
named gun and victims by ID. Count tower kills against the whole
attacking player, including separate armies.

| Orders | HP off tower | HP off wall | Shots landed by that tower | Attackers killed by all guard towers | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| Wait for the gun with ordinary attack orders | 0 | 0 | 18 | 3 | Both standing |
| Pick a firing tile, link nearby infantry | 3,121 | 2,625 | 7 | 6 | Tower and gate down |
| Same with time to finish the shot | 3,121 | 7,875 | 7 | 1 | Tower and gate down |
| Also check the far side before crossing | 3,119 | 9,986 | 7 | 3 | Tower and wall down |

One gun did all the listed damage. It survived all four branches.
The middle two also destroyed a replacement tower foundation. A
gate's four dependent pieces disappeared with it. Only the piece
credited to the attacker counts. The original 6,300 damage hit a
different target. The control already had an early escort policy.

At 148:31.781 the original seven-minute limit released all 35 raiders.
Other attackers went after a house within a second tower's reach.
Extending the raid while firing kept the nearby parties together.
In the last branch the wall fell at 149:31.175 and all 35 raiders
were still present when the group disbanded about two seconds later.
An extension can also delay the next raid. It needs both a progress
check and a deadline.

A second save at 144:10.436 reproduced all 409 remaining samples.
Starting the last policy there destroyed the tower and a gate, with
two hits returned by the tower and no tower deaths. The control left
both standing and took twelve hits, also without any tower deaths.
This is the same game under a different intervention time.

[Earlier branches](results/classic_escort_early.csv) ·
[Later branches](results/classic_escort_late.csv)

## Test the sequence of orders

The isolated drill starts three Catapults and fourteen Spearmen
opposite fifteen Bronze wall tiles. Towers can stand four tiles
outside or inside the line. Some drills add a settlement ten tiles
behind it, a second wall, a separate group or a sortie. Both players
use normal combat. The fixture uses test-only placement and runs the
actual Lua group step. There is no scripted defender repair, economy
or reinforcements beyond the named Horsemen. All positions, HP and
IDs must agree at formation. The scorer checks the checksum trace for
an early divergence. It also rejects changed scripts outside the
groups module and incomplete layouts.

A breach crossing is the first observed step behind the original
wall, inside its ends and within one tile of a section already lost.
Going around the wall does not count. A deep arrival requires the
same unit to reach six tiles behind the line within six tiles of the
center. Last occupancy is sampled separately. Crossing, taking the
settlement and staying there answer different questions.

### One group

Four map layouts, 330 seconds each. The first order change separates
gun fire from escort movement and keeps a single wall target. Entries
show control → changed totals.

| Drill | Infantry deaths | Gun deaths | Towers down | Crossings | Deep arrivals |
| --- | ---: | ---: | ---: | ---: | ---: |
| One forward tower | 9 → 0 | 0 → 0 | 4 → 4 | 0 → 68 | 0 → 68 |
| Tower behind the wall | 0 → 0 | 0 → 0 | 0 → 4 | 1 → 64 | 0 → 56 |
| Raid into two towers | 5 → 1 | 0 → 0 | 0 → 8 | 0 → 67 | 0 → 67 |
| One gun and a settlement | 14 → 0 | 0 → 0 | 4 → 4 | 0 → 0 | 0 → 0 |
| Two guns and a settlement | 9 → 0 | 0 → 0 | 4 → 4 | 0 → 64 | 0 → 56 |
| Four Horsemen charge a gun | 10 → 1 | 4 → 2 | 4 → 4 | 0 → 65 | 0 → 55 |

The first row had 22 tower hits on infantry, then three on infantry
and one on a gun. A single gun can take a tower in this time and still
fail to make a passage. On the sortie, withdrawing all guns or only
the threatened gun still lost two guns in four games. Each lost two
infantry. The second version did take all four settlements, compared
with three under the basic order. Keep mobile opposition in the test.

[Original 44 drills](results/classic_escort_control.csv) ·
[Separate the guns](results/classic_escort_group.csv) ·
[Move every gun](results/classic_escort_withdraw.csv) ·
[Move a threatened gun](results/classic_escort_dodge.csv)

### Two independent attacks

Put seven of the fourteen Spearmen in a separate attack, step it
before the guns on four maps and after them on the same four. With
changes confined to the battery, 56 infantry died and 80 units
crossed. Let the other party wait for a nearby working gun engaging
the same tower and just one infantryman died, but only 85 crossed.
Sharing the location of a confirmed opening raised that to 135 with
one death. Of these 111 went deep. Waiting alone left many troops
attacking another piece of the wall.

[Battery alone](results/classic_escort_split.csv) ·
[Wait for the same tower](results/classic_escort_shared.csv) ·
[Use the same opening](results/classic_escort_follow.csv)

### Already under fire

Send the infantry ahead and withhold group orders until one actually
takes a tower hit. In two 420-second games the unmodified orders took
17 hits and lost seven infantry. With a firing position and a shared
wait there were four hits and no deaths. All 34 units crossed through
the breach and both settlements fell.

Move the second tower behind the wall and repeat in both group
orders. The first attempt lost two Spearmen across four trials. On
two further trials with a second wall it took down neither rear wall,
even though both settlements fell. The final trial lets the guns
advance a few tiles first, checks for a newly exposed tower and keeps
an opening in use while targeting a different wall beyond it. In the
four single-wall trials no Spearmen died, all 68 units crossed, 62
went deep and all four settlements fell. In the two double-wall
trials it lost one soldier, opened both walls on each map, took both
settlements and recorded 26 crossings through the first hole. The
control lost twelve Spearmen and took neither settlement.

[Original](results/classic_escort_layers.csv) ·
[Deploy guns](results/classic_escort_deploy.csv) ·
[Pull back after damage](results/classic_escort_hit.csv) ·
[Check beyond the opening](results/classic_escort_stage.csv)

## Check the complete staged approach

Repeat all thirteen earlier drills with the same fixture revision in
both seats. There are four maps, eleven mixed orders per map and two
single-type controls. Across the 44 mixed attacks the orders produced
the following totals.

| Measure | Original | Staged |
| --- | ---: | ---: |
| Hits on Spearmen | 414 | 39 |
| Hits on Catapults | 17 | 27 |
| Spearmen lost | 181 | 3 |
| Catapults lost | 4 | 1 |
| Towers destroyed | 48 | 60 |
| Breach crossings | 2 | 669 |
| Deep arrivals via breach | 0 | 614 |
| Units still deep at last sample, any route | 13 | 599 |
| Settlements taken in 36 drills with one | 1 | 29 |

The guns took ten more hits despite losing three fewer weapons. All
eight controls without a gun or without an escort reproduced every
checksum. This measures a particular fight in four map layouts.
Neither the drills nor the two saves are estimates of win rate.

[Matched control](results/classic_escort_recheck.csv) ·
[Staged attack](results/classic_escort_recheck_stage.csv)

## What happened in normal games

These are small paired Prehistoric starts through the common 150-minute
cut or the earlier ending. Reverse puts the candidate against
`screenwall`. Maps repeat across variants. Each cell is a within-pair
change to the resource delivery lead, our deposits less enemy deposits,
or the sum of changes to the military exchange. A positive exchange
saves more military replacement cost than the other side. Keeping the
mean after dropping the best map checks sensitivity to a single result.
Inactive pairs stay in the table.

| Test | Changed / pairs | Mean | Median | Without best | Exchange total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Extra gun allowance | 5/5 | −2,692 | −4,815 | −6,278 | −4,690 |
| Extra gun, reverse | 3/3 | +11,269 | +645 | −874 | −7,155 |
| Battery only, normal budget | 1/2 | −867 | −867 | −1,734 | −305 |
| Same, reverse | 0/3 | 0 | 0 | 0 | 0 |
| Battery only, funded gun | 2/3 | +7,013 | +648 | +324 | +5,085 |
| Same, reverse | 2/5 | −1,102 | 0 | −1,378 | +2,385 |
| Share the wait | 3/3 | −24 | −1,713 | −3,406 | +2,520 |
| Same, reverse | 3/3 | −5,125 | −1,651 | −7,964 | +7,690 |
| Firing position and time | 4/5 | −2,548 | −1,269 | −4,646 | +5,225 |
| Same, reverse | 3/5 | −2,199 | 0 | −3,042 | +7,525 |
| Also check next tower | 2/3 | +367 | 0 | −2,207 | +7,820 |
| Same, reverse | 3/3 | −2,285 | −1,932 | −3,954 | +3,675 |

The first two rows compare the second-gun purchase rule against
ordinary Classic and the passive observer respectively. On 1780 the
candidate won at 135:55 and the continued control also won at 162:00.
The other rows compare against the same production rule with ordinary
group orders. Most interventions improved the military exchange.
There is a cost in lost pressure. In three reverse games the staged
policy destroyed the same ten towers, broke two more wall sections,
and the opponent lost 73 fewer buildings in total. In the five
ordinary firing-position trials the largest loss of delivery lead
came from 1777. There all special calls targeted walls, with no tower
target at all. That army spent time waiting where it could have
pressed the attack.

The heavy-gun case on 1780 needs a separate check. Five Catapults
and six other units advanced together. After the escorts died the
five guns were attacking short swordsmen, who destroyed all five
between 106:30 and 106:45. The single extra purchase had been made
at 88:00. The other weapons came through ordinary orders.

Keep the tower response and the decision to wait on an unguarded
wall separate in future tests. Likewise compare a useful first gun
separately from the mix of units recruited for the rest of the party.

[Games](results/classic_escort_games.csv) ·
[Timing windows and totals](results/classic_escort_totals.csv) ·
[Fire and building loss by ID](results/classic_escort_targets.csv) ·
[Continued control](results/classic_escort_extension.csv) ·
[Reproduction](CLASSIC_ROLL_DEVELOPMENT.md#escort-and-firing-position)

A `fort.volley` is a choice of target. The hit columns require a
combat event on that ID from a known gun on the attacking side.
Two groups can attack the same target. Attribute each hit once to
the most recent applicable call. Return hits include that tower's
shots against other parties. `built` distinguishes a finished target
from a foundation. Read the events in log order even at equal times.
On reverse 1778 the killing blow of 166 HP and the new target both
arrived at 7,632,872 ms. Closing the old order before processing the
hit missed a tower kill. The corrected analysis reports both towers.
