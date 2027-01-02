# Paying for jobs on Islands

The Bronze island town used to keep hiring toward a population
share after its own mines and farms were full. In one replay the
extra workers kept cutting on a hostile shore. In others they had
no orders. This change addresses the missing check on demand.
Military results vary sharply by map.

## What changed

* In standard Classic openings with the normal land economy,
  from Bronze the island town counts resource slots, fields,
  nearby hunting and wood jobs. Keep room for twelve builders
  and replacements. Count existing boats separately and cap the
  combined target by the worker share. The town can keep the jobs
  it has at a distant mine without assuming every island can be
  staffed on foot.
* Trim surplus **unpaid** citizen requests. Finish paid orders.
  The switch applies to hiring and the worker ceiling. It leaves
  the island opening, land claims, army selection and mainland
  scouting policy alone.
* On a mineral trip, take at most the unfilled places at that
  patch. Check again when unloading. Spare workers can build,
  gather elsewhere or take a later job. A worker who cannot walk
  home no longer receives an idle exploration order. This applies
  on standard Islands, including before Bronze. Deathmatch and
  planets retain their existing behavior.

The job change is `987c51de75`, the ferry and scouting changes
are `2a7e5aebae`. Their joint revision is `f3607cc6cd`.
Results below isolate the parts. All runs used normal prices and
the same simulator, Prehistoric start and Classic opponents with
map knowledge and garrison filling enabled. Times are game minutes.

## Hiring in a single seat

For each two-player map, compare the original mirror to two games
where only one player changes. Keep the civilizations in their
original seats. Controls use the [first wave](CLASSIC_ISLAND_CROSSINGS.md)
policy at `82ca71afd1`. These are nine maps, **not** 18 independent
seeds. Average the two changed-seat differences within a map before
taking medians. Earlier maps 67003, 67011, 67012 and 67014 run
145–152 minutes. Keep the known ferry problem 67004 separate.
The four later maps 67021–24 run 205 minutes. This tests play at
matched times. It does not measure wins.

| End of each game | Previous total | Jobs total | Mean change per seat | Median across maps | Maps up / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Land workers | 4,435 | 2,549 | −104.8 | −108 | 0 / 9 |
| Idle workers including boats | 2,071 | 350 | −95.6 | −111.5 | 0 / 9 |
| Iron and gold delivered | 593,265 | 598,424 | +287 | +65 | 5 / 4 |
| Citizen spending | 308,780 | 198,580 | −6,122 | −5,475 | 0 / 9 |
| All other spending | 1,551,725 | 1,575,437 | +1,317 | +131.5 | 5 / 4 |
| Soldier category within that | 465,333 | 507,696 | +2,354 | +1,532.5 | 7 / 2 |
| Army including ships | 2,799 | 2,815 | +0.9 | +4 | 5 / 4 |
| Current HP × attack | 56,766,465 | 51,819,393 | −274,837 | +539,368 | 6 / 3 |
| Priced combat losses | 202,000 | 219,320 | +962 | +530 | 5 / 4 |
| Land workers killed | 748 | 453 | −16.4 | 0 | 4 / 4 |

There were 2,014 versus 1,994 active gather goals including boats.
Gold and iron jobs together stayed at 621. The lower gross income
deserves checking. Food collected fell 202,320, ending food fell
91,924 and citizen purchases fell 110,200. That leaves a difference
of **−196** in food after subtracting those two uses. Wood collected
fell 204,754 but stored wood fell 211,019. Net wood use rose 6,265.
This is stock accounting. It cannot show whether the purchases
were good. Across the same 18 seats the metal difference averaged
−31 at 90 minutes and +17 at 120.

### Why a smaller army can still be a real problem

The four longer maps alone ended down 210 military units, 4,202
metal, and 15.46 million HP × attack. Soldier purchases rose 14,423
and priced losses rose 26,010. One town in 67021 accounts for 310
of the pooled 295 fewer citizen deaths. The next test needs to
follow the assaults themselves.

