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

## Round 5 (branch rust-scen5, 2026-11-30..12-01): the editor's containers and shells, the trigger-tab hosts, EEMap's members, RTSMiniMap folded

Base: rust-scen4 (74e029bc2) with origin/rust 48686e851 merged (5dac23319); origin/rust merged three more times
(aac337ec8: 5037b4b1d, scenario/RTS 4 and units 20; b6c863875: 74b4a2766, the main merge; 007b497b3: 172fac7e2,
player/tech 10; 061f9224a: 762d0e099, player/tech 11; 02cf5e427: 249e16b79, game core 25; 200c30f7c: 57c1cc8c0, the second main merge with the issue #8 round 2
fixes; f050415f7: 191a299a7, LLE/UI 11 and determinism 1; e2b468333: network plumbing 1; 993d79ab5: 512cb0647, game core 26 and dependencies 2; 17b99b4cd: 2f4838e3d, WON 53 and
player/tech 12; a86c30b83: 3810adf0a, LLE/UI 12 and PR #10; resurrect_check PASS on each). LLE/UI 12 folded the RTSMiniMap
pair too; the merge kept this round's EEMiniMap.h (every member in EeRtsMiniMapFields, no vtable). Game core 26
moved gDefaultTerrain and gFirstCliffTerrain to globals.rs as this round did (one copy kept). Two fixes after the forks: c3b6a71db (the effect run's RUN_OBJECT, below) and ca3d8074b (LLE/UI 11 deleted
`ee_screenscpp_see_of`, which the trigger tab's Rust called: it reads the EESEERust's event from the UIEvent record now). Seven forks in two waves, merged --no-ff and removed; their reports are
build/scen5/FORK_{A..G}_REPORT.md.

### Families and items

| Item / family | Result | C++ lines (fork) |
|---|---|---|
| EESMMediaStrings (A) | a Rust record (rust/sim/records.h); include/ee/EESMMediaStrings.h deleted; GetSection is `ee_scenario_media_section`, Load/Save `ee_scenario_en_media_io` | in -138 |
| the editor's containers (A) | sSepxIDs and the four sepx tech lists, seinx's kept text/name/export file Rust-owned; seltx NAME_CHANGED/SET_EXPORT_NAME, sefmx SM_SAVE/SM_LOAD, sepx OPTIONS_COLOR/CPU, SET_LOS answered in Rust; EESEInstructionsHost deleted | in -138 |
| the mock-only op constants (A) | ten Rust-only constants (ROUND_EFFECT_NEW/COPY, WK_EFFECT_*, ROUND_CLEAR_CHAT, ROUND_MEDIA_*, TEXT_OP_CLEAR_ERRORS) no longer exported (scenario.h -27 lines) | 0 |
| the name lists (C) | Rust-owned (`EeScenarioNames`), LIST_OP_OUT_NAME in Rust; AppendStringArray via `combo_append_lines` / `list_append_lines` | in -214 |
| the trigger-tab hosts (C, D) | setrx, searx, sets (C) and setsx (D) deleted whole; seetx, seobx, SeetOp partly in Rust (editor_hosts.rs) | -214, in -175 |
| `ee_screenscpp_shell_new` (D) | one control maker over `EeUiTableMake`; the editor's shells and toolkit controls made in Rust (editor_shells.rs) | in -175 |
| sefmx / seunx / the others (F) | 70 sefmx and 60 seunx statements, SeetOp, seetx, setnx, sempx, sepx easy cases in Rust (editor_sefmx_direct.rs) | -302 |
| RTSMiniMap -> EEMiniMap (B) | folded, no vtable; EEMiniMap's members joined EeRtsMiniMapFields, the object is that record | -128 |
| GETerrainMesh (B) | devirtualized (destructor only): one pointer to the Rust mesh | in -111 |
| EEMap's members (B) | mTerrainMesh a pointer in EeMapObjects (EEMap makes and frees it); mColoredRectangles and mU1955DC Rust arrays; mEffectRegions an opaque `void*` handle in the sim record (no render-side map record exists, ee_game makes and frees it, ee_sim cannot name the ee_render type) | -111, -22 |
| EEMap (G) | mRandom deleted (seeded, never drawn, saved or checksummed; the clock read kept); ten one-line shims deleted; FogSeen/ExploreUnseen/PrepareSave one Rust export; EEMapRaiseOps and the terrain edits in Rust | -146 |
| the scenario manager's hosts (E, G) | ~150 cases on records and exports in Rust (scenario/host_native.rs); the run's group, units, calamity, tile, node and the timed queue in records; EESMObjectRead, EESMManagerIO deleted; kill cases through the `player_kill_unit` hook | -207, -38 |
| the effect run's RUN_OBJECT (lead, c3b6a71db) | fork E answered it in host_native.rs, but entry.rs's `run_op` (Create Units' own run) called the C++ host, which no longer had it: no Create Units effect made anything. The scenario capture alone caught it (seeds 2-7); bisected to E's first commit; run_op now asks host_native first | 0 |
| EESEARust.cpp (G) | 78 host cases in Rust (editor_seax_native.rs); gDefaultTerrain/gFirstCliffTerrain Rust globals | -124 |

### Measures

port_metrics origin/rust (3810adf0a) -> de8eea0f7: cpp_lines **-1,549**, cpp_files 0, code -1,304, shim -1,051,
logic **-253**, classes -9, extern_c +18, rust_hdrs 0, unsafe +170, layout -8, Rust +4,257 (-1,567 against 191a299a7;
game core 26 and LLE/UI 12 deleted some of the same lines) (against 172fac7e2
before the last two merges: -1,603, logic -258; game core 25 deleted some of the same EEMap shims). Census
(vtable_census.py) on the base 5dac23319 -> the tip: classes 606 -> 567, polymorphic 250 -> 204 (all lanes); this
lane's gone: RTSMiniMap, EEMiniMap, GETerrainMesh (plus the non-polymorphic EEMapRaiseOps, EESEInstructionsHost,
EESMMediaStrings as a C++ class, RTSColoredRectangle, RTSMapTileRun, EEMapSaveContext). Test lines deleted: 0.
Targets: -1,500 lines (met), logic <= 0 (met), EESMMediaStrings.h deleted (met), RTSMiniMap off the census (met), six
of six editor case groups' containers answered except the name lists' AppendStringArray constructors and the
std::sort'ed vectors (5 of 6 groups).

### Left

- The std::sort'ed vectors (sSeetTechs, sSeobTypes, sSetnxTerrains): MSVC's std::sort is an introsort above 32
  elements, so tied names come out in the partition's order; either prove no ties or port the sort with a golden.
- seinx (17 statements: FSPath objects, the file combo), sepx's diplomacy bitmaps and civilization files, sefmx's
  ~75 class constructors and its key table, seunx's action and selection makers, seobx's makers.
- The scenario manager's mData/mMessages/media members (the record's Copy/PartialEq derive), sSMEHerds, sWZTiles and
  the run's other vectors (C++ callees take them).
