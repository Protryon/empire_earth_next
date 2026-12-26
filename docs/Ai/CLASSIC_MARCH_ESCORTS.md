# What was left of the escort at departure?

Classic ordered a 40-member attack on map 2808. Ten game minutes
later two Catapults left alone. Both died within five minutes, after
destroying two buildings. The attack order counted slots. The
[departure roster](results/classic_march_escorts.csv) counted soldiers
who actually marched.

The [scouting study](CLASSIC_GUARD_SIGHTINGS.md) checks which
defenders Classic could see at recruitment and which ones these
groups met in the field.

In 16 Classic mirrors there were 82 territory attacks carrying a
ranged siege weapon. Of these, 78 had five minutes of play remaining
and 74 had 15. Twelve maps contributed to the 15-minute comparison.
It follows both seats. Groups and even opponents on the same map
share an economy or fight one another, so individual departures are
not independent trials.

## The escort and the age gap

Flag any departure with fewer than five other members or fewer than
three per gun. These cutoffs describe the sample. They have yet to
earn a place as recruitment targets. Count every member outside the
ranged battery as potential cover. On flagged marches these were
23 Cataphracts, ten Phalanxes, four Pilum and three Spear Cavalry.

| Departures with 15 minutes left | Groups | Guns lost / sent | Whole group lost | Enemy workers killed | Towers down | Military exchange, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Flagged | 11 | 29 / 30 | 10 | 35 | 0 | −941 / −970 |
| Other groups | 63 | 100 / 122 | 32 | 478 | 66 | +278 / −360 |
| Other groups at the same age as the enemy or behind | 29 | 57 / 59 | 24 | 45 | 6 | −1,030 / −1,070 |

**Every flagged group had Catapults and none had an epoch lead.**
The last row is a subset of the second. Matching just the direction
of the age gap removes the apparent exchange advantage of a bigger
escort. The comparison still leaves differences in troop types,
army sizes and the strength of the town being attacked.

One flagged group on 2808 killed 23 workers. Eight of the eleven
flagged groups spent at least ten minutes getting ready. Returning
all of these troops at the deadline could give up productive raids.
A more targeted test can attach nearby soldiers that the exact
class requests overlooked.

## Where the apparent advantage came from

Read the two epoch histories at the actual departure time. These are
postgame measurements. Neither player gets to look up a hidden enemy.
A positive exchange means the group destroyed more military value
than it lost, at unit list prices. Workers and structures are counted
separately. The next table uses the same 74 departures.

| Weapons at departure | Attacker's epoch | Groups | Guns lost / sent | Enemy workers killed | Towers down | Military exchange, mean / median |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Catapult | Behind | 25 | 58 / 61 | 47 | 2 | −1,133 / −1,100 |
| Catapult | Same | 15 | 28 / 28 | 33 | 4 | −793 / −700 |
| Catapult | Ahead | 11 | 20 / 20 | 62 | 5 | +337 / −120 |
| Trebuchet | Ahead | 12 | 19 / 22 | 165 | 24 | +1,764 / +855 |
| Basilisk | Ahead | 11 | 4 / 21 | 206 | 31 | +2,044 / +600 |

All 23 later batteries had an epoch lead. They also tended to have
more escorts. To test equipment or composition directly, use
[matched positions with the same spending](CLASSIC_TOWER_BUDGET.md).
To test a new order, replay the same opening and vary the draws at
that decision. Report how often it changed the order as well as its
effect in those games.

## Reproduce the table

The [scorer](../../tools/classic_ai/pilots/recovery/siege_escorts.py)
checks the scripts, settings, seed and duration of each control.
It matches the ordered IDs in `army.march` to `army.roster`, follows
their upgrades and attributes subsequent kills and deaths to the
original members, including after reassignment. A soldier may march
again with another group. Use the game score for whole-army totals.
The five-minute and 15-minute windows overlap.

Use the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) with the scripts
from `9173a765f6` on both sides. The zero-draw overlay marks Copper.
Use standard resources, random civilizations and Prehistoric starts.
Set `bank` to a fresh directory and `exe` to the simulator binary.
The root directory names below separate even and odd maps.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
mkdir -p "$bank/home"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$bank/home/main.lua" 0
export EE_AI_EXP=deposits,spending
for seed in {2808..2823}; do
    seat=$((1+seed%2))
    out="$bank/$seat/rnghome00/$seed"
    mkdir -p "$(dirname "$out")"
    python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" --seed "$seed" \
        --seconds 12000 --random-civ --candidate "$bank/home" --candidate-seat "$seat"
done
python3 -IB "$p/siege_escorts.py" "$bank/1" "$bank/2" {2808..2823} > "$bank/escorts.csv"
cmp "$bank/escorts.csv" docs/Ai/results/classic_march_escorts.csv
```
