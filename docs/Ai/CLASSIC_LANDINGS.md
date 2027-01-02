# How Classic gets an army across water

[Raw crossings](results/classic_pace_island_waves.csv) · [Test harness](../../tools/classic_ai/battles/waves.py) · [Earlier transport tests](CLASSIC_COVERAGE.md)

## Large convoys

`7fa27cb504` changes `lib.navy` for groups of four or more ships.
Try to load every passenger and retry the boarding orders every twelve
seconds. The three minute cutoff and minimum of half the troops still
apply. Once all ships are within fifteen tiles of the destination and
at least half within six, begin unloading. Eight transports in formation
can spend minutes trying to squeeze into a single six-tile radius.

Both versions sailed eight ships with fifty M1A1 tanks on each of eight
maps. The maps had passed a smaller crossing test. They were separate
from the twelve convoy development maps. Times are medians over all
eight games, including aborts. Assembly means at least 25 tanks together
near the inland rally point at some time during the test.

| Defense | Alive ashore out of 400 | Lost ships out of 64 | Assembly in eight | Seconds to finish |
| --- | ---: | ---: | ---: | ---: |
| Open | 383 → 394 | 0 → 0 | 8 → 8 | 270 → 175 |
| One WWI tower | 188 → 383 | 33 → 6 | 2 → 8 | 243 → 165 |
| Two Nautilus submarines | 112 → 187 | 53 → 47 | 2 → 4 | 222 → 157 |

The tower killed 195 tanks in the earlier tests and 14 with the new
orders. The submarines still killed 212. Timing alone offers little
protection against a defended sea lane.

## How to choose a route

The [helicopter controller](../../data/ai/classic_lua/airlift.lua) handles
loading, holding, flying, unloading and returning empty. The commander
chooses when to commit or recall. These experiments drive the tactics
directly. This release enables the convoy change in regular games.
Buying a wing and choosing a route in a live game need separate tests.

Each force had 50 tanks. The alternatives were eight transports, ten
Chinooks or three transports plus six Chinooks with 21 tanks at sea
and 29 in the air. The mixed force launches both arms as they become
ready. Match spending separately before inferring what to build.

| Opponent on the beach | Sea | Air | Mixed |
| --- | ---: | ---: | ---: |
| None | 149 | 150 | 149 |
| Three F-15s | 148 | 107 | 113 |
| Three 88 mm anti-aircraft guns | 149 | 145 | 141 |
| Two Nautilus submarines | 44 | 150 | 101 |
| Two Bismarcks | 55 | 148 | 92 |

Counts are surviving tanks ashore out of 150 on three development
maps. A mixed force lost **every ship** to the submarines and also to
the battleships. Treat the two routes as separate decisions. Tank
survival alone can hide expensive losses after unloading.

### Cover against three F-15s

A second panel used twelve consecutive new seeds. Seed 3556 lacked a
suitable pair of coasts. All seven configurations played the same eleven
remaining maps. Halfway is the median seconds to assemble at least 25
tanks among games reaching that point. Aircraft lost counts Chinooks,
including after their passengers have disembarked.

| Route | Support | Landed / 550 | Aircraft lost | Assembled half | Halfway |
| --- | --- | ---: | ---: | ---: | ---: |
| Sea | None | 550 | — | 11 | 151 |
| Sea | Two cruisers | 550 | — | 11 | 129 |
| Air | None | 341 | 95 / 110 | 9 | 79 |
| Air | Two cruisers | 540 | 5 / 110 | 11 | 76 |
| Air | Carrier with five F-14s | 493 | 57 / 110 | 10 | 77 |
| Mixed | None | 415 | 62 / 66 | 11 | 113 |
| Mixed | Two cruisers | 544 | 6 / 66 | 11 | 82 |

The carrier group also lost 53 of 55 fighters. All carriers survived
the fighter tests. In the first three maps the subs and battleships
each sank all three carriers in each route. Some carriers went down
before they could finish training. Check whether cover is actually in
position, whether it can counter this threat and whether it survives.
With contested skies and a usable sea route, prefer ships. When the
air corridor is clear, use helicopters to bypass threats at sea. Use
both if both routes are usable and the extra capacity matters.

### Naval bombardment

On the three development maps against anti-aircraft guns, placing two
Bismarcks directly off the beach cut helicopter losses from eight to
zero and raised deliveries from 145 to 149. Putting them six tiles to
either side lost two helicopters. Large ships can also obstruct the
landing. Against those same guns the all-sea convoy took a median 220
seconds alone, 388 with the battleships directly ahead and 300 with
them off to the sides. Test fire support clear of the unloading lane.

## Reproduction

