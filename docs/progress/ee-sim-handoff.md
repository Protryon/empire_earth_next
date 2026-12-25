# Taking over the ee_sim World migration

See [One authoritative simulation tick](ee-sim-deterministic-engine.md) for the current migration order and completion criteria.

Round 282, 2026-12-18. Integrated checkpoint `9bf9e948f5`. Fetch `origin/rust`
and measure again if the tip has moved. The main merge belongs to the coordinator.

See the [current progress table](ee-sim-burndown.md) for all measured families.
Read the [borrowed World pivot](ee-sim-ownership-pivot.md) before changing ownership.

## What the owner wants

Keep working autonomously toward **zero implicit access to mutable state in
production ee_sim**. The primary progress measure is the number of static
World access sites. Report runtime frequency and unsafe counts separately
when useful. Use one continuous branch for the World signature changes.
In a disposable build, make all four direct methods private together.
At `9bf9e948f5` the Linux library produced 193 privacy errors and 47
secondary diagnostics. The compiler probe finds two additional sites
within the privacy boundary, in `game_hooks.rs` and its child `load_queue.rs`.

Propagate `&World` or `&mut World` through callers until the operation
reaches the session entry point. Treat helper methods and stored handles
as part of the same call graph. Each remaining opening needs an identified
entry point or a specific reason to release the borrow and resume. Never
hold the borrow across reentrant output delivery. Track both direct sites
and the remaining internal callers. Deleting a wrapper alone is insufficient.
Run verification in parallel with the migration on frozen code when useful.
Push verified checkpoints to `origin/rust`. Leave unrelated local files
alone. Never force-push.

Given the same initial state, content, seeds and ordered inputs, independent
worlds should produce the same gameplay state and ordered events each tick.
The game owns the session. A standalone runner should also be able to drive
the simulation without registering a game. Move code across the crate
boundary when necessary. Keep gameplay decisions in the simulation. Supply
external answers as ordered inputs and consume presentation events outside
it. Plan immutable render snapshots where exclusive phases would otherwise
block live readers. Measure contention before expanding their scope.

