# Four engines and a line of infantry

**Four engines are a useful starting point for a serious town attack.**
With a fixed resource allowance, four destroyed the barracks behind the defenses most often. If the same infantry could come with six guns,
the larger battery did better. A small raid has a different constraint.
Cutting the last few guards to afford more guns can lose the whole
battery.

## Reach the building behind the towers

These [simulator engagements](CLASSIC_BATTLES.md) last five game
minutes. A barracks sits seven tiles behind the line of towers.
Success here means the barracks fell. Clearing the guard and towers
is a separate result. An army can do that and still fail to reach the
building. Walls cover only part of the map. An army can go around.
There are no reinforcements, repairs or economic distractions.

Each battery size faced 384 positions in each panel, over six ages,
four maps, two seats and eight approaches per map. Half had no wall.
Each approach used one to three towers and either 0, 12, 24 or 30
defenders drawn from the period's mounted, melee and missile troops.
The initial gap, frontage, direction and terrain were common to each
set of three fights. The two panels used different seeds.

| Line and resource constraint | Two guns | Four guns | Six guns |
|---|---:|---:|---:|
| [Same 30–40 infantry](results/classic_town_fixed_escort.csv), barracks destroyed | 160 | 261 | 313 |
| Guard and towers cleared | 224 | 288 | 322 |
| [Same list-price budget](results/classic_town_fixed_price.csv), barracks destroyed | 171 | 256 | 237 |
| Guard and towers cleared | 263 | 287 | 242 |
| Barracks destroyed without a wall, fixed budget, out of 192 | 121 | 136 | 118 |
| Barracks destroyed behind a wall, fixed budget, out of 192 | 50 | 120 | 119 |

At [constant infantry strength](results/classic_town_fixed_escort_pairs.csv),
going from two to four guns turned 101 failures into successes and
cost none. Going from four to six gained 54 and lost two. At
[constant budget](results/classic_town_fixed_price_pairs.csv), those
counts were 90 against five, then 12 against 31. Most positions gave
the same outcome either way. The median change in the binary
objective was zero in all four comparisons.

The allowance covers 35 infantry and four engines at list prices.
The two- and six-gun armies buy as many of the same infantry as the
remaining budget permits. Leftover funds are below one infantry
price. This is a cost comparison. It does not account for different
training times, production capacity or the relative scarcity of
food, wood, gold and iron.

Against 12 defenders, four guns reached the objective 95 times in
96 at a fixed budget. Against 30 defenders the result was nine of
96. Sending six instead did even worse at five. The implication for
a defended town is to grow the escort or find a weaker approach
before committing. The tactical objective is also distinct from
military exchange. With a fixed budget, military exchange summed to
−163,740, −171,220 and −309,510 with two, four and six guns. That
excludes the value of buildings destroyed.

## Check the size of the guard

In the [Bronze controls](results/classic_town_wall_bronze.csv), 30,
35 or 40 phalanxes faced three towers with or without nine wall
segments and with or without 18 defenders. Successful attacks rose
from 24 of 96 with no guns to 29 with two, 90 with four and 96 with
six. At a fixed 2,400 resources, 40 phalanxes alone succeeded eight
times in 32, 30 plus two engines nine times and 20 plus four engines
23 times.

Across [Bronze to Industrial](results/classic_town_wall_ages.csv),
35 infantry reached the barracks 56 times in 192 without artillery,
84 with two, 171 with four and 192 with six. Each era started at
its own tech level, including building hit point upgrades. These
are fixed cases with the same frontage. The more varied positions
above make harder tests.

Smaller Bronze attacks need their own rule. The
[escort comparisons](results/classic_town_escorts.csv) mix pure
phalanxes and equal parts phalanxes, short swords and simple bowmen.
Four catapults and six soldiers cleared five of 48 guards, losing
182 of 192 guns. With 15 soldiers they cleared 48 of 48, losing
40 guns. The two defenses here had one or two towers and nine or
13 troops, with no rear building.

At a [1,500-resource limit](results/classic_town_muster.csv),
15 phalanxes with two guns cleared 12 of 16. Five with four
cleared none and lost every gun. At 2,100 resources, both 25 with
two and 15 with four cleared all 16. See the [split by guard
cost](results/classic_town_muster_guards.csv). This helps explain
why simply increasing the [number of purchases](CLASSIC_ARMY_MARCH.md)
can fail. Check who leaves with the artillery.

## Reproduce the panels

Use the [battle setup](CLASSIC_BATTLES.md) and set `sim` to the
profile-guided simulator. These results used Classic from
`a32414effa` with the new battle runner. Keep those scripts for
the original comparison. The newer cavalry response can change the
outcome. Trials use the normal attack controller and the defenders'
hunt response. A first version selected different deployment sites
on some shorelines. The varied panels above were rerun with a common
footprint. The runner checks the union of required tiles, verifies
the actual site in both traces and rejects a changed site within a
triple.

```bash
set -eo pipefail
b=tools/classic_ai/battles
out=$(mktemp -d)
for suite in muster escort-size town town-ages town-varied town-budget; do
    seeds=(1843 1858 1860 1874)
    by=(label guns)
    case "$suite" in
        escort-size) seeds=(1913 1917 1926 1934 1936 1949); by=(label screen guns defense) ;;
        town) by=(label screen guns) ;;
        town-ages) by=(epoch label guns) ;;
        town-varied) seeds=(1913 1917 1926 1934); by=(epoch label guns) ;;
        town-budget) seeds=(1971 1973 1979 1987); by=(epoch label guns) ;;
    esac
    python3 -IB "$b"/run.py "$out/$suite" --exe "$sim" --suite "$suite" \
        --seeds "${seeds[@]}" --both-seats --draws 8 --seconds 300 --jobs 2
    python3 -IB "$b"/report.py "$out/$suite" --overview --by "${by[@]}" \
        --metrics clear rear_kill guns_lost towers_down military_net total_net --out "$out/$suite.csv"
done
for cmp in varied:escort budget:budget; do
    python3 -IB "$b"/report.py "$out/town-${cmp%:*}" --batteries "${cmp#*:}" --by label \
        --metrics rear_kill clear guns_lost own_cost military_net total_net
done
```