Use a simulator with the [transport class fields](CLASSIC_COVERAGE.md)
and a local game data directory. These tests used the PGO simulator
with SHA-256 `a4776ea57071d36cb22346717a506e3c138e73c5142ee9d8cba567fbf754bb9c`.
The fixture deploys units on a generated Small Large Islands map at
Modern, Medium, Deathmatch, fixed civilizations, 44 PT rate and normal
sight. A scout marks the destination. Carrier fighters and the defenders'
interceptors train at their real bases. Other equipment is placed by
the fixture, including ships already off the beach. Neither side pays
for sailing its escorts into position. The objective is delivery.
Capturing a town and replacing combat losses are separate outcomes.

```sh
git show 4dfeba5537:data/ai/lib/navy.lua > build/old-navy.lua
waves() {
    panel="$1"
    shift
    python3 tools/classic_ai/battles/waves.py --exe "$SIM" --data build/data-root \
        --out "build/waves/$panel" "$@"
}
waves convoys --seeds 3530 3532 3533 3534 3535 3537 3538 3541 --routes sea --prior-navy build/old-navy.lua --defenses none tower subs
waves forces --seeds 3501 3506 3516 --routes sea air mixed --defenses none fighters guns subs battleships
waves shelling --seeds 3501 3506 3516 --routes sea air mixed --defenses guns tower --cover none bombard flank
waves escorts --seeds 3501 3506 3516 --routes air mixed --defenses fighters subs battleships --cover carrier cruisers
waves air_cover --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --routes air --defenses fighters --cover none cruisers carrier
waves sea_cover --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --routes sea mixed --defenses fighters --cover none cruisers
```

The table joins the two cover checks and retains the nine identical
unescorted gun tests once. That leaves 251 crossings and seven skipped
cases. The clock starts when boarding is allowed, after 170 seconds
with fighters or carriers and eleven seconds otherwise. `ms` records
when both tactics stopped or hit the 470 second limit. `first` and
`last` are the first arrival and last increase in the high-water count
on the destination island. `peak` is the most simultaneously aboard.
`halfway` is the first time half the force was within nine tiles of
the rally point eleven tiles inland. Zero means the event did not occur.
Score positions again thirty seconds after completion. `landed` counts
survivors on that island, `assembled` those also near the rally point.
`lost`, `home`, `other` and `aboard` account for all remaining passengers.
`deployed` counts completed escorts, excluding the carrier itself.

## Deciding when to board

[Map by map results](results/classic_pace_island_support.csv)

A smaller landing force showed the same route tradeoff. Seven of eight
new maps had a usable pair of beaches. Each force had fourteen tanks.
Sea used two ships, air three helicopters and mixed one ship and two
helicopters. These are survivors on the target island out of 98.

| Defense | By sea | By air | Mixed |
| --- | ---: | ---: | ---: |
| None | 98 | 98 | 98 |
| Three F-15s | 98 | 41 | 64 |
| Two submarines | 63 | 98 | 70 |
| Two battleships | 14 | 97 | 56 |

A Digital tower makes the timing of naval fire matter. One Trident
started eleven tiles offshore with a spotter already near the tower.
The tower could kill that spotter before the last salvo. The submarine
could finish firing, but the attacker had no current sight of the tile.
Requiring visual confirmation alone ran into the three-minute experiment
timeout in **all 22** submarine trials. The timeout releases the ships in
the fixture so we can measure the rest of the crossing.

In the next trial the attacker watched its own submarines. Once they
stopped attacking a previously acquired tower, it sent one Apache from
the departure island to look. It released the transports only when it
could see the site without the tower. In all 22 trials it got that
confirmation and the scout survived. The defender's independent log of
destruction is available to the scorer only.

| Support and release | Tanks ashore out of 154 | Transports lost | Support ships lost | Median seconds to rally |
| --- | ---: | ---: | ---: | ---: |
| None, immediate | 123 | 11 | 0 | 87 |
| Two Bismarcks, immediate | 153 | 0 | 9 | 99 |
| One Trident, immediate | 146 | 8 | 0 | 94 |
| One Trident, 90 extra seconds | 153 | 0 | 0 | 178 |
| One Trident, confirm with scout | 153 | 0 | 0 | 209 |
| Two Tridents, immediate | 153 | 0 | 0 | 88 |
| Two Tridents, confirm with scout | 153 | 0 | 0 | 161 |

The median includes preparation and uses the games where half the
force reached the rally point. Ten unescorted forces and all eleven in
each other row reached that threshold. The Bismarcks fought in range
of the tower. The Tridents fired from further out. This compares two
deployments, without equalizing hardware costs.

### Fresh maps