- EEMap.h's GetTileAtLocation and GetGroundPoint (many callers), EETile::RemoveUnit/HasUnit, the EECore9OpB2 cases
  on the terrain tables, doppelganger vectors and mini-map surfaces (other lanes' classes).

### Checks

On 02cf5e427 (build/scen5/check.log), on the merge 200c30f7c (check2.log: builds, rust gate, oracle, the
oracle/scenario/units captures, sim_editor, scenario_check, won_host_coverage, wontest, the editor tour, gates.sh) and on
ca3d8074b after the LLE/UI 11 merge (check3.log: the same with the oracle/scenario captures), then on each later merge
(check4..7.log; the last, a86c30b83: builds, oracle, the oracle/scenario/app captures, sim_editor, scenario_check,
won_host_coverage, rust gate, wontest, the editor tour, gates.sh):

| Check | Result |
|---|---|
| build.py --sim, --test-profile windowed-software | 0 unresolved, 0 duplicates (every tip) |
| rust_build.py header / gate | current / PASS (a86c30b83's gate failed one test, the globals names count after both sides added globals; de8eea0f7 fixes it, PASS) |
| resurrect_check | PASS on every merge |
| oracle seeds 2-7 | PASS (every tip) |
| captures | oracle, late, scenario, units, app, calamity PASS on 02cf5e427; oracle, scenario, units PASS on 200c30f7c; oracle, scenario PASS on ca3d8074b; oracle, late, scenario, units on 993d79ab5; oracle, scenario on 17b99b4cd; oracle, scenario, app on a86c30b83 |
| saveload matrix | saveload expect: PASS (02cf5e427, 993d79ab5, 17b99b4cd) |
| sim_editor, --civbuilder | PASS (14448 / 4062 lines, every tip) |
| scenario_check | 28/28 on 02cf5e427; on 200c30f7c 26/28 under load (two AOC Asian scenarios timed out waiting for the lobby form), 28/28 alone; 28/28 on ca3d8074b |
| won_host_coverage | PASS |
| wontest | base: run 1 won_persistobj_test failed, run 2 (idle) all pass; 02cf5e427 184 drivers exit 0; 200c30f7c won_persistobj_test killed at 1200 s under load, passes alone (4000 sequences, 0 mismatches); ca3d8074b exit 0; from 993d79ab5 on: won_regkey_test and won_regauth_test fail with origin/rust's dependencies 2 (the config writer's new `%YAML 1.2` / `---` header, ee_base yaml.rs dac95ed12; their goldens lack it; no file of this round in those paths), the other 181 pass |
| editor tour | RESULT PASS editor (EDITOR TEST PASS, sky holes 0), every tip but 993d79ab5's first run (it timed out at the main menu right after the harness rebuilt the open tree for dependencies 2's converters; passed on the next tips) |
| gates.sh | GATES PASS on every tip (tour, AI game [5, 33, 32] / [5, 36, 37] / [5, 32, 32], LAN game) |

