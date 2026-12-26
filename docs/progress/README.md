# Progress files

One file per lane or step. The lanes write a section per round; read the latest one first.
See [../PORTING.md](../PORTING.md) for how rounds work.

## Current lanes and plans

| File | What |
|---|---|
| [../handoff/2026-12-26/HANDOFF.md](../handoff/2026-12-26/HANDOFF.md) | End of the numbered passes at batch 275, save compatibility and remaining playtests |
| [../handoff/2026-12-25/HANDOFF.md](../handoff/2026-12-25/HANDOFF.md) | State at the pause on 25 December, including decisions and issues at that point |
| [modernization-passes.md](modernization-passes.md) | Modernization passes, December 2026, including checks since the handoff |
| [units.md](units.md) | Units lane |
| [player.md](player.md) | Player/tech lane |
| [scenario-rts.md](scenario-rts.md) | Scenario/RTS lane |
| [ui-cluster.md](ui-cluster.md) | LLE/UI lane |
| [game-leaves.md](game-leaves.md) | Game core lane |
| [r6-won-internet-code.md](r6-won-internet-code.md) | WON lane (one paragraph per round) |
| [deps.md](deps.md) | Dependencies lane (MODERNIZATION_PLAN) |
| [sim-models-no-locks.md](sim-models-no-locks.md) | The last locks of `ee_sim`: the models loaded on demand |
| [media-first-use.md](media-first-use.md) | The renderer loads what is drawn; the simulation no longer counts media |
| [fuzzing.md](fuzzing.md) | Fuzzing our parsers (MODERNIZATION_PLAN H15): how to run it, the open findings, the sessions |
| [headers.md](headers.md) | The records pass and its recipe ("How to add a record") |
| [base-class-calls.md](base-class-calls.md) | The C++'s calls of a base class's method by name, each with its place here: one was answered wrongly |
| [typed-operations.md](typed-operations.md) | Numbered host operations replaced by methods in the civilization builder, the editor, the HUD and the UI thread: what is done, what remains |
| [crate-restructure.md](crate-restructure.md) | The nine-crate layout |
| [sim-no-locks.md](sim-no-locks.md) | No locks in `ee_sim`: each lock, who touches it, its replacement, what remains |
| [base-globals.md](base-globals.md) | The globals and locks of `ee_base`: each with who writes and reads it, and whether it goes |
| [sim-conditions.md](sim-conditions.md) | The cost of the units' conditions, goals and AI step: shares, what is left, what was dropped, the measured gains |
| [render-r4-handoff.md](render-r4-handoff.md) | Render R4 lanes: state at handoff, open work, how batches were run (start here) |
| [rust-saves1.md](rust-saves1.md) | A loaded game plays on as the saved one: what a save left out, and the census of what it may leave out |
| [rust-game1.md](rust-game1.md) | The locks and statics of `ee_game`: every one with its threads and verdict, and where a thread waits while it holds a lock |
| [rust-dx1.md](rust-dx1.md) | Retiring `dx7/`, `gx/` and `ge/`: the survey, the slices |
| [rust-base1.md](rust-base1.md) | The lower crates: process state owned, C-style code out (`ee_audio`, `ee_net`, `ee_data`, `ee_base`) |
| [sim-split.md](sim-split.md) | Splitting `ee_sim`: what its lines are, the one cycle in its modules, measurements, why a split is not worth it now, folders for `units/` |
| [rust-paths1.md](rust-paths1.md) | Typed handles instead of integers for units, groups and areas in the path search and combat: counts, what is done, what is next |
| [perf-lua.md](perf-lua.md) | Speed of the computer players' scripts: what costs what, what was done, what was tried and dropped |
| [renderer-simplification-plan.md](renderer-simplification-plan.md) | Idiomatic renderer: design notes and every R4 round |

## Finished steps and retired lanes

History: what moved and why. Search here when a symbol's past matters.

