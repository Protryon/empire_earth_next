# Making the main army cross water

The [Prehistoric island opening](CLASSIC_ISLAND_OPENING.md) got food
and metal moving sooner. On 67001 all eleven attempts by the field
armies still expired. One tried to fit 117 soldiers onto two ships.
The two ships could take twelve of the heaviest passengers. Other
forces found a dock and ships, then abandoned the trip because a
tower covered the beaches near the objective.

## What changed

* With a real crossing shortfall in a Standard island game, the
  purchaser can pay for one current transport ahead of routine
  training. Keep room for the town, honor the home alarm, check
  the producer, reserves and paid queue, and fill any outstanding
  request for that hull. Other ferry and raid requests still go
  through the normal shipping queue.
* A force too large for its free transports can launch a first
  wave of at least 16 actual passengers. A small force still
  needs room for everyone. Use the real seats and passenger
  sizes. Preserve existing ferry, aid, wonder, home defense and
  coordinated expedition commitments. Keep the whole group
  together if the boarding site or landing cannot be secured.
  Only then release the soldiers left behind for reassignment.
* When the original local search fails on a crossing, try the
  next stretch of explored shoreline on the same sea and known
  island. The short probes stop on the first ring with a usable
  site or when the turn budget runs low. Existing local choices
  keep their original priority. A diversion keeps the initial
  manifest and sailing deadline. Do not redirect during unloading.

The training and boarding changes are in `d44a1fccee`, the shore
search in `82ca71afd1`. Deathmatch keeps its existing rules for
preparing transports and assembling the army. A crossing can use
the wider search there too. The [air and sea trials](CLASSIC_LANDINGS.md)
cover the separate Modern Deathmatch plan.

## Results on nine Prehistoric Standard starts

Use the five development maps from the opening and four new maps.
The first five compare the opening against the combined revision.
The other four compare `9b65468359` against that revision.
The intervening forward gold policy is for mainland towns.
Use the same engine, lobby, seed, player count and civilizations on
both runs. The candidate is active for **all** towns together.
Every game reached its requested duration. These games measure
activity under mutual pressure. A win rate would require separate
seat substitutions.

| Main-army measure | Five development maps | Four new maps | Total |
| --- | ---: | ---: | ---: |
| Attempts | 37 → 44 | 45 → 45 | 82 → 89 |
| Expired for lack of ships | 17 → 12 | 11 → 7 | 28 → 19 |
| Stopped by shore defenses | 13 → 17 | 21 → 21 | 34 → 38 |
| Boarding orders | 4 → 12 | 11 → 14 | 15 → 26 |
| Landings | 2 → 10 | 9 → 12 | 11 → 22 |
| Troops ashore | 24 → 158 | 135 → 171 | 159 → 329 |
| Troops observed for five minutes | 24 → 148 | 113 → 145 | 137 → 293 |
| Alive after five minutes | 13 → 20 | 60 → 52 | 73 → 72 |
| Enemy units killed in that window | 0 → 72 | 51 → 31 | 51 → 103 |
| Buildings destroyed in that window | 4 → 7 | 12 → 9 | 16 → 16 |
| Troops ashore in separate sea raids | 181 → 139 | 96 → 78 | 277 → 217 |

The average gain was 18.9 troops ashore per map and the median
was 12. Six maps improved and three were unchanged. The four
new maps averaged nine more and had a median gain of six.
The two landing systems compete for free ships. Together they
delivered 436 versus 546 troops, including repeat voyages.
Five-minute figures use only main armies with a complete
observation window. A survivor is a member without an observed
death, wherever it is at that point.

## Decision and remaining problems

Keep the ability to sail and to choose another beach. **Holding
ground is still a problem.** Of 293 arrivals with follow-up,
221 died. The increase in kills was concentrated on the development
maps. The total number of survivors was almost identical despite
the extra traffic. A small increase in transport activity can
consume ships that a coastal raid would otherwise use.