Nine of twelve additional maps had suitable beaches. One Trident and
the scout delivered 126 of 126 with no ship losses. Immediate boarding
delivered 119 and lost four transports. The median rally time went
from 104 to 231 seconds. With two Tridents both approaches delivered
126 and lost no ships. The median rose from 105 to 186 seconds.

Try to have a second gun or good current sight when speed matters.
Use the scout when one gun has lost sight and risking the transports
would cost the assault. A surviving fighter or missile battery could
still threaten an aircraft. These fixtures isolate a single shore
defense, supply the hardware and measure the landing. They do not
establish a budget or a win rate for live Classic games.

### Reproducing the support panels

Use the simulator and `waves` function above. The 330 rows include
37 skips on 3556, 3568, 3570, 3572 and 3576. The rows keep the time
of boarding permission (`wait`), the defender's report that the last
defender died (`cleared`), the attacker's decision (`release`) and the
scout order time (`probe`). Absolute times are in milliseconds from
the start of the fixture. Add `wait` to a nonzero `halfway` for time
to rally. The two sides report on different simulation steps, so a
visual confirmation may precede the defender's next report. The early
route panel did not log clearance and leaves that column empty.

```sh
waves routes --seeds 3562 3563 3564 3565 3566 3567 3568 3569 --sizes 14 --routes sea air mixed --defenses none subs battleships fighters
waves development --seeds 3501 3506 3516 --sizes 14 --routes sea --defenses digital tower --cover none bombard flank trident pair
waves early --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --sizes 14 --routes sea --defenses digital --cover none bombard trident pair
waves hold --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --sizes 14 --routes sea --defenses digital --cover none bombard trident pair --preparation 90
waves watch --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --sizes 14 --routes sea --defenses digital --cover trident pair bombard --confirm
waves spotter --seeds 3550 3551 3552 3553 3554 3555 3556 3557 3558 3559 3560 3561 --sizes 14 --routes sea --defenses digital --cover trident pair --confirm --spotter
waves check_early --seeds 3570 3571 3572 3573 3574 3575 3576 3577 3578 3579 3580 3581 --sizes 14 --routes sea --defenses digital --cover trident pair
waves check_spotter --seeds 3570 3571 3572 3573 3574 3575 3576 3577 3578 3579 3580 3581 --sizes 14 --routes sea --defenses digital --cover trident pair --confirm --spotter
```

## Strike aircraft can sink the transports

[Crossings with strike fighters](results/classic_pace_island_strike.csv)

In a Modern island game on 48517, two enemy stealth fighters sank
the two transports of an assault that set out with sixteen passengers.
The F-15 test misses this danger. When planning a naval route, check
whether the actual aircraft can hit loaded ships. When both routes
are exposed, prepare anti-aircraft cover before launching either one.

The defender paid to train three stealth fighters at a working airport.
They began patrolling 30 seconds before boarding. The attacker had
50 tanks and the same three transport options as in the F-15 trials.
Nine of ten maps had usable beaches. Each entry counts tanks alive
on the destination island out of 450 across the same nine maps.

| Cruiser placement | Sea | Air | Mixed |
| --- | ---: | ---: | ---: |
| None | 366 | 418 | 348 |
| One off the beach | 443 | 449 | 442 |
| Two off the beach | 450 | 450 | 450 |
| Two from home, at boarding | 429 | 431 | 419 |
| Two from home, from the outset | 436 | 449 | 450 |

In the single-cruiser runs the escorts lost 22 of 27 ships. In the
two-cruiser beach runs all 54 cruisers and every transport survived.
This concentration of fire also mattered for reusing the fleet.

The last two rows include sailing to the fight. With the early order
the pair reached the vicinity of the beach before boarding in nine of
nine helicopter games and four of nine each with naval or mixed lifts.
An early order does not guarantee coverage. On 3589 a sea landing
still lost two ships with fourteen passengers. Check live positions,
the threat along the route and the destination before committing.

The test isolates strike aircraft. Submarines and shore batteries would
have a chance to kill the cruisers before the transports leave. The
fixture pays for the defending patrol and for any carrier fighters,
places the escort vessels, and supplies the same passengers. These
results motivate testing a two-cruiser purchase and earlier dispatch
in full games.

Use the `waves` function above. The table retains all 15 skips for
3590. In the travel cases, `arrival` is the first game time in
milliseconds with all assigned cruisers simultaneously within eight
tiles of the landing point. A zero means that was never observed or
the ships started off the beach. The three smaller development maps
use fourteen tanks and include carrier fighters.

