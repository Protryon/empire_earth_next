# Ranged support for a siege

A second pair of engines can be a good purchase for a large attack.
The typical Classic attack in this sample left with two engines and
14 escorts. At that size, adding archers saved more engines and cleared
more positions than buying two more engines. The result depends on
the age and on who is already escorting the siege.

The [follow-up](CLASSIC_GUARD_MIX.md) pays for shooters by replacing
melee infantry. It also tests the reverse problem of defending the town.

## What reached a tower

We followed the 44 Classic starts in the [muster comparison](CLASSIC_SIEGE_MUSTER.md),
at most 9,000 seconds per game. We checked the departure roster against
the issued orders for each group on the `marchPair` side. The
[census](results/classic_tower_columns.csv) counts each group at its
first `fort.volley` against a guard tower on an attack mission, before
the common observation time. This is target selection. A group can
still fail to shoot.

Thirty games supplied 53 groups. At departure 15 had one engine, 30
had two, five had three and three had four. At tower selection the
counts were 16, 29, six and two. The median escort count went from
14 at departure to 11 in the siege controller. These numbers use
different membership rules, so subtracting them would overstate what
we know about losses on the road. Median time to select the tower was
158 seconds. At departure 21 groups had only close fighters, 24 had
a mix and eight had only ranged escorts. Here a ranged escort has
base range at least two in the object data. Siege engines are counted
separately.

## The same budget in seven formations

One group was Imperial and one already had 49 members. The
[51 playable groups](results/classic_tower_rosters.csv) fit the
Bronze through Renaissance scenarios and the 48-unit limit, including
the largest purchase. We kept the departures with older units.
Every troop started at full health. Each deployment faced two towers,
a barracks and 13 guards in open ground and behind a wall, from both
seats. As in the [first roster study](CLASSIC_FIELD_COLUMNS.md),
we used five minutes, fixed terrain within a comparison and Classic
on both sides. A clear requires a live attacker and the loss of the
guards and both towers. The barracks can survive.

We added up to two engines' list price, 600 resources through Middle
Ages or 680 in Renaissance. In a split purchase each half had its own
budget. The melee recruits were Phalanxes or Pikemen. Ranged recruits
were Simple Bowmen, Composite Bowmen, Longbows or Arquebuses by age.
Partial units were rounded down. The seven variants across 204
settings made 1,428 battles. The four settings of a given roster
share the same army and some rosters come from the same game.

| Purchase | Clears | Barracks destroyed | Engines lost / sent | Mean exchange gain | Median gain |
|---|---:|---:|---:|---:|---:|
| Original | 62 | 37 | 286 / 396 | 0 | 0 |
| Melee | 133 | 73 | 211 / 396 | 505 | 325 |
| Melee and one engine | 132 | 91 | 320 / 600 | 469 | 235 |
| Two engines | 124 | 101 | 440 / 804 | 264 | 120 |
| Ranged | 144 | 92 | 159 / 396 | 716 | 550 |
| Melee and ranged | 141 | 85 | 180 / 396 | 662 | 452.5 |
| Ranged and one engine | 136 | 103 | 278 / 600 | 551 | 400 |

Exchange prices enemy military and building losses less friendly
losses. Gains compare with the original deployment on the same map
and seat. The [full table](results/classic_tower_support.csv) also
gives military exchange, spend and the number of better and worse
settings. Its four splits overlap. Compare rows within one split.

| Original escorts | Settings | Original clears | Melee | Ranged | Two engines |
|---|---:|---:|---:|---:|---:|
| 0–9 | 16 | 0 | 1 | 1 | 0 |
| 10–14 | 88 | 16 | 56 | 63 | 40 |
| 15 or more | 100 | 46 | 76 | 80 | 84 |

Ranged reinforcements gained more in exchange than melee in 127
settings and less in 74, with three ties. For the largest escorts,
buying siege took down 70 barracks against 57 with ranged support.
In that band two more engines cost the attacker 141 of 400 engines,
compared with 51 of 200 for extra shooters.

### Where the advice changes

| Age | Settings | Clears with melee | Clears with ranged | Mean gain with melee | Mean gain with ranged |
|---|---:|---:|---:|---:|---:|
| Bronze | 64 | 58 | 59 | 654 | 859 |
| Dark | 44 | 16 | 9 | 399 | −33 |
| Middle | 76 | 50 | 68 | 468 | 1,109 |
| Renaissance | 20 | 9 | 8 | 404 | 414 |

When the original escort was all melee, adding shooters gained
992 resources on average. For an all-ranged escort a mix of melee
and shooters did best at 585, compared with 248 for more shooters.
The age and escort groups overlap and their sample sizes vary.
These results motivate a test of adding ranged support to a melee
army, particularly in the Middle Ages. Substituting for soldiers
already in an order, waiting for a range to open and diverting
resources from an age advance all need separate checks. No live
recruitment rule changed in this study.

## Reproduce

The [battle runner](../../tools/classic_ai/battles/columns.py) can
start from the checked roster table. The battle runs used the Classic
scripts from `2c5ff13d64` and a simulator with the friendly damage trace.
Set `exe` to the simulator.

```bash
b=tools/classic_ai/battles
r=docs/Ai/results
out=$(mktemp -d)
python3 -IB "$b/columns.py" prepare "$r/classic_tower_rosters.csv" "$out/cases.json" --support
python3 -IB "$b/run.py" "$out/battles" --exe "$exe" --jobs 2 --seconds 300 --replay "$out/cases.json"
python3 -IB "$b/columns.py" report "$r/classic_tower_rosters.csv" "$out/battles" --support
cmp "$out/battles/by_support.csv" "$r/classic_tower_support.csv"
```

Given the two verified 9,000-second banks from the muster comparison,
set `seat1` and `seat2` to their roots. Rebuild the roster inputs in
seed and seat order.

```bash
python3 -IB - "$r/classic_siege_muster_games.csv" "$out/panel.csv" <<'PY'
import csv, sys
with open(sys.argv[1]) as f:
    rows = [r for r in csv.DictReader(f) if r["trial"] == "marchPair" and r["seconds"] == "9000"]
rows.sort(key=lambda r: (int(r["seed"]), int(r["seat"])))
with open(sys.argv[2], "w") as f:
    w = csv.DictWriter(f, list(rows[0]))
    w.writeheader()
    w.writerows(rows)
PY
python3 -IB "$b/columns.py" extract "$out/panel.csv" "$seat1" "$seat2" marchPair \
    "$out/rosters.csv" --tower-contact "$out/columns.csv"
cmp "$out/rosters.csv" "$r/classic_tower_rosters.csv"
cmp "$out/columns.csv" "$r/classic_tower_columns.csv"
```