On 67001 the third town sent 22 of 60 and later 16 of 74.
Twenty-two and fifteen arrived. The first wave lost twenty
pikemen to chariot archers. On 67014 the previous town had
enough wood to finish four ships, landed 42 soldiers together
and fought well. The candidate sent 22 of 52 early while it
still had over 10,000 wood. Try waiting for the rest of the
ships when the town can actually build them. Check the unit
mix before boarding and how many transports reach the shore.
On 67006 neither policy got a main army across.

For playtests, `convoy.short` reports the actual fitting count
and missing places, `ferry.ready` records a payment,
`army.shore` identifies a blocking gun or alternate site, and
`convoy.wave` reports who sails and how many remain. Check
`army.cross` and `embark.roster` for arrivals. A board order
can fail after payment or even after everyone boards.

## Evidence

[Settings](results/classic_pace_island_crossing_setup.csv),
[matching tick prefixes](results/classic_pace_island_crossing_prefix.csv),
[ages and first ships](results/classic_pace_island_crossing_ages.csv),
[run totals](results/classic_pace_island_crossing_runs.csv),
[attempts](results/classic_pace_island_crossing_trips.csv),
[crossing log](results/classic_pace_island_crossing_log.csv),
[decisions](results/classic_pace_island_crossing_events.csv) and
[economy samples](results/classic_pace_island_crossing_snap.csv).
The prefix is the number of matching records before the first
different tick. The crossing reader follows equipment changes
and excludes accompanying helicopters from passenger counts.
For a new log, run
`python3 tools/classic_ai/crossings.py game.log`.

## What landed with the first wave

The 22 main-army arrivals above carried **zero ranged siege weapons**
among 329 passengers. In the five-minute windows, towers killed
72 of the 221 casualties. On 67013 alone they killed 33. A count
of purchases would have missed this. Six successful ranged siege
train orders were recorded across all nine starts. The town can
produce a weapon and never put it on a ship.

Use `python3 tools/classic_ai/crossings.py game.log` from the
project root. `guns_landed` counts known arrivals in the
[gun list](../../tools/classic_ai/artillery.py) shared with the
battle tests. Follow the class changes up to arrival. Do not
credit the whole marching roster to a partial trip. Check
`untyped` before treating zero as definitive. Without a roster
or exact full-party match both counts stay blank. A known partial
window still has an arrival count, but `tower_losses_300` requires
five minutes. It counts the recorded guard tower killers of the
passengers. Ships, ordinary ballistae, rams and hand-to-hand
specialists do not count as ranged siege.

In `b0b6f55d4f` the parser gained these fields. Reprocessing all
89 attempts above plus 47 in the gun test preserved every old
column and matched an independent count from the roster, class
and death reports. There were no untyped arrivals in these runs.

### Four small probes

Start each probe from the same crossing code, `82ca71afd1`.
Change every town, replay just the indicated maps and compare
the same end clocks. The controls overlap. Each row shows control
then experiment. Only main-army arrivals contribute here.

| Probe | Starts | Landed | Observed for 5 min | Still alive | Unit kills | Buildings destroyed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed seats | 3 | 192 → 158 | 182 → 141 | 33 → 19 | 57 → 65 | 9 → 0 |
| Wait for room | 3 | 223 → 159 | 187 → 151 | 52 → 31 | 54 → 35 | 10 → 6 |
| Warships at the beach | 4 | 214 → 183 | 178 → 183 | 41 → 74 | 97 → 58 | 9 → 16 |
| Request siege | 4 | 260 → 129 | 224 → 115 | 54 → 13 | 82 → 51 | 11 → 3 |

* On 67001, 67003 and 67013, reserve places for siege, heavy units,
  ranged troops and a line before filling the remaining seats.
  This also changed when a group could meet the 16-person cutoff.
* On 67003, 67013 and 67014, allow the original five-minute wait
  to fill up to 36 places if another hull is being built or looks
  affordable. Transport losses more than doubled from six to 13.
* On 67001, 67003, 67014 and 67004, assign the patrol fleet on
  the same sea to the largest crossing of at least eight soldiers
  when the home alarm is quiet. Engage ships first, then troops
  in reach near the beach. The main improvements came on 67014
  and 67004. The landed party's kills exclude supporting warships.
