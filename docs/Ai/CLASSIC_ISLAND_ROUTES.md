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
