# What to train for a siege

An attack on a tower and a fight to save a town call for different
troops. In the [field sample](CLASSIC_RANGED_ESCORTS.md), the smaller
attacks usually needed more ranged escorts. Giving those escorts a
share of the **existing** budget worked in Bronze and Middle. At home,
the better choice depended on the visible attackers. Getting current
units into the line mattered more than fine tuning the mix.

## Trading infantry for archers on attack

Start with the [51 actual rosters](results/classic_tower_rosters.csv).
Keep the 27 that have ten or more escorts, fewer ranged escorts than
one third rounded down, and at least one melee swordsman or spearman
to replace. Each faced a walled and an open site from both seats.
This gives 108 matched settings. Each site has two towers, a barracks
and 13 defenders. A clear means all guards and both towers are down
and at least one attacker survives. Count barracks kills separately.

Starting from the last eligible infantry slot, swap in shooters until
their count reaches a third or half of the original escort, rounded
down, or the slots run out. Leave the guns, cavalry and existing
shooters alone. At [fixed size](results/classic_tower_balance.csv),
the new troops can cost more. Under the [price ceiling](results/classic_tower_budget.csv),
buy only whole units with the pooled cost of the removed troops.
This can leave vacancies. The ceiling sums resources at face value.
It says nothing about how quickly a player can gather a specific
material or open an archery range.

| Purchase | Mean additional cost | Clears | Barracks down | Guns lost of 200 | Mean gain | Median gain | Better / worse |
|---|---:|---:|---:|---:|---:|---:|---:|
| Recorded | 0 | 34 | 18 | 155 | 0 | 0 | — |
| Third at same size | 49 | 58 | 33 | 119 | 455 | 180 | 72 / 32 |
| Half at same size | 81 | 65 | 38 | 105 | 554 | 265 | 76 / 30 |
| Third within budget | −20 | 50 | 28 | 129 | 256 | 35 | 57 / 39 |
| Half within budget | −24 | 63 | 38 | 105 | 509 | 280 | 78 / 28 |

Gain throughout this study is the change in enemy troops and structures
destroyed less friendly losses, priced at replacement cost. Positive
numbers favor the player making the change. Each row is paired to the
original at that site and seat. The two panels use the same controls.

The half target within budget raised clears from 14 to 29 in 40
Bronze settings and from 20 to 33 in 52 Middle settings. It lost all
eight Dark exchange comparisons. In the eight Renaissance settings
it won three, lost five and cleared one position. Those last two ages
each represent just two source groups. Walls did not explain the
gain. The mean was +592 on open ground and +427 behind a wall.

## Matching the home guard to the threat

The [guard formations](results/classic_guard_rosters.csv) and
[paired changes](results/classic_guard_effects.csv) cover three
experiments. Each has 256 fights lasting up to 195 seconds. Within
each experiment there are two fields, two approach distances per
field, two seats and two budgets. Hold terrain, facing, initiative,
building positions and attack fixed within a comparison. Use Classic
orders against the attacking force. Neither side gets extra
reinforcements. Repeated layouts measure sensitivity to the units in
the fight. They do not provide independent match win rates.

### A mixed guard

For 2,480 or 3,100 resources, buy two infantry, one missile troop and
one rider per group of four. Behind them stand two Bronze towers and a
barracks. Try all eight combinations of two choices per troop type.
The battery is four Catapults with 30 Phalanxes. The column follows
the [playtest-map replay](CLASSIC_SCREENED_SIEGE.md) with one
Trebuchet, 13 Cataphracts, two Pikemen and seven Elephant Archers.

| Replacement | Threat | Mean gain | Median gain | Better / worse of 64 | Towers lost before → after |
|---|---|---:|---:|---:|---:|
| Short sword → Phalanx | Battery | 989 | 905 | 58 / 5 | 22 → 1 |
| Bow → Javelin | Battery | −316 | −240 | 17 / 43 | 8 → 15 |
| Spear cavalry → Horseman | Battery | −1,056 | −1,050 | 4 / 59 | 3 → 20 |
| Short sword → Phalanx | Column | 350 | 203 | 40 / 21 | 121 → 107 |
| Bow → Javelin | Column | 601 | 540 | 50 / 14 | 121 → 107 |
| Spear cavalry → Horseman | Column | 80 | 30 | 32 / 32 | 115 → 113 |

All 2,304 guards died in both arms of every comparison with the
column. The gains there mostly represent damage inflicted before the
line failed. They would be weak grounds to change recruitment.

### A standing reserve

