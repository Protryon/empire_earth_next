# Classic raids, mine safety and fleet orders

## What changed

* **Miners.** A citizen walking to a distant mine can have a move
  order with no target. [Resource management](../../data/ai/classic_lua/resource.lua)
  keeps the last accepted mineral assignment. A hit, a lethal hit or a
  [recall](../../data/ai/classic_lua/militia.lua) near a hostile guard tower
  blocks that mine for ten game minutes. Separate mines have independent
  timers. Scouting a cleared tower tile lifts the warning early. A tower
  upgrade at that tile preserves it. A [ferry](../../data/ai/classic_lua/ferry.lua)
  checks again when the passengers land.
* **Raids under fire.** The [army](../../data/ai/classic_lua/army.lua)
  used to cancel its own forced retreat when it saw the task change.
  The party now gets a full ten-second move and, with armed enemies
  nearby, up to the sixty-second cooldown. Returning home can end the
  retreat earlier. Release preserves a retreat still in progress.
* **Protected targets.** [Group targeting](../../data/ai/lib/groups.lua)
  clears the priority of a worker or fishing boat inside a remembered
  weapon's range plus one tile. If a target enters cover, the raid can
  cancel its own chase. Soldiers retain close self-defense. Choosing a
  worksite uses the wider nine-tile buffer and checks every nearby
  building, including towers behind clusters of farms.
* **Military response.** With no reachable known town, an active mine
  warning can send one ordinary raid against an exposed, reachable
  worksite belonging to the tower owner. The usual minimum force,
  reserve, cooldown and push priority still apply.
* **Fleets.** Ships, submarines and non-fighter spacecraft assemble at a
  member of their group. If the centre falls on land, a member can supply
  the correct region. Fleets send the destination to engine navigation
  and resume patrolling after combat. Reaching a target returns control
  to the fleet planner. Previously the generic attack fallback could
  order a ship inland toward a town. Land groups keep their short moves
  and town pursuit. Space fighters use the separate air controller.
  A fleet checks that an escort or landing destination lies in its own
  region, retains a patrol while it makes progress and moves an idle
  first ship away from the dock when it has to wait for more hulls.

## Why seed 51 warranted a replay

The [screen](CLASSIC_RAID_SCREEN.md) selected seeds 22, 29 and 30 for
activity. We then tested the [land changes alone](results/classic_raid_land.csv)
on those seeds and eight additional seeds, 48 through 55. See the
[paired positions](results/classic_raid_land.positions.csv) for the effect on
each seat. The second set was fresh for the land screen. It became a
diagnostic sample when we investigated the ships.

| Land changes alone, summed across seats | Original | Changed |
| --- | ---: | ---: |
| Citizen deaths to towers | 124 | 31 |
| Land soldier deaths to towers | 386 | 233 |
| Rapid stops while still retreating | 75 | 0 |
| Soldier deaths to towers within 30 seconds of fleeing | 62 | 21 |
| Complete 30-second windows | 75 | 85 |
| Active raid worker kills | 271 | 334 |
| Workers killed by ships | 51 | 45 |
| Fishing boats killed by ships | 263 | 209 |
| Buildings lost | 199 | 220 |

The change in economic balance was +10,924 on the three discovery
seeds and −9,694 on the additional eight. Six of the eight improved.
Seed 51 contributed −32,338 by itself. All eight stay in the total.
On the discovery seeds, seed 30 contributed +14,631, also large enough
to reverse the sign. Its P2 lost 101 citizens to towers in the original
game and seven after the land changes. Gold assignments accounted for
78 and four respectively.

In seed 51 P3, both games agreed for 2,215 checksums. The first change
at 32:18 was a raid passing up workers under cover. Each side of that
comparison still recorded three worker kills by active raids. Later, the
original navy killed 16 land workers and 27 boats. After the land change
it killed zero workers and one boat. The original naval battle and the
changed fleet had different orders and force sizes. The score gap alone
cannot tell us what would have happened if the ships had arrived.

### Swapping the opponent's Copper decision

At game time 32:47, P2 needed one military unit per four workers to
take the early advance. In the original game it had 12 for 48. With P3's
land changes it had 11 for 51. P2 kept developing its economy and ordered
Copper 946 seconds later. We replayed each game with only P2's Copper
decision time forced to the time observed in the other game. Both
replays matched their own controls through the first 2,251 checksums.

| P3 policy | P2 ordered Copper at 32:47 | P2 ordered Copper at 48:33 |
| --- | ---: | ---: |
| Original | +33,269 observed | −7,487 forced |
| Land changes | +41,246 forced | +931 observed |

