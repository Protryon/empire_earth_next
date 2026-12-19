# Seeded movement benchmark

Run the headless game from the repository root with the regular open data tree installed.
The following PowerShell commands use the release executable directly. On Linux or macOS omit the .exe suffix.

```powershell
cargo build --release -p ee_game --bin ee-sim
python -I tools/path_bench.py --exe build/rust/release/ee-sim.exe --out build/path-after --seeds 3 2 7 --maps "Small Islands" Continental --lobby '183=#10' --lobby '181=#4' --seconds 600 --jobs 3
python -I tools/path_bench.py --analyze --out build/path-after
python -I tools/path_bench.py --exe build/rust/release/ee-sim.exe --out build/path-space --seeds 3 2 7 --maps "Planets Earth" --lobby '183=Space Age' --lobby '181=#4' --seconds 600 --jobs 3
```

The Small Islands and Continental lobby overrides are also the benchmark defaults. They select Atomic Age - WW2 and Deathmatch resources to get ships into play quickly.
Use `--standard` for the game defaults or supply your own `--lobby` list to replace both overrides.
The game uses two Classic computer players on a Small map at Hard difficulty and an idle human.
Each worker uses an independent data stage under `build/sim/stage/path-bench-N`. Run one invocation
at a time in a checkout. Choose a fresh output directory for each build.
The --analyze command recomputes the tables from the raw traces without playing again.
The last command runs a separate Space Age cohort. Space rows appear only where space orders were observed.

## What counts

The driver samples the live world after communications ticks at least 250 game milliseconds apart. The recorded runs below sampled every 875 game milliseconds.
It reads each player's live land-only, sea-only and space-only units and follows the active location goal across
temporary formation waypoints. Combat pursuits, gathering and other non-location goals are outside
the measurement. Orders shorter than three tiles at first observation are excluded. Consecutive
orders to the same coordinates count as one trip. Very short-lived commands can fall between samples.

A trip arrives on its first sample within 1.5 tiles of the ordered position. This tolerance is fixed
across unit sizes. It measures proximity and does not require the unit to stop or face a particular way.
A trip that loses its location goal outside that radius is marked **ended**. This includes cancellations
and transitions into other actions. A changed target is **retargeted**, a missing, dead or contained
unit is **removed**, and an active trip at the time cap is **open**. The final position on an order change
is checked against the old target first. No single outcome proves a pathfinding defect.

- `completion_pct` divides arrivals by arrivals plus ended trips. Read it with the counts of excluded outcomes.
- `navigation_pct` divides arrivals by arrivals plus idle endings. Read this narrow proxy alongside
  `idle`, `idle_stopped_5s` and total stops. The latter idle count requires a stop of at least five seconds
  somewhere on the trip. An idle can follow a deliberate stop, and interrupted orders can also stall.
  With no arrivals or idle endings the percentage is blank.
- `attack_switches` counts short endings followed by an attack goal. `attack_pct` uses the same denominator
  as completion. It says nothing about whether the unit dealt damage.
- `repeat_attacks` counts a move ending in attack if the same unit's preceding measured move also ended
  in attack and the new move began within ten game seconds of that transition. The window covers two
  four-second militia cooldowns plus sampling slack. It is a diagnostic choice, independent of the AI.
  Intervening measured moves reset the count. Events between samples or below the trip threshold can be missed.
  `previous_attack_gap_ms` records the gap for consecutive switches, including gaps above ten seconds.
  `churn.csv` lists repeat candidates and `by_type.csv` groups trips by map, seed, domain, player and type.
- `observed_arrival_pct` divides arrivals by all sampled trips, including open and interrupted trips.
- `median_tiles_s` is the median sampled distance traveled per game second among arrivals.
- `median_progress_tiles_s` uses net reduction in distance to the target over those same seconds. A detour can
  reduce progress speed even when movement speed stays high.
- `all_progress_tiles_s` sums each trip's net approach to the target and divides by total observed unit-seconds,
  including interrupted and unfinished orders. A unit moving away from the target contributes negative progress.
- `ended_within_2s` counts orders ending short within two seconds. Use this to spot rapid cancellations.
- `longest_stop_s` measures how long a unit stayed within 0.25 tiles of an anchor before moving beyond it.
  The anchor resets on leaving that radius. `stopped_5s` counts trips with a stop of at least five seconds.
- `peak_wait_rate` is the largest positive increase in the collision timer divided by the game time
  between consecutive samples of a trip. Zero means no observed increase. A blank indicates insufficient
  samples. Timer resets can hide some increases. `wait_2x` counts trips with at least one interval
  at double speed or higher. Check for stacked contacts, terrain clipping or restored waits before
  attributing a high value to a particular cause.

## Investigating an outlier

Open `report.html` for an offline summary and plots of the longest stops. These show the sampled positions
and the target, with no terrain underlay. Each plot uses its own scale.

