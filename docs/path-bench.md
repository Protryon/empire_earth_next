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

## Fleet, army and search screens

Run the campaigns sequentially from the repository root. Use a fresh output folder per build.

```powershell
python -I tools/path_screen.py --sweep build/rust/release/ee-sim.exe --jobs 3 --out build/screen
python -I tools/path_orders.py --exe build/rust/release/ee-sim.exe --out build/orders
python -I tools/path_screen_tests.py
```

The sweep runs 600 seconds on Small Islands and Continental for seeds 1 through 20
and 1,200 seconds on Planets Earth for seeds 1 through 10. It keeps the other games
when one fails and exits unsuccessfully after writing failures.csv. To combine
existing path_bench folders without replay, use
`python -I tools/path_screen.py build/path-after build/path-space --out build/combined`.
Use disjoint seed sets to avoid counting a match twice.

* summary.csv pools trips by domain using the definitions above. suspects.csv
  puts idle endings first, followed by other long stops. Look at remaining
  distance, goal changes and combat before diagnosing a navigation failure.
  hotspots.csv ranks units by repeated idle endings within each seed.
* fleet.csv ranks groups of sea or space units by inward turns, crossings,
  reversals and splits. events.csv has the timestamp and IDs for replay.
  Motion comparisons require stable goal handles, destinations, player and group.
  A reversal exceeds 120 degrees. An inward turn changes from moving away or
  sideways to moving toward a peer, closes over 0.2 tiles and ends within two
  tiles. Both require two consecutive displacements of at least 0.2 tiles.
  Compare counts per 1,000 moving samples as well as absolute counts.
  Convergence counts pairs entering a two-tile radius. Crossings are strict
  intersections of sampled segments and can occur at different instants.
  For pairs, estimated_gap is the minimum simultaneous center distance under
  linear interpolation over the sample. close_cross counts intersections
  where this estimate falls below 0.25 tiles. This threshold flags pairs for review. Curved motion can change the true gap.
  near_pairs counts pairs in the same group that both moved on unchanged
  orders and came within two tiles during the interval, once per pair per
  sample. close_cross_per_1000_pairs uses that count to adjust for traffic.
  A split lasts at least five seconds after a connected formation loses
  connectivity at a six-tile link distance with unchanged orders and members.
  split_close_goals counts the subset whose assigned destinations remain
  connected at that same distance. These are review signals. A detour around a planet can legitimately split a group.
* With EE_PATH_TRACE, sibling .search files record tile A* expansion calls on
  the physics thread, labeled by the next sample. searches.csv reports calls,
  steps, elapsed milliseconds and p95 microseconds, plus work in the last
  quarter of each game. A repeat is a fresh search by the same identified unit
  with unchanged start tile, end tile and bounded mode within two sampled
  seconds. Dynamic obstacles and search exclusions can change. Avoid treating
  all repeats as wasted work. Timings exclude trace writes and path setup.
  Prefer step counts across builds when machine load varies.

### Controlled player orders

The order runner uses seed 2, Space Age, an idle AI overlay and test-only spawns.
It scouts terrain on the same map before selecting unoccupied starting tiles.
It uses the same packet builder as the in-game box selection and sends a single
ground move. A drag selects up to 252 units in four packets of at most 63 IDs.
The first packet preserves the requested mode. Further packets add to a normal
selection, add with Shift, and toggle with Ctrl. Canceling the queued action
releases every packet. Run `--case maximum` to test all 252 units. This exercises message delivery and simulation without UI picking.
The bridge is a natural land crossing. The gate and base add palisades and
barracks. Units can choose another route. The space route goes around a planet.

Each .units file includes idle units and the order time. orders.csv counts an
assignment only when the unit appears with a location goal. Arrival requires a
sample within 1.5 tiles of its first assigned slot after the order. The denominator
includes every requested unit, even if selection or assignment failed.
Median progress uses start-to-slot distance divided by time from input to first
arrival. Inspect .results.csv for the start, slot and final position, and
.events.csv for fleet events. Use `--case forest` to isolate a scenario
or `--analyze` to reuse the saved files. The runner exits unsuccessfully if any
unit misses its assigned slot.

