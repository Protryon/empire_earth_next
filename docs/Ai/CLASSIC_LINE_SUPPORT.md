# Which support belongs with gun infantry

The [counter table](CLASSIC_GUN_COUNTERS.md) points to melee riders
against Musketeers. The same rider has a counter. In 16 attacks on
20 Royal Cuirassiers, 30 Musketeers lost every time. A force of 16
Musketeers and eight Carabineers won all 16. Against 30 Musketeers,
that mounted gun formation lost every time.

## Imperial formations

The [800 records](results/classic_imperial_support.csv) cover both
attack directions in eight map seeds with five defending formations
and ten attacking formations. Each side has a budget of 2,400.
An army with Carabineers costs 2,360 because the remaining 40
cannot buy another unit. All others cost exactly 2,400.

Each column shows the number of formations cleared in 16 fights.
The defenses from left to right are 30 Musketeers, 20 Royal
Cuirassiers, ten of those riders with 15 Musketeers, eight
Carabineers with 16 Musketeers and 12 Halberdiers with 21 Musketeers.
The last two columns give military exchange for the attackers over
all 80 fights in a row. Each defense is equally common by design.

| Attacker | Guns | Riders | Mixed | Mounted guns | Spears | Mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 30 Musketeers | 12 | 0 | 0 | 16 | 16 | +68 | +720 |
| 4 riders first, 24 Musketeers | 14 | 0 | 0 | 16 | 16 | +40 | +960 |
| 4 riders last | 16 | 0 | 0 | 16 | 16 | +340 | +1,500 |
| 6 riders first, 21 Musketeers | 16 | 0 | 1 | 16 | 11 | +48 | +520 |
| 6 riders last | 16 | 0 | 0 | 16 | 16 | +397 | +1,620 |
| 10 riders first, 15 Musketeers | 16 | 0 | 5 | 16 | 7 | +181 | +420 |
| 10 riders last | 16 | 0 | 0 | 16 | 15 | +480 | +1,480 |
| 8 Carabineers and 16 Musketeers | 0 | 16 | 0 | 9 | 0 | −783 | −1,240 |
| 8 Hand Cannoneers and 21 Musketeers | 11 | 0 | 0 | 16 | 16 | −64 | +875 |
| 4 Sharpshooters and 15 Musketeers | 0 | 0 | 0 | 14 | 6 | −935 | −1,160 |

First and last refer to initial rank order. The units use Classic
commands once the fight starts. A handful of riders becomes much
more useful with supporting fire. The [pure charge](CLASSIC_GUN_COUNTERS.md)
needed 15 to reliably beat the same 30 Musketeers. Four starting
behind 24 Musketeers sufficed here. That finding changes the useful
purchase target when infantry is already present.

Two seeds produced the first 200 encounters. On six new seeds,
against the spear formation, ten riders starting last won 11/12
against 7/12 starting first. That is a smaller difference than
the initial 4/4 against 0/4. The mixed rider and musket defense
also explains why one formation should not apply everywhere.
The ten riders starting first beat this particular defense five
times in the second set. The same riders starting last never did.

## What else changes the result

In [520 additional battles](results/classic_line_opposition.csv),
the 200 Imperial meeting engagements used the same force budgets
with both sides advancing. The mounted gun answer won four of four
against pure melee cavalry and none against pure Musketeers. Matching
the mixed guard with ten riders and 15 Musketeers won three of four
in each rank order. An attacking army coming out of a town can
give a different fight from an army holding its ground.

The remaining 320 encounters sample Renaissance and Industrial.
Eight mounted shooters with 16 gun infantry beat the pure melee
riders in three of four Renaissance trials and four of four
Industrial trials. In both eras they lost all four against pure
gun infantry. These are small checks on whether the pattern
extends across upgrades.

### Field cannon and siege guns serve different purposes

In [160 attacks on guarded towns](results/classic_imperial_field.csv)
the town faced two Basilisks, two Bombards and an escort bought
from the same 3,400 total allowance. Replacing Musketeers with
Culverins thinned the escort. These field cannon did well on
open ground against a single enemy class. Here they gave up
protection for the battery.

