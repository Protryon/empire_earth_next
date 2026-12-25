# Lane rust-paths1: typed handles in the path search, combat and the unit files

Goal: in `ee_sim`'s `astar/`, `combat/`, `formations/`, `geom/` (without `collision.rs`, `graphic_store.rs` and `model_library.rs`), `terrain/` and `rmap/`, units, players, groups, classes and areas are named by the typed handles and ids of `ids.rs`, with `Option` for none, instead of `u64` or `usize` where 0 or -1 means none. The form and the recipe are in [typed-handles.md](typed-handles.md), "Units: `UnitHandle`".

The second half of the lane does the same in the unit's own files of `ee_sim/src/units`: `cu_*`, `uu_*`, `uc_*`, `cls_*`, `uc?_*`, `uh*`, `eu_*`, `dm*`, `u12a`, `build*`, `load*`, `sight*`, `calamity*`, `placement*`, `tile*` and `audio`. The other files of `units/` belong to lane `rust-players1`.

Base: `d4fec742cd` for the first half, `c7c21f381d` for the unit files.

## Counts

Run from the repository root. The first pattern is every name that can be one of these objects, the second only units:

```
P='\b(\w+_)?(unit|player|goal|group|class|target|attacker|victim|walker|patient|healer|shooter|launcher|caster|source|handle|contact|owner|area|sector|sub|town|herd|forest|continent)s?\d?: *&?(mut )?(\[|Vec<|Option<|&\[)*(u64|usize)\b'
U='\b(\w+_)?(unit|walker|target|attacker|victim|contact)s?\d?: *&?(mut )?(\[|Vec<|Option<|&\[)*(u64|usize)\b'
git grep -hP "$P" <commit> -- crates/ee_sim/src/astar | wc -l
```

| Directory | All before | All now | Units before | Units now |
| --- | ---: | ---: | ---: | ---: |
| `astar` | 249 | 4 | 122 | 0 |
| `combat` | 362 | 1 | 326 | 0 |
| `formations` | 6 | 1 | 6 | 1 |
| `geom` | 16 | 16 | 1 | 1 |
| `rmap` | 9 | 1 | 2 | 1 |
| `terrain` | 0 | 0 | 0 | 0 |

The one left in `combat` is a test helper's player number. What is left in `astar` is recorded numbers and test helpers that make a handle from a number.

The unit files have more names, so their pattern is longer:

```
Q='\b(\w+_)?(unit|player|goal|group|class|target|attacker|victim|walker|patient|healer|shooter|launcher|caster|source|handle|contact|owner|area|sector|sub|town|herd|forest|continent|complex|other|object|candidate|part)s?\d?: *&?(mut )?(\[|Vec<|Option<|&\[)*(u64|usize)\b'
git grep -hP "$Q" <commit> -- 'crates/ee_sim/src/units/cu_*' | wc -l
```

| Files | Before (`c7c21f381d`) | Now |
| --- | ---: | ---: |
| `cu_*` | 815 | 24 |
| `uu*` | 742 | 51 |
| `uc_*` | 373 | 9 |
| `cls_*` | 348 | 10 |
| `uc?_*`, `uc??_*` | 430 | 6 |
| `uh*`, `eu_*`, `dm*`, `u12a*`, `sight*`, `placement*`, `tile*`, `audio*` | 254 | 243 |

Of the 24 left in `cu_*`, most are the host of the AI conditions (`UaiHost`, lane `rust-players1`), 3 are patrol groups, 2 are continent numbers, 2 are counts and 2 are graphics. The others are a test helper and the list of waiting workers that `uu_body` shuffles. The 51 left in `uu*` are lists of units (`Vec<u64>`, `&[u64]`), which many files outside this lane fill and read, continent numbers, and the test hosts' own maps. What is left in `uc_*`, `cls_*`, `uc?_*` and `uc??_*` is a unit type, the index of a part, and fields and helpers of the tests.

## Done

1. The path search names units by `UnitHandle` and active groups by `GroupId`. The callers in `units/`, `cp/`, `tech/`, `ai/` and `app/` still hold `u64` and convert in the call.