## Fifty-match screen and focused replays

The initial sweep completed 47 games. Small Islands 10, 12 and 17 hit Rust bounds
checks in crop rendering or foundation levelling. All three completed after
checking the foundation against the diamond boundary and sampling crop heights
on the outer edge. The following baseline pools those three replays with the
other 47 games. Navigation here is arrivals divided by arrivals plus idle endings.

| Domain | Arrived | Idle | Navigation | Median progress on arrivals (tiles/s) |
|---|---:|---:|---:|---:|
| Land | 5,088 | 269 | 94.98% | 0.538 |
| Sea | 1,012 | 53 | 95.02% | 0.506 |
| Space | 812 | 24 | 97.13% | 0.493 |

Small Islands 13 contributed 203 land idle endings, including 200 marine orders. The single
largest sea repeat was a Warrington on Small Islands 15 with 14 idle endings.
These are counts of orders and can include many attempts by a single unit.

### Fleet steering experiment

Replayed Small Islands 10, 12, 15 and 17, Continental 14 and Planets Earth 1
before and after allowing grouped hulls within 1.5 tiles of an intermediate
waypoint to advance if the rectangle to the following point is clear.
The experiment also expanded the land assignment radius for groups of at
least 50. The subsequent smaller-group adjustment is outside this comparison.

| Domain | Inward / 1,000 moving samples | Reversals / 1,000 | Crossings | Splits | Navigation |
|---|---:|---:|---:|---:|---:|
| Sea before | 14.65 | 40.82 | 4 | 5 | 87.77% |
| Sea after | 13.11 | 25.40 | 7 | 3 | 90.10% |
| Space before | 82.13 | 54.94 | 4 | 2 | 98.48% |
| Space after | 65.13 | 47.34 | 7 | 0 | 92.79% |

The number of orders changes as games diverge. Space has only one paired
seed here and idle endings rose from 2 to 8. Crossings also rose in both
domains. In the isolated 20-ship orders all units arrived in both builds.
Sea reversals fell from 55 to 50 and space reversals from 81 to 54.
The controlled forest run improved from 90 to 100 arrivals out of 100.

Across the six matches, search steps in the final quarter fell from 445,854
to 438,426. Total steps rose from 1,026,263 to 1,036,274. Repeated starts
rose from 2,212 to 3,476. Use Planets Earth 1 to investigate further.

### Smaller coastal groups

With the 12-tile replacement radius applied to smaller groups too, Small
Islands 13 went from 70 arrivals and 203 idle endings to 91 arrivals and
two idle endings. Both remaining misses were within 2.5 tiles. Seed 10
went from 156 arrivals and 39 idle endings to 168 arrivals and none.
These games diverge, and the number of tracked land trips fell from
473 to 189 on seed 13. The missing repeats do not each represent an arrival.

### Fleet replay set

Replay the high-traffic fleets and stranded ships with matching settings on
each build. Use fresh directories for the next run.

```powershell
$exe = "build/rust/release/ee-sim.exe"
python -I tools/path_bench.py --exe $exe --maps "Small Islands" --seconds 600 --seeds 15 12 17 --jobs 3 --out build/replay-sea
python -I tools/path_bench.py --exe $exe --maps "Planets Earth" --seconds 1200 --seeds 1 4 6 --lobby '183=#14' --lobby '181=#4' --jobs 3 --out build/replay-space
python -I tools/path_screen.py build/replay-sea build/replay-space --out build/replay-summary
```

These six seeds were selected for investigation. The rates characterize
these matches and can change when combat outcomes alter later orders.
The baseline includes the 252-unit selection and 12-tile land slot search.
On Small Islands seed 15, the Warrington and battleship starting near
the western map edge accounted for all 18 sea idle endings. In space, 32
of the 33 idle endings were about two tiles from the assigned berth.