## Round 6 (branch rust-scen6, 2026-12-02..03): the editor's makers, texts and files in Rust; closed early

Base: rust-scen5 (6a3562014). Two forks, merged --no-ff and removed (their reports are build/scen6/FORK_A_REPORT.md
and FORK_B_REPORT.md): 008c7e84e (fork A, 3dd22e313) and 54d79130f (fork B, c585cd6f7). origin/rust merged once
(576468316: b198438c3, units round 21; resurrect_check PASS). The round was closed on the owner's word after the
two forks' first pass: fork C (the scenario manager's data, EEMap.h's shims) was not started, and no second pass ran.
The checked tip contains origin/rust b198438c3 and nothing later (WON 54, 8c0b876e3, is not merged: the coordinator's
integration pass merges the remaining rounds).

### What moved

| Item | Result | C++ lines (fork) |
|---|---|---|
| seunx, seobx, sepx makers and statements (A) | answered in the new editor_seunx_direct.rs; the click and the lasso through the new C++ export `ee_screenscpp_ga_new(kind)` (`new EEARust(kind)`, EESEARust.cpp), the EESEARust actions through `ee_screenscpp_sea_new`; the diplomacy bitmaps (`sSeplDiplomacy`) and civilization files (`sSepxFiles`) Rust-owned thread_locals; `gSECivilizationExtension` deleted | in -193 |
| seltx (A) | the load thread's world, player and UI statements in editor_selt_ffi.rs `world()` (posts, locks, player media, pending units, terrain mesh, flush, text export and import, groups); SPEC_NEW, SPEC_VOLUME, SPEC_DIRECTORY through gamecpp's FileSpec ops | in -193 |
| sepx unit limits, seetx CLASS_COUNT (A) | `option_rules`/`rule_long`; `ClassView::count` | in -193 |
| sefmx (B) | the poll Rust-owned; textures, bitmaps, screens, actions, the tab group maker, the stretch, panel tiles, dirty rectangle, mouse bounds and cargo statements in editor_sefmx_direct.rs; the key table (`sSefmKeys`) and sSefxKey/sSefxUnit/sSefxTurn in Rust; the trigger-save files and the text file; the `Statement` member gone (plain `ee_screenscpp_sefmx`); SetGameView (unused) deleted | in -262 |
| the brush group (B) | Rust-owned: EEUIFSEBrushGroup.h's constructor, destructor and SetIsHighlightShown deleted | in -262 |
| sempx, seupx, setnx (B) | sempx's terrains, generators, elevation path, blank and random map, URandomIntegers Rust-owned; seupx's status box and layout; setnx's terrain reads, colour range, bitmap and texture statements | in -262 |
| the hosts' texts (B) | gSefxText and sSetnxText Rust-owned (strings, button and music texts, map size names, the radios through the shell maker, the upgrade panel labels through the table maker); `ee_screens_sefx_text` for ASK_EXIT | in -262 |
| the three sorted lists (item 4) | **stay in C++**: every one has tied keys on the real data (below) | 0 |

