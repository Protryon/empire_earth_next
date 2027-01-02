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

## A harder opponent for fishing boats

The [four full mirrors](results/classic_pace_island_escorts_fishing.csv)
start in Prehistoric. Use the four lobbies in the
[fishing study](CLASSIC_ISLAND_FISHING.md) on the same PGO build.
`shoal` is the shore route fix. `wet` adds the new fleet behavior.
Match the civilization upgrades and take the eleven seats at 120
minutes. Every side changes, so a loss can be the other patrol's gain.

| Measure | Prior | Return fire | Median seat change |
| --- | ---: | ---: | ---: |
| Fish deposited | 87,319 | 91,179 | +270 |
| Fishing boats lost | 151 | 228 | +4 |
| Lost to ships | 135 | 199 | +2 |
| Lost to towers | 13 | 26 | 0 |
| Killed during fishing | 90 | 132 | 0 |
| All food deposited | 397,564 | 401,978 | +315 |
| Metal deposited | 225,739 | 230,867 | +38 |
| Metal spent | 213,472 | 225,728 | +508 |
| Land workers at cutoff | 1,590 | 1,544 | −2 |
| Army at cutoff | 1,158 | 952 | −19 |

On the game 9 map Purple's losses fell from 29 to two while Blue's
rose from 19 to 48 and Yellow's from three to 33. The match used
Classic in all seats and cannot reproduce the player's commands.
An [audit of upgrades](results/classic_pace_island_escorts_audit.csv)
finds 6–11 boats died without a delivery in the prior games and
30–31 in the return-fire games. The original calculation of 11 → 30
used individual IDs. An epoch upgrade creates a new ID. Without the
old ID we cannot recover full lifetime earnings for those crews.
Only 53 and 109 losses respectively have a complete history here.

## Change one player

[Compare seven seats](results/classic_pace_island_escorts_single.csv).
The two duel maps use both seats against the unchanged opponent.
For 67026 change seat one. For the larger game 9 lobby change Purple
and Blue in separate runs. The latter three fixtures select only
the fleet step by player, keeping every other player on the original
function. Compare each against the same seat in the unmodified game
with identical civilization upgrades. These are four development maps.
The seven comparisons share control runs.

| Changed seat at minute 120 | Prior | New | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Warships lost | 89 | 71 | −2.6 | −2 |
| Warships sunk | 82 | 99 | +2.4 | +1 |
| Fishing boats lost | 97 | 129 | +4.6 | +1 |
| Enemy fishing boats sunk | 109 | 125 | +2.3 | +1 |
| Lost before first delivery | 7 | 24 | +2.4 | 0 |
| Hull exchange at list price | −1,400 | +9,550 | +1,564 | +1,750 |
| Fish delivered | 59,005 | 56,020 | −426 | −370 |
| Total food | 260,171 | 258,467 | −243 | +315 |
| Metal delivered | 141,404 | 144,924 | +503 | +38 |
| Metal spent | 131,595 | 136,276 | +669 | +765 |
| Land workers | 1,025 | 1,037 | +1.7 | 0 |
| Army | 735 | 739 | +0.6 | −12 |

To select these rows use `seat == changed`. Fleet exchange counts
enemy hulls credited to this player less own hulls lost, including
transports and fishing boats. A tower can sink a boat. Use the
actual killer rather than counting apparent kills when a target
disappears in fog. Value the hulls using the
[base prices](../../tools/classic_ai/exchange.py), without technology,
bonuses or lost production. `earn` separately credits kills by our
warships, including units on land. In the original tables `built` and
`naval` include epoch replacements and `zero` counts IDs with no
delivery. In the audit, `launches` and `naval_launches` exclude
replacements. The lower bound `zero` uses only known launches.
The upper bound `ceiling` counts every lost boat with no receipt
since its last ID change. Among the seven changed seats, the
bounds rise from 4–7 to 21–24.

Keep return fire. Exchange improved in five of the seven seats.
Both the controlled fights and actual games support making an
outmatched raid expensive. Protection still needs work. In the
Purple-only trial the extra 15 fishing losses included nine more
boats without a delivery. A strong opponent also losing ships
can hide this cost in a mirror game. Test the launch site and the
route a working crew chooses as separate decisions.

## Reading a playtest after b4869bfcb6

Run `python3 -IB tools/classic_ai/fisheries.py ~/game-9.log --player 4`
with the new log path. Existing logs retain their missing fields.

* Ordinary AI tracing includes `fish.delivery` with the amount
  credited, hull ID, unit class and storage ID. With the deposits
  experiment on, a normal deposit row takes its place. Full income
  readers can still distinguish a complete ledger.
* `vessel.swapped` links the previous ID to its replacement.
  [The reader](../../tools/classic_ai/fisheries.py) carries receipts
  through those links. It excludes boats with an unknown launch
  from lifetime results and leaves those results blank without
  receipts or eligible losses.
* Boat deaths include `dock`, the distance in tiles to the nearest
  completed friendly dock owned by the player, or −1 without one.
  This measures direct distance. The route may be longer or cross
  another body of water. `drop` keeps its land storage meaning.

Replayed Small Islands 67024 to minute 77 with ordinary logging
and with deposits and spending enabled. Both PGO runs matched all
5,422 tick samples and 6,592 order records. All 475 fishing receipts
matched line for line after the event name changed, worth 4,480
and 5,020 food. All 25 losses had a dock distance. The two medians
were 27.5 and 13 tiles. A third replay with the Lua swap links
also matched every tick sample and linked 34 fishing upgrades.
