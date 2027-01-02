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