`summary.csv` contains per-map, per-seed and pooled domain counts and speeds. `allowed.csv` gives the same per-game measures restricted to permitted terrain. A blank rate or speed means
its denominator was zero. `trips.csv` contains one row per qualifying order with unit ID, unit type,
start time, coordinates, target, outcome and collision diagnostics. `request_growth` measures the rise in the sampled path request counter
after the first observation. `collision_samples` counts samples with nonzero collision state, including state 8
which may indicate arrival. `last_collision` and `last_waypoints` describe the last observed route before the order changed.
State 2 can follow a failed detour or a blocked waypoint. When just one waypoint remains
at the last sample, `last_waypoint_gap` measures its distance from the order and
`last_waypoint_offset` measures its distance from the final observed unit position.
`short_endpoint` flags units within the arrival radius of that waypoint when the waypoint
itself was outside the arrival radius of the order. The waypoint may have changed between samples. A subsequent sample can miss intermediate moves and commands. `terrain.csv` groups orders by the target terrain mask at first observation.
A `passable` value of 1 means the class or upgrade permits that terrain, 0 means it does not, and -1 means
unknown. Permission alone cannot establish connectivity or clearance. `screen.csv` lists long stops,
all idle endings, orders ending at least three tiles short, and trips traveling at least ten tiles and more than twice
the straight-line distance. Start with cases repeated across seeds or adjacent units.

`berths.csv` screens new location goal handles in sea and space formations, including short
moves. A row flags one ship ordered away from a tile assigned to a same-type teammate in the
same group when exchanging berths would reduce the longer straight-line tile distance.
A mutual exchange can flag both orders. `peer_on_route` means that the teammate was already
assigned to the departing ship's new tile in the previous sample. These are sampled positions, so the screen cannot
verify the exact start position, terrain, region or queued commands at assignment time.

`runs.json` maps each seed and map to the corresponding game report, log and raw CSV. A raw frame begins
with `@,game_ms`. Rows contain unit ID, x, y, goal handle, target x, target y, domain, player, type,
active group handle, collision state, path request count, velocity, target terrain ID and terrain permission. A terminal row contains ID, x, y
and ended or removed. Handles are local to one game. To collect a trace separately, set `EE_PATH_TRACE`
to an absolute output file for a single EE-SIM process. Normal runs leave tracing off.

Compare the same lobby, map, seeds, data, AI and time cap. AI decisions can diverge after a simulation
change, so compare per-seed counts and timings alongside pooled numbers. Treat small samples as leads.

## Initial six-game screen

The command above ran 600 game seconds each on Small Islands and Continental with seeds 2, 3 and 7.
The baseline includes the earlier fleet and waypoint changes on top of 7901a983cd. The second build
also keeps a detour's final point and uses the goal destination when the waypoint list is empty.
The terrain trace rerun reproduced all six second-build traces exactly on the original fields.

| Domain | Build | Trips | Arrived | Ended short | Retargeted | Completion | Median tiles/s | Net tiles/s, all trips | Stops of 5s or more |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Land | Before | 846 | 362 | 55 | 405 | 86.81% | 0.579 | 0.460 | 1 |
| Land | After | 1,222 | 336 | 92 | 739 | 78.50% | 0.577 | 0.469 | 0 |
| Sea | Before | 1,462 | 42 | 509 | 823 | 7.62% | 0.623 | 0.148 | 75 |
| Sea | After | 1,400 | 51 | 467 | 799 | 9.85% | 0.684 | 0.151 | 85 |

The change in order mix is large. Treat these as benchmark observations, not an isolated effect estimate.
Only 373 sea trips had a terrain-compatible destination. Of those, 51 arrived, 23 ended short,
280 retargeted and 19 remained open. Their completion was 68.92%, with net progress of 0.439 tiles/s.
The other sea targets included 1,022 forbidden and five unknown. Forbidden targets accounted for 79
of 85 long sea stops. Check how the AI chooses rally and coastal targets before changing the search budget.
Some orders may intentionally approach land. On permitted land terrain, 335 arrived and 75 ended short
for 81.71% completion and 0.469 tiles/s net progress.

### Cases to replay

- Small Islands seed 7, player 2, unit 33554500 at 359625 ms. A Warrington had a permitted water
  target at (97.5, 66.5), stopped for 42.875 s and retargeted with 7.43 tiles left.
- Continental seed 2, player 2, unit 33554613 at 519750 ms. A battleship traveled 30.87 tiles
  toward a forbidden target at (34.5, 61.5) and ended farther away after 22 additional path requests.
- Continental seed 3, player 2. Two waves of 20 Bazooka Infantry orders ended short near 519750
  and 585375 ms. None had a sampled collision state or a five-second stop. Inspect AI cancellation
  and combat transitions before attributing these endings to a blocker.

## Coastal formation correction

Repeated the six matches above with the same sampler and arrival tolerance. The baseline is the
previous After run in `build/path-metrics`. The new run is in `build/path-coast`. To reproduce it,
set the example command's output directory to a fresh path.

For group location orders, preserve terrain-compatible slots. When a slot is incompatible,
search up to 32 tile rings for ships or six for ground units. Prefer the closest tile center
by squared tile distance, breaking ties toward the unit. Check occupancy, reserve distinct tiles
and require the same water body or land mass when the origin region is known. If no candidate
qualifies, keep the original goal. This changes which orders are issued and can change later AI
decisions. The benchmark measures arrival at the issued slot, not at the original group center.