The [timing replays](results/classic_raid_timing.csv) moved P3's balance by
over 40,000 in each direction. They show how much this one result
depends on the opponent's response. They do not establish an optimal
advance time or explain the entire effect of any one raid. The age-up
policy is unchanged.

### Responding to the tower

The [seed 30 P2 study](results/classic_raid_response.csv) starts at a common
Copper checkpoint with the mine warning and initial fleet fixes. The
control matched all 2,844 resumed checksums. With the ordinary response
P2 lost no citizens to towers and finished at +16,663. Two direct
counterattacks dealt 60 damage in total and cleared no tower. P2 lost
five citizens to towers and finished at +16,175. A staged advance dealt
zero damage and a larger assault dealt nine. Requiring siege produced
no assault in this position. The direct assaults remain benchmark
variants. The shipped response can target exposed workers when there
is no known reachable town.

### Holding the trip fixed

The simulator already includes the fleet changes through `5951ffca65`.
The release built at `a6bfc4cdcd` reproduced all 6,172 uninterrupted
checksums of the land-only seed 51 P3. In a separate replay the passive
fleet observer agreed with every post-save tick. We changed only the
14-tile projection at the start of the affected order, using the same
game, units and target up to that point.

| Position | Original order began at game ms | Matching post-save checksums before order | Result with direct destination |
| --- | ---: | ---: | --- |
| 51 P3 | 3,741,562 | 520 | All three ships reached the assigned point in 111 seconds |
| 29 P3 | 4,666,562 | 1,381 | The fleet crossed the map and fought near the target |
| 22 P2 | 4,226,062 | 723 | Both ships died fighting en route |

On 51 P3 the centre started at (36,36) and the order was for (32,82).
Both were in water area 2. The original controller gave 27 of 28
intermediate orders on land. Four minutes later the centre was still
near (22,46). With the actual destination the ships passed (10,59),
(17,69) and (22,74) before the arrival check succeeded. The balance of
the remaining game still fell from −2,188 to −6,472 in that isolated
branch. Fixing the route establishes a movement improvement. The
downstream economic impact needs a separate comparison.

## Combined changes in full games

Each of the 11 Small Continental seeds was played in both positions
against the original AI. The [initial policy](results/classic_raid_initial.csv)
added fleet rally and routing to the land changes. The
[shipped policy](results/classic_raid_fixes.csv) also checked fleet destinations,
preserved patrol progress and cleared the dock. The [initial positions](results/classic_raid_initial.positions.csv)
and [shipped positions](results/classic_raid_fixes.positions.csv) share identical
controls. These comparisons hold the simulator at `a6bfc4cdcd`.
All 29,528 resumed control checksums matched, and the observer reproduced
all 67,892 uninterrupted control ticks. Every position reached the
90-minute cap.

| Total across 22 positions | Original | Initial | Shipped |
| --- | ---: | ---: | ---: |
| Citizen deaths to towers | 124 | 40 | 27 |
| Land soldier deaths to towers | 386 | 260 | 278 |
| Rapid stops while still retreating | 75 | 0 | 0 |
| Tower deaths within 30 seconds of fleeing | 62/75 | 20/82 | 30/91 |
| Active raid worker kills | 271 | 377 | 338 |
| Fleet tasks reached | 16/57 | 31/90 | 34/58 |
| Fleet tasks replaced | 26 | 45 | 8 |
| Fleet moves with an area mismatch | 2,464 | 4 | 6 |
| Workers killed by ships | 51 | 38 | 113 |
| Fishing boats killed by ships | 263 | 211 | 226 |
| Buildings lost | 199 | 200 | 164 |

The retreat denominators count complete 30-second windows. A window
can contain multiple deaths. No mine warning triggered a response raid
in this set. The separate seed 30 replay above tests direct assaults.

The shipped policy improved the economic balance on seven seeds and
lost ground on four. The median change was +2,437 per seed. The total
of +6,144 falls to −15,071 without seed 30 and rises to +39,529 without
seed 51. The initial policy gained +11,991 in total and +58 without
its best seed. These games support a reduction in tower losses and
more completed fleet tasks. The economic effect remains uncertain.

## Fleet orders in live games

