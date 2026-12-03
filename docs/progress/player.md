# The player and tech tree lane

The lane's state: ee/EEPlayer.h (the player, the RTS player, the event list, the statistics, the groups' C++ names
and the tech tree classes), src/Empire Earth/Player, the tech tree (ee/EETech*, src/Empire Earth/Tech Tree), the
civilization builder (ee/EECiv*, src/Empire Earth/Civilization Builder) and the CP headers (ee/EECP*). Each round
rewrites this file to the current state; the rounds' stories go in PORT_LEARNINGS.md ("The player/tech lane, round
N"). The earlier player rounds are docs/progress/r5b-player.md, the tech tree's r5b2-tech-tree-events-calamities.md,
the civilization builder's r6-civilization-builder.md.

Measure: logic lines (code minus one-statement shims, the scratchpad's logic_lines.py) over the lane's files
(pl1_scope.py: ee/EEPlayer.h, ee/EETech*, ee/EECP*, ee/EECiv*, the Player, Tech Tree and Civilization Builder
folders).

## Round 1 (branch rust-playertech1, 2026-11-24)

1,223 logic lines at batch 23 (fba26cc96) -> 528 at the batch 25 merge (587 before it: game core 13 made ee/EETechTreeTechID.h Rust's; the whole tree from batch 24: 19,021 -> 18,345 logic, 114,065 ->
112,106 C++ lines, 369 -> 368 compiled files, 855 -> 845 classes).

- **The player** (lead): EEPlayer's 99 one-statement members (the economy's, the selection's, the diplomacy's, the
  lists', the media's and the units' forwarders to ee_units player_*.rs) and RTSPlayer's 14 (ee_game rts units.rs)
  are inline in their classes; `EEPlayerRefs` (the Rust player's view) and `EEPlayerUnits` are declared in
  ee/EEPlayer.h for them. The empty virtuals (the original's ICF-shared `ret`s) are `{}` in the class. The unit
  buckets are Rust's `EeRtsUnitBucket`, a statistics point Rust's `EeUnitsStatPoint`. EEPlayer's AddPendingUnits/ReleasePendingUnits and the event list's destructor are Rust; RTSPlayer's
  seven pure virtuals are gone (EEPlayer declares them). SetGameResult stays out of line (a harness hook). The save's two contexts are
  one (`EEPlayerSaveContext`, made in the call's argument), so Load, Save, LoadUnit and SaveUnit are one statement.
  The unused typedefs (`EETechnologyTable`, `EEPlayerSavedGroups`), a forward declaration and the statistics'
  unused key are gone.
- **The tech tree** (fork A): the tree's, epochs' and nodes' one-statement members inline over a new ee_game module
  `tech_tree` (its own small header: EEPlayer.h does not include gamecpp.h); GetCost, GetCostString, SetPlayer,
  GetPlayer, GetHotKey and the epoch's node lists Rust (`EeTechEpochLists`); the inline bases RTSTechTreeNode and
  RTSTechTree folded into their classes; EETechTreeEpoch.cpp deleted; the last capture hook pointers gone.
- **The civilization builder and the CP headers** (fork B): `EEAreaEffectKind`, `EECivUpgrade`, `EECPPlacement` as
  Rust's (cbindgen); EECivilization's, the area effects' and the CP headers' one-statement members inline (civilization.rs
  its own ee_game module, `rust/game/civilization.h`); the area effects' running state's file I/O Rust; dead code
  dropped.

## Round 2 (branch rust-playertech2, 2026-11-25)

Main measure C++ lines (tools/port_metrics.py): -1,257 for the round (forks -779, lead -478; the target was -1,500),
compiled files -11 (the lane's: RTSPlayer.cpp, EEPPlayerEventList.cpp, EEPlayerStatistics.cpp, EETechCapture.cpp,
EETechTreeNode.cpp, EECivilization.cpp, EECalamityCapture.cpp, EEAreaEffectTemplate.cpp, EEAECapture.cpp,
EECBUIListBox.cpp, EECivCapture.cpp), classes -4, logic -70 (the lane's scope 528 -> 496). The whole tree at the tip:
104,305 C++ lines, 326 compiled files, 15,114 logic lines, 776 classes.

- **The player's hosts** (lead): ee_sim units player_native.rs answers the body, player, tick, save, unit-save and
  towns' save operations that only wrote a pointer member (the world layout gained mActiveGroup, mGroups,
  mHumanPlayer, mHealedUnitSet, mAirTraffic, mLastUnit and the town record's base), a Rust record field (the
  player's, a complex unit's, a unit's, a node's, a town's), read a unit, class, stats or the physics through the
  world views, or only called another Rust export; the game's hosts ask it before the C++ (the bodies' test hosts
  are unchanged). About 130 cases and EETownCounter went.
- **RTSPlayer folded into EEPlayer** (lead): one class (RTSPlayer a typedef for the engine's files); its overridden
  virtuals gone, the hosts calling the Rust bodies directly. RTSPlayer.cpp, EEPPlayerEventList.cpp and
  EEPlayerStatistics.cpp joined EEPlayer.cpp (the constructors, the statistics' Load/Save/GetSeries and
  EEAddDeadUnitStatistic inline). The class media setters share one guard.
- **The containers** (fork B): mTowns, mHerds, mAllies, mSightSharers, mPatrolGroups, mMediaWarnings,
  mConstructionSites and mWonders are lists of the player's Rust object (`ListOp` over `EeUnitsPlayerLists`); the
  world view reads them; their host cases and the four layout fields are gone.
- **The tech tree and the civilization** (fork A): the node data's class costs and unit classes a Rust table
  (`EeTechClassTable`), the tree's player index and player in its record, the capture headers gone (Rust calls the
  capture records), CanAfford and the civilization's other members inline over civilization.rs, the civilization
  host's per-field shims as record shims; the small civilization builder units merged (lead).

**C++ left**: EEPlayer.cpp's hosts' cases on C++ objects (the tech tree's Get and walks, the unit classes' upgrades
vector, the herds', patrol groups' and towns' methods, the UI and sound, the text and the temporary vectors the C++
calls take), the virtuals the computer player overrides (TakeResource, ScaleCost, CanAfford, GetPopulationLimit and
their host cases), the event list's sounds (mSound, mPlayed, mSounds), the base save's color and name; the tech
tree's epoch list and the node's mData/mTree/mButton; EECivilization's vectors and name.

**Next**: the event list's sound members into its Rust record; the unit save's loaded id (pass the player to
ee_units_player_unit); the herds' and patrol groups' fields through the world layout as the towns'; the player's
remaining C++ pointer members (mUnitClassUpgrades as a Rust list of upgrades, mTechnologies) toward a Rust-owned
record; the dead Rust exports fork A listed.

## Round 3 (branch rust-playertech3, 2026-11-26)

Main measure C++ lines (tools/port_metrics.py): -767 for the round against origin/rust (batch 29; fork A -410, fork B
-320, the lead -37; the target was -1,500), compiled files -3 (EEAreaEffect.cpp, EECBCivilizationFiles.cpp,
EECivilizationManager.cpp merged into their neighbours), classes -3, logic -25, extern_c -15. The whole tree at the
tip: 88,167 C++ lines, 266 compiled files, 12,122 logic lines, 721 classes.

- **The civilization builder's shims** (fork A): civ_direct.rs answers the builder's toolkit calls (ee_ui::direct),
  its world, table and Rust-record reads (game options, unit sets, classes and upgrades, the tech nodes' researched
  and allowed flags, the sound manager, the capture's set walk) through ee_sim's views; game_cpp.rs's `shims!` takes
  a Rust path (`= civ_direct::name`) in place of a C++ symbol. EECBUIListBox's members are civ_list_state.rs';
  EECivilization's plain members the Rust base EeGameCivFields. About 160 shims, the dead members of the builder,
  the area effects and the CP headers (ee/EECPExperimentTimers.h whole), and five units merged into two.
- **The dead Rust exports** (fork A): ee_area_effect_* (but mark_dirty and checksum), ee_tech_effect_*,
  ee_screens_cb_out_*.
- **The tech tree as Rust records** (fork B): EeTechNodeFields gained mData, mTree, mButton and mLists (an epoch's
  lists), EeTechTreeFields mEpochs; the node, epoch and tree classes have no vtable or members of their own, so an
  object pointer is its record (layout node_fields and tech_tree_fields 0). Rust makes and frees the nodes, epochs and
  node data, walks the tree and dispatches the epoch's virtuals on mLists; about 140 host cases (EETechTree.cpp,
  EEPlayer.cpp, the scenario, the classic_lua hosts, the game's) answered in Rust; ee/EETechTreeRecord.h and
  EETechTreeEpochList gone.
- **The player's hosts** (lead): EEComputerPlayer's ScaleCost and TakeResource dispatched in Rust on mComputerPlayer
  (player_native.rs), its four overrides equal to EEPlayer's gone (batch 29 had already inlined its other members);
  the unit load's loaded id pushed in Rust (the player passed to ee_units_player_unit); the save primitives over
  ee_base's CppFile (EEPlayer.cpp's ee_units_file_* shims gone).

**C++ left**: EETechTree.cpp's media, UI, statistics, file (FSFileSpec virtuals), TkUpgrade and TkPushId cases; the
player's `new/delete EETechTree` (BODY and SAVE must move together); mUnitClassUpgrades (52 uses in many lanes'
files); the tech cases in Units/ (units13's), the UI's, the editor's and EEPlayer.cpp's BODY_TECH_* cases, all
answerable now the nodes are records; the event list's sounds; the herds' and patrol groups' fields via the layout;
EEComputerPlayer's CanAfford, GetPopulationLimit and GetHeroCount virtuals; UWideString and the temporary vectors.

**Next**: EEPlayer.cpp's BODY_TECH_* cases and the other lanes' tech cases over the node records; the tree's
new/delete in Rust; the event list's sounds into its Rust record; herds and patrol groups through the layout.

## Round 4 (branch rust-playertech4, 2026-11-26)

Main measure C++ lines (tools/port_metrics.py against the lead's merge of batch 30): -515 for the round (the target
was -1,500), compiled files -3 (EETechTree.cpp, EECalamity.cpp, EECalamityManager.cpp gone), logic -11,
extern_c -5. Two forks in two rounds each and the lead; batch 30 merged at the start. Behaviour unchanged.

- **The player's tech tree in Rust** (fork A): player_native.rs answers the body and save hosts' TECH_* cases; the
  player trees are boxed EeTechTreeFields made, copied from gTechTree, freed and saved through a table ee_game
  registers in ee_sim (tree_objects.rs `TreeBodies`, ee_rust_init); EETechTree's ctor-free members with no caller
  gone.
- **EEComputerPlayer's virtuals** (fork A): GetHeroCount, GetPopulationLimit, CanAfford and ScaleCost are one Rust
  entry (`ee_units_player_virtual`, player_econ.rs) that dispatches on mComputerPlayer; the explicit `EEPlayer::`
  base calls pass `base`; the four overrides and EEPlayer::GetPopulationLimit's body gone.
- **The other lanes' tech statements** (fork B): the units hosts' (ee_sim units tech_cases.rs), the editor's
  (screens editor_tech.rs), the scenario's, the actions', the UI's (screens tech_direct.rs), the AI's and the
  civilization builder's tech and upgrade one-liners answered in Rust (about 150 cases and shims).
- **mUnitClassUpgrades read in place** (fork B): the layout's player_unit_class_upgrades; player_upgrades.rs reads
  the vector's size, an element and a class's upgrade for every host that only read it. The vector's growth and
  the upgrades' new/delete stay C++.
- **EEPlayer.cpp's hosts** (fork A, round 2): the temporary vectors of ClearFootprint and KillHerdUnits are Rust
  Vecs, the result line's texts are made in Rust, the herd, town, patrol group, area and continent manager
  statements go through the layout (herd_fields, town_patrol_group, town_area, herd_area, player_name_text,
  player_civ_name_text) and ee_cp's bodies; 31 dead inline members of EEPlayer.h gone.
- **EETechTree.cpp gone** (lead): its operations that repeated another chain's C++ call use that one (the file's
  open/length/close, the class media and buttons, IsHuman, the statistics' Set, the sound and media loads), the
  buttons call ee_game's bodies, gTechTree is `objects::global_tree()`; the rest of the chain ends EEPlayer.cpp,
  the calamity host's new/delete join EEContagionManager.cpp. EECalamity.cpp (one save key) and
  EECalamityManager.cpp (a shim the Rust called back through EEGameOps.cpp) gone.

**C++ left**: EEPlayer.cpp's hosts are now mostly C++ object work (new/delete, class Load/Save, virtuals, the sound
and minimap globals, gResource into UWideString, gCivPowersManager); the civilization builder's file-context,
scratch and UI shims; the area effects' C++ members; the upgrade vector itself; TECH_CHECKSUM; the Pay cases
(virtual).

**Next**: the area effects' location/template/unit into their Rust record (frees most of EEAEManager.cpp); the
upgrade vector as a Rust record; a registered EEPlayerHost pointer in Rust for the body host's remaining calls; the
event list's sounds.

## Round 5 (branch rust-playertech5, 2026-11-27): the EEPlayer data records pilot

Main measure (tools/port_metrics.py against rust-playertech4 621b2c090, which holds batch 31): C++ lines -158,
compiled files +0, logic -28, layout -3, extern_c +2 (the head check and one bridge counted where its declaration
moved), unsafe +66. Behaviour unchanged (oracle seeds 2-7 identical after every step). Two forks and the lead, one
fork at a time. The census targets: player host cases 79 -> 8 (the 8 left touch mName, mCivilizationFile,
mSavedGroups, mColor, mCivilization: C++ objects), player bridges 12 -> 0, the census's 19 player layout entries
-> 2 (player_color, player_pending_units; round 4's player_unit_class_upgrades, player_name_text,
player_civ_name_text and player_civilization stay with their non-plain members). The C++ line target (-500) was
not reached: the pilot's deletions are mostly one-line cases.

- **Phase 1** (fork A): the 42 host cases and 5 bridges on members already in the three player records gone; the
  Rust callers read PlayerView or write through `rts_of`/`saved_of`/`fields_of` (world player_fields.rs). 26 op
  constants of host traits whose goldens and mocks pass fake handles stay; the real hosts answer them from the
  record (scenario player.rs `write_in_place`, sm_capture_game.rs, tech_native.rs, tech_cases.rs, editor_tech.rs).
  The five screens bridges are ee_game screens player_direct.rs.
- **EeUnitsPlayerObjects** (lead): EEPlayer's 14 plain pointer members (36 words) are a fourth record base
  (ee_sim units player_objects.rs), C++ names, types (`class X` through the `EeCxx*` renames) and order; both
  constructors value-initialize it. mUnitBuckets, mColor/mShadeColor and the containers stay C++.
- **EePlayerHead** (lead): the vtable pointer and the four bases; Rust reads a player's records at the head's
  offsets (`objects_of`, `PlayerView::objects()`), and EEWorldLayout.cpp checks the four `BaseOffset<EEPlayer, R>()`
  and the records' sizes against it at start-up (`ee_units_player_head_check`). 17 player layout entries and their
  96 Rust uses gone; the test fakes embed the head at offset 0.
- **Phase 2** (fork B): the 23 host cases and 6 bridges on the moved pointer members gone (AI, ee_game gamecpp
  `pobj(pl)`, units, ee_rtspcpp_player_fields/first_slot/last_slot as rts units.rs's `PlayerRecords`); EEWorldLayout.cpp
  also checks `BaseOffset<EEComputerPlayer, EEPlayer>() == 0` (EE_CP_PLAYER_SET_SELF's write relies on it).
- **The area effects** (fork C): EEAreaEffect's mLocation (the Ge2DPoint mirror, `EeGe2DPoint`), mTemplate and
  mUnit are EeAreaEffectFields' last members; 17 one-statement EEAEManager.cpp shims and two EEAEManager.h forwards
  gone. A constructor bug that would have nulled the template and owner after setting them (`ae::init` over the
  whole record) fixed on the way.
- **Save/load**: no format change. The moved members are not saved as raw memory; the constructors' value
  initialization nulls the new record before `ee_rts_player_reset` and the construct body set what they set.
- The records header: game headers 5's records.h had not landed; the record went to ee_sim::units (sim/units.h,
  which EEPlayer.h already included), so no function header was added to EEPlayer.h. Its records.rs lists can name
  EeUnitsPlayerObjects when it lands.

### The records recipe (the EEPlayer pilot; copy it per class)

1. **Phase 1, no layout change.** Regenerate the census (`python -I <scratchpad>/census/census.py`) and take the
   class's `in_record` host cases and bridges. For each: the Rust caller reads the record (a view: `PlayerView`'s
   `rts()`/`saved()`/`fields()`/`objects()` with `world_field!`) or writes it in place (`rts_of(p)`, `saved_of(p)`,
   `fields_of(p)`, `objects_of(p)`: raw pointers, one `// SAFETY:` per deref); delete the C++ case, the op
   constant and its mock arm. Keep the op constant (and answer it from the record in the real host) only where a
   host trait's golden or mock tests pass fake handles.
2. **The pointer members as a record.** A `#[repr(C)]` struct with the class's plain members in their C++ order,
   names and types: a pointer to a C++ class is `*mut EeCxxX` (an opaque Rust struct; rust/cbindgen.toml excludes
   it and renames it `class X`, so cbindgen writes `class X *mMember` and no `struct X;`: MSVC's mangling follows
   the tag); a pointer to a Rust object is that type. Add it to cbindgen's export `include` list when no exported
   function names it. The C++ class takes it as one more base (after the existing record bases); both constructors
   value-initialize it in their mem-initializer list (`EeUnitsPlayerObjects()`: null pointers), so no construct
   body has to. Leave out members of a type another crate owns, members waiting on a rename (math values) and
   non-plain members (containers, strings, C++ objects held by value).
3. **The head.** A Rust `#[repr(C)]` head struct: the vtable pointer (if the class is polymorphic and has no
   polymorphic base), then the record bases in declaration order. Neither ABI reuses a plain C struct base's tail
   padding, so the bases sit as the head's members do. The C++ checks it once at start-up (EEWorldLayout.cpp:
   `ee_units_player_head_check(BaseOffset<EEPlayer, R>()..., sum of sizeof(R))`, `Fail` on a mismatch) until the
   game headers lane's static check replaces it.
4. **Drop the layout entries.** Every registered offset of a record base or a member now in a record goes
   (layout.rs, EEWorldLayout.cpp); its Rust uses read the head: views through `Record::at(handle,
   offset_of!(Head, objects))`, writers through `objects_of(p)` and typed assignments (`(*o).mActiveGroup =
   ptr(a)`), test fakes embed the head at offset 0 instead of naming offsets (`FakePlayer { head: EePlayerHead,
   ... }`).
5. **Phase 2.** The host cases and bridges on the members the new record took (census `in_record` after a
   regeneration) go as in step 1.
6. **Save/load.** No format change: the record moves memory, not the saved values; the reset and the construct
   body still write every moved member (check them against the old member list).

**Next**: the remaining 8 player cases (the name, civilization and statistics objects); EEPlayer's mColor and
mShadeColor into a record after the math-type renames; the upgrade vector as a Rust record; EEComputerPlayer's
record through the head (cp_fields).

## Round 6 (branch rust-playertech6, 2026-11-27): the player's last plain members and containers, EEComputerPlayer's record, shims at their call sites

Main measure (tools/port_metrics.py against origin/rust 73a5c9141, batch 33, which lacks round 5): C++ lines -588, compiled files +0, logic -150, classes -1, extern_c +1, unsafe +81. The round alone (against the
merge 17f34d60e): C++ lines -475, logic -119. Behaviour unchanged (oracle seeds 2-7 identical after every step).
Three forks and the lead, one fork at a time. Batch 33 was merged ahead of origin/rust (47 conflicts: round 5's
EePlayerHead became headers 5's `record_head!` PlayerHead with a fourth record, `objects: EeUnitsPlayerObjects`,
checked by `ee_world_record_bases_check`; `ee_units_player_head_check` gone).

- **EEPlayer** (lead): mColor and mShadeColor (`GEColor`, white as constructed) and mUnitClassUpgrades (a Rust-owned
  array and its count; `resize`/`clear` in player_upgrades.rs, C++ still indexes it) are EeUnitsPlayerObjects' last
  members; mPendingUnits and mKilledUnits are the player's Rust lists (`EE_UNITS_LISTS_PENDING`, `_KILLED`). Gone:
  the player_color, player_pending_units and player_unit_class_upgrades layout entries, the seven
  `ee_rtspcpp_pending_*`/`killed_*` shims, the colour host cases (gamecpp `pcolor`), UC_PENDING_PUSH.
- **EEComputerPlayer** (fork A): its 30 census host cases and 8 more field-only ones gone (Rust reads EeCpFields
  through `cp::fields::fields_of`, ee_game `cpf`); its own members (mPlacement, mEngine, mNextState, mUnitsState) are
  the third base EeCpObjects, found at `fields_of(cp) + size_of::<EeCpFields>()` (a start-up check); the cp_placement,
  placement_town and placement_rust layout entries gone. EEHumanPlayer had nothing.
- **Tech tree, towns, herds, area effects** (fork B): tech_tree_fields, node_fields, node_data, town_patrol_group and
  herd_id layout entries gone (records at the heads' offsets; EETown's mPlayer and mPatrolGroup in EeTownFields; new
  AreaEffectHead and AreaEffectTemplateHead); 14 host cases and 14 bridges gone. The town and herd heads stay out:
  EEAIArea holds a C++ container before their records.
- **Shims** (fork C): about 105 one-call C++ shims of EEPlayer, EEComputerPlayer, the groups, the events, the
  statistics and the tech tree classes deleted; their callers call the Rust exports.
- **sim_editor**: round 5's view-rectangle difference was the host desktop's size; batch 33's EE-SIM fixed display
  (0e96645f2) removes it.

**Next**: the player's remaining C++-object cases (mName, mCivilizationFile, mCivilization, mSavedGroups: the
UWideString and EECivilization members) and their three layout entries; EEPPlayerEventList and EEPlayerStatistics as
records; the town and herd heads once EEAIArea's container is Rust's; the cp_fields layout entry (EEPlayer's size is
not a Rust constant while it holds C++ objects).

## Round 7 (branch rust-playertech7, 2026-11-28): whole units first (the endgame plan)

Main measure (tools/port_metrics.py, against origin/rust eef5f88a6, batch 34, merged at the end): C++ lines -372,
compiled files -8, logic -56, shim -88, extern_c -5, layout +1, unsafe +34. Behaviour unchanged (oracle seeds 2-7
identical after every step; after the merges against the shared reference taken on 165cf3ad9). rust-lleui5 was merged
mid-round for its string handles (batch 34 carries it too). Four forks and the lead, one fork at a time; fork D
merged batch 34 (37 conflicts: the round's deleted units' batch edits carried to their new places, batch 34's folded
originals' round edits ported into the fold targets; batch 34's EEWorld flags record replaced the world_clearing
layout entry).

- **Units gone** (lead): EETown.cpp (the town host's last operations in town_world.rs: the tech node's kind, the
  FindAreaTile body by the unit's kind, the patrol group's points and owner list, the human owner, the map size, the
  world's flags; EEWorld::mClearing read from batch 34's world flags record), EEAIRectangleArea.cpp (EEAIArea's
  GetRandomPoint and Create dispatch by kind in Rust: ee_cp_area_random_point, ee_cp_area_create; the herd's area
  point, base point and map tile and the continent manager's herd create answered in Rust),
  EEAIAStarBoundedPathGoalModifiers.cpp (the unit references through the groups' host, the influence read in
  EEPathManager.cpp), EECPEngineHelpers.cpp (IsPathMarker in the class view, kHeightEpsilon a header constant,
  DistanceSquared inline, IsSeenBy in EEPlayer.cpp), EECPTrace.cpp (the trace flags Rust statics in personality.rs,
  ee_ai_trace_on for the C++; the game log's personality, cheats and trace-on read in Rust), and three units folded
  into their classes' last C++ (EECPPlacement.cpp and EECPResourceCenter.cpp into EEComputerPlayer.cpp,
  EEAIContinentManager.cpp into EEAIContinentSave.cpp). No C++ test driver covered them.
- **EEPPlayerEventList and EEPlayerStatistics** (fork A): their plain members are the Rust records
  EeUnitsPlayerEventList and EeUnitsPlayerStatistics (no vtables any more); 7 field-only host cases gone. mName stays a
  UWideString member.
- **EEGroup's one-call members** (fork A): Add, Contains, GetUnit, GetNumUnits, Load, Clear, RemoveUnit, Save,
  GetFirstUnit and EESelectedGroup::AddUnit deleted; 45 call sites call the `ee_units_group_*` exports.
- **The player's names** (fork C, after merging rust-lleui5, whose UString and UWideString are one pointer to a
  Rust record): mName and mCivilizationFile are a fifth record base, EeUnitsPlayerNames (player_objects.rs; records.h
  declares them as the C++ handle classes, split.rs CPP_VALUES); the player_name_text layout entry, O::PlName and
  EE_CP_PLAYER_CIV_NAME gone. mCivilization (two vectors and a UWideString) still blocks player_civ_name_text,
  player_civilization and cp_fields (EEPlayer's size is not yet a Rust constant). The merge's cbindgen.toml needed
  rust-lleui5's seven `[export.rename]` entries restored by hand (cbunion2.py drops the rename table).
- **Phase 1** (fork B): 9 of the lane's 21 field-only host cases gone (game time, sim tick, map flags, last attacker,
  unit id, an upgrade's maximum, the herd's attacker and holder resets).

**Left in player/tech** (the lane retires when these are empty): EEPlayer.cpp (~1,200 lines: the player's hosts,
its Load/Save context, the events' and statistics' C++ remainder), EEComputerPlayer.cpp (the computer player's,
the placement's and the centres' hosts), EECPNext.cpp and EECPNextUnits.cpp (the Lua AI's hosts), EEHerd.cpp (the
herd's host: goals, formations, media, animals), EEPathManager.cpp, EEAIContinentSave.cpp, EEAEManager.cpp (the
area-effect manager's ~60 container shims) and EECivilizationBuilder.cpp. Their blockers: the C++ containers
(EEUnitAreaEffectList's vector, EEAIArea's tile set), the UWideString members (mName, mCivilizationFile: LLE/UI 5's
handle), the game options record living in ee_game (8 skipped host cases), C++ virtual calls on units (FindAreaTile,
Dereference) and the goals' constructors.

## Round 8 (branch rust-playertech8, 2026-11-29): the blockers removed, five units whole in Rust

Main measure (tools/port_metrics.py against the round's base 7a46ef553, the round-7 merge): the lane's five forks -1,382 C++ lines and -5 compiled files (A -362, B -39, C -222, D -637, E -122; logic -157, shim -566); against origin/rust c1490ead0 at the end (forks A-C already staged there): C++ lines -760, files -2, logic -91, shim -315, extern_c +5, rust_hdrs +1, unsafe +71, layout +0. Behaviour
unchanged (oracle seeds 2-7 identical after every step, against the shared reference). Round 7 was restaged first:
origin/rust merged four times during the round (units 17, scenario/RTS 1 and 2, game core 21 and 22, LLE/UI 6 and 7,
WON GUI 46-47, WON lobby/net 43). Five forks, one at a time.

- **The area effects** (fork A): EEAreaEffect and EEAreaEffectTemplate are Rust-made objects (ee_game screens
  ae_direct.rs; first base the reference count EeAreaEffectCount, no vtable, freed by Rust at the last dereference).
  A unit's two lists are Rust arrays (EeAreaEffectList) at the end of EeUnitsComplexUnitFields; the manager is
  EeAreaEffectManagerFields (its effects and templates). C++ reads `mItems[i]`/`mCount` and changes the lists through
  ee_screens_ael_add/_clear/_assign/_remove. EEUnitAreaEffectList is gone; the 97 shims are answered in Rust over the
  units' views and existing gamecpp operations. **EEAEManager.cpp is deleted.** Note: EEComplexUnit's constructor
  empties both lists before the Rust reset (pool memory is not zeroed); the effect's destructor reads its template's
  media before the dereference that can free it (the original read freed memory).
- **The civilization, the statistics' name, the game options** (fork B): EECivilization's two upgrade lists are
  Rust arrays (EeCivUpgradeList) and its name a UWideString handle, all in EeGameCivFields (now ee_sim
  player_civ.rs); EEPlayerStatistics' mName is a handle in EeUnitsPlayerStatistics. EEPlayer's head covers the whole
  class and PLAYER_SIZE is checked against sizeof(EEPlayer) at start-up; ComputerPlayerHead gives EeCpFields and
  EeCpObjects constant offsets. Gone: the cp_fields, player_civ_name_text and player_civilization layout entries,
  11 civilization host cases, 6 sim-editor cases, the 8 skipped game-options cases (world_options in ee_sim
  view.rs over the new world_lobby_options entry) and IsDeathmatch's export.
- **EEPathManager.cpp and EEAIContinentSave.cpp deleted** (fork C): the path manager's host is ee_game
  path_host.rs (the world unit by id, the closest tile, the stranded unit, the after-load fix-ups: a new
  O::PvAfterLoadLast case), the influence table read from the world's record; the continent manager's host is
  ee_game continent_host.rs, registered at ee_rust_init, with its constructor, Clear and BuildRegions inline over
  new ee_sim exports; the AI classes' layout check is an EeRecordBase list checked at start-up.
- **EECPNext.cpp and EECPNextUnits.cpp deleted** (fork D): the Lua AI's hosts are Rust (ee_game ai_host.rs,
  ee_sim ai/units_native.rs): the orders, the game log, the manifest, the sim hash (a new physics_inputs layout
  entry), the command messages (built with new_record), the resource and tribute calls; the save parts are Vec<u8>s
  (EESaveLoad.cpp's ten std::string cases gone); OnDealt in cu_view.rs, OnAttackPlayer from startup.rs; EEPlayer's
  constructors register their host for the improvement level.

- **EECivilizationBuilder.cpp halved** (fork E, 470 -> 350 lines): the civ timer limits are physics.rs constants,
  the civilization manager's and list box's constructors inline, gU565518 (the civilization spec) made and driven by
  Rust, about 60 shims answered in Rust (ee_game screens civ_direct2.rs) or through EEScreens.cpp's existing shims.
  ee_sim's scenario events call three of the deleted shims: they are Rust #[no_mangle] exports now (as
  ee_screenscpp_aec_media_at after EEAEManager.cpp). Left: the free functions over C++ strings and vectors, the
  civf_* context, the GEText/UIForm calls, EEMRecord/EEAction construction, EERuleLong's powers cost.

Cross-crate exports: an ee_sim `extern "C"` that ee_game now defines (`#[no_mangle]`) is listed in cbindgen.toml's
exclude, or the generated headers declare it twice.

**Left in player/tech:** EEPlayer.cpp (its hosts, Load/Save context), EEComputerPlayer.cpp, EEHerd.cpp (its ~50
cases need unit virtuals (IsPassableBy, GetPosition, Flee, CanMoveOnTerrain), the goals' constructors, EEAnimal and
EEMedia from Rust first), EECivilizationBuilder.cpp, EEAIArea's tile set (not done this round), and
EEPlayerStatistics' Load/Save/Clear, EECivilization's inline members, EEPPlayerEventList's remaining C++.

## Round 9 (branch rust-playertech9, 2026-11-30): the player area's class families without a vtable

Scored by the coordinator's vtable census (scratchpad vtable_census.py): every class of the lane's two families is
gone from it (census at the round's base: 296 polymorphic classes; at its end: 281).
Measure against origin/rust ac6947fe2 (tools/port_metrics.py): C++ lines -177, files +0, shim -106, logic +14,
extern_c +19, unsafe +59, layout +1. Behaviour unchanged: oracle seeds 2-7 identical; oracle, late, units and
calamity captures, the saveload matrix, sim_editor (both), scenario_check 28/28, won_host_coverage, wontest and
gates.sh pass.

- **The census misses `class LLE_API X`** (FSRestorable, FSPersistent, ESChecksum): the saved-game helpers looked
  never-overridden but overrode FSPersistent's virtuals, dispatched by kFSCppCalls (the persistent registry's
  create/load/save/tag/delete). Dropping `virtual` alone would have left the vtable.
- **The persistent helpers** (fork A): EEPCalamityHelper, EEPChecksum, EEPWorldHelper, EEPPlayerHelper,
  EEPMultiplayerHelper, EEPTGeneric, EEPTRestorable, EEPTPRestorable no longer derive from FSPersistent: each starts
  with `EEPersistent { long mTagID; }` (ee/EEPersistentTag.h) and the tag is its kind; kFSCppCalls goes through
  EEPersistentCall (EESaveLoad.cpp), a switch on the tag over the existing Rust bodies, the templates' members and
  new/delete; the PsCast* dynamic_casts are tag compares; a static_assert proves the helpers non-polymorphic.
  EEPSaveGameHeader drops FSRestorable. FSPersistent and FSRestorable keep their vtables for the other lanes' classes
  (EEMap, EEScenarioManager, EEEffectManager, EEEnvironmentManager, EECalamity, EEDoppelganger, RTSMap), layouts
  unchanged. ESChecksum's virtual destructor (only for EEPChecksum) is gone.
- **EEUnitClassUpgrade, EEAIUnitTargetingTable, EEAIContinentManager** (fork A): virtual destructors / CopyUpgradeLevels
  plain; UnitClassUpgradeHead loses its vtable pointer (the upgrade records 8 bytes earlier).
- **EEPlayer -> EEHumanPlayer / EEComputerPlayer** (lead): EEPlayer's first record base is `EeUnitsPlayerKind`
  (ee_sim units player_kind.rs) in the 8 bytes the vtable pointer had, so no other record moved: Plain while
  constructed or destroyed (the original's EEPlayer vtable), Human, Computer. The 25 overridden calls are
  `ee_units_player_*` exports that match the kind (a computer player's body in cp player_game.rs, else the player's
  own); the computer player's bodies call the player's own Rust bodies directly (16 EE_CP_PLAYER_BASE_* host cases
  gone); the C++ callers call the exports; Load/Save and RepairPointers dispatch at their Rust callers
  (persist_parts.rs, world.rs), Clear through rts world.rs's shim trait. EEHumanPlayer is folded: EEPlayer::NewHuman
  makes a human, its name is `EeUnitsPlayerNames::mHumanName`; EEPlayer::Delete deletes by kind;
  EEComputerPlayer::Of replaces the dynamic_casts. The 29 never-overridden virtuals are plain members (five empty or
  unused ones deleted). EEPlayerStatistics and EEPPlayerEventList had no vtable since round 7.

**Left:** EEHerd.cpp (waits for units 19's kind match on origin/rust), the one-call EEPlayer members (inline at their
call sites), EEPersistentCall's C++ switch (could be a Rust match), EEPlayer.cpp's and EEComputerPlayer.cpp's hosts.

## Round 10 (branch rust-playertech10, forks -a..-d, 2026-11-30): the classes go now that their vtables have

Scored by C++ lines. Measure against origin/rust 445548351 (tools/port_metrics.py): C++ lines -1,271, files -2,
code -768, shim -595, logic -173, classes -2, extern_c +3, unsafe +99, layout +11, Rust lines +1,800. Target was
-1,500: missed by ~230. EEPlayer.cpp 1,138 -> 916 lines (target under 800: missed), EESaveLoad.cpp 862 -> 546,
EEPlayer.h 410 -> 367. Behaviour unchanged (checks below).

- **EEHerd.cpp deleted** (fork A): the herd host's cases are answered in Rust (cp herd_world.rs) over the unit
  records, `ee_units_unit_call` (units round 19's kind match: IsPassableBy, Flee, CanMoveOnTerrain, ...), the goal
  exports, the group host's formations and the physics' draws. The animal table (C++) answers through a 5-op
  `ee_cp_animal_host`; `EEHerd::IsAnimalOnMap` lives in EEPlayer.cpp; the destructor is inline.
- **EEComputerPlayer.cpp deleted** (fork A): about 70 cases of the player, place and centre hosts answered in Rust
  (new cp player_world.rs); 21 cases whose callee is real C++ moved to EEPlayer.cpp's `ee_cp_player_host` (fork C
  answered 7 of them in Rust since). EEComplexUnit::QueueGoal is a Rust export (units goals.rs).
- **The persistents' calls are a Rust match** (fork B): kFSCppCalls points at `ee_gamecpp_persistent_*`
  (gamecpp persistent.rs), which calls the helpers', map's, scenario's, effects', environment's and camera's Rust
  bodies; only new/delete stay (one-line Pk* cases). EEPersistentCall, EEPersistentKind, the templates' C++
  Load/Save and EEGameStateLoader (class and header) are gone; 40 EEPWorldOp cases answered in Rust; nine one-call
  wrappers (TrimAutoSaves, WriteSaveGame, EECheckSavedGameOptions, EEValidateSaveGameFile, ...) inlined.
- **The one-call EEPlayer members** (fork C): 28 members deleted (the eight sight members, IsAlliedWith,
  RestartTowns, RemoveWonder, the pending/removal members, AddConstructionSite, CanAffordRepair, GetEnemy,
  IncrementEpic, RecountPopulation, SetEpoch, GetHeroCount, LoadUnit/SaveUnit, GetChecksum, ...) and the
  `ee_rtspcpp_*` / `ee_rtswcpp_player_*` shims; their callers call the Rust exports.
- **EEPlayer.cpp's hosts** (forks C and D): about 120 cases of the body, player, tick, events and computer-player
  hosts answered in Rust (units player_native.rs body_calls/player_calls/tick, player_events.rs); the events host's
  function pointer is kept by `ee_units_events_init`, so `EEPlayerTickOperation` is gone; TbSwapButton gone.
- **EEPSaveGameHeader's strings and numbers are a Rust record** (fork D: `EeGameSaveHeaderFields`, gamecpp
  persist_parts.rs, the class's first base): 16 PsHdr* cases and its Load/LoadFromFile gone.
- Unused includes of EEPlayer.cpp and EESaveLoad.cpp removed (82 lines).

**Left:** EEPlayer.cpp 916 lines (the save operations of C++ members, the UI/sound/minimap cases, the civilization
file, new/delete), EESaveLoad.cpp 546 (about 180 one-statement EEPWorldOp cases over FSFile, std::vector, UString,
units and players; the 20 Pk new/delete cases). Next: RTSPlayerSaveOperation's SHADE in Rust (from mColor), the
statistics' Record gate in Rust (needs the editor flag), EEAIArea as a record so EEHerd can be a Rust allocation,
EEPlayer as a record so EEComputerPlayer's construction can be a Rust call.

**Checks on c9002b9f6** (origin/rust 445548351 merged): both builds 0 unresolved, 0 duplicates; headers current; rust
gate PASS; oracle seeds 2-7 identical (`oracle: PASS`); captures oracle, late, units (the herd and the unit calls)
and calamity PASS; saveload matrix `saveload expect: PASS`; sim_editor and --civbuilder PASS; scenario_check 28/28;
won_host_coverage PASS; wontest 185 drivers exit 0; gates.sh GATES PASS (tour, ai-game time-cap
alive_computers [2, 3] classic_lua x2, lan-game).

## Round 11 (branch rust-playertech11, forks -a, -b, 2026-12-01): EEHerd and EEComputerPlayer gone as classes

Scored by C++ lines. The round's own commits: fork A -194, fork B -114, the lead's -167 (port_metrics against the
tip before each), about -475 in all against the -1,500 target (missed). Logic -67. EESaveLoad.cpp 544 -> 432 (target
under 250: missed), EEPlayer.cpp 916 -> 796 (target under 600: missed). Behaviour unchanged (checks below).

- **EEHerd gone** (ee/EEHerd.h deleted): a herd is a Rust object, cp herd.rs `EeCpHerdObj` (the area's record and
  tile set first, so the handle is its `EEAIArea*` as the continent manager's areas are, then `EeHerdFields`), made
  and freed by herd_game.rs (`new_herd`, `new_default`, `delete_herd`). The player host's herd new, delete, load and
  save, the area tile count, the animal test, and the update host's AttackBack/HandleUnitHit are answered in Rust.
  `EEHerd::IsAnimalOnMap` is `ee_cp_is_animal_on_map` (the animal table's Find is the one C++ call left). The
  layout's `herd_fields` is Rust's constant, `herd_area` is gone. The C++ reads `mIsActive` and `mAnimal` through
  `ee_cp_herd_record`.
- **EEComputerPlayer gone** (ee/EEComputerPlayer.h deleted): a computer player is an `EEPlayer` built in Rust's memory
  with `EeCpFields` and `EeCpObjects` after it (heads.rs `ComputerPlayerHead`): `EEPlayer::NewComputer` is
  `ee_cp_pl_alloc`, the EEPlayer constructor, `ee_cp_pl_construct`; `EEPlayer::Delete` runs `ee_cp_pl_destroy`, the
  destructor and `ee_cp_pl_free`. The scenario's AI field, next-attack, toggle and favourite writes are answered in
  scenario world_views.rs. The start-up record check drops the class (the head is Rust's layout now).
- **EESaveLoad.cpp** (fork A): 61 EEPWorldOp cases in Rust (file reads and writes through `ee_base::fs::CppFile`,
  text, unit chains, ids, helpers' plain members, the chunks); the seed, camera, world and multiplayer chunks are Rust
  allocations; EEPWorldHelper.h and EEPMultiplayerHelper.h deleted; PsHdrNamesAppendPlayer in persist_save.rs.
- **EEPlayer.cpp** (fork B): the member loads and saves (statistics, groups, civilization, events, patrols,
  RTSPlayer's parts) in player_save_members.rs; RTSPlayerSaveOperation deleted (SHADE from mColor x 0.6 in Rust);
  the statistics' Record gate in Rust (`ee_units_stats_record`, the editor flag through
  `ee_screens_ui_in_scenario_editor`); eight `ee_cp_player_host` cases and five tech tree host cases in Rust.
- Merge fixes for origin/rust 55f1f3a59: EEEffectManager's mRust is at offset 0 (no vtable), persistent.rs reads it
  there; EEComplexUnit::QueueGoal's callers call `ee_units_unit_queue_goal`.

**Left:** EESaveLoad.cpp 432 (the calamity helper's vector, the header's options and media strings,
EEPPlayerHelper's player vector, FSMemoryFile/FSFileSpec construction, the singletons); EEPlayer.cpp 796 (the
upgrade saves of EEUnitClassUpgrade, the UI, sound and minimap cases, the towns, the body and events hosts). Next:
EEPPlayerHelper's player vector as a Rust Vec, the save header as a full record, EEPlayer's remaining C++ members
(EECivilization, EEPlayerStatistics, the event list) as records so EEPlayer itself can be a Rust allocation.

## Round 12 (branch rust-playertech12, forks -a, -b, -c, 2026-12-01): EEPlayer as a Rust allocation

Scored by C++ lines against origin/rust: -588 (port_metrics origin/rust d86dc79cd .. the round's tip), logic -131,
classes -3, extern_c -8, unsafe +66. The target was -1,500: missed. EEPlayer.cpp 796 -> 583 (target under 500:
missed), EESaveLoad.cpp 432 -> 214 (target under 200: missed by 14). Behaviour unchanged (checks below).

- **EEPlayer is a Rust allocation** (fork B): ee_game gamecpp `player_alloc.rs` (`new`, `delete`) makes the records
  as the old constructors did and runs their bodies; a computer player gets the computer layout and its setup.
  EEPlayer, EEPlayerStatistics and EEPPlayerEventList have deleted constructors; `NewHuman`, `NewComputer`, `Delete`,
  six gamecpp ops and `ee_rtswcpp_player_delete` are gone, their Rust callers call `player_alloc` directly. A zeroed
  allocation lost the C++ default constructor's white colours (the world player 0,0,0): sim_editor found it, the
  oracle did not. EECivilization keeps its constructor: the scenario editor holds one by value.
- **The towns** (forks B and C): the town save/load/repair host is Rust (ee_sim `town_split.rs`); EETown is a Rust
  object as round 11's herd (cp `town.rs`, made and freed by `town_game.rs`, `ee_cp_town_record` for the patrol
  group); ee/EETown.h deleted, the layout's `town_area` gone. The lists host is answered in `player_lists.rs`.
- **EESaveLoad.cpp** (fork A): the players chunk (EEPPlayerHelper: a Vec) and the calamity chunk (PchRecord: the loaded
  calamities a Vec, the contagion manager Rust-made) are Rust allocations; ee/EEPPlayerHelper.h and persist_more.rs
  deleted. The save's memory files, the volumes, the header's init and chunk tags, the auto-save trim, the forests'
  save, the save file's names and the messages are Rust. `EEFindLoadedGhost` is gone.
- **The civilization builder** (fork C): ten shims answered in Rust (EECivilizationBuilder.cpp 347 -> 326).
- **Merge with game core 25**: it made the calamity manager Rust (`calamity_restore` over the helper's Pch ops);
  fork A made the chunk's list a Vec. The merge keeps core 25's Rust function over fork A's list
  (`calamity_restore(major, minor, &[P])`), and the repair's delete is `ee_gamecpp_calamity_delete` (EECalamity is
  Rust-made since core 25).
- **Single-class vtables**: none left in the lane's area. The census before the round
  (scratchpad vtable_census.py on aa4775f07) listed EEAnimal, EEArtificialIntelligence, EEComputerPlayerBehaviorTable,
  EEPathManager, EEUnitClassImprovement and the tables; game core 25 removed all of them but EEButtonObject and the
  LLE's vertex arrays (not this lane's) before this round got to them.

**Left:** EEPlayer.cpp 583: the upgrade load/save cases (EEUnitClassUpgrade / EEUnitClassImprovement), the unit
operation host (units made and loaded in C++), the body host's terrain mesh, minimap, checksum, hot key, media and
message cases, the event-list host, `ee_cp_player_host`, the tech tree op chain and EETechTree's ctor/dtor
(gTechTree). EESaveLoad.cpp 214: the string vectors of the saved-players check, the template chunks' new/delete, the
header's options and media copies, the data path, the UI calls and the game state lock; fork A's unapplied
game-speed/sprintf edit (about -15). The civ builder's `std::vector<EECivUpgrade>` as a Rust list frees most of its
remaining shims.

**Resume (2026-12-01, after the lead stopped):** origin/rust 57c1cc8c0 merged (resurrect check PASS), then two more
commits: EESaveLoad.cpp 214 -> 184 (target under 200: met) and EEPlayer.cpp 583 -> 568.
- The saved-game players check (`ee_gamecpp_ps_check_saved_options`) works on Rust lists: the saved and lobby names are
  `Vec<Vec<u8>>` read from the slots' `mName` (the member after `EeAppOptionsPlayerFields`, a static_assert in
  EESaveLoad.cpp), the messages are `c_format` texts, and the lobby's missing list (`kScratchLLMissing`, a C++
  `std::vector<UWideString>` scratch) is a Rust static: the eight PsWStrs cases, the three PsSprintf cases and
  EEScreens.cpp's three missing-list shims are gone. The world's game speed is read from the RTS world record
  (EEPWorldOpF gone; EEGraphics.cpp's chain defaults to EECore9OpD7F).
- Player host cases answered in Rust: the headless defeat flags (gPlatSim, ee_base), the local selection flag (the
  world record), the "EEPlayer" checksum, the X_STRING resource string; the shims ee_units_player_wide_length,
  ee_rtspcpp_name_checksum and ee_rtspcpp_checksum_add deleted (their Rust callers read the records).
- Against origin/rust 57c1cc8c0: cpp_lines -636, logic -135.
- Merges after that: 191a299a7 (LLE/UI 11; its game_cpp.rs had become LF, so the conflict was a whole file: resolved by
  a three-way merge with the line endings normalized, which a first take-theirs had missed, dropping fork C's civ
  builder bindings until the link caught it), 55a126e15, 435034e70 (game core 26: EEPlayer.cpp LF the same way,
  EESaveLoad.cpp's calamity cases stay deleted, EEPhysicsSweep.cpp deleted) and c2af0899d (WON 53). The full lane check
  set passed on the core 26 merge.

## Round 13 (branch rust-playertech13, forks -a, -b, -c, 2026-12-03): EESaveLoad.cpp deleted, EEPlayer.cpp 568 -> 80

Scored by C++ lines against origin/rust b198438c3 (units round 21, the last origin/rust merged in; tip c899769fa):
cpp_lines -934, cpp_files -1, code -531, shim -356, logic -175, classes -5, extern_c +4, rust_hdrs 0, unsafe +81,
layout +12 (port_metrics). The target was -1,500: missed. EESaveLoad.cpp: deleted (target met). EEPlayer.cpp: 80
lines (target under 150: met). EECivilizationBuilder.cpp: 316 -> 190. Behaviour unchanged (checks below).

- **EESaveLoad.cpp deleted** (fork A): the save header (EEPSaveGameHeader) is a Rust allocation (persist_parts.rs
  `ee_gamecpp_hdr_new`/`_delete`, its C++ ctor/dtor deleted), its options and media strings loaded, saved and copied in
  Rust; the checksum chunk and the template chunks are Rust allocations (persistent.rs), ee/EEPChecksum.h and
  ee/EEPersistentTemplates.h deleted; every other EEPWorldOp case is a direct Rust call or an existing op. The map and
  the managers inside the template chunks are still made by C++ constructors (Empire Earth.cpp's St* cases).
  EESaveLoad.h's three functions are inline forwarders, gLoadSaveErrorMessage an inline variable.
- **EEPlayer.cpp's hosts in Rust** (fork B, ee_game gamecpp player_hosts.rs): `ee_plcpp_events_host`,
  `ee_plcpp_host`, `ee_units_player_body_host`, `ee_cp_player_host`, `ee_cp_animal_host` and `EEPlayerUnitOperation`
  are Rust functions under the same symbols; EEPlayer::Load/Save with EEPlayerSaveOperation, the unit save, the share
  bonus, UpdatePlayer and NoticeForeignUnit too. EEPPlayerEventList is gone (mEvents is the Rust record; the seven
  AddEvent callers call `ee_gamecpp_player_add_event`). The callees still C++ are eight one-statement gamecpp ops in
  Empire Earth.cpp (PlCivApply, PlEffectMedia, PlNewPatrolGoal, PlHotKeyRemove, PlHotKeyAdd, PlHerdsPush, PlClassName,
  PlDumpCount), the upgrade's load/save/new/delete/change-level cases of `ee_units_upgrade_call`, and PwUnitCreate
  (`new EEUnit`, a bare unit for a saved player's load).
- **The tech tree** (lead): the Tk/Tb ops are tech_tree host.rs's own (the variant, the cost set, the rally point, the
  events and their effects, the assert, the file position, the epoch name's post, the group refresh, the upgrade's
  cost scale, the button table); EECore11OpC7 and EECore9OpD7F are gone. EETechTree is Rust-made: gTechTree is
  constructed at ee_rust_init (was EE_CONSTRUCT_GLOBAL), the class's ctor/dtor are deleted, Get/GetPlayer inline over
  the Rust exports, EETechHost gone (the walks take `ee_gamecpp_tech_host`, now typed). `ee_gamecpp_tech_node_ids`
  fills a buffer (TkPushId gone). The tech constants' static_assert is a Rust test (cpp_consts_tests.rs).
- EEPlayer::RefundTechnology (no caller), ScaleCost and EEActiveGroup::New deleted; their callers call Rust.

**EEPlayer.cpp's 80 lines:** the includes and the EeCpBehavior static_assert; SetGameResult (harness-hooked); the four
class media setters with their helper (35 callers); EETile::IsSeenBy (18 callers) and EEUnit::GetTechTreeNode (4); the
out-of-line members EEPlayer.h keeps free of Rust headers (EEPlayerStatistics::Save, AddPendingUnits,
GetPopulationLimit, Dispatch, GetUnit, SetColor) and the layout static_asserts.

- **The civilization builder's upgrade lists** (fork C): no `std::vector<EECivUpgrade>` is left in the builder, the
  capture, the predefined civilizations' form or the fixture. `load_civilization` (civ_load.rs) fills a `Vec<u32>`;
  the request messages are made in Rust (civ_direct2.rs `civ_upgrades_message`); `EEApplyCivilizationFile` is
  `ee_screens_civ_apply_file` on a Rust context (EECivFileContext, EECivFileCall and ee_sim's C-ABI
  `EeTechCivFileHost` gone); `EELoadCivilization` and `EEGetCivilizationDirectory` are gone from C++; PlCivApply is
  gone (seven Pl* ops left). The file host's request ops, dead since game core 26, went with their shims.
  `EECivilization::AddUpgrades` and `EECBUIListBox::SetCivilizationUpgrades` deleted.
- **The merge of units round 21** (c899769fa) changed cases this round had moved: its new forms are carried to
  Empire Earth.cpp's PlNewPatrolGoal (`EEUGRust::New`) and PlDumpCount (the media count's line inline); the unit
  hosts' event and scaled-cost cases it kept call this round's Rust exports.

**Checks on c899769fa** (contains origin/rust b198438c3):

| Check | Result |
|---|---|
| Builds (sim, game, test profile) | `0 unresolved, 0 duplicates` on all three |
| Headers | `389 headers ... are current` |
| Rust gate | `rust gate: PASS` (run alone; inside the check run ee_render's `device_dropped_bind_groups_stay_bounded_when_the_gpu_lags` failed once under load) |
| resurrect_check (every merge) | `resurrect check: PASS` |
| Oracle seeds 2-7 | `oracle: PASS` |
| Captures oracle, late, units, calamity | `sim capture: PASS` (598, 594, 505, 623 digests equal) |
| Saveload matrix | `saveload expect: PASS` |
| sim_editor, --civbuilder | `PASS (14448 lines)`, `PASS (4062 lines)` |
| scenario_check | `SCENARIO CHECK PASS: 28/28` |
| won_host_coverage | `PASS` |
| wontest | `2 failed: won_regkey_test won_regauth_test` (the `%YAML 1.2` header in their goldens; fails on origin/rust too, the WON lane's) |
| gates.sh | `GATES PASS` (tour; ai-game time-cap, units [5, 33, 33], alive_computers [2, 3], classic_lua twice; lan-game) |

**Left:**
- EECivilizationBuilder.cpp (190 lines): the entry points and question answers (~30), the `cbh_*` host shims (~15:
  gUserInterface/gUIManager calls, the UWideString sprintf, QuoteText, `new EEAResetAllPlayerInfo`), the `cbl_*` and
  `cbb_*` list shims (~40: UIListBox's data, GEText, UIFontTable, DrawClippedText, LLE/UI's), `civf_send/chat/random`
  (7), the `civh_*` simulation host (~12), `civm_*` (6).
- `sUbUpgrades` in EEFOFindNewTargetNearOldTarget.cpp (the units lane's; a shuffled copy whose order is sim-visible).
- The seven Pl* ops and the upgrade's cases go when their callees become Rust; the class media setters need a Rust
  upgrade Media call; the template chunks' objects are made by C++ constructors.