The new approach checks the final leg to a berth for terrain and other
hulls. It also tries to extend clipped paths next to the map edge. Both
changes apply to grouped sea and space movement.

| Replay | Arrived | Idle | Navigation | Median progress (tiles/s) | Inward / 1,000 | Reversals / 1,000 | Close crossings / 1,000 | Splits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Sea before | 121 | 18 | 87.05% | 0.605 | 17.05 | 31.09 | 0.75 | 2 |
| Sea after | 124 | 19 | 86.71% | 0.585 | 14.94 | 30.99 | 0.49 | 4 |
| Space before | 302 | 33 | 90.15% | 0.663 | 60.94 | 55.77 | 0.65 | 2 |
| Space after | 443 | 9 | 98.01% | 0.706 | 55.71 | 46.03 | 1.24 | 0 |

Navigation counts arrivals divided by arrivals plus idle endings. Steering
rates use moving samples. A close crossing estimates a simultaneous center
gap below 0.25 tiles along intersecting sampled segments. It can flag
repeated crossings by the same pair and cannot confirm physical collisions.

Small Islands 15 still has 13 idle endings for unit 50331735 at (6,52)
and five for 50331752 at (1,57). The edge extension did not resolve this
case. Planets Earth 4 accounts for 12 of 18 close space crossings after
the change. Start with units 50331814 and 50331883 at 577.5, 607.25 and
833 seconds. The controlled 20-unit orders still have one close sea
crossing and two close space crossings despite all units arriving.

### Launch clearance and straight fleet movement

On Small Islands 15 the original two ships were inside pockets against
the edge. A placement probe on the live map found that the Warrington
at (6,52) had no legal cardinal path into the main channel. The diagonal
toward (7,51) would cut between a blocked tile and the map boundary.
The battleship at (1,57) could reach only (1,58) by cardinal movement.

Classic AI now checks four diagonal offsets of three tiles around candidate
shore sites. This estimates space at the map boundary without reading
unexplored terrain. The first port may still use a narrow site if there is
no alternative. For the first navy yard, the AI can reduce the usual spacing
from other docks to just over seven tiles when no regular site with room
remains. This prevents some bad launches. It cannot free units already
trapped in an existing save.

Both domains still check the rectangle to the next waypoint. On straight
runs of at least three points, space units may start aiming at the second
point from 2.5 tiles away. Turns and sea routes retain the 1.5-tile limit.
In the three Small Islands replays with the same revised dock placement,
extending sea lookahead gave 107 arrivals and 11 splits. The short limit
gave 145 arrivals and one split. Neither run had idle sea endings.

The same six games produced these results with the final settings. The
before rows use the previous berth and edge changes. Crossing rates here
use nearby moving pairs. Reversal rates use moving samples.

| Replay | Arrived | Idle | Navigation | Median progress (tiles/s) | Close crossings | Per 1,000 pairs | Reversals / 1,000 | Splits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Sea before | 124 | 19 | 86.71% | 0.585 | 4 | 3.82 | 30.99 | 4 |
| Sea after | 145 | 0 | 100.00% | 0.590 | 3 | 3.25 | 33.69 | 1 |
| Space before | 443 | 9 | 98.01% | 0.706 | 18 | 1.96 | 46.03 | 0 |
| Space after | 352 | 7 | 98.05% | 0.639 | 9 | 1.17 | 54.59 | 2 |

Small Islands 15 had 41 distinct ships with movement orders, up from 35.
Planets Earth 4 had four close crossings, down from twelve. All three
remaining splits had disconnected destinations. The eight isolated orders
had 743 arrivals from 743 units and still showed one close sea crossing
and two close space crossings. Games diverge after orders change, and
these seeds alone cannot establish an improvement on other maps.

### Thirty-match screen and oversized fleets

Run the six fleet replays above, then add eight seeds per map. Keep the
original replay folders separate for comparison. Large orders get 420
seconds each and use the same starting areas as the 20-ship orders.

