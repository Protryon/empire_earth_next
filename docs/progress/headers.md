# Lane: game headers (include/ee's headers no other lane owns)

## Round 1 (branch rust-headers1, 2026-11-24): ids and generated headers as Rust's, the one-statement members inline

State: done; target (-1,000 logic lines in the lane's headers) met. The lane's headers (include/ee without the
EEUnit*, EEPlayer*, EETech*, EECP*, EECiv*, EEUI* and EEWon* families; `build/hd1/list.py`) went from 4,647 to
3,265 logic lines (-1,382), 199 to 196 headers; 8 `.cpp` units are deleted (367 to 359).

### What moved

- **Ids as Rust enums** (hd1a): the random map, effect, sound, improvement, save tag, area effect, resource,
  storm, AI kind, terrain, calamity and damage form ids are `#[repr(C)]` enums in ee_sim `rmap_ids.rs` and
  `game_ids.rs`, emitted back through cbindgen (`/// cbindgen:enum-class=false`, the evidence comments as doc
  comments). The old headers keep their names and include `rust/sim/rmap_ids.h` / `rust/sim/game_ids.h`; the
  readers of the old enumerators moved with them (`tools/eedata/rules.py`, the `cpp_consts` tests, ee_sim's
  `header_consts` test).
- **eedata's generated C++ headers** (hd1a): `EERulesGen.h` is gone; the rules documents' records and enums are
  ee_data `rules_gen.rs` through cbindgen, and the dbworld constants are ee_data `world_constants.rs`
  (`EEWorldConstants.h` keeps one inline helper). `eedata.py cppgen`/`check` read and check the Rust side.
- **The dbcalamity record** is Rust's `EeCalamityData` (ee_sim `tech/calamity_class.rs`, a size assert for
  specgen); `EECalamityClass.h` keeps the name as a typedef; `tools/eedata/overlay.py` points at the Rust struct.
- **The combat formulas' captured calls** (hd1b): the capture record (tag, input, chain, output) is written by
  ee_sim `combat/captured.rs`; `EECombatFormulas.h`'s wrappers are one call each.
- **The game actions' kinds** are Rust's `EE_SCREENS_GA_*` (EEARust.h's `kEEA*` enum gone).
- **One-statement members inline**: about 600 out-of-line definitions whose body is one statement (mostly one
  `ee_*` call) are now the inline bodies of their declarations (a tool, `build/hd1/tools-a/inl.py`: scan, apply,
  revert, finalize). The declaration line stops counting as logic and the `.cpp` shim goes. Bodies needing a type
  the header only forward-declares stay out of line (`deny.txt`: e.g. `vector<EETeam>` in EEGameState and
  EEWorld, EECameraControl's `vector<EECameraKey>`, EETeam's EEVCWonder).
- **Emptied units deleted**: EEButtonObject.cpp, EESMCondition.cpp, EESMMediaStrings.cpp, EECheatCodes.cpp,
  EEROEffects.cpp, EEPMultiplayerHelper.cpp, EEVCWonder.cpp, EECalamityClass.cpp (`link/exe/units.txt`);
  EEEffectMesh.h too (its store is the effect host's, its one caller).
- **Dead declarations**: unused and repeated forward declarations; EECreateGameTimer, gContinentManagerClearing,
  gLoadingPlayerMedia, gSavedMainGameForm's extern, EESMDialogMessage's defaulted copies.

Per header (logic before -> after), the biggest: EERulesGen 179 -> 0, EERandomMapIDs 123 -> 0, EECombatFormulas
136 -> 39, EEMap 174 -> 108, EEWorld 136 -> 92, EEPhysics 92 -> 51, EECalamityClass 84 -> 19, EEScenarioManager
50 -> 25, EECampaignFormManager 48 -> 24, EECameraControl 39 -> 13, EEMiniMap 86 -> 68.

### Left

- EEMessageID.h (109): game core 13 (batch 25) makes the message ids Rust enums; merge it, don't redo it.
- EmpireEarth.h (109) and EEARust.h (89) are real declarations: globals and free functions. Cutting them means
  moving the globals into Rust (callers read the generated accessors), not deleting dead ones.
- EEMap.h and EEWorld.h are mostly data members now; EEWorld's are read by Rust through an offset table (gamecpp
  `world.rs` `O::W*`), a job for the world's owner. The RTSMap members behind the `.cpp`-local EEMapRaiseOps host,
  EETerrainTypeTable::LoadDamageTables (a template body) and about 27 candidates blocked by `.cpp`-local helpers
  (EEClient's EESession, RTSMouseFrameCall, EE_AMBIENT_HOST, gPhysics, gMediaTable) stay out of line.
- EEComputerPlayer.h, EETown.h, EEHerd.h and RTSUnit.h were left to their lanes (the same pass applies).

### Gates

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC, EE-SIM; test 402 inputs) |
| `rust_build.py header` / `gate` | current / PASS |
| oracle seeds 2-7 | identical to ref (before and after the harness hooks fix) |
| the 12 capture profiles | PASS each (oracle, late, space, calamity, units, effects, missile, app, scenario, groups, placement, transport) |
| saveload plain (seeds 2-7 at 600, 1350, 2100 s) / matrix (`--settings all --seeds 2-3 --at 1000,1900 --expect`) | 18/18 identical / PASS |
| `scenario_check.py` | 27/27 |
| `sim_editor.py`, `--civbuilder` | PASS (14,448 lines), PASS (4,062 lines) |
| `eedata.py check`, `cppgate` | PASS, PASS |
| tour, `random-game --box-select --orders --seed 7`, editor (slot.py) | PASS, PASS, PASS |
| `gates.sh` | GATES PASS: tour; ai-game time-cap, units [4, 38, 38], alive_computers [2, 3], engines classic_lua x 2; lan-game |

All of the above ran on the tip merged with batch 25 (e88c6d339; ai-game units [4, 38, 38], test build 387 inputs).

port_metrics, batch 25 (04ccdbcf3) -> the merged tip: cpp_lines 109,934 -> 106,330 (-3,604), cpp_files 354 -> 346
(-8), logic 17,218 -> 15,867 (-1,351), classes 810 -> 792 (-18), extern_c +14, rust_hdrs +4, unsafe +34,
layout -14. The lane's headers after batch 25: 3,078 logic lines (list.py).

The test profile's harness hooks (tools/build.py `HARNESS_HOOKS`) were inlined by the pass and broke only the
test build: EEWorld::RemovePlayerFromGame, EEPhysics::Tick and ReportStatistics are out of line again.

## Round 2 (branch rust-headers2, 2026-11-25): the paused lanes' headers, stale includes, uncalled members

State: done; target (-3,000 C++ lines) met by removals alone. Base: the round 1 tip merged with batch 26
(4930a8c9d). port_metrics 4930a8c9d -> the merged tip: cpp_lines 103,917 -> 96,936 (**-6,981**), compiled files
330 -> 325 (-5), logic 14,509 -> 14,289 (-220), code -3,064, shim -2,844; classes, extern_c, rust_hdrs, unsafe and
layout unchanged.

| Kind | lead | hd2a (units) | hd2b (AI, scenario, UI, lle) | total |
|---|---|---|---|---|
| one-statement members inline (inl.py) | -374 (77 members, EEPPlayerHelper.cpp gone) | -205 (31) | about -480 (77; EEUIEOpenCivBuilder.cpp gone) | about -1,060 |
| uncalled members and declarations | | -135 (88 members) | about -95 (ee) and -126 (about 70 lle) | about -355 |
| stale project includes (trim.py) | -736 (74 units) | -435 (30 units) | -1,352 (89 units; UICheckBox.cpp, UIRadioButton.cpp, User Interface.cpp gone) | -2,523 |
| line joins (formatting only: compact.py, casejoin.py) | | -1,065 | -1,982 | -3,047 |

Removals: about -3,934; formatting: -3,047. Commits: lead 51d05f4d4 (inline, world-side headers), 4763b4234 (calamity
includes), ed8d8f235 (includes); hd2a 8550ee9f3, 9348dae9d, e07e2d3ce, 6dd145240; hd2b 81d8ff25f, 18a63d369,
e33aa3d74, 68ab393f8, 57e8ec73d.

### What moved

- **The inline pass over the paused lanes' headers** (units: EEUnit.h, EEUnitAction.h, EEUnitClassImprovement.h,
  EEUnitPicker.h, RTSUnit.h; the AI: EEComputerPlayer, EETown, EEHerd, EEAIArea, EEAIContinentManager, EEAIForest,
  EEAIRectangleArea; the editor: EEUIFScenarioEditor, EEUIFSETerrain, EEUIFSEBrushGroup; EEUIFMGMainGroup) and over
  the world-side headers round 1's skip list had left (EEAmbientSoundManager, EEAnimal, EECampaignProgress,
  EEContagionFunctor/Manager, EEEMStorm, EEFormation, EEGraphicEffect, EEPCalamityHelper, EEPPlayerHelper, EEROUnits,
  EERules, EEEnvironmentManager, EEMiniMap, EECameraControl, RTSGraphics). Blocked ones unblocked by hand:
  EECombatShotStep is declared in EEUnit.h (the five shot steps inline); EEHerd/EETown/EEAIRectangleArea
  GetRandomPoint unpack the Rust point in the body; EEHerd's Load/Save see EESaveFilePrimitive.
