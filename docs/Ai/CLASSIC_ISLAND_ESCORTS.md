# Escort fire at close range

When a raiding fleet heavier than 1.5 times the patrol entered the ten
tile danger check, the patrol could keep issuing forced moves toward
the fishing boats. A fishing boat sailing at the raiders made a poor
rally point. In [game 9](CLASSIC_GAME_9.md) fishing crews died to both
ships and shore fire. The [route change](CLASSIC_ISLAND_FISHING.md)
addresses the second problem.

In `be01c0de2d`, an outmatched fleet in open water can return fire
within one tile of the longer of the two weapon ranges. It favors
nearby, damaged ships and keeps pressure on its previous target.
A nearby hostile gun or known battery covering the target vetoes
this exception. For withdrawal use water by the nearest built dock
on the same sea. A rejected attack no longer counts as a fresh order.
This changes Classic fleet orders only.

## Controlled contact

The [fixture](../../tools/classic_ai/battles/fleet_contact.lua)
places two escorts opposite one to four raiders, eight tiles away.
Use Bronze and Middle frigates against galleys, a Bronze frigate
against later galleys, Bronze heavy ships and an equal frigate match.
Repeat with and without a fishing boat ordered forward at 16 seconds.
The opponent favors nearby escorts. The patrol runs the ordinary
controller with fog. Record surviving hulls at 122 seconds and price
sunk hulls at base game costs, including any civilian boat.
[All 700 runs](results/classic_pace_island_escorts_patrol.csv) finished.

| Panel | Improved / tied / worse exchange | Resource exchange, prior → new | Escort survivors | Enemy survivors | Fishing survivors |
| --- | --- | ---: | ---: | ---: | ---: |
| Development, 150 pairs | 26 / 124 / 0 | −23,100 → −16,600 | 137 → 136 | 233 → 206 | 43 → 43 |
| Fresh sites, 200 pairs | 37 / 159 / 4 | −51,400 → −43,900 | 141 → 131 | 375 → 335 | 42 → 42 |

The mean gain was 40 resources per contact, median zero. The four
regressions were all without fishing boats. Against four opponents
**every escort still died**, but took 39 extra attackers down with
them across 100 pairs. In the 175 pairs with a boat, no extra escorts
were lost in aggregate and 27 more enemies sank. This is an improvement
in the cost of a losing fight. There is no demonstrated gain in fishing
boat survival in this drill. Five sites per panel produce related fights.
The sample has ten independent map seeds.

To repeat from the checkout containing the change, point `EXE` at a
simulator built with the game 9 rally fix. The recorded runs used the
PGO executable from `341ef3cd99` with both Lua controllers.

```sh
work=$(mktemp -d)
git show a306c9d982:data/ai/classic_lua/sea.lua > "$work/prior.lua"
python3 -IB tools/classic_ai/battles/fleet_contact.py --prior "$work/prior.lua" \
  --data build/data-root --exe "$EXE" --out "$work/development" \
  --seeds 3534 3535 3537 3538 3506 --attackers 1 2 4
python3 -IB tools/classic_ai/battles/fleet_contact.py --prior "$work/prior.lua" \
  --data build/data-root --exe "$EXE" --out "$work/repeat" \
  --seeds 3553 3554 3555 3556 3557 --attackers 1 2 3 4
```