```powershell
$exe = "build/rust/release/ee-sim.exe"
python -I tools/path_bench.py --exe $exe --maps "Small Islands" --seconds 600 --seeds 21 24 27 30 33 36 39 42 --jobs 3 --out build/wide-sea
python -I tools/path_bench.py --exe $exe --maps Continental --seconds 600 --seeds 22 25 28 31 34 37 40 43 --jobs 3 --out build/wide-land
python -I tools/path_bench.py --exe $exe --maps "Planets Earth" --seconds 900 --seeds 20 23 26 29 32 35 38 41 --lobby '183=#14' --lobby '181=#4' --jobs 3 --out build/wide-space
python -I tools/path_screen.py build/replay-sea build/replay-space build/wide-sea build/wide-land build/wide-space --out build/thirty
python -I tools/path_orders.py --exe $exe --stress --out build/fleet-stress
```

The stress command returns a nonzero status if anyone misses their slot.
The off_map column counts assigned tiles absent from the fixture grid and
duplicate_tiles counts assignments beyond the first on each tile. Inspect
the per-unit results alongside orders.csv. The assigned slot can
be far from the original click even when a unit reaches it.

In searches.csv, resumed steps are work on an existing search. Repeated
starts compare the same unit, search mode, start and goal within two
seconds. The busiest late route reports (unit, start x, start y, goal x,
goal y), combining both modes and all calls in the last quarter.
Compare expansion counts across builds. Timings include machine load and
only measure tile search expansion, excluding formation assignment.

#### Large formation behavior

The original deep formation placed 144 sea and 99 space destinations off
the map in the 252-unit cases. A nonqueued location move with more than
63 ships of one class and at least one off-map slot now tries a cardinal
flood from the click or a nearby usable tile. It reserves every other
tile on each axis. The new layout is installed only if the flood supplies
the whole roster. Each ship still goes through the normal terrain and
region adjustment. Large fleets can also exchange intersecting routes
between identical ships within a region when the longest trip does not
grow. Queued orders retain their original assignment behavior.

The first experiment also swapped assignments in small formations.
Over 30 seeds, space progress rose from 0.580 to 0.618 tiles/s but close
crossings rose from 18 to 25. Sea close crossings rose from 5 to 8.
The smaller moves keep the existing assignment order.

The original six matches had seven space idle endings. Six had one
waypoint left exactly two tiles from the berth, and one had exhausted
its route after 14 new requests. A direct shortcut near the coast can
include a blocked tile. The shared fleet steering now also checks a
two-leg approach through the midpoint, with clearance on both parts
and no reversal at the midpoint. The two original land misses on
Planets Earth 1 still had two waypoints left. Unit 33554612 had a
seven-second stop with collision activity. Unit 50332102 stopped near
two other moving units. The trace does not establish an AI cancellation.

| Controlled order | Arrived before (420 s) | Arrived after (420 s) | Close crossings before / after | A* steps before / after |
|---|---:|---:|---:|---:|
| Sea 100 | 75 | 84 | 75 / 105 | 116,306 / 124,821 |
| Sea 252 | 86 | 209 | 1,166 / 762 | 309,564 / 321,331 |
| Space 100 | 74 | 84 | 373 / 182 | 249,811 / 154,798 |
| Space 252 | 87 | 250 | 2,921 / 1,649 | 762,166 / 243,776 |

At 420 seconds, 627 of 704 assigned ships arrived, up from 322. No
fleet had duplicate or off-map tiles. Close crossings per 1,000 nearby
pairs fell from 9.73 to 7.55. The 100-ship sea case regressed from 3.69
to 5.04. Total A* steps fell from 1,437,847 to 844,726 and late steps
rose from 123,840 to 126,137. Distances changed substantially. For 252
sea units, median slot distance to the click fell from 120.03 tiles to
12.81. For 252 space units it fell from 46.31 to 22.58.