```sh
waves strike_development --seeds 3501 3506 3516 --sizes 14 --routes sea air mixed --defenses strike --cover none cruisers carrier
waves strike_beach --seeds 3582 3583 3584 3585 3586 3587 3588 3589 3590 3591 --sizes 50 --defenses strike --cover none cruiser cruisers --routes sea air mixed
waves strike_together --seeds 3582 3583 3584 3585 3586 3587 3588 3589 3590 3591 --sizes 50 --defenses strike --cover cruisers --routes sea air mixed --advance together
waves strike_ahead --seeds 3582 3583 3584 3585 3586 3587 3588 3589 3590 3591 --sizes 50 --defenses strike --cover cruisers --routes sea air mixed --advance ahead
```

## A beach requires dry ground

`71dec9666a` corrects the simulator's `ai.shore` lookup. One pathfinding
area can have both an island id and a water body id. The former lookup
could return open ocean as the passengers' destination, or a dry inland
tile with a dry neighbor. The lookup now checks the terrain of **both**
tiles. The beach must be explored, dry and clear of cliffs and space.
At least one cardinal neighbor must be water on the requested sea.
Occupancy, a safe approach and enemy fire remain separate decisions.

The [diagnostic replay](results/classic_pace_island_terrain.csv) uses
two Hard Classic players on Small Large Islands, seed 48517, epoch 11,
Deathmatch. Both columns use the same experimental Lua landing policy
and compare through the 33-minute sample. The first player's force of
five had targeted (83,46). It instead chose (53,71) and reported five
ashore at 32:03. The second player's old destination (65,54) was in the
middle of an 11 by 11 square of deep water. That transport received
235 unload orders and delivered nobody. On the corrected map the AI
declined that crossing because it knew about a gun. Several decisions
diverged before boarding, so this replay illustrates the failure and
the correction without estimating a match win rate.

[Paired trials with 50 tanks](results/classic_pace_island_shore.csv)
use the same Lua convoy on both simulators. In 23 of 24 pairs the same
number of tanks survived on the target island. The exception was 3530
against submarines. The first unload order at 301,745 ms changed from
(69,92) to (66,91), and survivors fell from 22 to 15. In aggregate the
unopposed crossings stayed at 394 of 400, the tower at 383 and two
submarines went from 187 to 180 with 47 hulls lost on either build.
The terrain contract holds independently of which site the convoy
chooses. Reproduce with the same `waves` helper on each side of the
simulator change.

```sh
waves shore --seeds 3530 3532 3533 3534 3535 3537 3538 3541 --sizes 50 --routes sea --defenses none tower subs --cover none
```

## Stay on the right island

An unload is useful only if the troops can fight on the intended
island. Several different errors had been producing the same report.

* In the [first replay](results/classic_pace_island_repeat.csv) the
  second player landed twelve troops on seed 48517 at 853,452 ms.
  The path region under the objective changed and the group asked
  for another crossing **7.2 seconds later**. That ship was gone by
  966,963 ms. `5cd577aa62` keeps the landing while the objective is
  unchanged and the group can still walk to the beach. The first
  1,011 checksum samples and 1,218 commands matched when testing that
  change alone. The troops fought inland. Several still died to the
  defending army.
* The [island trace](results/classic_pace_island_regions.csv) shows
  another failure with the opposite symptom. On 48516 the navy yard
  at (59,65) was a land-class building in water. Its path region 2
  also marked one shore tile at (79,57). Troops landed two tiles
  away on their own island. On 48517 group 33 went from (41,27)
  to (58,45) and reported eleven arrivals when region 13 became 9.
  The terrain island was **4 at both ends**. Those were never eleven
  reinforcements on enemy soil. These diagnostic runs included an
  experimental transport budget and escorts. In this trace a `land`
  event means the ship unloaded, including the return home by group
  43. The board and beach columns distinguish the two trips.
* `fea6c41239` checks the continent manager's land areas on explored
  ground. It keeps naval yards in the threat estimate and in aircraft
  targeting. When picking an objective for an island army it skips
  buildings in water. The boarding shore must match the troops'
  island and the destination must differ. Coastal raids can still
  deliberately use two beaches on the same island. The new
  `army.cross` boarding log includes the two terrain area ids and
  beach coordinates. A zero id indicates unavailable information.

Gunships in a ground group can fly alongside instead of occupying
places they cannot use. The rendezvous first moves an empty transport
and distant walkers toward a common boarding shore. An unload order
stands while the ship closes on its destination. A captured vessel or
passenger leaves the roster, and a failed trip with passengers aboard
gets one return attempt. A new report of a tower able to hurt the
ship can move the destination to a safer beach on the same island.
If none is available, call the trip off before unloading starts.

### Crossing checks