2. The path search names areas by `AreaHandle`, `HerdHandle` and `TownHandle`, and by `AreaRef` where it can be any of the three. The tables, the neighbour lists and the graph search hold `Option<AreaHandle>`. The callers in `units/`, `cp/`, `scenario/` and `app/` convert in the call, except where a whole function only handles pathing areas (the storm's terrain, the terrain archive, the AI's area reader): those are typed.

3. `combat/` names units by `UnitHandle`, players by `PlayerHandle` and upgrades by `StatsHandle`. `EeCombatHandle` (a `u64` that could be any of these) is gone. An attack or heal goal used to hold the saved ids of its units in the handle fields between the load and `RepairPointers`. The ids are now in a field of their own, `saved`, and the handles are `None` until the repair. Where a missing record and a record that names no unit are two different answers (`stored_complex`, the player of `is_seen_by`), the type is `Option<Option<_>>`. The callers in `units/`, `cp/`, `scenario/`, `tech/`, `ai/` and `ee_game` convert in the call.

4. `formations/`, `geom/` and `rmap/` name units and players by their handles. A group still lists its units as `u64`, so `formations::units::members_of` turns such a list into handles: it goes when `Group::units` is typed. A path request owns its members now, instead of borrowing the group's list. The random map's players are `Option<PlayerHandle>`, up to the two callers in `ee_game` that build the list.

5. `cu_*` (the complex unit) names units by `Option<UnitHandle>`, players by `Option<PlayerHandle>` and towns by `Option<TownHandle>`. A link from one unit to another (container, holder, home base, cargo slot and so on) used to be read as a number through `Query`. Those links are now `LinkedUnit`, a query of its own that answers `Option<UnitHandle>`. `UnitStep::handle` and the lookups in `rec.rs` are typed too. The callers in the rest of `units/` and in `ee_game` and `ee_render` convert in the call.

6. `uu*` (placement, searches, conversion, walls, lines of sight) names units and players by their handles. A blocker of a line is `Option<Option<UnitHandle>>`: none asked for, or a wall that no unit stands for. The search for a free farm answers with one `Option`, because only a unit's record has a farm's class. `FindPlacement` names its unit and target by handle. The lists of units that these functions fill are still numbers.

7. `uc_*` (creation, animation, production, death) names units and players by their handles. Creating a unit answers `Option<UnitHandle>`. A creator is one `Option`: an absent creator and a creator that is no unit were always the same case. The class effect of a trail or a wake is a `GraphicEffectHandle`.

8. `cls_*` (movement, flight, transports, gates, the conditions of the goal chooser) names units and players by their handles. The computer player that a path request must check for avoidance is an `Option<PlayerHandle>`.

9. `uc?_*` and `uc??_*` (aircraft, buildings and gates, ground and naval units, creation by class, people, missiles and shots, transports, the notes) name units and players by their handles. A search for a resource answers `Option<UnitHandle>`. The search for a gate's enemy building answers with one `Option`: a unit that a tile lists always has a handle. The former owner of a converted unit is an `Option<PlayerHandle>`.

10. A path request is a `PathRequestId` everywhere: in the path manager, in a group's routes, in a storm, a herd's order, the AI's routes and the checkpoints. The number 0 for "no request" is now `None`.

11. The two kinds of search have their own ids, `TileSearchId` and `GraphSearchId`. They were numbers from two sequences that looked alike. A queue entry says which of the two it runs with `SearchId`, so a release can no longer reach the wrong pool. The ids are never written to a capture or a save.

12. The lists of units that `cls_*`, `uc*`, `load.rs`, the citizens' files and the scenario pass around are lists of handles. A list that keeps a place for a missing unit (a tile's occupants for a blocked mover, a saved load order, the units a transport rejects) is a `Vec<Option<UnitHandle>>`; every other one is a `Vec<UnitHandle>`.

13. A transport's meeting place names tiles by `TileHandle` and continents by `AreaHandle`.

14. A unit's handle is only given as a handle: `Units::handle_of` and `handle_of_opt`, which gave numbers, are gone, and `key_of` and `key_of_opt` are used instead. The conversions between a unit's handle and its number (`UnitHandle::from_u64`, `UnitHandle::opt_u64` and the two old lookups) went from 3,069 lines to 2,826 in items 12 to 14:

```
git grep -hP 'UnitHandle::(from|opt)_u64\(|\bhandle_of(_opt)?\(' <commit> -- crates | wc -l
```

15. The path search names its maps by `MapHandle` (`astar/path_search`, `pm*`, `world_view`, `modifier_obj`, `cm_passes`). Where a job can mean either the current map or a given one, the argument is an `Option<Option<MapHandle>>`: the outer `None` is the current map.

16. A unit's statistics are looked up by the `StatsHandle` that the unit holds (`World::upgrade`, `upgrade_mut`), without turning it into a number first. The arc of a shot (`uu_fill`) and a conversion's saved statistics (`ucp_people`) hold the handle too. The conversions went from 100 lines to 18, most of them in tests or where a player's list of upgrades is read:

```
git grep -hP 'StatsHandle::(from|opt)_u64\(' <commit> -- crates | wc -l
```

17. The maps that creation, placement, levelling (`cls_level`) and the tile links of a unit (`uck_dispatch`) pass on are `Option<MapHandle>`. A map answers only with its handle (`Map::key`, `MapView::key`); the forms that gave numbers are gone.

18. The numbered constants of `combat/` and `tech/` are enums: [typed-operations.md](typed-operations.md), fifteenth round. It takes in the branches `rust-sim-consts` and `rust-sim-consts-2`.

19. The ground that the editor levels for an airport has tests: every piece of the runway takes its own height, and a unit in the hand levels the tile it is asked for.

20. The numbered constants of `ee_game`'s `commands/` and `gamecpp/` are enums or the originals they copied: [typed-operations.md](typed-operations.md), twenty-first round.

21. The save path of `ee_game` answers with `ee_base::fs::Result`, not a number: `PF_OK`, `PF_FAILED`, `PF_BEYOND_END`, `PS_NOT_LOADED`, `PP_NOT_LOADED` and the wrapper `Pf` are gone, and a save function takes the open `GameFile`. Where `ee_sim` still speaks in numbers, `Error::check` and `Error::code` translate, unknown numbers included.

22. A unit's triggers are `EEUnitTriggerID` from the script's names to the goal's answer: `script::Trigger::conditions`, `Condition::event`, `GoalArgs::Event` and `EeCombatConditionIn::event`. The 168 constants `TRIGGER_*` that repeated the enum's numbers are gone (456 uses). The set is closed, because the numbers come only from `TRIGGER_NAMES`: a name that is not there reads as `kTriggerInvalid`, the 0 it was. The number itself is written only in the unit notes, the script's hash and the combat capture. A scenario's triggers are another thing and still numbers.

23. A unit's command is `EEUnitActionID` from the script's names to the goals, the notes and the saves (882 uses in 90 places). The set is closed: `from_id` reads a number, and one that names no action is refused by a checkpoint and read as no command by the older stream, as `kActionInvalid` was before.

24. A tile's terrain is `TerrainType`, a small type over `i32` and not an enum, because a mod's table can bring a number without a name here. 56 constants `TERRAIN_*` are gone. No tile is `None`; only the saved runs still write -1 for a hole. `game_ids::tests::terrain_types` pins the numbers.

25. What a unit gathers, carries or is made of is `ResourceType`, also a small type: a unit in an old save can hold any number, and the tests keep 0xffff_fff0 and `u32::MAX` alive. `STOCKED` lists the five that a player has a stock of; it replaces the loops over 2..7. `saved` and `from_saved` are the only way to the unsigned number in saves, checkpoints and captures. `game_ids::tests::values` pins the numbers.

26. A technology is `TechnologyId` everywhere in the simulation: the nodes and their prerequisites, the lists of a tree, a class's technology, the orders in a production queue, the goals, the hosts of the captures. It was an `i32` with 100000 for "none" in most places and -1 or 0 in others. "None" is an `Option` now, and 100000 is only read and written by `from_record` and `to_record` (tables, saves, captures, Lua). The enum `EETechTreeTechID` (48 uses) and the nine constants that named the same rows again are gone; `known::tech` has the names, as `TechnologyId`. A number that a mod or an old save brings stays valid. The rows of the db tables and of the rules documents keep plain numbers, because `specgen.py` makes them.

    Two defaults changed with it. A producer or a class that nothing filled in researched the first epoch (0) and researches nothing now; this only happens in tests, since every table row and every save writes the field. And a granted unit whose class has no technology is done at once, where the walk looked for a node 100000 that is never there.