* On 67001, 67003, 67013 and 67014, enable the mainland siege
  mix, matching of available siege and priority payments for an
  island attack. There were 26 train orders. **Eight guns
  reached shore in four waves**, six on 67003 and two on 67014.
  Only one of those four waves had any survivors at five minutes.
  The full table includes the other armies that never boarded.

Keep these as experiments. The next question is whether a town
can have both the necessary lift and fire support ready when the
field force is ready. A repeat should also measure the traffic
diverted from other raids and defense at the docks.

[Run totals](results/classic_pace_island_waves_pilots.csv) ·
[Gun orders and arrivals](results/classic_pace_island_waves_siege.csv) ·
[Attempts and casualties](results/classic_pace_island_waves_trips.csv) ·
[Matched prefixes](results/classic_pace_island_waves_prefix.csv)

## When the pickup is on the wrong island

In army 26 on 67026 the first identified soldier stood at (83,94).
The search around the group's average position returned (121,92)
on another island. The planner rejected the crossing there.

`197ea0beb4` retries beside that soldier, using the same sea and
checking that the new shore belongs to the origin island. It keeps
the full passenger list. The original checks still reject a trip to
the same island, missing boarding water or a second incorrect shore.
Only callers requesting a crossing between islands use the retry.
Regular worker ferries and coastal raids keep their existing rules.

A land path to that point is a poor test for boarding a transport.
Of 41 passengers in this attempt, 12 could walk to (83,94). All
29 lacking that path boarded away from the planned shore. In total
40 boarded and 37 landed. Across 31 boarding plans on 67026 and
67024, 106 of 139 passengers without a walking path got aboard. Of
the 81 known to be on another land mass, 67 boarded. Splitting
armies at the departure area boundary would strand useful soldiers.
We tried taking the largest group on one island. Across the first
three starts that delivered 253 troops against 260 originally and
393 with the simple retry. It did improve five-minute survival, to
53 survivors against 42 originally and 43 with the retry.

### Targeted check

We selected four starts where the old rule stopped an attempt.
Each town used the same policy on its side of the comparison.
On the first three maps we checked that the extra diagnostic logs
preserved every simulation tick. The two detailed boarding traces
also matched the released logic tick for tick.

| Map | Wrong shore before | After | Troops landed before | After | Buildings destroyed before | After |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 67026 | 6 | 0 | 68 | 201 | 1 | 16 |
| 67024 | 1 | 0 | 139 | 139 | 16 | 16 |
| 67004 | 1 | 0 | 53 | 53 | 0 | 0 |
| 67012 | 1 | 0 | 0 | 53 | 0 | 2 |

The result includes later changes in play. Only five decisions
actually needed a retry. Two landed, one recalled, one faced a
guarded beach and one was still under way at the cap. On 67004
the guarded beach ended the attempt on the same step as the old
error. The game itself was identical.

Main army landings rose from 20 to 32. Of troops with a complete
five minutes of observation, 42 of 260 survived before the change
and 60 of 395 after. That is a slight decline in survival rate.
Kills rose from 89 to 111, completed buildings destroyed from 17
to 34 and deaths to enemy buildings from 65 to 143. The first map
accounts for most of the extra losses. Keep the geographic fix.
The extra assaults make [fire support](CLASSIC_ISLAND_ASSAULTS.md)
more important. These selected replays do not measure win rate.

* [Actual retries](results/classic_pace_boarding_retry.csv),
  [crossings](results/classic_pace_boarding_trips.csv),
  [arrivals](results/classic_pace_boarding_landings.csv)
  and [matching ticks](results/classic_pace_boarding_prefix.csv).
  `hired` is the release through `e19bc70823`, `ferry` adds this
  retry, and `pier` and `lifted` add diagnostic logs.
* [Boarding groups](results/classic_pace_boarding_board.csv)
  and [individual positions](results/classic_pace_boarding_soldiers.csv).
  `near` and `away` classify the land path to the planned shore.
  `other` and `missing` refer to land mass identification.
  `_in` counts soldiers seen aboard. `_far` counts pickups at least
  six tiles from the plan. The distances in `drift` and `walked`
  are straight lines from the shore and the soldier's start to the
  observed ship position.