The [same 24 convoy pairs](results/classic_pace_island_convoy.csv)
on the corrected simulator delivered identical numbers in each pair,
with identical troop and ship losses. Use the shore command above with
`--prior-navy` pointing at `data/ai/lib/navy.lua` from `f18041b4e8`.
These fixtures choose a beach and bypass the army's target selection.

For the [full game checks](results/classic_pace_island_expeditions.csv),
run two Hard Classic players with no cheats for 42 minutes from epoch
11, Deathmatch, Large Islands, Small. The simulator was the same PGO
build throughout. Each row is one player. `trips` counts boarding
plans, `units` is their requested passenger total, and `reported` is
what the army believed it had delivered. `proven` counts boarding
plans with two distinct nonzero terrain area ids in the new log.

| Same policy in both seats | 48516 reports | 48517 reports | Trips aborted with no ships left |
| --- | ---: | ---: | ---: |
| Baseline at `f18041b4e8` | 22 | 0 | 4 |
| Rendezvous and guards, original island test | 11 | 11 | 2 |
| Terrain check and coast guard | 0 | 13 | 3 |
| Same terrain check, proceed if every beach is covered | 9 | 7 | 8 |

The intermediate policy is `5cd577aa62`, also tested in each seat
alone after the ownership and timeout checks in `7fdd4bb299`.
`left` changes player one, `right` player two. In the baseline, 20
attempts stopped because of ineligible passengers. None did in the
new pair. The old arrival totals cannot measure the actual gain
because the counting rule changed. On the two runs with the new
test, bypassing the gun check got three more troops ashore but
lost all the ships on five more trips. These two maps illustrate
the trade and do not estimate overall strength. On 48516 a submarine
and a tower both destroyed transports. Suppression and the fleet
budget remain important. These checks do not enable the experimental
budget or helicopter purchases.

## Choosing a crossing from sightings

[Paired ten-map results](results/classic_pace_island_routes.csv) · [Development runs](results/classic_pace_island_sweep.csv)

The [crossing controller](../../data/ai/classic_lua/lift.lua) in
`f2092a4909` takes a real passenger list, available transports, visible
terrain and the player's enemy memory. It asks three questions in order.

1. Can all the troops sail without passing a known threat to transports?
   If so, take ships, including under hostile air cover that cannot hit ships.
2. Can all the troops fly? Require sight of the destination, two friendly
   units in position to fight aircraft, and no known threat to the airlift
   along the corridor. Use this route to bypass a submarine screen.
3. Can both fleets together take everyone? Reserve shipping for units
   that cannot fly. Hold both parties until both have boarded. Recheck
   before departure, and recall aircraft when cover fails. Keep a beachhead
   already unloading. Otherwise wait with the army home.

An early version chose at a fixed time. Against two Nautilus submarines
it sent ships twice in nine tries. Those two trips lost 57 tanks and
13 ships. On 3592 and 3593 contact came about 7 and 12 seconds after
the decision. In `4e2bc76909` wait for contact or a close pass within
four tiles before deciding, with a 90 second limit. On four development
maps this got 200 of 200 tanks across the submarines by air. On one
unopposed mixed crossing 29 tanks had to turn back after the first
patrol ran out of time. Send a relief flight during loading. In
`962ebd39c2` allow an already arriving helicopter to finish while a
single fighter covers the last 14 tiles. With no cover this exception
extends only eight tiles. The beach must still be visible and free of
known threats.

### One or two relief fighters

Each column covers the same ten maps, 50 M1A1s per attempt. Both sides
train aircraft at real airports. Tanks, transports, airfields, defensive
guns and submarines are fixture units. The first two fighters scout.
The airport trains one or two more for relief. The fourth F-15 costs
100 gold and 100 iron. A full fleet has eight sea transports and ten
Chinooks available. A limited fleet has three ships and six Chinooks,
enough for 21 by sea and 29 by air. The controller cannot see the
scenario label.

| Fleet | Known defense | Outcome | Ashore with three fighters | Ashore with four | Friendly fighters lost, three / four |
| --- | --- | --- | ---: | ---: | ---: |
| Full | None | Sail | 498 | 500 | 0 / 0 |
| Full | Three F-15s | Sail | 498 | 497 | 27 / 33 |
| Full | Three 88 mm guns | Sail | 498 | 500 | 3 / 3 |
| Full | Two Nautilus | Fly | 450 | 500 | 0 / 0 |
| Full | Three stealth strike fighters | Hold | 0 | 0 | 6 / 6 |
| Limited | None | Mixed | 442 | 500 | 0 / 0 |
| Limited | Three F-15s | Hold seven times and recall three | 0 | 0 | 24 / 24 |
| Limited | Three 88 mm guns | Hold | 0 | 0 | 2 / 2 |
| Limited | Two Nautilus | Hold | 0 | 0 | 0 / 0 |
| Limited | Three stealth strike fighters | Hold | 0 | 0 | 8 / 8 |