27. A storm's kind is `StormKind`. `None` is a storm that was loaded with a number of no kind: it stays in the list, but no route starts from it, as before. The constants `STORM_*`, the enum `EEStormType` and the names that `type_name` gave to kinds that never existed are gone.

28. `EEUnitCategory` lives in `ee_data::unit_category`, and `ee_sim::unit_ids` exports it as before. So the rules documents (`only_category`, `except_category`, the three lists of the elevation rule) and the roles (`Role::is_of`, `Role::is_given`, `Roles::given`) can hold a category too, with `None` for "no category". They had numbers, -1 and 26 constants of their own. The schema has the types `unit_category` and `unit_category_list` for it. The dump of the rules, which `cppgate` compares with the Python side, still writes the numbers.

29. The path finder's recordings name what a record is about: `EntryPoint` (PMRQ) and `Splice` (PMSP) instead of 19 constants and two bare numbers.

30. A unit's family is `FamilyId`, the row in dbfamily. It takes any number, because a mod may add rows. The rows that the rules name are `known::family`, and the data check compares them with the table. `EEUnitFamily` and about 45 constants `FAMILY_*` are gone. A scenario object's filter still holds a number, because it numbers the families in its own way.

31. A unit off the map has no tile. `EeUnitsRtsUnitFields::tile_xy` is an `Option<[i32; 2]>`; it was two numbers, with -10000 for "off the map", and about 280 places tested for that number, some of them only the x, some both. `tile_from_numbers` is the only way in (the x alone decides, as most of the tests did) and `tile_or_far` the only way back: it answers (-10000, -10000) for a unit off the map and is for what writes the number (saves, messages, captures, Lua) or measures a distance. The combat goals, the groups, the transports, the computer player's town and herds and the scenario's effects hold an `Option` too.

    Some places compute with -10000 and must go on doing so: whatever is off the map ends up far from everything, or first in an order. They take `tile_or_far` on purpose:
    - a chain of placed units is sorted by x, so one off the map comes first (`chain_x`);
    - the bounds of an impact are compared as unsigned numbers (`combat/impact.rs`), so -10000 lies outside every map;
    - the computer player sorts its sites by their distance from the town (`town_or_far`);
    - a plane that leaves the map flies to a point 1000 tiles out, and a herd to a far one (`DeparturePlan`, `exit_tile`);
    - a calamity cast at a unit off the map keeps the far point as its place.

    A scenario's areas keep their numbers: their file knows -10000 and -1, and a half set centre. So do headings and camera points, which are floating point, and the remembered tile of a collision, which is only compared with a tile.

    The bytes of a save are the same: `base_unit_and_fraction_record_widths_and_order` and `a_unit_off_the_map_writes_its_old_number_twice` (`units/saving/unit_save_tests.rs`). The list of units off the map that is rebuilt for a save older than that list has the place (-10000, -10000) for each of them, where it took the saved y: every place that takes a unit off the map writes both.

32. What a path search or a fill is for is `MachineType`. It takes any number, because saves and captures hold it. A fill has its type from its kind (`EeAStarFloodKind::machine`), so no caller names both.

33. A unit type is `ClassId` in the technology nodes and prices, the classes a random map asks for, the replaced units, the event effects and garrison upgrades, the calamities, the scenario objects' choice of a class, and the computer players' scripts (`units_bind::class_arg`, `TypeFilter`, the views). "None" is an `Option`. `ClassId::from_record` and `ClassId::to_record` read and write the number (-1 for none); a garrison upgrade in a save has its own pair, because its "none" is 0 (`Load::upgrade_number`, `Load::upgrade_from_number`). The same holds for a computer player's favourite units and their history, an enemy that a script remembers, the speaker of a scenario's message, the one class that a scenario object asks for, and the members of a unit set (its families are `FamilyId`). A saved record that always names a unit type is read with `ClassId::from_saved`: a number that no table can have becomes the last one, which has no class either.

    These hold a unit type as a number on purpose: the wire format of script events (in memory the [queues](typed-operations.md) distinguish the fields), the records that are written as they are (a scenario object, a unit set's row, a ghost, the scripts' save), and the lists of units that share a texture layer. `unit_type` in the files of the random maps is no unit type, but a place in the script's own list of names.