The reserve starts with 24 Phalanxes and eight spear cavalry, or 30
and ten. Against the later column use Pikemen, Knights and Middle
towers. At either size swap seven infantry for six archers or six
throwers, or four cavalry for eight infantry. Every option costs
2,400 or 3,000 before buildings. The heavy battery has six Catapults
and 25 Phalanxes. The mounted attack has four Catapults, eight spear
cavalry and five Elephant Archers.

| Threat | Archers mean / median | Throwers mean / median | Extra infantry mean / median | Guards lost with archers before → after |
|---|---:|---:|---:|---:|
| Battery | 130 / 235 | 29 / 20 | 45 / 60 | 265 → 232 |
| Heavy battery | 301 / 360 | 206 / 240 | −94 / −300 | 266 → 196 |
| Mounted | −429 / −210 | −481 / −210 | 383 / −30 | 373 → 410 |
| Column | −263 / −90 | −300 / −180 | 86 / 0 | 178 → 227 |

Each cell summarizes 16 pairs. Against the mounted attack the
infantry swap saved three towers overall but improved exchange in
only eight fights. Keep the existing reserve until the AI can tell
which threat it faces in time to train a different force.

### Age and equipment

Here all battles use the Middle Age rules and the same column.
Independently swap each of four choices between Bronze and Middle.
Use the mixed formation and keep prices constant, including 175 for
each tower. Each comparison pairs all combinations of the other three
choices. Tower equipment here means a different tower class. This
does not isolate the range technology. The comparison prices neither
the research nor the delay in reaching Middle.

| Upgrade | Mean gain | Median gain | Better / worse of 128 | Trebuchets down | Towers lost |
|---|---:|---:|---:|---:|---:|
| Phalanx → Pikeman | 1,898 | 1,930 | 121 / 5 | 83 → 118 | 108 → 19 |
| Spear cavalry → Knight | 1,123 | 965 | 109 / 11 | 79 → 122 | 96 → 31 |
| Bowman → Longbow | 600 | 445 | 90 / 27 | 101 → 100 | 79 → 48 |
| Bronze tower → Middle tower | 450 | 345 | 85 / 37 | 100 → 101 | 88 → 39 |

With all four choices at Bronze, the defenders lost all 576 troops
and 29 towers in 16 fights. With all four at Middle they lost 240
troops and no towers. They killed 16 Trebuchets against six. This is
why the economy trials track actual age payments as well as orders,
replacement output and deaths while waiting. Nothing in these battles
establishes a safe minimum army while saving.

## Reproduce

Use the Classic scripts at `2c5ff13d64` with the simulator and tool
setup from the [roster study](CLASSIC_RANGED_ESCORTS.md). Set `exe`
to the simulator. Keep each output directory separate.

```bash
b=tools/classic_ai/battles
r=docs/Ai/results
out=$(mktemp -d)
for flag in balance budget; do
    python3 -IB "$b/columns.py" prepare "$r/classic_tower_rosters.csv" "$out/$flag.json" --"$flag"
    python3 -IB "$b/run.py" "$out/$flag" --exe "$exe" --jobs 2 --seconds 300 --replay "$out/$flag.json"
    python3 -IB "$b/columns.py" report "$r/classic_tower_rosters.csv" "$out/$flag" --"$flag"
    cmp "$out/$flag/by_support.csv" "$r/classic_tower_$flag.csv"
done
for name in first second reserve reverse grades far; do
    python3 -IB "$b/guard_mix.py" "$name" prepare "$out/$name.json"
    python3 -IB "$b/run.py" "$out/$name" --exe "$exe" --jobs 2 --seconds 195 --replay "$out/$name.json"
    python3 -IB "$b/guard_mix.py" "$name" report "$out/$name" "$out/$name.csv" "$out/$name-gains.csv"
done
python3 -IB - "$out" <<'PY'
import csv
import sys
from pathlib import Path

out = Path(sys.argv[1])
names = ("first", "second", "reserve", "reverse", "grades", "far")
def rows(kind):
    for name in names:
        with (out / (name + kind + ".csv")).open() as f:
            yield from csv.DictReader(f)

def write(tag, values, fields):
    with (out / ("classic_guard_" + tag + ".csv")).open("w", newline="") as f:
        w = csv.DictWriter(f, fields, extrasaction="ignore", lineterminator="\n")
        w.writeheader()
        w.writerows(values)

fields = "panel index label seed gap facing width seat epoch guards defense variant budget line missile cavalry tower"
fields += " guns_lost lost guards_lost towers_down rear_kill military_net total_net"
write("rosters", rows(""), fields.split())
effects = list(rows("-gains"))
write("effects", effects, list(effects[0]))
PY
cmp "$out/classic_guard_rosters.csv" "$r/classic_guard_rosters.csv"
cmp "$out/classic_guard_effects.csv" "$r/classic_guard_effects.csv"
```
