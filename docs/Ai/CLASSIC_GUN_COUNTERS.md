# What stops a gun line

[Mixed formations](CLASSIC_LINE_SUPPORT.md) test how many riders
to bring alongside infantry and when mounted guns beat heavy cavalry.

A Royal Cuirassier is a good answer to a Musketeer when enough riders
arrive together. In the open, 15 against 30 won 31 of 32 fights on
the confirmation maps. Twelve won just three. At that lower strength
the cavalry still came out slightly ahead on the price of units
destroyed. A positive exchange can leave the defender in control of
the ground.

## Read the table in the right direction

[Class data](../../data/db/dbobjects.csv) lists responses on the
**target**. Classic weights the three slots 3, 2 and 1 when choosing
counter troops. A Musketeer or Grenadier lists kinds 4, 4 and 10,
which gives five votes to kind 4 and one to field cannon. An
Arquebus lists 7, 4 and 10. A kind can include more than one class.
For example, an old Longsword and a Royal Cuirassier share kind 4.
A Musketeer's ammunition gets 300% against the sword family and 100%
against the rider. Use the actual class before buying.

The second lookup is the attacker's ammunition on the target's
[family](../../data/db/dbfamily.csv). The [battle helper](../../tools/classic_ai/battles/scenarios.py)
reports both directions along with weapon, armor, reload, range and
price. It leaves actual damage to the simulator.

| Attacker | Price | Range | Damage factor against gun infantry | Gun armor |
| --- | ---: | ---: | ---: | ---: |
| Royal Cuirassier | 120 | 0.6 | 150% | 20 |
| Imperial Cuirassier | 120 | 0.6 | 150% | 31 |
| Culverin | 375 | 7 | 100% | 43 |
| Bronze Cannon | 375 | 8 | 100% | 43 |
| Sharpshooter | 300 | 8 | 1,200% | 0 |
| Halberdier | 60 | 0.5 | 100% | 0 |
| Musketeer | 80 | 5 | 90% | 0 |
| Grenadier | 80 | 6 | 90% | 0 |

Culverins and Bronze Cannon are field weapons. Do not count them
toward a battery for attacking towers and walls.

## A duel and a full engagement give different answers

The [field records](results/classic_firearm_counters.csv) contain
40 duels, 224 fights under a common resource limit, and 672 cavalry
charges. On two maps, in both seats, each Sharpshooter's first hit
killed the opposing Musketeer or Grenadier before it could deal
damage. Cuirassiers and field cannon also won their eight duels
each. Halberdiers lost all eight.

Use 2,400 resources per side and ordinary group orders on both
sides, then repeat with the enemy on guard orders. The opponents
are 30 Musketeers in Imperial and 30 Grenadiers in Industrial.
Each column covers 16 fights across four maps, two seats and two
orders. A win wipes out the opposing force with attackers left.
Exchange is the cost of enemy units lost less our losses, per fight.

| Response | Imperial wins | Imperial mean / median | Industrial wins | Industrial mean / median |
| --- | ---: | ---: | ---: | ---: |
| 30 of the same infantry | 12 | +355 / +600 | 9 | +140 / +320 |
| 20 melee Cuirassiers | 16 | +1,958 / +1,920 | 16 | +2,175 / +2,160 |
| 8 Sharpshooters | 0 | −1,040 / −1,040 | 0 | −1,415 / −1,360 |
| 6 field cannon costing 2,250 | 16 | +2,236 / +2,400 | 16 | +2,236 / +2,400 |
| 40 Halberdiers | 0 | −2,335 / −2,320 | 0 | −2,400 / −2,400 |
| 15 gun infantry and 4 Sharpshooters | 0 | −1,150 / −1,120 | 0 | −1,475 / −1,520 |
| 15 gun infantry and 10 riders | 16 | +2,015 / +2,000 | 16 | +2,052 / +2,040 |

