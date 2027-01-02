# Fishing through a moving fleet

Classic checks the actual fishing job, including trips hidden under
a move order. A visible enemy ship has to be armed and able to hit
this hull. The crew checks both the direct leg and the return route
from the dock when picking a school. When a ship threatens a job the
crew can change schools, stop before crossing into range, or move
away from the guns covering its current tile. Once the ship disappears
it cannot interrupt an active trip. The ordinary preference against
starting work beside a recent sighting still applies.

This builds on [shore batteries](CLASSIC_ISLAND_FISHING.md). For the
spear opening, one idle crew per sea can look for a school while
another scout is still out on a different sea. A refused order does
not take the slot. See [job selection](../../data/ai/classic_lua/resource.lua),
[dispatch](../../data/ai/classic_lua/econ.lua) and the
[boat tests](../../tools/classic_ai/boat_tests.lua). The change is to
Classic's decisions. It does not change player orders or the native
gather goal.

## Reproduce the accounting

Take the four Prehistoric lobbies and the 120-minute cutoff from the
[escort comparison](CLASSIC_ISLAND_ESCORTS.md). Keep the same
profile-guided executable and civilization upgrades. `wet` has return
fire. `jib` adds the route and scout rules. Both versions precede the
[artillery change](CLASSIC_ISLAND_GUNS.md). Rerun all eight games
with the [upgrade links](CLASSIC_ISLAND_ESCORTS.md#reading-a-playtest-after-b4869bfcb6)
in build `b4869bfcb6`. Require identical tick logs for each replay,
equal fish income, and a traced launch for every hull lost. All eight
matched. The [mirror rows](results/classic_pace_island_routes_mirrors.csv)
join the original samples to the linked lifetime measurements.

| Measure | Prior | Routes | Mean change per seat | Median |
| --- | ---: | ---: | ---: | ---: |
| Actual fishing launches | 307 | 260 | −4.3 | −2 |
| Fishing boats lost | 228 | 118 | −10 | −6 |
| Lost before a delivery | 31 | 7 | −2.2 | 0 |
| Lost to ships | 199 | 108 | −8.3 | −6 |
| Lost to towers | 26 | 8 | −1.6 | −1 |
| Died while fishing | 132 | 20 | −10.2 | −2 |
| Fish delivered | 91,179 | 90,596 | −53 | −10 |
| All food delivered | 401,978 | 404,145 | +197 | +355 |
| Wood | 304,660 | 294,472 | −926 | −1,456 |
| Metal | 230,867 | 230,310 | −51 | +3 |
| Metal spent | 225,728 | 216,871 | −805 | −256 |
| Warships lost | 134 | 151 | +1.5 | 0 |
| Land workers | 1,544 | 1,506 | −3.5 | +1 |
| Army | 952 | 1,133 | +16.5 | +11 |

Losses fell for ten of eleven players. First-trip deaths fell for
four and were unchanged for seven. At the cutoff three players
were one epoch behind their prior runs. The other eight matched.
Accepted escape or stop orders rose from 61 to 1,742. A lower
count of boats dying in the gather action could just mean a change
of action. Total losses and actual receipts matter more.

## One player against unchanged opponents

Use `seat == changed` in [the seven comparisons](results/classic_pace_island_routes_single.csv).
Use both players in each duel, Blue on 67026, and Blue and Purple in
separate games on the game 9 map. Opponents keep return fire.
The game 9 map uses Classic for Blue, without the human's commands.
Here and in the dock pilot `zero` and `ceiling` bound the number
lost before the first receipt because upgrade links were unavailable.
They agree in the changed seats.

| Measure | Prior | Routes | Mean change | Median |
| --- | ---: | ---: | ---: | ---: |
| Fishing boats lost | 135 | 88 | −6.7 | −16 |
| Lost before a delivery | 14 | 13 | −0.1 | 0 |
| Launches | 200 | 203 | +0.4 | −5 |
| Fish delivered | 61,739 | 65,045 | +472 | +318 |
| All food | 264,580 | 262,913 | −238 | −355 |
| Metal | 146,275 | 147,611 | +191 | 0 |
| Metal spent | 144,208 | 137,316 | −985 | +80 |
| Hull exchange at base cost | +350 | +450 | +14 | +400 |
| Land workers | 1,033 | 971 | −8.9 | −5 |
| Army | 595 | 771 | +25 | +24 |

**Keep routing around ships.** Six of seven players lost fewer
boats. Purple alone lost 40 instead of two for exactly the same
catch. Those 38 extra losses include twelve more boats lost before a
delivery. Archers on the coast could also reach idle crews. These
games support the local decision to avoid fire. They do not show
faster development or a match win rate.

A [separate dock pilot](results/classic_pace_island_routes_launch.csv)
extended the existing safer-dock preference beyond Bronze and
checked whether all docks were under fire. No purchase was held
for that reason across the four games. The next question is
whether the existing boats have safe work before buying more.

## Replacing a sunk boat

On seed 67211 one player launched 42 hulls by minute 120 and lost
39. Twenty-six sank before bringing back anything. A first trial
required a vacant school only after the first pair of boats. The
dock still replaced that pair in a blockade. Twenty-eight sank
before making a delivery.

In `48c5d40eca` the [purchase](../../data/ai/classic_lua/purchasing.lua)
itself checks the dock from Copper onward in the Standard island
spear opening. A dock in known firing range or within ten tiles of
an armed ship contact must wait. Two boats can scout for schools
from a clear dock. Further purchases need a known school with fish,
room for another boat and a clear route within 30 tiles. Where
both sea IDs are known they must match. The school also has to
clear the normal ten-tile buffer around ship contacts.

The order stays unpaid. The next attempt considers every dock
again. `fishing.pause` marks the transition into a hold.
`fishing.resume` means a dock became eligible again. A hull can
still wait in the production queue. A ship can move between the
purchase and the launch. No manual orders or gather goals changed.

### Twelve island maps

The [launch and receipt rows](results/classic_pace_island_routes_jobs.csv)
compare `brine` at `4d82d81150`, `work` with the pair exempted
and `port9` with the dock check for every boat. The final code
also logs resumption. Use the four earlier lobbies and add
67201–67204 and 67209–67212. These are two-player Medium difficulty
maps, Small then Medium size. Each set runs Large Islands Low,
Small Islands High, Large Islands High and Small Islands Low.
Keep the same profile-guided simulator with linked hull IDs. The
civilization upgrades matched in each lobby. Change both sides
together and stop counting at 120 minutes. Each row is one start,
including players that never waited. Times are in game milliseconds
except for `minute` and `boat_minutes`. The `zero` column counts
losses before the first delivery, including upgrades of a live hull.

| 27 starts | Before | Pair exempt | All launches | Mean change per start | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| New hulls | 635 | 646 | 643 | +0.3 | 0 |
| Fish delivered | 213,834 | 218,093 | 217,420 | +133 | 0 |
| Fishing boats lost | 282 | 268 | 266 | −0.6 | 0 |
| Lost before delivering | 43 | 44 | 26 | −0.6 | 0 |
| Warships lost | 381 | 394 | 379 | −0.1 | 0 |
| Total food delivered | 988,491 | 1,005,345 | 996,666 | +303 | 0 |
| Metal delivered | 563,547 | 569,589 | 565,100 | +58 | 0 |
| Land workers | 3,941 | 4,047 | 3,930 | −0.4 | 0 |
| Army | 3,017 | 2,761 | 2,716 | −11.1 | 0 |
| Completed advances | 120 | 123 | 127 | +0.3 | 0 |

Seven players on seven maps waited. The change in first-delivery
losses comes mostly from 67211 (26 to 12) and Red on the game 9
map (10 to two). At map level that measure improved on three,
held on six and worsened on three. The seven players who waited
delivered 1,002 extra fish altogether but the median **fell** by
90. The first player on 67201 gained 3,467 and the second on 67209
lost 1,720. Their opponents could also respond differently.
Army count fell on six maps and rose on one. Use the launch check
to avoid spending on a blocked dock. These trials leave the
effect on whole-game strength open.

### Checking the release

The [replays](results/classic_pace_island_routes_reopen.csv) use
the committed code. The three `audit9` mirrors matched every
recorded tick through minute 120 on 67201, 67209 and 67211, including
the large catch gain and loss. The four `open9` runs updated only
the player that had waited, holding the opponent on `4d82d81150`.
All twelve holds in those four games reopened. The longest wait was
214 seconds of game time. These are checks on selected games.

Three one-sided repeats matched the mirror exactly. On 67201 the
unchanged opponent bought a boat at a different dock at 108:52.
The first differing tick sample is 7,690. The changed player still
delivered 9,146 fish (9,199 in the mirror and 5,732 before).
An alternative dock can get the order even when no player logs a
pause. A pause counts a purchasing decision, not all changed orders.
