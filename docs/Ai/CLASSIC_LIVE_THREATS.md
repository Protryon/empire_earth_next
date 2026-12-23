# Why two home mines stayed empty on 507

Classic counted dead animals as attackers. A pair of elephant
carcasses could stop both gold mines. Classic then set its wanted
gold crew to zero and sent spare citizens to wood. The
[threat check](../../crates/ee_sim/src/ai/units_world.rs) now
requires positive HP. The influence radius, search timer, live
animal checks, tower warnings, recent attack zones and the
separate logic for a player with ordinary fog stay in place.

This happened in a **Classic versus Classic** match. The pattern
resembles the [human playtest](CLASSIC_GAME_3.md#why-there-were-79-woodcutters).
That log can identify recent attack zones, withdrawals and tower
warnings. It cannot identify a dead animal in a threat query.

## What blocked Copper

In the [queue study](CLASSIC_PRODUCTION.md#sixteen-new-maps),
both versions of seat two on 507 ordered three Stone fishing
boats at 21:29.354. Only the control added a fourth one at
21:30.378. The games diverged from there. The version with
the refreshed queue asked to advance to Copper but never did.
At 60 minutes it held 1,604 food, 90 gold and 932 iron.
Copper cost 1,584 food, 844 gold and 844 iron.

At 109:30 the first half-minute reading with enough gold showed
870 gold and only 154 food. By 150 minutes it had no land
workers left, two fishing boats and 24,652 wood. The control
had reached Dark and still had 237 land workers.

### Inspecting the danger checks

Save at 47:00.259 and follow the next 28 minutes. The
[observer](../../tools/classic_ai/pilots/recovery/watchbuildgold.patch)
recorded 56 checks of local mines 175 at (39,46) and 251 at
(34,50). Both mines were active and inside the claim. The first
already had a drop site. The second had one by 48:17.
In 55 checks both reported an enemy, and Classic wanted zero
gold miners every time. Only one of the 56 checks recorded a
recent attack warning on either of these two sites.

The nearest remembered enemy can be far away. Classic has
permission to read the simulator's influence regions through fog
in this seat. The [capacity calculation](../../data/ai/classic_lua/econ.lua)
and [assignment check](../../data/ai/classic_lua/resource.lua)
both use the result. A positive influence sum opens a second
check of armed units in nearby combat regions. A carcass can
remain there for collection. Its attack stat is still 12 and
its search timer can read zero. The old test accepted both.

| Check | Units passing the attack and timer checks at both mines | HP in the state dump |
| --- | --- | --- |
| 47:34 | Elephants 160 and 654 at (42,51) | 0, 0 |
| 60:00 | Elephants 674 at (42,51) and 697 at (42,50) | 0, 0 |

These were the only qualifying units at those checks. At
60:00 the closest unit belonging to player one was a citizen
at (44,65), nearly 20 tiles from mine 175. A diagnostic build
printing candidate IDs, owners, positions, attack and timer
matched all 1,972 restored ticks and 11,560 non-profile AI
and game events. The dumps and the Lua observer separately
matched the same ticks.

## Replay the save with the HP check

Both players use the new executable, with their original scripts
and saved AI state. Count each side separately. Time, inputs and
comparisons are in the [reproduction notes](CLASSIC_SUPPLY_TESTS.md#checking-the-threat-scan)
and [replay rows](results/classic_living_replays.csv).

| Seat two on 507 | Previous | Positive HP |
| --- | ---: | ---: |
| Demand reports asking for zero gold miners | 55 of 56 | 6 of 56 |
| Gold gather goals at minute 51 | 2 | 12 |
| Wood / gold gather goals at minute 60 | 62 / 1 | 38 / 25 |
| Gold stock at minute 60 | 90 | 780 |
| Copper paid / reached | Neither | 60:34.451 / 61:39.259 |
| Food delivered | 3,970 | 5,773 |
| Wood delivered | 11,055 | 6,330 |
| Gold / iron delivered | 180 / 2,805 | 2,085 / 3,270 |
| All deliveries | 18,790 | 18,448 |
| Land workers lost / left | 10 / 96 | 4 / 100 |
| Army lost / left | 83 / 11 | 49 / 39 |
| Buildings lost | 1 | 6 |
| Military exchange | −160 | −80 |
| Net advantage from deliveries | −1,789 | +642 |

The shift away from wood covered the Copper bill. Total deliveries
fell by 342 even with a stronger position. The gather counts
include active goals such as walking and returning a load. A
count of 25 does not establish 25 occupied places at the two mines.

On **503 p2** the same engine change cost 644 deliveries while
saving three land workers and 19 military units. This is the old
build policy from the [blocked settlement](CLASSIC_BLOCKED_STORAGE.md)
test. On the **High rematch** from minute 72, seat two lost four
fewer land workers, 13 more military units and 30 fewer buildings.
Bronze was 3:00.747 later and deliveries fell by 2,429. This
position uses the scripts at the time the save was made. None
of the three comparisons measures a one-sided change in win rate.

## Three fresh starts

In [the fresh games](results/classic_living_open.csv) both seats use
the same scripts on either side of each comparison. Seat two
has the [production](CLASSIC_PRODUCTION.md) and
[blocked storage](CLASSIC_BLOCKED_STORAGE.md) fixes. The engine
changes for **both** players. The 507 and 503 games started on
Low. The High game used the playtest seed and settings, with
Classic controlling the player's civilization under ordinary
fog. It does not recreate the player's raids.

| Seat two from Prehistoric | 507 at 150 min | 503 at 110 min | High at 90:30 |
| --- | ---: | ---: | ---: |
| Bronze before → after | never → 71:46.637 | 77:18.833 → 81:14.585 | 81:06.833 → 81:16.010 |
| Land worker deaths | 150 → 65 | 13 → 35 | 53 → 51 |
| Land workers left | 0 → 231 | 234 → 231 | 155 → 115 |
| Military deaths | 219 → 217 | 122 → 84 | 98 → 89 |
| Army left | 3 → 60 | 58 → 42 | 43 → 24 |
| Food delivered | 13,396 → 58,940 | 28,238 → 29,349 | 18,276 → 14,806 |
| All deliveries | 58,831 → 157,834 | 77,288 → 67,552 | 40,973 → 35,146 |
| Opponent deliveries | 142,970 → 48,263 | 69,098 → 67,476 | 47,275 → 61,165 |
| Military exchange | +6,190 → −6,730 | +2,230 → +2,265 | −1,760 → +530 |

Starting at the beginning lets the check affect the approach
to Copper. On 507 the second player paid for Copper at 44:46.499,
reached it at 46:10.035 and made Renaissance at 135:12.698.
The win in worker output came with a much worse military
exchange. The other two starts show why this particular map
cannot stand in for the typical effect. On High there were
still just nine staffed fields at minute 90 and 13 food in
stock, despite 3,897 wood.

## Regression checks

The [unit checks](../../crates/ee_sim/src/ai/units_state.rs)
cover zero and negative HP, a live attacker at one HP,
no attack and the boundary of the search timer. In the
[Lua test](../../crates/ee_sim/tests/standalone_ai.rs) the
search must count the living adversary beside a dead one,
respect diplomacy, and preserve ordinary vision. This test
failed on the previous engine with full vision at 2,000 ms.
After the change, 5,371 simulation library tests, 66 standalone
AI tests and eight checkpoint tests passed in a fresh build.
One optional golden test requires external `EE_AI_BLOCKS` data.

We repeated all three short replays with the final binary.
Moving the HP test into a module compiled by the library test
suite preserved the scores and the simulation ticks.

## Sixteen maps with both players on the new engine

Use the [paired results](results/classic_living_final.csv) for seeds
504–519, including 507 just once. The scripts, civilization
settings and map stayed fixed in each comparison. The player
using both Lua fixes alternates with seed parity. All 32 runs
passed the input and simulation checks over 316,224 ticks.
Each pair changed during play. This tests an engine correction
for both players, so a win for one side is also a loss for
another side using the same engine.

| Both players at the last shared sample | Previous | Positive HP |
| --- | ---: | ---: |
| Reached Copper / Bronze / Dark / Middle | 27 / 24 / 19 / 14 | 30 / 27 / 23 / 15 |
| Land workers lost / left | 3,911 / 4,767 | 3,269 / 5,822 |
| Land workers killed by the opponent | 3,348 | 2,606 |
| Within 12 tiles of town | 1,742 | 656 |
| At 13–24 tiles | 1,196 | 1,161 |
| At 25 or more tiles | 410 | 789 |
| Boats lost | 335 | 400 |
| All active gatherers | 4,796 | 5,449 |
| Military lost / left | 4,944 / 1,581 | 5,329 / 1,554 |
| Buildings lost | 1,428 | 1,527 |
| Food delivered | 1,192,696 | 1,190,118 |
| Gold and iron delivered | 588,502 | 632,029 |
| All deliveries | 3,132,746 | 3,232,812 |

Deliveries rose by 100,066 (+3.2%). They rose on eight maps
and fell on eight. The large turnaround on 507 was mostly a
change in which player collected the resources. Together the
two players gained only 4,296 there. Excluding that map leaves
a gain of 95,770. The number of workers left rose on 11 maps.
New hires also contribute to that count. Deaths at 25 or more
tiles rose on 13 maps, a net increase of 379 across all 16.

Among the 26 seats reaching Copper before the common cutoff in
both runs, 16 advanced sooner. The median change was 2:14.157
earlier. Of 22 reaching Bronze in both runs, nine advanced sooner
and 13 later. The median was 1:20.528 later. Counting all the
way to each game's own end raises the new engine's Bronze count
from 27 to 29. Only one of 16 games ended before the time limit,
down from five. The improvement in mine access leaves questions
about finishing attacks and defending workers farther from town.

[Reproduce the full games](CLASSIC_SUPPLY_TESTS.md#starting-with-the-corrected-threat-check).
