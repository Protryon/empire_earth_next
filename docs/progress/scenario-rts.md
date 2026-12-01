# The scenario/RTS lane

Owns src/Empire Earth/Scenario Editor, src/Empire Earth/Scenario Manager and src/RTS Engine (the game headers
lane's successor, 2026-11-28). Goal: whole files moved to Rust and deleted.

## Round 1 (branch rust-scen1, 2026-11-28): three editor units, RTSTile, the RTS records' pointer members

Base: rust-headers8 (f7b58b588; origin/rust 73a5c9141 in it). One fork (A, the Scenario Editor's small units),
merged and removed.

### What changed the plan

- **Game core 20 folded the scenario folders** (rust-core20 cfb84c580, pending batch 34): all 16 Scenario Editor
  units are one unit (EEUIFScenarioEditor.cpp), the Scenario Manager's four original units one
  (EEScenarioManager.cpp). Per-file deletion targets there mean nothing after batch 34. A trial merge of rust-core20
  into rust-scen1 met about 85 conflicts (round 8's include trims against the folds) and was aborted. Coordinator's
  decision: rust-scen1 stays on rust-headers8; no more scenario C++ until batch 34 lands; then the scenario work is
  whole classes moved out of the folded units.
- **Batch 34's merge**: drop the EESEEvents, EESEIAExport and EEUIFSEElevation sections from core20's folded
  EEUIFScenarioEditor.cpp and keep fork A's EE_SCREENS_SEFMX_* cases (the coordinator does this).
- RTSMousePointer and RTSMiniMap are LLE/UI 5's (rust-lleui5); RTSUnit is units 17's; RTSWorld's records are game
  core 20's (d06fdbe24): this round left those four alone.

### What moved

- **Fork A** (d4dc58950, 1e0a3c186, 2b84c3b3a): EESEEvents.cpp, EESEIAExport.cpp and EEUIFSEElevation.cpp deleted.
  editor_tabsx.rs' `sex` and `seelx` answer the old statement hosts in Rust (the toolkit through ee_ui::direct, the
  scenario manager's mShowDebugIDs through `ee_sim::scenario::entry::manager_fields()`, the brush group's record,
  the ground and tile picks, the view test, the place combo fill); the text export/import and exit questions'
  answers are question_answers_ffi.rs tables (EE_SCREENS_QA_SEIA, EE_SCREENS_QA_SE_EXIT). What only C++ can do
  (`new`s of C++ actions and controls, the mouse, the font height, the civilization builder) is 15 one-line cases of
  the form's host, EEUIFScenarioEditor.cpp (EE_SCREENS_SEFMX_SEX 6000, _OPEN_CIV_BUILDER 6100, _SEELX 6200).
  FillPlaceComboBox went with them.
- **cpp_shims!'s path form** (ee_base shim.rs): `fn name(args) -> ret = module::name;` (two or more segments) makes
  ShimFfi call that Rust function; the trait and the tests' fake are unchanged. A body's C++ seam can shrink call by
  call without touching the body or its tests.
- **RTSTile.cpp deleted**: rts tile.rs reads the tile's members and its nodes at the world layout's offsets
  (`ee_sim::world::layout`, the same entries the units' TileView reads), the file through ee_base's CppFile (the
  `char*` overloads the original's Load and Save made), the dump through `fputs`. EETile's overrides call tile.rs'
  checksum, load, dump and save directly (gamecpp tile.rs), so the four RTSTile virtuals are pure and EEMap.cpp's
  O::TlRts* cases and four exports are gone; the ctor is inline. Left in C++ (RTSMap.cpp, the unit before it): the
  node's free (EETile::FreeUnitNode, a virtual over the C++ pool) and RemoveAllUnits/RemoveUnit/HasUnit, which
  other lanes' hosts call (EEUnitClass.cpp, EEFOFindNewTargetNearOldTarget.cpp, EEPPatrolGroup.cpp, ~EETile).
- **The RTS records' pointer members**: EeRtsPhysicsFields takes the physics' graphics, thread, four events, timer
  and lock; EeRtsGraphicsFields the graphics' thread, rasterizer, three events, mouse, surfaces, UI manager and lobby
  frame; EeRtsMouseFields the mouse's position, bounds (C++ math values in the record), frame and locks. The pointers
  are typed (rts/mod.rs' opaque `EeCxx*` classes, renamed `class X` in rust/cbindgen.toml), so C++ keeps
  `gPhysics->mThread->Post(...)`. physics.rs, graphics.rs and mouse.rs answer the 31 slot shims on the record
  (`fields` stays the one C++ call per class: the record follows the vtable pointer), the physics' saved state goes
  through CppFile (five FSFile shims gone; ee_rtscpp_write_ulong stays for units.rs).

### Measures

port_metrics f7b58b588 -> 57ead4a67 (the round on rust-headers8, before batch 34):

| part | cpp_lines | cpp_files |
|---|---|---|
| fork A (three editor units) | -145 | -3 |
| RTSTile, RTS records | -99 | -1 |
| **round** | **-244** | **-4** |

code -144, shim -103, logic -41, classes 0, extern_c -2, rust_hdrs 0, unsafe +48 (the record answers' raw
accesses), layout 0; Rust +560.

port_metrics origin/rust (eef5f88a6, batch 34 repaired) -> the merged tip: cpp_lines **-205**, cpp_files **-1**
(core 20 had already folded fork A's three units into EEUIFScenarioEditor.cpp, so they count as lines there), code
-139, shim -100, logic -39, extern_c -2, unsafe +47, Rust +522. No test driver covered these files (0 test lines
deleted). Targets (10 files, -1,500 lines) not met: the scenario folders were core 20's folds and frozen until batch
34.

### Merging batch 34

The merge (4eb55bc71) took core 20's folded EEUIFScenarioEditor.cpp and removed from it the EESEEvents.cpp and
EEUIFSEElevation.cpp sections (fork A's Rust answers them; the form's host keeps fork A's EE_SCREENS_SEFMX_* cases),
the EESELoadThread section's two answer functions (the QA table) and the EESETSEffect section's FillPlaceComboBox;
editor_tabsx.rs keeps fork A's `sex`/`seelx` (origin's `sex_record` went: `sex` reads the scenario manager's record
itself). LLE/UI 5's opaque classes in rts/mod.rs (EeCxxTsThread, EeCxxTsEvent, EeCxxTsSection, EeCxxGeSurface,
EeCxxRtsMouse) replaced this round's duplicates; the round's own (EeCxxRtsGraphics, EeCxxGeRasterizer,
EeCxxUiManager, EeCxxGfxMouseFrame, EeCxxTimeTimer) joined them there, all `#[repr(C)]`. resurrect_check.py: PASS.

### Gates (merged tip 4eb55bc71 + the fall-through fix 90fa98c3f + rustfmt; base origin/rust eef5f88a6)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (EE-AOC 134, EE-SIM 135, test 134 inputs) |
| `rust_build.py header` / `gate` | current (380 headers) / PASS |
| oracle seeds 2-7 vs the shared ref (165cf3ad9) | PASS (on 4eb55bc71; the fix touches scenario statements only) |
| captures oracle, late | PASS (598, 594 digests; on 4eb55bc71) |
| captures scenario, app, units, placement | PASS (113, 38, 505, 4) |
| saveload matrix | PASS |
| sim_editor, sim_editor --civbuilder | PASS (14448, 4062 lines) |
| `scenario_check.py` | 28/28 |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; every driver exit 0 |
| editor tour (fixture_game --exercise editor) | RESULT PASS editor |
| `gates.sh` | GATES PASS on the rerun alone: tour; ai-game time-cap units [5, 33, 32], alive_computers [2, 3], classic_lua x 2; lan-game (host 2776, joiner 2781). The first run's ai-game failed on a blank main-menu capture (the known flake) |

Captures: oracle and late (always); scenario (the Scenario Editor/Manager units and the fall-through fix); app (the
start-up order: the RTS records' members); units and placement (RTS tile/map code). The scenario capture found the
fall-through crash: every scenario game died in ee_scenariocpp_world_atom on origin/rust eef5f88a6 (player/tech 6's
bd2915d33 lost seven `return 0;` lines); fixed in 90fa98c3f, cherry-picked to origin/rust (318d77d04).

### Left

- After batch 34: the scenario work as whole classes inside the folded units (EESEUnit, EESELoadThread,
  EEUIFSEBrushGroup, the trigger screens; EESMObject's, EEScenarioManager's records), each class's code moved to
  Rust and removed from the folded file. Fork A's notes: EEUIFSETRBPaintType's epoch-name UWideStrings and sprintf,
  EEUIFSEMap's and EEUIFSEUpgradePanel's `new`s of C++ toolkit classes (wait for Rust constructors from LLE/UI),
  EESETSTrigger/EESETSArea need the trigger and wrapper records reachable from Rust.
- RTSPhysics.cpp: its residue is the URandom, the server-message deque, the six virtuals (EEPhysics' Tick is
  harness-hooked), two dynamic_casts and the communications' calls; RTSGraphics.cpp: the render objects' vector and
  virtuals, the rasterizer's and surfaces' calls (LLE classes), the lobby; RTSMouse.cpp: the frame's surface table
  and the texture files (LLE/UI 5 edits it). A `record_head!` for the three classes (an ee_game heads list and its
  start-up check) would retire the three `fields` shims.
- RTSMap.cpp: the map's mL1955EC, mTiles and its lock are not in EeUnitsRtsMapFields (units' record); the mesh, the
  colour vectors and the tile factory virtuals are C++.
- Phase 1 for the RTS records (census): the host cases and bridges reading EeRtsMouseFields, EeRtsGraphicsFields and
  EeRtsPhysicsFields (gMouse->mPointer, gGraphics->mIsPaused, gPhysics->mTimerRunning ...) sit in game core's, UI's
  and the screens' files; Rust needs the globals' records (one accessor each) before they go.

## Round 2 (branch rust-scen2, 2026-11-29): the EEEvent and EEUIFSETRBPaintType sections

Base: rust-scen1 (3e0388448), origin/rust merged twice (62663d1c8, 438017f15; resurrect_check PASS on both). One fork
(A, the Scenario Manager), merged and removed.

### What moved

- **Fork A: the Scenario Manager's EEEvent section deleted** (64559ce66, 8c3937e69). `ee_scenariocpp_event` (47
  cases), the pathfinding functor, `gEventsEnabled` (a Rust static under the C++ symbol) and `EEButtonObject::Get`
  (inline in its header) are gone; ee_sim scenario event_native.rs answers every op from the Rust records and
  exports. The six `EEPlayer::SetClass*` setters went with their only caller (player/tech's files); the upgrade's
  C++-only members (media slot, CopyUpgradeLevels, SetName) are one C function, `ee_units_upgrade_call`, in
  EEUnitClass.cpp (units' file). The tables' Open and GetLength stay FSFileSpec virtuals
  (`ee_screenscpp_civl_open`/`_length`): the tables are memory files.
- **The EEUIFSETRBPaintType section deleted** (2fac1fe1e): editor_tabsx.rs `seex` answers every EE_SCREENS_SEEX_*
  op in Rust. The event and action shells are made by three new makers in EESEARust.cpp (`ee_screenscpp_see_wrap`,
  `_see_of`, `_sea_new`), the reference and the post go through the UI's exports, the slider's text is printed by
  `c_float_text` (the CRT's %f/%e/%g, tested), the epoch titles' combo box is filled through the toolkit's Rust list
  (`combo_append_lines`: AppendStringArray over `EeUWideStringObj` handles). FillScenarioComboBox and
  FillAreaObjectComboBox went with their last caller.

### What blocks the rest (the next round's first step)

Every other section of the two folds reads or grows a C++ container of the scenario classes: the manager's
vectors of triggers, conditions, effects, objects and areas (the list context's pushes into a
`std::vector<UWideString>` for every names op of the trigger tab), `EESMObject::mUnits`, `EESMTrigger::mConditions`
and `mEffects`, the effect's `mObjects`, and the classes' UWideString members. Answering their hosts' cases in Rust
only moves them while those containers are C++. So the next step is the coordinator's class family: EEScenarioManager
and the EESM* classes as records with Rust-owned lists (a Vec of record pointers per list, the names as Rust text),
then the trigger tab family's hosts (setsx/sets, setrx, searx, seinx, seobx, seetx/seet/sect), EEScenarioCapture.cpp
and EEScenarioHost.cpp go in whole. The shells (`new EEUIShell*`, 25 in the editor) want one generic maker
(`ee_screenscpp_shell_new` over `EeUiTableMake`, EEUserInterface.cpp) first. RTSPhysics/RTSMouse/RTSGraphics/RTSMap:
untouched this round (the pair folds RTSPhysics->EEPhysics etc. are the family plan's).

### Measures

port_metrics origin/rust (438017f15) -> the round's tip: cpp_lines **-184**, cpp_files 0 (two fold sections:
EEEvent -125 by fork A, EEUIFSETRBPaintType and the two fill shims -59), code -127, shim -102, logic -25, classes -1,
extern_c -1, rust_hdrs 0, unsafe +13, layout +1, Rust +679. Test lines deleted: 0 (no C++ driver covered either
section). Targets (-1,500 lines, six sections) not met: the containers above.

### Gates (tip 86af5ce3f + 6264db8fc, a test-cfg/rustfmt change only; base origin/rust 438017f15)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (119 inputs each) |
| `rust_build.py header` / `gate` | current (380) / PASS (on 6264db8fc; the first run failed clippy on the makers' cfg) |
| oracle seeds 2-7 vs the shared ref | PASS |
| captures oracle, late, scenario, app | PASS (598, 594, 113, 38 digests) |
| saveload matrix | PASS |
| sim_editor, --civbuilder | PASS (14448, 4062 lines) |
| `scenario_check.py` | 27/28 under load (the corrupt case timed out waiting for form 4); the case alone PASS 1/1; full rerun: 28/28 PASS |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; 185 drivers, every one exit 0 (build/scen2/wontest.log) |
| editor tour | RESULT PASS editor |
| `gates.sh` | GATES PASS: tour; ai-game time-cap units [5, 34, 33], alive_computers [2, 3], classic_lua x 2; lan-game (host 3185, joiner 3176) |

Captures: oracle and late (always), scenario (the Scenario Manager's events, the editor's events), app (the editor
events' shells made at the editor's start).

## Round 3 (branch rust-scen3, 2026-11-29): the class families (the EESM* classes, the engine pairs)

Base: rust-scen2 (717dfb2c3), origin/rust merged twice (4b8d3fef7 in b72b10479, c1490ead0: game core 22;
resurrect_check PASS on both). Two forks (B: three engine pairs; C: RTSMap), one at a time, merged and removed.

### Families

| Family | Result | C++ lines |
|---|---|---|
| EESMObject, EESMTrigger, EESMArea, EESMCondition, EESMEffect, EESMDialogMessage | devirtualized (no vtable; each record is its class's first base) | -12 |
| EEScenarioManager's element lists | the six `std::vector`s Rust-owned (`EeScenarioLists`) | -53 |
| EEScenarioHost.cpp, EEScenarioCapture.cpp (+ their headers) | folded into EEScenarioManager.cpp (files deleted) | -103 |
| RTSPhysics -> EEPhysics, RTSWorld -> EEWorld, RTSMouse -> EEMouse (fork B) | folded: no virtuals; RTSPhysics.cpp, RTSWorld.cpp, RTSMouse.cpp, ee/RTSMouse.h deleted | -175 |
| RTSMap -> EEMap (fork C) | folded: FSPersistent's vtable only; RTSMap.cpp and ee/RTSWorld.h deleted | -111 |

### What moved

- **The EESM* classes devirtualized** (aab0193d8): none of their virtuals (Load, Save, ReplaceUnit, ExpandTokens,
  the dtors) was overridden or called through a base. Without the vtable each Rust record is at the object's own
  address, so the entry, list and effect-copy hosts' `*_FIELDS` operations are answered in Rust (entry.rs `en`,
  `list_op`; effect_copy.rs `cpp`). No head existed for these classes; the UI's EE_REC table follows by itself.
- **The manager's element lists Rust-owned** (358cd8de1): `EeScenarioManagerFields::mLists` points to
  `EeScenarioLists` (manager.rs: six `Vec<usize>` of the elements' addresses, made by the constructor, freed by
  the destructor; `ee_scenario_lists_new/_free/_len/_at/_push/_clear`). Rust answers the lists' own operations of
  the list host (count, at, set, insert, erase, push), the round host (the triggers' evaluation, the effects' and
  pending effects' runs, the object count and ReplaceUnit), the stream (an element kept, a list's count), the
  entry host (the areas, the pending clear) and the capture (EE_SCENARIO_CAP_TRIGGERS .. _PENDING_AT). C++ keeps
  the typed new/delete/Load/Save/Copy of the elements and two getters, `GetCount` and `GetEntry` (the old
  `GetTrigger` etc. over them). The sim editor's digest (`sm_list`) and the campaign's sound list read the lists in
  Rust (`entry::manager_list`); twelve sim-editor ops and two campaign ops went.
- **EEScenarioHost.cpp and EEScenarioCapture.cpp** (5f38acda4) are sections of EEScenarioManager.cpp; the host
  contexts of ee/EEScenarioHost.h moved in with them, and the cross-unit declarations and the empty
  ee/EEScenarioCapture.h went.
- **Fork B** (5ed6830d5, a6b9ecc81, f9c896219; build/scen3/FORK_B_REPORT.md): `EEPhysics : EeRtsPhysicsFields,
  EeUnitsPhysicsSaved`, `EEWorld : EeRtsWorldFields, EeWorldFields`, `EEMouse : EeRtsMouseFields`, each with no
  vtable; EEPhysics::Tick stays out of line (the test profile hooks it by its declaration in build.py
  HARNESS_HOOKS). The pass-through shims went (physics.rs and world.rs call the Rust bodies directly); the shims
  C++ still needs moved to EEPhysics.cpp, Empire Earth.cpp and EEGraphics.cpp.
- **Fork C** (cd6ef8792, 488820834; build/scen3/FORK_C_REPORT.md): `EEMap : FSPersistent, EeUnitsRtsMapFields,
  EeUnitsMapFields`; the five pure slots are plain members or Rust calls; heads.rs `MapHead for "EEMap"` replaces
  RtsMapHead (`EeWorldLayout::map_fields` dropped); RTSMap.cpp's C++ is EEMap.cpp's last section.
  ee/RTSWorld.h's 35 includers already included ee/EEWorld.h.

### Merging origin/rust c1490ead0 (game core 22)

Game core 22 deleted EESim.cpp, EESimEditor.cpp, EEAIContinentSave.cpp, EECPPlacement.cpp, EECPResourceCenter.cpp,
EETown.cpp and EEAEManager.cpp (folded elsewhere): the deletions were taken and this round's edits to them
re-applied where their code went (EETestFixture.cpp: the twelve list ops, `RTSMap::GetTile`). records.rs,
heads.rs, EEGameOps.cpp, EEComplexDoppelganger.cpp and EEGroup.cpp came back as whole-file conflicts because
origin turned them to CRLF; merged with `git merge-file` on LF copies, written in origin's endings. heads.rs and
EEWorldLayout.cpp: player/tech 8's EEPlayer heads with fork C's MapHead.

### Measures

port_metrics origin/rust (c1490ead0) -> the round's tip: cpp_lines **-447**, cpp_files **-6** (RTSPhysics.cpp,
RTSWorld.cpp, RTSMouse.cpp, RTSMap.cpp, EEScenarioHost.cpp, EEScenarioCapture.cpp; headers ee/RTSMouse.h,
ee/RTSWorld.h, ee/EEScenarioHost.h, ee/EEScenarioCapture.h), code -212, shim -164, logic -48, classes -4,
extern_c +8, rust_hdrs 0, unsafe +32, layout 0, Rust +379. Test lines deleted: 0 (no C++ driver covered these).
Targets: EESM* devirtualized (met), the two scenario units deleted (met, by folding), engine pairs (four folded:
met); -1,500 lines not met.

### Gates (merged tip a40b33f3d; base origin/rust c1490ead0)

| Gate | Result |
|---|---|
| `build.py -j 10 --sim`, `--test-profile windowed-software` | 0 unresolved, 0 duplicates (92 inputs each) |
| `rust_build.py header` / `gate` | current (385) / PASS |
| oracle seeds 2-7 vs the shared ref | PASS |
| captures oracle, late, scenario, app, units | PASS (598, 594, 113, 38, 505 digests) |
| saveload matrix | PASS |
| sim_editor, --civbuilder | PASS (14448, 4062 lines) |
| `scenario_check.py` | 28/28 |
| `won_host_coverage.py`, `xbuild.py wontest` | PASS; 185 drivers, every one exit 0 |
| editor tour | RESULT PASS editor |
| `gates.sh` | GATES PASS: tour; ai-game time-cap units [5, 33, 33], alive_computers [2, 3], classic_lua x 2; lan-game (host 2979, joiner 2979) |

Captures: oracle and late (always), scenario (the scenario family), app (the start-up order: the folded
constructors), units (the map and tile code of the RTSMap fold). Fork B and C ran oracle, app (and C units and the
saveload matrix) on their own commits.

### Left

- The elements' own containers: EESMObject::mUnits, EESMEffect::mObjects, EESMArea::mTiles, EESMTrigger's
  wrapper vectors, the manager's mMessages/mImportErrors/mUnitClassMedia, and the classes' UWideString members
  (Rust reads them through the EN_*_STRING ops). With no vtable the class layout is the record then the members, so a
  Rust head per class (record + `EeUWideStringObj` handles + list handles) would let Rust read them directly; then
  new/delete in Rust and the C++ classes become records.
- The trigger-tab hosts (setsx/sets, setrx, searx, seinx, seobx, seetx/seet/sect): wait for the toolkit's Rust
  constructors and the generic shell maker (`ee_screenscpp_shell_new`, not started).
- RTSTile -> EETile (the last engine pair of this lane); the MapCpp shims (members not yet in records).

## Round 4 (branch rust-scen4, 2026-11-30): RTSTile folded, the six EESM* classes Rust records, EEMap and EEScenarioManager without vtables

Base: rust-scen3 (ad2039bf6); origin/rust merged four times (ac6947fe2, f6d283f42: units 19, e4fa5c071: player/tech
9, 445548351: WON lobby/net 45; resurrect_check PASS on each). Four forks, one at a time, merged and removed: A (the
tile, the map), B (four EESM* classes), C (EESMEffect, EESMTrigger, the manager's containers), D (the editor's host
cases over the records). Their reports: build/scen4/FORK_{A,B,C,D}_REPORT.md.

### Families

| Family | Result | C++ lines |
|---|---|---|
| RTSTile -> EETile, RTSTUnitList -> EETUnitList (fork A) | folded: one EETile, one plain node struct, no virtuals | in -114 (fork A) |
| EEMap's FSPersistent base (fork A) | devirtualized: every caller holds an EEMap* (EEPTPRestorable<EEMap>, EEWorld, EEGameState) | in -114 |
| the MapCpp shims (fork A) | deleted: the map's pointers are the record EeMapObjects; the vertex colour queue (never filled) deleted | in -114 |
| EESMCondition, EESMArea, EESMObject, EESMDialogMessage (fork B) | deleted: Rust records with their C++ names (elements.rs) | -301 |
| EESMEffect, EESMTrigger, the manager's mUnitClassMedia/mImportErrors/strings (fork C) | deleted / Rust-owned (EeScenarioManagerData) | -324 |
| EEScenarioManager | devirtualized: FSPersistent base and own virtuals dropped (called only by type) | -1 |
| RTSDummyHeader -> RTSDummyUnit | folded: one plain struct | -6 |
| RTSRegionTable (ee/RTSRegionTable.h) | deleted: no instantiation left | -35 |
| the editor's host cases over the records (fork D) | deleted: answered in the Rust adapters before the C++ call | -234 |

### What moved

- **The scenario elements** (rust/crates/ee_sim/src/scenario/elements.rs): each is a `#[repr(C)]` record named as the
  C++ class (`EESMCondition` ... `EESMTrigger`), `mFields` (the old numbers base) first so every `*Fields` cast of an
  element stays valid, the strings as `EeUWideStringObj` (`UWideString` in records.h), the lists Rust-owned arrays
  (unit_arrays.rs's pattern; the trigger's entries boxed so the editor's held entry keeps its address). Rust makes,
  copies, loads, saves and frees them; the EN_*_STRING / EN_UNITS_* / EN_TILES_* ops, the EESMListIO / EESMListEdit /
  EESMDeleteAll templates, ee_scenariocpp_effect and ee_scenariocpp_trigger went. The manager's dialog messages
  (`EeScenarioMessages`) and `mData` (`EeScenarioManagerData`: the export and chat strings as C++ members, the media
  and import-error lists Rust arrays) are records in the manager; the UI posts a Rust clone of a message.
- **The map** (fork A): `EeMapObjects` (the lock, mL1955EC, mTiles with its length, the unit regions, the tile
  array, the visibility words) is EEMap's last record base; Rust writes it directly and calls the mesh's Rust object.
  `gMapTileSize` is `rts::map::tile_size()`.
- **The editor** (fork D): seetx, seobx, setrx, searx, seet, sefmx, seltx, sepx, setnx, seunx cases and the fixture's
  scenario cases that only touched a record are answered in their Rust adapters (the composers and their mocked-op
  goldens unchanged).

### Measures

port_metrics origin/rust (445548351) -> the round's tip: cpp_lines **-1,015**, cpp_files 0, code -668, shim -530,
logic -138, classes -11, extern_c +3, rust_hdrs 0, unsafe +123, layout +2, Rust +1,943. Census (vtable_census.py):
classes 635 -> 623, polymorphic 288 -> 279; gone: EEMap, EEScenarioManager, EETile, RTSTile, EETUnitList,
RTSTUnitList, RTSDummyHeader, RTSDummyUnit, RTSRegionTable (plus the six non-polymorphic EESM* classes and
RTSMapVertexColors). Test lines deleted: 0. Targets: RTSTile folded (met); six of six EESM* deleted (met, four
asked); -1,500 lines not met (-1,015).

### Left

- The editor cases that need C++ containers first (the name lists passed to AppendStringArray, the std::sort'ed tech
  and unit-type vectors, sSepxIDs, the seinx media strings, seltx NAME_CHANGED/SET_EXPORT_NAME, sefmx SM_SAVE/LOAD,
  sepx OPTIONS_COLOR/CPU, SET_LOS); EESMMediaStrings as a record.
- EEMap's mTerrainMesh, mColoredRectangles, mU1955DC and mEffectRegions (an ee_render type) stay C++.
- The trigger-tab hosts and `ee_screenscpp_shell_new` (family 4): not started.
- The mock-only op constants (ROUND_EFFECT_NEW/COPY, WK_EFFECT_*, ...) in include/rust.