No tanks or ships were lost. Across 100 tests per column 2,608 and
2,500 tanks stayed home or returned. Six and three living tanks were
on neither dry island at the count, including tanks in shallow water.
We give no credit for these. Two Chinooks were lost on a four-fighter
sea operation. Even if the army survives, an unnecessary fight for
the skies can cost more than the extra escort. On 3611 the fixture's
first dock position failed. The scenario now tries the opposite side
once and verifies the fleet before accepting a run.

Use the `waves` shell function above with the same PGO simulator and
separate output directories. The relay panel includes a paid fourth jet.

```sh
waves air_choice --seeds 3610 3611 3612 3613 3614 3615 3616 3617 3618 3619 \
    --sizes 50 --routes choice limited --defenses none subs guns fighters strike \
    --cover airport relay --sweep
```

These are controlled operations. This step tests route selection and
coordination. Production, defense of the home island, and the ability
to win after landing need separate full games.

## Give the runway room

A terminal could fit while its runway overlapped another building.
On 48517 player 2 started at (69,79). The three runway anchors were
(69,77), (69,75) and (69,73). The last overlapped a working tank
factory at (70,73). Leaving the stalled foundation in place in a
diagnostic replay kept the airport at one hit point for over 20
game minutes. Cancelling it normally let Classic pick the very same
site again.

Lua site search, placement checks and actual orders now check all
four sections using the same geometry as construction. A friendly
factory is a blocker even when idle. The ring search keeps looking
after a failed candidate. This is shared AI placement code. The
comparisons below are Classic against Classic.

[Paired airport orders and losses by seat](results/classic_pace_island_airports.csv)
on Small Large Islands, Deathmatch, Hard, Atomic Age Modern to Space,
no cheats. Four 25-minute games used the default scripts (48516,
48520, 48524, 48525). Two 30-minute games used an experimental landing
purchase policy (48517, 48521). Each pair used the same setup and
byte-identical script manifests on two PGO builds. Every pair's
first differing tick sample brackets the first airport order.

| Policy | Check | Starts | Stalls | Lost unfinished | Seats with orders | Orders accepted |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Default | Terminal | 69 | 55 | 57 | 5/8 | 97 |
| Default | Whole strip | 10 | 0 | 0 | 8/8 | 121 |
| Pilot | Terminal | 24 | 20 | 21 | 2/4 | 11 |
| Pilot | Whole strip | 6 | 0 | 0 | 4/4 | 27 |

Stalls count log events. Losses include deliberate cancellations.
Refunds make starts a poor estimate of spending. Orders are accepted
training requests tied to an airport ID. They do not prove takeoff,
delivery or a win. The pilot placed only one transport order even
with the fix, so we still need to check how the strategy spends.

## Keeping the gun after an upgrade

On 48520, group 47 of player 2 picked up ten troops in two
helicopters during a full Modern island game with the purchase and
flight pilot. A Howitzer (33554681) upgraded into a Paladin (33554946)
while the group was boarding. The formation refreshed its ID. The
transport still reported the original one on arrival. Classic issued
a stop and released the Paladin as if it had been left at home.

The [arrival check](../../data/ai/lib/groups.lua) now compares the live
unit behind each ID. The [regression](../../tools/classic_ai/transport_capacity_tests.lua)
covers both update orders and still releases someone left behind.
Sea raids use this same arrival check. This change does not enable
the purchase pilot.

In the paired replay the first different sample was at 1,587,379 ms,
immediately after the stop disappeared at 1,587,266 ms. Ten made it
ashore both times. In the minute after unloading, nine disappeared
from the original force and all ten from the corrected one. The old
stop had let the gun stay back and fire while the rest moved into
tower range. This is a membership fix. Keeping the gun back with
an escort needs an explicit tactical order.

## Give the screen time to win

In one 3613 crossing we saw strike aircraft, declined both routes
and finished scoring before the escort brought down the last attacker.
The convoy had a reason to hold at home. It needed another look after
the fight.

Run the [same 60 situations three ways](results/classic_pace_island_screen.csv).
Each has 50 tanks and four paid fighters. Keep parked jets in reserve.
Use ten seeds per defense, each with a choice of two complete fleets or
a smaller fleet that needs ships and helicopters together. The first
two variants add two cruisers at home and send them ahead. The third
tests the same review without those ships.

* **First** decides once on contact or arrival.
* **Review** checks the available seats and current sightings again
  while no complete route is available. Stop at the original sweep
  deadline, up to 90 seconds after scheduled boarding. Never board
  an unsafe route on timeout.