| Domain | Run | Orders | Arrived | Ended | Retargeted | Completion | Arrived / all | Median speed | All progress | Stops >= 5 s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Sea | Baseline | 1400 | 51 | 467 | 799 | 9.85% | 3.64% | 0.684 | 0.151 | 85 |
| Sea | Coastal | 925 | 151 | 67 | 637 | 69.27% | 16.32% | 0.603 | 0.287 | 30 |
| Land | Baseline | 1222 | 336 | 92 | 739 | 78.50% | 27.50% | 0.577 | 0.469 | 0 |
| Land | Coastal | 915 | 377 | 51 | 461 | 88.08% | 41.20% | 0.574 | 0.460 | 7 |

All 1,840 sampled orders had terrain-compatible endpoints. Sea completion and all-order progress
increased in every match. Sea completion is now close to the baseline subset with compatible
terrain (68.92%). Median travel speed among arrivals fell in both domains.

### Remaining cases

- Continental seed 2, player 2. Land completion fell from 83.21% to 70.91%. All seven long land
  stops had collision samples and goals near (26.5, 61.5). Unit 33554591 started at 424375 ms
  and needed 98.875 s to arrive, including a 40.25 s stop. Separately, 17 orders ended together
  at 546000 ms with zero collision samples. Check group cancellation before counting these as jams.
- Small Islands seed 7, player 2, unit 33554500 at 359625 ms. The earlier stall persists for
  42 s with eight additional requests and no collision samples. The target was already valid.
- Small Islands seed 3, player 2, unit 33554553 at 558250 ms. Investigate local avoidance near
  (74.5, 73.5). There were 21 collision samples and a 16.625 s stop before retargeting.

## Traffic and detours

The red ring on each flagged track marks the anchor of its longest stop of at least five seconds.
The `stop_*` columns in `trips.csv` and `screen.csv` identify that stop's start, location and the last
route sample during the stop. The waypoint is the immediate steering target. The order target may be
several turns away. A zero waypoint count means no steering target was available. A zero blocker
means no blocking unit was recorded. A nonzero blocker is a simulation handle local to that match.
Older traces still support stop locations, with missing route details left blank.

The original screening rules still apply. The comparisons use the same six matches and tolerance.
Each simulation makes its own decisions after movement diverges, so per-seed order counts and unit IDs
can change. Check arrivals across all orders alongside resolved completion and progress.

- Friendly ships and submarines on location orders use relative motion to pass or follow. The
  lateral step uses the existing terrain and corner checks. Stationary ships stay in place.
- Blocked waypoint attempts contribute to the rerouting timer. A momentary stop on a blocked
  active route keeps the accumulated wait. Repeated detours from the same tile retain failed
  approaches with a bounded history. A fresh route or a changed tile clears the history.
- Infantry can pass a friendly blocker while detouring. A location detour that fails to move
  the unit off its original tile retries after half the usual obstacle wait.
- A ship sliding against terrain receives the original reduced timer charge until 500 ms
  of collision time has accumulated. Further blocked steps count in full.

The final build is in `build/path-retry`. The baseline is `build/path-coast`. In the intermediate
`build/path-pass` run, completion was 90.07% on land and 78.92% at sea, with 11 long stops.
The final build retained the submarine and retry changes for fewer sustained stalls. The results
vary with the orders issued. They do not establish a speed gain for individual ship classes.

| Domain | Run | Orders | Arrived | Ended | Retargeted | Completion | Arrived / all | Median speed | All progress | Stops >= 5 s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Sea | Coastal | 925 | 151 | 67 | 637 | 69.27% | 16.32% | 0.603 | 0.287 | 30 |
| Sea | Retry | 971 | 141 | 38 | 721 | 78.77% | 14.52% | 0.599 | 0.296 | 1 |
| Land | Coastal | 915 | 377 | 51 | 461 | 88.08% | 41.20% | 0.574 | 0.460 | 7 |
| Land | Retry | 831 | 352 | 48 | 390 | 88.00% | 42.36% | 0.577 | 0.467 | 2 |

All 1,802 final orders passed the terrain check. Continental seed 2 land completion rose from
70.91% to 85.57%. Unit 33554591 arrived after 24.5 s with a 1.75 s longest stop. Small Islands
seed 7 unit 33554500 and seed 3 unit 33554553 were retargeted with longest stops of zero and
2.625 s respectively. Neither trip reached the original target before the new order.

Three final trips met the five-second stop threshold. See `screen.csv` for the exact coordinates.

| Map | Seed | Unit | Stop start (ms) | Duration (s) | Outcome |
|---|---:|---:|---:|---:|---|
| Continental | 2 | 33554468 | 570500 | 7 | Ended 5.49 tiles short after two more path requests |
| Small Islands | 3 | 33554525 | 467250 | 5.25 | Retargeted while following a detour away from the goal |
| Continental | 2 | 33554556 | 383250 | 5.25 | Arrived |

## What happened after a move ended

`endings.csv` groups orders that ended short by the first sampled follow-up activity. The
same summary appears in the HTML report. `trips.csv` includes the raw current and active
goal kinds, command, physics action and group handle in the `next_*` columns. The active goal
takes precedence, since temporary waypoints can sit in front of an attack. Idle requires both
goal slots empty and command 5000. Traces without follow-up data show Unknown.

The sample can miss intermediate transitions. An attack after a move is evidence of a change
of activity. It cannot identify the exact callback or prove why the previous command ended.
Idle can include a cancelled order or a reached fallback. A direct switch to different
location coordinates is still counted as retargeted. No follow-up activity is excluded from
the original completion denominator for ended trips.

