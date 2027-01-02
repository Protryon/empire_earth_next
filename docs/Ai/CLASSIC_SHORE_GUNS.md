# Battleships against a guarded beach

An army should try another beach first. If all the nearby sites are
covered, bring a fleet to clear one, keep the troops on land and
probe the coast again. `613f26f4fa` makes that an option in any
mode with a sea crossing. A viable helicopter route in a coordinated
Deathmatch expedition can still bypass the guns. A landing already
underway keeps its own return and diversion rules.

## How the orders work

* [Purchasing](../../data/ai/classic_lua/purchasing.lua) reserves
  room for training, uses the usual payment and affordability checks,
  and gives a standard island transport shortage priority. From Copper,
  a player with a sea transport and 12 troops can fund up to four
  battleships through this rule. Older hulls and ships under construction
  count. With three or more it tries the current class's range improvement.
  Other fleet purchases are still possible. A home alert stops these
  purchases and cancels pending fire support.
* [Strategy](../../data/ai/classic_lua/strategy.lua) and the
  [army](../../data/ai/classic_lua/army.lua) request one detachment
  after [the coast search](../../data/ai/classic_lua/coast.lua)
  fails to find a safer site. Recheck the coast before boarding.
  Losing the ships or running out of time gives up this crossing.
  Falling tower health can extend the five-minute allowance up to
  ten minutes. Repeated damage to the same previously repaired HP
  cannot renew it.
* [Fire control](../../data/ai/classic_lua/shore_guns.lua) chooses
  up to six warships on that body of water. It estimates damage using
  current attack, reload, [weapon multipliers](CLASSIC_NAVAL_COUNTERS.md)
  and likely time under fire. It borrows from the general fleet and
  ordinary naval groups. Transports, allied aid missions, dedicated escorts and
  wonder missions stay separate. These ships assemble on explored
  water. All can go immediately once together, or at least three
  quarters after a minute. The initial version cancelled after 100
  seconds without that quorum. In `2e18c182ca` two thirds (at least
  two ships) can commit after 100 seconds. A smaller group can keep
  closing until it stops making progress for 35 seconds or the crossing
  expires. Ships return to ordinary service on cancellation or boarding.