* **Jets** repeats Review with just the jets.

| Enemy | First landed | Review landed | Jets landed | Fighters lost, First / Review / Jets | Cruisers lost, First / Review |
| --- | ---: | ---: | ---: | ---: | ---: |
| Strike aircraft | 150 | 999 | 450 | 3 / 5 / 21 | 0 / 0 |
| Fighters | 497 | 597 | 499 | 34 / 34 / 40 | 0 / 0 |
| Submarines | 500 | 500 | 500 | 0 / 0 / 0 | 23 / 23 |

Each cell for arrivals has 1,000 possible passengers. No tank or
transport ship died in these 180 trials. Each cruiser variant lost
one helicopter to fighters. The count includes aircraft waiting at
home. A hold scores much earlier than a landing, so the escort losses
are costs observed up to each operation's end. Compare arrivals and
timing as well as casualties.

The cruiser variants had the same initial decision time on all 60
pairs. On all 17 blocked strike encounters the defender reported the
last plane gone by Review's final decision. That report is a scoring
check. Only sightings available to the attacking AI affect orders.
Median extra wait on those 17 was 28.6 seconds. Ten sea and ten mixed
crossings went ahead. One tank was alive outside dry land. Against
fighters all ten full convoys went by sea. Of the ten smaller groups
two landed, five recalled and three held.

With submarines offshore, only the complete helicopter fleets could
cross. They delivered all 500 in every variant. The cruisers were
expensive and unnecessary here. A known submarine should change the
escort plan as well as the choice of transport.

Use the `waves` function above with the following arguments.

```sh
screen_games() {
    waves "$1" --seeds 3610 3611 3612 3613 3614 3615 3616 3617 3618 3619 \
        --sizes 50 --routes choice limited --defenses strike fighters subs \
        --cover relay --sweep --reserve "${@:2}"
}
screen_games first --cruisers
screen_games review --cruisers --recheck
screen_games jets --recheck
```

## Combined landings during a game

Starting in Modern on island Deathmatch maps, Classic can now
commission one crossing at a time. [Strategy](../../data/ai/classic_lua/strategy.lua)
chooses the objective and the route. [Purchasing](../../data/ai/classic_lua/purchasing.lua)
pays for transports, helicopters, fighters, cruisers and missile
submarines through the ordinary economy. No scenario units are
granted in the game runs below.

* Give a complete convoy a clear sea lane even if the air is contested.
  Check the actual channel for threats. A gun on the coast can be a
  target for supporting fire before the transports leave.
* To fly, require a visible landing zone, at least two nearby ships
  or aircraft capable of engaging fighters, and no known enemy
  that could shoot down the helicopters along the
  route. Check again while airborne. A complete flight can look for an
  alternative beach on the same island.
* If neither can carry the force alone, use both when both routes
  qualify. Assign each passenger once. Both groups aim for the same
  beach. If conditions change, recall endangered transports without
  pulling troops already ashore back across the water.
* An available destroyer screens the approach. Do not commit cruisers to a
  known submarine contact just to get more air cover. On land,
  available missile submarines can engage visible anti-tank guns or
  artillery near the troops. A home emergency can reclaim the escort.

### Ten Modern island games per version

Both seats play the same version of Classic. Use Hard, Small, Large
Islands, Modern, Deathmatch, two players, 45 game minutes, no lobby
cheats, no profiler. Keep the same ten maps across all four versions.
The results measure what Classic actually organizes and lands. Both
sides changed together, so this cannot give a head-to-head win rate.

| Version | Maps with army landings | Orders to board | Troops assigned | Waves ashore | Troops ashore | By helicopter | Separate sea raid troops |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `cccb322ebd` before | 3 | 8 | 38 | 4 | 19 | 0 | 9 |
| `ba3907e5e6` route planning | 1 | 16 | 172 | 3 | 31 | 10 | 22 |
| `dc46c04303` naval screen and fire support | 2 | 20 | 216 | 3 | 36 | 24 | 11 |
| `d1b75465b9` yard placement and arrival tracking | 4 | 17 | 181 | 5 | 60 | 17 | 0 |

The last version paid for 43 transport helicopters, 30 fighters and
20 missile submarines. Five of the 12 missile submarine losses were
to towers. Ship and passenger orders can recur after a recall. Count
confirmed landings separately. A force can still be crossing at the
cutoff. The independent sea raid controller reports its own arrivals.

At minute 22, the yard placement test on these maps (`1f2213abc5`
and `fbfb2860f2`) had 17 of 20 towns start yards in each version.
Median first site time was 8:53 in both, counting missing starts at
the cutoff. Orders and actual launches were 128 and 121 before,
135 and 133 after. Trident orders and launches rose from 18 and 16
to 20 and 20. Count new hulls only, excluding swaps and fishing boats.
The number of towns still waiting for their first battery four minutes
after payment fell from three to one.