In 67022 seat 2 the army fell from 253 to 82. Soldier spending
fell 5,435. We can account for 110 extra priced combat deaths,
including 27 extra ships and 83 extra non-ships at least 30 tiles
from home. Guard tower kills rose from 34 to 67. Three landings
delivered 62 troops in the control. The new run made ten landings
with 115 troops. **All 97** passengers with five minutes of
follow-up died, with 17 unit and one building kill. Previously 32
of 62 died, with 37 unit and seven building kills. Neither force
landed ranged siege. This is one matched example. Once the orders diverge the
rest of the battle can change.

Across all changed seats main landings went from 28 to 29.
At five minutes 73 of 379 followed troops were alive before,
88 of 346 after. Their unit kills fell from 137 to 96 and
building kills from 24 to 20. Keep raid traffic separate.

[Setups](results/classic_pace_island_hiring_paired.csv) ·
[Civilizations and ages](results/classic_pace_island_hiring_civs.csv) ·
[Replay prefixes](results/classic_pace_island_hiring_check.csv) ·
[Seats](results/classic_pace_island_hiring_seats.csv) ·
[Both sides of each change](results/classic_pace_island_hiring_changes.csv) ·
[Totals by time](results/classic_pace_island_hiring_totals.csv) ·
[Paired results](results/classic_pace_island_hiring_results.csv) ·
[Losses by killer and distance](results/classic_pace_island_hiring_battle.csv) ·
[Landing outcomes](results/classic_pace_island_hiring_waves.csv)

## Earlier checks

On the original shore failure, 67003 seat 1, recalling exposed
woodcutters reduced worker deaths from 201 to 126. Stopping idle
cutting at a large stockpile gave 103. Hiring to jobs gave 30,
of which one was a cutter lost to ships, down from 121.
The subsequent wave policy had already changed the same control
to 52 deaths, including 33 such cutters. Hiring to jobs there
gave 36 and one respectively. Do not pool the two baselines.

[Worker trials](results/classic_pace_island_hiring_pilot.csv) ·
[First differences](results/classic_pace_island_hiring_proof.csv) ·
[Deaths](results/classic_pace_island_hiring_deaths.csv)

Changing **all** players in the nine previous crossing scenarios
(20 towns, including three-player games) took citizen spending
from 277,300 to 204,600, metal from 531,193 to 534,525 and ending
combat power up 21%. Worker deaths rose from 248 to 356. Main
landings fell from 22 to 16 and five-minute survivors from 72
to 17. These mirrors test the resulting environment. They cannot
tell us which policy beats the other.

[Settings](results/classic_pace_island_hiring_setup.csv) ·
[Summary](results/classic_pace_island_hiring_runs.csv) ·
[Matched ticks](results/classic_pace_island_hiring_prefix.csv) ·
[Economy](results/classic_pace_island_hiring_snap.csv) ·
[Crossings](results/classic_pace_island_hiring_trips.csv) ·
[Orders](results/classic_pace_island_hiring_log.csv) ·
[Naval events](results/classic_pace_island_hiring_events.csv) ·
[Epochs](results/classic_pace_island_hiring_ages.csv)

## Ferry controls

Use three known problem maps (67004, 67012, 67014) and change
both players. “Explore” counts a worker's last tracked accepted
single-unit order before a combat death. A later group order,
combat or an invasion could intervene.

| Baseline and change | Citizens killed | Last order explore | Metal | Main troops ashore | Raid troops ashore |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 157 | 56 | 140,669 | 113 | 174 |
| Retain remote workers | 127 | 2 | 142,317 | 97 | 130 |
| Match seats to jobs | 133 | 30 | 139,162 | 199 | 57 |
| Both | 169 | 14 | 143,707 | 157 | 64 |
| Hiring to jobs | 235 | 83 | 145,537 | 68 | 154 |
| Hiring plus retain remote workers | 161 | 11 | 139,648 | 123 | 169 |
| Hiring plus both | 58 | 6 | 137,164 | 93 | 173 |

A single raid can reverse the death result. In 67004 without the
hiring change the two ferry fixes together saw 131 deaths versus
43 before. The risk of leaving distant workers without follow-up
work or real protection remains.

