# Which ships to send

In Copper through Industrial, use frigates against fire galleys,
fire galleys against battleships and battleships against frigates.
The name *Galley* is ambiguous. The Copper Galley is a battleship.
The Copper Fire Galley and Bronze Super Fire Galley are the light
anti-battleship line. Check the family, especially for galleons.

## Damage by target

Each cell is a percentage of the attacker's base attack per hit.
A regular dock and a town center both use the building column.
Transports and fishing boats use the ordinary ship column. Armor,
upgrades, difficulty, range, sight, movement, targeting rules,
misses and repairs can all change the result.

| Attacker | Ship | Battleship | Fire galley | Sub | Carrier | Building | Tower | Wall | Citizen |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Frigate, war raft, destroyer | 100 | 100 | 100 | 100 | 100 | 45 | 40 | 40 | 100 |
| Battleship | 100 | 100 | 25 | 0 | 100 | 35 | 40 | 100 | 75 |
| Fire galley, explosive galleon | 100 | 380 | 100 | 0 | 100 | 395 | 200 | 200 | 100 |
| Catapult ship | 100 | 450 | 100 | 0 | 100 | 150 | 300 | 350 | 100 |
| U-Boat, Nautilus, Hammerhead | 100 | 350 | 100 | 100 | 100 | 0 | 0 | 0 | 0 |
| Trident, Triton | 0 | 0 | 0 | 0 | 0 | 100 | 100 | 50 | 100 |
| Anti-air cruiser | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Carrier fighter | 190 | 300 | 150 | 0 | 150 | 15 | 15 | 15 | 100 |
| Guard tower | 100 | 100 | 100 | 100 | 100 | 12 | 100 | 12 | 100 |

Carriers rely on their aircraft. The cruiser has 125% against
ordinary aircraft and 140% against bombers. A nonzero factor alone
does not let a tower see a submerged unit. The two catapult ship
orders in the stock table are obsolete by default. Do not count
them as a dock purchase.

[The full table](results/classic_pace_naval_counters.csv) lists
the database order label, list prices, range, sight, HP, reload,
ammunition index, multipliers and nominal damage per second. The
[generator](../../tools/classic_ai/naval_counters.py) looks up
`mDamage[mAmmoType]` in the **target** family for each hull's weapon.
Its inputs are [objects](../../data/db/dbobjects.csv),
[families](../../data/db/dbfamily.csv) and the
[tech tree](../../data/db/dbtechtree.csv). A blank order means
the table has no direct train order for the class.

## Why fire galleys still need cover

| Bronze hull | Wood / gold / iron | HP | Range | Attack / reload | DPS vs battleship | vs fire galley | vs dock | vs tower | vs wall |
| --- | --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| Pentakonter | 250 / 250 / 0 | 1,180 | 6 | 72 / 4s | 18 | 4.5 | 6.3 | 7.2 | 18 |
| Pentakonter frigate | 125 / 0 / 125 | 310 | 5 | 18 / 2s | 9 | 9 | 4.05 | 3.6 | 3.6 |
| Super Fire Galley | 125 / 0 / 125 | 335 | 5 | 8 / 2s | 15.2 | 4 | 15.8 | 8 | 8 |

A single Bronze guard tower starts at 1,750 HP, range 5 and
75 damage every four seconds against ships. A fire galley can
lose its entire health bar in five hits. Two fire galleys do
more than twice a battleship's tower damage for the same total
resources if they both keep firing. Range, return fire and repairs
determine whether they get that time. The battleship has the
better base reach and nearly twice their combined health.
Check the actual site before bringing transports in.

## Equal-cost contacts

These [912 simulator fights](results/classic_pace_naval_fleets.csv)
use the profile-guided simulator with `b4869bfcb6`'s combat code
and `6c87d45b73`'s Classic patrol. Each side starts with 1,000
resources' worth of ships. A heavy H costs 500. A frigate F and a
fire galley G cost 250 each. List price sums the resources equally.
An island short of iron can find the four light hulls more expensive
to replace than their prices imply.

The [test](../../tools/classic_ai/battles/fleet_mix.py) deploys the
requested hulls directly in an open channel on Small size, Large
Islands, Medium, Standard Low with a fixed Renaissance start and
ordinary sight. The hull class varies by era. Each opponent ship
pursues the nearest escort. Classic controls the first side through
[its fleet orders](../../data/ai/classic_lua/sea.lua). Neither side
has fishing boats in this contact. All hulls are observed for 200
seconds. Trade is enemy list price sunk minus own price sunk.
A ship still afloat at one HP counts as a survivor. Positive,
zero and negative trades are shown below.