| File | Title |
|---|---|
| [ai-computer-player.md](ai-computer-player.md) | AI Thread, lane B: the computer player and its economy (`ee_sim::cp`) |
| [ai-lua-host.md](ai-lua-host.md) | Lane A: the Lua AI host (EECPNext*, EECPReflexes, EECPTrace, EECPLua, ...) in Rust |
| [ai-thread-cluster.md](ai-thread-cluster.md) | AI Thread cluster (the A* layer, the continent manager, the path manager, the computer player, the herd, the town) |
| [app-core.md](app-core.md) | App core (src/Empire Earth/Empire Earth: EE-SIM's driver, the UI fixture, the game log, EEWorld's bodies, the game) |
| [calamities-scenario.md](calamities-scenario.md) | Calamities and the scenario manager: whole classes (`src/Empire Earth/Calamities`, `src/Empire Earth/Scenario Manager`) |
| [cycle-cuts.md](cycle-cuts.md) | Lane: cycle cuts (the C++ dependency cycle) |
| [d6-game-text-is-utf-8.md](d6-game-text-is-utf-8.md) | D6 game text is UTF-8 |
| [d9-models-and-textures-at-run-time.md](d9-models-and-textures-at-run-time.md) | D9 models and textures at run time |
| [d9-open-formats-only-the-data-side.md](d9-open-formats-only-the-data-side.md) | D9 open formats only, the data side |
| [fix-dead-fishing-boats-in-the-ai-s-gatherer-lists.md](fix-dead-fishing-boats-in-the-ai-s-gatherer-lists.md) | Fix: dead fishing boats in the AI's gatherer lists |
| [gfx-lle-cluster.md](gfx-lle-cluster.md) | The Graphics + LLE cluster (the Graphics Thread, the Data Pre-Loading Thread, the rest of the LLE, the RTS Engine) |
| [groups.md](groups.md) | The groups lane: the unit groups as Rust objects, EEPlayer, EEUnitClassUpgrade and EEUnitClassImprovement |
| [hud-2d.md](hud-2d.md) | The HUD 2D lane (a Rust 2D draw list; the HUD's, the screens' and the toolkit's draws on it) |
| [lle-network-engine-whole-classes.md](lle-network-engine-whole-classes.md) | LLE Network Engine whole classes |
| [lle-rest.md](lle-rest.md) | LLE, the rest (all of the Low-Level Engine in Rust) |
| [lle-shims.md](lle-shims.md) | LLE: bodies over one-statement shims (rounds 8-15) |
| [lle-whole-classes-ne-fs-utilities-sound-ts-tm-es-input.md](lle-whole-classes-ne-fs-utilities-sound-ts-tm-es-input.md) | LLE whole classes (NE, FS, Utilities, Sound, TS/TM/ES, Input) |
| [lua.md](lua.md) | Lane: Lua (the computer players' script language out of the C++ build) |
| [merge-of-main-79be8619-the-lua-ai.md](merge-of-main-79be8619-the-lua-ai.md) | Merge of main 79be8619 (the Lua AI) |
| [obj-lane-p.md](obj-lane-p.md) | Object storage, lane P: players, world, map and tiles |
| [obj-lane-r.md](obj-lane-r.md) | Lane R: the renderer's fill and the effect host over ee_sim::world's views |
| [obj-lane-s.md](obj-lane-s.md) | Object storage, lane S: screens B and the editor onto the world's views |
| [paths.md](paths.md) | Paths (the path slice across the AI, Units and Game core lanes) |
| [r1-1-r1-3-platform-leaves-files-threads-sockets.md](r1-1-r1-3-platform-leaves-files-threads-sockets.md) | R1.1-R1.3 platform leaves, files, threads, sockets |
| [r3-6-sound-engine.md](r3-6-sound-engine.md) | R3.6 Sound Engine |
| [r4-3-graphics-engine-17k.md](r4-3-graphics-engine-17k.md) | R4.3 Graphics Engine (17k) |
| [r4-4-graphics-thread-27-8k.md](r4-4-graphics-thread-27-8k.md) | R4.4 Graphics Thread (27.8k) |
| [r5a2-side-effect-free-save.md](r5a2-side-effect-free-save.md) | R5a.2 side-effect-free save |
| [r5a3-the-renderer-reads-a-snapshot.md](r5a3-the-renderer-reads-a-snapshot.md) | R5a.3 the renderer reads a snapshot |
| [r5a4-r5a6-handles-names-the-rts-layer.md](r5a4-r5a6-handles-names-the-rts-layer.md) | R5a.4-R5a.6 handles, names, the RTS layer |
| [r5a7-gates-on-layout-independent-observation.md](r5a7-gates-on-layout-independent-observation.md) | R5a.7 gates on layout-independent observation |
| [r5a8-the-ai-host-lua-and-bindings.md](r5a8-the-ai-host-lua-and-bindings.md) | R5a.8 the AI host (Lua) and bindings |
| [r5b-calamities.md](r5b-calamities.md) | R5b calamities (src/Empire Earth/Calamities, and the area effects of Civilization Builder) |
| [r5b-physics-models.md](r5b-physics-models.md) | R5b physics models |
| [r5b-player.md](r5b-player.md) | R5b player (src/Empire Earth/Player: EEPlayer, its statistics and events) |
| [r5b-unit-utilities.md](r5b-unit-utilities.md) | R5b unit utilities (src/Empire Earth/User Interface Thread/EEFOFindNewTargetNearOldTarget.cpp) |
| [r5b1-a-pathfinding-continents-choke-points.md](r5b1-a-pathfinding-continents-choke-points.md) | R5b.1 A* pathfinding, continents, choke points |
| [r5b2-combat-and-unit-formulas.md](r5b2-combat-and-unit-formulas.md) | R5b.2 combat and unit formulas |
| [r5b2-tech-tree-events-calamities.md](r5b2-tech-tree-events-calamities.md) | R5b.2 tech tree, events, calamities |
| [r5b4-game-messages.md](r5b4-game-messages.md) | R5b.4 game messages |
| [r5b4-world-and-units.md](r5b4-world-and-units.md) | R5b.4 world and units |
| [r5b5-scenario-manager-and-triggers.md](r5b5-scenario-manager-and-triggers.md) | R5b.5 scenario manager and triggers |
| [r6-actions.md](r6-actions.md) | R6 game actions |
| [r6-app-and-world.md](r6-app-and-world.md) | R6 app and world (src/Empire Earth/Empire Earth: the application glue and the world services) |
| [r6-civilization-builder.md](r6-civilization-builder.md) | R6 civilization builder |
| [r6-data.md](r6-data.md) | R6 data (the civilization builder lane, widened to the data side) |
| [r6-game-screens-60k-lines-on-the-toolkit.md](r6-game-screens-60k-lines-on-the-toolkit.md) | R6 game screens (≈60k lines on the toolkit) |
| [r6-game-screens-b.md](r6-game-screens-b.md) | R6 game screens B (the host, the dialogs, the UI manager and thread, the last events) |
| [r6-lle-user-interface-toolkit-14-4k.md](r6-lle-user-interface-toolkit-14-4k.md) | R6 LLE User Interface toolkit (14.4k) |
| [r6-scenario-editor-screens.md](r6-scenario-editor-screens.md) | R6 scenario editor screens |
| [r6-won-gui-b.md](r6-won-gui-b.md) | R6 WON, the GUI toolkit's widget core (WONGUI B) |
| [r6-won-leaves-d8.md](r6-won-leaves-d8.md) | R6 WON leaves (D8) |
| [r6-won-the-lobby-screens.md](r6-won-the-lobby-screens.md) | R6 WON, the lobby screens |
| [r6-won-the-rest.md](r6-won-the-rest.md) | R6 WON, the rest |
| [scenario-editor.md](scenario-editor.md) | The scenario editor lane |
| [strings.md](strings.md) | The ported string classes `UString` and `UWideString`, removed |
| [ui-thread.md](ui-thread.md) | The UI thread lane (`User Interface Thread/`, `UI Events/`) |
| [shared-messages.md](shared-messages.md) | Multiplayer dialogue timing, voice lengths, cinematic controls and saved queues |
| [unit-classes.md](unit-classes.md) | The unit classes, data and calamities cluster (`src/Empire Earth/Units/EEUnitClass*.cpp`, Database, Tech Tree, Calamities, Scenario Manager, Map, Random Map) |
| [vendor-audio.md](vendor-audio.md) | Lane: the vendored audio libraries replaced by Rust crates (branch rust-vendor-audio) |
| [vendor-gfx.md](vendor-gfx.md) | Lane: vendored graphics code out (branch rust-vendor-gfx) |
| [world-views.md](world-views.md) | Lane V: the world views (`ee_sim::world`) |
| [world.md](world.md) | The world lane (Physics Thread, Random Map, Campaign, Data Pre-Loading Thread, Player) |
