# Which roads can Classic keep staffed?

The [worker audit](CLASSIC_WORKERS.md) found two separate hazards.
A citizen can be in danger at the job or on the walk to it. Troops
assembling at a mine can protect the crew until the army marches.
A tower there may continue protecting miners while new workers still
have to cross open ground.

These tests start with the Classic scripts in `80fcb09bd5` against
Classic in `2a8b35ede9`. The [paired positions](results/classic_territory_trials.csv)
give both sides of each comparison from the changed player's perspective.
The [instructions](CLASSIC_WORKER_TESTS.md) describe the checkpoints,
the test patches and the resource accounting. No change to unit
pathfinding is involved.

The [validation report](CLASSIC_TERRITORY_VALIDATION.md) follows
the shortlist across 16 Copper saves, then 16 fresh starts. The
[extensions](CLASSIC_TERRITORY_VALIDATION.md#beyond-150-minutes-on-the-five-disputed-maps)
helped rule out the additional restrictions on repairs at outposts.

## Repairs during an attack

Classic considers repairs every 31 seconds. It chooses the nearest
reachable idle worker for each damaged building below 80% health,
including unfinished projects and excluding farms. A dock has an
exception to the reachability test. The existing code can repeatedly
choose a different worker for the same wall while a large army
attacks it.

We tested two ways to postpone an order. A skipped worker remains
available for the next repair. The original routine reconsiders the
damaged building on its next pass. The rules start in Copper outside
Deathmatch and require a known town.

- `long_walk` leaves repairs within 12 tiles of the worker alone.
  For a longer trip, it waits if visible enemies outnumber the
  defenders at the destination and tower cover has a gap on the
  road from town.
- `outpost` only intervenes beyond 24 tiles of town, with the
  worker over eight tiles from the building. It applies the same
  local odds and cover test. At a site with no defenders it also
  waits if a visible threat is near the worker's route.

A route is an estimate from `ai.route` through explored ground. We
sample the line segments at intervals of at most four tiles along
each axis, including the destination. The tower test requires a built,
armed tower in range at every sample. Missing routes establish no
coverage. Walls may buy time by obstructing attackers. Counting a
nearby wall cannot establish that it actually closes an approach,
so the test credits no wall coverage.

At the building center the comparison counts visible armed enemies
within eight tiles, excluding citizens and fishing boats. Each
reachable armed land soldier outside a building within eight tiles
counts as one defender. Up to two covering towers contribute one
each. A staged army can qualify the current job for help. Only
lasting tower coverage can qualify the entire road. Worker distance
uses the same squared tile distance to the building origin as
the original selection.

### Eight pilot maps

These are short tests with several intentionally difficult positions.
The first four overlap the [earlier comparisons](CLASSIC_WORKERS.md).
Both policies were compared with unchanged controls on all eight.
Every game reached its time limit. Bronze counts games that reached
the epoch by that limit.

| Measure | Control | Long walk | Outpost |
| --- | ---: | ---: | ---: |
| Land citizens lost | 401 | 319 | 340 |
| Combat deaths within 12 tiles of town | 137 | 107 | 115 |
| Boats lost | 61 | 85 | 53 |
| Soldiers lost | 615 | 606 | 513 |
| Buildings lost | 248 | 211 | 228 |
| Surviving workers | 1,145 | 1,230 | 1,272 |
| Working at the cutoff, including boats | 1,093 | 1,100 | 957 |
| Remaining army | 109 | 166 | 185 |
| Resources gathered | 219,634 | 235,280 | 243,307 |
| Military exchange | +1,350 | +8,045 | +5,215 |
| Net resource advantage | −204,402 | −171,562 | −147,484 |
| Bronze reached | 3 | 3 | 5 |

The long walk test recorded 291 holds on 97 distinct buildings.
These included 108 orders to Copper wall segments, 49 to settlements,
43 to Granaries and 26 to Copper gates. Nine long trips into local
numerical disadvantage went ahead because towers covered the
estimated route from town. These are individual decisions, so a
site can be counted repeatedly.

On 324 the control lost 93 buildings and the long walk and outpost
tests lost nine and eight. Removing that game reverses both aggregate
building improvements. On 325 the two tests saved 46 and 50 land
citizens. On 309 both lost more citizens and gathered less.
The short tests justify a longer independent comparison.

### Building a wall outside town

The [first wall test](CLASSIC_WORKERS.md) checked for any tower of
the current class within ten tiles of the midpoint. `wall_step`
tried a different restriction. In Copper outside Deathmatch, it
required a completed armed tower with the proposed midpoint in
range if that midpoint was beyond 24 tiles from home. The planner
could still try the next affordable stretch or build there in Bronze.

| Map | Land losses | Worst minute | Buildings lost | Soldiers left | Gathered |
| --- | ---: | ---: | ---: | ---: | ---: |
| 304 | 44 → 45 | 24 → 8 | 13 → 20 | 26 → 11 | 28,101 → 25,507 |
| 305 | 39 → 85 | 10 → 26 | 23 → 29 | 7 → 2 | 21,728 → 11,902 |
| 325 | 100 → 55 | 12 → 13 | 17 → 21 | 0 → 2 | 26,381 → 35,818 |

On 305 the control put a gate at (63,57). The first land worker
killed within 12 tiles of town died at 85:52 with the wall in play
and 75:36 in the trial. All communication ticks in the trial matched
the earlier `wall_location` experiment. The two rules differed on
325, where the older rule allowed the wall from (31,53) to (53,53).
Across three games the stricter rule saved 30 boats but left 97
fewer units gathering. No game reached Bronze by its cutoff.

A distant barrier can still delay an attack. These observations
do not tell us that the path from town to the gate is safe for
repairers, or how much of the difference the wall itself caused.
Keep ordinary wall construction.

## When to return to a mine

The mine tests record a withdrawal or death while a worker has a
mineral assignment. For 90 seconds after that event, `protection`
asks whether the route from town has continuous tower coverage.
For a mine outside that core, require at least one covering tower
or two soldiers at the mine. Also hold if the worker's route has
both a sample near a visible enemy and a sample outside local
protection. Those two samples can be on different segments.
`road_risk` uses only the route restriction outside the core.
`counted_protection` also counts miners on their way against
the assignment limit.

Two more variants ignore interruptions once a worker has had a
minute on the assignment. `first_return` applies the protection
test for 30 seconds after one early interruption. `two_returns`
uses the 90-second test after a later departure is interrupted
at least five seconds after the first interruption, within three
minutes. One evacuation affecting several workers at once should
not count as repeated attempts.

| Trial | Maps | Land losses, control → trial | Boats | Buildings | Gathered |
| --- | ---: | ---: | ---: | ---: | ---: |
| Protection | 4 | 323 → 389 | 30 → 77 | 126 → 153 | 99,609 → 102,315 |
| Count incoming too | 4 | 323 → 367 | 30 → 55 | 126 → 158 | 99,609 → 103,841 |
| Route only | 2 | 172 → 162 | 23 → 29 | 47 → 43 | 62,131 → 69,888 |
| One early interruption | 3 | 284 → 326 | 30 → 70 | 103 → 123 | 77,881 → 65,205 |
| Two early interruptions | 3 | 284 → 341 | 30 → 61 | 103 → 154 | 77,881 → 88,740 |

The route-only variant had opposite effects on its two maps.
325 went from 100 to 40 land losses. The playtest setup went
from 72 to 122. None of these rules earned a change to defaults.

The [individual mine orders](CLASSIC_WORKERS.md) suggested two more
tests. After a withdrawal or death at the mine, 69 of 92 orders
with a visible enemy along the trip ended in another flight within
three seconds. Just five of the 92 recorded a delivery. Workers
on trips without a visible threat delivered on 113 of 322 orders.

For 90 seconds after an interruption, `crossing` deferred the job
if an enemy was visible near the worker's route, even where there
was cover. In the same window, `change_worker` tried the next five
idle workers when assigning a batch to a mine. It used the first
reachable alternative whose route looked clear, otherwise the
original worker. The budget was 24 route checks per AI step.

| Seeds 325 and 1627443 | Land losses | Working at cutoff | Army left | Gathered |
| --- | ---: | ---: | ---: | ---: |
| Control | 172 | 314 | 27 | 62,131 |
| Defer on contact | 241 | 82 | 5 | 58,742 |
| Try another worker | 373 | 178 | 14 | 43,652 |

The batch rule switched 16 workers on 325 and one on 1627443.
Land losses rose on both maps with either rule. A trip with poor
odds of paying off is easy to identify. That observation tells us
little about the alternative work or the new risk to the town.

## Wood orders into recent evacuation areas

Mineral targeting consults Classic's danger zones. The nearest-tree
search checks known hostile towers but can choose a tree in a zone
the militia just evacuated. The [order counts](results/classic_wood_orders.csv)
cover accepted assignments. A worker can receive many of them.
The probe follows deposits of the matching resource until the next
recorded job or the cutoff. These credits are a subset of total income.

Of 5,351 wood assignments, 1,780 targeted trees within ten tiles of
a militia evacuation in the previous 30 seconds. Workers fled on
1,557 of those assignments, 369 within three seconds. Only 143
had a recorded wood deposit before interruption or cutoff.
On 320 the count was 11 of 475. On 1627443 it was 64 of 194.

Skipping trees in danger zones after reaching Copper reduced wood
orders to 3,767. No order in that group was near a recent militia
evacuation. Workers fled on 2,200 orders, 385 within three seconds.
Total wood gathered rose from 38,031 to 53,082 and all resources
from 99,609 to 113,870. But the four towns lost 348 land citizens
instead of 323, 66 boats instead of 30, and 187 buildings instead
of 126. Combat deaths while moving rose from 210 to 282. Avoiding
unproductive trips did not establish better overall safety.

## Withdrawing large groups

In the first test, workers already heading to the same refuge
could keep their orders during another large evacuation. In the
second, a worker whose direct line to safety passed within four
tiles of the closest raider could take an alternate reachable
drop site near town, away from danger. Both tests use groups of
at least 20 from Copper onward, outside Deathmatch.

| Trial | Land losses | Boats | Buildings | Resources gathered | Sum of worst minutes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Keep moving | 321 → 337 | 30 → 49 | 126 → 144 | 99,597 → 95,375 | 49 → 101 |
| Divert a subset | 323 → 319 | 30 → 66 | 126 → 140 | 99,609 → 113,769 | 49 → 56 |

Each pair uses the same last sample for both policies. Keeping the
order caused an early defeat on 320, so its matched control ends
earlier too. The final column adds the maximum combat deaths in any
rolling minute for each of the four games. The new destinations
did little to prevent concentrated losses.

## What the towers cover

The economy and the builder make two separate choices in
`80fcb09bd5`. When the economy sees an active, staffed resource
inside the claim without a tower within eight tiles, it can request
one. The queue keeps the class of building. By the time a citizen can
build it, the site search starts again with the coast, resource
centres, gates and chokepoints. The tower can go to a different site.

The [tower orders](results/classic_tower_orders.csv) record the work site
at request time and the location of the next accepted tower build
of the same class. The observations on 304, 305, 311 and 325
reproduced the control traces. The four games had 25 starts,
including seven with no local gatherers. Only two of the 18 starts
paired with a request covered the resource that triggered it.

At these starts, 117 of 191 observations of a staffed resource
already had a completed tower in range. Only 14 had tower coverage
at every sampled point back to town. None of the 25 proposed towers
would have finished covering a route. A site may appear at multiple
starts. This counts coverage of a resource tile, which can differ
from coverage of the people walking to it. A start can fail before
completion.

### Following the crew

`crew_guard` keeps the ID of the resource with the request from
Copper onward outside Deathmatch. The builder checks the claim,
staffing, reachability and danger again. It tries eight positions
near the resource in order of distance to town, checking tower
spacing and building clearance. If none works or the crew has left,
it uses the original search.

Ten of 11 paired starts covered the intended patch. In these four
games, 33 towers were started, with 128 previously uncovered
gatherers in range at those starts, compared with 87 for the
control. This counts people at the time of the order. The extra
starts arose as the games diverged. The rule did not raise the
tower budget or change how often a request could be made.

| Measure on 304, 305, 311 and 325 | Control | Follow the crew |
| --- | ---: | ---: |
| Land citizens lost | 198 | 122 |
| Killed within 12 tiles of town | 58 | 47 |
| Boats lost | 40 | 21 |
| Soldiers lost | 292 | 300 |
| Buildings lost | 61 | 99 |
| Land workers left | 663 | 759 |
| Working at the cutoff, including boats | 656 | 718 |
| Army left | 48 | 70 |
| Resources gathered | 116,405 | 154,162 |
| Military exchange | −1,210 | +1,780 |
| Net resource advantage | −115,742 | −62,720 |

On 325 land deaths fell from 100 to 23. Excluding 325, the total
rose from 98 to 99. This single game accounts for more than the
entire improvement in survival.

### What happened to the farms

The same eight runs with [building diagnostics](CLASSIC_HOME_DEFENSE.md)
reproduced every original communication record and 207,429 existing
AI log lines excluding profiles. The [damage ledger](results/classic_farm_damage.csv)
counts losses through the common sample for each pair. Every one of
the 104 lost plots had an enemy hit matching its ID, time and HP.
Of the 32 additional plots lost, 18 were unfinished and 14 complete.

| Farm measure | Control | Follow the crew |
| --- | ---: | ---: |
| Lost within 12 tiles of town | 6 | 5 |
| Lost 13 to 24 tiles from town | 26 | 38 |
| Lost beyond 24 tiles | 4 | 25 |
| Lost while unfinished, all distances | 21 | 39 |
| Lost after completion, all distances | 15 | 29 |
| Granaries lost | 1 | 5 |
| New sites with seven or eight plots | 19 of 28 | 21 of 41 |
| Initial plots | 192 | 254 |
| Completed farm observations | 6,783 | 8,877 |
| Staffed farm observations | 5,402 | 7,299 |

The towns also expanded more. At 30-second intervals the staffing
rate rose from 79.6% to 82.2% and total staffed farm observations
rose 35%. The [location counts](results/classic_farm_locations.csv) measure
new sites by the first planting at each Granary location since the
checkpoint. They measure losses at each plot's own tile. A plot can
cross a distance boundary or have been planted before the save.
These counts do not give per-plot survival probabilities.

On 325, the new Granary at (50,55) had eight plots. Its first
foundation was hit within 19 seconds of the site decision. The
unfinished Granary and seven unfinished plots were gone within
100 seconds. Losses here included the cost of starting over and
risk to builders. Seven productive farms did not suddenly go idle.

### Closing a gap on the road home

After coastal placements, `close_gap` looked for a single general
tower that could complete the sampled coverage of a route to a
worked site within 24 tiles of town. It prioritized the workers
using those sites, counting up to six per resource. This version
spent calls from Classic's 16-search allowance checking individual
tiles. On 304 it delayed a different build at 4,682,096 ms even
though it never picked a new site. The early three tests are kept
separate in the pilot CSV.

`route_site` tests up to six individual footprints directly. Each
call has radius zero and still checks the building margin. On 304
and 305 all 2,881 and 3,325 communication checks now matched the
control respectively. The proposed towers completed coverage of
six routes on 311 and two on 325. Land losses rose by 30 on the
former and fell by 31 on the latter. In all four games together,
boat losses fell from 40 to 25, soldier losses rose from 292 to
325 and gathering fell from 116,405 to 112,831. The stronger
coverage estimate did not translate to reliable survival gains.

### Can we bring the farms closer?

Two maps, 305 and 325, supplied the test. Each trial starts with the
same `crew_guard` towers. The reference in this table includes the
towers. In the CSV use the `crew_guard` rows for this comparison.

| Granary rule | Land losses | Farm losses | Boats lost | Gathering at cutoff | Resources |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original search with crew towers | 41 | 58 | 21 | 392 | 78,318 |
| Look again close to town | 52 | 48 | 15 | 148 | 78,982 |
| Check four additional areas | 41 | 58 | 21 | 392 | 78,318 |
| Reject exposed distant fields | 58 | 25 | 38 | 202 | 78,455 |

`compact_farms` replaced two distant five-plot sites with five-plot
sites four to 13 tiles from town. It allowed a tighter building
margin while checking the actual plots. The four extra searches
in `sectors` found no qualifying alternative. Both games had
identical communication records to `crew_guard`. The last rule
rejected distant sites in the enemy influence area. This included
(50,55) on 325, but also repeated 416 and 187 failed site checks
on 305 and 325. These were placement attempts inside the AI.
It went on to accept one small site on each map with just two or
three plots. All three ideas stay experimental.

### An economy tower with its original target

`guard_request` keeps the request ID and uses the direct clearance
checks without the placement diagnostics. It reproduced the
`crew_guard` communication records on all four maps, and we tried
it on four more.

| Eight short maps | Control | Targeted tower |
| --- | ---: | ---: |
| Land losses | 401 | 313 |
| Killed within 12 tiles | 137 | 115 |
| Sum of worst minutes | 82 | 62 |
| Boats lost | 61 | 48 |
| Soldiers lost | 615 | 599 |
| Buildings lost | 248 | 297 |
| Farms lost | 153 | 200 |
| Land workers left | 1,145 | 1,273 |
| Gathering at cutoff | 1,093 | 1,169 |
| Soldiers left | 109 | 143 |
| Resources gathered | 219,634 | 262,919 |
| Resources in the final five minutes | 24,347 | 30,052 |
| Net resource advantage | −204,402 | −149,884 |

All games reached the pilot cutoff. Five maps lost fewer land
workers, two tied and 304 lost 26 more. Without 325 the reduction
is 11 workers, with 16,638 extra resources. On the playtest setup
the rule saved ten land citizens, but the army had 12 soldiers left
instead of 27. A short game cannot tell us how often the AI will
survive that exchange.

## Where the army assembles

The `assembly` experiment moved the forming reserve halfway to
a worked outpost 14 to 26 tiles from town. It required four active
gatherers, a nearby armed tower, eight soldiers, a reachable land
tile, no current threat and no recent home evacuation. The attack
schedule stayed the same. Both 309 and the playtest setup had six
orders to stage at an outpost, with ten and eleven changes of post
respectively including returns.

On 309 the town still lost four land citizens and saved seven
boats. It launched two raids instead of three and collected 1,192
fewer resources. On the playtest setup land losses rose from 72 to
114, soldiers lost from 73 to 88, and buildings lost from 30 to 40.
Only 159 land workers and 16 soldiers remained, down from 193 and
27. It launched three raids instead of four. Keep the reserve at
home under these conditions.

### A patrol that could never select land

The assembly test first exposed a mistaken assumption about
`ai.tile`. The engine reports a land region through `continent`.
An unexplored tile has no such field, and zero means no land
region. The first assembly prototype checked `tile.land` and
never staged. The results above use the corrected test.

The same mistake was present in Classic's ordinary defense and
air patrol fallback. After the other options failed, all eight
attempts at a random point on the group's continent failed too.
`land_patrol` requires the starting tile to have a nonzero
continent and the destination to match. The existing worker
patrol can then redirect a distant destination to a staffed site.

Neither short replay on 305 or 325 changed. Three of the sixteen
new controls had a logged return from a defense assignment. On
335 a group of six went to workers at (75,47) instead of returning
to (77,41). On 339 eight went to (79,77) instead of (63,85).
340 matched all 6,916 replay ticks. The same win and two time
limits remained. In total, land losses changed from 126 to 128,
army losses from 408 to 415 and gathering from 348,753 to 349,475.
These three selected cases exercise the correction and give no
evidence of a general improvement in combat.

Two [replays from Prehistoric](results/classic_patrol_openings.csv) check
the cases where this could change a decision before Copper.
On 329 a pair in Stone received a patrol target at (43,46) in
place of a return to (69,78) at 28:40.865. The first 2,018 ticks
matched. The patrol alone ended with 169 land losses and no army,
against 74 and 38 soldiers in the control. Adding outpost repairs
gave 55 losses and 23 soldiers. On 332 all 7,342 ticks matched and
all three games ended in defeat at 104:22.421.

After the Copper checkpoint, three outpost trials had a return
order. With the land correction on these maps (329, 340 and 341),
land losses went from 191 to 200, army losses from 524 to 515 and
building losses from 121 to 177. All six games reached the cutoff.

## How far should soldiers travel to help?

From Copper onward, an attack on a worker beyond 24 tiles of town
can call soldiers within 12 tiles. Nearer home, soldiers can come
from up to 30 tiles away. The following tests left the choice of
shelter alone. Both include outpost repairs.

On the four main maps, `extend_response` let a chain of towers
extend the wider call beyond 24 tiles. Of 280 calls outside the
inner 12 tiles, 60 were beyond 24. None of those 60 had a tower
covering the victim. Within the intermediate band, towers covered
the victim on 20 calls, and the whole route from town on three.
All four tick files matched the outpost trials exactly.

`local_response` required continuous coverage even in that
intermediate band. Land losses rose from 268 to 329. The increase
was entirely in the count of combat deaths within 12 tiles of
town (85 to 146). Boats lost rose from 43 to 95. Buildings lost
fell from 166 to 114 and income increased from 113,096 to 125,444,
but 101 fewer workers survived. Keep the wider call near home.

## Putting the three changes together

`combined` includes outpost repairs, targeted towers and the
patrol correction. On the four main maps it reduced land losses
from 323 to 222 and increased gathering from 99,609 to 126,438.
At the cutoff 706 workers remained, up from 537, and 35 soldiers,
down from 48. Casualties increased from 30 to 49 boats, 262 to
297 soldiers and 126 to 183 buildings. All eight games reached
their time limit. These tradeoffs warranted longer games.

## When fishing boats keep dying

The fresh tests raised a question about replacing a crew on an
exposed coast. The [earlier fishing tests](CLASSIC_PLAYTEST_TRIALS.md#fishing-under-attack)
changed which fish an idle boat would work. This pilot changed the
decision to order another boat. We chose two earlier saves with large
boat losses relative to the food delivered. The observation through
116 minutes on 328 and 100 minutes on 338 starts just before the
first player reaches Copper. Player one on 328 reached Copper only
at 90:20.246. The earlier Stone losses there are included in both rows.

The ordinary target is two boats per known fish within 30 tiles,
up to the existing limit. The AI already avoids assigning boats
to fish within ten tiles of a known enemy warship in its usual
opening. The [orders](results/classic_fishing_orders.csv) record each
ordinary replacement decision after the player's own Copper age.
They exclude the opening fleet, scout, island food rules and Deathmatch.

- `coast_orders` observed 18 requests. On seven of them the
  existing fleet was large enough for all the unexposed fish.
- `clear_dock` postponed a boat when every completed dock was within
  ten tiles of a known warship. At least one dock passed on every
  request. Both this rule and the observer matched the 7,378 original
  ticks. The experiment does not tell us if the safer dock built
  the boat.
- `fish_slots` waited when the existing fleet could cover all
  unexposed fish. The AI reconsidered on later passes. In the changed
  games it waited 22 times across 38 decisions.

| Both games at matched cutoffs | Original | Wait for unexposed fish |
| --- | ---: | ---: |
| Boats lost | 57 | 54 |
| Fishing food credited | 3,510 | 3,590 |
| Land losses | 275 | 299 |
| Lost buildings | 81 | 108 |
| Land workers left | 47 | 24 |
| Soldiers left | 9 | 3 |
| Total gathered | 48,107 | 46,216 |

On 328 the surviving workforce grew from ten to 24 but the last
three soldiers disappeared. On 338 it fell from 37 to zero. Five
boats were still fishing on 338. The modest gain at sea came with
worse losses on land. Keep the ordinary order rule.