- **Uncalled members**: names whose only mention in src, include, rust/crates, tools and tests is their own
  declaration (non-virtual only: a virtual's slot is layout). uncalled.py skips uses inside the declaring header, so
  the forks counted repo-wide instead.
- **Stale includes**: trim.py removes each project `#include "..."` of a unit, last first, and keeps the removal
  only if the unit still compiles (clang-cl /Zs, the unit's own flags). `<...>` headers stay; hd2b also skipped
  includes inside `#if` blocks, and the lead kept the rust/ and platform/ headers of Empire Earth.cpp (its POSIX
  `main` uses them). No dropped header defines a macro its unit tests in `#if` (checked).
- **Emptied units deleted**: EEPPlayerHelper.cpp, EEUIEOpenCivBuilder.cpp, UICheckBox.cpp, UIRadioButton.cpp,
  User Interface.cpp (UIInitialize inline in lle/User Interface.h), with their link/*/units.txt lines.

### Left

- Members whose body needs a type the header only forward-declares (about 30: ~EEComplexUnit, EEComplexUnit(),
  GetQueueGoals, SetRange, SetMaxVelocity, 10 EEComputerPlayer members casting EEComplexUnit*, EEUIFMGStatusButton's 4
  (EEUIFMainGame.h), EEUIManager's (EEUIManagerCall lives in the .cpp), EEGraphicEffect's Rust calls declared in its
  .cpp, EEContagionFunctor's dtor, EEPhysics's dtor (TSScheduler)). Out-of-class `inline` definitions at the end of
  a header would save about 3 lines each.
- EmpireEarth.h's and EEARust.h's globals: their remaining C++ users are ee_screens game_cpp.rs shims behind the
  Cpp trait with Fake tests; each move saves 1-2 C++ lines and costs a test edit. Not done.
- Host-case collapses (Rust calling Rust where a C++ case only forwards): about 10 pure ones in the units' hosts
  (EE_COMBAT_H_GOAL_TARGET, EE_UNITS_UCK_CONDITION, EE_UNITS_UC_RECORD_RELATED, the EE_UNITS_UCB_* ring family,
  EE_UNITS_CU_CAN_STAND_ON); hd2b's collapse_scan lists about 1,000 one-call ee_*cpp_* shims needing a stricter filter.
- EESaveActiveGroups/EELoadActiveGroups have no caller (declared in EESaveGameFiles.h).
- The include trim of the headers themselves (each trial is a full build).
- A POSIX game build to confirm the include trim (only Windows clang-cl checked it).

### Gates (on 50072c064, batch 26 in; the reduced lane set)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (test 366 inputs) |
| `rust_build.py header` / `gate` | current / PASS |
| oracle seeds 2-7 | identical |
| captures oracle, late, calamity, units, effects, scenario, groups | PASS each |
| saveload matrix (`--settings all --seeds 2-3 --at 1000,1900 --expect`) | PASS |
| `scenario_check.py` | 27/27 |
| `sim_editor.py`, `--civbuilder` | PASS (14,448), PASS (4,062) |
| tour, `random-game --box-select --orders --seed 7`, editor | PASS, PASS, PASS |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS, PASS (183 drivers) |
| `gates.sh` | GATES PASS: ai-game time-cap units [4, 34, 36], alive_computers [2, 3], classic_lua x 2; lan-game |

### After batch 28 (merged 4a88b155a, fixes cf9303955, origin/rust 6cd0018bc)

The merge conflicted in about 85 files, nearly all include lines: an include-only hunk took batch 28's lines less
the ones this round dropped; code hunks took batch 28's bodies (or none where a body is inline here). 21 units then
lacked includes the new bodies need: their includes were restored in batch 28's order and trimmed again.
port_metrics 8eba20040 -> the tip: cpp_lines 96,416 -> 90,211 (-6,205), files 295 -> 290 (-5), logic -220.
Regate (reduced set): both builds 0/0 (test 331 inputs), headers current, Rust gate PASS, oracle seeds 2-7
identical, captures oracle, late, units, scenario PASS, saveload matrix PASS, scenario_check 27/27, sim_editor and
`--civbuilder` PASS, editor tour PASS, won_host_coverage PASS, wontest PASS (185 drivers), gates.sh GATES PASS
(ai-game units [4, 36, 38], alive_computers [2, 3], classic_lua x 2; lan-game).

## Round 3 (branch rust-headers3, 2026-11-26): the string ids as Rust's, dead declarations, header includes

State: done; target (-3,000 C++ lines) met by removals alone, no line joins. Base: batch 29 (47e9ad712, which has
round 2). port_metrics 47e9ad712 -> the tip: cpp_lines 88,934 -> 83,943 (**-4,991**), compiled files 269 -> 268,
code -635, shim -548, logic 12,147 -> 12,060 (-87), classes 724 -> 717; extern_c, rust_hdrs, unsafe and layout
unchanged; rust_lines +3,794 (the string table).

| Kind | lines | commits |
|---|---|---|
| EEStringIDs.h: 3,765 ids -> rust/crates/ee_base/src/string_ids.rs; the header keeps the 164 the C++ uses | -3,601 | 841be00ca |
| dead declarations (fork hd3a: names nothing else mentions, inline members no object emits, out-of-line functions no relocation names) | -1,127 | 1b4b29f5c .. 8f437116f (11) |
| headers nothing includes (EEAIAStarView, EEAutoPathRequest, EECPExperimentTimers, EEEffectKindIDs, EERenderCapture, EEStormType) | -98 | db5e028e0 |
| header includes (htrim.py) and the six headers that left empty (EEAIKindIDs, EEAreaEffectKindIDs, EECivPowerIDs, EEImprovementIDs, EEUIEChatLogEvents, EEUnitClassIDs) | -162 | 5d61f45dd .. e16793be3 |
| EESaveActiveGroups/EELoadActiveGroups declarations | -3 | 072520cdc |

### What moved

- **The string ids**: `ee_base::string_ids` holds the whole table (`pub const IDS_...: u32`, `ALL`, `by_name`) under
  the names the header had; its test checks every `#define IDS_` left in `ee/EEStringIDs.h` equals it. The header
  keeps what C++ (src, include, tests) names. The Rust tests that parsed the header for their private ids use
  `by_name`, or read the .rs file (its `NAME = value,` lines parse like enumerators); tools/eedata rules.py and
  rulesgen.py read the .rs.
- **Dead declarations** (fork a): a scan of header names nobody else mentions, then two object scans of an `-O0`
  build of both profiles: in-class inline members that no object emits, and out-of-line functions no relocation
  names. Virtuals, constructors, the WON headers and what the harness names stay. Five headers no one included went
  with RTSVisibleMap.cpp (gMapTileSize moved to RTSMap.cpp).
- **Header includes**: build/hd3/htrim.py drops a header's `#include "..."` when every exe unit that includes the
  header (per-unit include sets from `/showIncludes`) still compiles (/Zs) and the header still compiles alone after
  the units' prelude (the first user's `<...>` includes and lle/LowLevelEngine.h). Headers that do not compile alone
  are left as they are (73 of 198), the WON headers too. No dropped header defines a macro anything tests in `#if`;
  none of the changed headers has a platform branch. The list is build/hd3/TRIMMED.txt (64 files).

### Left

- The members whose body needs a type the header only forward-declares (round 2's list): each needs EEUnit.h in an
  AI or UI header, a new edge into a hot header; out-of-class inline definitions would save only comment lines.
- The host-case collapses (EE_COMBAT_H_GOAL_TARGET, EE_UNITS_UCK_CONDITION, ...): about one C++ line each against a
  Rust host trait and its fake-host tests.
- Another `-O0` object pass (the next layer of dead code); the member-template and virtual-name cases fork a left;
  the Rust `ee_gamecpp_*` exports whose C++ wrappers went.
- The 73 headers that do not compile alone: making them self-contained first would let the trim reach them.
- A POSIX build of the trimmed headers (build/hd3/TRIMMED.txt); only Windows clang-cl checked them.

### Gates (on e16793be3, batch 29 in; the reduced lane set)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 309, EE-SIM 310, test 309 inputs) |
| `rust_build.py header` / `gate` | current (367 headers) / PASS |
| oracle seeds 2-7 (against batch 29's b29q) | identical |
| captures oracle, late, units, scenario, calamity, effects, groups | PASS each (598, 598, 510, 113, 623, 18, 6 digests) |
| saveload matrix (`--settings oracle,calamity,late,space,next,plains-medium-3ai --seeds 2 --at 1000,1900 --expect`) | PASS |
| `scenario_check.py` | 27/27 |
| `sim_editor.py`, `--civbuilder` | PASS (14,448), PASS (4,062) |
| `eedata.py check`, `cppgate` | PASS, PASS |
| editor tour, `random-game --box-select --orders --seed 7` | PASS, PASS (BOX SELECT, ORDERS) |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS, exit 0 (185 drivers) |
| `gates.sh` | GATES PASS: ai-game time-cap units [4, 36, 37], alive_computers [2, 3], classic_lua x 2; lan-game |

Captures run: oracle and late (always); units, scenario, calamity, effects and groups because the dead
declarations and include trims touched their code (EEActiveGroup.cpp, EEContagionManager.cpp, the scenario and
effect headers). Not run: space, missile, app, placement, transport; plain saveload; a POSIX build.

## Round 4 (branch rust-headers4, 2026-11-26): one-call wrappers of Rust exports inlined at their callers, dead code, self-contained headers

State: done; target (-3,000 C++ lines) not met: -1,384 lane lines, all real removals. Base: 274334e73 (round 3), batch 30
merged (126ab1513). port_metrics per part (each against its own base, so batch 30's own changes are out):

| Part | cpp_lines | other | commits |
|---|---|---|---|
| one-call wrappers of Rust exports inlined at their callers (382 + 3 shims; shim removal, not logic) | -701 | code -475, shim -451, logic -24; extern_c, unsafe, layout 0 | da96bee32 .. 9354c2eef (6, one per area), 56af9ff67, 2e4c3336a, 91be8bd5f |
| fork A: dead members (-O0 objects, relocations and ee_game.lib's undefined list), UEncryption.h | -603 | code -424, shim -409, logic -15 | 02d12f616, 6eea18e30, 9db2dfb02, d29a87dc5 |
| fork A: 600 Rust exports no C++ named, and what only they used (ui/draw_ffi.h gone) | 0 | extern_c -607, rust_hdrs -1, rust_lines -7,418, unsafe -864, layout -7 | 6f3a02551 |
| fork B: the 73 headers that did not compile alone made self-contained, then htrim | +3 (+101 / -98) | | 53a8f66b2, 7d4cd1407, ed2e14209 |
| fork C: the next layer of dead code (-Od -Gy, /OPT:REF /VERBOSE relink) and 6 Rust exports | -83 | extern_c -7, rust_lines -76 | b1440b5dc .. 2b7f13894 (10) |

### What moved

- **One-call wrappers** (build/hd4/scan2.py, inline.py, parse.py): a C++ function (free or member, header or .cpp)
  whose whole body is one call to a Rust export, with no member or global in its arguments, not virtual, not a
  constructor, not address-taken (every mention of the name is a call), not named by tools/harness, no other
  definition or declaration of the name, at most 8 call sites, none in the WON code. Every call site becomes the
  shim's own statement with `this` and the parameters replaced by the call's object and arguments (defaults from the
  declaration), and the shim and its declaration (with the doc comment above it) go. Calls in .cpp files get the
  narrow `rust/<crate>/<module>.h`; headers get none (they compile through what they already include).
  - **Types are checked, not guessed**: a first pass wraps every substituted argument in
    `EEHD4V<ParamType, id>(arg)` / `EEHD4R<ParamType, id>(arg)` (static_assert: the argument's type is exactly the
    shim's parameter type; the reference form also asserts an lvalue) and compiles; each failing id gets an explicit
    conversion in the final text (`static_cast<T*>` for pointers, keeping a derived-to-base adjustment the void*
    Rust parameter would otherwise skip; `(T)` for numbers, keeping the two-step conversion), a reference argument
    that is not exactly the type drops the whole shim. The result's type keeps a cast where the shim's return type
    differs from the Rust one. Literals (NULL, 0, true) pass as they are.
  - Dropped: shims that take the address of a by-value parameter (the Rust side could write through to the caller's
    variable), that use `this` twice, whose parameter with a non-trivial argument appears twice, and every shim a
    final build rejected (a static or free context for `this`, a macro of the shim's own file, an rvalue whose
    address the shim took).
  - Commits are cumulative from the same base (each subset of shims is independent), each linked 0/0.
  - 91be8bd5f: thirteen inlined calls took a temporary's address (`&(GE2DPoint(x, y))`, `&(EeCombatMoraleIn{...})`):
    clang-cl's MS extensions accept it, POSIX clang does not, and the check pass missed them in units a fatal error
    had stopped. A named local each; build/hd4/tempaddr.py compiles every unit with
    `/clang:-Werror=address-of-temporary` (one older site left: EESMEffect.cpp's `NewLocation(&GE3DPoint(...))`).

### Left

- The 220 candidates whose name another candidate shares, the 80 whose name another class declares and the 24
  qualified definitions: an exact-type probe at each call site (static_assert on the object's type, as the
  argument checks) would sort the calls by class.
- Shims with more than 8 callers (14), shims whose argument names a member or a global (about 1,350 of the 2,148
  one-call wrappers), the 357 virtual ones.
- The include trim over all headers (fork C's build/hd4c/htrim.py is ready; each trial of an lle header rebuilds
  every unit: hours).
- nettest `ee_session_test`: the session bodies are Rust on real ee_net objects, the driver's NE classes are C++
  fakes; it needs a stand-in with real ee_net objects and tracing hosts (a re-baselined golden), or retiring in
  favour of the LAN game gate (fork B's attempt: build/hd4b/nettest_attempt.diff, not kept).
- Member templates and per-overload dead members (fork A's list); about 1,600 Rust exports only Rust calls could
  lose `#[no_mangle] extern "C"`; 12 Rust exports only their definitions name (build/hd4c/rust_only_def.txt).
- `EEWonNet` is never constructed (fork C's scan): for the WON lane.
- A POSIX build of the trimmed headers: build/hd4/TRIMMED.txt (fork B's 53 headers, also appended to build/hd3/TRIMMED.txt).

### Gates (on 2e4c3336a, batch 30 in; the reduced lane set; 91be8bd5f after it: builds, oracle, ping driver)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 293, EE-SIM 294, test 293 inputs); again on 91be8bd5f |
| `rust_build.py header` / `gate` | current (366 headers) / PASS |
| oracle seeds 2-7 (against batch 30's b30q) | identical; again identical on 91be8bd5f |
| captures oracle, late, units, scenario, calamity, effects, groups | PASS each (598, 598, 510, 113, 623, 18, 6 digests) |
| saveload matrix (`--settings oracle,calamity,late,space,next,plains-medium-3ai --seeds 2 --at 1000,1900 --expect`) | PASS |
| `scenario_check.py` | 26/27 (AOCRoman "restoring the republic": timed out waiting for form 4 at 0 ms), rerun alone 27/27 |
| `sim_editor.py`, `--civbuilder` | PASS (14,448), PASS (4,062) |
| editor tour, `random-game --box-select --orders --seed 7` | PASS, PASS (BOX SELECT, ORDERS) |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; 184 of 185 (won_ping36_test: one status WS_NoReply against WS_Pending, a timing line), rerun alone 0 mismatches |
| `gates.sh` | GATES PASS: ai-game time-cap units [4, 38, 38], alive_computers [2, 3], classic_lua x 2; lan-game |
| POSIX | `xbuild.py game --target linux-x86_64` cannot build here (alsa-sys needs pkg-config/a sysroot); the gnu-dialect census fails on most units at the base too; the address-of-temporary check above stands in |

Captures run: oracle and late (always); units, scenario, calamity, effects and groups because the inlined call sites
are in the units, scenario manager, calamity/area-effect and active-group code. Not run: transport (disk), space,
missile, app, placement; plain saveload; eedata check/cppgate (no table, rule or text-compiler change).

### After batch 31 (merged af73aa9de, third pass b1c062eab)

Batch 31 rewrote 33 files the inlining had changed: theirs taken, the calls they make to deleted shims inlined
again from the old specs (build/hd4/resites.py), 15 declarations they still need restored from origin/rust, then a
third pass (148 shims, -217 lines). port_metrics origin/rust (38bb1e104) -> b1c062eab: cpp_lines -1,345, code -914,
shim -868, logic -46, extern_c -576, unsafe -815, rust_lines -7,039.

Gates on b1c062eab before C: ran out of space (other lanes' runs, 0.7 GB free at the stop): both builds 0/0 (290 / 291 /
290 inputs), the address-of-temporary check (only the older EESMEffect.cpp site), oracle seeds 2-7 identical against
batch 31's b31q, the Rust gate PASS, captures oracle, late, units, scenario, calamity, effects, groups PASS, the
saveload matrix PASS, scenario_check 27/27, sim_editor and --civbuilder PASS, won_host_coverage PASS, the editor tour
PASS. Not finished: wontest (stopped at driver 72 by "no space on device"), the random-game tour and gates.sh.

## Round 5 (branch rust-headers5, 2026-11-27): the records pass's tooling, function headers off the class headers

State: items 1-4 of the brief landed; target -500 C++ lines not met (the out-of-lining adds definitions: see
Measures). No forks (disk). Base: 14ec12ad7 (round 4 after batch 31; origin/rust 38bb1e104 in it).

### Commits lanes should merge for the records headers early

- (a) records headers + the no-functions test, (b) the math-type renames and (c) the record-base offset check are one
  commit, 230aa3b95 (split.rs, the nine records.rs, the xtask test, CPP_VALUES with the GeColor/U2DPoint mirrors and
  the EeAppCameraFields proof, record_head.rs + heads.rs + ee/EERecordBase.h + EEWorldLayoutRegister's list).
- e8c872fb4: function headers include only records headers (a type another module names goes to records; an emptied
  module keeps a stub header). bb448d58c and d59859c2d: the union test's fix and a clippy fix (the Rust gate).
- To take everything: merge d59859c2d (the branch tip before the docs). Everything sits on round 4 (14ec12ad7), which
  is not in origin/rust yet: merging it brings round 4 too (batch 33's job; `git merge-tree` of the tip with
  rust-batch33 shows round 4's 66 conflicts with batch 32 plus EEPlayer.h/EEPlayer.cpp/EEUnit.h, and EETechTree.cpp,
  which player/tech 4 deleted while this round appended the tech tree classes' out-of-line bodies to it: they move to
  whichever .cpp holds the tech tree now).
- Game core 18 (b32b8fa72) has its own `ee_sim/src/records.rs` that defines its records (EeRtsWorldFields, ...): the
  same module and file name. The merge is an add/add conflict on that file and on `pub mod records;` in ee_sim's
  lib.rs: keep both (their definitions, this round's `pub use` list); split.rs takes a records.rs's definitions as
  records as well, so nothing else changes.
- After a merge: `python -I tools/rust_build.py header` (a lane's new types land in the right header by themselves),
  then add a missing `#include "rust/<crate>/<module>.h"` where a unit used a module's functions through another
  module's header (`python -I tools/rust_includes.py FILE...` on the failing files only; on all files it touches
  60+ unrelated ones, and in tests/won it adds headers that clash with the drivers' own enums).

### What moved

- **Records headers** (census/PLAN.md decision 2). `rust/crates/<crate>/src/records.rs` lists (`pub use`) the
  records C++ classes derive from or embed, or defines them; xtask split.rs (`record_roots`, `assign_records`) puts
  them, every type they name, and every type another module's header names into
  `include/rust/<crate>/records.h` (base, data, game, render, sim, ui, won_gui, won_lobby, won_net). A records header
  declares no function and includes only records headers (and the lle math headers below); split.rs refuses
  anything else and the xtask test `the_records_headers_declare_no_function` checks the checked-in ones. A function
  header (`rust/sim/units.h`, ...) includes only records headers. A module whose every item moved keeps a header
  that includes its records header (ui/obj.h, base/png.h, won_net/md5.h, ...).
  - 105 class headers that derive from or embed a record include its records header (build/hd5/addinc.py).
  - Records added beyond the bases and members: EEProductionEntry, EEComplexUnitAttacker (EEComplexUnit's
    containers), and the types EEPlayer.h names in members and declarations (EeUnitsPlayerEvents, ...Groups,
    ...Lists, ...Stats, ...StatPoint, ...SaveIo, ...Refs, ...OffMapInfo, EeUnitsAtc, EeUnitsPatrolGroup,
    EeRtsUnitBucket).
- **C++ value classes in records** (decision 1): split.rs `CPP_VALUES` maps a Rust math mirror to its C++ class
  (`EeGe3DPoint` -> `GE3DPoint`, GEVector, GE3DLine, GE3DPlane, GE2DPoint, GETransformation, GEOrientation,
  GEQuaternion, GEBoundingBox, GERectangle, and the new mirrors `GeColor` -> `GEColor`, `U2DPointLong` ->
  `U2DPoint<long>`, `U2DPointFloat` -> `U2DPoint<float>` in ee_base math types.rs). In a records header (not base's
  or render's: the lle math headers include those) a member of a mirror's type is declared with the class, the
  header includes `lle/LowLevelEngineCore.h` and the lle geometry chain (`CPP_VALUE_CHAIN`, the order
  LowLevelEngine.h uses: the classes need each other) and static_asserts sizeof and alignof equal. Proof:
  EeAppCameraFields' members are GE3DPoint/GEQuaternion/GETransformation; EECameraControl.cpp passes `CAM->mView`
  as the GETransformation it is (no cast).
- **Record bases** (decision 3): `ee_base::record_head!` declares a class's head (`head { vptr: VTablePointer }` or
  `head { counter: UReferenceCounterHead }`, then `records { a: RecA, b: RecB }`): a `#[repr(C)]` struct whose
  field offsets are the records' offsets in the class, with `BASES`; `record_head::check` compares the C++'s list.
  `ee/EERecordBase.h`: `EERecordBaseOffset<Class, Record>()` and `EE_RECORD_BASE(Class, Record)`.
  ee_sim world heads.rs declares RTSUnit, EEUnitClass, EEUnitClassUpgrade, EEPlayer, RTSMap, EETechTreeNode and
  EETechTree; `EEWorldLayoutRegister` hands the 11 record bases to `ee_world_record_bases_check` at start-up (oracle
  seeds 2-7 identical with it on). A lane can now read such a record at `offset_of!(Head, field)` and drop its layout
  entry; the classes whose bases follow a C++ class with members (EEUnit, EEComplexUnit, EEMap, EEComputerPlayer,
  EEPhysics, EETown) get a head once that class's members are records.
  Game core round 20 (fork A) added EECalamity, EEEnvironmentManager, EEGameState, EEGameOptions,
  EEGameOptionsPlayer, EETerrainTable, EEServer and EEClient (20 record bases in all), with the lle base heads
  `FSPersistentHead`, `TSLockableHead` and `NESynchronousCommunicationsHead` (NESynchronousServer/Client add no
  member): the record casts CalFields, CalLinks, DeFields, StTail, WOptions, OptFields, C11PlayerFields, C11SvTail and
  C11ClTail went, gamecpp records.rs reading at the heads' offsets.
- **Hot headers** (item 4; build/hd5/outline.py moves the member bodies that name a header's declarations to the
  class's .cpp, the declaration with its defaults and comments staying):
  - EEPlayer.h: 139 bodies (EEPlayer.cpp; the tech tree classes' to EETechTree.cpp), EESaveIsPrimitive,
    EETechHost; no rust/sim/units.h, rust/game/rts.h, rust/game/tech_tree.h.
  - RTSUnit.h (9, RTSUnit.cpp), EEMap.h (34: RTSTile.cpp, EETile.cpp, RTSMap.cpp, EEMap.cpp), RTSWorld.h (11),
    EEWorld.h (18), EECameraControl.h (18, with its three helpers), EEGameOptions.h (5), EEVoting.h: no function
    headers.
  - Units rebuilt by a touch of a header (static include closure over the 245 exe units, build/hd5/incmeasure.py):

    | header | before | after |
    |---|---|---|
    | rust/sim/units.h | 159 | 111 |
    | rust/sim/app.h | 149 | 47 |
    | rust/game/tech_tree.h | 98 | 12 |
    | rust/game/rts.h | 145 | 108 |
    | rust/game/gamecpp.h | 156 | 148 |

### Measures (port_metrics 14ec12ad7 -> bb448d58c)

| cpp_lines | cpp_files | code | shim | logic | classes | extern_c | rust_hdrs | unsafe | layout | rust_lines |
|---|---|---|---|---|---|---|---|---|---|---|
| +711 | 0 | +365 | +107 | +258 | 0 | +2 | +10 | +6 | +6 | +895 |

The C++ grew: 223 member bodies moved out of headers each gain an out-of-class signature (`Ret Class::Name(...)`), and
105 class headers gained a records include. Logic +258 is the same bodies counted again in the .cpp files (the
metric counts a multi-statement body as logic wherever it is; the header lost only their declarations' bodies).
rust_hdrs +10: the nine records headers and base/record_head.h (emptied stubs counted as headers).

### Gates (on bb448d58c / the clippy fix after it; base 14ec12ad7, origin/rust 38bb1e104 in it; batch 32 not merged)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 290, EE-SIM 291, test 290 inputs) |
| `rust_build.py header` / `gate` | current (376 headers) / PASS on d59859c2d (the first run found a clippy closure) |
| oracle seeds 2-7 (against round 4's hd4m) | identical (twice: after the heads check, after the function-header split) |
| captures oracle, late, units, groups | PASS (598, 598, 510, 6 digests) |
| saveload matrix | PASS |
| scenario_check | 27/27 |
| won_host_coverage, xbuild wontest | PASS (after reading enums from records headers too), 185/185 exit 0 |
| gates.sh | GATES PASS: tour; ai-game time-cap units [4, 38, 39], alive_computers [2, 3], classic_lua x 2; lan-game |

Captures: oracle and late (always), units (EEUnit/RTSUnit/EEPlayer/EEMap bodies moved), groups (EEGroup's and
EEActiveGroup's bodies moved). Not run: calamity, effects, scenario, transport, space, missile, app, placement (no
logic changed; the moved bodies are the same calls), sim_editor (no editor code), eedata (no table or rule), POSIX
census (no Linux sysroot here; the address-of-temporary check does not apply: no new call sites).

### Left

- EEUnit.h (238 bodies naming cp.h, combat.h, units.h) and the unit headers that include rust/sim/units.h:
  EEUnitVectorItem.h (14), EEUnitAction.h (1), EEUnitClassImprovement.h (2), EEUnitGoal.h (66), EEUnitKind.h
  (constants: list them in sim's records.rs), EEUnitStore.h, EEUnitUpdate.h and EEPhysics.h (name nothing of it:
  the include just goes). Then rust/sim/units.h's 111 units fall to its real users. build/hd5/outline.py does it.
- rust/game/gamecpp.h is still included by 30 headers (148 units).
- The record-base heads of the classes whose first base has C++ members (EEUnit, EEComplexUnit, EEMap,
  EEComputerPlayer, EEPhysics, EETown) wait for those members to become records; the layout entries the seven heads
  cover can go now (pt3's pilot drops the player ones).
- Round 4's left list (item 5) untouched.

### How to add a record (the data records pass; common.md points here)

1. **Define the record in Rust**, `#[repr(C)]`, fields under the C++ member names (`/// cbindgen:field-names=[...]`
   or `mName` fields), wherever its crate keeps it (e.g. `ee_sim::world::player_fields`).
2. **List it in its crate's `records.rs`** (`rust/crates/<crate>/src/records.rs`): `pub use <path>::{EeFooFields};`
   (or define it there). The header split (xtask split.rs) then puts its C declaration, and that of every type it
   names (enums, nested records, other crates' records), into `include/rust/<crate dir>/records.h` instead of its
   module's header. `cargo run -p xtask -- cbindgen` (`python -I tools/rust_build.py header`) fails when a listed
   name is not in the generated header (not `#[repr(C)]`, not reachable: add it to `[export] include` in
   rust/cbindgen.toml) or when a record would name a type no one crate owns.
3. **The class header includes only the records header**: `#include "rust/sim/records.h"` and derives from (or
   embeds) the record; C++ keeps direct field access. No accessor functions. A records header declares no function
   and includes only other records headers (and the C++ value classes' headers, below); the split refuses anything
   else and the xtask test `the_records_headers_declare_no_function` checks the checked-in ones.
4. **Math values**: a record member of a Rust math mirror (`Ge3DPoint`, `GeVector`, `GeTransformation`,
   `GeOrientation`, `GeQuaternion`, `GeRectangle`, `GeBoundingBox`, `Ge3DLine`, `Ge3DPlane`, `Ge2DPoint`, and the new
   `GeColor`, `U2DPointLong`, `U2DPointFloat` in ee_base math types.rs) is declared in the records header with the
   C++ class (`GE3DPoint mPos;`, `GEColor`, `U2DPoint<long>`), the header includes the class's lle header and
   static_asserts one size and alignment (split.rs `CPP_VALUES`; not in base's and render's records headers, which
   the lle classes' own headers include). C++ uses the member as the class directly.
5. **The record's offset in its class**: when everything before the record in the class is a vtable pointer, records
   or such classes, declare the class's head (`ee_base::record_head!`, e.g. ee_sim world heads.rs) and read the record
   at `offset_of!(Head, field)` instead of a layout entry; add `EE_RECORD_BASE(Class, Record)` to the list in
   `EEWorldLayoutRegister` (`ee/EERecordBase.h`), which `ee_world_record_bases_check` compares with every head at
   start-up (a head the C++ does not check is an error too). Then drop the layout entry.
6. Regenerate the headers, build both profiles, and run the lane checks.

## Round 6 (branch rust-headers6, 2026-11-27): the unit headers and the gamecpp.h headers off their function headers, the exact-type probe for same-named shims

State: items 1, 2 and 5 (the shims) of the brief landed, item 3 for the one entry no other lane owns; the C++ grew
+217 lines (target -1,000 not met: the out-of-line moves cost about one line a body, the probe passes removed
-411). No forks (disk). Base: dc123c2c1 (round 5; batch 32's origin/rust 9d7c720d7 not merged: batch 33, which
carries rounds 4 and 5, had not landed when the round stopped).

### What moved

- **The unit headers off rust/sim/units.h** (item 1; one header a commit, d69d7701d .. 309605db2):
  - EEUnitKind.h includes rust/sim/records.h: the unit kind bits (EE_GOAL_KIND_*, EE_CLASS_KIND_*,
    EE_OBJECT_KIND_*) and the class bodies' rows (EE_UNITS_BODY_*) are listed in sim's records.rs.
  - EEUnitStore.h, EEUnitUpdate.h, EEPhysics.h, EEAirTrafficControl.h, EEWUnitsOffMapInfo.h named none of it.
  - EEUnitAction.h (1 body), EEUnitClassImprovement.h (2), EEUnitVectorItem.h (14, EEGoalDeque's and the queue's),
    EEPhysicsModel.h (3), EEUnit.h (237 bodies naming units.h, cp.h, combat.h, and EEComplexUnit::Step; to
    EEComplexUnit.cpp, EEUnitClass.cpp, EEUnit.cpp, EEUnitClassUpgrade.cpp), EEUnitGoal.h (83 bodies naming units.h,
    combat.h or their records through Location()/Attack(); EEUGRust.cpp): out of line (build/hd5/outline.py).
  - sim's records.rs also lists EeUnitsGoalQueue, EeUnitsUnitSaveIo (RTSUnit.h's save callback: a `using`
    alias, so no forward declaration), EeUnitsWaypoint(s). Shims inlined on the way: EEAddDeadUnitStatistic (4
    callers), EEUGRust.h's EELocationGoalPoint, EESetLocationGoalPoint, EELocationGoalYaw.
  - 82729ba5c (build/hd6/compact.py): the round's out-of-line bodies one line each, as they were in their headers.
  - Units rebuilt by a touch of a header (build/hd6/incmeasure.py, static include closure of the 245 exe units):

    | header | round 5 | round 6 |
    |---|---|---|
    | rust/sim/units.h | 111 | 74 (69 before the probe passes added it to the .cpp files of their inlined calls) |
    | rust/sim/cp.h | 104 | 38 |
    | rust/sim/combat.h | 101 | 54 |
    | rust/game/gamecpp.h | 148 | 84 |

- **The 30 headers that included rust/game/gamecpp.h** (item 2, 843256066), and the six that had it through them
  (EEEffectManager.h, EEROUserInterface.h, EEROTerrain.h, EEROGroundShadows.h, EEROUnits.h, EEROEffects.h): their
  bodies that name it out of line, one line each (build/hd6/gc_out.py picks each class's .cpp, with a map for the
  classes whose .cpp is named otherwise), and they include rust/game/records.h. ee/EEMessageCapture.h, which only
  repeated three of its declarations, is gone (8154e12e6).
- **The world layout's rts_map_fields** (item 3, e0bc883de): MapView reads EEMap's RTSMap record at RtsMapHead's
  offset. The other entries the seven heads cover belong to the units lane (rts_unit_fields, unit_class_fields,
  class_links, stats_fields, stats_links) and the player/tech lane (rts_player_fields, player_saved, player_fields,
  tech_tree_fields, node_fields): left to them.
- **The exact-type probe** (item 5; 5faf55fd3, 04b6b327d, 8b1b4854b: 60 + 118 + 42 = 220 one-call wrappers of Rust
  exports inlined at their callers, build/hd6/inline6.py, probe6.py, parse6.py, from round 4's inline.py):
  - every member shim's call sites are probed: each site's object is wrapped in `EEHD6T<id>(obj)`, a template whose
    static_assert always fails; the compiler's note names the object's static type at every site in one compile.
    Only the sites typed as the shim's class are inlined; same-named members of other classes are left alone.
  - each shim is then compiled as `Ret Name(params) = delete;`: a caller the probe or the text scan missed (another
    type reaching it, an overload, a macro) is a compile error; the shims it names are kept and the pass reruns.
    Only then do the shims go.
  - the second pass also takes the shims whose arguments name their own members (a bare mFoo is this->mFoo: the
    call site gets obj->mFoo; an object used twice must be a plain name) or globals; shims with a call site in
    tests/ or tools/ (compiled by other tools) stay.
  - Not taken: virtuals (89), names the harness names by Class::Name (59), constructors (37), overloaded names
    (48), sites whose argument types differ from the shim's parameters without a literal (each such site stays,
    and its shim with it).

### Measures (port_metrics dc123c2c1 -> 843256066)

| part | cpp_lines | code | shim | logic | other |
|---|---|---|---|---|---|
| the unit headers off units.h (EEUnit.h, EEUnitGoal.h, the small ones) | +867 | +556 | +205 | +351 | rust_lines +33 |
| rts_map_fields | -1 | -1 | 0 | -1 | layout -1 |
| the probe passes (220 shims) | -411 | -308 | -257 | -51 | |
| compact (one line a body) | -468 | -214 | -213 | -1 | |
| EEMessageCapture.h | -20 | -4 | 0 | -4 | |
| the gamecpp.h headers | +250 | +141 | -10 | +151 | |
| **round** | **+217** | +170 | -275 | +445 | cpp_files 0, classes 0, extern_c 0, unsafe 0, layout -1, rust_lines +31 |

logic +445 is the moved bodies counted again in the .cpp files (a multi-statement body counts as logic wherever it
is). No behaviour change: the oracle is identical.

### Gates (on 843256066, the rustfmt fix a4e23baca after it; base dc123c2c1; origin/rust not merged)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 290, EE-SIM 291, test 290 inputs) on every commit that changed C++ |
| `rust_build.py header` / `gate` | current (376 headers) / tests and clippy PASS, rustfmt found two format lines (fixed: the rustfmt commit; `cargo fmt --check` clean) |
| oracle seeds 2-7 (against round 5's hd5b) | identical |
| captures late, units, groups, calamity, effects | PASS (598, 510, 6, 623, 18 digests) |
| captures oracle, scenario | every digest equal but CAMU seeds 2-3 (the camera's record). Not this round: the round's base dc123c2c1, built in a scratch worktree, writes the same CAMU records bit for bit (seed 2, 86,410 records), and units 15, player/tech 5 and game core 19's base runs see the same CAMU and sim_editor `view=0,25,1536,781` today: the machine's display (the viewport's size), not code |
| saveload matrix | PASS |
| `scenario_check.py` | 26/27 (AOCAsian "the breaking point": timed out waiting for form 4 at 0 ms, the known flake); rerun alone 27/27 |
| `sim_editor.py`, `--civbuilder` | FAIL only in the formstate `view=`/`edges=` rectangles (1536x781 against 1382x783: the display, as above; seen at other lanes' bases), PASS (4,062) |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS, 185/185 exit 0 |
| `gates.sh` | GATES PASS: tour; ai-game time-cap units [4, 36, 37], alive_computers [2, 3], classic_lua x 2; lan-game |
| editor tour, `random-game --box-select --orders --seed 7` | PASS, PASS (BOX SELECT, ORDERS) |

Captures run: oracle and late (always); units and groups (the unit headers' bodies, EEActiveGroup/EESelectedGroup
shims), scenario (shims in the scenario manager, effects and editor), calamity (EECalamity*, the calamity
helper's bodies), effects (EEEffect.h, EEEffectManager.h). Not run: transport, space, missile, app, placement;
eedata check/cppgate (no table, rule or text compiler change).

### Left

- Merge origin/rust once batch 33 lands (rounds 4 and 5 arrive through it; the round's EEUnit.h and EEUnitGoal.h
  moves meet units 15's edits of the same headers: take theirs and rerun build/hd5/outline.py, then
  build/hd6/compact.py on the .cpp files).
- Item 4: EEUnit's and EEComplexUnit's heads are possible now (RTSUnit and EEUnit have no C++ data members left:
  `head { rts: RtsUnitHead } records { fields: EeUnitsUnitFields }`, and the complex unit's three records): the
  units lane's layout entries (unit_fields, complex_unit_fields) would go with them. EEMap, EEComputerPlayer,
  EEPhysics, EETown wait for their first bases' members.
- Item 5's include trim (fork C's htrim) not run; item 6 (the census refresh) waits for batch 33 on origin/rust.
- The round 5 out-of-line blocks (EEPlayer.cpp, EEMap.cpp, EETile.cpp, RTSMap.cpp, RTSTile.cpp, RTSWorld.cpp,
  RTSUnit.cpp, EEWorld.cpp, EECameraControl.cpp, EEGameOptions.cpp, EETechTree.cpp) compact by -222 lines once
  batch 33 has placed them.
- Another probe pass finds few: what is left is mostly virtual, harness-named, overloaded or with mismatched
  argument types.

## Round 7 (branch rust-headers7, 2026-11-28): batch 33 merged, round 5's blocks compacted, include trims, census 2, the release workflows

State: items 1-4 of the brief done; item 5 (heads for EEUnit and EEComplexUnit) left to units 16, whose brief
owns it. The C++ fell by 589 lines (target -500). No forks. Base: rust-headers6 (332c06cb9); batch 33 merged
from the local rust-batch33 (0e96645f2) while its full check ran, then origin/rust once it landed (73a5c9141,
499af2cb0: e0f74e985 and 6a3edd4b4, the two WON driver fixes, merged clean).

### What moved

- **Batch 33 merged** (a3ae9b8bb). Round 6 against the batch: 72 conflicted files, 81 hunks. build/hd7/resolve.py
  settled the hunks where one side edited lines one for one and the other only deleted lines (the members batch 33
  inlined at their callers go, with the out-of-line bodies round 6 had given them); sethunk.py the 19 others by
  hand; port_ud.py re-applied round 6's line edits (the probe passes' inlines) to the 33 files batch 33 deleted or
  folded (the UI thread's, the toolkit's and the graphics engine's one units, EEUnitAI.cpp for EEUnitAction.cpp,
  EEPlayer.cpp for EETechTree.cpp). EECalamity's and EECalamityManager's out-of-line bodies went to
  EEContagionManager.cpp (the calamities' last unit), EEUnitAction::GetScript's to EEUnitAI.cpp. Batch 33's new code
  that named shims round 6 had removed (SetGoal, StartAction, ActionChanged, GetNextWaypointPoint, ComputeRoll,
  EELocationGoalPoint, Lock/Unlock, SetAnimation) calls the Rust exports; the units whose new code reached
  rust/game/gamecpp.h through the headers round 6 took off it include it; cu_view.rs's edge test reads the RTSMap
  record at RtsMapHead's offset (round 6 dropped rts_map_fields).
- **split.rs** (item 1, 44c621f25): batch 33's math header chain is right (GEVector in GE3DPoint.h, GE3DPlane in
  GE3DLine.h, GEOrientation in GETransformation.h; the chain is LowLevelEngine.h's geometry block) and kept.
  GEBoundingBox is off CPP_VALUES: its header is GEModel.h now, which includes render's function headers and
  `<map>`, so a records header including it would rebuild with every render FFI change. No record has a bounding
  box member, so no header changed.
- **Round 5's out-of-line blocks one line a body** (item 2, 84aef559b, build/hd6/compact.py): EEPlayer.cpp (139),
  EEMap.cpp, EECameraControl.cpp, EETile.cpp, EEWorld.cpp, RTSTile.cpp, EEGameOptions.cpp, RTSWorld.cpp, RTSMap.cpp:
  -217.
- **Header includes** (item 2's htrim, two chunks: a500cedb0, 2d551e2ab; build/hd3/htrim.py over the lane's 129
  headers, game core's EEMap/EEWorld/EETile/RTS*/EEGameOptions left out): 22 includes every user compiles without,
  mostly function headers (rust/data/media.h x 5, rust/data/tables.h x 3, rust/sim/astar.h x 2, ...). The trim also
  found 26 records headers redundant; those were put back (build/hd7/keeprec.py): a header naming a record keeps
  its records header. EERandomMapIDs.h, left empty, is gone.
- **Stale unit includes** (6c635dd08, build/hd7/trim7.py: round 2's trim.py, includes inside `#if` and platform/
  ones kept): 314 includes in 61 units under Scenario Manager, Scenario Editor (and its Actions), Graphics Thread,
  Persistent, Data Pre-Loading Thread, Database, Campaign, Random Map, Calamities, Actions, Physics Thread. A /Zs
  compile does not link: EECampaignProgress.cpp's own declaration of CivBuilderEditCurrentCivilization (inline in
  ee/EECivilizationBuilder.h) compiled without the header and was unresolved at the link (fixed in the next
  commit: the header again, the local declarations gone). Every trim must be followed by a link.