* One ship can shoot a [visible active repairer](CLASSIC_NAVAL_COUNTERS.md#spotting-repairs)
  within its own range. An existing shot gets priority, then the
  quickest estimated kill. The last gun stays on the tower. A ship
  with a repair target is reassigned when the worker stops, changes
  buildings or leaves reach. A stale tower ID under fog allows a
  scouting approach on the same sea. Only a sighting supplies a new ID.
* In the revised version a ship at or below half health that just
  took a hit from the tower can move out of reach. This requires
  at least one tile of range advantage, another ship in the group
  and a tower with at least a fifth of its HP. Give the ship six
  seconds to move. Leave the others in action.

Use `army.shore` for the site check, `coast.fire` for the assigned
hulls, `coast.ready` for the assembly, `coast.volley` for firing
or scouting, `coast.seen` for health and `coast.resume` for a new
boarding attempt. `coast.crew` records an accepted attack order.
`coast.keep` records leaving an existing target in place. `coast.pull`
records a move under fire and `coast.stall` a failed assembly. An order,
a hit, a tower lost and a transport reaching land are separate events.

## Controlled repair test

[192 fights](results/classic_pace_shore_guns_fights.csv) on four
Large Islands maps. Each starts with four battleships against one
tower, two or five tiles inland. A scout gives the attacker a sighting
before the fleet departs. The defender sends zero, one or two workers
when the tower falls below 85% health. The two approaches are a
known ID with base range, and an artificially expired ID after losing
sight with two ship range improvements against one on the tower.
Changing both together tests robustness and cannot isolate the value
of the upgrades alone.

The [runner](../../tools/classic_ai/battles/shore_battery.py) uses
the [real order loop](../../tools/classic_ai/battles/shore_battery.lua)
and removes just the decision to interrupt repairs for the control.
It checks both deployments and the live range and health readings,
matches each new shot to a command for a worker currently repairing
that tower and keeps existing orders separate. Both sides use normal
fog in these drills. Standard Classic retains its existing
`sees_all=1` in the full games. All purchases still cost resources.

| Case | Pairs | Towers destroyed, focus → interrupt | Ships lost | Workers lost |
| --- | ---: | ---: | ---: | ---: |
| No workers | 32 | 28 → 28 | 9 → 9 | 0 → 0 |
| Bronze with repairs | 32 | 8 → 19 | 29 → 14 | 16 → 30 |
| Middle with repairs | 32 | 11 → 16 | 5 → 9 | 20 → 26 |
| Both eras with repairs | 64 | 19 → 35 | 34 → 23 | 36 → 56 |

Of the 64 pairs with crews, 18 gained a tower kill, two lost one
and 44 tied. The mean gain was 0.25 towers and the median zero.
Measured increases in tower health fell from 106,914 to 65,630 HP.
This misses repairs between samples that also include damage.
Ships saw a repair in 53 trials. There were 102 explicit orders in
44 fights and four decisions to keep existing fire in two fights.
Every no-worker pair kept identical outcomes. The extra ship losses
in Middle warrant a look at tower return fire.

```sh
python3 -IB tools/classic_ai/battles/shore_battery.py \
  --data "$DATA" --exe "$SIM" --out build/shore-battery
```

Use a simulator built with `5220baf754` or newer. Preserve the
`summary.csv`, traces and startup logs. The `ms` column ends on
tower loss or the last sample, relative to the scheduled launch.

## What the last ship should do

The first tests exposed ships to return fire while repairs prolonged
the fight. Withdrawing at 75%, 50% or 33% HP on the 64 repair cases
gave 33, 38 and 34 tower kills and four, zero and six ship losses.
We chose half health, then checked four more maps. Each run depends
on the map geometry, depth, upgrades and repair work. These cases
do not represent 128 independent maps.

The [second table](results/classic_pace_shore_guns_crews.csv)
contains three policies on each setup. `stay` can interrupt repairs
but cannot pull a damaged ship back. `focus` can pull back but leaves
the repair crew alone. `interrupt` has both options. We ran that
policy twice on each setup and checked every field before retaining
one row. `pulled` counts accepted moves under fire.

| With repairs | Pairs | Towers destroyed | Ships sunk | Workers killed |
| --- | ---: | ---: | ---: | ---: |
| Development, focus → both | 64 | 24 → 38 | 10 → 0 | 41 → 61 |
| Four more maps, focus → both | 64 | 11 → 29 | 8 → 4 | 30 → 53 |
| Development, stay → both | 64 | 35 → 38 | 23 → 0 | 56 → 61 |
| Four more maps, stay → both | 64 | 28 → 29 | 32 → 4 | 53 → 53 |

With pulling back available, targeting a worker gained a tower
in 34 cases, lost one in two and tied 92. Mean gain +0.25, median
zero. With worker targeting available, pulling back gained a tower
in seven cases, lost one in three and tied 118. Mean gain +0.031,
median zero. Fewer ships sank in 46 cases and more in one.
All 64 cases with no workers were unchanged by the targeting rule.
Pulling back in those cases saved 20 ships, with 54 towers down
either way.

The defender has a reason to send one worker. Against both options,
of 64 towers per crew size, 54 fell unstaffed, 38 with one worker
and 29 with two. The second worker cost 40 extra civilian deaths
across these tests. Crews started within two tiles. The experiment
omits the danger of a long walk from a mine.

Run the command above on `2e18c182ca` in separate directories for
`--control focus` and `--control stay`, each with
`--seeds 3534 3535 3537 3538 3541 3501 3506 3516`. The earlier
192-fight table uses `613f26f4fa`. A full-game test caught an
intermediate version saving a floating-point rally distance.
Those runs were discarded. The corrected version saves integers.

## Island development games

[Per-seat results](results/classic_pace_shore_guns_screens.csv) at
200 game minutes use the [four fishing maps](CLASSIC_ISLAND_FISHING.md#earlier-probes),
including the game 9 lobby with Classic playing Blue. We changed
all players together. The 11 seats interact and the maps were used
for development. This screen checks the orders in live play.

| Version | Missions | Ships assigned / sunk | Finished towers / foundations destroyed | Guarded stops | Landing reports / troops | Metal spent | Epoch sum |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `0d14565edd` | 0 | 0 / 0 | 0 / 0 | 45 | 32 / 426 | 520,759 | 89 |
| `613f26f4fa` | 14 | 35 / 17 | 0 / 0 | 43 | 30 / 384 | 488,739 | 85 |
| `2e18c182ca` | 12 | 35 / 15 | 3 / 2 | 37 | 37 / 418 | 505,757 | 87 |
| `9a3be5c0e4` | 12 | 37 / 20 | 2 / 1 | 42 | 35 / 445 | 503,281 | 87 |

Count each crossing that requested fire support once, including
its replacement ships. Attribute hits and kills by that detachment
on designated targets until boarding resumes or the attempt ends,
plus five seconds for projectiles. Sunk ships include other causes
during the same exposure. Only the last two columns on landings
in the CSV count all `army.cross landed` reports and troops. Of
445 in the last run, just **one** was on a crossing that had called
in the guns. The fleet has demonstrated it can destroy a blocker.
It has yet to turn that into reliable follow-through. No escort
ordered fire on an active repairer in these four games per version.

One failed order was especially misleading. On the game 9 map
a tower fell at 6,211,007 ms. After another 171 ms the coast report
still named that tower and the next shot was refused. `9a3be5c0e4`
gives a just-damaged target one fresh coast check in this case.
The guns then engaged a second tower. The landing was still unsafe
and the transports stayed out.

Metal spent here is gold and iron deposited plus starting metal
less stocks. Army strength at the cutoff fell from 44.66 million
to 30.07 million in the final comparison. Enemy kills of land
workers fell from 438 to 326 and fishing losses from 258 to 227.
The small net change in troops landed masks very different games.
Keep the ability to clear defended beaches, track its fleet cost
and test transport allocation separately.

## One transport per job

An empty deck can already be booked. A transport can also change
unit ID between selection and pickup when the player upgrades it.
In `35a12d7afc`, [dispatch](../../data/ai/classic_lua/dispatch.lua)
checks the current voyages of worker ferries, raiders and every
army group. It resolves their IDs through `ai.unit` before offering
an empty ship to anyone. The reservations come from the plans
themselves, so two requests in the same update see each other.
A raiding party on land must request fresh ships to come home.

The [transport tests](../../tools/classic_ai/naval_transport_tests.lua)
exercise these cases. For a live example on 67026, seat one
sent a miner to gold patch 45 at 4,212,188 ms. Ship 16777611
upgraded to 16777861. The army selected the same ship during
boarding, the worker trip failed and ten of 16 soldiers reached
their destination. With dispatch tracking that booking, the worker
arrived at 4,404,050 ms. The army used 16777862 and 16777887 and
landed all 16 at 4,538,456 ms, 24.6 game seconds earlier.

We compared `9a3be5c0e4` with `35a12d7afc` on the same four maps.
[Worker trips](results/classic_pace_transport_trips.csv) join
`ferry.start` with `ferry.landed` or `ferry.aborted`. The ship
column tracks the original hull across upgrades. Check every
accepted load against the size of the reserved party and the
first passenger. The earlier logs only establish a lower bound
on conflicts. The revised `army.cross` and `sea.raid` records also
list transport IDs at boarding and pickup. Release the reservation
on a landing, return, cancellation or loss of the group.

| Through minute 200 | Before | Shared dispatch |
| --- | ---: | ---: |
| Worker trips | 127 | 118 |
| Landed / failed / in progress | 79 / 45 / 3 | 73 / 44 / 1 |
| Overlapping loads detected | 3 | 0 |
| Workers ashore / sent to gather | 252 / 229 | 250 / 230 |
| Army troops ashore | 445 | 443 |

All three conflicts were on 67026. The other three maps had
the same worker journeys on both sides. The new logs also showed
17 worker departures with an army or raid already using ships.
None reused a reserved ship. The [seat totals](results/classic_pace_transport_screen.csv)
show a small decline in metal spent (503,281 to 501,625) and a
drop in land worker losses (326 to 314). These are development
games. Keep the allocation fix and investigate failed embarkation
and actual deposits separately. An accepted gather order says
nothing about a crew surviving its first trip to the store.

## Keeping a group through an upgrade

A frigate disappeared at 7,130,018 ms in a simulation on the game 9
map. Its group dissolved. Just 171 ms later the replacement was
published and the next lookup by the old ID showed a live frigate
with 625 HP. The player roster still contained the retired unit
during the gap. Its replacement already had a position, owner
and health but no public ID.

`d6f4e9af14` keeps [the owner's reads](AI_LUA_UNITS.md) consistent
through this interval, including land units. The usual swap notification
still updates groups, transfers the held entry and forwards IDs.
Actions and enemy sight use their ordinary checks.

[The upgrade test](../../tools/classic_ai/battles/upgrade_roster.py)
starts in Stone with one held war raft and the [prerequisite buildings](../../tools/classic_ai/battles/upgrade_roster.lua).
Pay for Copper and the frigate upgrade. Vary the research start
time over 13 games to sample different alignments of the simulation
and AI callbacks. In the earlier simulator five of these runs had
a missing ship during an update. In the corrected simulator the same
five read the new class under the old ID. All 13 kept a single ship
with positive health and strength through the upgrade. In the first
case the owner could read it at 160,396 ms and had the new ID at
160,623 ms. This test isolates the handoff. An entire game can
diverge on a much earlier upgrade.

```sh
python3 -IB tools/classic_ai/battles/upgrade_roster.py \
  --data "$DATA" --exe "$SIM" --out build/upgrade-roster
```

## Late-game construction budget

On the high-resource Small Islands map 68514, player one in
`613f26f4fa` exceeded the two-million-instruction limit at
15,221,168, 15,251,948, 15,282,728 and 17,062,868 ms. These were four
failed updates in one match. The simulation reached its time limit.
Keep the failure in the independent results.

A diagnostic replay that logged `ai.used()` at each strategy and
purchasing stage matched all 21,096 recorded ticks, including the
four failures. The first three were 30.78 game seconds apart.
On the first, the economy used about 726,000 instructions and
military orders 457,000. Construction began at 1,765,000, then took
another 227,000. Research hit the limit. On the fourth failure the
search for a tower site itself crossed the limit.

`eec7ffb534` checks the remaining budget in [the purchasing step](../../data/ai/classic_lua/purchasing.lua).
Above 80% used, leave the construction queue due for the next
update. Check again before planning walls and defer them above 85%.
Emergency production and upgrades still run first. Research and
maintenance can still use the remaining time. The engine limit stays
at two million. [The test](../../tools/classic_ai/purchasing_tests.lua)
exercises all three paths including a construction pass that uses
enough budget to delay walls.

Replaying the original matchup with only these two checks added to
`613f26f4fa` reached 300 minutes without a Lua error. The first tick
difference occurred at 13,426,466 ms, before the first failure.
This is a separate regression run. It does not replace the original
observation or prove that later decisions followed the same path.

Two more diagnostic replays isolated the failing updates.

* Enable the guards only from 15,221,168 ms. At the first
  failure construction saw 1,765,905 instructions used and waited.
  One update later the count after site and wall planning was
  1,087,426. The recorded ticks remained identical through all
  three early incidents. The first change was at 15,346,796 ms.
  This run reached 300 minutes with no Lua errors.
* Enable the guards only from 17,062,868 ms. The first three
  failures reproduced as expected. At the fourth update
  construction saw 1,692,925 used and waited. The update completed
  and the following one used 1,283,104 through wall planning.
  All 21,096 recorded tick lines matched the original. The three
  earlier errors still fail validation for that diagnostic run.

## Independent match plan

Freeze `0d14565edd` and `613f26f4fa` on the same profile-guided
simulator. Keep every seed 68501–68516. Use the [island pace design](CLASSIC_ISLAND_PACE.md#independent-match-plan)
with two Medium balanced Classic players from Prehistoric. Each block
of four alternates Large Low, Small High, Large High, Small Low.
Use Small maps for the first and fourth blocks, Medium for the rest.
Run the earlier policy against itself, then change each seat separately.
Keep both civilizations and their bonuses fixed on a map. Stop at the
result or 300 game minutes.

Compare first landings and troops ashore, guarded approaches,
tower losses and the survival of the landed force five minutes later.
Track resource levels separately. Report wins, losses and games still
open, epoch timing, productive spending, metal, worker losses and
military exchange. Keep means and map medians separate. A tactical
gain can coexist with a weak economy or a failed follow-up attack.

Run a second set of the 32 substitutions on these same baselines
with `2e18c182ca` to measure the revised assembly and withdrawal.
Report both policy comparisons. The two sets reuse the same maps
and opponents and are dependent. The earlier four-map screens with
all seats switched together guide development only.

## Independent results

Both versions put more troops ashore in total. On the median map
the gain was about one soldier per changed seat. The clearest gain
was military exchange. In the revised version the AI lost less
military capital while its opponent also lost slightly less. It
still struggled to keep a landing force alive on High starts.

All 80 games reached the 300-minute limit, with no wins or losses.
The 16 controls and 64 substitutions use the profile-guided simulator
at `5220baf754`. This holds the upgrade behavior fixed before the
later roster, ferry, tower repair and construction fixes. Standard
Classic used its usual vision and garrison settings with full prices,
zero resource bonus and no lobby cheats. Bronze times agreed in every
pair. All 32 seats reached Renaissance on each policy. At the limit,
14, 13 and 14 had reached Space, in the order shown below.

| Total over 32 seats | Prior | First | Revised |
| --- | ---: | ---: | ---: |
| First landings per group and objective | 106 | 123 | 121 |
| Troops on first landings | 1,561 | 1,786 | 1,824 |
| Distinct arrivals across all unloads | 1,481 | 1,763 | 1,801 |
| Known artillery on first landings | 79 | 83 | 90 |
| Troops observed for five minutes | 1,545 | 1,733 | 1,771 |
| Alive five minutes later | 450 | 348 | 410 |
| Of the lost, killed by towers | 394 | 406 | 407 |
| Enemy units killed by those forces | 665 | 906 | 953 |
| Enemy buildings destroyed | 112 | 105 | 112 |
| Attempts ending at a guarded beach | 216 | 186 | 192 |
| Land workers killed in combat | 1,928 | 2,218 | 1,912 |
| Boats lost to enemies | 1,195 | 1,119 | 1,120 |
| Metal delivered | 3,147,747 | 3,213,636 | 3,181,796 |
| All deliveries less final stores | 6,648,180 | 6,806,918 | 6,686,843 |
| Charged purchases | 7,466,984 | 7,656,366 | 7,512,766 |
| Military replacement cost lost | 1,340,895 | 1,212,245 | 1,227,135 |
| Enemy military replacement cost lost | 1,340,895 | 1,351,270 | 1,313,580 |

Use [the crossing records](../../tools/classic_ai/crossings.py)
to count a group's first landing at each objective. Every first
landing had an arrival roster. Twenty-two control arrivals had an
unknown class. A soldier can appear at more than one objective.
The distinct count follows identities through upgrades and includes
later trips. Only complete windows enter the five-minute counts.
On Low, survivors went from 238 to 239 and 248. On High they went
from 212 to 109 and 162. There were more enemy unit kills on High
(387 to 586 and 570) but fewer buildings down (56 to 38 and 40).

| Bombardments | First | Revised |
| --- | ---: | ---: |
| Crossings that assigned guns | 69 | 67 |
| Ships selected, unique within crossing | 202 | 197 |
| Ships lost on assignment | 113 | 137 |
| Lost before first accepted attack or scouting order | 40 | 46 |
| Ships lost to towers | 62 | 67 |
| Blocking towers destroyed by assigned ships | 14 | 18 |
| Orders to shoot a repairer | 1 | 0 |
| Crossings resuming / boarding / landing | 7 / 6 / 3 | 11 / 10 / 6 |
| Soldiers landing from those crossings | 32 | 100 |

Stop attributing combat to the ships five seconds after resuming
or ending a crossing, whichever happens first. This allows shots
already in flight. The only explicit repairer attack was on 68514
in the first version. The isolated drills establish what to do
when a worker is exposed. They do not explain the full-game gain.

### How broadly did it help?

Average the two seat differences on each map, then compare the 16
maps. The numbers below are per seat. The intervals resample whole
maps 10,000 times with seed 48001 using [the release panel](../../tools/classic_ai/release_panel.py).
They are descriptive across many related metrics. The adjusted
exchange weights military losses by the opponent's share of the
two economies, using deliveries less all final stores for each.
The raw measure prices the units directly. Charged purchases can
use starting resources, which are absent from deliveries.

| Change vs prior | Mean | Median | Maps up / even / down | 95% interval for mean |
| --- | ---: | ---: | ---: | ---: |
| First, troops ashore | +7.03 | +1.25 | 8 / 1 / 7 | −8 to +23 |
| Revised, troops ashore | +8.22 | +0.75 | 8 / 1 / 7 | −8 to +25 |
| First, military exchange | +4,345 | +4,598 | 13 / 0 / 3 | +2,257 to +6,361 |
| Revised, military exchange | +2,701 | +2,920 | 12 / 0 / 4 | −1,152 to +6,318 |
| First, adjusted exchange | +5,328 | +3,726 | 15 / 0 / 1 | +3,070 to +7,830 |
| Revised, adjusted exchange | +3,157 | +2,868 | 13 / 0 / 3 | −1,194 to +7,170 |

The four failed updates on 68514 are marked in the first seat
table. Removing that entire map gives a mean raw gain of 4,858
and an adjusted gain of 5,865 in the first comparison. The revised
games had no Lua errors. Keep both results and the original sample.
The revision completed more contested landings at higher fleet
cost. The next tactical questions are how to avoid losing ships
to another tower and how to sustain the troops ashore.

* First version [seats](results/classic_pace_shore_guns_initial_seats.csv),
  [map effects](results/classic_pace_shore_guns_initial_effects.csv)
  and [ages](results/classic_pace_shore_guns_initial_advance.csv)
* Revised version [seats](results/classic_pace_shore_guns_revised_seats.csv),
  [map effects](results/classic_pace_shore_guns_revised_effects.csv)
  and [ages](results/classic_pace_shore_guns_revised_advance.csv)