The [fleet report](results/classic_raid_fleets.csv) uses both Classic seats with
the same scripts. These were 20-minute Deathmatch games. Small Islands
started in Atomic Age WW2 and Planets Earth in Space Age. We screened
seeds 2, 5 and 7 first and set aside 3, 4, 6, 8 and 9 for the second
comparison. We kept the simulator at `a6bfc4cdcd` across all AI variants.
The [engine order tests](../path-bench.md) measure separate movement fixes.

| Sample | Arrived / assigned, original → fixed | Replaced tasks | Area mismatches | Progress, tiles/s |
| --- | ---: | ---: | ---: | ---: |
| Sea, first three | 37/120 → 51/108 | 42 → 9 | 1,466 → 0 | 0.418 → 0.478 |
| Sea, next five | 69/229 → 97/197 | 86 → 26 | 2,256 → 0 | 0.293 → 0.483 |
| Space, first three | 12/41 → 16/28 | 15 → 2 | 661 → 0 | 0.546 → 0.577 |
| Space, next five | 13/30 → 5/13 | 10 → 0 | 292 → 0 | 0.695 → 0.535 |

Fleet tasks and individual moves have different denominators. The
progress column uses net distance gained over time spent on **all**
observed location orders. In the five additional sea games, the average
duration of a successful fleet task rose from 48.81 to 66.18 seconds.
More tasks survived long enough to finish. There is no consistent
speed or task completion gain in space. Space navigation at the
individual order level was 100% in all four samples.

For sea, individual navigation (arrived divided by arrived plus idle)
fell from 97.20% to 91.90% in the second sample. The 24 original idle
endings came from 18 ships. The 50 new endings came from 16 ships, with
19 on one battleship in seed 4 and 15 on one in seed 8. Four ships
accounted for all 36 idle orders with under 0.25 tiles of movement.
The CSV counts a unit separately in each seed. A short order that
keeps getting reissued can hide a long stall.

The earlier patrol variant exposed a different obstruction on Small
Islands 2. The first hull waited near the dock at (52,104) while its
group filled. A new ship at (49,105) repeatedly failed to leave.
Replaying the opening and moving only the waiting ship to (48,96) let
the new ship reach the same assigned point (51,88) in 33 seconds. This
motivated the one-time move for an idle ship assembling near a dock.

In another replay, two idle battleships flanked the seed 4 ship at
(66,102). At 795.562 game seconds we ordered just its neighbour at
(68,101) to move to (68,94). The games agreed through 909 movement
samples. The blocked ship reached its original fleet target (62,87)
104 seconds later. Its idle endings dropped from 19 to three.
This was a diagnostic order in the simulator at `2733102251`.

### Repeated orders at the same spot

The [release replay](results/classic_raid_release_fleets.csv) uses the same five
seeds (3, 4, 6, 8 and 9) and both AI policies on simulator `2733102251`.
Each column compares the original AI with the shipped AI on that build.

| Domain | Fleet tasks reached | Individual navigation | All progress, tiles/s | Idle endings | Motionless retries |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sea | 66/222 → 89/190 | 96.36% → 91.13% | 0.294 → 0.477 | 31 → 54 | 2 → 31 |
| Space | 13/30 → 5/13 | 100% → 100% | 0.695 → 0.535 | 0 → 0 | 0 → 0 |

In sea games the AI replaced 28 of its 190 tasks, lost the fleet on
38 and had 35 still open at the cap. All 31 motionless retries came
from two ships. The seed 4 battleship had 18 consecutive idle endings
over 392.875 seconds. The seed 8 ship had 15 over 78.75 seconds, even
as its destination changed. Neither ship registered an idle order with
a five-second stop. The short orders hid the repeated failures.

A run starts with two consecutive observed orders for one ship that
both end idle with less than 0.25 tiles of travel. Every subsequent
order in the run must also meet that condition. Starts must stay
within 0.25 tiles of the first start. `motionless_retries` counts
orders after the first in each run. `longest_retry_span_s` includes
the gaps between those orders. Movement during gaps is unobserved.

The fleet report also uses the [path screen](../path-bench.md) to
measure steering and search work on the same runs. A close crossing
requires intersecting tracks with an estimated simultaneous separation
below 0.25 tiles. Rates use pooled nearby pairs and moving samples.

| Domain | Close crossings per 1,000 nearby pairs | Reversals per 1,000 moving samples | A* steps across all units | Steps in repeated starts |
| --- | ---: | ---: | ---: | ---: |
| Sea | 6.41 → 2.67 | 37.35 → 18.94 | 1,813,208 → 1,254,915 | 22,100 → 27,686 |
| Space | 1.57 → 1.06 | 51.02 → 42.08 | 1,518,389 → 1,494,496 | 46,459 → 55,256 |