- **Uncalled members** (243d7e723, build/hd3/tools/uncalled.py, then a repo-wide grep): 16 members of the lane's
  headers named only by their declaration (EEAIContinentManager's RemoveArea/AddArea/NewSerial, EETown's Merge and
  RefreshPatrolGroup, three EECombat formulas, EESMObject's three getters, ...).
- **A probe pass on the lane's classes** (7003d787b): of 187 one-call shims the probe planned, the 55 of the lane's
  own classes were tried; 4 went (EEEvent::GetEventEffect, EEInfluenceTable::RemoveUnit, EESMBits, EESMFloat), the
  rest have arguments whose types differ from the shims' parameters. The other 132 are in active lanes' classes.
- **Census 2** (item 3): scratchpad census/census2.csv, census2.json and census2_delta.md (build/hd7/census,
  census_delta.py). Against census 1 (rust at 38bb1e104): field-only host cases 1,539 -> 1,179 (on record members
  648 -> 469), field-only bridges 315 -> 266, host cases in all 14,266 -> 12,218; by lane units -126, game core -65,
  player/tech -59, WON GUI -37, WON lobby/net -33, LLE/UI -6 host cases. The world layout grew 128 -> 141 entries
  and the other offsetof registrations 122 -> 189 (new Rust readers: heads, the herd/town/formation views, WON GUI's
  tables). The lane's own headers hold no record-member host case or bridge: phase 1 had nothing to do here.
- **The release workflows** (item 4, d425daa68): release.yml's Windows job caches `toolchain` on fetch_posix.py's
  hash as ci.yml does instead of running the removed tools/fetch_wgpu.py; its Linux and macOS jobs and
  sim-linux.yml fetch `sdl3 fonts` (fetch_posix rejects `wgpu`); its Linux packages add libclang-dev as posix.yml's.
  Every workflow parses (PyYAML) and every tools/ script they name exists; Actions cannot run here.

### Measures (port_metrics a3ae9b8bb -> tip, the round's own commits)

| part | cpp_lines | code | shim | logic |
|---|---|---|---|---|
| compact (round 5's blocks) | -217 | -102 | -99 | -3 |
| probe pass (4 shims) | -3 | -5 | -5 | 0 |
| header includes (2 chunks, EERandomMapIDs.h) | -31 | 0 | 0 | 0 |
| uncalled members | -22 | -17 | -16 | -1 |
| unit includes (+ the EECampaignProgress fix) | -316 | -2 | 0 | -2 |
| **round** | **-589** | -126 | -120 | -6 |

cpp_files 0 (EERandomMapIDs.h is a header), classes 0, extern_c 0, rust_hdrs 0, unsafe 0, layout 0. Against
origin/rust (73a5c9141): -389 C++ lines, logic +434 (round 6's bodies moved out of line count as logic in the .cpp
files), extern_c 0, unsafe 0. No behaviour change: the oracle is identical.

### Gates (on 6c635dd08 + the EECampaignProgress fix, then again after merging origin/rust: 499af2cb0)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 218, EE-SIM 219, test 218 inputs), both tips |
| `rust_build.py header` / `gate` | current (379 headers) / PASS (after the merge) |
| oracle seeds 2-7 | identical to batch 33's b33q (objU) and to round 6's hd6; again after the merge |
| captures oracle, late, units, groups, scenario, calamity, effects | PASS (598, 598, 510, 6, 113, 623, 18 digests; late after the merge) |
| saveload matrix | PASS |
| `scenario_check.py` | 27/27 |
| `sim_editor.py`, `--civbuilder` | PASS (14,448), PASS (4,062): batch 33's fixed display |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; wontest before the merge failed to compile won_lobby33_world.h (batch 33's 6a3edd4b4 fixes it), after it 186/187 with won_persistobj_test timed out under load (1,200 s), alone exit 0 |
| `gates.sh` | GATES PASS: tour; ai-game time-cap units [4, 36, 37], alive_computers [2, 3], classic_lua x 2; lan-game (after the merge) |
| editor tour | PASS |

Captures: oracle and late (always); units (the merge's unit host edits), groups (EEFormation), scenario (the
scenario manager's and editor's units, the probe's EESMBits/EESMFloat), calamity (EEContagionManager's new
bodies), effects (EEEffectHost's includes). Not run: transport, space, missile, app, placement; eedata
check/cppgate (no table, rule or text compiler change). The first gate run was spoiled by a second copy of the gate
script (see PORT_LEARNINGS): oracle and late were rerun clean.

### Left

- Item 5: EEUnit's and EEComplexUnit's heads are units 16's (its brief item 2); the tooling is docs "How to add a
  record" and round 5's record_head!.
- The include trims did not touch game core's headers (EEMap, EEWorld, EETile, RTS*, EEGameOptions) nor the units
  of the active lanes (Empire Earth/, Units/, Player/, AI Thread/, the UI thread, LLE, WON): the same tools apply.
  Run `xbuild.py wontest --no-run` after each chunk (the drivers are outside the exe's units).
- The probe's other 132 planned shims are in the active lanes' classes (EEComplexUnit, EEPlayer, the LLE's
  GETerrainMesh/GESurface, RTSGraphics, RTSUnit); most fail on argument types.
- Rust exports left without a C++ caller by the uncalled members (ee_cp_town_merge, ee_cp_town_refresh_patrol_group,
  ee_astar_cm_add_object_area, ee_astar_cm_remove_object_area, the three captured combat formulas) could lose
  `#[no_mangle]` if no Rust calls them.

## Round 8 (branch rust-headers8, 2026-11-28): driver-aware include trims, seven exports off the C interface, RTSMousePointer as Rust's

State: items 1-3 of the brief done, item 4 (census records in unowned classes) one class, as a whole-class move
(the owner's endgame plan of the same day: whole classes over line shaving). The C++ fell by 107 lines and one
unit (target -500 not met: the game core headers had nothing left to trim, and the records candidates sit in the
units game core 20 is folding). No forks. Base: rust-headers7 (670853898); origin/rust still 73a5c9141.

### What moved

- **tools/include_trim.py** (item 1, 868d46b35, 09cf28ac9): round 7's build/hd3/htrim.py and build/hd7/trim7.py as
  one committed tool (`scan`, `headers`, `units`). A header's users are the exe's units and the game units of the
  tests/won and tests/net programs (xbuild.py `test_game_units`; `win_test_compile` is the drivers' compile line,
  now in one place for build_won_test and the tool). The scan finds 374 users that compile, 206 of them the test
  programs'; tests/net's session drivers (ee_session_test, ee_session_orig, EEMessageCapture.cpp) do not compile
  any more (nettest is off the gates) and are left out. It keeps a header's records header, includes in #if blocks
  and platform/ ones, and in a unit an include that declares `extern const` a name the unit defines (the first
  link after the unit trim was unresolved on kHeightEpsilon: EECPEngineHelpers.cpp's definition had internal
  linkage without ee/EEGlobalConstants.h). Every trim chunk is still followed by a link and `xbuild.py wontest
  --no-run`.
- **Include trims** (item 2, a90776a37): the 112 game core headers no lane edits (census 2's lane column, less
  every file an active lane's worktree changed) gave nothing to drop: round 7 had trimmed them, and what is left are
  records headers and includes their users need. 21 units no active lane edits (AI Thread's free units, EEMRecord,
  EEAppCaptureWorld, EEScreenEvent, the Input System, NEMessage, RTSGraphics, RTSMousePointer, RTSMap, RTSTile):
  35 includes.
- **Seven exports off the C interface** (item 3, 47568b1da): ee_cp_town_merge, ee_cp_town_refresh_patrol_group,
  ee_astar_cm_add/remove_object_area are plain `unsafe fn`s (Rust's player_native.rs, cm_passes.rs, cm_restore.rs
  call them); the regenerate, timer and heal captured formulas are safe fns taking a reference
  (uc_scratch_view.rs's three unsafe blocks gone). No C++, test or tool named them.
- **RTSMousePointer is Rust's** (item 4, 37316f8e2): the pointer thread's object is mouse_pointer.rs `Pointer` (a
  Box in gMousePointer's storage, gamecpp globals.rs), made, posted to, shut down and freed by Rust (`create`,
  `post`, `shown`, `shutdown`, `delete`). The game ops NewMousePointer and MousePointerPost/Shown/Shutdown/Delete
  and the screens' five pointer shims (EEUserInterface.cpp) are gone: startup.rs and graphics.rs call
  mouse_pointer.rs, the screens' Cpp trait names it by path (`= mouse_pointer::shown`, the shims! macro's Rust
  answer form). The two posts of the primary surface (O::MousePointerPostSurface, ee_screenscpp_pointer_post_surface)
  call `ee_rts_mouse_pointer_post`. The thread's last C++ calls (its name, the mouse, the window's client origin)
  are RTSMouse.cpp's shims. RTSMousePointer.cpp, ee/RTSMousePointer.h and the unit's line in link/exe/units.txt
  are gone. The shown and quit flags are atomics (the original's volatile bool).

### Measures (port_metrics 670853898 -> tip)

| part | cpp_lines | cpp_files | extern_c | unsafe |
|---|---|---|---|---|
| seven exports | 0 | 0 | -7 | -9 |
| unit includes | -34 | 0 | 0 | 0 |
| RTSMousePointer | -73 | -1 | -1 | -8 |
| **round** | **-107** | **-1** | -8 | -17 |

code -42, shim -26, logic -16, classes -1, rust_hdrs 0, layout 0; Rust +36 lines. No test driver deleted (none
drives RTSMousePointer).

### Lane check set note (include trims)

Every include trim runs through tools/include_trim.py (`python -I tools/include_trim.py -j 8 scan` first, again
after a merge), then a link of both profiles and `python -I tools/xbuild.py wontest --no-run` (all drivers built,
none run) before the commit; the lane's full set runs `xbuild.py wontest` as before.

### Gates (on 37316f8e2; rustfmt fixed after, the rust gate rerun on the tip)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 217, EE-SIM 218, test 217 inputs) |
| `rust_build.py header` / `gate` | current (379 headers) / tests and clippy passed, rustfmt failed on two files: formatted (the next commit), the gate rerun PASS |
| oracle seeds 2-7 | identical to batch 33's b33q (objU) and to round 7's hd7b |
| captures oracle, late, app | PASS (598, 598, 38 digests) |
| saveload matrix | PASS |
| `scenario_check.py` | 27/27 |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; 186/186 exit 0 (won_persistobj_test slow under load, passed) |
| `gates.sh` | GATES PASS: tour; ai-game time-cap units [4, 34, 36], alive_computers [2, 3], classic_lua x 2; lan-game (host 2790, joiner 2785) |

Captures: oracle and late (always); app (the start-up and shutdown order: the mouse pointer's creation and
teardown moved to Rust). The thread itself runs only in the real game: the gates tour and the LAN game cover it.
Not run: units, transport, groups, scenario, calamity, effects, space, missile, placement (include-only trims and
signature-only formula changes there); sim_editor and eedata (no editor, table or rule change).

### Left (for other lanes: the game headers lane retires)

- Records in census 2's unowned classes (EESELoadThread, EESEUnit, EEUIFSEBrushGroup, EEScenarioManager,
  EEGraphicObject, RTSPhysics' host cases, RTSMouse's 4 host cases and 7 bridges, RTSGraphics' mIsPaused bridges,
  EESMObject's SeobField/SeobFlag): every one names units game core 20 is folding into folder units (the Scenario
  Editor's, Scenario Manager's, Data Pre-Loading's, Database's) or UI files three lanes edit. Game core, after its
  folder merges: RTSMouse's and RTSGraphics' are phase 1 (their fields are records already: the host cases and
  bridges go, Rust reads EeRtsMouseFields / EeRtsGraphicsFields).
- Whole-class moves of the same shape as RTSMousePointer (all bodies Rust already, the C++ left as field slots):
  RTSMiniMap.cpp (9 slot shims; game core 20's EEMiniMap record first), RTSTile.cpp (6 slot shims; units 16's
  RTSTile readers), RTSPhysics.cpp, RTSGraphics.cpp, RTSMap.cpp (LLE/UI or game core).
- tests/net's session drivers (ee_session_test, ee_session_orig) no longer compile (EEServer members and
  EEMessageCapture.cpp gone): nettest is off the gates; retire them or port their golden to a Rust test (WON
  lobby/net or game core, whoever owns EEServer/EEClient).
- include_trim.py skips headers with "Won" in the name (the WON lanes' files) and headers that are not
  self-contained (EEAIRandom.h, EECivilization.h, EEDisplayDevices.h, EEHumanPlayer.h, EEPGSFormManager.h,
  EEPersistentTemplates.h, EEROTerrain.h, EEROWater.h, EESEUICCommandUnits.h, RTSRegionTable.h); the busy units
  of the active lanes were not trimmed (the tool applies to them once their lanes land).
- The probe's 132 one-call shims in active lanes' classes (round 7's Left) stay with those lanes.