Replaying the previous build with these fields enabled (`build/path-handoff`) reproduced
`build/path-retry/summary.csv` byte for byte. Of 48 land orders that ended short, 28 were
followed by attack, one by gathering and 19 by idle. Fifteen idle endings were under three
tiles from the target. All ten cases where the next sampled move returned to exactly the
same destination had an intervening attack (nine) or gather (one). All five repeats by
heavy mortar 33554555 on Continental seed 7 were followed by attack.

### Land placement and final approach

Regular formation location orders now check whether a land member can stand on the assigned
tile even when its terrain mask permits it. Impassable occupants trigger the existing local
slot search. A passable foundation leaves the original slot intact. Combat orders, gathering,
and the AI's choice of when to issue a different order are unchanged.

In the placement-only run (`build/path-slots`), a howitzer on Continental seed 3 repeatedly
retried the same final step from (60, 25) toward (61.8, 25.5). Its longest stop was 65.625 s.
For a repeated one-step land detour on a regular move, the unit now tries a clear approach
from the side while retaining the final waypoint. Both intermediate tiles must be unoccupied
and standable. An unavailable side, a diagonal step, or a longer route cannot trigger a
shortcut across an obstruction.

If both sides are closed, the repeated one-step route now follows normal failed-detour
handling. That prevents endless reinstalls. A unit may still go idle outside the arrival
radius. The howitzer's last order in the final run ended 1.631 tiles short after an 8.75 s
stop. The start time changed between runs, so these are two observations of the same
unit and destination rather than identical trajectories.

| Domain | Run | Arrived | Ended | Attack next | Idle next | Retargeted | Completion | Arrived / all | All progress |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Land | Handoff | 352 | 48 | 28 | 19 | 390 | 88.00% | 42.36% | 0.467 |
| Land | Final leg | 380 | 29 | 23 | 6 | 596 | 92.91% | 37.11% | 0.478 |
| Sea | Handoff | 141 | 38 | 23 | 13 | 721 | 78.77% | 14.52% | 0.296 |
| Sea | Final leg | 155 | 42 | 30 | 10 | 697 | 78.68% | 15.96% | 0.305 |

See `build/path-final-leg/report.html` and `endings.csv`. Land arrivals increased but the
fraction across all orders fell as retargeting increased. The AI and arrival tolerance were
unchanged. The six land orders followed by idle remain useful replay cases. The sample does
not identify whether an outside command cancelled any of these.

| Map | Seed | Unit | Start (ms) | Tiles left | Longest stop (s) |
|---|---:|---:|---:|---:|---:|
| Continental | 3 | 50331727 | 511875 | 1.631 | 8.75 |
| Small Islands | 2 | 33554548 | 517125 | 4.742 | 0.875 |
| Small Islands | 2 | 33554543 | 517125 | 4.971 | 0.875 |
| Continental | 2 | 50331808 | 464625 | 1.707 | 8.75 |
| Continental | 2 | 33554612 | 552125 | 5.801 | 0.875 |
| Continental | 2 | 33554481 | 550375 | 2.283 | 4.375 |

### Replay of the six idle endings

A temporary diagnostic build recorded movement triggers, route delivery, failed detours,
collision state and nearby tile occupancy. Replaying seeds 3 and 2 on both maps produced
byte-identical per-frame movement CSVs to the final-leg build. The events below use simulation
time in milliseconds. They occur between the benchmark's 875 ms samples. The diagnostic code
was removed after capture. The local raw event logs are in `build/path-watch/run-1.log`
(Continental 3), `run-2.log` (Small Islands 2) and `run-3.log` (Continental 2).

| Unit | Evidence before idle |
|---|---|
| 33554548 | The last route ended at (70.5, 92.5) for slot (73.5, 89.5). Collision state 8 preceded waypoint arrival at 539000. The queue then ran out of waypoints. |
| 33554543 | Same group and route endpoint for slot (74.5, 90.5). Collision state 8 preceded waypoint arrival at 541125. Neither infantryman issued a detour. |
| 50331727 | Howitzer retried the adjacent goal at 537000. Neither side offered a clear approach. Detours failed at 538937 and 542187. The second failure issued idle. |
| 50331808 | Anti-tank gun retried the adjacent goal at 488375. Detours failed at 490187 and 493500 with no clear side approach. The second failure issued idle. |
| 33554481 | Infantry in the congested approach to (25.875, 61.5) failed two bounded detours at 575500 and 578875. Three waypoints remained when it switched to idle. |
| 33554612 | Tank had five waypoints when obstacle recovery failed at 573312. The goal cleared in the same tick before idle. The trace did not identify who cleared it. |

There was no observed switch to an attack or gather goal in these six endings. The Small Islands
slots were individually standable when the route was published, but the path stopped on the
near side of a line of obstructed tiles. A local placement check alone cannot prove connectivity.
The two gun destinations were in crowded corridors. The repeat-failure limit stopped the retries
without reaching the requested positions. These outcomes remain incomplete in the benchmark.

## Formation slots and ship recovery