| Classic | Opponent | Positive / zero / negative | Mean trade | Median |
| --- | --- | ---: | ---: | ---: |
| HH | FFFF | 56 / 0 / 0 | +1,000 | +1,000 |
| FFFF | GGGG | 56 / 0 / 0 | +933 | +1,000 |
| GGGG | HH | 53 / 2 / 1 | +902 | +1,000 |
| GHG | HH | 55 / 1 / 0 | +790 | +750 |
| GHG | FFFF | 55 / 0 / 1 | +589 | +500 |
| GHG | GGGG | 0 / 0 / 56 | −643 | −750 |

Each row covers eight maps at seven hull tiers, Copper through
Industrial. The same eight maps recur in each tier. GHG is a
useful hedge against heavies and frigates. Against fire galleys
the two light ships lack a counter and the heavy hits for a
quarter of its normal damage. A fleet choice also has to account
for what is already at the dock, travel time and enemy towers.

### Bronze, mean trade on the eight maps

| Classic | HH | GGGG | FFFF | GHG | FHF | GHF |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| HH | +375 | −875 | +1,000 | −656 | +750 | −281 |
| GGGG | +719 | +219 | −688 | +781 | +469 | +625 |
| FFFF | −938 | +938 | +375 | −500 | −531 | −500 |
| FGGF | +344 | +688 | −562 | +656 | +312 | +375 |
| GHG | +875 | −688 | +594 | +156 | +688 | +656 |
| FHF | −688 | +594 | +531 | −469 | +62 | −281 |
| GHF | +688 | −219 | +594 | 0 | +438 | +438 |

The two seats use different orders and start on opposite sides
of the channel. Swapping the ships can change the margin even
at equal prices. The eight maps are development cases. These
trades measure contact tactics and give no win rate for a whole
game.

The first exploratory run used the existing patrol opponent,
Germany. Its Bronze galleys had 419 HP against 335. The tables
above use the Ottoman Empire opposite the economy-only test
civilization. In every scored encounter the harness checks all
three classes' live HP, attack, range, reload, sight and speed for
equality. The earlier [fishing patrol](CLASSIC_ISLAND_ESCORTS.md)
retains its original opponent, fixed across policies. Do not
use its exchanges to infer equal-stat hull strength.

In a separate experiment against Germany, splitting fire by
each ship's best damage multiplier improved 40 Bronze contacts,
worsened 36 and left 260 unchanged. Mean trade rose by 9 and
the median stayed at zero. The pure galley fleet fell by 203 on
average. Keep the original patrol targeting while investigating
concentrated fire and the enemy composition.

### Reproduce

Run from the repository root. Supply the staged game data and
an ee-sim binary with the test deployment binding. Choose fresh
output directories. The default fixture records the six opponent
lines for all seven Classic lines in Bronze. The smaller matrix
uses four Classic lines against three pure fleets in the other
six tiers.

```sh
python3 -IB tools/classic_ai/naval_counters.py > counters.csv
set -- 3534 3535 3537 3538 3541 3501 3506 3516
python3 -IB tools/classic_ai/battles/fleet_mix.py --out build/bronze-fleets \
  --data "$DATA" --exe "$SIM" --seeds "$@" --eras bronze
python3 -IB tools/classic_ai/battles/fleet_mix.py --out build/other-fleets \
  --data "$DATA" --exe "$SIM" --seeds "$@" \
  --eras copper dark middle renaissance imperial industrial \
  --own hh gggg ffff ghg --foe hh gggg ffff
```

## Spotting repairs

A player can see a citizen hammering a damaged building. As of
`5220baf754`, [the Lua unit binding](../../crates/ee_sim/src/ai/units_bind/reads.rs)
reports the same event to an opponent. Check `u.action == "repair"`
and `u.target == building.id` for a visible enemy citizen. Both
`ai.unit` and `ai.get` return these fields. Scripts must recheck
the observation before assigning fire. Neither the field nor the
ID implies that a ship can reach the worker.

The engine looks for the active repair animation on a finished
building. Both the worker and the target must pass the player's
unit visibility check. A queued order, a citizen walking to work,
a gatherer beside a tower or a new foundation cannot supply this
pair of fields. There is no change to the owner's orders, to allied
unit records or to the information stored under fog.

[The simulator test](../../tools/classic_ai/battles/repair_sight.py)
runs [a scout, a fleet and one repairer](../../tools/classic_ai/battles/repair_sight.lua)
on seed 3534. The defender orders repairs at 84,431 ms. At 84,942
the enemy sees a busy citizen with no target. Both lookup methods
first expose the repair and the correct tower ID at 91,079.
After the fleet pulls back both lose the worker at 110,512.
The defender confirms that tower and citizen are still alive
at 215,334. The previous executable failed to report the repair.

```sh
python3 -IB tools/classic_ai/battles/repair_sight.py \
  --data "$DATA" --exe "$SIM" --out build/repair-sight
```
