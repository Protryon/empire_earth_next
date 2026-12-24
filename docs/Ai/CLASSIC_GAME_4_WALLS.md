# Who defended the wall in game four?

**Yellow never trained a unit at its siege factory.** Blue built a
line of towers on the attackers' side of a wall. Of the 157 Yellow
units Blue's guard towers killed, 118 died within twelve tiles of
that wall. All 118 were on the side away from Blue's Capitol.

This is the [three-player game](CLASSIC_GAME_4.md) with map seed
745945081. Red and Yellow also fought each other. Use the player's
orders for the layout, the opposing players' casualty reports for
the losses and the production receipts for the artillery.

## The gate and its approach

Blue's Capitol was at (80, 31). At 64:50 Blue ordered a wall from
(68, 52) to (51, 35) and at 66:29 a gate at (61, 45). Between
66:52 and 67:01 the same seven citizens received five tower orders.
At 72:33 Blue added a sixth tower.

| Order | Tiles beyond the wall | Position |
|---|---:|---|
| 1 | 3.54 | (65, 54) |
| 2 | 3.54 | (62, 51) |
| 3 | 4.24 | (58, 48) |
| 4 | 4.24 | (54, 44) |
| 5 | 4.24 | (51, 41) |
| 6 | 3.54 | (61, 50) |

Measure distance to the nearest point of the closest wall segment
already ordered at the time of each death. Use the side containing
the Capitol as the inside. The segment record can outlive the
actual wall. It also says nothing about completion. The tower
positions above are build orders. The player gave eight repair
orders for towers near that segment during the game.

Three towers at (65, 54), (62, 51) and (61, 50) also appear as
explicit targets of player orders. Those records give us IDs.
They account for 35 of the 118 kills by last hit. The remaining
83 fall within the geographic count but cannot be assigned to
an individual tower position this way. Eight of the 118 belonged
to active raid rosters aimed at Blue. Other groups can also be
attacking, defending or crossing the area. These are deaths of
units of any type. They do not establish how many raids failed.

The first count used `cp unit.death`, which gives 143 kills overall
and 108 near the wall. The separate `next.death` records add 14
citizens, ten near the wall. Two of those ten can be assigned to
the tower at (61, 50) by the final hit on the same victim in the
same tick. Exclude off-map records when citizens enter a building.

Classic started 11 guard towers for Red and 14 for Yellow. Red
gated a wall at (81, 90), Yellow at (70, 90), between their
towns. Yellow started another wall between (58, 53) and (47, 42)
facing Blue, without a recorded gate there. Classic normally
checks coastal and economic sites before those gates and accepts
a tower on either side. A trial should measure **completed** towers,
which side they cover, repair orders, builder losses and how long
the position actually holds.

## Siege orders

| Player | Factory order | Last record | Training |
|---|---:|---|---|
| Yellow | 78:58 | Destroyed at 184:54, built | None |
| Red | 92:05 | Destroyed at 117:44, built | Two Stone Throwers |
| Red | 117:50 | Destroyed at 123:45, built | None |
| Red | 124:12 | Destroyed at 134:01, unfinished | None |

Match successful training commands to the building ID and player.
For Yellow that is building 50334479. The final loss confirms it
was built by then. The log does not give an exact completion time.
All seven of Red's Sampsons died to Yellow. Neither AI ordered
a Catapult, Trebuchet or ranged siege cannon. Yellow did order
six Trench Mortars from other producers starting at 181:27.

The data files explain why those mortars aren't a substitute for
a Catapult at this wall. Look up `mAmmoType` in `dbobjects.csv`
and the corresponding `mDamage` column for `walls` in `dbfamily.csv`.

| Unit | Attack | Ammo | Wall modifier | Can fire over walls |
|---|---:|---:|---:|---|
| Trench Mortar | 90 | 57 | 25 | No |
| Stone Thrower | 65 | 10 | 100 | No |
| Sampson | 60 | 19 | 100 | No |
| Catapult | 85 | 6 | 350 | Yes |

These are class properties. Upgrades, reload times and the targets
actually chosen also matter. A general [fix for immune
targets](CLASSIC_WEAPON_TARGETS.md) cannot supply a weapon the AI
never bought. Separate recognizing a wall, requesting and paying
for siege, marching with a group and hitting the structure. The
playtest proves the missing purchases. A replay with additional
observers is needed to explain a particular decision.

See the [placement and repair tests](CLASSIC_FORWARD_TOWERS.md)
and [purchases against those defenses](CLASSIC_SIEGE_PRODUCTION.md).

## Reproduce from the local log

Use an empty output directory. The script writes orders, walls,
deaths, units and factories as CSV. Keep the log and output local.

```bash
p=tools/classic_ai/pilots/recovery
out=$(mktemp -d)
python3 -I "$p/playtest_walls.py" "$HOME/game-4.log" "$out"
python3 -I - "$out" <<'PY'
import csv, sys
from pathlib import Path
def read(name):
    with (Path(sys.argv[1]) / (name+'.csv')).open() as f:
        return list(csv.DictReader(f))
line = read('walls')[0]['ms']
def close(row):
    return row['wall_ms'] == line and float(row['distance']) <= 12
yellow = [r for r in read('deaths') if r['seat'] == '3']
near = [r for r in yellow if close(r)]
print(len(yellow), len(near), sum(float(r['depth']) > 0 for r in near))
print(sum(bool(r['tower_x']) for r in near), sum(bool(r['raid']) for r in near))
print(sum(close(r) and r['verb'] == 'repair' for r in read('orders')))
for r in read('factories'):
    print(r['seat'], r['site'], r['built'], r['training'])
PY
```