| Culverins | Musketeers | Price | Clears out of 32 | Rear kills | Breach guns lost | Mean military exchange |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 24 | 3,400 | 19 | 18 | 60 | −311 |
| 1 | 19 | 3,375 | 18 | 16 | 66 | −705 |
| 2 | 14 | 3,350 | 17 | 14 | 75 | −944 |
| 3 | 9 | 3,325 | 13 | 12 | 88 | −1,412 |
| 4 | 5 | 3,380 | 9 | 8 | 95 | −1,916 |

## Reproduce

Generate the following cases with
[line_support.py](../../tools/classic_ai/battles/line_support.py)
and run each case file with the same
[battle runner](../../tools/classic_ai/battles/run.py) using
`--replay`, `--seconds 180` and the split PGO simulator. Each
guard and attack pair shares the same cleared footprint across all
recruitment variants. The mirrored seats use the same seed and
geometry. They are not independent map draws.

* Imperial guarding uses seeds 3820–3821 and 3822–3827 with age 7.
* Other ages use 3828–3829 and `--ages 6 8`.
* Imperial meeting uses 3830–3831 with `--meeting`.
* For the fortified town use
  [imperial_escorts.py](../../tools/classic_ai/battles/imperial_escorts.py)
  with `--seeds 3788 3789 --field --draws 8` and 300 seconds.

## Varying how much of the army rides

In [1,600 more Imperial battles](results/classic_mounted_support_grid.csv)
the opposition spent its 2,400 on 0, 4, 10, 14 or 20 Royal
Cuirassiers. It spent the rest on Musketeers. The opponent put
riders in front. The attacker placed the Musketeers first and
used the [protected charge trial](../../tools/classic_ai/pilots/campaign/fieldriders.patch).
Each cell gives clears in 16 battles, eight against a position
and eight meeting an advancing enemy. Within a panel the same
initial deployment is used for both sides of a comparison.

| Panel | Musketeers | Cuirassiers | Carabineers | 0 | 4 | 10 | 14 | 20 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mounted | 30 | 0 | 0 | 8 | 3 | 0 | 0 | 0 |
| Mounted | 23 | 0 | 4 | 0 | 0 | 0 | 0 | 1 |
| Mounted | 16 | 0 | 8 | 0 | 0 | 0 | 0 | 13 |
| Mounted | 24 | 4 | 0 | 16 | 13 | 0 | 0 | 0 |
| Mounted | 17 | 4 | 4 | 10 | 5 | 0 | 0 | 4 |
| Mounted | 10 | 4 | 8 | 0 | 0 | 1 | 0 | 16 |
| Heavy | 30 | 0 | 0 | 6 | 4 | 0 | 0 | 0 |
| Heavy | 24 | 4 | 0 | 16 | 14 | 0 | 0 | 0 |
| Heavy | 18 | 8 | 0 | 16 | 16 | 9 | 1 | 0 |
| Heavy | 12 | 12 | 0 | 16 | 16 | 11 | 5 | 1 |
| Heavy | 9 | 14 | 0 | 16 | 16 | 14 | 6 | 0 |
| Heavy | 6 | 16 | 0 | 16 | 16 | 15 | 10 | 4 |
| Heavy | 0 | 20 | 0 | 16 | 16 | 16 | 14 | 7 |
| Heavy | 10 | 4 | 8 | 0 | 0 | 0 | 3 | 16 |
| Heavy | 4 | 10 | 6 | 15 | 7 | 3 | 7 | 15 |

The enemy mix matters. A few melee riders worked against gun
infantry. Heavy cavalry beat most mixed lines. Using four riders
and eight mounted shooters beat pure cavalry 32 times in 32 attempts
across the two panels. It lost every fight against pure Musketeers.
The five opponents carry equal weight in this fixture. Their
frequency in real games, the cost of stables and the gold needed
for the next epoch are separate questions.

Run [line_support.py](../../tools/classic_ai/battles/line_support.py)
with `--ages 7 --groups --cavalry mounted` on 3856–3859 and
add `--meeting` on 3860–3863. Repeat with `--cavalry heavy`
on 3864–3867 and 3868–3871 respectively. Use 180 seconds with
`--trial-groups` pointing to the patched `lib/groups.lua`. The
control for that patch is `f0219b91e8`.