### What happened to those sixty troops

| Seed and player | Force | Losses | Enemy combat units / completed buildings in five minutes |
| --- | --- | --- | --- |
| 48517 second | 16 marines, 5 Leopards by sea | All in 48 seconds | 0 / 0 |
| 48517 second | 8 heavy mortars, 1 Furies by sea | All in 35 seconds | Recording ended after 44 seconds |
| 48525 second | 9 by air, including 4 heavy mortars | All in 65 seconds | 1 / 0 |
| 48528 second | 8 by air | 5 in five minutes | 12 / 3 |
| 48532 first | 10 Minotaurs and 3 Gladiators by sea | All in 159 seconds | 34 / 0 |

The first beach on 48517 had no covering fighters when the ships
left. Leopards killed nine attackers and Spectres killed eight.
A tower and a Trident killed all nine on 48525. On 48532 the
Minotaurs and tanks killed 17 Thors, 16 marines and one tank before
they were wiped out. On 48528, one early arrival fought and died
before the last aircraft unloaded. Retain the IDs reported by each
aircraft to avoid losing that arrival from the roster.

Of the 51 soldiers with a full five minutes of follow-up, 48 died.
The last nine on 48517 died before recording ended, bringing the
confirmed total to **57 of 60**. This is the next tactical problem.
A safe approach can still leave the army exposed to a counterattack.

[Individual games](results/classic_pace_island_modern.csv) ·
[Crossings including holds and recalls](results/classic_pace_island_orders.csv) ·
[Shipbuilding](results/classic_pace_island_yards.csv) ·
[Order and casualty reader](../../tools/classic_ai/crossings.py)

The reader follows actual passenger IDs through equipment swaps.
For old logs it only uses the march roster when the counts match
and there were no attachments or escorts. A blank field means the
log lacks that observation. The fixed windows require a sample at
or beyond the boundary. `observed_lost`, `wiped_ms`, `casualties`
and `killers` retain confirmed deaths in the first five minutes even
on shorter recordings. `wiped_ms` is elapsed time since the landing.
For enemy losses use the last attacker in combat death and completed
building records. Do not credit the offshore escort or infer citizen
kills from a nearby battle.

### Check the choice of route with fifty tanks

[Controlled battles](results/classic_pace_island_choices.csv) use
the movement controllers in `d1b75465b9` with supplied units.
On 3621 and 3622 all fifty tanks went by ship against fighters
and all fifty went by ten Chinooks against submarines. Both small
fleets landed all fifty using both routes on an open coast and
after the strike aircraft cleared. Against fighters, one small
fleet held and one recalled. The small fleets also held against
submarines and anti-aircraft guns. Of twenty trials, fourteen
delivered all fifty, one recalled and five held. No transport was
lost. Five cruisers and eleven fighter escorts were lost. Seed 3620
had no suitable pair of beaches and is retained in the file.
None of the ten ordinary games showed a mixed landing yet.

Use the earlier `waves` helper with these arguments.

```sh
waves choices --seeds 3620 3621 3622 --sizes 50 --routes choice limited \
    --defenses none subs fighters strike guns --cover relay --sweep --reserve --cruisers --recheck
python3 tools/classic_ai/crossings.py game.log > crossings.csv
```

For the ordinary matches, run the snippet below from
`tools/classic_ai` with the selected version's `classic_lua`
directory at `sources/prior`. Provide the simulator and the staged
game data as in [coverage testing](CLASSIC_COVERAGE.md).
The original PGO simulator SHA-256 was
`99086226702a0fcb841e9db03b45f05c494c5eaa8ec4c7d2720df1d2ed2f8586`.
Some of these seed numbers also have unrelated presets in that
tool, so the explicit game settings matter.

```python
from pathlib import Path
from types import SimpleNamespace
import coverage_check as cc

opt = SimpleNamespace(sources=Path("sources").resolve(), output=Path("results").resolve(),
                      exe=Path("ee-sim").resolve(), prior_exe=None, data=Path("data-root").resolve())
for seed in (48516, 48517, 48520, 48521, 48524, 48525, 48528, 48529, 48532, 48533):
    cc.STARTS[seed] = cc.FLIGHTS[48511]._replace(minutes=45, resources="Deathmatch")
    if cc.run(opt, seed, "prior", False):
        raise RuntimeError(seed)
```

See [fighter withdrawals, ground air defense and 16 paired island starts](CLASSIC_BEACH_SCREEN.md) for losses in the first five minutes ashore.
