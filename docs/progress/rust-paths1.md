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
| `uc_*` | 373 | 13 |
| `cls_*` | 348 | 26 |
| `uc?_*`, `uc??_*` | 430 | 21 |
| `uh*`, `eu_*`, `dm*`, `u12a*`, `sight*`, `placement*`, `tile*`, `audio*` | 254 | 243 |

Of the 24 left in `cu_*`, most are the host of the AI conditions (`UaiHost`, lane `rust-players1`), 3 are patrol groups, 2 are continent numbers, 2 are counts and 2 are graphics. The others are a test helper and the list of waiting workers that `uu_body` shuffles. The 51 left in `uu*` are lists of units (`Vec<u64>`, `&[u64]`), which many files outside this lane fill and read, continent numbers, and the test hosts' own maps. Of the 13 left in `uc_*`, 4 are continent numbers, 1 is the index of a part and the others are fields and helpers of the tests. Of the 26 left in `cls_*`, 12 are continent numbers, 5 are lists of units, 1 is a unit type and the others are fields and helpers of the tests. The 21 left in `uc?_*` and `uc??_*` are 16 lists of units and 5 fields and helpers of the tests.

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

## Not done yet

- `uh*`, `eu_*`, `dm*`, `u12a*`, `sight*`, `placement*`, `tile*` and `audio*` are lane `rust-handles2`'s.
- Lists of units are still numbers (`Vec<u64>`, `&[u64]`): the lists that a group, a tile search or a gate fills and that files of several lanes read. They have to change together.
- `UnitRef::handle` is a `u64`, so code that keeps a `UnitRef` converts it at each call.
- When no caller passes a number any more, the `u64` forms of the lookup traits go too (`UnitHandleKey for u64` and the others that [typed-handles.md](typed-handles.md) lists).

## Left for others

- A formation is still named by a `u64` (`Group::formation`, 0 for none, written and read in `units/`), and a map by its handle's number.
- `geom/graphic_store.rs` names a graphic object by a `u64` or `usize`. The model lanes own that file.
