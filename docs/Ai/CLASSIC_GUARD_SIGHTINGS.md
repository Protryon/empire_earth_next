# Can Classic choose a siege escort when it orders the army?

**Keep the normal purchases for now.** Using two minutes of sightings
saved seven guns and destroyed seven more towers in 136 positions.
One map accounted for 7,230 of the 8,105 resources gained. The better
question at the front is which soldiers should handle the defenders
now in view. Test that with the same troops already present.

On map 2814, when ordering group 42, Classic knew of six Composite
Bowmen and one Phalanx. Short Swords looked like a useful addition.
The group first met three Pikemen. The sword escort lost 1,200 more
resources in four fights than the Phalanxes. On map 2822 the choice
worked particularly well for three groups.
Group 64 first faced three Knights. With the same Catapult and eleven
Barbarians, adding Composite Bowmen improved military exchange by 4,700
across the four positions. A different group on that map met
Cuirassiers and a Halberdier. Archers cost 870 in that comparison.

## What Classic could see

The [orders and contacts](results/classic_guard_sightings.csv) come
from 16 Classic duels. The observer followed one seat per map, unlike
the [march census](CLASSIC_MARCH_ESCORTS.md) which followed both.
It recorded 58 land departures ordered in Bronze through Middle on
14 maps. Of these, 34 groups on 11 maps took a ranged siege weapon.
All 34 subsequently saw three or more armed enemy soldiers within
16 tiles of their center during an attack. This first contact could
take place away from a town. The delay from request to contact ranged
from 184 to 857 seconds with a median just over five minutes.

| Sightings available when ordering | Groups with a sighting | Groups with a class in common at contact | Same choice as at contact |
| --- | ---: | ---: | ---: |
| Visible now | 26 | 21 | 22 |
| Last 30 seconds | 31 | 26 | 19 |
| Last two minutes | 34 | 30 | 20 |
| Last five minutes | 34 | 30 | 20 |

Seeing the right class somewhere on the map helps less if it is only
a small part of the army in memory. Keep the place, time and job of
the enemy force when deciding which observation to use. A raid in
our town can give a poor picture of their guard.

## What an equal-priced purchase changed

Give the group at departure one extra batch costing 420 resources.
Buy seven spear soldiers, seven swordsmen (six Barbarians in Dark),
six archers or six javelin throwers. Use the epoch at the request. The [choice rule](../../tools/classic_ai/battles/sighted_escorts.py)
compares the batch's projected survival time with its time to kill
the observed soldiers, including approach time. It falls back to
spears on an empty sighting. The last row shows what the same rule
would do if it could see the defenders at first contact in advance.
It is a diagnostic. Classic cannot use future information to train.

| Choice | Towers destroyed | Rear Barracks destroyed | Guns lost | Exchange gain, mean / median | Better / worse / tied |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spears | 223 | 109 | 77 | 0 / 0 | 0 / 0 / 136 |
| Swords | 218 | 101 | 89 | −18 / 0 | 39 / 49 / 48 |
| Archers | 227 | 112 | 73 | +46 / 0 | 58 / 44 / 34 |
| Javelins | 221 | 107 | 75 | −13 / 0 | 36 / 45 / 55 |
| Visible now | 232 | 113 | 69 | +52 / 0 | 24 / 13 / 99 |
| Last 30 seconds | 230 | 111 | 71 | +53 / 0 | 34 / 25 / 77 |
| Last two minutes | 230 | 111 | 70 | +60 / 0 | 36 / 24 / 76 |
| Last five minutes | 230 | 111 | 70 | +60 / 0 | 36 / 24 / 76 |
| First contact | 234 | 115 | 68 | +83 / 0 | 35 / 9 / 92 |

[The 544 battles](results/classic_guard_sightings_battles.csv) reuse
the same four purchases for every rule. Each policy selects one row
per map, group, layout and side. Military exchange is enemy list-price
losses less our own, excluding buildings, relative to always buying
spears in the same position. The spear escort averaged −260 before
credit for destroyed buildings.

The first four maps were 2808, 2812, 2813 and 2821. They contributed
15 groups and 60 positions. The remaining 12 maps supplied 19 groups
and 76 positions. Only seven of these maps had a qualifying march.
Averaging the 11 map means equally gives the two-minute rule +33,
with a median of +8. Each layout, seat and group on a single map
shares information with the others.

| Mean gain over spears | First four maps | Remaining maps | Remaining without 2822 | All without 2822 |
| --- | ---: | ---: | ---: | ---: |
| Archers | −28 | +105 | +20 | −5 |
| Visible now | +18 | +79 | −8 | +6 |
| Last two minutes | +44 | +72 | −31 | +8 |
| First contact | +54 | +106 | +7 | +31 |

Every position uses the actual departing roster against the first
soldiers seen together, with two towers and a Barracks added. Test
both seats on 2357 and 2371 for seven game minutes. Width and gap
are 10 and 16 tiles, then 8 and 20. All four formations must fit on
the same ground. The starting epoch accommodates both rosters.
Movement and combat run in the simulator. The test assumes that the
extra batch arrives in time. It does not model training delays,
resource shortages, repairs or additional reinforcements.

## Reproduce the decisions

Use the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) and gameplay
scripts at `9173a765f6`. Run from the repository root with `exe`
set to the absolute simulator path and `bank` set to a fresh directory.
The paired games start in Prehistoric with standard resources, random
civilizations and zero extra draws. The probe adds two log sites to the
seat under test. The [reader](../../tools/classic_ai/pilots/recovery/guard_sight.py)
checks the paired replay and rejects incomplete records. Its counts
are by weapon class. They cannot identify individual soldiers across
a sighting and a fight.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
b=tools/classic_ai/battles
mkdir -p "$bank/home" "$bank/probe/data/ai/classic_lua" "$bank/guardContact"
git show 9173a765f6:data/ai/classic_lua/army.lua > "$bank/probe/data/ai/classic_lua/army.lua"
patch -s -p1 -d "$bank/probe" < "$p/guard-sight.patch"
cp "$bank/probe/data/ai/classic_lua/army.lua" "$bank/guardContact/"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$bank/home/main.lua" 0
cp "$bank/home/main.lua" "$bank/guardContact/"
export EE_AI_EXP=deposits,spending
for seed in {2808..2823}; do
    seat=$((1+seed%2))
    for arm in home guardContact; do
        out="$bank/$seat/rng${arm}00/$seed"
        mkdir -p "$(dirname "$out")"
        python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" --seed "$seed" \
            --seconds 12000 --random-civ --candidate "$bank/$arm" --candidate-seat "$seat"
    done
done
python3 -IB "$p/guard_sight.py" "$bank/1" "$bank/2" {2808..2823} > "$bank/guard.csv"
cmp "$bank/guard.csv" docs/Ai/results/classic_guard_sightings.csv
unset EE_AI_EXP
python3 -IB "$b/sighted_escorts.py" "$bank/guard.csv" "$bank/cases.json"
python3 -IB "$b/run.py" "$bank/battles" --exe "$exe" --jobs 3 --seconds 420 --replay "$bank/cases.json"
python3 -IB "$b/sighted_escorts.py" "$bank/guard.csv" "$bank/report.csv" --report "$bank/battles"
cmp "$bank/report.csv" docs/Ai/results/classic_guard_sightings_battles.csv
```