Read [CLAUDE.md](../../CLAUDE.md) for repository conventions and
[PORTING.md](../PORTING.md#the-checks) for the current Cargo builds and
checks. Older build examples refer to the former C++ build. See
[the input audit](sim-inputs.md) for replay constraints and
[the original threading plan](world-threading-plan.md) for background.

## Establish the baseline

Run from the repository root. Save the starting revision before making edits.

```sh
git fetch origin rust
base=$(git rev-parse origin/rust)
git status -sb
git worktree list
python3 -I tools/port/unsafe_census.py --world-sites ee_sim
python3 -I tools/port/unsafe_census.py --world-sites ee_game
python3 -I tools/port/unsafe_census.py --owner-sites ee_sim | wc -l
mkdir -p build
python3 -I tools/port/sim_owner_calls.py --all "$base" > build/owner-calls.txt
python3 -I tools/port/sim_globals.py --list
rg 'UnitLookup::(Live|Held)\.resolve\(' crates/{ee_sim,ee_game}/src | grep -v assert
```

Use the round 67 or newer scanner for both revisions. The earlier scanner
reported 13 direct and wrapped sites at round 60. It missed 361 production
references to the registry adapter and 205 calls to free functions that
bridge to it. Round 65 also excludes standalone `#[test]` functions. This
corrects the round 64 baseline from 239 to 234. Five test references were
removed from the count before measuring round 65.

| ee_sim revision | Direct | Wrapped | RegisteredWorld | Bridge calls | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before round 57 (`9ed54c9cc`) | 35 | 3 | 0 | 262 | 300 |
| 57 (`3af16b73a`) | 32 | 3 | 0 | 182 | 217 |
| 58 (`77477c92c`) | 27 | 2 | 6 | 185 | 220 |
| 59 (`2a5696491`) | 19 | 2 | 218 | 185 | 424 |
| 60 (`0e1f1a126`) | 11 | 2 | 361 | 205 | 579 |
| 61 (`761f71f6c`) | 11 | 2 | 210 | 203 | 426 |
| 62 (`f56686418d`) | 11 | 2 | 137 | 198 | 348 |
| 63 (`4736aafccf`) | 11 | 2 | 87 | 198 | 298 |
| 64 (`975fa3030f`) | 11 | 2 | 66 | 155 | 234 |
| 65 (`c8cb19bb1b`) | 11 | 2 | 47 | 17 | 77 |
| 66 (`f24e9a4090`) | 6 | 2 | 27 | 8 | 43 |
| 67 (`bbd870f692`) | 0 | 0 | 0 | 0 | 0 |
| 68 (`10b515125b`) | 0 | 0 | 0 | 0 | 0 |
| 69 (`12ba07f1e7`) | 0 | 0 | 0 | 0 | 0 |
| 70 (`09e69662b7`) | 0 | 0 | 0 | 0 | 0 |
| 71 (`e66cfef0d4`) | 0 | 0 | 0 | 0 | 0 |
| 72 (`1b09c89aa2`) | 0 | 0 | 0 | 0 | 0 |
| 73 (`02690965ae`) | 0 | 0 | 0 | 0 | 0 |
| 74 (`8784316ab3`) | 0 | 0 | 0 | 0 | 0 |
| 75 (`e54369481e`) | 0 | 0 | 0 | 0 | 0 |
| 76 (`63af4e8a6d`) | 0 | 0 | 0 | 0 | 0 |
| 77 (`10fd42681d`) | 0 | 0 | 0 | 0 | 0 |
| 78 (`8e5f7e7b3f`) | 0 | 0 | 0 | 0 | 0 |
| 79 (`a3ca46f292`) | 0 | 0 | 0 | 0 | 0 |
| 80 (`a453541d29`) | 0 | 0 | 0 | 0 | 0 |
| 81 (`f1e3650464`) | 0 | 0 | 0 | 0 | 0 |
| 82 (`a27d054abb`) | 0 | 0 | 0 | 0 | 0 |
| 83 (`f1b1439059`) | 0 | 0 | 0 | 0 | 0 |
| 84 (`4bf8017762`) | 0 | 0 | 0 | 0 | 0 |
| 85 (`671c5c3629`) | 0 | 0 | 0 | 0 | 0 |
| 86 (`e18f140c76`) | 0 | 0 | 0 | 0 | 0 |
| 87 (`d86d3dc4f3`) | 0 | 0 | 0 | 0 | 0 |
| 88 (`182056db73`) | 0 | 0 | 0 | 0 | 0 |
| 89 (`c71ccbba30`) | 0 | 0 | 0 | 0 | 0 |
| 90 (`103caae1a7`) | 0 | 0 | 0 | 0 | 0 |
| 91 (`bb79562f70`) | 0 | 0 | 0 | 0 | 0 |
| 92 (`18236a75c6`) | 0 | 0 | 0 | 0 | 0 |
| 93 (`cdaf25f4a5`) | 0 | 0 | 0 | 0 | 0 |
| 94 (`8802618f22`) | 0 | 0 | 0 | 0 | 0 |
| 95 (`a0f8eeecb9`) | 0 | 0 | 0 | 0 | 0 |
| 96 (`a632356b73`) | 0 | 0 | 0 | 0 | 0 |
| 97 (`545fe870d2`) | 0 | 0 | 0 | 0 | 0 |
| 98 (`2680419fce`) | 0 | 0 | 0 | 0 | 0 |
| 99 (`49b60c1adb`) | 0 | 0 | 0 | 0 | 0 |
| 100 (`b870e64e3b`) | 0 | 0 | 0 | 0 | 0 |
| 101 (`2043678942`) | 0 | 0 | 0 | 0 | 0 |
| 102 (`aebe6d8356`) | 0 | 0 | 0 | 0 | 0 |
| 103 (`79bb09ae98`) | 0 | 0 | 0 | 0 | 0 |
| 104 (`360761b40e`) | 0 | 0 | 0 | 0 | 0 |
| 105 (`ee21562c31`) | 0 | 0 | 0 | 0 | 0 |
| 106 (`6035de36c7`) | 0 | 0 | 0 | 0 | 0 |
| 107 (`a63723814a`) | 0 | 0 | 0 | 0 | 0 |
| 108 (`b7a08aa9d7`) | 0 | 0 | 0 | 0 | 0 |
| 109 (`6616c881fb`) | 0 | 0 | 0 | 0 | 0 |
| 110 (`1ebb7182b9`) | 0 | 0 | 0 | 0 | 0 |
| 111 (`ae6fee0b01`) | 0 | 0 | 0 | 0 | 0 |
| 112 (`9ce976ee87`) | 0 | 0 | 0 | 0 | 0 |
| 113 (`13df96afae`) | 0 | 0 | 0 | 0 | 0 |
| 114 (`b19036be36`) | 0 | 0 | 0 | 0 | 0 |
| 115 (`5516ed9176`) | 0 | 0 | 0 | 0 | 0 |
| 116 (`f603e0770f`) | 0 | 0 | 0 | 0 | 0 |
| 117 (`79d37d77cb`) | 0 | 0 | 0 | 0 | 0 |
| 118 (`a35997918f`) | 0 | 0 | 0 | 0 | 0 |
| 119 (`1e5ed76448`) | 0 | 0 | 0 | 0 | 0 |
| 120 (`f4d910dd47`) | 0 | 0 | 0 | 0 | 0 |
| 121 (`b52adec6af`) | 0 | 0 | 0 | 0 | 0 |
| 122 (`781c2b6a21`) | 0 | 0 | 0 | 0 | 0 |
| 123 (`cf2b25f6bf`) | 0 | 0 | 0 | 0 | 0 |
| 124 (`14e5abdac0`) | 0 | 0 | 0 | 0 | 0 |
| 125 (`26066cf32a`) | 0 | 0 | 0 | 0 | 0 |
| 126 (`45c6a3488a`) | 0 | 0 | 0 | 0 | 0 |
| 127 (`d5f1dc8ab7`) | 0 | 0 | 0 | 0 | 0 |
| 128 (`a8f2fc15e8`) | 0 | 0 | 0 | 0 | 0 |
| 129 (`a40e860fc2`) | 0 | 0 | 0 | 0 | 0 |
| 130 (`d00cf3fa1b`) | 0 | 0 | 0 | 0 | 0 |
| 131–133 (`e73557f740`) | 0 | 0 | 0 | 0 | 0 |
| 134–135 (`26666aaa7f`) | 0 | 0 | 0 | 0 | 0 |
| 136–139 (`45be84a268`) | 0 | 0 | 0 | 0 | 0 |
| 140–141 (`6e86140e86`) | 0 | 0 | 0 | 0 | 0 |
| 142–143 (`c762d40f27`) | 0 | 0 | 0 | 0 | 0 |
| 144–148 (`09071e5903`) | 0 | 0 | 0 | 0 | 0 |
| 149–155 (`e75fbafcfa`) | 0 | 0 | 0 | 0 | 0 |
| 156–157 (`4eaff79f4b`) | 0 | 0 | 0 | 0 | 0 |
| 158 (`7d40e44a9d`) | 0 | 0 | 0 | 0 | 0 |
| 159 (`3ac69e9b4a`) | 0 | 0 | 0 | 0 | 0 |
| 160–161 (`ecbc5de991`) | 0 | 0 | 0 | 0 | 0 |
| 162 (`85559ecb2e`) | 0 | 0 | 0 | 0 | 0 |
| 163–164 (`1b3a1762d0`) | 0 | 0 | 0 | 0 | 0 |
| 165–166 (`06ce3c489d`) | 0 | 0 | 0 | 0 | 0 |
| 167 (`ad9f351813`) | 0 | 0 | 0 | 0 | 0 |
| 168 (`c266eed436`) | 0 | 0 | 0 | 0 | 0 |
| 169 (`afb5ba18c6`) | 0 | 0 | 0 | 0 | 0 |
| 170 (`29903cff05`) | 0 | 0 | 0 | 0 | 0 |
| 171–173 (`d378fe8bd2`) | 0 | 0 | 0 | 0 | 0 |
| 174–175 (`b0de6ce110`) | 0 | 0 | 0 | 0 | 0 |
| 176 (`a4c928c71c`) | 0 | 0 | 0 | 0 | 0 |
| 177–178 (`af093bc31a`) | 0 | 0 | 0 | 0 | 0 |
| 179–180 (`bcc161e8a2`) | 0 | 0 | 0 | 0 | 0 |
| 181–183 (`61a5d546b7`) | 0 | 0 | 0 | 0 | 0 |
| 184–186 (`33b685248d`) | 0 | 0 | 0 | 0 | 0 |
| 187–188 (`474bdbcabd`) | 0 | 0 | 0 | 0 | 0 |
| 189–190 (`60e6cb22a8`) | 0 | 0 | 0 | 0 | 0 |
| 191 (`0abc09b1a4`) | 0 | 0 | 0 | 0 | 0 |
| 192–193 (`ed9651d75e`) | 0 | 0 | 0 | 0 | 0 |
| 194–196 (`44af244513`) | 0 | 0 | 0 | 0 | 0 |
| 197–198 (`ac137a48e1`) | 0 | 0 | 0 | 0 | 0 |
| 199–201 (`674a0de3fd`) | 0 | 0 | 0 | 0 | 0 |
| 202–204 (`bd0dd65d4d`) | 0 | 0 | 0 | 0 | 0 |
| 205–212 (`fdeea00b33`) | 0 | 0 | 0 | 0 | 0 |
| 213–214 (`e47b6a0dcb`) | 0 | 0 | 0 | 0 | 0 |
| 215–216 (`5b1c75181d`) | 0 | 0 | 0 | 0 | 0 |
| 217–218 (`c40ca29552`) | 0 | 0 | 0 | 0 | 0 |
| 219–222 (`7f024c3a5a`) | 0 | 0 | 0 | 0 | 0 |
| 223–226 (`4caf5db683`) | 0 | 0 | 0 | 0 | 0 |
| 227–228 (`4660cfa15f`) | 0 | 0 | 0 | 0 | 0 |
| 229–230 (`d81069ae46`) | 0 | 0 | 0 | 0 | 0 |
| 231–232 (`cd4de582b8`) | 0 | 0 | 0 | 0 | 0 |
| 233–234 (`e60521ebff`) | 0 | 0 | 0 | 0 | 0 |
| 235–236 (`2d1b682e58`) | 0 | 0 | 0 | 0 | 0 |
| 237–238 (`1913c15af5`) | 0 | 0 | 0 | 0 | 0 |
| 239–240 (`90d165a5ea`) | 0 | 0 | 0 | 0 | 0 |
| 241–242 (`c92c54f836`) | 0 | 0 | 0 | 0 | 0 |
| 243–244 (`30498bbc92`) | 0 | 0 | 0 | 0 | 0 |
| 245–254 (`3787f34084`) | 0 | 0 | 0 | 0 | 0 |
| 255–256 (`c429923b13`) | 0 | 0 | 0 | 0 | 0 |
| 257–258 (`b92e6a3157`) | 0 | 0 | 0 | 0 | 0 |
| 259–260 (`d140759095`) | 0 | 0 | 0 | 0 | 0 |
| 261–262 (`1bd31cc0da`) | 0 | 0 | 0 | 0 | 0 |
| 263–264 (`423f5c3698`) | 0 | 0 | 0 | 0 | 0 |
| 265–266 (`d523d89e6b`) | 0 | 0 | 0 | 0 | 0 |
| 267–268 (`2a429260ce`) | 0 | 0 | 0 | 0 | 0 |
| 269–270 (`a5d725645c`) | 0 | 0 | 0 | 0 | 0 |
| 271–274 (`8610ad295b`) | 0 | 0 | 0 | 0 | 0 |
| 275–278 (`0fa7f220ba`) | 0 | 0 | 0 | 0 | 0 |
| 279–280 (`77dad2ec20`) | 0 | 0 | 0 | 0 | 0 |
| 281 (`119b1654e8`) | 0 | 0 | 0 | 0 | 0 |
| 282 (`9bf9e948f5`) | 0 | 0 | 0 | 0 | 0 |

The same scanner produced every row. World token counts were zero throughout.
The round 67 scanner recognizes simple test-only constants and modules behind
`cfg(any(test, feature = "test-world"))`. That excludes the mock goal owner and
two fixture calls. The round 66 baseline is still 43. CI now rejects any
production World access site or mutable or service static in `ee_sim` via
[test_sim_globals.py](../../tools/port/test_sim_globals.py).

## What changed

The production `GameHooks` registry, free World lookup functions and
`RegisteredWorld` fallback are gone. The game publishes records once per
`WorldCell` and supplies the session to the simulation. Start with
[sim_world.rs](../../crates/ee_game/src/sim_world.rs) and
[game_hooks.rs](../../crates/ee_sim/src/world/game_hooks.rs).
The two remaining measured `ee_game` sites are game-side cell reads and
writes. The shared-session census there reports 16 direct and 36 wrapped
sites. These numbers omit many other `sim_world::cell()` callers.

Live [read tokens](../../crates/ee_sim/src/world/view.rs) carry the owner
that resolves their unit and group links. Publication metadata alone cannot
resolve those links. Probes before installation still return no object.
AI reads must work for a staged player before it has a roster slot, and must
reject the same handle in another world. Render effects keep their original
unit owner through replacement and release. Keep the isolation tests for
these cases, including `ai_reads_follow_the_staged_and_installed_player_across_owners`
and `repair_replacement_and_teardown_use_the_effects_original_units`.

The source inventory reports 15 immutable production statics and zero
mutable statics, ambiguous statics, global services or thread-local slots
in `ee_sim`. There is one thread-local test arena. Run standalone tests
without the `test-world` feature as well as the workspace gate to ensure
production compiles without the fixture.

## Round 68 gameplay inputs

The shared database count fell from **78 to zero**. Run
`python3 -I tools/port/sim_globals.py --ratchet 21838f8298` to reproduce it.
The previous list covered 58 calls. The expanded guard also counts 15 calls
for animals, buttons and media, three aliased healing lookups and two combat
rule conversions that used the process-wide world table.

| Source of inputs | Round 67 | Round 68 |
| --- | ---: | ---: |
| World entries, including the three healing calls | 25 | 0 |
| Variants, upgrades, unit behaviors and colors | 22 | 0 |
| Animals, buttons and media | 15 | 0 |
| Rules and conversions | 6 | 0 |
| Computer player behavior | 4 | 0 |
| Object staging | 4 | 0 |
| Targeting and hit factors | 2 | 0 |

The [game loader](../../crates/ee_game/src/gamecpp/startup.rs) captures
[SimulationData](../../crates/ee_data/src/simulation_data.rs) after loading
buttons so the tech tree can resolve links. It publishes the complete data
after upgrades, computer player behavior and variants, before loading premade
civilizations. Class rows belong to the loader. The old shared staging table
was removed. Database teardown installs defaults.

Use `World::install_data` between loading phases. It invalidates cached reload
limits and publishes the same immutable rows to the session for callbacks
that can run during an existing World borrow. Map reset retains the inputs.
A reader holding an older snapshot can finish with its original rules.
Use `data.rule_float(...)` for rule numbers referencing world constants.
Keep the tests for replacement, staged AI players, pricing, media and behavior
IDs when changing ownership or startup order.

The human-defeat override and its hit count also belong to the session.
Legacy text decoding now follows each save and its chunks. Name and description
precede the version field and use automatic detection. Tests cover interleaved
files, versions 0.254 and 0.255, and a truncated header.

## Round 69 commands and outputs

AI orders now run in the issuing simulation. The following counts refer to
direct invocations in production `ee_sim` at `a8349b2459`. They exclude
definitions, forwarding inside the adapters, and game-side calls.

| Former interface | Round 68 | Round 69 |
| --- | ---: | ---: |
| `CommandExecutor` for ordinary orders and diplomacy | 3 | 0 |
| `FarmOrders` from granary completion | 1 | 0 |
| `UnitAction` for grants and replants | 3 | 0 |
| `MarkerSender` for group commands | 2 | 0 |

The [local command path](../../crates/ee_sim/src/ai/units_cases.rs) shares
numeric field conversion, order decoding and selection rules with the network
path. Keep the original slot resolution and selection cleanup. Some commands
name a player explicitly. The first published player holding the borrowed
slot wins for other orders. AI diplomacy marks the installed minimap dirty
and the game redraws it at the end of the turn.

[World outputs](../../crates/ee_sim/src/world/outputs.rs) carry replant
requests, swap events, group markers and local UI feedback. A standalone
owner should drain `World::take_outputs()` after each write and process the
batch in order outside the borrow. Waiting until the end of the tick can
lose the marker's group or let an effect outlive its target.
The game captures the farm transport generation before unlocking. A local
replant request goes through normal network input ordering. Applying an
accepted replant command is a separate simulation operation.

Civilization grants and purchases now share the
[simulation upgrade path](../../crates/ee_sim/src/tech/civ_session.rs).
CVAP records describe the applied effects. CVMG still reads premade files on
the game side at the first ordinary purchase or replay. The game attaches
capture at startup. If a standalone runner applies a conversion grant
before an ordinary purchase, CVMG may appear later than before.

## Round 70 goal execution

The goal arena no longer stores a game function pointer. Three production
call sites for `GoalService` at `65e6a5b0c4` handled five operations.
All three are gone. The [goal implementation](../../crates/ee_sim/src/units/goals/goal_obj/mod.rs)
creates, clones, runs and retires orders with the caller's World. Only unit
tests with incomplete fixtures can disable execution. The standalone tests
exercise production behavior, including independent worlds using equal IDs,
patrol route ownership and cleanup of mixed queues.

Unit replacement resolves the original player in the initiating World
before mutating the unit. Text and class names append to a local diagnostic
buffer. Group refresh and wonder announcements use the same output queue as
commands. The announcement carries the player's name bytes and building
string ID so the game can localize it after releasing the World, even if
the original records have gone away.

## Round 71 session ownership

Use [WorldStore](../../crates/ee_sim/src/world/game_hooks.rs) for an independent
simulation. The standalone tests now use this production owner. It serializes
arena borrows across threads, rejects nested access on one thread and
recovers after an unwind. The game wraps it in a frame gate and dispatches
outputs. The `GameWorld` trait is still the read/write interface.

The old effect adapter had 18 direct creation calls and three destruction
calls. All now use [ordered outputs](../../crates/ee_sim/src/world/effects.rs).
The game consumes each request on the issuing cell after unlocking and before
returning from the write. Only requests that use the result allocate a reply.
Heal, cloak, priest effects and energy walls retain different combinations of
status and handle. An unanswered request returns status 10 and no handle.
A nested request has its own reply. Never replay an old event against a
different arena or after raw graphic or unit handles might have expired.

Effects now retain the manager's original unit owner. The game removed all
40 calls to `effect_owner()` and the renderer removed its global marker group.
The renderer owns mesh draw resources. Releasing a model invalidates its
collision and geometry IDs and queues the retired generations for the renderer
to clean up. Model metadata and reference counts are still shared. Contended
upgrade loads now wait for a completion or removal signal without polling a
host sleep function or retaining a World borrow.

[Physics flushing](../../crates/ee_sim/src/app/active.rs) runs inside the
simulation for game ticks, AI, network and editor commands. It handles sparse
standalone rosters. During a unit swap, the game updates camera and contagion
references before the simulation updates scenario objects, then retargets
the renderer before releasing the holders. Stale generations cannot resolve.

A standalone owner with no effect replies can exercise logic in isolation.
Full parity still depends on immediate game processing. Some effects consume
physics randomness, retain units or update farm collision state. The game
still owns the contagion manager. Track those dependencies alongside the
remaining network and scenario service implementations.

## Round 72 effect randomness

Each session owns two independent sequences in
[EffectRandom](../../crates/ee_sim/src/world/effects.rs). Both begin at one.
They replace the renderer's process-wide effect stream, volcano jitter and
test serialization lock. A live effect uses the issuing session's scope.
Queued rendering cannot advance either stream. Physics keeps its own RNG.

These sequences still survive match resets within a session. The effect
capture records the stream seed in EFST. Save files do not serialize it.
Interleaving sessions with identical IDs exercises isolation independently
of the single-session capture comparisons.

## Round 73 game callbacks and first-tick restoration

The simulation emits typed commands for technology media, epoch titles,
scenario sounds, player alerts, calamity starts and AI requests. The game
handles them after releasing the World borrow. Research bookkeeping and
AI notifications run in the simulation. Calamity starts validate the class
generation. Alert channels distinguish different occupants of a player slot.

The [game inbox](../../crates/ee_game/src/ai_host.rs) owns live AI requests.
Acceptance still comes back synchronously. Completed responses enter the
simulation before AI scripts run. A reply that arrives during a turn waits
for another turn. Replay needs identical replies at identical ticks. Tests
cover cancellation, stale responses and distinct sessions. The live network
endpoint was not exercised.

[First-tick restoration](../../crates/ee_sim/src/world/load_queue.rs) stores
typed world, area, terrain and dump records for the game. Clock, technology
restrictions, computer players and ghost cleanup use simulation-owned work.
A saved graph search retains the referenced group and its key. Production
callers cannot put a game closure in either queue. Internal simulation
fixups still run in restore and resolve order. Log and capture destinations
are concrete file or stream handles in production.

Terrain colour generation uses the shared fractal implementation directly.
The comparison covered 98,304 samples across six seeds with identical bits.
The game owns terrain render resources for each session. Two legacy effect
queries still use the game's published map.

The production globals scan reports zero mutable state at static scope.
The explicit `GameWorld` interface still permits game code on reads and
writes. Immediate effect results, contagion, graphics and audio resources
remain dependencies. A standalone host that discards outputs cannot assume
gameplay equivalence. Check physics randomness, unit retention and farm
collision when moving effect work into the simulation.

## Round 74 effects, media, contagions and save 0.285

[Effect creation and storage](../../crates/ee_sim/src/world/effect_store.rs)
now define admission, handle allocation, step order and queued destruction.
The simulation owns fallback media selection and tracer damage. A release
checks the retained unit generation before decrementing its holder count.
Marching-line endpoints still use legacy handles. Staged managers each
own a separate store and the renderer still times individual effect steps.

[Farm geometry](../../crates/ee_sim/src/geom/farm.rs) builds ground and crop
collision, updates sway and retires collision IDs independently of the GPU.
The session owns the sway circle. The effect still supplies terrain, timing
and lifetime. The live World owns the contagion manager and transfers
flags and references at unit replacement. The game still supplies the
infection and cure operations, area effects, capture and file I/O.

The game owns voices, samples and graphic resource I/O. The simulation
keeps sound metadata and IDs, emits requests and still reads synchronous
results. Detached graphics are released on a game cleanup pass once their
readers finish. Check retirement on reload and shutdown.

The oracle save at 1,900 seconds lost the scale of dead animal 723. Citizen
33554842 used its transformed model to find a gathering destination. Restoring
the original scale of 1.228499293 in the debugger fixed all remaining 914
ticks. Save 0.285 appends one f32 to each complex ghost. Simple ghosts
and earlier versions keep their old layouts. The old format cannot
reconstruct a missing scale. See the [round-trip and truncation tests](../../crates/ee_sim/src/units/saving/world_save/world_save_tests.rs).

## Round 75 store access and contagion decisions

[GameWorld](../../crates/ee_sim/src/world/game_hooks.rs) selects a concrete
WorldStore. Production reads and edits execute inside the simulation.
The game can check frame access and select the store. It no longer receives
a closure to execute. The old read and write methods exist only in fixtures.
Connected edits publish team presence and take pending outputs in the same
borrow. After that borrow ends, the game binds the network destination under
the store lock. Consuming the batch releases the lock before dispatch.
The game still implements access and output delivery. Neither method is
a guarantee of deterministic inputs or a complete standalone session.

[Contagion sessions](../../crates/ee_sim/src/tech/contagion_store.rs) resolve
area queries, immunity, flags, relations, distance and unit holders from the
issuing arena. The [six contagion kinds](../../crates/ee_sim/src/tech/contagion_functor.rs)
use copied class and cast data for infection, cure and damage. The simulation
also decides eligibility and advances the timers. The game owns the backing
records, file operations and checksum and dump support. CONT events now
follow the same output path as effect requests. The game still collects them
inside its capture scope. Graphic media loading now consumes a depth-first
iterator, including repeated siblings and excluding active cycles.

The [standalone tests](../../crates/ee_sim/tests/standalone_world.rs) compare
tick and RNG state and ordered events with a connected store, including
replacing the standalone store and restoring its tick and seed midstream.
This covers selected inputs. A full match still needs equivalent host
responses for media, effect handles and AI plus identical scheduling of
effect steps. Compare a complete headless match and a standalone run with
the same ordered answers before changing those dependencies.

## Round 76 immediate replies and physics time

The six immediate reply reads in the [input audit](sim-inputs.md) are gone.
AI availability is a session input. Submission queues an owned request.
The game reports an answer or cancellation at a later AI turn. The optional
Age of AI integration is still disabled by default. Live requests can
change decisions if enabled. A deterministic replay needs the same request
IDs, replies and delivery turns. Never record API keys in a replay.

World owns voice IDs, sample identity and reference counts. The game owns
native playback. Sound and graphic media updates are one-way. Two results
are still significant. The host supplies a model frame count or failure
during doppelganger restoration. A failed initial sound load invalidates
only the matching pending upgrade slot. Effect admission now reserves
retained handles before presentation. An installed renderer consumes the
session sequence too, so replay still needs matching presentation creation
order. A staged manager keeps its private counter until activation.

The game and standalone drivers share [clock and weather calculations](../../crates/ee_sim/src/units/movement/physics_tick.rs).
The physics worker supplies start and end times. Clock, seed and wind
tests compare interleaved sessions with different diagnostic timestamps.
Physics tracing uses weak references to published time and unit data.
Production random streams cannot install a closure to intercept draws.

Remaining dependencies include the store selector, output sink, game
scheduling, resource availability and shared content loading. The engine
still needs a full standalone driver that matches a connected game.

## Round 77 shared tick phases and output delivery

[PhysicsTick](../../crates/ee_sim/src/units/movement/physics_tick.rs) begins an owed
tick, processes active lists, evaluates civilization and resource timers,
advances paths, tracks area and shift intervals and commits pending lists.
The game supplies network role, player choices, clock samples and local
inputs. It still drives the phases. The player sweep now resolves the
disabled flag alongside each unit ID, runs AI and class steps itself and
returns capture errors to the host. The game no longer supplies a per-unit
callback.

Guarded game reads bind [WorldRead](../../crates/ee_sim/src/world/view.rs)
to one WorldStore. Pre-lock publication reads have metadata only.
Other owner-based operations still use GameWorld. The unit and AI phases
defer eight kinds of owned notifications in order. A record requiring
a live resource, capture scope or transfer destination flushes pending
records before the next edit. A tile alert also flushes immediately.
It changes a terrain reference count included in the next sight hash.
Deferring it changed 14 of 48,665 TSGT records in oracle seed 2.
Nested phases join their caller and a
failed phase drops undelivered notices. This leaves immediate host
reentry possible for operations with lifetime constraints.

[EffectUpdate](../../crates/ee_sim/src/world/effect_store.rs) sequences
goal updates, queued destruction, stepping and completed-effect release
from one EffectTick. The renderer still runs each individual effect
and reports completion. Moving that work requires tracking its random
draws, unit references, capture records and handle allocation order.

[physics_replay](../../crates/ee_sim/tests/physics_replay.rs) compares a
connected driver with a standalone driver for 66 steps, interleaved with
another seeded world. The checkpoint on tick 24 preserves two active fire
handles. It uses the production clock codec and a fixture payload for units,
resources and the handle counter. The clock codec omits shift polling
debt, so this checkpoint falls on a four-second boundary. This is a
focused replay test. A full standalone match still needs an independent
driver for game setup, commands, AI scripts, scenarios and effect execution.

The save/load comparison rejects gaps in checksum tick numbers before
comparing state or updating expectations. On incomplete traces, check
available disk space and rerun with a fresh name. Before round 78 the recording writers
could silently drop writes. Check the unreferenced TSGT digests as
well as the golden streams when changing notification delivery.

## Round 78 explicit owners and standalone player updates

The new `--owner-sites` listing counts explicit `dyn GameWorld` type
mentions outside recognized tests. It includes declarations, fields and
casts. Aliases and inferred types can escape this count. The global
access metrics above count a different set of sites. Applying this scan
to both revisions gives 1,766 at round 77 and 1,714 at round 78. AI
dropped from 116 to 92, combat from 112 to 88 and placement from 141 to
139. Units still account for 1,076 mentions.

The game commits edits directly through WorldStore. The store owns the
team flag and publishes it before delivery. AI resource, danger and forest
queries and several combat operations now work from borrowed World data.
Player alerts update terrain reference counts in the simulation before
the next sight read. No host tile notification remains.

The simulation now computes tracer, particle, plume and timed effect
transitions. The renderer supplies inputs and still applies events.
PhysicsTick advances daylight and wind and can run installed player slots
without a published game roster. Initialize the player's selection and
hotkey groups with `World::initialize_player_groups` before ticking a
fresh standalone player. The replay compares healing, weather, random
draws, resources and fire handles across reload. It still uses fixture
data for players and units and does not run a full AI or storm manager.

Binary capture and driver trace writers now retain write failures until
flush. The driver returns a failure on incomplete writes even when the
storage recovers before exit. Continue checking available space.

## Round 79 direct World calls and unit replay

Count direct access through the explicit owner separately from global
access. [sim_owner_calls.py](../../tools/port/sim_owner_calls.py) uses
Cargo diagnostics for `inspect`, `update`, `prepare_update` and `draw_phase`
on `dyn GameWorld`. The update column includes the last three methods.
The `--all` option also measures selected helpers, some of which call
each other. Keep those counts separate. Run the same scanner, toolchain
and target on both committed revisions. The current Linux library probe
excludes imports and tests.

| Round | inspect | update | Direct sites | Explicit owner type mentions |
|---|---:|---:|---:|---:|
| 78 | 1,180 | 489 | 1,669 | 1,714 |
| 79 | 1,179 | 488 | 1,667 | 1,669 |
| 80 | 1,113 | 473 | 1,586 | 1,662 |
| 81 | 1,112 | 473 | 1,585 | 1,660 |
| 82 | 1,074 | 450 | 1,524 | 1,639 |
| 83 | 1,005 | 438 | 1,443 | 1,632 |
| 84 | 954 | 423 | 1,377 | 1,612 |
| 85 | 876 | 417 | 1,293 | 1,610 |
| 86 | 799 | 404 | 1,203 | 1,603 |
| 87 | 719 | 386 | 1,105 | 1,592 |
| 88 | 675 | 359 | 1,034 | 1,588 |
| 89 | 633 | 342 | 975 | 1,564 |
| 90 | 589 | 322 | 911 | 1,542 |
| 91 | 553 | 317 | 870 | 1,535 |
| 92 | 510 | 305 | 815 | 1,528 |
| 93 | 478 | 296 | 774 | 1,528 |
| 94 | 446 | 287 | 733 | 1,513 |
| 95 | 408 | 273 | 681 | 1,496 |
| 96 | 386 | 260 | 646 | 1,476 |
| 97 | 340 | 252 | 592 | 1,446 |
| 98 | 309 | 237 | 546 | 1,424 |
| 99 | 275 | 220 | 495 | 1,408 |
| 100 | 238 | 204 | 442 | 1,389 |
| 101 | 206 | 186 | 392 | 1,375 |
| 102 | 183 | 158 | 341 | 1,359 |
| 103 | 164 | 130 | 294 | 1,349 |
| 104 | 132 | 108 | 240 | 1,287 |
| 105 | 107 | 92 | 199 | 1,257 |
| 106 | 87 | 84 | 171 | 1,242 |
| 107 | 67 | 68 | 135 | 1,209 |
| 108 | 48 | 52 | 100 | 1,201 |
| 109 | 34 | 46 | 80 | 1,175 |
| 110 | 30 | 37 | 67 | 1,148 |
| 111 | 23 | 31 | 54 | 1,130 |
| 112 | 19 | 20 | 39 | 1,116 |
| 113 | 18 | 18 | 36 | 1,105 |
| 114 | 18 | 19 | 37 | 1,104 |
| 115 | 18 | 17 | 35 | 1,090 |
| 116 | 17 | 15 | 32 | 1,067 |
| 117 | 16 | 15 | 31 | 1,061 |
| 118 | 16 | 15 | 31 | 1,039 |
| 119 | 15 | 15 | 30 | 1,035 |
| 120 | 14 | 15 | 29 | 1,032 |
| 121 | 14 | 15 | 29 | 1,023 |
| 122 | 13 | 15 | 28 | 1,024 |
| 123 | 13 | 15 | 28 | 1,012 |
| 124 | 13 | 15 | 28 | 996 |
| 125 | 13 | 15 | 28 | 994 |
| 126 | 13 | 15 | 28 | 994 |
| 127 | 17 | 18 | 35 | 1,000 |
| 128 | 21 | 20 | 41 | 1,008 |
| 129 | 21 | 20 | 41 | 1,008 |
| 130 | 23 | 20 | 43 | 1,010 |
| 131–133 | 24 | 21 | 45 | 1,018 |
| 134–135 | 24 | 23 | 47 | 1,033 |
| 136–139 | 32 | 25 | 57 | 1,071 |
| 140–141 | 35 | 31 | 66 | 1,074 |
| 142–143 | 47 | 33 | 80 | 1,082 |
| 144–148 | 38 | 38 | 76 | 1,094 |
| 149–155 | 42 | 38 | 80 | 1,094 |
| 156–157 | 42 | 38 | 80 | 1,094 |
| 158 | 48 | 43 | 91 | 1,101 |
| 159 | 47 | 44 | 91 | 1,099 |
| 160–161 | 47 | 45 | 92 | 1,100 |
| 162 | 43 | 47 | 90 | 1,098 |
| 163–164 | 39 | 52 | 91 | 1,103 |
| 165–166 | 37 | 53 | 90 | 1,111 |
| 167 | 38 | 52 | 90 | 1,116 |
| 168 | 34 | 54 | 88 | 1,120 |
| 169 | 34 | 54 | 88 | 1,120 |
| 170 | 34 | 54 | 88 | 1,120 |
| 171–173 | 33 | 54 | 87 | 1,121 |
| 174–175 | 31 | 54 | 85 | 1,125 |
| 176 | 26 | 51 | 77 | 1,130 |
| 177–178 | 22 | 48 | 70 | 1,128 |
| 179–180 | 22 | 46 | 68 | 1,130 |
| 181–183 | 22 | 46 | 68 | 1,131 |
| 184–186 | 22 | 46 | 68 | 1,127 |
| 187–188 | 21 | 45 | 66 | 1,125 |
| 189–190 | 20 | 43 | 63 | 1,123 |
| 191 | 20 | 42 | 62 | 1,113 |
| 192–193 | 20 | 44 | 64 | 1,111 |
| 194–196 | 19 | 41 | 60 | 1,109 |
| 197–198 | 19 | 41 | 60 | 1,107 |
| 199–201 | 18 | 38 | 56 | 1,109 |
| 202–204 | 17 | 38 | 55 | 1,109 |
| 205–212 | 22 | 51 | 73 | 1,114 |
| 213–214 | 22 | 50 | 72 | 1,112 |
| 215–216 | 22 | 54 | 76 | 1,112 |
| 217–218 | 20 | 47 | 67 | 1,110 |
| 219–222 | 19 | 43 | 62 | 1,112 |
| 223–226 | 19 | 43 | 62 | 1,107 |
| 227–228 | 19 | 42 | 61 | 1,107 |
| 229–230 | 19 | 42 | 61 | 1,107 |
| 231–232 | 19 | 42 | 61 | 1,106 |
| 233–234 | 19 | 42 | 61 | 1,110 |
| 235–236 | 18 | 43 | 61 | 1,111 |
| 237–238 | 17 | 43 | 60 | 1,107 |
| 239–240 | 17 | 43 | 60 | 1,111 |
| 241–242 | 18 | 44 | 62 | 1,113 |
| 243–244 | 18 | 44 | 62 | 1,117 |
| 245–254 | 16 | 43 | 59 | 1,115 |
| 255–256 | 17 | 44 | 61 | 1,119 |
| 257–258 | 19 | 44 | 63 | 1,122 |
| 259–260 | 24 | 47 | 71 | 1,127 |
| 261–262 | 24 | 47 | 71 | 1,127 |
| 263–264 | 23 | 47 | 70 | 1,127 |
| 265–266 | 23 | 47 | 70 | 1,127 |
| 267–268 | 21 | 45 | 66 | 1,125 |
| 269–270 | 17 | 45 | 62 | 1,117 |
| 271–274 | 17 | 46 | 63 | 1,113 |
| 275–276 | 17 | 45 | 62 | 1,107 |
| 277–278 | 17 | 97 | 114 | 1,115 |
| 279–280 | 44 | 115 | 159 | 1,104 |
| 281 | 44 | 145 | 189 | 1,100 |
| 282 | 44 | 151 | 195 | 1,097 |

Use the direct sites for the next reductions. Type mentions include
parameters, casts and fields. Removing a helper can move calls into
multiple callers. In round 79, 23 fewer sites in some files were offset
by 21 more in others. Each method use counts once per source location.
The compiler sees aliases and excludes unrelated methods. Calls into
wrappers, concrete stores and other targets need separate review.
Diagnostics suppressed by lint settings can hide uses.

Player trades and losses, order linking, gate lookups and waypoint
changes share borrows. Unit class notes resolve inputs before gameplay
and recheck outputs afterward. The simulation computes smoke generation,
damage child scheduling, emitter motion and energy wall timing. The
renderer retains records and applies events.

The standalone replay now installs prepared scripts and exercises two
active units. A missing game roster previously left their timer steps at
zero. Both drivers now use the published session clock. A pause and
reactivation change update order before the fixture checkpoint. The
restored USTM digest verifies reverse traversal independently of the
final timer values. This still leaves full AI and storms outside the
standalone fixture.

## Round 80 borrowed reads and edits

The compiler found 81 fewer direct access sites in 16 files. No file
gained sites. The largest reductions were in units (959 to 906), scenario
(236 to 223), computer players (94 to 81) and pathfinding (117 to 115).
The highest remaining file counts are `scenario/entry.rs` (43),
`units/player_body.rs` (37) and `units/cu_fwd_view.rs` (33).

Group terrain and formation calculations share borrowed records. Player
setup, damage, upgrade checks and computer player decisions now gather
related facts together. Archive operations snapshot IDs and primitive
fields in order, preserving the completed prefix of a truncated read.
Scenario geography uses a borrowed World for town hulls, continents
and unit positions. Path detours inspect the first point, position and
count without cloning the waypoint list. Refresh after callbacks that
could have replaced or moved the unit.

For the next pass, inspect related reads and writes between callbacks.
Check all changed files with the compiler probe, including callers of
deleted helpers. A session may deliver queued outputs after each update.
Keep those delivery points where the next decision depends on them.

## Round 81 physics scheduling

[The first phase boundary](ee-sim-ownership-pivot.md#first-cut-at-the-boundary)
separates scheduling from the operations that can reenter gameplay.
`PhysicsTick` borrows only the clock and physics random stream. The game
and replay drivers still supply the owner for active lists, paths, unit
updates and the final flush. Keep the two sequences aligned as active-list
transfers move into a borrowed phase.

## Round 82 borrowed updates and searches

The compiler counted 61 fewer direct acquisitions on `ce21803a9d`.
Activation, removal and teardown yield only for final releases. Air
traffic and player healing resume after gameplay and selection changes.
Scenario scheduling returns due actions from a borrowed manager. AI
feature picks and graph searches read one World for the whole search.
Player checksums now use the session supplied by the game driver.
See [resuming after a callback](ee-sim-ownership-pivot.md#resuming-after-a-callback).

## Round 83 searches, visibility and player records

The compiler counted 81 fewer direct sites. Across rounds 82 and 83,
units fell from 905 to 848, scenarios from 223 to 207, A* from 115 to
82, combat from 85 to 79, computer players from 81 to 68 and AI from
72 to 54.

The A* tile and flood searches share a borrowed view across modifiers
and no longer dispatch through a 40-entry callback table. Visibility
updates yield for doppelganger changes. Player archives process file
sections under one borrow and release it before transferring groups or
units. Preserve partial load progress when a primitive read fails.

Garrison upgrades now resolve both technologies on the same player.
Building completion selects the worker's tree before research and reads
wall eligibility after construction. Scenario attribute records and
their capture samples share one borrow. Combat prediction and computer
player placement read the relevant records together.

## Rounds 84 and 85

Across these rounds the compiler found 150 fewer direct sites. The
largest reductions were in units (848 to 783), scenarios (207 to 174)
and computer players (68 to 44). The probes used the same source
instrumentation with a local Cargo dependency cache. The round 85
probe ran on `093f8d8f18`. Only a test fixture and documentation
changed before `671c5c3629`.

* Path requests sample each record from one generation. Restoring
  references can call back into gameplay. Take the pending batch
  before the first transfer and preserve the remaining work on retry.
* Scenarios assemble capture records from borrowed lists. Resets,
  object names and parent traversal use the same store. Camera restore
  reads the live state again after callbacks.
* Selection outlines, patrols, order destinations, levelling and
  linked building parts use borrowed records. In player traversal
  tests set the runtime object kind as well as the allocation size.
* Herd range, growth and admission decisions use the current roster.
  Computer players read town footprints, placement and adjacency
  against one map. Research binds the prerequisite and target together.
  Contagion still delivers its capture before editing the victim.

## Round 86

The compiler counted 90 fewer direct calls. Scenario manager and
element I/O now borrow the store and file through each stream operation.
The production unsafe count fell from 90 to 79. Movement clipping uses
a single map view, and contact and cargo decisions resolve the participants
together. Player capacity updates visit the matching roster in one edit.
Attack and healing decisions borrow goal state before delivering effects.

## Round 87

The compiler found 98 fewer direct sites on `53449c3cd4`. The last
change set the object kind in a citizen test fixture. Keep these phase
boundaries when moving their callers.

* Retire each goal generation before relinking its queue. Recheck the
  current slot after any destructor. Airport controllers retain their
  own generation while releasing aircraft and re-read the roster on
  advance.
* Group orders resolve the selected unit, player and current group
  together. Unit updates refresh after depletion and credit callbacks.
* Scenario placement, research, computer player construction and AI
  hunting resolve actors in the issuing World. Contagion commits
  membership changes after effects, preserving capture and draw order.

## Round 88

There were 71 fewer direct sites on `5793864de5`. The only subsequent
code change removed a redundant cast from the AI refund query. Transport
searches and path expansion now use the map and units from one World.
Construction goals and gatherers share a resource lookup, with distinct
entry points for a goal ID and a resource handle. Scenario text transfer
can resume with new records after localized validation errors. Research
and epoch transitions commit their statistics alongside player state.
Order handling re-resolves passengers and carriers after filtering.
Computer player routes, AI selections and shot prediction use borrowed
records until the next observable action.

## Round 89

The round 89 probe on `8b8e67a53a` removed 59 direct sites. The two
subsequent edits initialized the runtime kinds of four test units and
limited unused goal metadata to tests. The simulation now resolves town
geometry, member filtering and actor identity in the initiating World.
Draw observers can replace a member, so acknowledgements read the chosen
slot after the draw. Scenario depletion keeps the player recorded when
the resource ran out. Editor list operations use the borrowed scenario
store, with fresh lookups after callbacks. Path repair, carrier state,
retaliation and unit creation all gained borrowed phases.

## Round 90

The compiler found 64 fewer direct sites. Game selection readers pass
their owner explicitly. The two existing game session entry points in
`ee_game/src/sim_world.rs` remain the only implicit World sites in that
crate. The UI owns pending dialog messages and the simulation no longer
uses a scenario arena to retain them.

Production debits follow the linked computer controller. Public resource
operations still follow the player kind. Prices, income and debits use
the same account within each transaction. Contagion management selects
its victim and prepares the tick together. The standalone single-victim
API still runs both phases, releasing the borrow before effects.

Flight, gathering, preview placement, movement and selection now keep
their records together through each uninterrupted decision. In particular
the carrier can change after a filtering callback. Resolve the current
links before issuing the order.

## Round 91

Restore code carries the archive source explicitly. Scenario events read
their tree and targets in one phase. Production queue refunds, placement,
gathering and AI trade checks now borrow their inputs up to the next
callback. [Queue parity](ee-sim-queue-parity.md) tracks three historical
lookups that still return zero in this checkpoint.

## Round 92

The goal host now runs construction, movement and casting as ordered
operations. Four dispatch variants remain pending the queue comparison.
Class searches, terrain, resource scans, unit transfers, technology grants
and media planning share borrows.

## Round 93

The round integrates the upstream ee_base checked file handles and tile
types. The scenario driver delivers dialog, camera and round work after
the borrow ends. Combat and calamity decisions read their targets and
eligibility together. The pathfinder now scans a borrowed region grid.
This removes additional regional calls outside the primary count.
The separate queue behavior candidate remains outside this checkpoint.

## Round 94

The final birth transfer captures the swap list and roster bound
together. Notification and destruction still look up live generations
after each callback. Town saves register areas in one phase. Health
upgrades resume at the next linked unit after each panel refresh.
Computer-player saves retain their engine marker and the legacy reader.
Scenario capture records now carry resolved area geometry and class IDs.

## Round 95

AI and network unit orders share a borrowed admission cursor. Placement
takes the roster bound and queue together, then resolves each live unit
before insertion. A regression test caught a missing early return when
the chosen drop site is already the target tile. The forest walk again
finishes without sampling that tile. Area and morale operations now
resolve their inputs within the caller's World.

## Round 96

[First-tick restoration](ee-sim-ownership-pivot.md#first-tick-restoration) now stores typed fixups. Path and turret work runs between borrows in queue order. Unit AI, ghost placement, passenger clearance, trigger scheduling and linked goal repair use the supplied records through each uninterrupted phase. The linked timer test exercises two live arenas.

## Round 97

The [unit exercise driver](ee-sim-ownership-pivot.md#who-drives-the-unit-exercise) now owns placement and order delivery. Six of the 54 fewer sites moved there. The game also gained explicit reads for the formation menu and player dump, and two updates for roster and visibility work. This is a simulation-crate count. Other changes combine site clearance, transport repair, path requests, combat impacts, AI tributes and cinematic scheduling.

## Round 98

Scenario object capture now inherits its nesting scope from the caller. This retires a thread-keyed map on the session that the static-global scan could not identify. Trigger selection and commit surround condition evaluation. Unit streams capture the record kind with scalar fields before writing. Two duplicate archive adapters were folded into existing typed record methods, so the site reduction includes adapter cleanup. Network dumps, patrol transfers, takeoff queues and contact expiry now read their related records together.

## Round 99

Removed the last GoalOp and restored three queue queries that returned zero. See [Unit goal queue parity](ee-sim-queue-parity.md) for the isolated replay comparison. The swap cursor delivers camera changes before replacement and effects before final release. Pathfinding, player rosters, events and unit phases share borrowed records. Three UI and fixture sites moved to ee_game and the AI lifecycle shed four game accesses.

## Round 100

Wall placement and displaced aircraft read terrain and class information through borrowed records. The typed height query replaces the numeric UcHeightAt dispatch. Scenario choices, diplomacy, paths, AI and archive cursors resume from live records. Four upgrade and bonus sites moved to the game, which also dropped two network selection accesses.

## Round 101

Language model client state now lives on the session World. The network driver samples roster epochs together before acquiring its own lock. Deferred camera release, sight, placement, path capture, diplomacy and player restore use borrowed phases. There is one new driver site and one new renderer site, with a game read retired.

## Round 102

Moved the AI inbox and 128 cooldowns into session state. Player diplomacy and class media, unit transfers, projectile preparation, turret aiming, combat and route phases use borrowed records. Terrain samples only enabled pitch and roll axes together before capture. The editor gained a concrete class media driver. The [ownership pivot](ee-sim-ownership-pivot.md) records a remaining gameplay RNG dependency in the graphics manager’s physics step.

## Round 103

Removed the AI placement mutex and both atomic town coordinates. The game drives preview drawing and holds the preview section while clearing. Swap releases share the active list drain with pauses for notifications and destruction. Staged player publication and installed RTS slots now change alongside simulation ownership. The game gained two preview reads and three player publication and shortcut sites. Event, research, class media and ATC operations resume after callbacks.

## Round 104

The editor owns cursor, screen picking and ghost media delivery. Simulation borrows placement state and checks generation before removal. Replaced scenario store callbacks across 120 game uses, adding 72 explicit game sites including fixtures before consolidation. Editor forms now receive their owner explicitly. Combat, routes, roster changes, player ticks, citizen work and economy phases borrow their state.

## Round 105

Scenario script and editor drivers consolidated 40 of the 72 extra sites from the preceding round. Retirement now keeps computer scripts and their final release in one lifecycle. Search pools, runway inputs, area searches, goal records and harvesting borrow their initiating phase. The game drives calamity work directly.

The first units run diverged in CBEW, EFMU and EFST on seed 2. At byte 93,281,673 the effect used the next attachment point because delivery ran after the weapon tag advanced. Flush the trail before changing the tag or ammunition. This is a real reentry boundary even though the simulation only enqueues output there. A dedicated test now reads the live tag during delivery.

## Round 106

The driver consumes ordered first-tick restore tasks, including follow-up edits after release. See [the ownership decision](ee-sim-ownership-pivot.md) for the batch semantics. Game physics and town snapshots require two explicit accesses. AI timing, gathering, roster transfers and final holder release now use borrowed phases. Impact work carries the retained unit generation. Map edits recheck which surface is active after callbacks.

## Round 107

The medic prepares healing in the timer borrow, and citizen work checks production after firing. Queued media requests replace three GameWorld effect methods. The game handles profiles and initial chat in six explicit reads and edits. Player events, group archives, farm searches and path releases now share borrowed records.

## Round 108

Resolve each roster recipient when the slot walk starts, keep the selected handle through callbacks, then resolve the next slot anew. Swaps preserve the original ordered pairs. Player construction, retirement, contact transfer, sight, placement and utility queries combine work across callback-free intervals. Result announcements precede commitment. GameGroups still acquires the World on behalf of some group operations.

## Round 109

Removed Lists::Session. Placement now detaches the actual reference queue in its last edit, including entries appended by callbacks during processing. Graph planners use values and bounded tile plans register at machine attachment. Message selection, herd, patrol, group admission and sight use staged borrows. World save operations transfer snapshots, and gathering and attack restore their own links independently.

## Round 110

Game drivers now handle player creation, retirement and camera delivery. Map save and load use borrowed records. Placement release drains ordinary references together and pauses at each final holder. Test coverage includes reentrant queue growth, player allocation and partial load failures. The player sweep pins the unit count at its first step, then resolves each slot again. Newly scheduled units alter the next tick's collision period.

## Round 111

Player statistics now record cause and counters during the same edit, distinguishing killed cargo from the garrisoning player. Combined report counters, cast attempts and cost. Moved AI scheduling, network framing, localized text and path maintenance into explicit borrowed phases under their drivers. Batched group and region reads and sight workflows. Integrated renderer merge 0f25f5e438 before workspace verification. Rounds 105–110 were tested on their individual simulation branches before renderer integration.

## Round 112

Roster changes, placement, births and active list updates now advance under typed phases. Final releases and placement notifications run outside each edit. The game archives player lists and drives upgrade media. Standalone media runs the same cursor using one concrete store read and one write site. Transport, movement and aircraft decisions now retain their placement inputs through a single observation.

## Round 113

Immediate path queries finish their capture inside the initiating edit. Player economy, diplomacy and roster edits use the same borrowed records. The game drives player events and loads tile images from the intended session. A blocked route now prepares the landing check during removal. The [expanded compiler probe](ee-sim-ownership-pivot.md#measuring-the-last-shared-helpers) measures callers independently of direct acquisitions. UnitStep callers fell from 278 to 276. Computer player selection fell from 56 to 49, while notifications grew from 51 to 52.

## Round 114

Building completion gained a direct edit to carry payment, sight, replant and notification work up to each callback. This increased the direct count by one. UnitStep callers fell from 276 to 258, with_unit_in from 86 to 61 and player reads from 41 to 35. Loading successive fields now retains partial writes and the next field's prior value in one borrow. Map setup keeps the installed terrain's row bounds through script loading.

## Round 115

List changes now release references in their initiating phases. Map generation uses explicit game sequencing and three game edits to bind the installed grid, advance the height scan and publish the start location. The game supplies metadata and owns progress, profiling and carbon mode. The simulation retains the generation algorithms and retry decision. Two contagion helper accesses moved into the game driver. Scenario parent cycles now resolve to a missing member instead of recurring indefinitely.

## Round 116

Player delivery uses borrowed batches. Building completion keeps payment, sight, airport and computer player work inside the initiating phase. Path sampling uses the grazing and exit phases and one explicit game weather read. Active-list reset resumes after destructors and finishes within the last edit. UnitStep calls rose from 258 to 262. Computer player selection fell from 43 to 41 while notifications rose from 51 to 52.

## Round 117

Active lists now advance through placement, births, roster work and swaps until delivery needs the owner. Map region passes and jobs no longer retain an owner. Roster cleanup pauses for deletion, and complex placement uses the current borrowed class and terrain. Action planning fell from 21 reads to 14 and player unit queries from 11 to 7. Replacing the order interface increased target reads from 96 to 131. The expanded probe now also measures calls through shared traits.

## Round 118

Saved groups restore in the first tick and suspend for pending paths and destruction. Sector rebuilds continue through the path driver. Formation geometry uses the original recording. The game resolves storm membership, health, distance and radius together, and visibility uses one explicit game read. Target reads fell from 131 to 123, utility reads from 84 to 73 and action plan reads from 14 to 3. UnitStep calls increased from 261 to 263.

## Round 119

The last action plan read is gone. Group updates rose from 52 to 53 while group reads fell from 61 to 57. Target reads fell from 123 to 116 and utility reads from 73 to 67. UnitStep uses rose from 263 to 265. Spatial audio now projects visibility and queues playback inside the initiating edit. Dock launch reads terrain and commits yaw in one step. Group validation resumes with the current membership after each removal.

## Round 120

All 11 unit_model_state clients now use their live model and the last UnitQuery::read_for callers are gone. Removal resolves preload data in the lifecycle edit. After foundation unload the game makes one fresh read to recover the new class and player. Combat goals retain placement and target data across each borrowed phase. UnitStep sites fell from 265 to 254, target queries from 116 to 103 and computer selections from 43 to 35. Goal commits rose from 41 to 43.

## Round 121

Death now checks for remembered images and commits health in one phase when no image callback intervenes. The bounded unit save writer adds one direct read while removing eleven individual field accesses. Waypoint live_in calls reached zero. Target reads fell from 103 to 94, RecordQuery::live_in from 42 to 22 and RecordUpdate::commit_in from 49 to 36. UnitRecords::records grew from 81 to 83.

## Round 122

The roster writer keeps a shared World borrow through consecutive header and unit records. It hands control back for goal queues and pathfinding, then resolves fresh records on resume. Unit loading retains linked records during the edit. Tower delivery again runs before testing conversion effects. RecordQuery::live_in fell from 22 to 17 and RecordUpdate::commit_in from 36 to 29. Group edits and goal commits each grew by one.

## Round 123

Selection edits now include player slots. Economy decisions read the controller, balances and hero count in the initiating phase. Group inspections fell from 52 to 39, class reads from 46 to 36, target inspections from 91 to 84 and unit records from 83 to 80. Goal commits grew from 47 to 48.

## Round 124

Production eligibility, player power grants, goal reference replacement, animation voices, image publication and cargo transitions use borrowed phases. Group inspections fell from 39 to 36, record commits from 29 to 23 and unit record calls from 80 to 75. Goal reads grew from 27 to 30.

## Round 125

Patrol goal creation, saving queues, loading unit records, CP favorites and passenger losses migrated. Step::for_owner fell from 249 to 247, target reads from 80 to 77, unit records from 75 to 74. Class reads grew from 35 to 38.

## Round 126

Integrated the base file API changes through 91f99dfcbe. Patrol and swap restoration, passenger placement, combat goal cloning, splash resolution, resource-center loading and terrain search now retain borrowed state through consecutive operations. Repaired the two cargo death fixtures using live complex units and checked the retired base before collecting class statistics.

## Round 127

Game and replay share TickDriver admission, active queues, path scheduling, area and shift timing, player sweeps and flush. Collision settings are per session. VictoryCheck owns recovery, standings and departures. The core checksum, storm route draws, scenario schedule and calamity updates moved toward the same boundary. The seven extra direct calls are in the transferred tick and storm work. See [the engine plan](ee-sim-deterministic-engine.md) for why static site totals and phase coverage are both tracked.

## Round 128

TickDriver now samples one session for admission and sequences civilization, weather, and AI. The additional direct calls are one admission read, two AI phases and three storm state reads. Removed StormHost and the game over adapter. Collision commands, player orders, conscription, special orders, scoring and checksum traversal live in ee_sim. The replay fixture now checks ordered collision inputs, lockstep and outstanding scheduling state. It still needs an initial fixture. Read [the output audit](ee-sim-output-audit.md) before suppressing any output. The upstream screen migration lost quick-save naming. Restored it for named and toolbar actions.

## Round 129

The driver now admits AI after the calamity sweep, records tick-bound AI replies, and excludes profiling time from strategy state. Replant and dialog changes follow in round 130. Group markers use captured placement. Storms can survive absent graphics and restore legacy geometry before detail filtering. Special attack and special location casts start in simulation. The attempted 3,000 ms cinematic deadline delayed exit compared with the original headless game. This revision was never pushed as a tip.

## Round 130

A dialog completion now targets its simulation-issued ID and manager. The HUD holds the mapping to its local key. Replant proposals and accepted commands are distinct. Two direct reads resolve the accepted command and resume selection iteration. The cinematic transition occurs immediately after capture on the issuing update. The trigger shift and visual letterbox last 3,000 ms as before. This preserves headless timing. A graphical session can now leave cinematic mode before its visual transition finishes. See the [output audit](ee-sim-output-audit.md) and [calamity plan](ee-sim-calamity-boundary.md). Eighteen of twenty class kinds still require game startup. Start with conscription.

## Rounds 131–133

Round 131 moved conscription and both special orders through retirement into
simulation. Round 132 added line of sight. Finish each admission immediately
after releasing the issuing borrow. One additional edit binds live links,
and one additional read prepares the order before gameplay reentry. Capture
delivery uses the store's existing guard between edits. The compiler found
45 direct sites, up from 43. This count covers source locations, independent
of how often the spells run.

Round 133 connected the [standalone replay](../../crates/ee_sim/examples/support/physics.rs)
to this sweep. It now drains simulation orders and reports a game-owned
entry explicitly. The loader reserves holes for unsupported pre-0.30
contagions before attempting unit or media repair. Deferred notifications
keep their original position ahead of a spell. The game also snapshots
animation sound fields together, and the renderer resolves target and
weapon points before editing a borrowed effect.

[Sixteen classes](ee-sim-calamity-boundary.md) still require game delivery.
Next move morale start, delay, update, stop and restore together. Preserve
the original order of effect reservations, audio requests and the single
count increment. On expiry decrement only if this cast incremented the
counter. Check overlapping buffs, a dead or missing target, exact expiry
and a save before and after the delay with no output consumer.

## Rounds 134–135

Six of twenty [calamity classes](ee-sim-calamity-boundary.md) run without
game delivery. Morale owns its delayed counter, replacement effect and
balanced cleanup. Logic bomb preserves the mark and disable flags across
restore, handles protected targets, opens gates and restores wonder credit.
The two additional direct writes resume after a synchronous media request
and place the terrain mark. Both use the supplied session. Keep tracking
these sites as the game calls disappear.

Next move cloak group and variant membership, retirement and restore. Verify
overlapping casts, changes in group membership and target death against an
interleaved world with the same IDs. Keep game capture as an observer.
The remaining classes still call game code even with recording disabled.

## Rounds 136–143

All 20 supported [calamities](ee-sim-calamity-boundary.md) now run from
admission through release in simulation. Rounds 136–139 moved cloak, drop
object, teleport and time warp. All six periodic area passes use the shared
driver. Template loading takes explicit records and AI uses the world map
seed. Rounds 140–141 moved the six contagion orders. Rounds 142–143 moved
earthquake, hurricane, volcano and meteor storm. Save repair transfers
every cast into the owning list. The game no longer runs a class through
its capture recorder. Keep capture synchronous for live addresses.

This moved decisions out of the game at a cost of 33 additional direct
owner calls. The disaster code accounts for most of the latest increase.
Join scans, movement preparation and targeting over existing borrows.
Release before unit creation, hit effects, movement and final release.
Keep the old and new static counts visible.

Next advance weather with an explicit schedule and test restored storms
with no renderer. Move scenario round progression and approved civilization
data into standalone coverage. The fixture cannot load a complete match.
Retain the [engine plan](ee-sim-deterministic-engine.md) as the release checklist.

## Rounds 144–148

Storm records now live in the simulation. Activation, movement, expiry,
rain probes, wind and deadlines can run without a visual consumer. Publish
the day and yaw, then run the admitted storm sweep before pathfinding.
The game projects the changes and still reads legacy effect geometry.

Scenario pending work and round advancement run offline. Supply dialog
completions explicitly. Replay AI decisions with the published store,
script catalog, civilization choices and accepted replies. The Lua VM
holds a weak reference to a standalone store. The game handles file
lookup and timing. Session replacement invalidates an old AI turn.

Direct acquisitions dropped from 80 to 76 despite moving more logic into
simulation. Disaster targeting, spawning and contagion effects share
existing borrows. Release them before any effect that can change the next
candidate. The standalone driver still uses a synthetic weather deadline.
Dedicated tests run a scheduled storm through five ticks.

## Rounds 149–155

Scenario weather toggles now control the installed session. Disabling
weather retires its storms and stops deadline processing. Result checks
and departures use the same gameplay transitions in live and offline play.

The [batch API](../../crates/ee_sim/src/netmsg/batch.rs) applies the clock
header and preserves the two log positions. Eight fixed orders, selection
membership, saved-group recall and disconnects can run in the simulation.
Selection resolves the next member after notifications. Keep camera, UI
and sound projection in the game. Command handling increased the number
of direct inspections by four relative to round 148.

The hurricane fixture spawns a real complex unit, checks its transform,
health, placement, ownership and holders, then confirms reuse. It stops
before the placement queue drains. A new [save regression](ee-sim-calamity-boundary.md)
distinguishes a cached checksum ID from the current registered target ID.
Saving no longer mutates the source cast. The legacy archive has only
one ID, so a restored pending cast can still differ until retirement.

## Rounds 156–157

CalamityCheckpoint preserves both IDs for an active cast. Restore links
by class slot and registered unit in a fresh manager, including contagion
membership. A missing link leaves the destination untouched. This is a
simulation checkpoint for one subsystem. Legacy save bytes are unchanged.

The offline AI turn checks the script catalog, tick, roster and Lua session
before consuming replies. The scripted restore test checks the resulting
Lua memory. An explicit clock rate lets existing storms run on an installed
map without game publication. New routes still need roster and terrain data.

## Round 158

Simulation now executes the 14 UnitCommand variants directly. AI and
network deletion both refund before killing the unit. The game no longer
handles diplomatic stance, direct unload or unit improvement as opaque
message bodies. Recheck the owner and target at execution, including after
a transfer, death or failed placement. The new execution paths added six
direct inspections and five updates in simulation. Group orders and
several player edits still pass through the game at this checkpoint.

## Round 159

The game no longer dispatches group orders or gate construction. Gate
construction reads the named player. Walls use the named selection.
Path and created-class results still update the record. The simulation
now locks civilizations after timer notification, advances the sender's
epoch and cancels selected improvements. The [command inventory](ee-sim-deterministic-engine.md#command-ownership-after-round-169)
separates remaining game edits from admission and presentation.

Standalone area queries work from installed terrain and roster data.
Storm endpoints can use borrowed continent records. Full scenario triggers
still need the published header. Storm path requests and footprints need
the game path manager. The next proof is a portable match load and restore
with AI, pending effects, roster, path state and commands.

Static direct sites stayed at 91. Shared clearance input resolution
removed an inspection, and epoch handling added one. Disband queues an
effect in an update. The remaining sites are technology 32, units 22,
network messages 16, app 7, scenario 6, A* 4, cp 2, combat 1 and world 1.
The plan began after round 125 with 28 direct sites. Moving decisions
inside simulation expanded this count. Keep counting by source location
and preserve callback ordering when converting these to borrowed edits.

## Rounds 160–161

LoadQueue::records_for drives first-tick repairs for live and standalone
play. Drain it before any commands. Restore has to finish before resolution
detaches. The shared loop adds one explicit World update site in ee_sim.
Deferred terrain restoration uses the destination's published map during
a staged load. Headerless sessions use their installed map. The game still
reads and applies the initial tile data when decoding the save.

The replay fixture now restores its seed through the queue. Live physics
checks that the multiplayer chunk belongs to its destination session and
only arms the seed after all eight counters load. A truncated counter block
cannot leave the seed pending. Earlier clock reads can still partially apply.

Next move World and Areas records out of the game. Keep diagnostic dumps
external. The [first-tick notes](ee-sim-deterministic-engine.md#first-tick-after-load)
cover the order of reentrant releases and the remaining session locks.

## Round 162

World and active-area restoration now run in simulation. Deferred work
releases old references outside the borrow, preserving active and tile
order. Only a diagnostic dump crosses back to the game. A single session
lock covers both queues. Abandoning a load clears its pending seed too.

A fresh child process restores the fixture from saved words and ordered
collision inputs. Compare each selected word with the parent, including
event order. This still relies on fixed fixture definitions. The same
round adds standalone weather pathfinding, time and difficulty triggers,
victory resolution and AI reply checkpoints. AI and network unpacking
share the borrowed placement scan.

## Rounds 163–164

The simulation can run a two-seat scenario through a delayed resource grant
and victory without a published game header. The saved manager payload and
the production world-order codec now travel with the fixture. The first
checkpoint has only one of two units active. Restore the actual step lists
and their holders instead of assuming both units are active.

Use explicit offline roster selection. Without it, a missing live header
must not expose staged players to scenario queries. Unsupported scenario
actions remain errors. The restored AI path runs micro and strategy on
installed seats. The script and reply checkpoint excludes client settings
and credentials. Explicit speed changes and vote proposals run in simulation.
Rain and snow now use the same saved fields and footprints in both paths.

## Rounds 165–166

The new offline::advance entry point runs an admitted standalone tick
through player and unit updates, weather, casts, AI, scenarios, victory
and flush. Apply restore work and commands first. The [two-seat example](../../crates/ee_sim/examples/support/match_replay.rs)
now runs Lua purchases, weather and scripted victory through 4,096 ticks.
Its match definition is fixed. It cannot yet import arbitrary retail saves.

The synchronization calculation now includes installed resources without a
published header. The original physics fixture's trace changed from
fe077d57f6044f93 to a27725ecb25ceb02. An isolated diagnostic subtracted
only the slot-one food contribution from each tick's checksum and reproduced
the old trace exactly. The final lockstep value remains 4b82355e.

Live table loading extracts turret transforms from the model definitions.
Rendering can retain draw data after manager retirement without retaining
the corresponding simulation units. A queued visible frame can therefore
release the unit sooner than before. Check linked effect creation, projectile
impacts and nested media requests before assuming every consumer is optional.
Scenario reentry and cheat execution now batch edits until a call can reenter.

## Round 167

Installed clocks supply the timer, combat, AI and pathfinding reads that
previously used zero without a published header. Live reads keep their
published values. A configured session can now advance technology and
calamity class references without a media consumer. Device work and some
nested template loads still need the game. The projectile flight and
recoil calculations are in simulation. Rendering still drives the effects
manager, including linked creation and hit delivery.

The five direct World accesses in unit_commands.rs became two. Class
load and release added three accesses in calamity_record.rs. The net
count stays at 90. Keep callbacks outside the borrow and look up the
current seat again when a callback can change ownership.

## Round 168

The server replay cursor applies validated remote records, counts broadcasts,
tracks fast selection by player, handles slot changes and reports the first
unsupported command. Immediate edits share the live decoder. The two-seat
replay now installs one server tick at a time, carries selection IDs across
processes and keeps the clock unpublished. It still uses a fixed match
definition. General group and unit orders need separate replay coverage.

The shared effect store advances shot and beam deadlines after pending
destruction. The renderer still owns the live store. Logic bombs now use
installed animation-zero radii. The technology template walk, cheat admission
and approved civilization grants run in simulation. Lua help, tribute and
diplomacy can use installed players. Computer checksums include population,
town and danger values without a live controller link. Check the full
[delivery audit](ee-sim-output-audit.md) for the remaining dependencies.

## Round 169

The standalone server accepts one ordered batch and advances at most one
physics tick per call. It checks for outstanding work, finishes saved repairs,
reports skipped host dumps and returns ordered outputs even after partial
failure. Queued daylight changes apply at the next boundary. The replay
cursor saves that queue with selection IDs. The two-seat proof now restores
between posting and applying a command.

Group records preserve writeback. Unit commands use the live selection walk,
including return-to-base. Scenario population changes, tribute, diplomacy,
manufacturing, and projectile deadlines have standalone coverage. The host
still creates live effects. A portable checkpoint of an arbitrary match
needs more than the cursor and the fixture-specific physics archive.

## Round 170

Standalone Lua now reads installed technology, pricing, memory, exploration
and placement facts. Session data supplies weapon counts, projectile
endpoints and effect scheduling. Class actions and renames use installed
units. The construction test exercises a registered citizen, raised terrain,
movement projection and reservations. Weather and terrain checkpoints are
public simulation APIs. Portable earthquake saves omit viewer camera and
shake values. The legacy save layout is unchanged.

## Rounds 171–173

The restored two-seat child now calls Server::step and checks each selected
word against a reference using the lower-level driver. Apply active-list
repairs before fixture edits. Reversing those steps caused the next collision
period to differ at tick nine. Replay handles civilization timers, debug
collision edits, chat, cinematics and authorized civilization grants with
explicit local fields. The headerless Lua path reads threat and wonder data
with the same diplomacy and visibility checks.

The session supplies weapon chains, animation-specific bounds, attack
points and turret mappings. Queued standalone projectiles now retain
target generations, transfer them on swaps, settle deadlines and release
references. Restore projectile bytes only after installing matching graphics
and unit IDs. Weather can save pending searches and separately keyed graph
requests. Land movement and region-bound healing use installed terrain.
The renderer still manages the connected visual objects. See the
[architecture notes](ee-sim-deterministic-engine.md) for limits.

## Rounds 174–175

Standalone replay now sends the exact admitted command bytes to a child
process, including supplemental fields and pending daylight. The portable
clock section preserves the saved gameplay fields, exact speed, remaining
ticks and three random streams. Both game and server apply the receiving
session seed before delayed repairs. The child restores the terrain before
validating the AI danger layers. Pending land routes, delivered waypoints
and mixed graph queues have independent restore tests.

Player repair, slot replacement and deferred AI manager decisions now
use simulation routines. Scenario technology grants and weather admission
can run from installed data. Tick startup reads its session without taking
the arena lock. Session services and their own synchronization still exist.
The fixed match does not exercise arbitrary campaign saves.

## Round 176

The standalone turn section restores the admitted command cursor, clock,
RNG, active casts and contagion, area effects, projectile timing, land
queues and weather. See the [restore order](ee-sim-deterministic-engine.md#standalone-turn-boundary).
Keep content, terrain, player and unit data and scripted inputs alongside
the turn. The two-seat fixture is still a constructed match.

Commands now settle refunds before disband effects. Group orders and
scenario selections share existing edits, with callbacks between live
lookups. A test follows an AI wall order through promotion from pending
to running in the same tick. An unpublished citizen can run before the
physics clock exists. The integrated renderer retains projectile timing
on repair and unit replacement.

## Rounds 177–178

The two-seat replay carries the roster, player ledger, scenario and
victory settings, an ordinary unit archive, the exact AI cursor and the
installed scripted controllers. The child compares the full ledger and
command cursor alongside the physics, weather, scenario and AI words.
A construction test issues a wall order, pays for one foundation and stops
when the second piece is unaffordable.

The simulation runs upgrade transactions for connected and standalone
sessions. The game still delivers sounds and graphics between edits.
The connected cast regression verifies counts before and after the caster
changes players. Storm scheduling, warp placement, drop creation, stance
orders and technology purchases share more of their existing world borrows.

The same compiler probes at round 168 and round 178 show the limits of
the direct count. UnitStep::for_owner stayed at 276. Calls to with_unit_in
fell from 40 to 35 and map_records from 42 to 39. Concrete WorldStore
inspect/update sites rose from 5/6 to 9/10, including archive entry points.
These layers overlap. Measure them separately with --boundaries.

## Rounds 179–180

The standalone match archive now carries a dense weather map and its routing
data. The replay child installs the roster, terrain and opponent units before
restoring the server turn, scenario and AI. The human actors still come from
the fixture. Separately, the unit archive can restore a complete population
on an existing map with different local handles while preserving x chain,
tile and combat region order. Coverage includes idle complex units. Active
orders and arbitrary retail matches remain outside this checkpoint.

The game formats result, adaptation and insurance messages and plays scenario
sound files. The simulation selects the outcome, values and filename. The
output audit lists 28 production variants, 20 requiring synchronous delivery.
The compiler probe counted 275 UnitStep::for_owner sites, down one from
round 178. Concrete WorldStore calls were eight inspections and 11 updates.

## Rounds 181–183

The installed AI can set formation and issue a forced move to an installed
map. Tests check the order and group destination and reject a missing path
manager. Queue delivery and actual movement need separate verification.

Occupied terrain now pairs with a complete unit archive. Installation
rebuilds both players on fresh terrain, including the x chain, tile and
region traversal order and live ID lookup. Ambient decay, waypoint deques
and empty goal queue timers can round-trip. A missing unit prevents turn
restore before the clock and RNG change. The two-seat process still builds
its human actors from the fixture at this checkpoint.

The match snapshot shares a world borrow across the roster, map, server,
weather, land routes, controller state and scenario manager. Lua memory is
saved after release. UnitStep::for_owner fell from 275 to 248 sites.
Concrete WorldStore inspect/update counts are 7/11. The direct GameWorld
count stayed at 68. This still leaves substantial indirect access.

## Rounds 184–186

The two-seat replay restores every player list from the match archive.
The active list and its two pending queues preserve their order and held
references. Each child saves the match for its successor. The parent
compares each intermediate archive byte with uninterrupted play. Eight
fixture words still come from the parent at each boundary. Two detached
passengers, fire data and scripted purchases remain outside the roster.

Server turns now include collision settings and the sampled period. The
installed AI delivers deferred routes and moves a worker across a tile
boundary. Sample the installed clock and bypass the region shortcut when
there is no region grid. Verify departure and arrival tile membership.
The eight-tick test does not cover the end of the route.

The compiler probe requires a unique control warning for each build.
UnitStep::for_owner fell from 248 to 238 sites. Concrete WorldStore
inspect/update counts fell from 7/11 to 6/10. Direct GameWorld sites
remain at 22/46. The production global scan still finds no mutable state.
These results leave session locks and shared gameplay helpers to remove.

## Rounds 187–188

The two-seat replay restores the worker on a precomputed route and
checks the route, motion and arrival against uninterrupted play. Each
child passes its own save and all eight fixture words to its successor.
Compare the terminal save as well. Location orders now have portable
identities. The installed AI test follows the worker through the end of
its route. Weather restores exercise a 96-tick sequence including storm
limits. These fixtures still require explicit content and script setup.

Direct GameWorld calls fell from 68 to 66. UnitStep::for_owner fell
from 238 to 227 and WorldStore inspect/update from 6/10 to 5/8. The
production scanner still reports zero mutable globals. Session-local
locks and indirect access remain.

## Rounds 189–190

MatchArchive::resume checks the installed roster, ledger and units,
then restores turn, scenario, strategy and controller state. The two-seat
worker now starts from an issued order with no prepared route. It requests
one path, walks through the saved waypoints and finishes the order. Portable
unit saves include attack targets, mixed queues and attacker counts.
Group targets and pending searches remain outside this codec.

Projectile tags use the simulation clock. Visual shots retain the
calculated path and speed. A device failing to load a sample leaves the
simulation upgrade link unchanged. Casterless earthquakes no longer look
up an origin after loading media. See the [scenario coverage
audit](ee-sim-scenario-coverage.md) for the remaining standalone actions.

The compiler reports 63 direct GameWorld sites and 221 UnitStep::for_owner
calls, down from 66 and 227. WorldStore inspect/update stays at 5/8.
The production mutable-global scan remains clear.

## Round 191

The server comparison interleaves two instances from identical setups and
admits ordered batches alone. It compares every archive byte on all 4,096
ticks. One instance resumes from its own bytes five times. The separate
fresh-process scenario retains the scripted refund counter outside the match.
Portable saves validate retained projectile endpoints and support ground
attacks and healing. Migration resolves seats from the installed roster.
Scenario placement registers eligible land reinforcements before later
actions can refer to them. Graph restore resolves request owners after load.

The compiler found 220 UnitStep::for_owner calls, five concrete WorldStore
reads and eight writes. Count each family separately from the direct sites.

## Rounds 192–193

The combined tree includes the renderer changes at `4803a440c8`.
Gathering orders restore current and previous resource claims separately
from storage links. Projectile updates carry their borrow to the next
recoil draw or final release. Installed players can scout water and terrain,
place markers and eligible land units, and transfer ownership through
the scenario swap phase. See the [coverage audit](ee-sim-scenario-coverage.md)
for selector and class restrictions.

The compiler found 211 UnitStep::for_owner calls, five concrete WorldStore
reads and eight writes. Two new direct writes brought the direct total
back to 64. The shared helper counts overlap with direct acquisitions.

## Rounds 194–196

The admitted tick supplies effect timing and batches apply first-tick repairs.
Standalone saves carry all units in the two-seat replay, including temporarily
inactive ones. The tests also cover active build, repair, gather and boarding
orders, cargo slots, off-map membership and transfers. The combined comparison
now checks transient storm changes alongside the complete match archive.

Storm creation shares the simulation route and footprint sequence. Typed
weather and spell choices replace host decisions. The simulation owns active
area effects and emits chat, local flares and fades. UnitStep callers fell
from 211 to 191 and direct World sites from 64 to 60. The store has five
inspect and seven update callers. These counts overlap.

The first gate exposed a lobby test using a synthetic epoch catalog with
the live fallback for an out-of-range selection. The catalog now carries its
own fallback base. Live title IDs and the golden are unchanged.

## Rounds 197–198

Live and standalone scenario entry points now execute the same concrete code
without an injected game implementation. Camera, cinematic, player, weather
and graphics presentation uses ordered outputs. The game finishes SMEW with
camera path progress. The simulation computes trigger checksums from the
supplied physics inputs. It resolves graphic definitions and advances the
same random stream without a renderer. Tests exercise reentry during placement.

Installed AI seats start from explicit match options and difficulty. Keep
that path separate from restoring running controllers. Saves now retain
selection order, fixed groups, formations, movement groups, pending promotion
aliases, reserved destinations and finished group references. Requests still
owned by the path manager require the following checkpoint work.

Direct World access stayed at 60. UnitStep callers fell from 191 to 190.
Typed media submission sites rose from 21 to 29 as game calls became outputs.
The store still has five inspect and seven update callers. Area templates
no longer need their own mutex. Mutable effect records still use a lock.

## Rounds 199–201

Standalone dialog output carries the posted message and its logical ID.
Recorded completions precede the batch, including zero-tick batches. A
stale receipt cannot dismiss a later dialog. Two interleaved servers now
exercise repeated receipts and save across both messages. Installed AI
restores its initial seed before loading scripts. Full match saves restore
group routes in manager order together with land and weather work.

The shared command pass covers member walks. Storm planning samples the
map and initial draw under the same borrow. Six instant turns and Carrier
Strike's unset attribute now use the live behavior. The compiler reports
188 UnitStep sites and five reads and eight writes through WorldStore.
These families overlap the remaining work and should be tracked separately.

## Rounds 202–204

All 5,314 linked campaign effects in the 26-file sample now have
standalone selector paths. Runtime validation remains essential. The
[coverage audit](ee-sim-scenario-coverage.md) distinguishes 507 creation
candidates from 598 linked creations. Surface ships, aircraft, transports
and flare transfers have new fixtures. Object orders, cinematic starts and
immediate plague and leprosy actions use installed inputs.

Standalone Lua seats can inspect terrain, workers and storage and submit
gather and drop-off orders. Batch admission rejects orphan message fields
before consuming daylight or tick debt. Full match saves retain unload and
exploration orders, group path ownership, player modifiers and canceled
cinematic timers. The compiler reports 187 UnitStep acquisitions, five
WorldStore reads and seven writes. The separate caster lookup moved into
asset preparation. Retirement still releases the world for visible output.

## Rounds 205–212

The destination World now owns storms, active casts, the live area table,
load fixups, repair lists and defeat policy. Random draw tracing owns the
optional unit label. Shared assets no longer alias those gameplay records
across Worlds. A reset discards staged weather, searches, pending moves,
AI schedules and unit records. Individual cast and weather actions still
release the borrow for observers and gameplay callbacks.

Removing locks exposed additional direct calls. The compiler counted 81
at eb7a216ec7, then 73 after spell snapshots, retirement and save loading
were combined with the owning phases. There were 55 at round 204. Keep
reducing the calls by passing records into phases. Prioritize the physics
clock, path manager slot and random streams that still use shared state.

Standalone archives now carry deferred shifts, roster and unit-pool state,
active production and research, and formation member movement. The ordered
replay selects a moving worker, saves and recalls the group and changes
formation. A shorter test orders the return trip and resumes mid-route.
A paid training order continues through placement after restore. Scenario
and AI coverage remains conditional on the installed roster, terrain,
definitions and supported unit state. Static selector counts are an audit
of available records, not end-to-end campaign results.

## Rounds 213–214

[Installed Lua commands](ee-sim-ai-commands.md) covers all twelve
previously gated bindings. The command paths now use installed records for
the supported classes. Keep permission checks for test-only spawning.
Independent tick tests remain necessary for each command's full lifetime.

[Scenario creation](ee-sim-scenario-coverage.md) accounts for all 598
linked selectors, including the built-in empty selection and Off Map
definitions. The static classification counts 591 possible spawns and
seven no-spawn paths. It does not establish full mission playability.

The World owns the seed pending first-tick repairs. The game decodes path
sections before installing the records and scheduling their repairs in
one edit. Mutating the installed path manager requires a mutable borrow.
The manager still checks out its queues for callbacks. Follow the
[path ownership plan](ee-sim-path-ownership.md) for the remaining work.
The 72 direct calls and 1,112 owner mentions measure separate layers.
The owner count excludes game-side save-block handling.

## Rounds 215–216

[Path ownership](ee-sim-path-ownership.md) moved queues into the World.
This removed the manager's 16 lock sites and added four direct World
edits. The next targets are the host actions that still need a detached
queue. Reject stale graph IDs before publishing a path. Preserve the
sub-sector free list, straight links, actual map edges and continent grid
when testing restored orders. A worker crosses two sub-sectors after
terrain reload. Boarding removes the passenger from the map and unloading
restores its occupancy and transport capacity.

[Clock ownership](ee-sim-clock-ownership.md) records the outstanding
transition. The capture stamp, game observations, forest regrowth and
physics phase data no longer need to own a writable clock. The session
still holds it. Keep the timer callback outside a World acquisition.

Standalone checks now exercise a hit before and after a mid-attack save.
EEAI stores the home and placement state used by the danger response.
Preserve the last-attacker hold and both counted group attacks on restore.
Check the individual checksum components as well as the wire checksum.
The area and hurricane tests compare registration, expiry and retirement.
These fixtures do not cover arbitrary retail saves or full campaign play.

## Rounds 217–218

The standalone physics fixture now checks ground splash, target replacement,
exact worker and group destinations after restore, and four rejected terrain
orders that leave match bytes intact. Two independently installed terrain
graphs use the same dimensions and diagonal edge math as the game. A native
cross-sector walk from (5,1) to (5,9) matched over 150 ticks.

Spell timers and the first mutation share a borrowed World. Path queues
combine detaches and commands and publish spares across callbacks. Replay
admission shares the first command edit and pending daylight commands retain
their order on the server. The session clock still owns saved time.

The renderer retains effect resources and a weak clock observation instead
of the World. Icon queueing uses the selected texture. Fallback media setup
still advances the physics stream, even for an empty list. Explicit media
skips that draw. Preserve that sequence until setup belongs to the simulation.

## Rounds 219–222

Path scheduling decides the next queue and completes capture when returning
the queues. No final read phase remains. Ordinary surviving walkers retire
with their machine. A final destructor still yields and checks the generation.
Bounded searches leave their slot available to replacement during callbacks.

Quiet spells bind and register together. Effect callbacks still see the
previous handle until teardown, and a callback can replace its generation.
Citizen ring searches, mine retries and continent choices return owned facts
without storing a random stream. Naval gathering updates waiting physics
before the animation draw. Standalone and live ticks consume the start flag
on completion. The EECL decoder rejects invalid timing before publication.

The terrain checkpoint retains live sight counts. Nested transports restore
both manifests. After unloading the inner carrier it can move and release
its own passengers. The loader rejects cycles before changing the roster.
See [the tick plan](ee-sim-deterministic-engine.md) for remaining gaps.

## Rounds 223–226

The simulation now resolves the editor placement map and the transfer of
departing aircraft. The game supplies script bytes. The transfer keeps the
post-conversion aircraft and its original flight timing. A foreign editor
map handle is rejected. The AI uses the installed controller to identify
human tribute recipients. The trace path writes enabled lines directly to
debug output, including early lines previously sent to stderr.

Point patrol checkpoints carry both group and member routes, current target,
references and direction. An installed land unit can continue the registered
GetNextPatrolPoint script after restore. The test rejects missing physics and
compares the next destination. Town holds and empty routes remain unsupported.

Timer reporting belongs to each physics session. A stop acknowledgement follows
shutdown and debt clearing. Network startup still needs a separate change.
Effect drawing no longer retains gameplay RNG. Media setup still needs a
session check and can draw from the game stream. A restored particle can
resume at its saved headless position instead of its last displayed position.

## Rounds 227–228

Native diamond terrain retains playable cells and corner gaps. Routing
hashes now work after the native path manager discards its lookup grids.
The patrol test restores a second time on the return leg. It still drives
the arrival actions manually. Restored movement needs the standalone rate.

Cinematic end is decoded once for live commands and replay. Player departure
keeps its original owner through the camera transition. A farm move commits
geometry during simulation. Paused editor frames project only the preview.
An AI replant on an edge reserves IDs for every geometrically possible plot,
including occupied plots. Queue reclaim and budget growth now share one edit.

## Rounds 229–230

Start time enters through the game session before network acknowledgement.
Timing boundaries consume the sample. Speed changes verify the recipient
and server autosave resolves its debt and eligibility in one edit. Drawing
marching icons leaves saved effect fields alone. Disaster and terrain
sampling borrow the admitting random stream.

Graph launch, untraced group assignment and queue reclamation now stay
under the borrowed World when possible. A traced machine checks its original
installation before returning. The patrol test follows a real movement leg
after a scripted reversal. Native terrain preserves repaired singleton areas
and diagonal corner identities.

## Rounds 231–232

Tick admission borrows the installed session. A weak script reference
cannot start physics. Unit sweeps carry the recording they admitted and
sample the completed tick at the end. The first cast edit resets player
shake. Group graph requests bind during admission and release their
waiters in order.

Patrols now move through all four legs under physics. Each crossing
checks restoration after departure. The scenario hero restriction and
opponent reward checks use the installed roster. Research and epoch
counters resume from saved selections. Gate terrain restoration still
excludes routes that depend on changing gate ownership.

## Rounds 233–234

Speed changes require the receiving World. Clock completion rejects a
replaced session. Weather and terrain sampling borrow the admitted random
stream. Standalone combat now considers installed influence, visibility
and terrain. Paid research and moving surface ships resume in a fresh
session. Native probes restore weather, time, RNG and route history on
eight saves. Full player restoration remains open.

A release comparison caught a missing full route at tick 9. Publishing
the short search moves its manager out. Save the pool before that move
so a reset cannot silently cancel the continuation. The first corrected
profiles were units and effects. No golden changed.

## Rounds 235–236

World owns the physics clock and exact standalone speed. Retained readers
observe a copy. The four observation lock sites still serialize publication,
retirement, reads and commits. The five timer calls in the driver share one
direct update site. A retired session cannot spend debt in a replacement
World. Activation publishes time, releases the borrow for the observed draw,
then checks the session before continuing.

The native reader stages class upgrades and neutral unit state including
movement and attack orders. Full roster installation remains open. A new
path regression requires ASRN 4 followed by 1 after resetting a live pool.
The old publication order fails the assertion with only operation 4.

## Rounds 237–238

Calamity shutdown walks stops and releases in one pass, retaining the
original release prefix and resampling after observed callbacks. The
direct inspect count fell by one. Path saves hold their reservation across
output. A pool reset releases pending walkers up to each destructor.

The standalone server checks debt and applies daylight at the end of load
repairs. It samples scenario speed after the batch even on an idle turn.
Installed Lua dispatch samples time before each job. Native player decoding
validates all seats against supplied object, technology and AI catalogs.
This stages the records. Installing classes, binding references and starting
the controllers still require work.

The compiler boundary probe now identifies the five private timer callers,
eight SessionClock saved reads, one snapshot and one retained daylight
sample. Concrete WorldStore calls include five inspections and eight edits.
UnitStep has 188 for_owner callers. These figures overlap across helpers.

## Rounds 239–240

Direct standalone turns initialize the round and pending projectiles
during the first activation edit. Civilization input demand is sampled
after activation outputs. The owner check still guards timer commits.
Check area timing before applying a turn save so inconsistent archives
cannot change the destination RNG.

Under units and combat the driver alone asks for tick authority. All 27
stream checks use gameplay_random, including group orders from an admitted
Lua command. A script command can borrow the stream and has no authority
to advance time. Its two new store branches remain in the boundary audit.

The compiler reports 179 UnitStep callers and seven concrete store edits.
Goal reads rose from 26 to 30 while cast and gather decisions stopped
fetching the target, class and unit independently. The native probe now
constructs class databases in fresh Worlds from compiled inputs.

## Rounds 241–242

The simulation owns area icon retirement and the standalone checkpoint
includes queued icons and their holders. Connected play still uses the
manager to decide admission. Moving the lifetime logic added one direct
inspection and one edit. The compiler counts 176 UnitStep callers, five
saved-clock reads and 62 unit record reads. Timer callers remain at five.

The private native loader restores identities and player chains before
binding resource centers and staging orders. The eight real saves include
two Guard Towers whose range level is two after one legal purchase.
Reject impossible levels and duplicate IDs. The loader cannot yet resume
a complete game. See [native save coverage](ee-sim-native-replay.md).

## Rounds 243–244

Only scoped Lua commands can write to the standalone arena. A weak VM
handle retains read access. Tick admission takes its table snapshot under
the first World borrow, before an observed random draw. AI decisions and
game log headers use explicit database inputs. Connected icons now apply
detail filters to projection, retaining simulated counters at low detail.

The private loader installs the terrain before binding saved patrols,
orders, holders and computer strategy state. A missing resource ID below
its owner's allocation cursor can represent depletion. Retain the live
loader's empty link and reject never-issued IDs.

The direct count remains 62. The compiler reports 175 UnitStep callers,
31 controller selections and 55 utility reads. Scenario edits rose to 37.
The store has three write_at callers after removing the weak VM edit.

## Rounds 245–254

World owns the clock. Readers outside the simulation receive a published
copy. The shared data lock and the path goal mutex are gone. The random
stream still has shared users. Preserve the ordering of reseeds, observed
draws and trace writes during that migration.

There are 16 direct inspections, 41 updates and two prepared updates.
UnitStep callers dropped from 175 to 168 and controller selections from
31 to 29. Scenario edits increased from 37 to 39. Count these families
separately because one caller can reach several of them.

The [native replay procedure](ee-sim-native-replay.md) covers standalone
play from recorded saves through the final report. Saved local player
selection and sight restoration both affect later AI and farming decisions.
The new `native_match` executable independently drives each recorded
batch, including pauses, on the session's private World. Compare connected
reloads starting at CT 1. Compare the initial standalone sample with the
original save tick after resetting the input contribution to the checksum.

## Rounds 255–256

The continent manager belongs to World. A flood repair borrows the
installed grid and picks the map by session, including while the grid
is checked out. The live game and standalone repair both test a blocking
building being placed and removed. Path capture nesting belongs to the
manager. The transport no longer keeps a separate random stream handle.
The canonical stream is still shared. An observer may reseed it between
draws, and pending outputs must run before the following draw.

The UI set lookup and the post-delivery random draw each account for
one additional direct owner call. There are 17 inspections, 42 updates
and two prepared updates. The wider census increased by four. UnitStep
callers declined from 168 to 161 and combat target reads from 53 to 47.
Game session lookups dropped from 14 direct and 29 wrapped to 9 and 25.

Portable saves now distinguish Gaia from absent players and the server
slot from a lobby seat. Occupied tiles, the spatial chain, and contact
lists are independent. Some retained dead units are still reachable
by a last attacker or attack reference. Keep them out of the live player
list. The native loader releases staged link IDs after successful repair.
Do not claim full second-save support. Physical models, herd records,
script commands and additional active unit state still require work.

## Rounds 257–258

The gameplay_random accessor is gone. Unit actions, exploration, eruptions
and candidate shuffles now draw through World, preserving the delivery of
pending outputs between draws. The canonical stream still has a shared
handle and a mutex. Count access through aliases separately from direct
field reads before changing ownership.

Direct acquisitions rose from 61 to 63. Selection adds an inspection and
an AI condition adds a prepared update. The hook module trades one update
for one inspection. The totals are 19 inspections, 41 updates and three
prepared updates. UnitStep callers fell from 161 to 155, combat target reads
from 47 to 46 and utility record reads from 54 to 51.

Portable archives check physical model geometry, herd and grazing links,
script signatures, group gathering orders, projectile attacks and paid age
advances. Rebuilding the AI influence grid must reproduce the live grid.
Pending influence updates can violate that condition. Keep the rejection
until those updates can be represented. A native replay matching to the
end still leaves a separate test to pass. Save the loaded session again,
restore it into a fresh world and compare both continuations. The current
probe rejects unsupported complex actor state. Account for distinct sight
images and AI resource centers when checking unit reference counts.

## Rounds 259–260

Herd, movement, boarding and landing code no longer takes the shared
generator directly. The gameplay stream and mutex still exist. Direct
acquisitions rose by eight. Herd sampling added four inspections, load
added one, and flee and landing added three updates. The total includes
24 inspections, 44 updates and three prepared updates. UnitStep callers
fell from 155 to 148 and selection reads from 18 to 15. Continue by
passing a borrow through the caller and its quiet draws. A trace can
reseed between observed draws or replace the receiving session.

The match archive now pairs AI center references with terrain images,
including multiple tile aliases for a single image. Growth links, compound
parts, build queues, projectile owners and airport controllers each have
independent holders. A pending tile search retains its walker twice.
A delivered route belongs to the unit and can survive without an active
search machine. The roster also carries improvement queues. The match
owns options and population rules when supplied.

Run the [native checks](ee-sim-native-replay.md) with `--check-portable`
to attempt a second save after the first advancing batch. The original
session continues against the input tape. Separately require a fresh
destination to install the same class tables, research, civilization
and player progress, bind units and continue under the same commands.
A successful capture and decode alone leaves this last test open.

## Rounds 261–262

Use `--resume-portable` in the [native check](ee-sim-native-replay.md)
to drop the original session after its first advancing batch. Install a
new world from the same catalogs and the EEMA v4 archive. The caller
retains the input and AI reply tape positions and transport counters.
The check compares the re-encoded checkpoint and the remaining trace.

Install the seats and saved progress before the terrain. Recreate towns
before binding region serials. Rebind terrain images and per-player
upgrade models by slot and media ID. Restore the saved turn, weather,
scenario and AI without repeating the scenario startup. Headless loading
consumes the graphics and sound loads for restored area effects. Reject
unexpected startup events.

A matching lockstep checksum at the checkpoint missed lost model links.
In late and space at 1,000 seconds, the first two communications ticks
matched. The third diverged. Tracing the first unmatched gameplay draw
in both cases led to idle animation. A different frame duration changes
when a unit chooses its next idle loop. Keep animation metadata available
to the simulation even without a renderer.

Static owner sites remain the primary architecture metric. The new
checkpoint path still uses a store. Private startup adds one store update
to consume media requests. Continue threading through existing
owner boundaries. Keep ordered external inputs and compare ordered
outputs as well as checksums when adding campaign fixtures.

## Rounds 263–264

The first checkpoint positions missed five failures in the same eight
tapes. Use `--resume-portable --checkpoint-at 16 --batches 19` to check
the later save and the next three advancing batches. The count starts at
one after the native load. A pause does not advance it.

* A town can hold its patrol route in addition to the points and actor
  goals. Restore the town by owner and town ID before attaching the route.
* A dying unit can still have a valid tile, an active registration and
  many holders. Preserve its lifecycle after reconstructing holders.
* A removed tree or projectile can still be referenced after deletion.
  Recreate only its lookup entry and the references that keep it alive.
  A projectile can still carry the registered Dead action while queued.

Herd passability and quiet draws now use the initiating borrow. One direct
inspection was removed. UnitStep callers fell from 148 to 147.
Boarding and flee geometry use the same player
and unit records as the action that needs them. Traced draws and line
checks still have to return control without retaining a World borrow.

## Rounds 265–266

The [Learning campaign check](ee-sim-native-replay.md#campaign-reload-and-portable-continuation)
exposed three independent assumptions in the standalone runner. Read the
tile runs forward after the roster and validate the remaining chat and
blink fields. Seek by PT 546 even though the saved clock reads tick 591.
Keep the inactive third seat pending until activation. EEAI v6 admits an
absent unit layer only for an inactive computer that has never started.
Versions 1–5 still require a populated unit block.

A separate bug affected the game. Reloading the first Learning save read
the saved Lua memory and then discarded it because the game options
retained the scenario load type. On the first scheduled update at 21,037
ms, player 2 missed a gather order. Its acknowledgement would have drawn
one random number before the scenario's two object shuffles. Unit and AI
checksums alone missed the difference. Pass the archive source through
startup so only fresh starts reset engines. Preserve the saved RNG stream
without adding compensating draws.

## Rounds 267–268

The compiler found 21 direct inspections, 42 updates and three prepared
updates. Count the five timer calls separately when expanding helper
boundaries. The four removed direct sites came from three changes.

* Herd grazing and exit share a terrain walk. A resolved edge point can
  check its corners in the same read. A draw can replace the map, so read
  the corners again after delivering it.
* Disasters and unit spells now share one active-slot validation and
  commit path. Each still writes its own subset of fields. This removes
  duplicate code without changing the number of gameplay calls.
* The area timer begins the first sweep in its own borrow when the output
  queue is empty. Deliver pending path outputs first. Check the clock on
  every resumption so an old sweep cannot overwrite a replacement world.
  Leave the shift timer after the sweep because delivery can change it.

Of the 66 sites, 29 are in units, ten in tech, seven each in world and
scenario, five in astar, three each in cp and app, and one each in netmsg
and combat. All helper counts matched the round 264 audit. In particular,
`UnitStep::for_owner` still has 147 callers. Review cargo, goal handling
and path dispatch with the expanded counts before changing shared helpers.
Preserve callbacks that replace a map, publish a roster or modify a clock.
Do not combine the acquisition before detached path work with publication
after it. They validate different session states.

## Rounds 269–270

The 62 direct sites include 17 inspections, 37 updates and eight prepared
updates. Units account for 26, tech ten, scenario seven, world six, astar
five, cp and app three each, and combat and netmsg one each. The expanded
compiler scan also changed in these families.

| Helper | Round 268 | Round 270 |
| --- | ---: | ---: |
| UnitStep::for_owner | 147 | 136 |
| with_world_unit_in | 22 | 21 |
| scenario records | 37 | 35 |
| read_records_in | 48 | 47 |
| read_goal | 26 | 25 |
| commit_for on goal mutations | 48 | 52 |
| selection read_for | 15 | 14 |

Four additional goal mutations combine decisions with their physics edit.
Count the calls through both families when reviewing goal work. Timer,
group and concrete store counts stayed flat. These layers overlap.

* Fleeing, landing, blocking, loading and group acknowledgements resolve
  observed draws against the session in the next World borrow. A retired
  session cannot apply its result to a replacement. A group still draws
  before checking the acknowledgement delay, even if no sound will play.
* Carrier teardown stops for callbacks and reads the live passenger list
  again. Repair orders retain the target while dropping finished goals.
  Shot and waypoint updates can finish in the existing edit when no
  notification can affect their results.
* The game reads rally eligibility with the player's powers. Capture uses
  the simulation's area snapshot for modifiers. The obsolete game area
  effect host and its target query shims were removed.
* Static helper counts cannot prove that a callback is dispensable.
  In particular the aircraft's yaw rate comes from before following its
  carrier, while position and scale must use the pose afterward.

## Rounds 271–274

Direct sites rose by one. Six calls to `draw_phase` replace five prepared
edits and add one waypoint delivery site. The other sites are 17 reads,
37 updates and three prepared edits. Use the round 271 scanner or newer
for both revisions. The separate helper counts overlap with direct calls.

| Helper | Round 270 | Round 274 |
| --- | ---: | ---: |
| UnitStep::for_owner | 136 | 123 |
| with_unit_in | 22 | 21 |
| scenario records | 35 | 33 |
| tech edit_in | 17 | 16 |
| cp.select | 29 | 23 |
| read_goal | 25 | 22 |
| class map_records | 40 | 39 |
| stored read_records | 11 | 10 |
| goal commit_for | 52 | 50 |
| unit records | 63 | 60 |
| group inspect | 20 | 18 |
| group update_world | 45 | 41 |
| selection read_for | 14 | 13 |

Group removal can unlink and release a member in one edit. The final
release and notices can run other gameplay, so the next slot is resolved
afterwards. Unit conversion keeps its original roster while scanning
later hotkey groups. AI housing retains its original search radius through
a morale recount. Combat resolves firing positions after reach callbacks.
Contagion admission uses the same borrowed implementation in fixtures and
production. Capture boundaries still separate contact, path and hit work.

## Rounds 275–278

Trigger evaluation and scheduled rounds share a continuation. Aircraft
movement, cargo, copies, sight, storage, path results and adaptation share
edits up to the next callback. A quiet bounded search resets as its result
is collected. Read its budget before that point.

The [compiler trial](ee-sim-ownership-pivot.md) removed the owner-based
unit step entry. Compare the two committed trees with the same scanner.
The write column includes update, prepare_update and draw_phase.

| Static sites | Before trial | After trial |
| --- | ---: | ---: |
| UnitStep::for_owner | 115 | 0 |
| Direct update | 36 | 83 |
| Prepared edit | 3 | 4 |
| Draw phase | 6 | 10 |
| Lifecycle driver | 0 | 7 |
| Class map_records | 39 | 37 |
| Complex write_record | 2 | 4 |
| CP notify | 38 | 39 |
| Goal commit_for | 50 | 53 |
| Group update_world | 41 | 42 |
| Unit and class lookup (excluding imports) | 20 | 19 |
| Unit lookup (excluding imports) | 19 | 18 |
| World unit lookup | 21 | 19 |
| Record commit_in | 24 | 27 |
| Target inspect_target_for | 43 | 40 |
| Unit records | 60 | 65 |

## Rounds 279–280

See the [ten-lane trial](ee-sim-ownership-pivot.md#ten-parallel-trials-rounds-279280)
for the per-family table. The targeted helper count fell from 256 to 126.
Direct edits and reads increased from 114 to 159. Of these, 101 are updates,
four prepared edits, ten draw phases and 44 inspections. The remaining
largest targeted families are utility reads (39), class reads (30) and
scenario reads (23). Preserve reachability progress even if the runner
buffers outputs until the end of a tick. Include the portable next save at
1,900 seconds when changing group orders.

## Round 281

Group writes now use the supplied session. The 42 calls to update_world
disappeared, direct writes rose by 30 and group mutations rose by three.
Exercise the release-before-retain order when replacing a wonder. Walker
footprints and production placement share their caller's borrow. Utility
reads fell to 36. See the [trial results](ee-sim-ownership-pivot.md)
for the comparison with the original baseline.

### Integration with the concurrent lobby and rendering work

The first ten lanes landed in `c63ffc41ba`. The group follow-up at
`119b1654e8` was verified separately before merging `81aa335bc1`. The
integrated tree at `2dc216d963` retains the round 281 counts. Check the
ratchet against the latest remote base as well as the previous checkpoint.
Using a single PlayerListSwap for a replacement keeps the player, outgoing
unit and incoming unit together through the list edit.

The Learning replay exposed a missing byte in standalone computer saves.
After the unit script block, version 0.286 and later store the seat's
difficulty override. A value of 255 inherits the match difficulty. Keep
the separate 0.287 match lock flag in the game options. Verify both
the cursor position and the restored difficulty when changing the layout.

The C++ capture runs one random stream across the NMSW, NMCU and NMNE
sweeps. Full game options and full player information now append lobby
fields. Generating random bytes for them shifted the remaining cases.
Supply their defaults without consuming more draws and verify them through
import and export. Only the synthetic sweep projects back to the original
C++ fields. Gameplay messages still use their full wire format. Keep the
original goldens.

## Round 282

Ten lanes worked from `3566e12707`. The [progress table](ee-sim-burndown.md)
compares all three trees with the same compiler probe, including goal
construction and Lua helpers. The original ten families fell from 123 to
106, including nine fewer physics writes. Unit records fell from 65 to
54, goal commits from 53 to 43, and target inspections from 40 to 34.
Goal constructors rose by three and Lua charged queries by five.
Direct updates rose by three and conditional updates by three.
The six additional direct sites need review alongside the remaining 189.

Physics now resolves a contact from the supplied records and resamples
after reentry. Group release can retire an empty group in the same edit.
Keep the deferred path for active goals, paths and callbacks. Wall crews
retain the group identity while resolving the next builder after each
assignment. The player timer advances past a buffered output even if the
standalone consumer has yet to drain it.

The current `data/ai/ais.json` exposed a portable replay failure at
`5f1aee586c`. The first turn after restoration rejected the catalog
for the oracle save and the Learning campaign. EARP v1 intentionally
omits the lobby menu's list of available difficulties. Compare the
ordered entries on every persisted field, including script and visibility
flags. Keep the actual per-seat difficulty in the player save. The
regression test covers a menu difference and rejects changed flags,
a changed script and missing entries. The wire format is unchanged.

## Remaining inputs to audit

Source counts alone cannot establish replay determinism. The World scan follows
one level of short free-function wrappers. The database guard recognizes known
accessors and common imports. Macros, arbitrary aliases and new wrappers in
dependencies still need review. The host still loads content through shared
`ee_data` tables. Serialize that loading work. Opaque record addresses and weak
button references remain for legacy links and presentation. Review callbacks
and resource lifetimes before allowing simultaneous independent database loads.
A render snapshot remains separate work.

Prefer a borrowed World or the fields needed by a leaf. Where a callback can
re-enter, use the supplied owner for a short read, release the borrow, make
the callback, then re-resolve any affected IDs before writing. Never acquire
the World again inside an active borrow. Keep the nested-access guard.
Do not stash the owner in World, a static mutex, TLS, a registry or a hidden
callback. Delete obsolete wrappers once their last callers migrate.

Add a regression with two independent worlds using the same IDs. Exercise
reload, retirement or re-entry when applicable. Compare ordered events and
future ticks for interleaved worlds, including after save/load.

## Verify the combined tree

The following Linux examples assume an existing data tree. On the handoff
host the main working directory has `build/data-root`. In a fresh worktree
point `EE_GATES_TREE` at that existing absolute path. Check free space before
starting captures. Use unique run names and remove only your own capture
directories after inspecting results. Transport alone can take about 18 GB.

```sh
export EE_GATES_TREE="$PWD/build/data-root"
export CARGO_TARGET_DIR="$PWD/build/rust"
export PYTHON=python3 SDL_AUDIODRIVER=dummy
python3 -I tools/port/unsafe_census.py --ratchet "$base"
python3 -I tools/port/sim_globals.py
python3 -I tools/port/test_sim_globals.py
cargo test -p ee_sim --test standalone_world
xvfb-run -a python3 -I tools/rust_build.py gate
python3 -I tools/build_game.py -j 5
python3 -I tools/build_game.py --test-profile -j 4
EE_GATES_EXE="$PWD/build/game-test/ee-aoc" bash tools/gates.sh
python3 -I tools/scenario_check.py --name r60sc --data "$EE_GATES_TREE" --jobs 2
python3 -I tools/sim_editor.py --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_oracle.py saveload r60sl --seeds 2 --at 2100 --jobs 1 --clean --data "$EE_GATES_TREE"
```

Run each capture before checking it. A successful simulation exit can still
produce different digests. These commands cover the previous tech-cost regression.

```sh
python3 -I tools/sim_capture.py run r60units --profile units --seeds 2-7 --jobs 2 --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_capture.py check r60units --profile units --seeds 2-7
```

For nested World panics use `RUST_BACKTRACE=1` and one job. The historical
units crash occurred around game second 300. The Meat Grinder failed at
startup and Carrier Strike also reproduced the scenario bug. Preserve the
first failing log and compare with the starting revision. Do not change
goldens without the owner's approval.

**Round 282 evidence.** At `9bf9e948f5`, the Linux workspace gate passed
10,239 tests with eight ignored. The simulation run passed 5,802 with one
ignored. All three standalone 4,096-tick comparisons passed. Linux release,
Windows x64 cross-target Clippy, the scanner tests and the unsafe ratchet
passed. Native Windows was unavailable. Eight portable saves passed the
initial checks and resumed at batch 16 through batch 19. Learning matched
114 communications ticks both on the original failing archive and a new
one. The continuous 3,086-tick trace matched the previous checkpoint and
loading at 2,100 seconds reproduced the last 686 ticks. Seven seed-2
profiles matched 343 C++ digests and 211 round 159 records. The live tour,
two-AI game and LAN passed, with both peers at physics tick 2,740.
The full main merge matrix remains separate.

**Integrated round 281 evidence.** At `2dc216d963`, the Linux workspace
gate passed 10,214 tests with eight ignored. The simulation run passed
5,777 with one ignored. All three 4,096-tick standalone checks, Windows
x64 cross-target Clippy, Linux release build, scanner tests and the
ratchet against `81aa335bc1` passed. Native Windows was unavailable.
All eight portable saves passed the initial and resumed checks. Learning
matched 114 communications ticks on a fresh save and the corrected reader
also replayed the original failing save. The continuous 3,086-tick trace
matched the pre-merge run and loading at 2,100 seconds matched the remaining
686 ticks. Seven seed-2 profiles matched 343 C++ digests and 211 round 159
records without changing the goldens.

The live suite reported a failure. The tour and LAN passed (both peers
at physics tick 2,738). The two-AI fixture reported a stall at tick 8,435.
Rerunning that exercise alone with the same executable, settings and seed
passed at tick 11,843 with both classic Lua players alive. The cause of
the first stall is unresolved. Preserve both results when assessing a
main merge. The separate frozen iced reference suite was not run here.

**Round 281 evidence.** At `119b1654e8`, the Linux workspace gate
passed 10,183 tests with eight ignored, including standalone server,
scenario and physics checks at 4,096 ticks. Simulation tests passed 5,773
with one ignored. The release build, Windows x64 cross-target Clippy,
unsafe ratchet and seven probe tests passed. Native Windows was unavailable.
All eight portable saves passed both initial playback and restart at
batch 16 through 19. Learning matched 114 communications ticks. The full
3,086-tick trace matched the earlier runs and loading at 2,100 seconds
matched all 686 remaining ticks. The same seven seed-2 profiles matched
343 C++ digests and 211 round 159 records. The live tour, two-AI game and
LAN passed. The host finished at physics tick 2,684 and the joiner at 2,691.

**Rounds 275–280 evidence.** The first unit step trial at `5852c3fccb`
passed the ordinary gate but stalled on the portable next save at 1,900 s.
After `0fa7f220ba` all eight initial saves and restarts at communications
batch 16 through 19 passed. Both checks also passed on the integrated
`77dad2ec20` tree, along with 5,772 simulation tests (one ignored), the
114-tick Learning replay, Windows x64 cross-target Clippy, Linux release
build, scanner tests and unsafe ratchet. Native Windows was unavailable.
The 2,100-second save matched for all 686 remaining ticks. The continuous
3,086-tick communications trace matched the pre-trial run byte for byte.
The Linux gate passed 10,182 tests with eight ignored, including the
three 4,096-tick standalone comparisons. The seven seed-2 captures
(units, scenario, groups, effects, oracle, calamity and missile) matched
343 C++ digests and 211 additional round 159 records. The live tour,
two-AI game and LAN passed. The host finished at physics tick 2,745 and
the joiner at 2,747.

**Rounds 271–274 evidence.** At `8610ad295b` the Linux workspace gate
passed 10,146 tests with eight ignored, including separate 4,096-tick
standalone server, scenario and physics checks. The simulation run passed
5,736 with one ignored. The scanner tests, unsafe ratchet, Linux release
build and Windows x64 cross-target Clippy passed. Native Windows was
unavailable. All eight portable saves passed the initial check and batch
16 restart through batch 19. Learning #0 matched 114 communications ticks.
The 2,100-second save matched the remaining 686 ticks. Seven seed-2
profiles (units, scenario, oracle, effects, groups, calamity and missile)
matched 343 C++ digests and 211 round 159 records. The live tour, two-AI
game and LAN passed. Both LAN peers finished at physics tick 2,754.

**Rounds 269–270 evidence.** At `a5d725645c`, 5,712 simulation tests
passed with one ignored. All eight saves passed the initial portable check
and the batch 16 restart through batch 19. Windows x64 cross-target
Clippy and the unsafe ratchet passed. No native Windows execution.
The Linux workspace gate passed 10,122 tests with eight ignored, both
standalone fixtures, Clippy and formatting. The 2,100-second save matched
the remaining 686 communications ticks. Units and oracle passed again
with 196 matching C++ digests and 25 matching round 159 records.

The preceding build `a0bd1ff14e` differs only in the packaging of the
naval resource, type and range arguments. It passed the three-way
Learning #0 replay for 114 communications ticks, the live tour, the
two-AI game and lobby LAN. Seven seed-2 profiles (units, scenario, oracle,
effects, groups, calamity and missile) matched 343 C++ digests and 211
records from round 159 without C++ references.

**Rounds 267–268 evidence.** Linux simulation tests passed 5,698 with
one ignored. All eight saves passed both the initial portable checks and
the batch 16 restart through batch 19. Windows x64 cross-target Clippy
and the unsafe ratchet passed. Learning #0 matched all 114 communications
ticks on the three-way campaign check. The 2,100-second save matched
all 686 remaining ticks. Seed 2 units, calamity, oracle, effects and
groups matched 311 C++ digests. Another 29 records matched round 159.
The live tour, two-AI game and lobby LAN game passed. The Linux workspace
gate passed 10,112 tests with eight ignored, both standalone fixtures,
Clippy and formatting.

**Rounds 265–266 evidence.** The Linux workspace gate passed 10,109 tests
with eight ignored. Linux simulation tests passed 5,695 with
one ignored. All eight skirmish saves passed the portable checks at the
first advancing batch and resumed at batch 16 through batch 19. The
unsafe ratchet, 23 scanner tests and oracle self-tests passed.
Linux release `d523d89e6b` matched all 3,700 RNG trace lines from the
original 20-second save to 80 seconds in Learning #0 on seed 2. Both the
original and a fresh save passed the three-way trace check for 114
communications ticks each, including portable restoration and an exact
immediate resave. The editor passed 9,358 lines. Windows x64 cross-target
Clippy passed. No native Windows execution was performed.

**Rounds 263–264 evidence.** At `423f5c3698`, all eight saves passed
`--resume-portable --checkpoint-at 16 --batches 19`. This includes
byte-identical immediate resaves and three subsequent batches per tape.
Long runs matched all 11,428 communications ticks through PT 43,204.
Seven ran on `fcc6130b11`. The 1,000-second space save needed the
queued projectile fix and passed on `423f5c3698`.
The Linux simulation suite passed 5,693 with one ignored. The Linux
workspace gate passed 10,106 with eight ignored, including both standalone
4,096-tick fixtures. Release gameplay, LAN, editor, the 2,100-second
save and all 28 scenario launches passed. The five-setting save/load
matrix matched to the end for all ten saves. The round 264 release matched
all 662 C++ digests across 12 seed-2 profiles and all 451 additional
records compared with round 159. Linux simulation
Clippy, Windows x64 cross-target workspace Clippy and the unsafe ratchet
passed. The round 262 release also passed LAN, all 28 scenarios and all
ten save/load comparisons. All 12 seed-2 profiles on the round 262
release matched 662 C++ references. Another 451 records without C++
references matched the round 159 runs.

**Rounds 261–262 evidence.** At `1bd31cc0da`, all eight required tapes
passed through PT 43,204 with a new session after the first advancing
batch. The comparison covered 11,428 communications ticks including the
eight checkpoint batches. At `309279c09d`, an additional assertion
required identical bytes on immediate resave. All eight passed that
check with 16 communications ticks each. A subsequent experiment moving
the save to batch 16 exposed additional retained objects. Keep this
coverage separate from the successful first-batch snapshots.

The Linux workspace gate passed 10,102 tests with eight ignored.
The simulation suite passed 5,689 with one ignored. The unsafe ratchet,
Windows x64 cross-target Clippy, release builds, editor, tour, two-AI game
and the 2,100-second comparison passed. Native Windows execution and the
full main merge check remain with the coordinator.

**Rounds 259–260 evidence.** Linux passed the Rust gate at `40197cdc81`
with 10,076 tests and eight ignored. The simulation suite passed 5,669
with one ignored. Windows x64 cross-target Clippy and the unsafe ratchet
passed. The release at `d140759095` passed the UI tour, two-AI game, LAN,
editor, 28 scenarios, 2,100-second restore and ten save/load comparisons.
Twelve seed-2 profiles matched 662 C++ digests and 451 additional rows
from round 159. Eight standalone replays matched all 11,428 communications
ticks through PT 43,204 with required tapes. The four 1,000-second saves
also passed portable capture and decode with two original-session ticks.
The longer saves and independent installation are separate follow-up
checks. Native Windows execution and the full merge check remain with
the coordinator.

**Rounds 257–258 evidence.** At `b92e6a3157`, Linux passed the Rust
gate with 10,043 tests and eight ignored. The simulation suite passed
5,636 with one ignored. The unsafe ratchet and Windows x64 cross-target
Clippy passed. The release passed the UI tour, two-AI game, LAN, editor,
28 scenarios, 2,100-second restore and ten save/load comparisons. All 12
seed-2 profiles matched 662 C++ digests. The other 451 comparable rows
matched the round 159 run. No baselines changed. Eight
standalone replays consumed required input tapes and matched all 11,428
communications ticks through PT 43,204. Native Windows execution and the
full merge check remain with the coordinator.

**Rounds 255–256 evidence.** At `c429923b13` the Linux Rust gate passed
10,021 tests with eight ignored. The simulation suite passed 5,614 with
one ignored. Windows x64 cross-target Clippy and the unsafe ratchet passed.
The release passed the editor, 28 scenarios, UI tour, two-AI game, LAN,
the 2,100-second restore and ten of ten save/load comparisons. All 12
seed-2 profiles matched 662 C++ digests and the 451 comparable unbaselined
rows from round 159. All eight archived matches with required tapes ran
through the reported end in the standalone terrain test, matching 11,428
communications ticks. Native Windows execution remains a merge check.

**Rounds 245–254 evidence.** The Linux Rust gate passed at `a669a35965`
with 9,982 passed and eight ignored. Windows x64 cross-target Clippy passed.
The simulation code at `3787f34084` is identical. Its simulation tests
passed 5,581 with one ignored. Its release passed the tour, two-AI and LAN
games, editor, 28 scenarios and 686 ticks following the 2,100-second save.
The standalone terrain test at `907d0a7aee` matched the end reports on all
eight recorded saves, covering 11,428 communications ticks. All 12 seed-2 capture profiles matched
662 C++ golden digests and 451 shared rows without a golden. All ten
save/load checks passed across five settings. The native_match output
matched 11,428 continued and connected reload ticks across eight saves
with native-trace. Three runs logged skipped removed PathPoint entries. Rerun the full merge checks on the final tip.

**Rounds 243–244 evidence.** At `30498bbc92` the Linux Rust gate passed
9,853 tests with 8 ignored. The simulation suite passed 5,463 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched. The standalone native test processed
all eight seed-2 archives with matching data at 1,000 and 1,900 seconds.

**Rounds 241–242 evidence.** At `c92c54f836` the Linux Rust gate passed
9,816 tests with 8 ignored. The simulation suite passed 5,428 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched. The standalone native test processed
all eight seed-2 archives with matching data at 1,000 and 1,900 seconds.

**Rounds 239–240 evidence.** At `90d165a5ea` the Linux Rust gate passed
9,802 tests with 8 ignored. The simulation suite passed 5,413 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched.

**Rounds 237–238 evidence.** At `1913c15af5` the Linux Rust gate passed
9,782 tests with 8 ignored. The simulation suite passed 5,398 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched.

**Rounds 235–236 evidence.** At `2d1b682e58` the Linux Rust gate passed
9,763 tests with 8 ignored. The simulation suite passed 5,380 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched.

**Rounds 233–234 evidence.** At `e60521ebff` the Linux Rust gate passed
9,746 tests with 8 ignored. The simulation suite passed 5,363 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release passed the editor, 28 scenarios, the
tour, two-AI and LAN games, the 2,100-second restore and the eight
save/load expectations. All 12 seed-2 profiles matched 662 C++ golden
digests. All 451 unbaselined rows shared with round 159 matched.

**Rounds 231–232 evidence.** At `cd4de582b8` the Linux Rust gate passed
9,691 tests with 8 ignored. The simulation suite passed 5,309 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The native terrain probe also passed on the four
1,000-second saves for oracle, late, space and next.

**Rounds 229–230 evidence.** At `d81069ae46` the Linux Rust gate passed
9,677 tests with 8 ignored. The simulation suite passed 5,295 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed. The release build passed all 28 scenarios, the path
continuation check, eight save/load comparisons, the tour, two-AI game
and LAN at tick 2,758. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 227–228 evidence.** At `4660cfa15f` the Linux Rust gate passed
9,667 tests with 8 ignored. The simulation suite passed 5,289 with 1 ignored.
Windows x64 cross-target Clippy, ownership checks and three 4,096-tick
comparisons passed.

**Rounds 223–226 evidence.** At `4caf5db683` the Linux Rust gate passed
9,659 tests with eight ignored. The simulation suite passed 5,282 with
one ignored. Windows x64 cross-target Clippy, the source checks and all
three 4,096-tick comparisons passed. The physics trace had 1,782 events,
lockstep 4b82355e and digest a27725ecb25ceb02. Discard the first release
run because duplicate workers shared its directories. The isolated rerun passed
all 28 scenarios, the editor, path continuation, all eight reload comparisons,
the tour, two-AI game and LAN at tick 2,714. All 12 seed-2 profiles matched 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 219–222 evidence.** At `7f024c3a5a` the Linux Rust gate passed
9,633 tests with eight ignored. The simulation suite passed 5,261 with
one ignored. Windows x64 cross-target Clippy, ownership checks and three
4,096-tick comparisons passed. The release build at `ffecedcdf2` differs
only in two test fixture kinds and documentation. Its Linux tour, two-AI
game and LAN session passed. The editor, all 28 scenarios, eight save/load
comparisons and path continuation passed. All 12 seed-2 profiles matched 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.
Full multi-seed and native Windows checks remain outstanding.

**Rounds 217–218 evidence.** On `c40ca29552` the Linux Rust gate passed
9,616 tests with eight ignored. The simulation suite passed 5,246 with one
ignored. Windows x64 cross-target Clippy, source checks and three 4,096-tick
replay comparisons passed. At `d1ef4a2c9b` the next path
revision passed the Linux tour, two-AI game, LAN, editor, all 28 scenarios,
eight save/load comparisons and path continuation. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 215–216 evidence.** The Linux Rust gate passed 9,603 tests
with eight ignored. The simulation suite passed 5,234 with one ignored.
Windows x64 cross-target Clippy, source checks and three 4,096-tick
comparisons passed on `5b1c75181d`. Linux release checks at `4e17c7d963`
passed the tour, two-AI game, LAN, 9,358-line editor comparison, all
28 scenarios, eight save/load comparisons and 686-tick path continuation. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.
The release sweep precedes three equivalent clock read substitutions and
the final standalone map fixture. Native Windows and the complete
multi-seed merge sweep remain outstanding.

**Rounds 213–214 evidence.** The simulation suite passed 5,196 tests with one ignored.
Windows x64 cross-target Clippy, source checks and three 4,096-tick
replay comparisons passed. Linux passed 9,562 tests with eight ignored and
strict Clippy. The gate stopped at one import order difference. After
sorting the imports, workspace rustfmt passed separately. Release tour,
two-AI, LAN, editor, all 28 scenarios, eight save/load comparisons and
686-tick path continuation passed. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed. Native Windows x64 and the complete main-merge
sweep remain outstanding.

**Rounds 205–212 evidence.** The Linux Rust gate passed 9,552 tests with eight ignored. The separate simulation suite passed 5,186 tests with one
ignored. Windows x64 cross-target Clippy, the three 4,096-tick replay
checks and the source checks passed. Release checks ran separately on
round 211 at `00a1a5274b`. The tour, two-AI game, LAN, 9,358-line editor
comparison, 28 scenarios, eight save/load comparisons and path continuation
passed on that build. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed. Native Windows x64 and the full main-merge sweep
remain outstanding.

**Rounds 202–204 evidence.** Linux Rust gate passed with 9,501 tests and eight ignored. Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, path restore and eight save/load comparisons passed for round 204. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 199–201 evidence.** Linux Rust gate passed with 9,476 tests and eight ignored. Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 201. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 197–198 evidence.** Linux Rust gate passed with 9,459 tests and eight ignored. Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 198. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 194–196 evidence.** Linux Rust gate passed with 9,432 tests and eight ignored at 44af244513. At d833932bce, before the epoch catalog fallback correction, Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 196. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 192–193 evidence.** Linux Rust gate passed with 9,391 tests and eight ignored. Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 193. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 191 evidence.** Linux Rust gate passed with 9,378 tests and eight ignored. Windows x64 cross-target Clippy, three 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 191. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 189–190 evidence.** Linux Rust gates passed with 9,351 and 9,365 tests respectively, eight ignored each. Round 190 passed Windows x64 cross-target Clippy, both 4,096-tick replays, the Linux tour, two-AI, LAN, editor, 28 scenarios, the 686-tick restore and eight save/load checks. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 187–188 evidence.** Linux Rust gate passed with 9,341 tests and eight ignored. Windows x64 cross-target Clippy passed at 5e52c56bea before a standalone clock fixture-only correction. Both 4,096-tick replays, Linux tour, two-AI, LAN, editor, all 28 scenarios, 686-tick restore and eight save/load comparisons passed for round 188. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 184–186 evidence.** Linux Rust gates passed with 9,297 tests at e5a8f9b331 and 9,316 at 33b685248d, eight ignored each. Windows x64 cross-target Clippy and both 4,096-tick replays passed. The live tour, two-AI, LAN, 28 scenarios, editor, 686-tick restore and eight save/load comparisons passed for round 186. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 181–183 evidence.** Linux Rust gates passed with 9,257 tests at f9d0cc0ae3 and 9,288 at 61a5d546b7, eight ignored each. Windows x64 cross-target Clippy passed at 40b998c21c before the citizen test setup adjustment. Both 4,096-tick replays passed. The release build at 900af7e3ad predates only test-related changes. The live tour, two-AI, LAN, 28 scenarios, editor, 686-tick restore and eight save/load comparisons passed for round 183. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 179–180 evidence.** The Linux Rust gate passed with 9,251 tests and eight ignored. Windows x64 cross-target Clippy and both 4,096-tick replays passed. The release build at 667ad9473f differs only in placement test setup. The live tour, two-AI, LAN, 28 scenarios, editor, 686-tick restore and eight save/load comparisons passed for round 180. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 177–178 evidence.** Linux Rust gates passed with 9,223 tests at eebb711bea and 9,230 at af093bc31a, eight ignored each. Both revisions passed Windows x64 cross-target Clippy and both 4,096-tick replays. The live tour, two-AI, LAN, 28 scenarios, editor, 686-tick restore and eight save/load comparisons passed for round 178. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 176 evidence.** The Linux Rust gate passed with 9,211 tests and eight
ignored. The two 4,096-tick replays, Windows x64 cross-target Clippy and
release checks ran on ba830036d9. The only subsequent code change corrected
the expected list in the AI wall test. The merged build passed the tour,
two-AI, LAN, 28 scenarios, editor, 686-tick continuation and eight save/load
comparisons for round 176. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 174–175 evidence.** The Linux Rust gate passed with 9,189 tests and eight
ignored. Both 4,096-tick proofs and Windows x64 cross-target Clippy passed.
Verification used b0de6ce110 before merging the parallel renderer and lobby
changes. The tour, two-AI, LAN, editor, 28 scenarios, 686-tick restore and
eight save/load comparisons passed for round 175. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 171–173 evidence.** The Linux Rust gate passed with 9,173 tests and
eight ignored. Windows x64 cross-target Clippy and both 4,096-tick proofs
passed. The retail geometry probe found 427 mounts and nonzero bounds in
861 models. The live tour, two-AI and LAN gates, 28 scenarios, editor
comparison, 686-tick restore and eight save/load comparisons passed for round 173. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 170 evidence.** The Linux Rust gate passed with 9,137 tests and eight
ignored. Both 4,096-tick proofs and Windows x64 cross-target Clippy passed.
Release verification used 2df95ef43e before a renderer test fixture fix.
The live tour, two-AI and LAN gates, 28 scenarios, editor comparison,
686-tick restore and eight seed-2 save/load comparisons passed for round 170. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 169 evidence.** The Linux Rust gate passed with 9,121 tests and eight
ignored. Both 4,096-tick proofs and Windows x64 cross-target Clippy passed.
The live tour, two-AI and LAN gates, 28 scenarios, editor comparison,
686-tick restore and eight seed-2 save/load comparisons passed for round 169. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 168 evidence.** The Linux Rust gate passed with 9,106 tests and eight ignored.
Both 4,096-tick proofs and Windows x64 cross-target Clippy passed.
Release checks used c185e9cff1 before two AI test fixture fixes. The live
tour, two-AI and LAN gates, 28 scenarios, editor comparison, 686-tick
restore and eight seed-2 save/load comparisons passed for round 168. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Round 167 evidence.** The Linux Rust gate passed with 9,083 tests and eight
ignored. Both 4,096-tick proofs passed, as did Windows x64 cross-target
Clippy. Linux release verification used 52255fe09e. The only subsequent
changes were a test table retirement and a comment. The tour, two-AI and
LAN gates, all 28 scenarios, editor comparison, 686-tick restore and all
eight seed-2 save/load comparisons passed. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 165–166 evidence.** The targeted renderer tests passed for GLB
priority, escaped names, deferred errors and unit release order across
immediate, delayed and skipped frames. Windows x64 cross-target Clippy passed.
The Linux Rust gate passed with 9,074 tests and eight ignored. Both standalone
replays reached tick 4,096 across fresh processes. The release build passed
the tour, two-AI and LAN gates, all 28 scenarios, the 9,358-line editor
comparison and the 686-tick restore. Seed 2 passed all 12 save/load checks
at 1,000 and 1,900 seconds across calamity, oracle, late, next, space and
plains-medium-3ai. All 12 seed-2 profiles passed, matching 662 C++
golden digests. All 451 unbaselined streams shared with round 159
across 12 profiles matched its recorded rows. No golden changed.

**Rounds 163–164 evidence.** The standalone replay passed the
two-seat scenario through tick 40 and physics through tick 4,096. Linux
release checks used 4044fcf66d. The subsequent change at 1b3a1762d0 supplied
epoch pricing rules in the AI parity test. Windows x64 cross-target Clippy
passed. Editor and the 686-tick continuation passed.
Linux Rust gate passed 9,053 tests with eight ignored. Tour, two-AI, LAN,
28/28 scenarios and all eight save/load comparisons passed. Nine seed-2
profiles matched 454 C++ digests and 325 additional streams from round 159.

**Round 162 evidence.** Linux Rust gate passed 9,026 tests
with eight ignored. Windows x64 cross-target Clippy passed after deleting
a redundant lobby string-ID cast. The Linux release and gameplay runs
started on 28a37c685a before the cast cleanup. Tour, two-AI, LAN, editor,
28/28 scenarios, the 686-tick continuation and the 4,096-tick standalone
replay passed. The replay retained checksum 4b82355e and trace fe077d57f6044f93.
All eight save/load pairs continued identically. Nine seed-2 profiles matched
454 C++ golden digests. The other 325 streams matched round 159.

**Rounds 160–161 evidence.** Linux workspace gate passed 9,006 tests
with eight ignored. The 4,096-tick fixture retained checksum 4b82355e,
1,782 ordered events and three restores. Windows x64 MSVC cross-target
Clippy, source checks, 28 scenarios, editor, live tour, two-AI and LAN
passed. Units, calamity and scenario seed 2 matched 222 goldens and all
106 other streams from round 159. The 686-tick continuation was identical.
All eight reloads in calamity, oracle, late and next continued identically.

**Round 159 evidence.** The Linux workspace gate passed 9,003 tests with
eight ignored. The simulation suite passed 4,656 with one ignored.
The fixture matched 4b82355e and 1,782 events across three restores and
all presentation modes. Windows x64 MSVC cross-target Clippy, source
checks, editor, 28 scenarios and the 686-tick continuation passed.
All eight reloads met their existing expectations.

All 12 profiles on seed 2 matched 662 golden digests. Units seeds
3–7 matched 415 more, including the previously divergent TCST cases.
Of the 577 streams without goldens, 325 also had results in the round
155 comparison set. All 325 matched. No goldens changed.

The first live two-AI run exited with SIGSEGV. The Linux kernel reported
a write fault in libvulkan_lvp.so at 08:27:20 UTC on December 17. The
trigger remains unknown. The same executable passed the full tour, two-AI
and LAN gate on rerun and ten separate two-AI checks including eight under
GDB and one with EE_WGPU_BACKEND=gl. No code or expected result changed
between those runs.

**Round 158 evidence.** Linux workspace gate passed with 8,996 tests and
eight ignored. The simulation suite passed 4,649 tests. The 4,096-tick
fixture matched 4b82355e and 1,782 events across three restores. Windows
x64 MSVC cross-target Clippy, source checks, 28 scenarios, editor, tour,
two-AI and LAN passed. All eight reloads met the existing expectations.
The 686-tick continuation was identical. Nine seed 2 profiles matched
454 goldens and all 325 additional streams from round 155.

**Rounds 156–157 evidence.** The Linux gate passed 8,989 tests with eight
ignored. The simulation suite passed 4,641 tests. The fixture matched
4b82355e with 1,782 events across three restores. Windows x64 MSVC
cross-target Clippy and source checks passed. Live gameplay checks ran on
round 155. The next live run includes the command changes.

**Rounds 149–155 evidence.** Linux workspace gate passed with 8,984 tests
and eight ignored. The simulation suite passed 4,636 tests. The fixture
matched 4b82355e and 1,782 events across 4,096 ticks and three restores.
Windows x64 MSVC cross-target Clippy, source checks, all 28 scenarios,
editor, live tour, two-AI and LAN passed. All nine seed 2 profiles matched
454 goldens and the previous 325 extra streams. All eight reloads met the
existing expectations and the 686-tick continuation was identical.
The upstream timer test guard joined after those checks.

**Rounds 144–148 evidence.** Linux workspace gate passed with 8,970 tests,
eight ignored. The simulation suite passed 4,620 tests. The 4,096-tick
fixture matched lockstep 4b82355e across three restores and all three
presentation modes. Windows x64 cross-target Clippy, static checks,
28 scenarios, editor, 686-tick continuation, tour, two-AI and LAN passed.
All nine seed 2 profiles matched 454 goldens and the same 325 additional
streams as round 143. All eight reloads met the existing expectations.

**Rounds 136–139 evidence.** The Linux workspace gate passed with 9,429
tests and eight ignored. The 4,096-tick fixture matched 1,782 ordered events,
three restores and lockstep 4b82355e across immediate, delayed and absent
presentation. Windows x64 MSVC cross-target Clippy and source checks passed.
Before the lobby and terrain integration, seed 2 matched all 454 goldens in
calamity, effects, units, scenario, oracle, groups, placement, app and late.
The 325 unbaselined streams matched round 133. The eight reloads, 686-tick
continuation, 28 scenarios, editor and live tour, two-AI and LAN passed.

**Rounds 140–143 evidence.** The combined simulation suite passed 4,604
tests, including 32 standalone cast tests, with one ignored. Two contagion
fixtures and the volcano fixture needed valid diamond terrain. The disaster
fixtures cover missing class fallback. Exercise successful spawning in game
captures as well. The workspace gate passed with 8,955 tests and eight
ignored after integrating the upstream WON removal. The standalone replay
matched 4b82355e with all three delivery modes. Windows x64 cross-target
Clippy and the source checks passed. The live tour, two-AI game, LAN game,
28 scenarios, 9,358 editor lines and 686-tick continuation passed.
The completed seed 2 sweep matched 454 goldens and 325 additional streams
across the same nine profiles as round 139. All eight reloads met the
existing expectations. No native Windows run or full main-merge sweep.

**Rounds 134–135 evidence.** At `5a3297998e`, seed 2 first differed
in EFMU at tick 24,021. EFST also differed. The logic bomb mark reserved
its ID before its two children. At `26666aaa7f` the whole calamity capture
matched the preceding morale build byte for byte (348,691,682 bytes).
Calamity, effects and units passed again on the corrected release. Combined
with scenario, oracle, groups, placement and app from before the visual ID
fix, 347 digests matched the goldens and 320 additional records matched
round 133. No expectations changed.

The combined build before that fix passed the editor (9,358 lines), all
28 scenarios, the 686-tick continuation, eight reloads across calamity,
oracle, late and next, the live tour, two-AI game and LAN. The corrected
code passed 4,546 focused tests with one ignored, source guards, Linux
release and Windows x64 MSVC cross-target Clippy. The Linux Rust gate
passed with 9,397 tests and eight ignored. The standalone fixture matched
4,096 ticks, three restores, 1,782 ordered events and lockstep 4b82355e
with immediate, delayed and disabled presentation. No native Windows run
or full main-merge sweep.

**Rounds 131–133 evidence.** At `e73557f740`, 4,533 focused tests passed
with one ignored. The Rust gate and Windows x64 MSVC cross-target Clippy
passed. Standalone replay matched over 4,096 ticks and three restores with
1,782 ordered events, lockstep 4b82355e and trace fe077d57f6044f93. All
28 scenarios passed. The editor matched 9,358 lines. All 16 reloads and
the separate 686-tick continuation matched. Units, scenario, effects,
oracle, groups, placement, app, calamity and late matched 454 seed-2
golden digests in total. Another 325 lines with no C++ golden matched
prior Rust logs, including five late records from the earlier run this
round. No goldens changed.

Restoring the Republic and Tooth and Nail exposed double borrowing of
the frame sound record. Look to the Stars exposed a tracer target lookup
inside an effect edit. The corresponding effects, calamity and units
captures reproduced the failures. All three profiles, all scenarios and
the editor passed again after integrating DX7 revision `f134e28225`.
An early two-AI game aborted with `corrupted size vs. prev_size`. It
passed on retry with the same executable and on subsequent builds. The
cause is unresolved. The gameplay tour, two-AI game and LAN gate passed
together on the simulation checkpoint. Keep the LAN harness paired with
its executable. The lobby protocol harness times out against the older
LAN build.

After integrating the lobby changes at `19c0ca8dad` the matching LAN
harness passed, as did the visual tour and the two-AI game. The full
Linux Rust gate passed with 9,383 tests passing and eight ignored. The
Windows x64 MSVC workspace cross-check, source checks and standalone
replay passed. Native Windows execution was outside this Linux run.

**Round 130 evidence.** The corrected simulation passed 4,521 focused tests with one ignored, the Rust gate, Windows x64 MSVC cross-target Clippy and the source checks. Replay matched through 4,096 ticks and three restores with immediate, delayed and disabled presentation, 1,782 ordered events and checksum 4b82355e. The editor matched 9,358 lines. Units, scenario, effects, oracle, groups, placement, calamity and app matched seed 2. The first six matched 223 golden digests and 213 additional records. SMUP returned to 3,330 records and digest 1237004413d2b0c8. All 28 scenarios, 16 reloads and the 686-tick continuation matched. After integrating lobby revision 35b7038081 the full Linux Rust gate, Windows x64 Clippy, live tour, two-AI and LAN passed again. Captures and reloads used the simulation revision before that lobby merge. No native Windows run or full main-merge sweep.

**Round 129 evidence.** The Linux Rust gate, Windows x64 Clippy, 4,518 focused tests, editor script after applying a8f2fc15e8, live gates, 28 scenarios, 16 reloads and the 686-tick continuation passed. Seven seed 2 profiles matched. The scenario capture diverged, with 3,326 SMUP records instead of 3,330. Keep the original golden. See round 130 for the correction.

**Round 128 evidence.** The full Linux Rust gate passed including the 4,096-tick standalone replay, three restores, 2,046 events and lockstep 6724f15f. The focused suite passed 4,509 tests with one ignored. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. Calamity and app also matched on seed 2. All 28 scenarios, the 686-tick continuation, 16 reloads, tour, two-AI game and LAN passed. The quick-save fix was checked separately by its unit test, Windows x64 Clippy and all 9,358 editor lines. The source ratchet against bcb3b103fa passed. Round 127 also matched the 16 reloads and both additional capture profiles. No expectations changed.

**Round 127 evidence.** The focused suite passed 4,495 tests with one ignored. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. All 28 scenarios, the 686-tick continuation, live tour, two-AI game and LAN passed. The standalone fixture matched through 4,096 ticks with three restores and 2,046 ordered events. The first workspace gate caught the stale count of legacy game symbols after removal of gCollisionDetectionUnit. The corrected assertion checks the count and the removed name. See round 128 for the combined gate.

**Round 126 evidence.** The Linux Rust gate and 4,476 focused tests passed with one ignored. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. All 28 scenarios, 16 reloads and the 686-tick continuation matched.

**Round 125 evidence.** Two cargo fixtures failed. Resolved in round 126. Linux and MSVC Clippy, editor and six seed 2 profiles passed. The 28 scenarios, 16 reloads and 686 tick continuation matched.

**Round 124 evidence.** The focused suite passed 4,450 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 123 evidence.** The full Linux Rust gate, live tour, two-AI and LAN gates passed. The focused suite passed 4,435 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 122 evidence.** The focused suite passed 4,419 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. Calamity seed 2 matched 111 golden digests with four unbaselined. All 28 scenarios, 16 save/load comparisons and a 686-tick reload at 2,100 seconds passed.

**Round 121 evidence.** The focused suite passed 4,408 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 120 evidence.** The focused suite passed 4,390 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 119 evidence.** The focused suite passed 4,372 tests after fixing the type of a group member fixture. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 118 evidence.** The focused suite passed 4,358 tests after three new fixtures were given their required unit kinds. The full Rust gate passed. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 117 evidence.** The focused suite passed 4,344 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 116 evidence.** The focused suite passed 4,327 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 115 evidence.** The focused suite passed 4,317 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. The live tour, two AI and LAN passed. Space seeds 2–4 matched 305 golden digests with 29 unbaselined.

**Round 114 evidence.** The focused suite passed 4,301 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 113 evidence.** The focused suite passed 4,283 tests after two new fixtures supplied the unit kind required by their typed records. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 112 evidence.** The focused suite passed 4,272 simulation tests and three game tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. Calamity seed 2 matched 111 golden digests with four unbaselined. All 28 scenarios, the long reload and the 16 save/load expectation cases passed.

**Round 111 evidence.** The focused suite passed 4,259 simulation tests. The first workspace gate exposed stale test expectations. The empty AI roster returns a warning for delivery after unlocking. A valid cursor and rejected indices are covered in world_save_tests. Deleting the last clause restores the preceding operator to END. Tests now check both stages. The full Rust gate rerun, live tour, two AI and LAN passed. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. Calamity seed 2 matched 111 golden digests with four unbaselined.

**Round 110 evidence.** The focused suite passed 4,246 simulation tests and 10 game tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy and source guards passed. The camera driver initially added eight wrapped shared-session lookups. Binding the caller's session restored the previous 36 and reduced direct lookups to 15. Release and replay verification of this correction runs on the combined Round 111 tree.

**Round 109 evidence.** The focused suite passed 4,232 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. Calamity seed 2 matched 111 golden digests with four unbaselined.

**Round 108 evidence.** The focused suite passed 4,215 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 107 evidence.** The focused suite passed 4,201 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. The MSVC check used a separate target directory after a shared cache mixed two worktrees.

**Round 106 evidence.** The focused suite passed 4,186 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release, editor, live tour, two AI, LAN, 28 scenarios, 16 save/load cases and the 686-tick long reload passed. Units and scenario seeds 2–7 plus oracle, effects and groups seed 2 matched 728 golden digests and 671 additional Round 80 records.

**Round 105 evidence.** The focused suite passed 4,171 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records. An extra units run on seeds 3 and 7 matched 151 golden digests.

**Round 104 evidence.** The Linux workspace gate passed 9,017 tests with 7 ignored. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 103 evidence.** The focused suite passed 4,142 tests. Game library tests passed 2,279 with three ignored. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 102 evidence.** The focused suite passed 4,125 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 101 evidence.** The focused suite passed 4,110 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 100 evidence.** The focused suite passed 4,096 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units, scenario, oracle, effects, groups and placement seed 2 matched 223 golden digests and 213 additional Round 80 records.

**Round 99 evidence.** The Linux workspace gate passed 8,938 tests with seven ignored. Windows x64 MSVC cross-target Clippy, source guards, release, editor, live tour, two AI, LAN, all 28 scenarios, 16 save/load cases and the 686-tick long reload passed. Units and scenario seeds 2–7 plus oracle, effects and groups seed 2 matched 728 golden digests and 671 additional Round 80 records.

**Round 98 evidence.** The focused suite passed 4,066 tests. Linux simulation Clippy, cross-target Windows x64 MSVC workspace Clippy, source guards, release and editor passed. Units and scenario seeds 2–7 plus oracle, effects, groups, app and placement seed 2 matched 743 golden digests and 881 additional Round 80 records.

**Round 97 evidence.** The focused suite passed 4,056 tests plus the game-side placement regression. Linux Clippy for both crates, Windows x64 MSVC cross-target workspace Clippy, source guards and the release editor passed. Units seeds 2–7 and seed 2 of scenario, effects, groups, placement and oracle matched 638 golden digests and 339 additional Round 80 records. The Round 96 matrix finished with identical continuation in all 16 cases.

**Round 96 evidence.** The Linux workspace gate passed with 8,900 tests and 7 ignored. The focused suite passed 4,041 tests. Windows x64 MSVC cross-target Clippy, the source guards, release build, live tour, two-AI game, LAN, all 28 scenarios and editor passed. Seed 2 matched 221 golden digests and 106 additional Round 80 records across oracle, units, effects, scenario and groups. Reloading at 2,100 seconds reproduced 686 ticks. The longer matrix was still running at publication.

**Round 95 evidence.** The release build, Linux simulation Clippy,
Windows x64 cross-target workspace Clippy, safety checks and 4,033
simulation, replay and isolation tests passed with one ignored test.
The editor matched all 9,358 lines. Units, scenario, effects, groups,
oracle, app and placement on seed 2 matched 236 golden digests and
316 additional round 80 digests.

**Round 94 evidence.** The release build passed. Linux simulation
and Windows x64 cross-target workspace Clippy passed. The focused run
passed 4,010 tests with one ignored, including the corrected gate target
fixture. Safety and globals checks passed. The editor matched all 9,358
lines. Units, scenario, effects, groups and oracle on seed 2 matched
221 golden digests and 106 additional round 80 digests.

**Round 93 evidence.** The combined Linux Rust gate passed with 8,852
tests and seven ignored. All 25 standalone, replay and contagion cases
passed as well. Windows x64 cross-target Clippy passed after correcting
file access in the launcher and removing redundant handle casts. Native
Windows execution remains unverified. The release build started before
those fixes and two test fixture changes. The simulation code is the
same. The live tour, two-AI game and LAN passed. LAN peers reached PT
2,663 together. All 28 scenarios, 9,358 editor lines and 686 ticks after
the 2,100-second reload matched. Units seeds 2–7 and scenario, effects,
groups and oracle seed 2 matched 636 golden digests and 232 additional
round 80 digests. The unsafe ratchet, globals scan and WON coverage
passed. The queue candidate is still being compared independently.

**Round 92 evidence.** The compiler count is for 18236a75c6. The initial
simulation run caught three fixture failures. The complex unit fixtures
and empty queue dump expectation were corrected in the combined round 93
tree. See the combined round 93 verification above.

**Round 91 evidence.** Linux release, 3,965 simulation and isolation tests,
Linux simulation and Windows x64 cross-target Clippy, the static checks
and editor passed. Five seed 2 profiles matched 221 golden digests and
106 additional round 80 digests.

**Round 90 evidence.** At 103caae1a7 the Linux release build, Rust gate (8,831 passed,
seven ignored), 25 isolation and replay tests, Windows x64 cross-target
Clippy, safety checks and WON coverage passed. The live tour, two-AI
and LAN games, all 28 scenarios, 9,358 editor lines and 686-tick reload
passed. Units on seeds 2 through 7 plus scenario, effects, groups and
oracle on seed 2 matched 636 golden digests and 232 additional round 80
digests. All six tech cost streams matched.

**Round 89 evidence.** Linux release, 3,936 simulation and isolation
tests (one ignored), Linux simulation Clippy, Windows x64 cross-target
Clippy, unsafe ratchet and globals scan passed. All 28 scenarios, the
9,358-line editor comparison and all 686 ticks after reload passed.
Units, scenario, effects, oracle and groups on seed 2 matched 221 golden
digests and 106 additional round 80 digests. The release used the same
gameplay code before removing test metadata. After merging the concurrent
lobby migration `3d88bf652b`, Windows Clippy, 132 lobby-related game
and network tests and the safety checks passed. The WON coverage scanner
now checks the surviving ping handlers and removes the exceptions for
deleted account and initialization operations. It passed.

**Round 88 evidence.** Linux release, 3,925 simulation and isolation
tests (one ignored), Linux simulation Clippy, Windows x64 cross-target
workspace Clippy, unsafe ratchet, globals scan and WON coverage passed.
The editor matched 9,358 lines. Units, scenario, effects, oracle and
groups on seed 2 matched 221 golden digests and 106 additional round 80
digests. The full workspace and LAN checks above the simulation layer
last ran in round 87.

**Round 87 evidence.** Linux release, full Rust gate (8,796 passed,
seven ignored), 25 isolation and replay tests, Windows x64 cross-target
Clippy, unsafe ratchet, globals scan and WON coverage passed. Live tour,
two-AI and LAN passed. The 9,358-line editor comparison, all 28 scenarios
and the 686-tick reload matched. Units, scenario, effects, oracle and
groups on seed 2 matched 221 golden digests and all 106 additional round
80 digests. The final test fixture correction passed the full gate. It
did not change the release binary.

**Round 86 evidence.** The Linux release, 3,891 simulation and isolation
tests (one ignored), Linux simulation Clippy, Windows x64 cross-target
workspace Clippy, unsafe ratchet, globals scan and WON coverage passed
on the simulation checkpoint before integration of the concurrent audio
work. The editor matched 9,358 lines and all 28 scenarios passed.
The 2,100-second reload matched all 686 ticks. Units, scenario, effects
and oracle on seed 2 matched 220 golden digests and 106 additional
round 80 digests.

**Round 85 evidence.** The release build, 3,885 simulation and isolation
tests (one ignored), Linux simulation Clippy, Windows x64 cross-target
workspace Clippy, unsafe ratchet, globals scan and WON coverage passed.
The editor matched all 9,358 lines. Units, scenario, effects and oracle
on seed 2 matched 220 golden digests. All 106 additional digests matched
round 80. The test-only record parsing change in `ae1af80a46` passed the
focused tests and both Clippy checks. After integrating the concurrent
sound manager migration, the 30 sound tests and Windows Clippy passed.

**Round 83 evidence.** Linux release and test builds, the Rust gate
(8,756 passed, seven ignored), 25 standalone, replay and contagion
tests, the live tour, two-AI and LAN games, all 28 scenarios and the
686-tick late reload passed. Units seeds 2 through 7 matched 505 golden
digests and all 147 additional round 80 digests. Windows x64 cross-target
Clippy passed. Native Windows execution remains unverified. The release
build started on `eb811936b9`. The last edit `f1b1439059` uses SaveCtx's
existing pointer conversion and marks an argument unused in test builds.
The unsafe ratchet, globals scan, WON coverage and compiler survey passed
on that final revision. Across all 12 profiles, 2,462 golden digests
matched and 1,204 additional digests matched round 80. Both transport
seeds finished after the earlier round 82 timeout. All 16 save/load
comparisons matched through the end of their runs.

**Round 82 evidence.** The Linux build at `ce21803a9d` passed the 25
standalone, replay and contagion tests, the live tour, two-AI and LAN
games, and all 686 ticks of the 2,100-second reload. The compiler probe
ran on that build. The unsafe ratchet, globals scan and type census
ran after the checksum and selection fixes on `a27d054abb`. That tree
also fixes the cinematic test initializer flagged by Clippy.

The editor comparison exposed a panic from the earlier file migration.
A load progress message carries no file. The editor tried to convert its
empty argument to a file handle before matching the operation. The fix
in `ecfd7a077d` borrows the file only for stream operations. The round 83
comparison passed all 9,358 lines.

**Round 81 evidence.** On the physics change `f91570a9b7`, the 25
standalone, replay and contagion tests passed. All 28 scenarios and
12 matrix reloads on seed 2 passed. The separate 2,100-second reload
matched for all 686 ticks. The compiler probe reported 1,585 sites.

The combined build `0af5c45fec` includes the parallel audio, network and
settings merge. Its Linux Rust gate passed with 8,730 tests and eight
ignored. An older cached OpenAPI test binary had embedded a removed
worktree's manifest path. Rebuilding the test fixed it without changing
the spec. The release build, Windows x64 cross-target Clippy, globals
scan, unsafe ratchet, WON coverage, 9,358-line editor comparison, tour,
two-AI and LAN games passed. Native Windows execution remains unverified.

Both builds matched 327 golden digests and all 111 additional round 80
digests across oracle, late, units, effects and scenario on seed 2.
No reference files changed.

The final integration `f1e3650464` also includes the independent
`ee_base` merge `f4b091b05d`. On this tree 3,852 simulation, standalone,
contagion and physics replay tests passed and one was ignored. Linux
workspace Clippy with warnings denied, the unsafe ratchet against
`f4b091b05d`, the globals scan and the compiler probe passed. The probe
confirmed 1,585 sites. The full workspace gate and live gameplay checks
above predate this last merge.

The base merge raised the production `ee_sim` unsafe census from 33 to
90. Review file handle creation and duplication in `units/unit_file.rs`
and `scenario/stream.rs` first. The physics changes added no unsafe code.

**Round 80 evidence.** The Linux Rust gate passed with 8,721 tests
and eight ignored. The release and test builds, standalone suites,
unsafe ratchet, globals scan, WON coverage and Windows x64 cross-target
Clippy passed. Native Windows execution remains unverified.

The live tour, two-AI and LAN games passed. The editor matched 9,358
lines and all 28 scenarios passed. The 16 matrix reloads matched to the
end and the separate 2,100-second reload matched for 686 ticks. Across
12 profiles, 2,462 digests matched their goldens and 1,204 without
goldens matched round 79. The comparisons used seeds 2–7 for units,
scenario, effects, calamity and space, 2–3 for transport, 2, 4 and 6 for
late and 2 for oracle, app, missile, placement and groups. No references
changed. The tested revision `544ade6150` and the integration checkpoint
differ only in the handoff document.

**Round 79 evidence.** The Linux Rust gate passed with 8,711 tests and
eight ignored. The release and test builds, live tour, AI and LAN games,
19 standalone tests, two physics replays and four contagion tests passed.
The editor matched 9,358 lines. All 28 scenarios, 16 reloads and 686 ticks
after the 2,100-second save matched expectations. The unsafe ratchet,
globals scan, guard tests, compiler probe tests and WON coverage passed.

The usual 11 profiles matched 1,684 golden digests and 1,094 additional
round 78 digests. Space seeds 2–7 and late seeds 4 and 6 matched 778
more golden digests. Keep their 110 unreferenced results for comparison
with round 80. No goldens changed.

Windows x64 cross-target Clippy passed using the MSVC target and MinGW
headers for native dependencies. A local build-only symlink exposed
`llvm-rc-21` as `llvm-rc.exe`, so Cargo generated `ee_aoc.res`. Native
Windows linking and execution remain unverified.

**Round 78 evidence.** The Rust gate passed with 8,695 tests and eight
ignored. The standalone suite passed all 19 cases, the expanded physics
replay and four contagion tests passed, and the unsafe ratchet, globals
scan, guard tests and WON coverage passed. The Linux release and test
builds passed. Windows x64 MSVC cross-target Clippy used MinGW headers
for native dependencies. Native Windows execution and embedded resource
packaging remain unverified.

The tour, two-AI and LAN games passed. The editor matched 9,358 lines
and 28 scenarios passed. The 11 capture profiles matched 1,684 golden
digests and all 1,094 unreferenced digests from round 77. All 16 matrix
reloads matched to the end, as did the 686 ticks after the 2,100-second
reload. No references changed.

After changing the driver's report timing, oracle seed 2 passed again.
A short Linux run with either the capture or checksum stream directed
to `/dev/full` returned status 2 in both the process and the JSON report.
A normal run returned 0 in both.

**Round 77 evidence.** The Rust gate passed with 8,678 tests and eight
ignored. All 19 standalone World tests and the physics replay passed.
Both Linux builds, Linux and Windows x64 MSVC cross-target Clippy, the
globals and unsafe checks, 23 guard tests and WON coverage passed.
The editor matched 9,358 lines and all 28 scenarios passed.

The 13 capture runs matched 1,684 reference digests. The 1,094 digests
without golden records also matched the round 76 logs. A separate rebuild
of round 76 confirmed the corrected oracle seed 2 sight payloads match
byte for byte. No golden or expectation files changed.

The tour, two-AI game and LAN game passed. All 16 save/load comparisons
matched to the end. The calamity seed 2 reload at 1,900 seconds initially
timed out under heavy load. Retrying the same save matched 914 ticks.
The 2,100-second reload matched all 686 remaining ticks. Native Windows
execution and full standalone match parity remain unverified.

**Round 76 evidence.** The Rust gate passed with 8,666 tests and eight
ignored. All 19 standalone World tests and four contagion integration
tests passed. The carried fire test now verifies identical handle allocation
and cleanup with and without a renderer. Both Linux builds, Linux and
Windows x64 MSVC cross-target Clippy, the globals and unsafe checks,
23 guard tests and WON coverage passed. The UI tour, two-AI game and LAN
game passed. The editor matched 9,358 lines and all 28 scenarios passed.

The 13 capture runs from round 74 matched all 1,684 reference digests.
Another 1,094 had no reference. All 16 saves matched to the end as did
all 686 remaining ticks from the 2,100-second reload. No references or
expectations changed. Native Windows execution, stack frame depth for the
new trace backend, resource packaging and live model requests remain
untested.

**Round 75 evidence.** The final Rust gate passed with 8,656 tests and
eight ignored. All 18 standalone World tests and four contagion integration
tests passed. A carried unit kept the same health and deletion flags with
or without a synchronous fire handle. Only the connected session needed
to finish that handle. Both Linux builds, Linux and Windows x64 MSVC
cross-target Clippy, the globals and unsafe checks, 21 guard tests and WON
coverage passed. The UI tour, two-AI game and LAN game passed. The editor
matched 9,358 lines and all 28 scenarios passed.

The same 13 capture runs as round 74 matched all 1,684 reference digests,
including all six CONT streams. Another 1,094 had no reference. All 16 saves
matched to the end with the stricter expectations, as did all 686 remaining
ticks from the 2,100-second reload. No references or expectations changed
in this round. Native Windows execution and resource packaging remain untested.

**Round 74 evidence.** The Rust gate passed with 8,648 tests and eight
ignored. All 16 standalone tests passed. Both Linux builds, Linux and
Windows x64 MSVC cross-target Clippy, the globals and unsafe checks, 19
guard tests and WON coverage passed. The tour, AI and LAN games passed.
All 28 scenario checks passed. In a temporary editor hash probe, substituting
the previous version word for hashing alone matched all 9,358 prior lines.
Updated the 154 affected chunk hashes and reran the unmodified 0.285 editor
successfully. No gameplay capture references changed.

Units, scenario, effects and calamity covered seeds 2–7, transport 2–3,
and groups, oracle, late, missile, app and placement seed 2. All 1,684
reference digests matched across 13 runs. Another 1,094 had no reference.
Reloading at 2,100 seconds matched all 686 remaining ticks. All 16 matrix
saves matched to the end at 1,000 and 1,900 seconds for oracle, calamity,
late, space, next and plains-medium-3ai on seed 2 plus oracle and
plains-medium-3ai on seed 3. Tightened the two former exceptions to END.
Native Windows execution and resource packaging remain untested.

**Round 73 evidence.** The Rust gate passed with 8,641 tests and eight
ignored. All 15 standalone tests passed. Both Linux builds, Linux and
Windows x64 MSVC cross-target Clippy, the globals and unsafe checks, 19
guard tests and WON coverage passed. The tour, AI and LAN games passed.
The editor matched 9,358 lines and all 28 scenario checks passed.

Units, scenario, effects and calamity covered seeds 2–7, transport 2–3,
and groups, oracle, late, missile, app and placement seed 2. All 1,684
reference digests matched across 13 runs. Another 1,094 had no reference.
Reloading at 2,100 seconds matched all 686 remaining ticks. Eleven of 12
matrix cases matched to the end. The oracle save at 1,900 seconds diverged
in units after 74 ticks as expected. No references or expectations changed.
Native Windows execution and resource packaging remain untested.

**Round 72 evidence.** The Rust gate passed with 8,634 tests and eight
ignored. All 15 standalone tests passed. Both Linux builds, Linux and
Windows x64 MSVC cross-target Clippy, the globals and unsafe checks, 19
guard tests and WON coverage passed. The tour, AI and LAN games passed.
The editor matched 9,358 lines and all 28 scenario checks passed.

Units, scenario, effects and calamity covered seeds 2–7, transport 2–3,
and groups, oracle, late, missile, app and placement seed 2. All 1,684
reference digests matched across 13 runs. Another 1,094 had no reference.
Reloading at 2,100 seconds matched all 686 remaining ticks. Eleven of 12
matrix cases matched to the end. The oracle save at 1,900 seconds diverged
in units after 74 ticks as expected. No references or expectations changed.
Native Windows execution and resource packaging remain untested.

**Round 71 evidence.** The Rust gate passed with 8,627 tests and eight
ignored. All 15 standalone tests passed. Both Linux builds, Linux and
Windows x64 MSVC cross-target Clippy, the globals and unsafe checks, 19
guard tests and WON coverage passed. The tour, AI and LAN games passed.
The editor matched 9,358 lines and all 28 scenario checks passed.

Units, scenario, effects and calamity covered seeds 2–7, transport 2–3,
and groups, oracle, late, missile, app and placement seed 2. All 1,684
reference digests matched across 13 runs. Another 1,094 had no reference.
Reloading at 2,100 seconds matched all 686 remaining ticks. Eleven of 12
matrix cases matched to the end. The oracle save at 1,900 seconds diverged
in units after 74 ticks as expected. No references or expectations changed.
Native Windows execution and resource packaging remain untested.

**Round 70 evidence.** The Rust gate passed with 8,622 tests and eight
ignored. All 12 standalone tests passed. Both Linux builds, Linux and
Windows x64 cross-target Clippy, the globals and unsafe checks, 19 guard
tests and WON coverage passed. The live tour, AI and LAN games passed.
All 28 scenario checks passed and the editor matched 9,358 lines.

The same 13 capture runs as round 69 matched 1,157 reference digests.
Another 1,030 had no reference. The 2,100-second save matched 686 ticks.
The matrix again matched 11 of 12 to the end, with the same oracle units
divergence at 1,966,125 ms. No references or expectations changed.
Native Windows execution and resource packaging remain untested.

**Round 69 evidence.** Both Linux builds, the Rust gate (8,617 passed,
eight ignored), nine standalone tests, Windows x64 MSVC cross-target Clippy,
the unsafe and globals checks, 19 guard tests and WON host coverage passed.
Native Windows execution and resource packaging remain untested. All 28
scenarios passed. The editor matched 9,358 lines and the live tour, AI game
and LAN game passed.

The capture checks matched 1,157 reference digests across 13 runs. Another
1,030 had no reference. Units and scenario covered seeds 2–7, transport
covered 2–3, and groups, oracle, effects, calamity, missile, app, placement
and late covered seed 2. The 2,100-second save matched all 686 remaining
ticks. The six-setting matrix met expectations with 11 of 12 matching to
the end. Oracle at 1,900 seconds still diverged in the units checksum 74
ticks after loading. No references or expectations changed.

**Round 68 evidence.** Both Linux builds passed. The Rust gate reported
8,608 passes, eight ignored and zero failures. Nine standalone tests passed
without the test fixture. Windows x64 MSVC cross-target Clippy passed.
Native Windows execution and resource packaging remain untested.
The unsafe and globals ratchets, 19 simulation guard tests and WON host
coverage passed. All 28 scenario checks passed, including corrupt-file
handling. The editor matched 9,358 lines. The live tour, AI game and LAN
game passed.

At seed 2 the 2,100-second save matched for all 686 remaining ticks. The
six-setting matrix passed the checked-in expectations. Eleven of 12 saves
matched to the end. Oracle at 1,900 seconds still diverges after 74 ticks
at game time 1,966,125 ms in the units checksum. Both late and next saves
matched to the end. Preserve the original expectations.

The host lacked retail `data.ssa`. For a local round trip, import `data/db`
with `eedata.py import` and pass the resulting folder to `check` and
`cppgate` with `--db`. All 39 tables round-tripped. The content dumps
matched, with 146 edited-table cases and 104 rules cases passing. This
does not verify the original retail bytes.

Units and scenario seeds 2–7 matched all available references, including
the six TCST digests. Groups, oracle, effects, calamity, missile, app and
placement passed on seed 2. Late passed on seeds 2, 4 and 6. Space passed
on seeds 3, 4, 6 and 7. Transport passed on seeds 2 and 3. Across these
captures, 1,735 digests matched and 1,119 had no reference. No reference
files changed.

**Before main.** This was a focused checkpoint. Follow the full matrix in
[The checks](../PORTING.md#the-checks) on the new tip, including the remaining
capture seeds, both save/load runs, retail data checks and
UI tours. Report exact coverage and any missing checks to the coordinator.
Fetch again before publishing, confirm `origin/rust` is an ancestor of the
tested commit, push that commit to `refs/heads/rust` and verify the remote
SHA. If the remote advanced, integrate the new changes and retest.