Land formations now check for disconnected pockets and clusters of stationary units. A bounded
search that runs out of budget leaves an otherwise valid slot alone. Both ship models check
terrain and region when assigning berths. After a diagonal collision their bounded search can
still use a cardinal exit, while retaining the actual blocker. Spacecraft now use the same
friendly passing and following logic and the same initial wall-slide allowance as surface ships.

The movement tests run both models through a convoy in both update orders, parallel and tight turns,
a stopped teammate, head-on passing, and prolonged clipping. Before the changes five of the
expanded tests failed on spacecraft, including a head-on overlap at tick 119.

The same six ten-minute games on Small Islands and Continental produced these pooled results.
Progress is the net approach rate across all orders in tiles per game second.

| Build | Domain | Arrived / resolved | Completion | Idle after ending short | Stops >=5s | Progress |
|---|---|---:|---:|---:|---:|---:|
| path-final-leg | Land | 380 / 409 | 92.91% | 6 | 2 | 0.478 |
| path-steady | Land | 388 / 433 | 89.61% | 2 | 1 | 0.479 |
| path-ship | Land | 427 / 458 | 93.23% | 3 | 1 | 0.476 |
| path-final-leg | Sea | 155 / 197 | 78.68% | 10 | 1 | 0.305 |
| path-steady | Sea | 113 / 149 | 75.84% | 13 | 0 | 0.287 |
| path-ship | Sea | 134 / 161 | 83.23% | 5 | 0 | 0.293 |

The intermediate build includes the land slot change. AI decisions diverge with movement, so
these are whole-match comparisons. The final build recorded 667 retargets among 899 sea orders.
Arrivals across all sea orders fell from 15.96% to 14.91%. The longest sea stop fell from
6.125 to 3.5 seconds. Twenty of 27 sea endings switched to attack, one to gather and one to
another activity. Four of the five idle endings had a last sampled collision state of 2.
Small Islands 3 accounts for three, including two on unit 50331739. The remaining idle endings
were on Small Islands 7 and Continental 2. All three land idle endings were on Continental 2.

Planets Earth seeds 3, 2 and 7 produced no qualifying spacecraft location orders in either
the 600-second or 1500-second run with Space Age and Deathmatch settings. Both used the
simulator's default AI cheats (all). A missing space row means no sample. The spacecraft
movement results above come from the simulation tests. Live fleet completion remains unmeasured.

## Friendly passing and the collision timer

All four sea orders that ended idle with collision state 2 in path-ship showed the collision
timer growing by 1.75 to 3.1875 seconds in an 875 ms interval. Each friendly pass charged one
tick per neighbor and the resulting push charged another. Surface ships and spacecraft now
charge the combined push once, even when terrain rejects it. Terrain clipping during forward
movement and restored waits can still raise the timer separately.

The first comparison repeats seeds 3, 2 and 7. The second uses seeds 4, 5 and 6 with the
same maps and lobby settings. Each row covers six matches. The idle column includes every
short ending followed by idle. The detour column is the subset last sampled in state 2.

| Sea cohort | Orders | Arrived / resolved | Completion | Idle | Detour | Wait >=2x | Stops >=5s | Progress |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| path-ship | 899 | 134 / 161 | 83.23% | 5 | 4 | 308 | 0 | 0.293 |
| path-clock | 903 | 137 / 151 | 90.73% | 1 | 0 | 19 | 0 | 0.269 |
| path-ship-extra | 879 | 126 / 181 | 69.61% | 5 | 0 | 180 | 0 | 0.332 |
| path-clock-extra | 866 | 132 / 191 | 69.11% | 5 | 1 | 10 | 2 | 0.362 |

Across all twelve matches sea completion rose from 76.02% to 78.65%. All-order arrival
rose from 14.62% to 15.21% and net approach from 0.312 to 0.314 tiles per second.
The new idle after a failed detour was unit 50331776 on Continental 4 at 467250 ms.
It stayed near x=89 through two approaches, with 23 waypoints left in its last sample.
Both 5.25-second sea stops on Small Islands 5 and 6 involved orders that later retargeted.
Land completion fell from 90.75% to 85.90% as attack transitions increased from 66 to 102.
Land idle endings fell from seven to five. These are different match trajectories.

## Continental 4 investigation

The path-clock-extra trace caught ship 50331776 at (89, 77) at 456750 ms, ordered to
(71, 80) as teammate 50331752 was sent to (89, 77). The same pair repeated this at
477750 ms. The longer straight-line distance between tiles was 18.25, compared with
12.37 if the first ship held its berth.

A diagnostic replay of the first order recorded successful detours at 459625 and
462687 ms. By 465812 ms, the bounded search excluded (88, 78), (89, 78) and (90, 78)
after trying each approach. The ship was still on (89, 77) and the search to (85, 82)
returned no path. A new search targeted (89, 77) at 466562 ms before another detour
failure could issue idle. At 467250 ms the teammate had the long trip and the first
ship was idle. The sampled idle remains in the benchmark.

The first trial preserved an occupied berth whenever the longer trip became shorter for
identical ships in the same region. It reduced flagged assignments from 52 to 5 but dropped
pooled sea completion from 78.65% to 74.31%. The retained rule also requires a live location
order sending the teammate to the proposed destination already. It skips queued orders,
checks both berths for passability and applies to water and space fleets.