Repeat with `--stress --seconds 900` and a new output folder to inspect
late arrivals. Of the 77 misses at 420 seconds, 71 were still moving,
one was stationary and five had ended. The 900-second run had 96 and
238 sea arrivals and 100 and 252 space arrivals. All 18 remaining sea
misses ended idle with collision activity. Four were within three tiles.
The others were between eight and 32 tiles from their assigned slots.

#### Results across all 30 matches

The previous build already had the dock clearance and straight space
lookahead changes. Both builds used the same seed settings. AI games
diverge, so each row pools orders rather than tracking identical trips.
Navigation is arrivals divided by arrivals plus idle endings. Progress
is the median net approach speed of arrivals in tiles per game second.

| Domain | Arrived | Idle | Navigation | Progress | Reversals / 1,000 moving samples | Close crossings / 1,000 nearby pairs | Splits |
|---|---:|---:|---:|---:|---:|---:|---:|
| Land before | 3,323 | 41 | 98.78% | 0.544 | | | |
| Land after | 3,422 | 20 | 99.42% | 0.544 | | | |
| Sea before | 585 | 20 | 96.69% | 0.582 | 31.87 | 1.89 | 8 |
| Sea after | 541 | 24 | 95.75% | 0.574 | 34.58 | 2.23 | 13 |
| Space before | 811 | 15 | 98.18% | 0.580 | 59.66 | 1.23 | 8 |
| Space after | 819 | 16 | 98.08% | 0.600 | 58.00 | 0.93 | 8 |

The original six replays now have one land, one sea and six space idle
endings. The land stop for 33554612 persists. In the wider screen,
Continental 25 unit 50331787 accounts for nine sea idle endings. Small
Islands 33 units 50331738 and 50331759 account for seven more.

| A* work | Before | After |
|---|---:|---:|
| Calls | 392,578 | 400,050 |
| Steps | 6,335,825 | 6,360,178 |
| Repeat starts within two seconds | 24,582 | 25,265 |
| Steps in repeat starts | 193,407 | 155,588 |
| Steps in resumed calls | 2,825,934 | 2,796,292 |
| Last-quarter steps | 2,886,149 | 2,905,343 |

The most expensive late route was Planets Earth 4 unit 50331859 from
(36,27) to (36,29). Of 109,232 steps across 1,552 calls, 104,984 were in
resumed calls. There were 293 fresh starts. Look at the interval from
909.125 through 1196.125 seconds. The limited straight-line distance does
not imply the same cost as a clear two-tile move.

#### Fleet congestion and short searches at corners

Compare against `33d5d5b558` using the same 30 matches and 900-second
fleet orders above. The arrival radius and idle classification are unchanged.
When a ship's second detour cannot reach a distant waypoint, it can try
one closer join with the same exclusions before abandoning the order.
For sea and space, a replacement berth in a corner can move one tile
into open water or space if the new tile has at least three exits, is
free and passes the region check. A group location search ending at
a corner two or three tiles away gets at most 96 expansions per search.
Long moves and intermediate waypoints retain their usual budgets.

| 30 matches | Before | After |
|---|---:|---:|
| Sea arrivals / idle | 541 / 24 | 544 / 20 |
| Space arrivals / idle | 819 / 16 | 953 / 7 |
| Land arrivals / idle | 3,422 / 20 | 3,192 / 43 |
| Median progress in tiles/s, sea | 0.574 | 0.573 |
| Median progress in tiles/s, space | 0.600 | 0.651 |
| Median progress in tiles/s, land | 0.544 | 0.543 |
| A* steps | 6,360,178 | 4,937,444 |
| Resumed steps | 2,796,292 | 1,410,394 |
| Last-quarter steps | 2,905,343 | 2,336,396 |
| Steps in repeat starts within two seconds | 155,588 | 187,338 |

Planets Earth 4 fell from 206,460 to 76,581 late steps. The original
109,232-step route disappeared. The busiest late route across the new
runs took 12,115 steps on Planets Earth 1. AI orders diverge, so these
totals include changes in workload. Sea close crossings stayed at six
and space rose from 15 to 24 (0.93 to 1.20 per 1,000 nearby pairs).