A Sharpshooter takes twelve seconds to reload. The Musketeer takes
four seconds and the Grenadier three. A field cannon has area damage.
The equal-infantry rows show that formation, order and initiative can
matter even when the rosters are the same.

## How many reach melee

Use new seeds and compare charges against 24 and 30 Musketeers on
guard orders. Four pilot maps precede eight confirmation maps.
Each confirmation cell below covers both seats and formation widths
of four and ten on all eight maps. There are no walls, towers,
chokepoints or human focus-fire orders in these tests.

| Riders | Wins vs 24 | Exchange vs 24, mean / median | Wins vs 30 | Exchange vs 30, mean / median |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 0 | −258 / −240 | 0 | −572 / −560 |
| 10 | 25 | +932 / +1,200 | 0 | −290 / −280 |
| 12 | 32 | +1,459 / +1,560 | 3 | +215 / +120 |
| 15 | 32 | +1,549 / +1,560 | 31 | +1,735 / +1,800 |
| 20 | 32 | +1,702 / +1,680 | 32 | +2,036 / +2,040 |

Of 384 riders in the 12 against 30 comparison, 14 died before their
side's first damaging hit. Across the whole fight 28 died without
connecting. Most losing forces made contact. Use the ratio as a
starting point when enough enemy gun infantry have been seen.
The result says little about a handful of riders fighting through
an escort or about a human concentrating the opening shots.

## What protects a battery

Repeat the [town battery test](CLASSIC_BATTERY_MIX.md) with two
Basilisks, two Bombards and 1,920 spent on escorts, or 3,400 in
total. The [escort results](results/classic_imperial_escorts.csv)
start with 32 pilot setups, then 192 new ones. In the pilot,
32 Halberdiers cleared 23 towns and 24 Musketeers cleared 22.
In confirmation it was 162 and 128. Against zero or twelve guards
both cleared all 96. With 30 guards, including melee cavalry, the
Halberdiers cleared 29 of 48 against just three for Musketeers.

| Escort at the same cost | Clears | Barracks down | Guns lost | Mean military exchange |
| --- | ---: | ---: | ---: | ---: |
| 32 Halberdiers | 162 | 117 | 271 | +83 |
| 24 Musketeers | 128 | 105 | 368 | −224 |
| 18 Musketeers and 4 Royal Cuirassiers | 129 | 101 | 374 | −232 |
| 18 Musketeers, 1 Sharpshooter and 2 Hand Cannoneers | 109 | 89 | 426 | −655 |

This tests a specific mixed defending army and a fixed attack
order. The results support keeping existing melee escorts and
checking the defenders before sending a battery into a strong town.

## Reproduce

Use [musket_counters.py](../../tools/classic_ai/battles/musket_counters.py)
and [imperial_escorts.py](../../tools/classic_ai/battles/imperial_escorts.py)
with a new JSON path and `--seeds` followed by the listed integers.
Pass that file to [run.py](../../tools/classic_ai/battles/run.py)
with `--replay` and the same split PGO executable used for both
controllers. Use 180 seconds for field studies and 300 for escorts.

| Panel | Seeds | Generator settings |
| --- | --- | --- |
| Duel | 3770–3771 | `--single` |
| Meeting and guard | 3772–3775 | defaults, then `--hold` |
| Charge pilot | 3776–3779 | `--charge 24 --hold`, then `--charge 30 --hold` |
| Charge confirmation | 3780–3787 | same two charges |
| Escort pilot and confirmation | 3756–3757 and 3758–3769 | eight draws per seed |

The CSV files concatenate the verified `engagements.csv` rows with a
panel label. The controller uses fog and ordinary commands after
deployment. Each matched formation shares one cleared footprint.
The [scorer](../../tools/classic_ai/battles/score.py) uses positive
enemy damage for contact. Same-tick deaths count as simultaneous.
If the attackers never hit, all their losses through the engagement
end count as losses before contact. The duel and meeting rows were
rescored after adding these fields. Every previous field matched.