| Twelve matches | Flagged assignments | Peer already on route | Sea arrivals / resolved | Sea idle endings | Idle with state 2 | Progress |
|---|---:|---:|---:|---:|---:|---:|
| path-clock and path-clock-extra | 52 | 11 | 269 / 342 | 6 | 1 | 0.314 |
| path-keep and path-keep-extra | 41 | 0 | 267 / 339 | 6 | 0 | 0.314 |

The retained rule produced 78.76% resolved completion and 15.32% observed arrival across
1743 sea orders. Median speed on arrivals fell from 0.624 to 0.616 tiles per second.
On Continental 4 both repeated orders kept 50331776 at its berth. Unit 50331752 kept
its destination until a retarget at 530250 ms with 6.685 tiles left. At the time cap its
latest order was still open. The change eliminated those reversals without demonstrating
an arrival for the longer trip. The six remaining sea idle endings include a new case
on Small Islands 3. None had a last sampled collision state of 2.

## Six sea idle endings after berth preservation

A diagnostic replay of the path-keep matches logged movement commands, current goals,
path publication and waypoint removal inside the simulation. The timestamps below are
game milliseconds. The 875 ms sample interval can hide a combat or move order entirely.

| Match | Unit | Evidence |
|---|---|---|
| Continental 4 | 33554503 and 33554536 | Both entered InitialAttackState at 417062 and dropped their paths in FaceEnemyUnit at 417125, with 14 and 11 waypoints left. |
| Small Islands 7 | 50331732 | A new formation assigned (50.5, 68.5) at 494562, replacing (54.5, 68.5). The ship consumed the new waypoint at 494750. |
| Small Islands 3 | 50331731 | The ship reached (35.5, 68.5) at 579687 with no further waypoints to (44.5, 58.5). The intervening stretch of water was open in the placement trace. |
| Continental 5 | 50331798 | The submarine reached (26.5, 70.5) at 452062 for a slot at (28.5, 65.5). Two rows of blocked tiles separated them in the local trace. |
| Continental 5 | 50331798 | At 580562 the same submarine exhausted its route at (26.5, 44.5) for (28.5, 46.5), across a blocked row. |

The first three units received replacement orders. The other three trips met the short
endpoint screen. The original six remain counted as ended in their baseline reports.

### Replay after checking the final leg and berth access

Sea and space ships with an explicit location order can continue from their last
waypoint over a clear line of up to 16 tiles per axis. Both sides of each diagonal
must be clear. Automatic legs, pending routes and corrections within two tiles are
excluded. Formation placement checks actual passability around a coastal pocket.
It preserves the berth if a ship can approach within one tile, including diagonally.

| Twelve matches | Sea arrivals / resolved | Completion | Arrival / all orders | Idle | Idle at short endpoint | Median tiles/s | Net tiles/s | Stops of 5 s or more |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| path-keep and path-keep-extra | 267 / 339 | 78.76% | 15.32% | 6 | 3 | 0.616 | 0.314 | 2 |
| path-harbor and path-harbor-extra | 269 / 333 | 80.78% | 15.49% | 3 | 0 | 0.616 | 0.317 | 2 |

The three remaining idle endings match the two combat switches and the formation
change above. On Small Islands 3 the ship continued until retargeted with 10.07 tiles
left, so that order still did not count as an arrival. On Continental 5 the submarine
received (26.5, 70.5) at 422625 ms and arrived within 1.204 tiles. Later orders diverged
from baseline. The two original idle endings disappeared. These runs contained no
spacecraft moves, so the space checks are covered by simulation tests only.

### Land follow-up on Continental 5

Pooled land completion fell from 659/769 (85.70%) to 662/781 (84.76%). All changes in
land arrival and ending counts came from Continental 5, where the match generated
127 land orders instead of 83. Land stops of five seconds or more rose from 1 to 11.
In path-harbor-extra/run-3.csv, two type 18 anti-tank guns stall near (60.1, 23.5)
when heading west toward (59.5, 23.5). Unit 50331854 first stalls on the order at
504000 ms and ends nine orders in Idle with collision state 2. Unit 50331890 ends
one order the same way at 586250 ms. The samples show no blocker handle during
the stops. Investigate tile entry and detour retries here before attributing the
stops to AI changes.

## Continental 5 detour and live space fleets

Both versions of the Classic AI reproduced the jam on Rust commit `21a2e4262e`.
With (59, 23) excluded, the search from (60, 23) returned an empty route to
the eighth waypoint (52, 23) on every attempt. Land units now make one more
bounded search to the waypoint just beyond the blocked step when the distant
search returns nothing. The exclusions stay in force and the original tail is
preserved. The replay found a route south around the obstruction to (58, 23).

The comparison uses the new AI for both sides. Rerun the two six-match cohorts
above with the same lobby settings. The change in AI timing makes the earlier
path-harbor runs unsuitable as a pooled baseline.

| Twelve matches | Arrivals / resolved | Completion | Arrival / all | Median tiles/s | Net tiles/s | Idle | Stops >= 5 s |
|---|---:|---:|---:|---:|---:|---:|---:|
| Land, path-dock and path-dock-extra | 662 / 794 | 83.38% | 33.37% | 0.577 | 0.465 | 11 | 11 |
| Land, path-join and path-join-extra | 661 / 785 | 84.20% | 34.02% | 0.578 | 0.467 | 1 | 0 |
| Sea, path-dock and path-dock-extra | 266 / 330 | 80.61% | 15.34% | 0.618 | 0.317 | 3 | 2 |
| Sea, path-join and path-join-extra | 267 / 335 | 79.70% | 15.34% | 0.620 | 0.315 | 3 | 2 |

