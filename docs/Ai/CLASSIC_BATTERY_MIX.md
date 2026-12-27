# Mixing guns in an Imperial attack

Two Basilisks and two Bombards cleared more towers and guards than
either single weapon at the same total cost. This advantage varied
by formation. The [full results](results/classic_battery_mix.csv)
include every battle, including cases in which the attack failed.

## Match the price and the ground

The game's [ammunition and family data](../../tools/classic_ai/artillery_tests.py)
give both lines triple damage against towers and at least 3.5 times
damage against walls. Classic used to omit Bombards, Artillery and
Colossi from the siege roster. That affected escort orders, staffing
and the analysis of recorded assaults. Use the [same list](../../tools/classic_ai/artillery.py)
when reviewing a playtest. A Culverin and a battering ram have
different jobs.

A Bombard reaches ten tiles and fires every twelve seconds. A
Basilisk reaches eight and fires every eight. Trading a Basilisk and
one Halberdier for a Bombard keeps the force at 3,460 resources.
This fixes the total price. The resource mix and training time
can differ.

Each setup uses the same terrain, defenders, approach and footprint
for all three armies. The target has one to three towers, a barracks,
zero to 30 guards and in half the cases a wall. Each attack has five
game minutes. Classic uses its real siege and escort orders. A clear
means every guard and tower fell with attackers surviving. Taking
the barracks is a separate objective. Military exchange prices both
sides' troop deaths. Total exchange also credits destroyed structures.

## Results

The pilot used 64 setups on four seeds. Four Basilisks cleared 46,
a mixed battery cleared 53, and four Bombards cleared 44. The table
uses **192 new setups on 12 seeds**. Counts sum across setups,
exchange is per fight.

| Guns | Halberdiers | Clears | Towers down | Barracks down | Guns lost | Military exchange | Total exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 Basilisks | 35 | 155 | 314 | 121 | 271 | −85 | +347 |
| 2 of each | 33 | 165 | 330 | 123 | 268 | +89 | +537 |
| 4 Bombards | 31 | 114 | 226 | 79 | 509 | −653 | −349 |

Against four Basilisks the paired military change was **+173 mean,
zero median** before rounding. The mix did better in 92 fights,
tied in 38 and did worse in 62. Eight of twelve seed means improved.
The average total gain was 349 in open towns and 31 at walls.
A final 64 setups on four other seeds put the longer guns first.
Clears were 53, 56 and 36 in table order. The mixed force gained
278 in military exchange on average, median 60. Neither seats nor
formations on the same map should be counted as independent maps.

## Reproduce

Use the split PGO simulator and [battle runner](CLASSIC_BATTLES.md)
with the shipped gun recognition in `lib/tactics.lua`. The battle
scripts were `dacee81b3c` with just that recognition change.
The staged AI hash was `eb0a0b933f16d181`. Each row retains the
replay hash. Generate the three sets with
[battery_mix.py](../../tools/classic_ai/battles/battery_mix.py).
Pass a new JSON path, `--draws 8`, then `--seeds` and the
individual integers 3720 through 3723, 3724 through 3735, or
3736 through 3739. Add `--long-first` to the last set. Pass each
JSON path to `run.py` with `--replay` and `--seconds 300`.
Combine each set's `engagements.csv` in that order, labeling the
sets pilot, confirmation and reverse. Within each set the Bombard
count is twice the zero-based index modulo three, with the modulo
taken first. Keep the seed and seat with the index.