[Cases](results/classic_pace_ferry_pilots_cases.csv) ·
[Matched ticks](results/classic_pace_ferry_pilots_prefix.csv) ·
[Orders before death](results/classic_pace_ferry_pilots_scouts.csv) ·
[Start and arrival counts](results/classic_pace_ferry_pilots_sail.csv)

## Follow the passengers

We repeated the previous three controls and three longer games
(67022, 67024 and 67026) with the passenger IDs added to the log.
All six control replays matched their original tick files through
the end. This allows us to link the arrival directly to that worker's
credited deposits. A trip starts with a proposed manifest. Some
trips fail and some workers never reach the destination.

| Six maps, both or all three seats | Original | Ferry and scouting only |
| --- | ---: | ---: |
| Trips started | 133 | 166 |
| Trips asking for too many workers | 88 | 0 |
| Excess places requested | 532 | 0 |
| Proposed passengers | 958 | 591 |
| Actual arrivals | 650 | 413 |
| Full ten minutes observed | 598 | 395 |
| Made a deposit by then | 416 (69.6%) | 296 (74.9%) |
| Sent exploring in that time | 143 | 0 |
| Killed by enemies in that time | 126 | 64 |
| Killed before a first deposit in that time | 78 | 37 |
| Receipts of the requested resource | 11,775 | 12,900 |
| All receipts from those workers | 14,895 | 15,315 |
| Of which gold and iron | 11,100 | 11,490 |

The three earlier maps gave 3,930 versus 3,090 total receipts
from those passengers. The three longer ones gave 10,965 versus
12,225. The entire economy on all six maps collected 419,306
versus 428,809 metal. Worker combat deaths across all locations
fell from 476 to 383, ending army size from 1,912 to 1,698.
These full-game differences include every later decision and fight.

Only intervals ending before the next recorded landing of that
worker and before the log ends count toward the five- and ten-minute
totals. An iron receipt counts as requested for a trip to iron. We
cannot tell whether it came from the exact patch originally ordered.
Worker deaths require a known enemy player. Exploration here means an
accepted single-worker explore order after arrival. The unit of
observation is a worker on a trip. A worker making two trips can
contribute two separate observations.

Run `python3 tools/classic_ai/ferries.py game.log` for one row per
arriving worker. Normal playtest logs show starts, arrivals, assigned
counts, later exploration and combat deaths. Enable `EE_AI_EXP=deposits,spending`
on the simulator for individual credited amounts. The reader leaves
amounts blank for untraced players and incomplete intervals. Logs
predating passenger IDs cannot support this report. In the archived
actor tables, event delays are relative to landing. The command
prints absolute timestamps in milliseconds.

[Setup](results/classic_pace_island_ferries_options.csv) ·
[Control verification](results/classic_pace_island_ferries_same.csv) ·
[Policy divergence](results/classic_pace_island_ferries_first.csv) ·
[Trips](results/classic_pace_island_ferries_trips.csv) ·
[Passengers](results/classic_pace_island_ferries_actors.csv) ·
[Trip totals](results/classic_pace_island_ferries_runs.csv) ·
[Whole games](results/classic_pace_island_ferries_result.csv) ·
[Civilizations and epochs](results/classic_pace_island_ferries_stops.csv)

## Reserving and returning workers