Continental 5 land completion rose from 71/83 to 70/73. The ten idle endings
disappeared. The two guns leaving (60, 23) at 504000 and 585375 ms arrived
within 1.364 and 1.445 tiles of their goals. Unit IDs and orders changed as the
match diverged. Sea orders ending in attack on that seed rose from four to eight.

### Space Age deathmatch

```powershell
python -I tools/path_bench.py --exe build/rust/release/ee-sim.exe --out build/path-join-space --seeds 2 5 7 --maps "Planets Earth" --lobby '183=#14' --lobby '181=#4' --seconds 1200 --jobs 3
```

The dock and carrier update produced live space orders in all three seeds.
The before and after cohorts are path-dock-space and path-join-space.

| Domain | Arrivals / resolved | Completion | Arrival / all | Median tiles/s | Idle | Stops >= 5 s |
|---|---:|---:|---:|---:|---:|---:|
| Space before | 225 / 311 | 72.35% | 11.91% | 0.729 | 16 | 2 |
| Space after | 305 / 382 | 79.84% | 14.31% | 0.758 | 16 | 1 |
| Land before | 940 / 2083 | 45.13% | 21.26% | 0.659 | 9 | 11 |
| Land after | 860 / 2131 | 40.36% | 20.24% | 0.655 | 16 | 8 |

The rejoin change is land-only. The simulated battles diverged, so the spacecraft
increase cannot be attributed to a change in their steering. Of 2131 spacecraft
orders, 1749 were retargeted. All 16 idle endings were under three tiles from the
goal, including 13 whose last waypoint was exactly two tiles short.

Land orders switching to attack rose from 1131 to 1252. Three land stops ended
in Idle with collision state 2 near y=50, at x=42.50, 34.41 and 38.27. Track those
separately from the Continental choke point.

## Planets Earth collision recovery and two-tile ship approaches

The diagnostic replay on seed 7 showed the same failure twice for each land route.
After excluding the blocked first step, the local search returned no path to either
the distant join or the second waypoint. The three units had five, three and four
waypoints left. The first search keeps its 50 expansion limit. A multi-step land
route in failed collision state 2 now gets a 256 limit on retry, with the same
exclusions. The existing search uses the limit for its map window as well.
The single-leg recovery and collision response are unchanged.

Ships now check heading before finishing a two-tile gap to a location goal. At
least one tile of that displacement must point forward. This admits a diagonal
approach and excludes sideways or backward corrections. Sea and space share
the check, including the existing terrain, corner and pending-route guards.

| Planets Earth, seeds 2, 5, 7 | Resolved arrivals | Arrival / all | Median tiles/s | Net tiles/s | Idle | Idle after 5 s stop | Idle at short endpoint |
|---|---:|---:|---:|---:|---:|---:|---:|
| Land before | 860 / 2131 (40.36%) | 20.24% | 0.655 | 0.491 | 16 | 3 | 0 |
| Land after | 815 / 2351 (34.67%) | 18.97% | 0.658 | 0.493 | 2 | 0 | 0 |
| Space before | 305 / 382 (79.84%) | 14.31% | 0.758 | 0.457 | 16 | 0 | 13 |
| Space after | 272 / 331 (82.18%) | 13.86% | 0.756 | 0.418 | 6 | 0 | 3 |

Compare path-join-space with path-angle-space. The three long land idle endings
on seed 7 disappeared. No remaining land idle ended with sampled collision state 2.
Five-second stops across all land outcomes increased from 8 to 10. Land orders
switching to attack rose from 1252 to 1531. Both cohorts include those switches
as ended. The match histories diverged, so these counts measure the resulting
games and cannot establish a one-to-one outcome for every original order.

The remaining three sampled short space endpoints were at (23.5, 43.5) on seed 5
and (81.5, 28.5) and (23.5, 43.5) on seed 7. All six spacecraft idle endings were
within three tiles. Long spacecraft stops fell from one to zero. Potential berth
swaps rose from 57 to 96, with four peers already en route in each cohort.
The separate 12 Small Islands and Continental matches (path-angle and
path-angle-extra) retained the previous completion, speed, stall and idle counts.

Two alternatives were discarded. Changing how friendly units pass after a failed
search increased long land stops to 25 in path-ahead-space. Starting a diagonal
one waypoint early reduced short spacecraft idles to two in path-bend-space,
but one long land idle returned and spacecraft completion fell to 62.41%.


## Citizen orders on Planets Earth

Comparing path-join-space and path-forward-space across seeds 2, 5 and 7, land
completion fell from 40.36% to 34.67%. Navigation rose from 98.17% to 99.76%.
Attack switches went from 1252 to 1531, including 41 to 304 for citizen types
32 and 480. Repeat switches went from 378 to 640, including 0 to 143 for citizens.
The other 119 additional repeats were on non-citizens, mostly on seed 5.