34. An upgrade of the civilization builder is `CivUpgrade`, a category and a level. It was a `u32` with the category above the low 16 bits, and about 40 places took it apart. `from_record` and `to_record` read and write that number for saves, messages and captures; `from_file` and `to_file` the 6-bit form of the original game's files. Neither the category nor the level need exist. `ee_mods` still reads the 6-bit numbers itself: it looks a category up by its place in the changed tables.

35. A special power of a civilization is `CivPower`. It has two numbers, 38 apart: its own, which the record and the recordings hold, and its row in dbcivpowers, which the rules name (`of_row`, `row`). The powers that the code names are `known::civ_power`, and the game compares them with the table when it loads it; `EECivPowerID` and the constants beside it are gone.

36. An area effect is `AreaEffectId`, its row in dbareaeffect. The slots of a unit type keep any number, because the effect of an event sets it and a save holds it; one without a row has no template (`World::area_template`) and no radius (`World::area_radius`). A saved area effect keeps the place of its template and the template's own number, and the load compares both.

37. What a wonder does for its player is `WonderPower`; a number of the table that names none is `None`.

## Left

Nothing of the handles is left: the lists of the searches, the contacts, the formations, a player's upgrades and the graphic objects have their types since the lanes `rust-handles2`, `rust-players1` and the model lanes. The counts above are from the day this lane's part landed. The unit types that stay numbers are in item 33.

## Tile searches (batch 44)

The search machine passes a candidate step as [`TileStep`](../../crates/ee_sim/src/astar/machine.rs).
It holds the start, destination and optional preceding tile. Each point is signed because a search
can probe beyond the map. The storage layer still uses its own missing-node index.

The first step has no parent. The cost modifier still measures the first turn from the off-map
point (-10000, -10000). The same point appears in the captures. Tests cover the turn charge,
wrapping offsets and which corner gets checked first when a diagonal is blocked.

## Search history and pending walkers (batches 64 and 65)

A request's history records the original tile, the optional saved unit and the time. It keeps
the requested tile even when a search adjusts its destination. A unitless entry has all bits
set in the record. Repeating a citizen request checks the most recent entry for that citizen.

A unit waiting for the map keeps its saved ID and destination together. The loader discards
every pending request covered by a loaded search. A graph with no unit skips that step. A tile
search keeps its full unsigned ID. Remaining requests resume last first, resolving the player's
current bucket each time. A live handle can refer to a different generation with the same number.

The focused runs passed 559 and 592 tests. They cover negative coordinates, IDs with the high
bit set, duplicate requests, a graph without a unit, and the original bytes of both history
and pending captures.

## Storing a tile and restoring the goal (batches 74 and 75)

A [node](../../crates/ee_sim/src/astar/storage.rs) holds one signed tile. Both the open and
closed lists look up the same pair of coordinates. The path iterator returns `None` after the last tile.
The search [machine](../../crates/ee_sim/src/astar/machine.rs) keeps its current destination
as a tile too. A search for the nearest reachable tile can change that destination.

The first expansion compares each neighbour against (0, 0) when the start has no parent.
With corner checks off, the search still asks the goal about that diagonal before passing
it over. It always asks about all four sides before computing any cost. A regression test
checked the same order before and after the change.

A separate comparison used all 512 layouts of a three-by-three grid. Each had nine starts,
nine destinations in both hashed and bounded searches and one flood from each start. Both
corner settings gave 175,104 searches in total. The call order, accepted and rejected probes,
cost inputs, destination and storage agreed throughout.

All three storage formats write x then y in the last eight bytes of each node. A test checks
the exact bytes for (−3, 305419896), where the second word has four different bytes. The
saved search test checks two different destinations. With three steps available, the machine
restarts at (3, 3) but the original request is still (7, 5). The test verified that both
survive a save and reload in batches 74 and 75. Both graph seeds and all three tile seeds
matched batch 49 in all 1,249 bytes.

The focused runs passed 488 simulation tests and 4 fuzz crate tests for storage, then 490
simulation tests for the active search.