The sea comparison includes 52 close crossings in 8,116 nearby pairs
and five in 1,870. The two policies generated different traffic.
The `match_` columns cover the whole game. Repeated starts use the same
unit, search type, start and destination within two seconds. The
last quarter uses game time. When a search log is missing, the
aggregate search columns stay blank.

### Recovering a stopped fleet member

In Small Islands 4 a battleship at (66,102) was ordered to (63.5,86.5).
Its failed search returned a single waypoint on (66,102). The same
thing happened at (45,59) in seed 8. An empty-path check missed both.
Moving a friendly ship away had freed the first battleship in the
earlier replay. Reducing clearance across the fleet let both ships out
but also stranded a ship in the 252-ship stress test.

The [waypoint fix](../../crates/ee_sim/src/units/goals/waypoints.rs) checks a
failed search that returns only the starting tile. The fleet member
must be stopped, marked arrived and within three tiles of a collidable
friendly ship in its movement domain. Sea and space ships can use the
existing bounded escape search for an assigned berth four to 48 tiles
away. The ship keeps its assigned destination. A pending route, useful
partial path, automatic waypoint or moving ship stays on its old path.
The [regression test](../../crates/ee_sim/src/units/goals/waypoints_tests.rs)
covers both movement domains.

The [paired release runs](results/classic_raid_departures.csv) kept all 30 AI
scripts identical across builds. The control used simulator `2733102251`.
The candidate applied the waypoint changes from `d0a0b78fca` to
`2d451fea09`. Both problem seeds also reproduced the same movement
traces on the merged release with its newer Classic research script.

| Small Islands 3, 4, 6, 8 and 9 | Control | Recovery |
| --- | ---: | ---: |
| Individual arrivals | 555 | 564 |
| Orders ending idle | 54 | 22 |
| Ships with an idle ending | 18 | 19 |
| Idle after travelling less than 0.25 tiles | 37 | 3 |
| Repeated motionless orders | 31 | 0 |
| Individual navigation | 91.13% | 96.25% |
| Fleet tasks reached | 89/190 | 90/192 |
| All progress, tiles/s | 0.477 | 0.480 |
| Close crossings per 1,000 nearby pairs | 2.67 | 2.66 |
| Reversals per 1,000 moving samples | 18.94 | 18.96 |
| A* steps across all units | 1,254,915 | 1,243,287 |

The improvement came from ending repeated failures. The seed 4 ship
resumed moving toward its original berth and engaged an enemy. The
seed 8 ship moved almost 13 tiles before receiving a different target.
Two of the three remaining short idle orders were on one ship in
seed 3, going to different targets. It moved over 15 tiles on its
next observed order. The third was followed by a move into combat in
seed 9. In four additional Small Islands games (10–13), all movement
traces matched the control. Both runs had 374 arrivals, one idle
ending and 62 of 154 fleet tasks reached.

Pooling all nine sea games, individual navigation rose from 94.41%
(929 arrivals, 55 idle) to 97.61% (938 arrivals, 23 idle). Fleet task
completion barely changed, from 151/344 to 152/346. The two battleships
account for all 31 avoided retries.

The movement traces also matched in all nine Planets Earth games.
The original five had 150 arrivals and no idle endings. Seeds 10–13
had 190 arrivals and four idle endings, all on seed 10. Three ships
received the same attack order at 1,177.562 seconds. One of them
then had another location order end idle after 0.875 seconds, with
ten waypoints left. The trace does not identify the cause. It resumed
the same destination at 1,189.125 seconds before switching to attack.
Neither build had a motionless retry in space.

## Reading the measurements

Hard, Small Continental, two Classic Lua seats, Prehistoric start, no
cheats, 5,400 game seconds. A changed P2 plays the original P3, then
a changed P3 plays the original P2. Compare each with its own original
seat. Both positions share a seed. The balance is own income less
list-price unit losses, minus the opponent's corresponding value. It
omits building value, replacement time, technology and territory.
Economic and combat totals use the earlier end of each pair. A cap gives
no winner. The `lost_citizens` campaign field includes fishing boats.
`worker_deaths` and `boat_deaths` separate them. The tower and active-raid
attribution rules follow the [screen](CLASSIC_RAID_SCREEN.md).

* A fleet task starts at an explicit naval assignment. A matching arrival
  at its original point counts once. A new task supersedes the old one.
  A group disappearing before arrival counts separately. Pending covers
  orders without a recorded outcome by the cutoff. Time to arrival
  includes combat and measures only tasks that reached their point.
