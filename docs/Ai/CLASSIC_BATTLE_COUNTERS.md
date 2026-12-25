# Which soldiers keep a battery alive?

Start a Bronze Age escort with Phalanxes. If the opposing army is mixed,
compare replacing half with Javelins or Short Swordsmen. These choices
kept the guns alive against several different guards, including the
mounted response Classic already sends. Building the army on time is a
separate test.

## Five Catapults and an escort

Keep **1,680 resources for the escort** and 1,500 for the five Catapults.
Give the defender two towers and 1,680 in guards. Each escort faces five
sets of guards in both seats on three maps. A clear requires a surviving
attacker and the destruction of every mobile guard and tower. A loss
is one of the 150 Catapults deployed across those 30 fights. Military
exchange counts the cost of guards killed less attackers lost.

| Escort | Clears of 30 | Guns lost | Military exchange |
| --- | ---: | ---: | ---: |
| 28 Phalanxes | 30 | 16 | +29,100 |
| 14 Phalanxes, 12 Javelins | 30 | 15 | +27,670 |
| 14 Phalanxes, 14 Short Swordsmen | 30 | 20 | +29,160 |
| 14 Phalanxes, 12 Bowmen | 27 | 42 | +10,820 |
| 24 Javelins | 24 | 44 | +9,220 |
| 28 Short Swordsmen | 24 | 53 | +10,260 |
| 7 Phalanxes, 7 Short Swordsmen, 12 Bowmen | 24 | 54 | +6,230 |
| 24 Bowmen | 12 | 95 | −44,800 |

The [individual matchups](results/classic_battle_screens.csv) explain
the recommendation. With 28 Phalanxes, 12 of the 16 guns lost were
against Bronze Spear Cavalry. Against that guard the all-Bowman escort
lost only five, but it lost every gun to Horsemen, to Short Swordsmen
and to the mixed guard of seven Horsemen, seven Short Swordsmen and
six Bowmen. An escort should still work when the enemy trains something
else after the last scouting report.

## Check the data against the fight

For each attacking class use the target's three counter kinds, weighted
3, 2 and 1 in order. Look up the ammunition column in the *defender's*
family. These are two distinct values. A zero weight leaves the class
eligible to fight. Health, armor, range, movement, focus and the number
of units a budget buys all affect the result.

The [field test](results/classic_battle_frontage.csv) spends 840 per
side, with widths of four, eight and twelve, both directions and both
seats. It ran 1,728 fights on four new maps. The report kept 1,664
distinct deployments with orders after checking the repeats. For
example, a rank of seven riders is identical at widths eight and twelve.
Swapping two identical sides can replay the same combat. Treat these
as comparisons within a map. The sample contains four maps.

| Attacker against defender | Weight | Family damage | Clears | Exchange, mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phalanx against Horseman | 3 | 140% | 48/48 | +822.50 | +840 |
| Phalanx against Bronze Spear Cavalry | 0 | 100% | 47/48 | +395.00 | +420 |
| Javelin against Phalanx | 0 | 100% | 44/48 | +360.21 | +420 |
| Bowman against Phalanx | 3 | 100% | 41/48 | +320.00 | +420 |
| Short Swordsman against Phalanx | 0 | 100% | 0/48 | −698.75 | −720 |
| Bowman against Javelin | 3 | 100% | 48/48 | +612.50 | +630 |

The [randomized siege comparison](results/classic_battle_fuzz.csv)
varies the counter choice, escort size, gap, direction, frontage,
towers and gun count. Across 96 paired starts Classic's siege orders
cleared 74 positions, versus 64 for a rush. Gun losses fell from 80
to 52. Including structures, the exchange improved by a mean 436.2,
median 195. Three results were worse, 34 tied and 59 improved.

## How much cavalry can a defense spare?

[400 fights](results/classic_battle_small_flank.csv) hold the enemy at
five Catapults and 28 Phalanxes. The defender exchanges two Short
Swordsmen for each extra rider. Each row below compares eight starts
per order, with two rider classes, two seats and two maps. The flank is
the experimental early wing in the battle harness. The normal response
is Classic's militia. The two columns include the same two towers.
The larger budget also has more infantry and thirteen Bowmen instead
of six.

| Riders | Guns destroyed at 2,030, normal / flank | At 3,180, normal / flank |
| ---: | ---: | ---: |
| 1 | 1 / 1 | 36 / 40 |
| 2 | 5 / 8 | 37 / 40 |
| 3 | 5 / 16 | 32 / 40 |
| 4 | 5 / 20 | 38 / 40 |
| 6 | 6 / 36 | 18 / 40 |

Every lighter defense in these two columns was overrun, even when
almost all the guns fell. At equal total cost the six-rider wing
prevented five overruns and lost 28 of 48 riders, versus 47 under the
ordinary response. This is evidence for a maneuver with local support.
It gives no estimate of the cost of building a stable, training the
riders, or leaving a mine unguarded.

## Reproduce

Use the same [battle setup](CLASSIC_BATTLES.md#reproduce-the-tables),
with the AI from `d6b35bdef1` and the executable whose SHA-256 starts
`c43b19697b56`. Use a new output directory. These four suites need
no treatment file.

```bash
set -eo pipefail
b=tools/classic_ai/battles
python3 -IB "$b"/run.py "$out/frontage" --exe "$sim" \
    --suite frontage --both-seats --seeds 1874 1884 1894 1904 --jobs 1 --seconds 150
python3 -IB "$b"/run.py "$out/escorts" --exe "$sim" \
    --suite escorts --seconds 300 --both-seats --seeds 1843 1858 1860
python3 -IB "$b"/run.py "$out/few" --exe "$sim" \
    --suite few --seconds 300 --both-seats --seeds 1843 1858
python3 -IB "$b"/run.py "$out/fuzz" --exe "$sim" \
    --suite fuzz --seeds 1874 1884 1894 1904 --both-seats --seconds 180 --jobs 1 --draws 12
python3 -IB "$b"/report.py "$out"/frontage --overview --by unit opposing weight percent \
    --metrics clear lost_fight military_net
python3 -IB "$b"/report.py "$out"/escorts --overview --by escort guard \
    --metrics clear guns_lost towers_down military_net
python3 -IB "$b"/report.py "$out"/few --overview --by mounted defense response \
    --metrics clear guns_lost towers_down riders_hit hit_first rider_losses military_net
python3 -IB "$b"/report.py "$out"/fuzz --orders rush classic --metrics clear guns_lost total_net
```