**The sorted lists have ties.** `sSeobTypes` (the editor's unit types by name): 11 names tie in English, e.g. "Stone
Mine" x7, "Gold Mine" x6, "Gate" x7, "Carbon Deposit" x12. `sSeetTechs` (techs by name): ties too, by a rougher check. `sSetnxTerrains`
(terrain names, compared without case): no tie in English, ties in German ("steinbelag - kopfsteinpflaster"),
Italian ("erba - alta") and Polish ("moczary", "trawa - wysoka"); build/scen6/terrain_ties.txt. MSVC's `std::sort`
is not stable above 32 elements, so the order of tied names is the partition's; the sorts stay in C++ until a
re-baseline window, or until MSVC's algorithm is ported with a golden over the real lists.

**Merging the forks.** Both forks added the same export `ee_screenscpp_ga_new`; EESEARust.cpp's copy stays,
EEUIFScenarioEditor.cpp's went (the two Rust declarations are identical). After fork B's merge clippy failed on
`Rast::is_screen_activated` (used only by code not built for the tests): `cfg_attr(test, allow(dead_code))`
(f1b67a058). **Merging units 21:** it rewrote the seunx gate cases
(`EEClearGateHighlights`, `EEFindGateWall` -> `ee_units_ucb_gate`) that fork A had already answered in Rust with the
same call; the cases stay deleted.

### Measures

port_metrics origin/rust (b198438c3) -> 576468316: cpp_lines **-457**, cpp_files 0, code -423, shim -392, logic
**-31**, classes 0, extern_c +1, rust_hdrs 0, unsafe +72, layout 0, Rust +1,349. EEUIFScenarioEditor.cpp 1,421 ->
972 lines. Test lines deleted: 0. Targets: -1,500 lines (**not met**: the round was closed after the first pass),
logic <= 0 (met), the makers of seunx, seobx and sefmx answered in Rust (partly: what is left is below), EEMap.h's
shims gone (not started).

### Behaviour changes

None intended, none seen by the checks. Two edges:
- `editor_direct::semp` called the C++ statement host (`ee_screenscpp_sempx`) directly, so the sempx statements
  fork B answered in Rust were never asked (sim_editor crashed on the first try). It now goes through
  `tabsx::sempx`: Rust's answers first, then the C++ host. No change in what the editor does.
- The world lock and unlock statements of the load thread (`sim_host::world_lock`) do nothing on a world with no
  lock; the C++ dereferenced the null lock. The editor never runs them without a world.

### Edits outside the lane

- rust/crates/ee_game/src/gamecpp/rast.rs: `Rast::is_screen_activated` added.
- rust/crates/ee_game/src/screens/input_direct.rs: `key()` pub(crate), `mouse_left_just_double_pressed` added.
- rust/crates/ee_game/src/screens/obj_direct.rs: `texture_size` pub(crate).

### Left

- **Not started (the brief's items 2, 3, 5):** the scenario manager's `mData`, `mMessages` and the run's vectors;
  EEMap.h's `GetTileAtLocation` and `GetGroundPoint`, `EETile::RemoveUnit` / `HasUnit`; `mEffectRegions`.
- **seunx:** SELECT_UNITS and COMMAND_UNITS (C++ constructors), MOUSE_TILE, the TILES and PREVIEW_WALL statements
  (a std::vector), the PANEL_* statements, GATE_FIELDS/WALL_FIELDS, POST_402, GATE_WALL_OF_UNIT, GATE_UPDATE and
  WALL_UPDATE.
- **seobx:** NEW_SELECT, the UNIT_SET statements, the TYPES list (tied sort).
- **sepx:** the events, colours, POST_40x, TT_LAND_BUILDING, CIV_NAME_ID and CIV_FILE, APPLY_CIV, the SETS statements.
- **seinx:** sSeinDirectories (needs a Rust accessor for gStartupDirectory).
- **seltx:** the load thread's members (a record), the spec's FOpen/Close/feof/fgets/SetFile, the terrain table
  statements, messages and questions, GHOST, SET_CLASS_MEDIA, CLASS_LAND_BUILDING.
- **seetx / SeetOp:** fonts, sprintf formats, the calamity, graphic and behaviour lookups, sSeetTechs (tied sort).
- **sefmx:** UIFullBackground, EEUIMiniMap, COMBO_SELECTED_BG, CIVILIZATION_POINTS, EESEUnit and EESELoadThread
  new/delete, EESEAQuickSaveLoad, SCROLL_EDGES, ASK_EXIT, the slider change, OPEN_CIV_BUILDER.
- **sempx:** NEW_FILE_COMBO, PROCESS_SELECTION. **seupx:** the portrait, bar and attribute makers, FILL.
- **setnx:** the sort and its vectors (sSetnxTerrains, sSetnxLines, sSetnxColors), the list boxes' C++ members,
  GELine/GERhombus, POST_408/409, the paints and previews.
- `ee_screenscpp_shell_new`.

### Checks

Fork A's merge (008c7e84e) and fork B's (54d79130f): header current, both builds 0/0, sim_editor both modes PASS,
resurrect_check PASS; the rust gate PASS on A's merge, clippy's dead-code error on B's (fixed in the next commit).
On the merged tip 576468316 (build/scen6/check.log):

| Check | Result |
|---|---|
| build.py --sim, --test-profile windowed-software | 0 unresolved, 0 duplicates (EE-AOC, EE-SIM, the test EE-AOC); no `unreachable_patterns` warning |
| rust_build.py header / gate | 389 headers current / `rust gate: PASS` |
| resurrect_check | PASS (all three merges) |
| oracle seeds 2-7 | `oracle: PASS`, every seed identical |
| captures | oracle PASS (598 digests), late PASS (594), scenario PASS (113), app PASS (38), units PASS (505) |
| saveload matrix | `saveload expect: PASS` |
| sim_editor, --civbuilder | PASS (14448 / 4062 lines) |
| scenario_check | `SCENARIO CHECK PASS: 28/28` |
| won_host_coverage | PASS |
| wontest | 183 drivers run; 2 failed: won_regkey_test, won_regauth_test (the known `%YAML 1.2` header failures on origin/rust b198438c3, the WON lane's) |
| editor tour | `RESULT PASS editor` |
| gates.sh | `GATES PASS`: tour PASS; ai-game time-cap, units [5, 34, 35], alive_computers [2, 3], engines classic_lua x2; lan-game PASS (PT 2744 both) |