Planets Earth 35 accounted for 30 land idles, up from two. Only one of
the 30 showed collision activity. Player 3 had 9, 4 and 15 land orders
end together at 744.625, 768.250 and 802.375 seconds respectively.
The trace does not establish why they stopped. All remain counted.

The largest observed sea group in these matches was ten. The 30-match
runs with compact and wider packing produced identical totals. Use the
controlled stress orders to measure fleets above 63. When repacking an
off-map sea formation, try three-tile spacing only if the entire roster
fits within 32 tiles on each axis from the flood origin. Otherwise keep
two-tile spacing. Unrestricted widening yielded only 223 arrivals in
the 252-ship case. Sorting compact rows by lateral position yielded 231.
Both experiments were discarded.

| Fleet | Arrived by 420 s before / after | Arrived by 900 s before / after | A* steps through 900 s before / after |
|---|---:|---:|---:|
| Sea 100 | 84 / 79 | 96 / 100 | 138,126 / 85,366 |
| Sea 252 | 209 / 207 | 238 / 239 | 397,116 / 396,343 |
| Space 100 | 84 / 84 | 100 / 100 | 156,546 / 156,546 |
| Space 252 | 250 / 251 | 252 / 252 | 245,913 / 242,457 |

All four fleets had unique on-map destinations. The 100-ship sea
order traded median progress (0.248 to 0.229 tiles/s) for four more
arrivals. Across the two sea fleets, close crossings stayed at 883.
All 13 remaining sea misses ended their orders, 11 more than eight
tiles from the assigned berth. The eight regular orders had 743 arrivals
out of 743 units.

#### Repeated fleet collisions and attacks between samples

Compare against `e5ef3468e3`. On a second failed detour, a grouped
ship or spaceship can use the existing cardinal search for a route to
its assigned berth up to 48 tiles away. It avoids occupied tiles with
collidable units, requires a complete path and rejects a repeat of the
current first waypoint. The local search uses the same 192-tile cutoff
as the edge fallback. Its work is outside the A* step counter.

To audit land idles, add `--ai-trace` to the Classic replay and keep
the resulting `.trace` beside the movement CSV. For example,

```powershell
python -I tools/path_bench.py --exe $exe --maps "Planets Earth" --seeds 35 --seconds 900 --lobby "183=#14" --lobby "181=#4" --ai-trace --out build/earth35-audit
```

The `path.attack` events list the members of immediate Lua attack
commands. The diagnostic `ai_attack_ms` records the last matching
command for the same player and unit after the last movement sample
and through the terminal sample. `idle_with_attack_order` counts those
matches among the idle endings. The count stays blank when roster
evidence is unavailable. Raw idle and navigation rates still
include every sampled idle. An attack order alone does not establish
whether the attack succeeded.

The Earth 35 movement CSV matched the earlier replay byte for byte.
All 15, 9 and 4 members of the three simultaneous batches had matching
attack commands. One more idle at 772.625 seconds matched an order at
772.125. The only unmatched land idle was unit 33554663 at 578.375
seconds. Its last waypoint was the exact destination (74.5, 67.3).
It waited near (74.5, 68.94), with six collision samples and three
one-step detour searches, and ended 1.747 tiles short.

#### Approach lanes and exhausted fleet routes

Large sea formations revisit intersecting assignments at most twice
after the first pass. Swaps can create a crossing in a pair already
visited. Keep each ship in the same region and never increase the
longer of the two straight-line distances. Applying the extra passes
to space fleets raised reversals from 5,791 to 7,289 in the stress
orders, so space retains one pass. Both domains can continue from a
reached last waypoint 17 to 48 tiles from the berth when no search is
pending and the cardinal search has a complete route.