* The wrong-rally and wrong-goal counts compare the requested tile with
  the water or space region of the first ship receiving the order. A
  wrong leg has a valid final goal and an intermediate point outside
  that region. Area mismatches sum those three disjoint counts.
  Repeated commands accumulate. `naval_flagged_tasks` counts each open
  assignment once if a move in its task phase had a goal mismatch.
  `naval_flagged_reached` counts those that later reached the original
  point. A mismatch is a signal to inspect the path. In seed 30 P2 on
  Small Continental, three warnings all came from one successful trip
  to (70,91). In 51 P3 two warnings came from the successful trip to
  (113,57) and one from an earlier task that was replaced.
* A low-progress flag requires five consecutive moving samples spanning
  roughly two minutes with one task and target, outside the six-tile
  arrival radius and gaining under three tiles toward the goal. It can
  flag a valid detour or miss a fleet stuck in the fighting state.

## Reproduction

Use fresh output folders under `build`. The incumbent uses the five
original AI modules at `55f365228e`. Each seat loads its private groups
module. The other scripts and game data come from the checkout. Keep
`--incumbent` the same for bank capture, verification and comparisons.
The recorded Windows release at `a6bfc4cdcd` has SHA-256
`9ab6fc6ffa9f57c5beabc2e4bca67eb86a72d849818575522d2f6ffc738e4dc3`.

```powershell
$exe = "build/raid-rust/release/ee-sim.exe"
$variants = "build/raid-shipping"
$bank = "build/sim/raid-shipping-bank"
$suite = "build/sim/raid-shipping-full"
$common = @("--exe", $exe, "--data", "open", "--incumbent", "$variants/incumbent/classic_lua")
$seeds = @("--seeds", "30", "29", "22", "51", "50", "52", "48", "49", "53", "54", "55")
cargo build --release -p ee_game --bin ee-sim --target-dir build/raid-rust
python -I tools/classic_ai/raids/prepare.py $variants --fixes data/ai
lua tools/classic_ai/raids/fix_tests.lua
lua tools/classic_ai/raids/fleet_tests.lua
lua tools/classic_ai/raids/screen_tests.lua $variants
python -I tools/classic_ai/copper.py $bank @common @seeds --seconds 5400 --jobs 4
python -I tools/classic_ai/copper.py $bank @common @seeds --seconds 5400 --jobs 4 --verify
python -I tools/classic_ai/raids/full.py $suite $bank @common --observer "$variants/probe/classic_lua"
foreach ($arm in "fixes","land","initial") {
    python -I tools/classic_ai/raids/full.py $suite $bank @common --name $arm --candidate "$variants/$arm/classic_lua"
    python -I tools/classic_ai/raids/metrics.py $suite $arm --full | Set-Content -Encoding ASCII "$suite/$arm.csv"
    python -I tools/classic_ai/raids/report.py "$suite/$arm" "$suite/$arm.csv" --pilot 22 29 30
}
python -I tools/classic_ai/raids/response.py build/sim/raid-shipping-response $variants --exe $exe
python -I tools/classic_ai/raids/timing.py build/sim/raid-timing "$bank/51" "$suite/land/51-p3" --variants $variants --exe $exe
python -I tools/classic_ai/raids/fleets.py build/raid-pilot --exe $exe --variants $variants --seeds 2 5 7 --arms probe initial patrol fixes fleet
python -I tools/classic_ai/raids/fleets.py build/raid-fresh --exe $exe --variants $variants --seeds 3 4 6 8 9 --arms probe initial patrol fixes
```

To compare fleet recovery across two simulator builds, prepare the AI
variants once. Run the following commands from the same checkout for
each build, changing `$exe` and `$tag`. Each output includes both maps.

```powershell
$tag = "recovery"
python -I tools/classic_ai/raids/fleets.py "build/raid-$tag-original" --exe $exe --variants $variants --seeds 3 4 6 8 9 --arms fixes
python -I tools/classic_ai/raids/fleets.py "build/raid-$tag-additional" --exe $exe --variants $variants --seeds 10 11 12 13 --arms fixes
```

`probe` observes the original AI. `land` applies the mine and raid
changes. `initial` adds the fleet rally and routing fixes. `patrol`
adds destination checks and patrol progress. `fixes` also clears
the dock. `fleet` isolates the complete fleet changes on the original
land AI. All of these overlays are private to the benchmark.