On map 67024 player one's worker 16777239 received three accepted
orders in 33 game seconds. Board at 4,962,194 ms, repair a building
at 4,978,610, board again at 4,992,974. [Reserving the boat](CLASSIC_SHORE_GUNS.md#one-transport-per-job)
alone left the workers available for construction.

* `d2145fd30b` checks the same crew assignments as construction
  and promotions before boarding. It keeps a worker reserved until
  the end of the update that lands or releases the crew.
* `1f2676dadb` lets a stalled transport and distant passengers
  approach the same shore separately. A load command can steer
  the ship away again, so wait for the hull or up to 18 seconds.
  Loading progress restarts the 30-second stall check. Neither
  changes the original three-minute boarding deadline.
* Cancel unfinished load orders at departure or abandonment.
  Leave a worker who has moved to cover alone. A ship carrying
  passengers after a cancellation returns to the boarding shore.
  Other ships and workers can take new assignments during the return.
  A second attempt can use a different beach on the home island.
  See the [controller tests](../../tools/classic_ai/ferry_recovery_tests.lua).

Run the [four development games](CLASSIC_ISLAND_FISHING.md) with
all seats on `eaeff0c734`, then all on `1f2676dadb`. Both use the
same simulator with the upgrade correction. Stop counting at 200
minutes. All 11 seats enter the economic totals. Only the seven
seats on 67004, 67024 and 67026 attempted worker ferries. These are
correlated development observations.

| Measure | Before | After |
| --- | ---: | ---: |
| Departures planned | 118 | 124 |
| Boarding timeouts | 40 | 28 |
| Lost hull / no confirmed arrival | 2 / 2 | 4 / 7 |
| Completed / still underway | 73 / 1 | 83 / 2 |
| Workers ashore / assigned | 250 / 230 | 299 / 245 |
| Complete three-minute follow-ups | 244 | 291 |
| Workers making a deposit within three minutes | 130 | 141 |
| Three-minute receipts / metal | 2,085 / 1,455 | 2,265 / 1,590 |
| Enemy kills of workers within three minutes | 24 | 26 |
| Complete ten-minute follow-ups | 226 | 276 |
| Ten-minute receipts / metal | 9,090 / 6,480 | 9,360 / 7,005 |
| Ten-minute receipts of the requested resource | 8,070 | 8,025 |
| Enemy kills of workers within ten minutes | 44 | 61 |
| Whole-game metal collected / used | 540,238 / 511,052 | 545,091 / 514,969 |
| Whole-game land worker / fishing losses | 300 / 268 | 329 / 305 |

Five cancellations left nine passenger places occupied in total.
All five returns reported a landing. That status confirms an empty
hold and at least one passenger ashore on the intended island. A
worker could make more than one trip. `4e74644a4b` also logs the
number actually ashore on future returns.

Keep the crew reservation and recovery. More passengers reached
the shore but fewer of them deposited within three minutes as a
fraction of arrivals with complete observations (53% to 48%).
On 67024, ten-minute worker deaths rose from 5 to 29. Four trips
to the same stone patch turned back with passengers. On 67026
player two went from 150 to 1,980 metal in the same window. Check
repeated attempts, enemy control and drop sites when choosing the
next destination.

Use `python3 tools/classic_ai/ferries.py --journeys game.log` to
include failed and unfinished trips. The default worker report now
includes a three-minute window alongside five and ten. `retries`
counts separate approaches to the pickup. `return_status` refers
to the recovery voyage. It leaves the original abort in `outcome`.
For whole-game results, `landed` counts troops.

[Trips](results/classic_pace_ferry_recovery_trips.csv) ·
[Workers by seat](results/classic_pace_ferry_recovery_seats.csv) ·
[Whole games](results/classic_pace_ferry_recovery_outcomes.csv)

## Timber near an outpost

In the 67004 development game workers ran out of reachable trees
near the capital. A crew that already lived on a second island
could have a finished drop site and a nearby forest. It still
looked for jobs near the capital.

From Copper on standard Islands, [the economy](../../data/ai/classic_lua/econ.lua)
now checks that crew after the ordinary demand pass and before
fallback work. This runs at up to 150 wood income and 5,000 in
stock. Only an idle citizen who cannot walk home and is available
for gathering can take a job. Check the worker, a built drop site,
a reachable tree and the worker's route for known danger. Prefer
short walks and an uncrowded tree. Stop at three workers per tree,
six orders, ten searches or 55% of the instruction allowance.
A refused job leaves the worker free. No extra ferry or building
is ordered. [The tests](../../tools/classic_ai/island_wood_tests.lua)
include unsafe, inaccessible, crowded, claimed and refused jobs.

### What the workers did

Compare `b166e7e876` with `b9a898530a` on the profile-guided
simulator with the held-unit upgrade fix. Use seeds 67004 and
67024, two balanced Medium players on Small Islands, High start,
Prehistoric, 205 minutes. Substitute each seat separately with
the opponent and civilizations held fixed. Measure through minute
200. These are development maps selected for wood shortages.

[The worker log](results/classic_pace_island_stand_workers.csv)
starts at each worker's first accepted `timber.job` order. In the
four games 28 distinct workers took 198 orders. Within ten minutes
25 deposited wood, delivering 1,440, and two died to enemies.
Over the remaining game time the same workers delivered 13,048
wood. This includes any later jobs. The `first` and `dead` columns
are elapsed milliseconds. A repeat means another order to the same
tree within 30 seconds with no intervening wood delivery. The 105
repeats expose a separate reassignment problem.

| [Changed seats](results/classic_pace_island_stand_seats.csv) | Prior | Local work |
| --- | ---: | ---: |
| Wood delivered | 118,476 | 127,849 |
| Final wood stores | 30,227 | 29,318 |
| Wood delivered less final stores | 88,249 | 98,531 |
| Metal used including starting stock | 166,217 | 178,959 |
| Metal spent on epochs | 96,776 | 108,656 |
| Idle workers at the cutoff | 189 | 160 |
| Army including ships | 619 | 573 |
| Land workers killed | 112 | 100 |
| Troops reported landing including repeats | 151 | 192 |

The extra metal spent advancing was all in the first seat on
67004. That player advanced two additional ages. The other three
had no change in age. The second seat on 67024 received no new
orders and all 14,404 tick records matched. In the other games
the first tick difference followed the first assignment. Later
changes to combat and spending are sensitive to the random sequence.
Keep the local job. Check that rebalancing can move a cutter to a
real vacancy without restarting the same trip.

## Joint test and decision

Run the complete policy on those same six paid starts, with every
town changed. The original games are shared with the test above.
The last three starts extend the three ferry cases to longer games.
Some of these maps were also used in the separate hiring trial.
They are not independent confirmation of strategic strength.

| Whole game | Before | Joint | Maps with improvement |
| --- | ---: | ---: | ---: |
| Worker combat deaths | 476 | 168 | 6 / 6 |
| Metal delivered | 419,306 | 439,282 | 5 / 6 |
| Army at end | 1,912 | 2,205 | 4 / 6 |
| Current HP × attack | 37,837,411 | 42,064,085 | 4 / 6 |
| Priced combat losses | 157,170 | 134,675 | 4 / 6 |

The mean and median changes per map were **−51 and −42.5**
worker deaths and **+3,329 and +1,095** metal. Spending fell
70,145, of which 77,860 was fewer citizens. That leaves +7,715
for everything else. Soldier spending rose 1,439. Most of the
lower combat loss bill came from the three-player map 67026.

The smaller workforce also sends fewer replacements overseas.
Of 316 arrivals observed for ten minutes, 222 deposited resources,
42 died and none received an explore order. Receipts of the
requested kind fell to 8,850. Total metal from those passengers
fell to 6,810 despite the whole economy delivering more metal.
There is room to recruit for an actual safe, vacant overseas job.

Main armies delivered 326 troops compared with 401. Raid arrivals
rose from 281 to 345. At five minutes 72 of 326 observed main
passengers survived compared with 119 of 362 before. They killed
103 versus 112 units and 20 versus 24 buildings. We identified
every landed unit on both arms. **Neither landed ranged siege.**

Keep both hiring and ferry rules. They fix specific assignment
errors and leave enough resources for other purchases in these
games. The field army and the safety of the beach remain separate
questions. Check larger waves, guns and escorts in the losing
67022 seat and test strength with opposing policies in both seats.

[Setup](results/classic_pace_island_workers_options.csv) ·
[Control verification](results/classic_pace_island_workers_same.csv) ·
[Policy divergence](results/classic_pace_island_workers_first.csv) ·
[Trips](results/classic_pace_island_workers_trips.csv) ·
[Passengers](results/classic_pace_island_workers_actors.csv) ·
[Trip totals](results/classic_pace_island_workers_runs.csv) ·
[Whole games](results/classic_pace_island_workers_result.csv) ·
[Civilizations and epochs](results/classic_pace_island_workers_stops.csv)