| Controlled fleet | Arrivals by 420 s before / after | Arrivals by 900 s before / after | Close crossings before / after | A* steps before / after |
|---|---:|---:|---:|---:|
| Sea 100 | 79 / 84 | 100 / 100 | 108 / 93 | 85,366 / 78,401 |
| Sea 252 | 207 / 209 | 239 / 249 | 775 / 683 | 396,343 / 373,944 |
| Space 100 | 84 / 84 | 100 / 100 | 182 / 182 | 156,546 / 156,546 |
| Space 252 | 251 / 251 | 252 / 252 | 1,643 / 1,643 | 242,457 / 242,457 |

Sea close crossings fell from 6.59 to 6.13 per 1,000 nearby pairs.
Median goal progress went from 0.229 to 0.230 tiles/s for sea 100
and 0.248 to 0.232 for sea 252. Sea last-quarter A* steps rose from
651 to 3,523. The remaining sea misses all ended early. Unit 16777387
ended just outside the 1.5-tile radius. Units 16777352 and 16777402
stopped more than eight tiles short. All 704 slots were unique within
each order and on the map. All 743 regular controlled units arrived.

The 30 replays matched the baseline maps, seeds and game durations.
Sea navigation rose from 96.45% to 96.65% (549 arrivals, 19 idle).
Median progress rose from 0.573 to 0.574 tiles/s and close crossings
fell from six to five. Space remained at 99.27% and 0.651 tiles/s.
Land went from 98.67% to 98.71% (3,203 arrivals, 42 idle) at 0.543
tiles/s. Of the 42 land idles, 32 matched attack orders, including
three on Planets Earth 1. Across all domains, A* steps fell from
4,937,444 to 4,910,350. Steps in repeat starts rose from 187,338
to 187,780.

#### Finishing a clipped approach

Replayed the 252-ship sea order with a 900-second cap. The move starts
at 15.75 game seconds. `arrived_by_420s` preserves the standard stress
checkpoint in longer traces. `completion_s` is elapsed time from
dispatch until every unit has reached its own assigned berth. An
incomplete order leaves this field empty.

| Simulator | At 420 s | At 900 s | Median progress, tiles/s | A* steps | Last-quarter steps |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier release `a6bfc4cdcd` | 209 | 249 | 0.232 | 373,944 | 3,308 |
| Waypoint boundary fix through `a7e2526b8a` | 211 | 251 | 0.231 | 384,509 | 264 |
| Occupied berth fix `2733102251` | 211 | 252 | 0.231 | 393,666 | 192 |

The first fix lets a fleet member continue after physics finishes a
fallback just across a tile boundary. The second lets a distant ship
approach a free cardinal neighbour when another ship of the same owner
and movement domain occupies its berth. The original assignment and
1.5-tile arrival test stay in force. The last ship arrived 713.125
seconds after dispatch. The cost was 5.3% more total A* steps over
the earlier release. Close crossings went from 683 to 688 (6.37 to
6.41 per 1,000 nearby pairs) and reversals from 43.46 to 43.44 per
1,000 moving samples.

The other three stress orders retained 84/100 sea, 84/100 space and
251/252 space arrivals at 420 seconds. All 704 units arrived by the
900-second cutoff. No order had duplicate or off-map assignments.
Run `python -I tools/path_orders.py --stress --seconds 900 --exe <ee-sim>`
or use `--analyze --stress --out <folder>` to rescore a captured run.

#### Recovering a stopped ship

The [live fleet replays](Ai/CLASSIC_RAID_FIXES.md#recovering-a-stopped-fleet-member)
exposed two battleships repeatedly getting a failed path back to their
own tile. An early version also redirected a ship still moving
slowly (`mVelocity = 0.01875`). Only 250 of 252 ships finished the sea
stress order. Requiring zero velocity in `d0a0b78fca` kept the moving
ship on course and let both stopped battleships leave.

On the merged release, all 704 stress units arrived by 900 seconds
and all 743 regular units arrived by 360 seconds. Movement traces
matched `2733102251` byte for byte in all 12 cases. Search traces also
matched after excluding wall-clock timings. The 252-ship sea order
still took 713.125 seconds to finish after dispatch. The recovery
keeps the existing clearance and arrival radius.