For the seed 7 diagnostic replay, an isolated copy of data/ai logged unit IDs
at militia.lua's attack, retreat, danger-zone and herd evacuation calls. The
1200-second movement trace in path-militia matched path-forward-space/run-2.csv
byte for byte. Match the unit ID to each Lua order in the 875 ms preceding the
first movement or attack sample. The local citizen-decisions.csv records the matches.

All 301 switches by player 2's 55 affected citizens matched militia attacks.
285 moves matched militia retreat, 14 matched danger-zone evacuation and two
had no matching move in the window. None stalled for five seconds. From 920 s
onward, player 2 made 46 militia decisions. The response changed 18 times,
16 within five seconds of the prior decision. Decisions can concern different
victims. Citizen 33554983 individually switched from movement to attack ten times.

| Game time (s) | Response | Citizens | Raiders | Estimated strength ratio |
|---:|---|---:|---:|---:|
| 984.875 | Retreat | 40 | 15 | 0.58 |
| 989.375 | Fight | 40 | 14 | 2.52 |
| 993.875 | Retreat | 38 | 14 | 1.30 |
| 997.875 | Fight | 38 | 15 | 2.01 |

Classic reevaluates on a citizen hit after a four-second cooldown. It uses the
same 1.5 strength threshold in both directions. The local victim and defenders
can change between calls. The 20-second army protection applies to soldiers.
The replay establishes repeated reversals, but does not establish that ignoring
a fresh attack would save more citizens. Compare worker deaths, time gathering
and damage dealt before changing this behavior. No AI rules changed in this run.

## Militia retreat and recall benchmark

Classic now tracks each citizen's last militia retreat or danger-zone evacuation.
A fresh threat can still trigger a retreat. For eight game seconds an evacuee
cannot be sent back to fight by the militia. From eight through just under twelve
seconds, recall requires a full local strength ratio of at least 2.25. At twelve
seconds the normal 1.5 threshold applies. The AI checks the available force again
without protected citizens before attacking. If the full force could fight but
the available force cannot, the current orders continue without resetting the timer.

Run each build in a separate output directory. The baseline and candidate must
use the same executable, map, seeds, lobby, AI scripts apart from the militia
change, and game duration. In these trials the game read the baseline AI from
an isolated scripts directory through EE_AI_SCRIPTS.

```powershell
python -I tools/path_bench.py --exe build/rust/release/ee-sim.exe --out build/mil-final --seeds 7 2 5 3 4 6 --maps "Planets Earth" --lobby '183=#14' --lobby '181=#4' --seconds 1200 --jobs 3 --ai-trace
python -I tools/path_bench.py --exe build/rust/release/ee-sim.exe --out build/mil-continent-new --seeds 2 5 7 --maps Continental --lobby '183=#14' --lobby '181=#4' --seconds 1200 --jobs 3 --ai-trace
python -I tools/classic_ai/militia.py build/mil-final build/mil-continent-new
python -I tools/classic_ai/militia_tests.py
python -I tools/path_bench_tests.py
lua tools/classic_ai/militia_tests.lua
```

Each directory gets a militia.csv with one row per AI seat and seed.
Citizen switches use types 32 and 480 and the same trip and repeat rules as
the movement report. A rapid reversal is a switch between consecutive militia
decisions involving citizens for one player within five seconds. The participants
can differ. Deaths and resource receipts sum the AI's interval counters through
the last sample. Gathering time estimates worker-seconds by averaging consecutive
gathering counts over the time between samples (usually 30 seconds). Damage
includes all traced hits on the opposing AI, including hits by military units.
Both players use the same policy in each match. These are paired simulations,
not head-to-head win rates.

A threshold-only trial in mil-recall raised rapid reversals from 16 to 23 on
Planets Earth seed 7. The retained policy also enforces an eight-second withdrawal.
The affected player went from 143 repeated citizen attack switches to one.
Citizen 33555017 received a retreat at 976625 ms and a fight order at 989875 ms.
The latter counted as a repeat because of the gap before the move, even though
the retreat itself lasted 13.25 seconds.

### Paired results

The 18 simulations covered nine pairs of 20-minute Space Age deathmatches.
Planets Earth used seeds 2 through 7 and Continental used 2, 5 and 7. The
baseline directories are mil-base and mil-continent-old. The retained runs
are mil-final and mil-continent-new. The six final planet movement traces
matched the instrumented mil-hold trial byte for byte.

| Both AI seats, all nine matches per version | Original | Retained |
|---|---:|---:|
| Repeated citizen moves ending in attack | 143 | 1 |
| Citizen moves ending in attack | 313 | 98 |
| Rapid militia decision reversals | 17 | 5 |
| Citizen deaths recorded | 206 | 204 |
| Citizens alive at time cap | 966 | 968 |
| Estimated gathering worker-seconds | 204825 | 204615 |
| Resource receipts | 161354 | 161244 |
| Damage against opposing AI | 2080333 | 2079191 |

The movement traces changed only on Planets Earth 7 and Continental 5.
All original repeats were on Planets Earth 7, where player 2 ended with four
citizens instead of two. This is strong evidence for less order churn in that
raid, with little evidence about survival or combat performance more generally.
Across the six planet maps, land completion rose from 36.35% to 39.17% and
navigation from 99.34% to 99.37%. Continental land completion rose from
45.75% to 45.95% and navigation remained at 99.45%. Neither version had a
land idle following a five-second stop in these matches.
