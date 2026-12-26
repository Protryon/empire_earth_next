# Should a small army stay under tower fire?

**Look at the guards as well as the tower.** Six soldiers with two
Sampsons broke a single isolated tower in 12 of 12 fights. Against
the same tower with four defenders, all six died every time. Twelve
soldiers with two Sampsons broke that guarded tower and destroyed
the barracks behind it every time.

A Classic attack on map 2781 made the cost of retreat clear. On the
first tower hit at 3,473,054 ms the group still had seven Sampsons
and five simple bowmen. In 15 game minutes they lost everyone but
destroyed a tower and killed 20 workers. An immediate group recall
saved all 12 and gave up those kills. Both games ended in a win.
Withdrawing delayed victory by 980 game seconds. This motivated a
separate test of the soldiers' ability to take a defended position.

## How much support does a Sampson need?

We took the surviving rosters in order at first contact on 2781,
2782 and 2784. The [672 battles](results/classic_sampsons.csv) use
fresh, full-health units in the simulator. The arena changes the
terrain, formation, starting conditions and opposing forces. These
are controlled tests of those types and numbers, separate from the
original games.

* On 2781 keep the five bowmen. Fill the seven remaining slots with
  Sampsons or macemen.
* On 2782 keep one horseman and three macemen. Replace zero, one or
  both of the two Sampsons with macemen.
* On 2784 keep the five horsemen and three spearmen.

The price column sums the base resource costs. The comparisons keep
head count fixed. A Sampson costs 70 more than a maceman.
A guard is a spearman, a maceman and two simple bowmen. Each entry
below counts fights where **all towers fell** within 195 seconds,
out of 12. Each row combines two layouts, two seats and three tower
types. No workers are present in these four columns.

| Formation | Sampsons | Price | One tower alone | One with guard | Two alone | Two with guard |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 12 from 2781 | 0 | 770 | 8 | 4 | 0 | 0 |
| 12 from 2781 | 2 | 910 | 12 | 12 | 8 | 0 |
| 12 from 2781 | 7 | 1,260 | 12 | 12 | 12 | 6 |
| 6 from 2782 | 0 | 420 | 2 | 0 | 0 | 0 |
| 6 from 2782 | 1 | 490 | 12 | 0 | 0 | 0 |
| 6 from 2782 | 2 | 560 | 12 | 0 | 5 | 0 |
| 8 from 2784 | 0 | 780 | 12 | 7 | 3 | 0 |

With a single guarded tower the 12 with two Sampsons lost 54 of 144
troops and took the rear barracks 12 times. With seven Sampsons they
lost 81 and took it eight times. The first group destroyed 4,300 more
resources than it lost across the 12 fights, the second lost 1,970
more than it destroyed. Against two guarded towers seven Sampsons
broke through six times but still lost 4,660 more than they destroyed.

## Do repairs help?

For each guarded fight, put the same four citizens behind the front
line, first idle and then available to repair. Compare only these
matched positions. Citizens give attackers other targets even when
nobody repairs anything. A worker repairing a tower can also die
before the first repair completes.

| Totals across 84 pairs each | One tower idle → repair | Two towers idle → repair |
| --- | ---: | ---: |
| All towers down | 21 → 21 | 5 → 7 |
| Barracks down | 12 → 14 | 3 → 1 |
| Attacking soldiers lost | 538 → 575 | 651 → 704 |
| Defending workers lost | 197 → 217 | 76 → 91 |
| Attacker net resource change, mean / median | −20.5 / 0 | −53.8 / 0 |

A repair order went through in 51 and 67 fights respectively.
In 20 and 15, recorded hostile damage exceeded the initial tower HP,
a lower bound on how often repairs helped. The resource balance
counts military, worker and completed building prices destroyed
minus military losses. It excludes repair spending, lost income,
movement and replacement time. Both seats showed a lower total
balance for the attacker when repairs were enabled. The median
change was zero in both panels. Avoid using this as a blanket reason
to pull four workers off their jobs.

## Reproduce the fights

The [schedule](../../tools/classic_ai/battles/sampsons.py) uses an
explicit Copper start for Paleo and Copper towers, Bronze for Bronze
towers. A single barracks sits seven tiles behind the tower line.
Widths are six and eight, with gaps of 16 and 18 tiles on 2203 and
2221. Guards use Classic's siege response. Run from the repository
root with a fresh output directory and the path to EE-SIM.

```bash
set -euo pipefail
b=tools/classic_ai/battles
mkdir -p "$out"
python3 -IB "$b/sampsons.py" "$out/early.json"
python3 -IB "$b/run.py" "$out/bank" --exe "$exe" --jobs 2 --seconds 195 --replay "$out/early.json"
python3 -IB "$b/sampsons.py" "$out/early.csv" --report "$out/bank"
cmp "$out/early.csv" docs/Ai/results/classic_sampsons.csv
```

The run used the Linux PGO simulator built from 6ae821827a with
logging enabled and the Classic scripts at 54ef002e8a. The
[validator](../../tools/classic_ai/battles/score.py) checks roster,
map, health, attack, range, orders, deaths and the common initial
state for idle and repair cases. The two civilizations have different
worker upgrades. Their Copper workers start with 65 and 84 HP.
In Bronze the local fixture has 110 HP. All 224 German workers in
56 Bronze fights started at **130 current HP and 129 maximum HP**
in the unit trace. The first live health samples also show 130.
The [Lua reader](../../crates/ee_sim/src/ai/units_bind/reads.rs)
takes current health from the unit and maximum health from its class
upgrade. The source of that one-point difference remains open.
The validator requires the observed profile for each age and seat.
