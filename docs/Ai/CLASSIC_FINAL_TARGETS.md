# The last opponents on the shore

The [method review](CLASSIC_METHOD_REVIEW.md) asked why apparent
wins stay open. [3047 had nine warships](CLASSIC_GENERATIONS.md#what-kept-3047-alive).
In the [December release games](CLASSIC_RELEASE_2026_12_28.md#why-games-stayed-open),
48017 seat two actually went more than an hour with the opponent
out of buildings and eleven living Emissaries.

## How common is this?

For each clean game, take the final run of 30-second censuses
starting after minute three with no buildings or unfinished sites
on one side and at least one citizen, boat or military unit at the
first sample. Report time from that sample to the result. This
misses short gaps between censuses and understates the full delay.
Count the simulation's own winner only.

Of 159 games, 31 had such a finish across 17 maps. After merging
identical simulations on each map, 24 distinct games remained.
In 22 the subsequent recorded unit deaths on that side were all
warships. The other two had an Emissary or Priest. Eighteen took
at least a minute, eleven at least five minutes and five at least
ten. This describes **finished** games. The 48017 extension above
begins after the registered cutoff and falls outside these counts.

Inspect both delays over 30 minutes as separate development cases.
On 48008 a Barbarian killed the Emissary after 2,004 seconds.
On 48010 a submarine sank the Copper galley after 4,413 seconds.
Both delays run through the engine result, which falls slightly
after the final kill.

## Development on 48017

The restored game at 18,180,012 ms matched the original for 1,500
simulation checks through 19,440,012. The ship in the home guard
was a battleship. A frigate sailed past the shore. The enemy units
were visible on some passes and on different land from the army.
They can keep the player alive and the frigate can damage them.

* Sending the battleship to the water by the first remembered enemy
  left it offshore without a kill in the next 15 minutes.
* Ordering the nearby frigate to attack visible opponents killed ten.
  The last escaped while it pursued another target. Resuming patrol
  when idle let it find the last one and win in 215 seconds. This
  diagnosis picked the ship from the replay.
* The frigate was missing from Classic's scout list. Adding it back
  by hand on the checkpoint without changing the attack rule gave
  zero kills in 21 minutes. With a pilot for shooting from patrol,
  the restored scout finished in 157 seconds. Check the real scout
  assignment from the opening before accepting this result.

## Fresh check plan

Keep two questions separate. Can an upgraded explorer still be
accounted for after a long pause in recruitment? If yes, can an
armed sea scout resolve an exposed shore target once the last
opponent has no known buildings? The tests must prevent duplicate
assignments, commands to converted scouts, attacks into fog and
diversions during a home alarm. Neither change can authorize purchases.

Use the original Prehistoric start on 48017. Check the first changed
command against the complete baseline. Compare the scout list
correction alone with the correction plus local fire. Inspect the
actual kills and result by minute 324. A ship ordered from the
wrong role or a target unavailable to the contact queries invalidates
the test.

For breakage outside the diagnosis, play both sides on the same
version against itself on the following starts. Compare the default
at `38f3effca9` to the frozen candidate. Use the same binary, normal
privileges, random civilizations, balanced personality and callback
meter as the [coverage check](CLASSIC_COVERAGE.md#reproduce). Repeat
each game with the meter and require the same ticks and commands
before quoting charged instructions.

| Seed | Map | Difficulty | Start | Resources | Minutes |
| --- | --- | --- | --- | --- | ---: |
| 48301 | Small Continental | Medium | Prehistoric | Low | 150 |
| 48302 | Small Continental | Medium | Prehistoric | High | 150 |
| 48303 | Small Small Islands | Hard | Bronze | High | 90 |
| 48304 | Medium Large Islands | Medium | Bronze | High | 90 |
| 48305 | Small Large Islands | Medium | Imperial | High | 75 |
| 48306 | Small Continental | Hard | Imperial | High | 75 |
| 48307 | Small Small Islands | Hard | World War II | Deathmatch | 45 |
| 48308 | Small Planets Earth | Hard | Space | Deathmatch | 30 |

Use two players throughout. Look for script or engine failures,
ten-minute gaps in orders or deposits in live towns and signs of
abandoned ships. When play differs, report the first order, losses,
activity and outcomes. Keep every start. The primary tactical
evidence is the original encounter and its follow-through. Treat these games as a
check for regressions. Win-rate claims would need a separate test.

### Candidate to check

Freeze `3a2ceb794b` for the fresh games. The additional 48008
diagnosis showed a land scout close enough to intercept a lone
Emissary. Include armed land scouts that can reach their target.
After a chase the scout checks its own starting point once. Keep
the home guard, purchasing rules and population counts fixed. The
previous release's [ship purchase fix](CLASSIC_COVERAGE.md#space-production-results)
is present on both sides of the comparison.

```bash
python3 -IB tools/classic_ai/coverage_check.py "$runs" "$runs/games" \
    --exe "$exe" --data "$data" --profile --seeds {48301..48308}
```

## Results

### The two scouts

The [engine's unit lookup](../../crates/ee_sim/src/ai/units_state.rs)
forwards an old ID for ten minutes after an upgrade. The engine
moved the scout's assignment to the new ID. Classic kept the old
one on its list. On 48017 it assigned Royal Frigate 33556054 at
10,626,227 ms. The Good Hope and Warrington upgrades were visible
through successive IDs by 12,060,575 ms. The original lookup had
expired by 13,230,215 ms. Classic pruned the missing entry at
15,954,245 ms, leaving a working scout it could no longer direct.

Keep the current ID on the list while recruiting is suspended.
Remove duplicate entries and scouts that have changed sides. That
correction alone matched all 22,810 simulation checks and 73,972
commands from the opening to minute 324 on 48017. A check only
when recruiting was enabled came too late.

From Bronze on, with one opponent remaining, a known town location,
no known enemy buildings and no threat at home, an armed scout can
intercept a visible, unarmed opponent. Every three seconds check at
most eight contacts within its own sight. Require a valid attack,
a ready objective and a route for a land scout. After a chase,
check the original firing point once before resuming exploration.
The new rule saves the scout's position when firing. A home alarm still
takes priority. See the [scout tests](../../tools/classic_ai/scout_patrol_tests.lua).

| Prehistoric start, seat two against December 19 | First changed command | Last kill | Engine result before | Engine result after |
| --- | --- | --- | --- | --- |
| 48017, low resources | Juggernaut Frigate 33558539 attacked at 18,171,164 ms | 18,361,620 ms | Open at 390 min | Win at 306:02 |
| 48008, high resources | Barbarian 33560029 attacked at 7,455,887 ms | 7,469,624 ms | Win at 153:54 | Win at 124:29 |

On 48017 the scout acquired eleven Emissaries in total. Firing
alone left one alive in the original window. An ordinary return
to patrol won at 321:01. Searching the water by the last reported
enemy on the saved game won at 305:29. Returning to the scout's
own first firing point at 18,291,116 ms took fewer queries and
gave the result above. It spotted the last Emissary again at
18,327,404 ms. The first attack happened before the 30-second
sample that showed zero buildings at 18,180,012 ms.

The candidate and original matched through 73,125 and 14,758
commands respectively. Starting again at 18,150,612 ms on
48017 with the ID fix already present, or at 7,230,281 ms on
48008, reproduced all 252 and 280 remaining simulation checks
and all 151 and 311 commands. The load comparison uses
[the standard checksum adjustment](../../tools/sim_oracle.py)
for the session input count. Reproduce with
[local_duel.py](../../tools/classic_ai/local_duel.py), defaults
for a two-player Small Continental duel, random civilizations,
`--candidate-seat 2`, the [release scripts](CLASSIC_RELEASE_2026_12_28.md)
plus `3a2ceb794b` for the candidate and the December 19 incumbent.
Use 19,440 and 18,000 game seconds respectively.

48010 was a different failure. The winning side had no ship until
about minute 175. Its submarine saw the galley at 11,391,623 ms,
sank it 11.2 seconds later and won at 11,403,536 ms. The observation
run reproduced all 5,162 checks from the save. Finding a ship over
unexplored water remains a separate problem.

### Eight fresh games

Both seats ran the same code within each game. No scout fired under
the new rule in this set. Seven starts kept identical commands and
checksums across versions, including one with a shared error detailed
below. The assignment correction changed a purchase on **48301**.
At 7,218,368 ms only the old version requested a Middle Age frigate
for exploration. At 7,219,394 ms the previous version paid for it
after 11,604 common commands. On both versions, both players were
still alive at minute 150.

| 48301 from the first changed sample through the cap | Orders in game | Deposits in game | Citizen / army / building losses | Land workers at cap | Army at cap | Epoch index |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Previous seat 1 | 8,816 | 10,081 | 19 / 83 / 0 | 189 | 196 | 8 |
| Corrected seat 1 | 9,297 | 10,095 | 15 / 92 / 4 | 191 | 218 | 7 |
| Previous seat 2 | 9,276 | 6,041 | 71 / 227 / 51 | 88 | 2 | 4 |
| Corrected seat 2 | 8,137 | 5,833 | 131 / 161 / 93 | 9 | 3 | 4 |

The loss figures sum the intervals with census times from
7,219,394 ms on. They include both players' changes and the
subsequent combat. One opening does not measure the general value
of buying an extra frigate.

### Large Islands callback failures

48304 first failed at 4,433,291 ms on seat two. All four
runs, including both versions without the meter,
exhausted the step budget on the same call. Keep the failed
start in the record. An order stream after an interrupted callback
is unsuitable for a playing strength comparison.

A tower search read the same list of towers for each shoreline
tile. Reusing the per-step class list cut that turn from over
two million instructions to 1,454,636. Failures over 90 minutes
fell from 73 to eight. At 4,946,291 ms the navy's scan of three
possible landing areas started at 320,949 instructions and
reached 1,274,545 before its third site. Some of the remaining
failures hit unrelated purchasing functions later in the step.

Two pilots resolved the remaining failures and produced the
same checksums through the cap. One reused the enemy strength
calculated for the same shore in a single search. The other
kept the code local to Classic, resuming at the next candidate
if the step had already used 45% of its budget. The latter peaked
at 1,650,595, compared with 1,747,054 for the cache pilot. It
rechecks the current, sorted targets and their defenses on
every attempt. If their order changes, a location can be visited
again or wait for the next pass. See the
[landing](../../tools/classic_ai/landing_search_tests.lua) and
[tower](../../tools/classic_ai/tower_gate_tests.lua) tests.

### Final verification

Repeat all eight games with both budget fixes on both sides.
Use `a40c0a55b0` for the new scripts and the same revision
with `explore.lua` and `strategy.lua` from `38f3effca9` for the
comparison. All 14 previously clean simulations preserved every
command and checksum. On 48304, both fixed versions matched each
other for 6,334 checks and 8,897 commands. The two original
encounters, played from Prehistoric with the final scripts, also
matched the scout-only variant for all 30,281 checks and 88,033
commands combined.

Across the 16 normal games and 16 repeats the profiler reproduced
every command and checksum. Its 165,332 strategy steps peaked at
1,650,595 of two million instructions and 676,784 micro calls at
104,650 of 300,000. No callbacks failed. The longest measured
live-town gaps were 444 seconds for an accepted order and 570 for
a deposit. The Space Age seats had live combat ships at the
five- and four-minute samples. All games reached their scheduled
time cap. Use the two selected encounters as the evidence for a
faster finish. These short, same-version games check other starts
for failures and contain no independent result on winning more
often.

## A navy yard without a reachable builder

The [post-coverage release panel](CLASSIC_RELEASE_COVERAGE.md)
found a repeated failure on 49022. The controller was `3287277b25`
in seat one, once in the mirror and once facing a new opponent.
Both times the callback ran past two million instructions at
11,401,370 ms. The failure happened before the game ended. Both
records remain flagged.

Replay the old mirror on Low through 11,400 seconds, with
`--verify-save-at-ms 11340000`. It reproduced the first 13,351
ticks and 21,072 commands. The save at 11,340,266 ms matched the
next 70 checks. Extending that save to 11,460 seconds reproduced
the original error, all 304 commands and all 141 checks under the
usual [load comparison](../../tools/sim_oracle.py). Substituting
either the released `build.lua` or the full `dfc83bc86f` controller
in seat one still raised the error. Returning the first eligible
worker instead of the closest also failed. No worker qualified
on the first site.

A diagnostic counter showed 208 available citizens on one land
mass. The yard search had consumed about 911,000 instructions
before the first candidate. By the 28th it was close to the limit.
The [reach test](../../crates/ee_sim/src/ai/units_area.rs) compares
the nearest land mass at each endpoint. If all available workers
share one, they have the same answer for the tile and every shore
of its footprint. Check this once on the second site and skip only
sites unreachable from the shared land. Keep the original check
for multiple land masses and the original selection for a reachable
site. A pilot reached a valid navy yard on the failing callback.

### Fresh check for the builder search

Use **49301–49308** from `SHORES` in
[coverage_check.py](../../tools/classic_ai/coverage_check.py).
Compare `9cb7b88157` and `05dcd6f6dc`, each playing itself on the same runtime as the
release panel. Replay with callback profiling. The correction must
finish the failed search, send a builder at the original error time
and preserve the choice in the [mixed crew cases](../../tools/classic_ai/shore_builder_tests.lua).
Require matching command and tick histories outside failures.
Report any remaining errors, peak charges and how often a shore
search actually reaches its second site. The check covers the
builder selection. It cannot show stronger play.

### Builder results

**Use the shared reach test.** On the checkpoint it restored
an accepted navy yard order at 11,401,370 ms. Worker 16778821
started foundation 16785107. The first 151 commands matched the
old replay. The callback used 1,062,838 instructions in a metered
repeat. Applying the fix to just the old controller, to the tested
release and to the metered release produced the same 141 tick
checks and 311 commands through 11,460 seconds.

Each fresh map has five runs. Use `--profile` for the two regular
versions and their two metered repeats. The fifth uses the fixed
version with a diagnostic print at the call to `common_shore_crew`
to record whether it returned a representative. These counts measure
visits to a second site, including repeated attempts by the same
town. They do not count sites rejected by the reach test.

| Map | Second-site checks | Dock starts | Navy yard starts |
| --- | ---: | ---: | ---: |
| 49301 | 1 | 8 | 0 |
| 49302 | 0 | 7 | 0 |
| 49303 | 0 | 4 | 0 |
| 49304 | 1 | 7 | 0 |
| 49305 | 2 | 7 | 2 |
| 49306 | 3 | 4 | 4 |
| 49307 | 4 | 6 | 8 |
| 49308 | 467 | 12 | 11 |

All 40 games completed without a script error. Every version,
profile and diagnostic matched the same 55,430 tick samples and
84,328 command lines across the eight maps. All 478 second-site
checks found a common land mass. The first player on 49308
accounted for 459. Rely on the unit tests for the mixed case.

Checking the workforce adds work when the shore is accessible.
On 49308, mean step instructions increased from 310,218 to
311,048. Across 184,766 metered strategy steps the peak increased
from 1,537,117 to 1,575,117. The peak on 756,356 micro calls was
135,780 on both versions. The game still retries some searches
often. A cheaper search is separate from deciding whether to keep
requesting a navy yard.

## Finding the last warship

In the [second release check](CLASSIC_RELEASE_COVERAGE.md#at-the-time-cap)
the only town gone for over half an hour at the cap was on 49011.
A fishing boat and an Imperial Galleon survived. On a replay from
204 minutes the opponent had no visible or remembered contact with
the galleon after the last town fell. The battle fleet had four
guards at the dock, two idle unassigned ships and no scouts. Both
controllers reported their own vessels on water body 2. These
positions come from replay diagnostics. Even with the default
[Classic privileges](CLASSIC_RELEASE_2026_12_28.md#frozen-games), the sea
search has to acquire a contact through sight or memory. It cannot
use the ship's position from the replay.

The release in seat one against the previous release matched all
15,597 ticks and 22,156 commands through minute 222. Saving at
12,240,581 ms reproduced the next 1,263 checks. Sending a spare
battleship exploring from that save found the ship and ended the
game at 221m22s. The first patrol ended back near the dock. The
second found the galleon. The result came earlier in the version
below, which checks for a missing patrol at the ordinary 30-second
interval.

### Decision and registration

In `a11d0f2037`, [strategy](../../data/ai/classic_lua/strategy.lua)
requires one remaining opponent, a previously located town, no
home alarm or current threat, and no visible or remembered target.
Use the Bronze threshold for a final search and the existing
naval maintenance threshold of 50 water tiles. Under those conditions
[exploration](../../data/ai/classic_lua/explore.lua) can restart
an idle sea scout even with normal scouting turned off. If it has
none it can use one idle, armed, unassigned ship. Keep at least
one other free ship and respect pending army reservations. No
purchases, target coordinates, search toward hidden units or new
orders for guards. Rejected orders return the ship to the free
pool. See the [patrol fixtures](../../tools/classic_ai/scout_patrol_tests.lua).

The direct test is whether the search sinks the galleon on 49011
and ends that game before the original 300-minute cap. Also replay
49008 seat two with the opponent still holding buildings. Use the
original release comparison, changing only the tested player's
`strategy.lua` and `explore.lua` from the candidate.

For fresh coverage compare `a11d0f2037` to `76afaa1172` on
**49401–49412**, using `PATROLS` in
[coverage_check.py](../../tools/classic_ai/coverage_check.py),
the same PGO runtime, normal draws and both candidate seats. Use
one shared previous mirror per map. Keep the opposite seat on the
previous version. Play the first eight maps through 300 minutes
from Prehistoric, the next three through 180 minutes and the last
through 90. Repeat each game with callback profiling and check
every command and tick. Report how often the rule fires, any
changes of winner, earlier or later finishes, and whether other
starts suffer an early diversion or callback failure. A map with
no changed decisions is a check on scope, not evidence of a faster win.

### Patrol results

On 49011 the opening replay preserved the first 14,859 checks
and 22,010 commands. At 211m30s player one sent an idle Bismarck
(16786700) exploring. At 215m51s the Imperial Galleon (33566320)
sank. The game ended 57 ms later with the fishing boat still alive.
On 49008 all 21,096 checks and 32,542 commands matched. That game
was still open at 300 minutes with buildings left.

The 72 fresh runs included 36 with profiling. Eleven maps completed
cleanly. Neither tested seat issued a new patrol on any of them.
All 291,324 checks and 442,734 commands across these 22 comparisons
matched their respective controls. Six maps finished, five reached
their caps. No winner or finish time changed. The 33 profiled
repeats matched their unprofiled games. The highest step on the
clean maps cost 1,382,921 of the two million allowed instructions.

**Excluded map.** On 49409 all six runs, including both control
runs, hit the step limit for player two at 8,234,621, 10,697,021
and 10,707,281 ms. These runs still matched one another on 12,650
checks and 32,738 commands and never issued a patrol. Keep the
map as a separate regression case for the expensive army and
fleet decisions earlier in those steps.

Keep this as a last-contact correction. The direct win shows how
one game can end sooner. The fresh comparison tells us nothing
about the typical duration saved when it activates.
