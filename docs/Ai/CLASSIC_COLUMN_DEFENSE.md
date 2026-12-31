# The two cavalry lines against Yellow's column

Eight Cataphracts and 28 Phalanxes destroyed the entire
[game eight column](CLASSIC_GAME_8.md#why-the-first-column-kept-fighting)
in all 12 initial deployments. With 44 Phalanxes, the same column
cleared every guard and every tower in all 12. Substituting Bronze
Spear Cavalry also lost all 12 defenses.

## What the same budget buys

Keep the guard at 2,640 in listed troop prices. Two Phalanxes cost
60 food and 60 iron. One rider costs 60 food and 60 gold. Eight
riders move **480 from iron to gold**. Keep all five upgrades on the
Phalanxes, costing another 840. The cavalry has stock attributes.
These engagements assume the stable, unit lines and troops already
exist. They do not price unlocking a line, the production buildings,
civilization discounts or the time to assemble the troops.

The attack has the same 14 Composite Bowmen, eight Crossbowmen,
six Barbarians and two Trebuchets as Yellow's first engagement.
Keep the front, normal and rear gun placements, both approaches
and zero or two towers. Use Classic's ordinary gun hunt for all
defenses. The exchange is from the **defender's** perspective,
summing the list price destroyed less the list price lost across
the 12 deployments. Exclude buildings.

| Riders | Phalanxes | Attacks wiped out | Guns destroyed of 24 | Barracks saved | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| None | 44 | 0 | 2 | 2 | −25,190 |
| 8 Horsemen | 28 | 0 | 22 | 6 | −7,850 |
| 16 Horsemen | 12 | 2 | 24 | 11 | +3,010 |
| 8 Bronze Spear Cavalry | 28 | 0 | 9 | 2 | −22,010 |
| 16 Bronze Spear Cavalry | 12 | 0 | 13 | 5 | −20,590 |
| 8 Cataphracts | 28 | 12 | 24 | 12 | +20,760 |
| 16 Cataphracts | 12 | 12 | 24 | 12 | +33,360 |

## Change the attacking army

Repeat at two more deployments, with zero or two towers at each.
Also vary just the eight Crossbow slots. Add all three other
[recorded armies](../../tools/classic_ai/battles/escort_screen.py).
Each entry gives **barracks saved out of four** and total defending
military exchange. Hold the infantry and rider prices fixed within
each row. The three other attackers have different list prices and
equipment. Compare across the row.

| Attack | 44 Phalanxes | 28 and 8 Cataphracts | 28 and 8 Knights |
| --- | ---: | ---: | ---: |
| Yellow | 0 / −7,700 | 4 / +6,430 | 2 / −4,520 |
| Replace Crossbows with Composite Bows | 2 / −7,250 | 4 / +5,680 | 4 / −3,000 |
| Replace Crossbows with Phalanxes | 3 / +430 | 4 / +5,060 | 4 / +5,480 |
| 57904 P2, Javelins and Chariot Archers with Phalanxes | 4 / +9,760 | 4 / +10,240 | 4 / +11,980 |
| 57903 P1, Vikings, Phalanxes and Persian Cavalry | 4 / +11,460 | 4 / +9,960 | 4 / +12,000 |
| 57901 P1, Barbarians and Pikemen | 2 / −5,040 | 2 / −1,200 | 4 / +5,610 |

The two cavalry lines have the same listed price, speed and reload.
The [unit data](../../data/db/dbobjects.csv) give Cataphracts 440 HP
and six arrow armor. Knights have 400 HP and zero arrow armor.
The Knight has ten armor against Barbarian attacks, the Cataphract two.
Knights have 38 listed attack and a 200% damage factor against
Barbarians. Cataphracts have 24 and 150%. The counter table favors
Cataphracts against both kinds of bow and Knights against Barbarians.

This agrees with the [escort tests](CLASSIC_RAID_ROSTERS.md).
Check the observed opponents before choosing a line. Even eight
riders can leave the defense thin against a large formation.
In the eight-Cataphract rematch with Yellow, one attack cleared
the guard and took 210 HP off the barracks before the time limit.

## When the upgrade actually arrived

At 92:56 in game eight Yellow ordered 31 Horsemen on the same tick
at its new stable. It spent 1,860 gold, leaving 12. At 93:13
it paid for Knights. That converts Bronze Spear Cavalry. Cataphract
research, which converts Horsemen, began at a different stable at
101:32. Yellow already had ten Horsemen by then. The two lines
have [separate conversion effects](../../data/db/dbeffects.csv).

This large order was unusual. In the 48 reference seats on maps
58601–58624, measured to the game end, 43 players trained Horsemen.
Only 31 out of 854 Horseman orders came after the first Dark Age
sample and before Cataphract research. No player ordered four of
those in one tick. Keep the [orders by seat](results/classic_pace_archery_riders.csv)
separate from game eight. A count before research includes any wait
for a stable, resources, or another prerequisite.

## Reproduce

Use the [column defense panel](../../tools/classic_ai/battles/column_defense.py)
in the [battle runner](CLASSIC_BATTLES.md). Write the JSON schedule,
run it with `--replay` for 480 seconds, then pass the result directory to
`--score`. For the second panel set `--columns` on both the schedule
and scoring commands. The first 303 seconds allow the five paid
improvements to complete, then both sides receive combat orders.
Require the same test site and deployment footprint within a set.
Every Phalanx starts with full health and the same speed and attack.
The [252 fights](results/classic_pace_archery_mounted.csv) include
the four- and sixteen-rider alternatives. In the file `military_net`
uses the attacker's sign. Repeating the 96 original fights of the second
panel with Knights added as another choice reproduced every field
except the row indices. Count the repeated fights only once.
