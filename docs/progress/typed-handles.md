# Typed handles in the simulation

Goals were the pilot. A goal used to travel through the simulation as a `u64` that packed a `GoalId`, and unit handles are `u64` too, so the two could be swapped without a compile error. Goals are now `GoalId`, and "no goal" is `Option<GoalId>`, from the arena out through `units/` and `combat/`. This page is for the lanes that will do the same for units, players and classes.

The work is two commits on top of `5ddfb5eebf`: "Look up goals in the arena by their typed key" and "Carry goals through the simulation as GoalId instead of u64".

## Counts

Run from the repository root:

```
grep -rn "goal: u64" crates/ee_sim/src --include=*.rs | wc -l
```

| Where | Before (`5ddfb5eebf`) | After |
| --- | ---: | ---: |
| `crates/ee_sim/src` | 849 | 0 |
| `crates/ee_game/src` | 3 | 2 |

The two left in `ee_game` (`ui_host/game_cpp.rs`, `ui_host/ui15a_direct.rs`) are one function and its declaration. The value is a position in a unit's queue, not a goal.

The search only sees parameters and fields with that exact name. The compiler is the real check: no goal lookup accepts a `u64` any more.

## Where a packed goal remains

- `ee_game/src/sim_driver/dump.rs` and `path_trace.rs`: the state dump and the path trace print the packed key.
- `ee_game/src/test_fixture.rs` and `fixture/orders.rs`: the fixture's numbered calls carry every argument as an integer.

Saves never held the packed key. They write each goal's kind and fields.

## Recipe

1. **Find out what the integer is.** Read where it is created, before touching any caller. A goal's `u64` was a packed `GoalId`, so `from_raw` recovered it. Units, players and classes are different: see the next section.
2. **Start at the arena.** Make its lookups take `impl Into<Option<GoalId>>`. A caller with a definite key and a caller with an optional one can then both call it, and the functions do not split in two.
3. **Let the old form through for one commit only.** A small trait accepted both `u64` and `GoalId` while the first commit landed. The second commit deleted it. Deleting it is what finds the remaining callers, because each one stops compiling.
4. **Convert a whole call chain at once.** Changing one function in the middle adds a pack and an unpack around it. Change the field that stores the value, the functions that pass it on and the trait methods that return it together. The conversions then disappear.
5. **Choose the type by what callers can pass.** A function that always has a goal takes `GoalId`. Queue entries, dispatch, and combat context take `Option<GoalId>`, because a unit without a goal reaches them.
6. **Return new values in a typed field.** Cloning a goal used to return its key as the `i64` result of the numbered dispatch. It now fills `EeUnitsGoalIo::goal`.
7. **Convert the tests in the same commit.** They are most of the work. See "Tests" below.

## Units, players and classes are issued keys

They used to be the addresses of the boxed records. They are now numbers that a table issues (`crates/ee_data/src/keys.rs`) and never issues twice, so a late handle finds nothing instead of the record that took its place. `crates/ee_sim/src/ids.rs` has a type for each: `UnitClassHandle`, `PlayerHandle` and `UnitHandle`. Each holds a number that is not zero, and "none" is an `Option`.

Classes are done. `UnitClass::as_handle`, the class table's lookups, `ClassRef::Handle`, and the parameters, fields and locals that carry a class all use `UnitClassHandle`. It sorts as the old integer did.

For players and units:

- `UnitId` and `PlayerId` are other names for the same records, not the handle in another form. `UnitId::from_raw(handle)` is wrong. Convert with `units().id_of_handle(handle)`, and back with `handle_of(id)`.
- `UnitView::retained_in` takes a handle and an ID, and falls back to the handle after a repair. Decide what that fallback means before removing the handle.
- Some unit-like `u64`s hold a `GhostId` or a `DoppelgangerId` in packed form (`units/unit/obj_fields.rs`, `app/ghosts.rs`, `units/images/dm_body.rs`). A field that can hold any of the three needs an enum, not a `UnitHandle`.
- A player exists before it has a slot. `player_by_handle` also searches the unplaced players, and `player_handle` can return the handle of a staged one. `PlayerId` names a slot, so it cannot name an unplaced player. `PlayerHandle` can.
- `HumanPlayerHandle` and the other wrappers in `units/players/player_objects.rs` hold an integer that may be 0. The loaded image of a unit keeps a saved player number in one until its links are repaired.

Counts from `grep -rnE "class: u64" crates/ee_sim/src --include=*.rs | wc -l`, and the same for the other names:

| Name | Before (`6fbcf56c75`) | After the class step |
| --- | ---: | ---: |
| `class: u64` | 545 | 4 |
| `player: u64` | 1,097 | 1,097 |
| `unit: u64` | 3,930 | 3,931 |

The four left are not unit classes. `ag.rs` and two in `commands.rs` carry the class of a calamity (see "Traps"), and one in the test host `uc_mock.rs` is a graphic effect.

## Units: `UnitHandle`

The path search (`astar/`) was the pilot for units (lane `rust-paths1`, base `d4fec742cd`). `combat/` followed. The form is the same for the rest of `ee_sim`:

- `UnitHandle` where a unit is certain, `Option<UnitHandle>` where none is allowed. A handle can be stale: no number is issued twice, so a late handle finds nothing. `UnitId`, the arena's key, stays a different type.
- The arena's lookups (`id_of_handle`, `get_by_handle`, `get_by_handle_mut`, `get2_by_handle_mut`) and `UnitView::from_world_handle` take `impl UnitHandleKey`: a `UnitHandle` or an `Option<UnitHandle>`.
- `Units::key_of(id)` and `UnitView::key()` give a unit's handle. `handle_of` and `UnitView::handle()` still give the `u64`.
- To read a link from one unit to another, use `LinkedUnit` (`units/unit/cu_records/mod.rs`): `LinkedUnit::Container.get(world, unit)` answers `Option<UnitHandle>`. `Query` answers numbers and has no links any more.
- An active group is `Option<GroupId>`, not the number of its handle.
- At a border to code that still uses `u64`, convert in the call: `UnitHandle::from_u64(x)` on the way in, `.raw_u64()` or `UnitHandle::opt_u64(x)` on the way out. Do not give the other side a second version of its function.
- `UnitHandle` sorts as the `u64` did, and `None` before every handle, as 0 did (`unit_handles_sort_as_their_numbers` in `ids.rs`). A sort or a `BTreeMap` keyed on a unit may change its type.
- Tests take a handle from `units_mut().insert(..)`, or an unissued one from `UnitHandle::fixture(n)`.

## Areas, towns and herds

An `EEAIArea*` could be a pathing area (continent, path sector, path sub sector, path area, forest, hill, choke point, rectangle), a computer player's herd or a town. They live in three tables and have three handles in `ids.rs`: `AreaHandle`, `HerdHandle` and `TownHandle`. The path search uses them throughout:

- `AreaRef` is the enum of the three. It is for the places that take any of them: the map's list of areas by serial number, and the functions over the record they share (`contains_in`, `area_bytes`, `AreaSample::at`). A list that holds only pathing areas is a `Vec<Option<AreaHandle>>`. Its entry 0 is always `None`, and a freed id leaves a `None` behind.
- The neighbour lists of continents, sectors and sub sectors also hold `Option<AreaHandle>`. A damaged save can file a neighbour that does not exist, and the bytes written back must be the same.
- A lookup in one table takes `impl HandleKey<AreaHandle>` (or `HerdHandle`, `TownHandle`): the handle or an `Option` of it. A function over the shared record takes `impl AreaKey`: any of the handles, their `Option`s or `AreaRef`.
- An `AreaRef` can be stale like any handle. Its kind says where to look, not that the object is there: `area_ref_in` answers that.

## Players, slice by slice

`player: u64` becomes `PlayerHandle`, or `Option<PlayerHandle>` where the old code could pass 0. The order is the network session, the network commands, `ai/`, then `cp/`, `scenario/` and `tech/` together, and `units/` last. `combat/` goes with the path search.

- Typed getters stand beside the integer ones until the last integer caller is gone: `World::player_key` beside `player_handle`, `PlayerView::key` beside `handle`, `WorldView::player_key` beside `player_handle`, `Roster::resolve_key` beside `resolve`. Changing an integer getter in place spread one slice over 153 files.
- `PlayerKey` (`ids.rs`) lets a lookup take a `PlayerHandle`, an `Option<PlayerHandle>` or, for now, an integer. `ee_sim` compiled without the integer forms (lane `rust-keys1`), so only the game crate's last callers still need them; they go with those callers. Do not pass an integer in new code.
- `rec::player_key_in` answers the owner of a unit. The form that answered an integer is gone.
- A unit's graphic has a handle of its own, `GraphicObjectHandle`. `swap_graphic` took it as a `UnitHandle`.
- List what 0 means in a function before you type its argument. `Some(0)` and `None` were sometimes two answers: `conversion_owner` in `scenario/event.rs` uses `Some(0)` for "the published slot is empty", which becomes `Some(None)`.
- An improvement for a unit whose owner slot holds no player no longer asks `can_buy`, so it writes no decision trace line. Asking on behalf of player 0 was an accident of the zero handle.
- `CpHandle`, a computer player's seat, holds a `PlayerHandle` and has no default. A script host without a seat has no bindings either, so the two are one `Option` in its `Config`.
- In `cp/` the computer player's context (`EeCpPlaceCtx`) and the capture scopes hold a `PlayerHandle`, so no function checks it again.
- `PlayerQuery::read` takes an `Option<PlayerHandle>`, because many callers read the player from an object that may have none. An edit (`PlayerEdit`), a live player (`EeUnitsPlayerRefs`) and the save code hold a `PlayerHandle`.
- `register_unplaced_player` and `name_player` return the `PlayerHandle`: a registered player always has one.
- `Relations` in `units/players/player_diplomacy.rs` takes an `Option` where 0 meant "the player of this edit", in `view`, `ally` and `sight`.
- A file import in `tech/civ_session.rs` takes `impl Into<Roster>`: the campaign may call it without a player.

Counts of `grep -rnE "\bplayer: u64" crates/ee_sim/src`: 1,096 at `306193242a`, 1,066 on `d03c25206b` with the network commands and `ai/` done, 911 with `cp/`, `scenario/` and `tech/`, 519 with the player files of `units/`, 398 with the groups and the selection, 387 with the active group's planner, 373 with the complex unit's files, 344 with the goal bodies, 95 with the rest of the player, patrol, gathering and image files, 38 with the lists below and the lanes `rust-paths1` and `rust-handles2`.

### Groups and the selection

- `Group.player` is an `Option<PlayerHandle>`: a detached group has no owner. `Group.units` is a `Vec<UnitHandle>`. A group being loaded keeps its saved unit ids in a field of their own, `saved_units`, until the links are repaired. They used to share `units`, so an id could be read as a handle.
- A member can still be stale, but never 0. Old tests wrote 0 for a member that is gone; they now use `UnitHandle::fixture(999)`.
- `first_unit`, `unit_at`, `member_at` and the `find_unit*` functions return `Option<UnitHandle>`. `UnitHandle::known([..])` gives the tests' expected lists.
- The formations take their members as `&[UnitHandle]`. A formation has a handle of its own, `FormationHandle`, so it cannot be passed for a unit.
- In the active group's planner (`ag*.rs`) a command to a unit takes a `UnitHandle`. A slot, a target and a container are `Option<UnitHandle>`: they can be missing.
- The goal queue's entry points in `goals.rs` take `impl UnitHandleKey`, and its `UnitAddress` answers an `Option<UnitHandle>`. `UnitQueries` holds an `Option<UnitHandle>` too. An order for a unit that does not exist still does nothing.
- A `TownHandle` finds only towns. A test that put a rectangle in a player's list of towns has to make a town now: the `u64` lookup found either.
- An order that names a unit without a complex unit adds nothing and the list goes on. `?` in such a loop would drop the rest of a player's selection message (`an_explicit_list_goes_on_after_a_unit_without_a_complex_unit`).

### Goal bodies

- `Held<T>` says what a goal's link holds: `Held<UnitHandle>` for a unit, `Held<PatrolGroupId>` for a patrol's route. A route used to share the unit's number type.
- An action on a goal takes a `GoalArgs`. It was two `u64`, and each action read its own meaning into them: a unit, a pair, an event, a save's version, a place in a list. Each form has a name now, and an action that needs a unit and gets none does nothing.
- `Cast::new` takes the caster and the target one by one.
- A gatherer's `storage_search` answers `Option<Option<UnitHandle>>`: `None` is "no search was made" and leaves the storage, `Some(None)` is "searched and found nothing" and clears it.
- `Units::insert` gives the `UnitHandle`; the form that gave a `u64` is gone.
- Units named by a bare integer, `git grep -hP '\b(\w+_)?(unit|target|handle)s?\d?: *(u64|usize)\b' -- crates/ee_sim/src/{units,combat,cp,scenario,tech,app,ai}`: 3,037 before, 2,618 after, 556 with the slice below, `rust-paths1`'s files and the typed `world/`; 147 with the typed player lists, `rust-paths1` and `rust-handles2`.

### Units still named by a number

Outside `ee_sim`'s tests no lookup of a unit takes a number any more. About fifty places had the handle, made a number of it, and the lookup made a handle again; the `u64` forms of the lookups hid that.

The number forms themselves are deleted: `UnitHandleKey for u64` (`ids.rs`), `UnitAddress for u64` (`units/unit/unit_queries.rs`), `From<u64>` for `UnitKey` and for `UnitRef` (`world/unit.rs`). A test names a unit by its `UnitHandle`, as the game does.

`UnitHandle::from_u64` and `from_raw` stood 1,798 times before that slice:

| Where the number comes from | Count | What becomes of it |
| --- | --- | --- |
| The live tests' driver (`fixture/`): its calls carry numbers | 5, now 9 | Stays. It becomes a handle where the driver reads it |
| Saves, messages, Lua | 0 | |
| Tests: a plain number or a constant | 1,151 | `UnitHandle::fixture(n)`; in `ee_sim/src` only, `fixture` is private to its tests |
| Tests: six helpers that return a `u64` (`unit` in `group_obj_tests.rs`, `add` in three `cls_*` files, `training_session`, `carrier_world`, `land_transport`, `soldier`) | 195 | Change what the helper returns |
| Tests: `from_u64(x.as_handle())` | 64 | `x.key()`. `Unit::as_handle` is deleted |
| Tests, mocks and replays: the rest | 374 | With the file, when somebody is in it |

The tests that used the four forms are done, 51 files of `ee_sim`. Next come the plain numbers, then the helpers. Rules for such a script:

- Change the text first and let the compiler name the rest: it stops at a crate's first broken layer, and names one element of an array per run.
- A 0 for "no unit" is `None`. `fixture(0)` panics.
- Change where a name is made (its `let`, its constant, the helper), not each use of it.
- A golden, a log or a recorder that compares numbers keeps them: the handle becomes a number at the comparison.
- Afterwards compare the number literals, the asserts and the `#[test]` lines of every hunk with the version before. Only a 0 that became `None` may differ, or a suffix that went (`99u64`).
- Compile twice: the whole workspace, and `cargo check -p ee_sim --all-targets --features ee_sim/test-rng`. In the workspace `ee_game` turns on `ee_sim`'s `test-world`, so a test under `cfg(not(feature = "test-world"))` is left out there without a word.

#### By script: slices C, D and E

Three slices took the plain numbers for units out of `ee_sim`'s tests. A script made them and the compiler pointed at the
places. Only tests changed, no behaviour.

| Slice | What | Edits by hand | Files | `from_u64` and `from_raw`, before and after |
| --- | --- | --- | --- | --- |
| C | A plain number becomes `fixture(n)` | 7 | 79 | 1,556, 508 |
| D | The helpers return a handle | 40 | 4 | 508, 384 |
| E | `from_u64(x.as_handle())` becomes `x.key()` | 0 | 10 | 384, 361 |

`uu_body_tests.rs` and `cls_condition_tests.rs` keep their constants as numbers, because their recorders use them so.

### Patrols, the player's bookkeeping, hits, images and models

- A route's points are `Vec<UnitHandle>`. A route that is still loading keeps its saved ids apart from its points.
- The player's unit bookkeeping (`player_units.rs`, `player_roster.rs`, `player_areas.rs`, `player_lists.rs`), the AI conditions (`uai*.rs`), the physics steps (`pm*.rs`), hits (`eu_hit.rs`), the technology cases (`tech_cases.rs`) and the models of `host_fwd.rs` take a `UnitHandle`, or an `Option` where a link can be empty.
- `RecordUpdate` is an edit of a unit by default, and its target is a `UnitHandle`. An edit of an image is a `RecordUpdate<u64>`, with its own `ImageEdit`, so a unit's edit cannot run on an image.
- `EeUnitsPlayerUnit` answers `Option<UnitHandle>` for its complex unit and its container.
- `Completion::Building` names the builder's `UnitHandle`, and the plan and the offer of a technology hold an `Option<PlayerHandle>`.
- `airport_slot` answers the aircraft of a slot as an `Option`: an empty slot and an airport without that slot were both 0.
- A place that moves a unit (`u12a_small.rs`) takes `impl Into<Option<UnitHandle>>`, because half of its callers know their unit and half read a link.
- What still holds numbers: the units on a tile, the pairs of a unit swap (`units_swapped`), the unit of an image and of an off-map record (they hold saved ids while a game loads), and `unit_sweep.rs`, a test tool.

### The player's lists and the links in the records

- `EeUnitsPlayerLists` has a field for each list instead of 16 integer lists and a `PlayerList` that picked one. Units are `Vec<UnitHandle>`, routes `Vec<PatrolGroupId>`, allies and sight sharers `Vec<PlayerHandle>`. The saved ids of a loading game have fields of their own.
- The towns and herds are `Vec<Option<_>>`. A loading game sizes them before their areas exist, and an archive keeps the holes. A walk skips a hole.
- `HeldUnits` names the four lists that hold a reference to each unit. Only they go through `apply`, which reports the references; the other lists are plain vectors.
- The area roster (`player_areas.rs`) takes an `OwnedArea`, a town or a herd by its handle. Its kind and number used to be two arguments that could disagree.
- `mFirstUnit`, `mLastUnit`, `mViewedUnit` and `mSelectedViewedUnit` are `Option<UnitHandle>`, and so is the head of a unit bucket.
- An order (`unit_order`) and a cast name their player, route and calamity class by `Option<PlayerHandle>`, `Option<PatrolGroupId>` and `Option<CalamityClassHandle>`. The wrappers of `units/goals/host/mod.rs` that held a number for each (`UnitRef`, `PlayerRef`, `PatrolRef`, `CalamityRef`) are gone.

### Technologies: `TechNodeId`

Lane `rust-nodes1`. A technology's node went through prices, payments, refunds, the build queue, research, insurance, split orders and the units' casts as `node: u64`, packed like a goal used to be. It is `TechNodeId` now, and `Option<TechNodeId>` where a unit or class may have none.

```
git grep -hP '\bnode: u64' HEAD -- crates/ee_sim/src | wc -l
```

75 before (`3e2c147bb3`), 0 after. Nothing behaves differently.

- `Price::node` and `AffordQuote::node` are optional: a unit class without a technology has a price too.
- `GoalId`, `PatrolGroupId` and `TechNodeId` share the test helpers `fixture`, `tag` and `tagged` (`trace_tags!` in `ids.rs`), so logs of invented numbers stay as they were.
- A split order names its town by `TownHandle`, and a point of a route names its patrol group by `PatrolGroupId`.

### Declared changes: units/ without a unit

No game path reaches these. Each is what the code does when a number that was never 0 in play is missing.

| Case | Before | Now |
|---|---|---|
| A patrol point that could not be created | Put a 0 into the route | Adds nothing |
| Adding a point through a unit or goal without a route | Panicked | Does nothing |
| `kill_for`, `kill_resource`, `resource_taken`, `invalidate`, `queue_kill` for unit 0 | Ran, and found no unit at each step | Return first |
| `obstacle` for unit 0 | Drew a random number, then found nothing | Draws nothing |
| Removing an air base, clearing its queue, the off-map records, `begin_move`, `register_site` for no unit | Found nothing | Do nothing, or answer `None` |
| `cu_create_init` when the session was replaced while the facing was drawn | Went on with unit 0 | Answers `None` |
| A hit on no unit; `cancel_paths`, `lose_unit`, a unit's media or scaled model for no unit | Found nothing | Do nothing |
| A search for a resource in reach without a center | Panicked | Ignores the candidate |
| A farm's drop site without a complex unit | Read unit 0's place | Is skipped |
| `airport_slot` without an aircraft | Gave a slot with unit 0 | Ends the scan |
| A unit being loaded whose creation gave 0 | Panicked in the loader ("live unit") | Panics one step earlier ("a loaded unit is created") |

### Declared changes: the player's lists

No game path reaches these.

| Case | Before | Now |
|---|---|---|
| A unit class that creates no unit for a pending placement | Put a 0 into the pending units, which ended their walk early | Adds nothing |
| A list that a callback shortened during its teardown | Visited 0 for each slot that was gone | Skips the slot |
| A herd picked at random past the end of the candidates | Asked herd 0 to take the animal | Rejects the animal |

### Declared changes: goals without a unit

No game order reaches these. They are what the body does when a number that was never 0 in play is missing.

| Case | Before | Now |
|---|---|---|
| An action that needs the unit that runs the goal, without one | Panicked or worked on unit 0 | Does nothing |
| A load order for a passenger that no longer exists | Kept a 0 in the order's list | Leaves it out. `boarding.rs` checks the passenger just before |
| An unload order whose carrier is gone | Panicked | An empty unload order |
| Replacing a building, a cast's target or a carrier by nothing | Held 0 | Holds nothing |
| A load order's meeting point without a container | Read unit 0's tile | Does nothing |

### Declared changes: calls without a player

A handle cannot be 0, so a call that could pass player 0 now decides before the call. This list says what the old code did with 0, read from `0237d13ab2`. The tests do not reach most of these cases.

The scenario:

| Case | Before | Now |
|---|---|---|
| A stance order whose sender slot is empty | Panicked ("live player") | Does nothing |
| A stance order whose target slot is empty | Changed the sender's stance toward itself, because 0 meant "this player" | Does nothing |
| A game result for an empty slot | Panicked ("game result player") | Ends that step without a result |

The groups and the selection:

| Case | Before | Now |
|---|---|---|
| A formation order (`netmsg/accepted.rs`) without a player | Panicked ("formation player") | Does nothing |
| Deselecting a unit that has no owner (`uu_body.rs`, `cu_fwd_view.rs`, `actions/effects.rs`) | Read the selection of player 0: no groups and no view | Does nothing |
| A selection order whose sender slot is empty | Read the selection of player 0 | Does nothing |

`ee_game`, where the old call did something:

| Call | Before | Now |
|---|---|---|
| `server.rs` `execute_selection` without a local player | Ran the message, with no selection to swap | The same. The first conversion dropped the message; `LocalSelection::server` fixes that and has a test |
| `world.rs` and `app_direct.rs` `set_stance` (also `gaia_stances`) toward an empty slot | Changed the first player's stance toward itself | Does nothing |
| `editor_selt_ffi.rs` `reload_tech` for an empty slot | Took the shared wonder bonus from every player, found no tree to reload, then panicked in `remove_killed_units` | Does nothing |
| `state.rs` `store_player` with 0 and no starting resources | Cleared the staged slot | Leaves the slot. Its three callers pass a new or a loaded player, never 0 |

`ee_game`, where the old call panicked:

| Call | Before | Now |
|---|---|---|
| `world.rs` `set_stance` by an empty slot | "live player" | Does nothing |
| `world.rs` `set_player_game_result` (it has no caller) | "game result player" | Does nothing |
| `world.rs` `world_add_computers`, the resources of a new computer player | "resource owner" | Skipped. The player was made just before |
| `world.rs` `world_replace_player`, the allies of an empty slot | "live player" | Skips the slot |
| `world.rs` `world_create_players`, an empty staged slot | "installed technology tree" | Panics earlier, "loaded player" |
| `state.rs` `create_loaded`, claiming a slot | "loaded scenario player" | Skipped. `scenario_seats` picks only slots with a player |
| `editor_selt_ffi.rs` `all_media`, unloading | "live player for mLists" | Does nothing |
| `editor_selt_ffi.rs` `remove_killed_units` | "unit owner" | Does nothing |
| `editor_whole_ffi.rs` `plan_wall` | "the tree's tech node" | The same panic, before the new `expect` |
| `ui15a_direct.rs` `selected_group_take_formation` without a local player | "formation player" | Does nothing |
| `rts/world.rs` `player_checksum` | "checksum player" | Does nothing. Its caller skips empty slots |

`ee_game`, where the old call did nothing or answered "no", as now:

- `can_produce` (`game_actions_ffi.rs`, `ui14a_direct.rs`): false.
- `add_pending_units`, `release_pending_units` and `all_media` when loading (`editor_selt_ffi.rs`, `app_direct_ops.rs`, `world.rs`, `sim_host.rs`, `unit_sweep.rs`): an empty walk.
- `player_unit_in` (`hud_views.rs`, `editor_actions_ffi.rs`, `rts/world.rs`, `records.rs`): no unit.
- `town_contains_in` (`ambient_io.rs`) and `has_human_ally` (`state.rs`): false.
- `register_areas`, `assign_herds`, `assign_towns` (`ui14a_direct.rs`) and `refresh_town_groups_in` (`ui_game_calls.rs`): no areas.
- `sc_hk_update_selection` (`es_direct.rs`), `selected_bounds` (`game_actions_ffi.rs`, `cu_direct.rs`) and the acknowledgement (`message.rs`): no selection.
- `EventBatch::flare` (`message.rs`) and `EventBatch::message` (`ui15a_direct.rs`): no player with an event list.
- `refresh_terrain_visibility` (`world.rs`, twice), `remove_ally` (`persist_save.rs`) and `Departure::record` (`world.rs`): nothing to change.
- `player_clear`, `flare` (`sim_host.rs`), `notify_loaded`, `kill_all`, `restart_towns_in`, `restore_patrols`, `kill_stranded_units`, `player_alloc::delete`, `load_player`, `add_pending` (`editor_whole_ffi.rs`) and `update_population_limit`: the old code already tested for 0 before the call.

## Outside units/: cp/, tech/, scenario/, netmsg/, ai/, app/ and world/

Lane `rust-handles1`, base `942f1ee738`. The computer player's herds, towns, resource centres and units, and in `tech/` the calamity casts, classes and contagions, the area effects' units and the tech tree's nodes. New handles in `ids.rs`: `CenterHandle`, `CastHandle`, `CalamityClassHandle` and `ContagionFunctorHandle`, and `UnitSetHandle` for a unit set's index plus one. Tech nodes are `Option<TechNodeId>` instead of the packed key. `units/` still takes integers in most places and converts at the call.

Counts of parameters and fields named like a unit, player, group, area, class or another record but typed `u64` or `usize`. Run `census.sh DIR` with this content:

```
N='(\w+_)?(unit|target|handle|player|owner|group|area|town|herd|forest|continent|sector|sub|class|node|goal|builder|citizen|worker|site|resource|building|tech|epoch|key|obj|object|ally|enemy|civ|wonder|calamity|who|dest)s?\d?'
grep -rnP "\b$N: *&?(mut )?(\[|Vec<|Option<|&\[|Box<|HashMap<|BTreeMap<|BTreeSet<)*(u64|usize)\b" --include=*.rs "$@"
```

| Directory | Before (`942f1ee738`) | After |
| --- | ---: | ---: |
| `cp/` | 162 | 2 |
| `tech/` | 167 | 3 |
| `scenario/` | 85 | 11 |
| `netmsg/` | 69 | 1 |
| `ai/` | 27 | 5 |
| `app/` | 24 | 1 |
| `world/` | 78 | 38 |

What is left outside `world/` is not a handle: slot numbers, counts and masks of players, the number of a saved group, an area's packed fields, and plain numbers in tests.

In `world/`:

- A tile's units are `Vec<UnitHandle>`. A list with a 0 in it can no longer be made. Tests that put one there use a handle no unit has.
- A tile has a `TileHandle`, and an upgrade's `register_upgrade` returns its `StatsHandle`.
- The lookups of maps, tiles and upgrades take `impl HandleKey<_>`, like those of herds and towns: the handle or an `Option` of it.
- An effect's units (`EffectPlace`) are `Option<UnitHandle>`. A `GroupView` holds a `GroupId`.
- Left as they are: `handle_map.rs`, the table under all of these, which is keyed by the number; the handles of graphics, sounds and storms, which are not simulation records; `UnitRef` and `UnitKey`, which only `units/` uses. `Keyed`, the store of the calamity helpers and the environment managers, still gives out plain numbers.

A network message keeps its bytes. Its readers and writers still use the 32-bit ids of the wire. Only what a message became after the lookup changed its type.

### Declared changes: calls without a unit, town or herd

| Case | Before | Now |
|---|---|---|
| The entry points in `cp/` and the ones it calls in `units/`, with a zero town, herd or unit | A lookup that found nothing | Do nothing |
| A notification with a zero unit | Went to the computer player's path, which found no unit, and wrote its capture note | Goes to the plain player path, without the note |
| A search for a house around a resource centre without a main building | Searched, and found nothing | Stops at once |
| `order_common` in `ai/next_host.rs` for a zero unit | Every step found nothing | Returns first |
| A calamity's drop or meteor, when the creation of its unit gave 0 | Flushed the (empty) output, then returned | Returns first |
| An area effect for a zero unit (`AreaLinks::clear_unit`, `select`, `install_generated`) | A panic, or a load followed by a release | Does nothing |
| A scenario effect's graphic or area refresh for a unit that is gone | Asked for the media of unit 0, which made nothing | Asks for nothing |
| A Lua AI's resource centre with a unit that no longer resolves | Listed it as 0 | Leaves it out |
| A damage notice to a Lua AI about unit 0 | Was queued, then found no unit | Is not queued |
| A footprint linked for a missing unit (`link_footprint`) | Put a 0 in the unit lists of its tiles | Does nothing |
| A saved tile list with an empty entry | Would have been written as `0xffffffff` | Cannot occur |

## units/: media, sounds, placement and sight

Lane `rust-handles2`. The files of `units/` that no other lane was changing at the time. The counts are those of `census.sh` above.

| Files | Before | After | What is left |
| --- | ---: | ---: | --- |
| `audio.rs` | 20 | 17 | The numbers of sounds |
| `placement.rs` | 17 | 10 | The links of the placed units, see below, and a count |
| `sight.rs`, `sight_host.rs` | 22 | 0 | |
| `tile_sight.rs`, `tile_sight_host.rs` | 24 | 1 | A test's unit, which goes to the doppelgangers |
| `upgrade_media.rs` | 2 | 0 | |
| All of `units/` | 956 | 895 | |

"Before" is the landing branch it was merged with, `landing-b20`. That had already dropped most of `upgrade_media.rs` and typed the players' files. With the class files of `rust-paths1` in `landing-b21` the two numbers are 555 and 494.

`update.rs`, `actions.rs`, `unload.rs` and `explore.rs` had integers for a mine, an airport, a unit to heal and a passenger, under names the census does not look for.

- **`HEAD` in `placement.rs`.** A placed unit's `prev` is another unit, 0 for none, or `HEAD` (1) for the first. The type needs a third case, and `RtsUnitLink` is read in files of other lanes. It stays a number until they have landed.
- **Two kinds of "none".** A miner's mine is `Option<Option<UnitHandle>>`: without a mine nothing happens, with a mine that is gone the step still runs. A tile in `tile_sight::Change` is the same: not looked up yet, or looked up and missing.
- **The map of a random map** (`rmap/object.rs`) and of an attack path (`combat/world.rs`) is `Option<MapHandle>`. The path search under it still takes the number.

**What is next in `units/`**: the maps in `uc_*`, the links in `placement.rs`, and the numbers of sounds and graphics in `audio.rs`, `host_fwd.rs` and `graphics_needed.rs`.

| Declared change | Before | Now |
|---|---|---|
| A 0 in the list of players who share a building's sight | Its tiles were counted for player slot 0 | Is left out. Nothing puts a 0 there |

## units/: saved games and remembered units

Lane `rust-handles3`, two slices on top of `rust-handles2`. The counts are taken after the merge with `landing-b21`, which has the class files of `rust-paths1`.

| Files | Before | After | What is left |
| --- | ---: | ---: | --- |
| `world_save.rs` and its tests | 3 | 1 | The map a test installs |
| `dm_*`, `dop_*` (the remembered units, "doppelgangers") | 59 | 0 | |
| All of `units/` | 494 | 431 | |

- **An image is a `DoppelgangerId`** everywhere, also in the record updates (`RecordUpdate<DoppelgangerId>`), the minimap and the renderer. The function that unpacked one from an integer is gone.
- **`ImageLink` in `obj_fields.rs`** is the link of an image to its unit and to the player who sees it: `None`, `Saved` with the number from the file, or `Live` with the handle. A loaded image has the saved numbers until the first tick repairs it. The field used to hold either in the same integer.
- **The save's bytes are the same.** The version stays 0.301.

| Declared change | Before | Now |
|---|---|---|
| An image between the load and its repair | Its saved unit id and player place were looked up as if they were handles, and found nothing or, if such a number had been issued, a stranger | It has no unit and no player until the repair |

## units/: contacts, placement, health, orders and maps

Lane `rust-handles4`, on top of `rust-handles3` and the class files of `rust-paths1` (`rust-paths1-maps`).

| Files | Before | After | What is left |
| --- | ---: | ---: | --- |
| `uu.rs`, `uu_*` (placement and the searches round a unit) | 55 | 22 | Units and players that tests build by number, a class's place in its table |
| `eu_*` (health, death, movement, gathering) | 11 | 0 | |
| `uh_*` (the hosts of unit orders) | 13 | 0 | |
| `unit_sweep.rs`, `sweep_game.rs` | 8 | 0 | |
| `ffi.rs`, `update_views.rs` | 4 | 2 | A group's packed key in `unit_order`, a test's unit |
| All of `units/` | 354 | 249 | |

- **Maps.** `World::install_map` and `name_map` return a `MapHandle`. `MapSource` and the published world's `map_handle()` hold an `Option` of one. `MapSource::Active(None)` is the active map, whichever it is, and was 0. The maps of `uc_*` and `cls_level.rs` are still numbers (`rust-paths1`).
- **Tiles.** `rec::tile_of` gives the handle of a unit's tile. The placement checks take `Option<TileHandle>`, because off the map is an answer of its own.
- **Continents.** A placement compares `Option<AreaHandle>`. Two tiles without a continent are not on the same one.
- **The id table.** `UnitLookup::resolve_in` gives `Option<UnitHandle>`. All its callers turned the number into one.

| Declared change | Before | Now |
|---|---|---|
| An entry without a unit in a tile's list (`units_on_tiles_in`, `units_in_rectangle`) | Was listed as 0 | Is left out |
| A contact added to or removed from no unit | Looked unit 0 up and found nothing | Does nothing |
| The editor lifts or moves no unit | Ran on unit 0 and changed nothing | Returns at once |
| A cheat's building without a complex unit | Unit 0 was completed, which did nothing | Is not completed |

## units/: the placed chain, unit orders' groups and placement ghosts

The chain of placed units links `UnitHandle`s, a unit order names its group by `GroupId`, and a placement preview names its ghosts by `GhostId`. Lines in `units/` with a raw number for an object: 249 before, 233 after.

| Declared change | Before | Now |
|---|---|---|
| A preview whose class is missing | Went on with ghost 0 | Makes no ghost |
| A chain change for no unit | Ran on unit 0 and changed nothing | Does nothing |
| Resorting a unit that is not in the chain | Looked its neighbours up | Returns at once |

### Where units/ does something else than before, and the test that says so

The declared changes of `rust-handles2` to `rust-handles5` in the tables above, each with its test.

| Case | Test |
|---|---|
| A preview whose class is missing makes no ghost | `ghost_make_tests.rs` `a_preview_whose_class_is_missing_makes_no_ghost`; over the game's host, `ghost_preview.rs` `a_class_the_world_does_not_have_gets_no_ghost` |
| A chain change for no unit does nothing | `placement.rs` `the_tile_chain_links_after_a_head_or_a_unit` |
| Resorting a unit that is not in the chain returns at once | The same test |
| A tile's entry whose unit is gone is left out | `uu_cases.rs` `a_tile_list_entry_whose_unit_is_gone_is_left_out` |
| A contact that names no unit changes nothing | `cu_records.rs` `a_contact_that_names_no_unit_changes_nothing` |
| A cheat's building without a complex unit is not completed | `uh_body_tests.rs` `the_cheats_units`: the host answers no complex unit, and completing panics |
| A loaded image has no unit and no player until the repair | `obj_fields.rs` `tile_lookup_checks_both_the_owner_and_dense_slot` |
| The editor lifts or moves no unit | No test: `editor_place_host.rs` is not built in tests. `eu_body::game::move_to_in` takes a `UnitHandle`, so it cannot be called without a unit |
| A 0 among the players who share a building's sight | No test: the list is a `Vec<PlayerHandle>`, which cannot hold a 0 |

### The older declared changes, and which have a test

Read from the code on 2026-12-23, on `landing-b24`. A case is ruled out when the function cannot be called without the unit or player any more; the early return is then in its caller, mostly without a test. A row whose functions differ is split here. Of 56 rows, 12 have a test, 26 are ruled out and 18 have no test.

Found on the way: `farm_drop_sites` never ended for a farm that is gone, or whose class has the size 0. It finds no site now, and `a_farm_without_a_size_has_no_drop_sites` in `uu_tests.rs` holds it.

"Units/ without a unit":

| Case | | Where |
|---|---|---|
| A patrol point that could not be created | Test | `patrol_group_tests.rs` `a_point_that_was_not_created_leaves_the_route_as_it_was` |
| Adding a point through a unit or goal without a route | Test | `patrol_group_tests.rs` `an_order_without_a_route_gets_no_point` |
| `resource_taken`, `invalidate`, `queue_kill` for unit 0 | Ruled out | They take a `UnitHandle` |
| `kill_for` for unit 0 | No test | It takes an `Option` and returns. Built only outside tests |
| `obstacle` for unit 0 | Ruled out | `uai_cond::obstacle` takes a `UnitHandle` |
| The off-map records, `register_site` for no unit | Ruled out | `OffMapOp` and `register_site` hold a `UnitHandle` |
| `begin_move` for no unit | Test | `eu_body_tests.rs` `moving_no_unit_moves_nothing` |
| Removing an air base, clearing its queue | Ruled out | `remove_airport` and `clear_airport_queue` take a `UnitHandle`. For 0 they returned at once before, too |
| `cu_create_init` when the session was replaced | No test | Built only outside tests |
| `cancel_paths`, `lose_unit` for no unit | Ruled out | They take a `UnitHandle` |
| A hit on no unit | Ruled out | `run_take_hit` takes a `UnitHandle` |
| A unit's scaled model for no unit | No test | `host_fwd.rs`, built only outside tests |
| A unit's media for no unit | Ruled out | `install_model` takes a `UnitHandle`. Its caller in `uc_create.rs` skips it when the creation gave no unit. Before, `load_media` ran and found no class |
| A search for a resource in reach without a center | Ruled out | The search takes its worker and its center as a `UnitHandle` (`ResourceRequest`); all three callers had one |
| A farm's drop site without a complex unit | No test | Not reachable: a granary is a complex unit. The result is the same as before: the empty record of unit 0 was not built, so the site was skipped |
| `airport_slot` without an aircraft | Ruled out | It takes a `UnitHandle`. Its caller in `uca_flight.rs` ends the scan, without a test |
| A unit being loaded whose creation gave 0 | No test | A panic in `rts_player_save.rs` |

"The player's lists":

| Case | | Where |
|---|---|---|
| A unit class that creates no unit for a pending placement | No test | `add_pending` adds nothing, but `Publication::publish` counts the unit in its class all the same, as before. Only a session replaced while the facing is drawn gives no unit |
| A list that a callback shortened during its teardown | Test | `player_lists_tests.rs` `area_deletion_keeps_its_original_bound_but_repair_observes_later_entries` |
| A herd picked at random past the end of the candidates | Test | `player_areas_tests.rs` `a_draw_past_the_candidates_joins_no_herd` |

"Goals without a unit":

| Case | | Where |
|---|---|---|
| An action that needs the unit that runs the goal, without one | No test | `actions/`: these branches are built only outside tests |
| A load order for a passenger that no longer exists | Test | `goal_calls.rs` `registered_load_binds_the_live_carrier_and_sort_order_before_callbacks`: an id nobody has, and one that is gone |
| An unload order whose carrier is gone | No test | `goal_calls.rs` `unload_in` |
| Replacing a building, a cast's target or a carrier by nothing | Ruled out | The only source is the queue of swapped units, and it holds pairs of `UnitHandle`. Before, `Held::of(0)` was also nothing |
| A load order's meeting point without a container | Test | `load.rs` `a_garrison_order_without_a_building_has_no_meeting_point` |

"Calls without a player":

| Case | | Where |
|---|---|---|
| A stance order whose sender slot is empty | No test | `player_effects.rs`, the scenario's host. The network order's `stance.rs` has no such test either |
| A stance order whose target slot is empty | No test | The same |
| A game result for an empty slot | No test | `world_views.rs` `player_result`, built only outside tests |
| A formation order without a player | Test | `bodies.rs` `a_formation_order_without_a_player_changes_no_group` |
| Deselecting a unit that has no owner | Ruled out | `deselect_unit` takes a `PlayerHandle`. The three callers that return first are built only outside tests |
| A selection order whose sender slot is empty | Ruled out | `AcceptedSelection::prepare` makes no selection for an empty slot, now and before, so no step runs without a player |
| `execute_selection` without a local player | Test | `player_body.rs` `a_server_without_a_local_player_still_runs_the_message` |
| `set_stance`, `gaia_stances` toward an empty slot | No test | `gamecpp/world.rs`, `app_direct.rs` |
| `reload_tech` for an empty slot | Ruled out | The host takes a `PlayerHandle`. `editor_selt.rs` returns first for an empty slot, without a test |
| `store_player` with 0 | Ruled out | The function is gone. A staged slot is set with a `PlayerHandle` |
| `set_stance` by an empty slot | No test | `gamecpp/world.rs` |
| `set_player_game_result` | No test | It still has no caller |
| `world_add_computers`, the resources of a new player | Ruled out | `player_alloc::new` gives a `PlayerHandle` |
| `world_replace_player`, the allies of an empty slot | Ruled out | `transfer_allies` takes a list of `PlayerHandle` |
| `world_create_players`, an empty staged slot | No test | A panic |
| `create_loaded`, claiming a slot | Test | `state.rs` `a_scenarios_people_take_its_open_players_in_order`: only slots with a player are picked |
| `all_media` (unloading), `remove_killed_units` | Ruled out | They take a `PlayerHandle` |
| `plan_wall` | No test | The same panic as before |
| `selected_group_take_formation` without a local player | No test | `ui15a_direct.rs`, built only outside tests |
| `player_checksum` | Ruled out | It takes a `PlayerHandle` |

"Calls without a unit, town or herd":

| Case | | Where |
|---|---|---|
| The entry points in `cp/` | Ruled out | They take handles. Read from the signatures of a few, not of all |
| A notification with a zero unit | Ruled out | `unit_placed`, `unit_taken` take a `UnitHandle` |
| A search for a house without a main building | Ruled out | `find_house_site` takes a `UnitHandle` |
| `order_common` for a zero unit | Ruled out | It takes a `UnitHandle` |
| A calamity's drop or meteor whose unit was not created | No test | Built only outside tests |
| An area effect for a zero unit | Ruled out | `clear_unit`, `select` and `install_generated` take a `UnitHandle` |
| A scenario effect's graphic or area refresh for a unit that is gone | Ruled out | `area_effect_applies` asks for the complex unit first, and the graphic walk skips a unit without one. Both did before |
| A Lua AI's resource centre with a unit that no longer resolves | Test | `next_resources.rs` `centers_keep_member_order_and_resolve_live_ids_in_their_own_world` |
| A damage notice to a Lua AI about unit 0 | Ruled out | The event holds a `UnitHandle` |
| A footprint linked for a missing unit | Test | `uu_world_tests.rs` `a_footprint_for_no_unit_changes_no_tile`: no handle. The callers look the unit up first, so a handle of a unit that is gone does not get here |
| A saved tile list with an empty entry | Ruled out | A tile holds a `Vec<UnitHandle>` |

## The last numbers in `ee_sim`

What was still passed as an integer in the simulation's production code: units off the map, a herd's player, the class upgrades, groups and the hot-key group a selection remembers, sounds, graphic objects and effects, buttons, upgrade tables, scripts, tiles, unit sets and the scenario manager. None is `None`.

Conversions in `crates/ee_sim/src`, without tests, fixtures and `ids.rs`:

| What | Before (landing-b25) | After |
|---|---:|---:|
| `Handle::` or `Id::` with `from_u64`, `from_raw`, `opt_u64`, `opt_raw` or `raw_u64` | 275 | 38 |
| `.raw_u64()` and `.as_handle()` | 232 | 66 |

Most of the 66 are `Player::handle`'s and a class's own typed accessors. The 38 are where a record is read from a table, a script or a saved game, and a few single ones that the list at the end names.

The kinds of link:

- `ImageLink` (`units/unit/obj_fields.rs`) is `None`, a saved number, or a live handle. A loaded image uses it until its links are repaired.
- `HotKeyLink` (`world/group.rs`) is `None`, a group, or a slot of a saved game.
- `GraphicEffectId` is a row of the effect table, counted from one.
- A slot's player is `SlotPlayer` (`units/unit/cu_records/mod.rs`), a typed read beside the integer queries.

| Declared change | Before | Now |
|---|---|---|
| A placement for a player who is gone | Panicked ("live player") | Does nothing |
| The hot-key alarm | Asked for its sound twice | Asks once |
| A cue without a sound | Told "silent" from "no cue" | Both are no cue |
| The free unit's set | Asked by the set's handle | Asked by its index. A missing set still contains nothing |

The goals' debug text and the goal operations that nothing sent are deleted, with the tests that only called them.

## The game crate: players, units and classes

`gamecpp/records.rs`, the picker, the camera, the effects' host, the ghosts of a save, the editor and the simulation driver name players, units and classes by handle. None is `None`.

| `crates/ee_game/src` | Before (landing-b23) | After |
|---|---:|---:|
| Lines with a raw number for an object | 158 | 132 |
| Conversions between numbers and player, unit and class handles (`from_raw`, `from_u64`, `opt_raw`, `opt_u64`) | 298 | 183 |
| Uses of `P` in `gamecpp/` | 521 | 407 |

The number forms that were kept for other lanes (`player_at`, `map::local_player`, `unit_player`, `complex_of` and their like) are gone with their last callers.

### The world's players and maps

`EeRtsWorldFields` holds its `mPlayers` as `Option<PlayerHandle>` and its `mMap` as `Option<MapHandle>`, and so does the staged game's `mMap`. The record is as large as before.

- A function that only reads a map takes `impl HandleKey<MapHandle>`, so the world's map can be passed as it is. No map is still the panic "installed map" where it was one.
- A function that changes, saves, loads or deletes one map takes a `MapHandle`. Callers with a map that may be missing ask first: deleting map 0 is gone.
- `TerrainViews` keeps its resources by `MapHandle`.
- A tile looked up on the map is an `Option<TileHandle>`: `map_tile`, the picks (`closest_tile`, `pick_tile`, `location_at`, and `LinePicks` in `terrain/raise.rs`) and the tile under the mouse. Its load, save and dump (`rts/tile.rs`) take a `TileHandle`.
- The world's virtuals (`WorldCpp`, `PlayerLifecycle` in `rts/world.rs`) are plain traits. `seam!` can only log and answer numbers.

### The driver, the live tests' fixture and the render lists

- `sim_driver/sim_ops.rs` is gone. It took each read as an operation number, a pointer-sized integer and four numbers, a form left from the C++ host. `dump.rs`, `finite.rs` and `sim_host.rs` read the `World` by handle.
- A dump walks the units with `placed_units` and lists a goal queue with `queued_goals`, which keeps the empty entries. Test: `a_dump_lists_the_empty_entries_of_a_goal_queue`.
- `test_fixture.rs` lost its numbered copies of the same reads, and the tests that called them with a null unit.
- In `render_object.rs` a candidate's `unit` is a `UnitHandle` and its `complex` an `Option`. The set of units already drawn holds handles. It is only asked for membership, so its order does not matter.
- `UnitHandleKey` has no form for `usize` any more.

What remains there: the editor gate tool's `unit_class`, and the `player` of the render lists.

### The scenario editor's triggers and areas

The trigger page and the area page get a place in the scenario's list from their combo box. Each action looks it up once (`trigger_at`, `area_at`), and everything after that takes the `ScenarioElementId`. Lines with `trigger: u32` or `area: u32` in the pages' four files, tests included, went from 34 to 0:

```
cat crates/ee_game/src/editor/editor_{trigger,trigger_ffi,area,area_ffi}.rs | grep -cE '\b(trigger|area): u32'
```

The places themselves stay numbers: the selection, `ListEdit`, and the condition and effect that a trigger's clause holds, which the scenario saves as places in its lists.

| Declared change | Before | Now |
|---|---|---|
| A row's button with no trigger selected | Wrote nothing, but could move the first shown row | Does nothing |

### Machines, seats and players of a network game

Three small numbers were easily taken for one another, all of them `u8` or `i64` and all called a slot:

- `NetSlot` (in `ee_base`, for the network engine too) is a machine: the host, or a client's connection. "None" (`kSlotNone`, 0xff) is `None`: a player or a seat without a connection, and as a message's destination every machine. `NetSlot::from_wire` and `to_wire` stand at the records and at `ee_net`, which keeps its numbers.
- `LobbySeat` is a line of the lobby, 0 to 15, from before the players exist. The host sits in the first.
- `PlayerId` is a player of the world. Player 0 is Gaia.

The session's logic (`ee_sim::netmsg::session`), its host in the game (`gamecpp/server.rs`, `session_objs.rs`, `server_direct.rs`), the messages' accessors (`lle/nemsg.rs`) and every sender of a message use them. A departure names a `Leaver`: the host or a player. The answer to a join request held the machine twice and the logic always gave the same one, so it holds it once.

Lines that hold a slot as a number went from 104 to 28. What is left is the border to `ee_net`, the message header, the records and the lobby's and the post-game screens' own rows:

```
grep -rnE "(slot|send_to|origin)[a-z_]*: (u8|i64|i32)" crates/ee_game/src crates/ee_sim/src/netmsg/session.rs --include=*.rs
```

| Declared change | Before | Now |
|---|---|---|
| A ping's answer from no machine (the network always names one) | Its quality went to the first empty seat | Is left out |
| A client whose network object is gone | Counted as machine 0 | Is no machine |

### Players by number in the effects, the commands and the unit placer

A player's number is a `PlayerId`, and "no player" is `None`. `PlayerView::player_id` and `WorldView::current_player_id` give it, and `PlayerId::GAIA` names player 0.

- An effect's record says for whom it is drawn with one field, `local_to: Option<PlayerId>`. It was a number and a flag. The flags over units and the goals' markers are kept by `PlayerId`.
- The queued actions, the mouse's wall and gate and the unit placer take a `PlayerId`.

Lines that hold a player as a number went from 150 to 126 in `ee_game` and from 22 to 7 in `ee_render`:

```
grep -rnE '\b(player|owner|local_player|viewer|enemy|player_(id|index|number))s?: *&?(Option<)?(u8|i8|u16|i16|u32|i32|u64|i64|usize)\b' crates/ee_game/src --include=*.rs
```

| Declared change | Before | Now |
|---|---|---|
| A wall, a gate or a click's mark when the world has no current player | Sent or drawn for player 0 | Nothing is sent or drawn |
| A line of the unit placer's player list past its end | The search never ended | No player, and nothing is placed |

### The lobby's options by seat

The game options keep sixteen players, one for each line of the lobby. Everything that picks one names it by a `LobbySeat`: `opt_slot` and its callers (the start of a game, a save's options, the statistics), the loading screen, the lobby's updates on the UI thread, and the message that changes one value of a seat (`WorldCommand::PlayerInfo`).

- `LobbySeat::of_player` and `LobbySeat::player` hold the rule that player 1 has the first seat. It stood in six places as "less one".
- `scenario_seats` answers with players. It takes the seats in their order and leaves out the ones kept for the computer, never the first.

What is left with a number: the lobby's form itself (`lobby/lobby_form.rs`), the `slot` a player's record stores, and `GameOptionsM::player_mut`, which the editor asks by player.

| Declared change | Before | Now |
|---|---|---|
| A departure of player 0 or of no player (nothing sends one) | Looked for a player's options before the first | Changes no options |

### Unit orders after decoding

`decode_order` turns a message, or a computer player's command, into an `Order`. From there on an order names things by type, through `unit_order` into the bodies in `units/` (`group`, `commands`, `boarding`, `rally`, `hack`, `research`, `ucb_gate`).

- A unit is a `SavedUnitId`: the number that a message and a save write. It need not name a unit that is still there, so each body looks it up. Where a message's -1 means "none" (a passenger, the target of a cast, a patrol, a rally point or an airport's command) the field is an `Option`. `SavedUnitId::from_record` is the one place that knows the -1.
- A player is an `Option<PlayerId>`. The number comes from another machine, so it may name nobody.
- Yes and no are `bool`; three of them were numbers.

Raw unit and player numbers in these files, 86 before and 44 after:

```
grep -nE '(target|building|caster|transport|passenger|garrison|dropoff)(_id)?: (u32|i32)\b|player(_id)?: i(32|64)\b' -r \
  crates/ee_sim/src/units/{group,commands,boarding,rally,hack,research,ucb_gate,uh_body,dry,host_fwd,tech_cases}.rs \
  crates/ee_sim/src/netmsg | wc -l
```

What is left there: the units' ids inside the bodies' host (`units/goals/host/mod.rs`), and the commands to single units.

| Declared change | Before | Now | Test |
|---|---|---|---|
| The cheat's new unit for a player number that names nobody | Went on to create the unit without an owner | Creates nothing; a resource or an animal still goes to the world | `a_unit_at_the_point_and_a_resource_for_the_world` |

### Departing players, technologies and unit types in the orders

- **A departing player** is a `PlayerId` from the message or the driver to the end of the game's rules: `Migration`, `Departure`, `world_remove_player`, `mark_options_out`. So is the player of a name, of a line in the game's log, of the simulation driver's commands and of a civilization's request. A number in a message that names no player is ignored.
- **The technology of an order** is a `TechnologyId` from `decode_order` through `group`, `commands`, `research` and `ucb_gate`. `Record::technology` keeps every number, 100000 too: the tech tree finds nothing for one it doesn't have.
- **The unit type of the cheat's new unit** is a `ClassId`: in the order, the player's record (`hack_unit_class`), the placement and the HUD's tool. "None" is the class that the sender set for the cheat, and only -1 means it. An order with another number that no table can have is no order.

Technologies as numbers in the orders, tests included, 125 before and 73 after. Those left are goals, wagons and calamities, which come next:

```
grep -rnE '\btechnology: (Option<)?(i32|i64|u32|u64|usize)' crates/ee_sim/src/{netmsg,units} | wc -l
```

Unit types as numbers in these files, 49 before and 17 after:

```
grep -nE '\b(unit_type|kind|class|hack_unit_class): (i32|i64|u32)\b' crates/ee_sim/src/units/{hack,uh_body,host,dry,host_fwd,grp_fwd_view}.rs \
  crates/ee_sim/src/netmsg/bodies.rs crates/ee_sim/src/world/player_fields.rs crates/ee_game/src/hud/unit_hack*.rs \
  crates/ee_game/src/ui_host/{ui14a_direct,game_cpp}.rs | wc -l
```

### Technologies, improvements and calamities in the HUD and the commands

The command buttons, the queue, the portrait, the improvement buttons, the mouse's wall and gate and the queued actions name what they mean by type:

- A technology is a `TechnologyId`, and "none" (`kTechNone` in the records) is `None`, read with `TechnologyId::from_record`.
- An improvement is an `EEImprovementKind`. It was a number in the HUD. `ee_sim`'s economy followed later (below).
- A calamity is a `CalamityId`, its row in dbcalamity. `CalamityId::of_technology` reads a technology's number, where 0 names none. This is not `EECalamityEnum`: that is the kind of a calamity, and several rows can share one.
- An action and the form's call hold the calamity's class as a `CalamityClassHandle`. It was a `NonZeroUsize`.

Lines that hold one of the three as a number, tests included, went from 101 to 8. What is left is the technology tree's own screen (`sh_tree_*`):

```
cd crates/ee_game/src
grep -rnE '\b(\w+_)?(technology|tech|improvement|calamity)(_id|_type)?: *&?(Option<)?(i32|u32|i64|u64|usize|u16)\b' hud commands ui_host ui_runtime iced_ui input editor
```

| Declared change | Before | Now |
|---|---|---|
| A queued improvement whose number has no name (13, or past 15; none can be bought) | The portrait showed its bar | No bar |
| A build, wall, gate or cast action without a technology (the game always sets one) | Asked whether the player can produce number 0 or 100000, or cast it | Does nothing |
| An upgrade action without an improvement (the game always sets one) | Sent number 0, the area effect | Does nothing |

### Improvements in the player's economy

One more level of an improvement is an `ImprovementOrder`: a `ClassId` and an `EEImprovementKind`. The message, the computer player's scripts, the cheat, the queue, the payment, the timer and the upgrade's own arithmetic (`units/players/improve.rs`) hold it or its two parts, and so do the HUD's calls into `EconomyView`. "Nothing queued" was 0x10 for the portrait and is `None`.

- `EEImprovementKind::all()` gives the kinds in the order of their number. The levels stay 16 words in a record and in a save, and place 13 belongs to none.
- The scripts still see all 16 places: `ai.improve_cost(class, 13)` has a price, and `ai.improve(unit, 13)` says "cannot afford". `data/ai/classic_lua/army.lua` asks for the prices of 0 to 15, shuffles the places that have one and orders from that list, so its game depends on the answer. `ImprovementPlace` in `ai/units_cases.rs` holds place 13; nothing below the two bindings knows it.
- The queue is `BTreeMap<ClassId, (f32, Vec<EEImprovementKind>)>`. The formats of saves and rosters are the same: `load_list`, `improvements` in `native_player_state.rs` and `read_improvements` in `offline_roster.rs` convert.

Numbers in the eight files of the economy and four callers, tests left out, 80 improvements before and 20 after, 35 unit types before and 10 after:

```
F="$(echo crates/ee_sim/src/units/{improve,improvement,player,player_improvement,player_upgrades,player_econ,player_units,player_tick}.rs \
  crates/ee_sim/src/{netmsg/improvement,netmsg/accepted,app/cheats/actions,cp/player_game}.rs)"
git grep -nP '\b(improvement|imp|index|attribute): (i32|u32|usize|i64)\b' <commit> -- $F | grep -v tests | wc -l
git grep -nP '\bunit_type: (i32|u32|usize|i64)\b' <commit> -- $F | wc -l
```

| Declared change, all for a number that names no improvement (13, or past 15) | Before | Now |
|---|---|---|
| An improve or remove message with it | Refused; the economy's recording had a line for it | Refused, no line in the recording |
| It is in the queue of a save in the old form | Stayed in the queue until its turn, never applied | Not read into the queue |
| A saved level above 1 at place 13 | Counted 2 points a level | Stays in the record, counts nothing |

### The known unit types

`ee_data::known::unit` names the unit types that the code asks for. Each is a `ClassId` now, as each of `known::tech` is a `TechnologyId`. A cast of one to a number was the sign of a function that still took a number, so what they are compared with is a `ClassId` too: `EeUnitsUnitClassFields.unit_type`, `ClassView::unit_type()`, the roles of the mods (`unit_roles.rs`), the messages after decoding, the computer player's buildings, the groups' counts, the build goals, the editor's lists, the HUD's records and the simulator's samples.

- The second names are gone: about 330 constants (`UNIT_TYPE_*`, `TYPE_*`, `EE_*`) and the enum `EEUnitTypeID`, which repeated `known::unit`.
- A number from outside goes through `ClassId::from_record(i32) -> Option<ClassId>` once: a message, a script, a scenario, a save, a map. `raw()` gives the number back for a record. `ClassId` has no `Display`, so a text that needs the number says `raw()`.
- "No class" is `None` where the record said -1 or `u32::MAX`. Where a record said 0 for a unit without a class, it still says `ClassId::default()`.
- What a wonder does (`Power.kind`) is a number from 1 to 6, not a unit type. So is an area effect's kind.
- A price keeps the technology tree's number: `Price`, `AffordQuery` and `AffordQuote` also take the tree's -1.

| Lines, tests included | Before | After |
|---|---:|---:|
| `known::unit::X as ` a number | 535 | 0 |
| `EEUnitTypeID` | 59 | 0 |
| `unit_type`, `class_type`, `unit_kind` or `ty` declared as an integer | 475 | 188 |

```
git grep -hE 'known::unit::\w+ as ' <commit> -- crates | wc -l
git grep -hE 'EEUnitTypeID' <commit> -- crates | wc -l
git grep -hE '(unit_type|class_type|unit_kind|ty): (Option<)?(i32|u32|i64|u64|usize)\b' <commit> -- crates/ee_{sim,game,render}/src | wc -l
```

The rest are the scripts' records (`ai/`), the random maps' files (`rmap/`), the fields of scenarios as saved, the technology tree's nodes with the traits that read them, and `ty` where it is another kind of type.

All declared changes are for a number that is no class number: below 0, or above 65,535. The game's own data has none.

| Declared change | Before | Now |
|---|---|---|
| A row of the class table with such a unit type | Kept it | Has unit type 0 |
| A mod's roles for such a type | Kept when read; above 65,535 accepted when set | No roles when read; refused when set, as below 0 |
| An order to build with a technology that makes no unit type | Went on with class -1 | Finds no building |
| A saved game with such a type for a class, a launch, a computer player's list or an upgrade | Read | Refused as malformed |
| A type like that in a group's saved counts | Counted | Counts nothing |
| A random map's object with such a number | Recorded as the number | Recorded as `u64::MAX`; makes no class, as before |
| The checksum of the mods hashes the roles' text | | A different value for the same mods, so a machine with an older build differs |

A comparison of every number in the change with the one that it replaced found one slip: the computer player's sites for temples read 60 as the hospital, and it is the university. A name for a bare number needs that check.

### Calamities by number

A calamity's number is its row in the table of calamities. `CalamityId` names it, and each of `known::calamity` is one now, as `known::unit` holds `ClassId`. It is not the calamity's kind (`EECalamityEnum`): the logic bomb is row 28 and kind 21, and the two agree only for a few.

- Typed: the technology's calamity (`EeTechNodeDataFields.calamity`), the cast order and its checkpoint, the key of the calamity classes (`ClassKey::Index`), the scenario's calamity action and task, the caster's record, and why a unit is disabled (`disabled_reason`).
- `CalamityIndex` of the scenarios is gone: it was the same number. A caster's record held the number twice, as index and as calamity, and holds it once.
- `CalamityClasses::ids()` goes through the table, and `id_of(class)` finds a class's row.
- A record's number goes through `CalamityId::from_record(i32) -> Option<CalamityId>`, where 0 is none, and back through `to_record`.
- `UnitStep::enable()` takes no reason: every caller gave 0.
- `calamity::{VOLCANO, FLAMING_ARROWS, FA_FIRE}` name rows that the code wrote as 9, 0x17 and 0x18.

| Declared change | Before | Now |
|---|---|---|
| A scenario's task with a code past every table | A calamity that no table has | No calamity |
| A technology, or a scenario's calamity action, with a number below 0 or above 65,535 | A calamity that no table has | None |
| A saved game with such a number for a cast or for the reason why a unit is disabled | Read | Refused as malformed |
| A unit's record in a scenario or an old save with such a reason | Read | No reason |

The game's own data has none of these. Row 0 of the table, "Undefined", still answers as a class, but no technology and no scenario names it: 0 is "none" there.

### The scenario's players

A player in a scenario's conditions and effects is a `PlayerId`. The numbers that stay are the ones a scenario file holds (`condition.player`, the owner of an object, the fields in `fields.rs`), the numbers written to a capture, and the player's index of an event.

- The file's choice of a player is `PlayerSelector`. A seat in it is `Seat(Option<PlayerId>)`: a choice that names no seat is `None`.
- `choose_player` returns `(Option<PlayerId>, Vec<PlayerId>)`. `None` is no player or a group; it was -1. A capture still gets -1.
- `ScenarioRead`'s twelve questions about a player, the effect hosts, the orders to a group, the filters over objects (selected, visible, owners), the areas' towns, and the names in a scenario's text take a `PlayerId`.
- The local player is `current_player() -> Option<PlayerId>`.

`git grep -hE "\b(player|player_index|player_id|slot|owner|other)s?: &?\[?(Option<|Vec<|&\[)?(i32|u32|usize|i64)\b" -- crates/ee_sim/src/scenario | wc -l` went from 146 to 30. What is left are the fields above, counts of players, and slots that are not players.

| Declared change | Before | Now |
|---|---|---|
| A condition or effect whose choice of a player is below 0 | The player "choice - 6" was asked. It did not exist, so its attributes read as 0, and "attribute equals 0" was true | No player is asked, and the condition is false, as it was for a seat that the game does not have |
| An effect on a unit class with a player number past the 17 seats | Ran without a player | Does nothing |

The editor writes no such number.

### The teams and the diplomacy orders

A team is a list of `PlayerId` (`app/teams.rs`), and so is a player in everything that reads the teams: alliances made and broken, the wonders' countdown and its winner, a computer player's rivals, the allies in `ai.players()`.

- An order to change a stance (`WorldStance`, the network's message, the script's `ai.diplomacy`, the editor, a scenario's effect) names its two players by `PlayerId`. The numbers of a message, of a script's argument and of a saved game are checked where they come in.
- `Player::player_id()` took the low byte of the number, so 256 was player 0. It is none now.
- `players::set_stance` takes a `PlayerId`, so its test with seat 17 is gone: that call cannot be written.
- The header of an original save (`native_header.rs`) keeps its numbers. `native_limits::install` checks them as before.

| Declared change | Before | Now |
|---|---|---|
| A saved team with a member past the 17 seats | The number stayed in the team for the whole game | Left out of the team |
| `ai.diplomacy` for a player past the 17 seats | An order that found no player, and `bad_argument` | `bad_argument`, no order |

### The players of civilizations, towns and patrols

- `Roster::Slot` and `order_player` take a `PlayerId`. So do the effects of a bought civilization upgrade (`CivHost`, `PreparedUpgrade`, the replay after a load), the towns that a load keeps for each player (`PendingTowns`), a carrier's own fighters, and who a new point of a patrol route belongs to.
- "No player there" was read as player 0 in patrols and carriers. It is `PlayerId::GAIA` by name now, with the same result.
- The creation of a unit (`create_unit` and the functions under it) still takes a number.

| Integers for a player, files of the change | Before | After |
|---|---:|---:|
| `app/teams.rs`, `app/teams_ffi.rs`, `gamecpp/teams.rs` | 9 | 0 |
| `tech/civ_{apply,session,replay}.rs` | 28 | 0 |
| `units/town_{save,split}.rs` (what is left counts towns) | 20 | 8 |
| `units/groups/patrol_group.rs` | 8 | 2 |

```
git grep -hE '\b(player|player_index|player_id|other|index|slot|sender|target)s?: (Option<|Vec<|&\[)?(i32|u32|usize|i64)\b' <commit> -- <files> | wc -l
```

| Declared change | Before | Now |
|---|---|---|
| A saved list of towns for a player past the 17 seats | Kept until the first tick, for a player who does not exist. A native save was refused | Read and left out |
| A purchase by a player whose own number is no seat | Paid for, with no effect | Refused |

### The lands of a random map

- The generator called three numbers a player. A land mass's place in the map's list is a `LandId`. The game's player who starts there is a `PlayerId`. `LandOwner` says whose a land is: `Player(PlayerId)`, or `Neutral(n)` with a count over the lands without a player.
- `LandOwner::tile_mark` gives the mark of an owner's cells. Before, each place that wrote or tested a mark added 1 or 0x400 itself, chosen by a separate flag.
- `Map::players` is `Map::lands`, since most entries of a planets map are neutral islands and moons. `player_order`, the order of the neutral lands, is `neutral_order`.
- The game passes make their units for a `PlayerId`; what stands on nobody's land is `PlayerId::GAIA`'s. A land's player is an `Option<PlayerId>` there, in place of a number and `is_neutral`.
- One declared change: an "Age of AI" map with more than 1,023 neutral lands marked land 1,024 like land 0. The borrowed script has far fewer.

| Integers for a player, a land or its mark, `rmap/{clumps,game,generator,grid,map,object,resources}.rs`, `rmap_host.rs`, `editor_whole.rs` | Before | After |
|---|---:|---:|
| `git grep -hE '\b(player\|owner\|index\|number\|local\|tile_index)s?: (Option<\|Vec<\|&\[)?(i32\|u32\|usize\|i64)\b' <commit> -- <files>` | 42 | 11 |

### A player's own number (batch 35)

The save loader already required each player to occupy its own place (082d6803c0). The number is now bounded
even while a player is being created. Closed seats consume no number. Nature is player 0.

- `EeUnitsRtsPlayerFields::player_id` is a `PlayerId`. `Player::player_id()` and `PlayerView::player_id()` return it
  without an `Option`. A save whose player has a number past 16 is an error when the number is read.
- The computer player's settings and switches (`ai/personality.rs`, `ai/switches.rs`), the script overrides, the trace
  counters, the seat choice, the placement context and the captures take a `PlayerId`.
- The game passes the number through `records::player_id`, `player_alloc::new` and `cp_engine_resolve`.
- The save tests keep 16 and reject 17, 256 and the largest 32-bit word before reading the rest of a player.
  The [batch checks](modernization-passes.md#batch-35) cover the game, scripts and saves together.

### Replacing and creating units (batches 50 and 51)

A live player supplies its `PlayerId`. A staging slot can still contain a player with a different
gameplay number. Creation reads that number from the player when the order runs. A missing producer
stops the request. A missing handle uses Gaia in the calls that used zero before.

A gate order or a calamity record can contain a number outside the 17 slots. `Replacement` and
`Creation` carry the recorded owner through dispatch. All 32 bits survive in the trace, including
the all-ones value. Only a valid slot can take part in a player lookup. Creation takes a `bool`
for a foundation, including farms, aircraft runways and the editor's placements.

### Players on path requests (batch 54)

A new unit search starts with the player's own `PlayerId`. Graph requests can also resume
from saves. The saved player and the player word in the terrain flags are independent.
`RecordedPlayer` keeps all 32 bits of a player number for a request, a replacement or a
creation. Its `slot()` checks the entire word before indexing the world.

The graph save test restores and writes the owner and the flag word separately. A high bit
on a saved number cannot make it refer to a live player with the same low byte.

### Players in a route planner (batch 62)

Both wall planning and enemy avoidance keep the saved player and enemy as
`RecordedPlayer`. New planners take live player slots. Influence queries use a
`PlayerId`, including when the planner reads the installed world directly.

The save test writes both numbers back unchanged even if neither is a valid slot.
Without a live player there is no enemy set to add a penalty to the cost of a step.

Further work

- `Player::raw_id()` and `PlayerView::id()` remain for callers that still need a `u32`.

### Recording orders (batch 46)

The physics loop passes the sender's `PlayerId` and the batch's `Framing` to the log. A selection
updates that player's last group. A command looks up its target through the saved unit number
(`SavedUnitId`), which can outlive the unit in play. Class names use `ClassId`.

The log still shows the original number when a target is gone. A missing group member still
occupies one of the first 24 slots. The 22 order and batch tests cover those cases, selections
through player 16, and the distinction between commands and selections.

## Traps

- **The name does not decide the type.** Several integers called `goal` or something like it are not goals: the position in a queue, the index of a goal in a dry run, `goal_map` in the path search, a patrol group's key. `goal_target` and `attack_target` return units. `Gather` carries the resource unit.
- **Null and absent can differ.** A queue can hold an entry that is null. `goal(i)` returns `Option<Option<GoalId>>`: `None` is past the end, `Some(None)` is a null entry. Flattening it changes which orders a unit skips.
- **A class can be absent in two ways.** Several functions take "use the unit's own class", "no class" or a class. `DispatchClass` in `units/unit/unit_queries.rs` names the three. Elsewhere it is `Option<Option<UnitClassHandle>>`, for example a research slot that makes a unit of a missing class.
- **Calamity classes are not unit classes.** A cast's class is the key of a calamity class (`tech/calamity_class.rs`), `CalamityClassHandle`. A `CastOrder` holds the class's number instead.
- **A player can be staged.** `world.player(id)` finds only installed players. While a game is being set up its players are staged, and only `world.player_key(id)` (or the older `player_handle`) names them. A conversion to `player(id).map(|p| p.handle())` hid their tiles until a test caught it.
- **A handle of the wrong kind.** `uu_body.rs` looked a class up by a unit's handle, which found nothing. It now passes `None`, with the same result.
- **Zero in dispatch.** A numbered call with goal 0 still ran and did nothing. The typed version must take the `Option` and do nothing for `None`, not unwrap it.
- **Order.** `GoalId` sorts by index, then generation. The packed `u64` sorts by generation, then index. Nothing in the simulation sorts goals or keys a map by them, apart from tables in the tests. Look again for units: a `BTreeMap` or a sort keyed on the handle changes order with the type.
- **Mixed comparisons.** `goal != 0` becomes `is_some()`. `a == b` on two zero goals was true, and `None == None` still is.
- **Text edits and scripts.** Short names such as `g` and `u` mean different things in different files. A script that wrapped values in `Some` also changed unit targets and patrol group keys. The compiler caught most of them. Read the diff for the rest.

## Tests

Many test hosts invented goal numbers and used them in their logs. Three test-only helpers in `ids.rs` keep those logs unchanged:

- `GoalId::fixture(n)` is a key that no arena issues. It resolves to nothing.
- `GoalId::tag(goal)` gives back `n`, or 0 for no goal, for the log.
- `GoalId::tagged(n)` is the reverse, and turns 0 into `None`.

They exist only in the `ee_sim` unit tests. Integration tests and other crates allocate a real goal.

The key types have `fixture(n)` as well. The recorder in `cu_recorder.rs` and the trace logs still hold plain integers: convert with `opt_u64` where a handle is written to one.

Watch for mocks that returned 0 by default from a function that always creates a goal. The typed function cannot return "none", so the test has to supply a key. Two tests needed that. One more read a clone's key from the old return value.

`crates/ee_game/tests/click_orders.rs` goes from a right click to the order in the message the simulation gets, with the game's own host. That host is left out of the crate's unit tests, so only an integration test reaches it. The unit under the pointer is given, because nothing is drawn: what the pointer is over (`gfx/pick.rs`) is not tested here.

Its first runs failed on what the test expected, not on the game:

- A citizen's click on an own barracks is a walk. Only a building whose class takes a resource is a drop-off.
- A resource out of sight is gathered only if the player remembers it: its tile must hold that player's image of it. That the tile was once explored is not enough.

## What remains

- No lookup and no view takes or gives a handle as a number any more. `python -I tools/port/handle_numbers.py -v` lists where the game still makes one from a number, and counts the tests apart. On 2026-12-24 it finds 17 places in the game: tables, sound code and textures that number their own rows (11), the fuzz targets (3), the Lua interpreter's seat, a herd in a save, and an animal's model, which `ee_data` holds as a `usize`. The tests have 595, many of them in recorded traces.
- In the tests, `UnitHandle::from_u64` of a variable or of a mock's constant.
- `mEffectManager`, a slot of the game crate.
- The media tables of `ee_data`, which hold a graphic object as a `usize`.
- Player numbers at the edges: Gaia in `ai/units_bind.rs`, the loaded selections, and the accessors of `world/view.rs` that the game crate reads.

### The live tests' driver

The fixture asked the game through one call with a numbered operation, two handles as `u64`, and six integers and floats whose meaning each operation chose. Its 57 operations are now the functions of `fixture/game.rs`, each with its own arguments and result: a goal is a `Goal`, no camera is `None`. The files and lines that the harness reads stay the same. This took 30 places out of the count.

The scripted editor's driver (`sim_driver/sed_host.rs`) had the same: 63 numbered operations on an object given as a `usize`. The digests and the steps read the scenario's lists and records themselves now, by `ScenarioElementId`. That took out 14 more.

## Numbers that stay

These are borders. A number here is the format, so it is read into a handle or an id right behind the border and not before it.

- **Messages:** the fields of a record up to `decode_order` (`ee_sim::netmsg::bodies`), and the number of a `NetSlot`. A slot is a machine and not a player.
- **Lua:** the arguments and results in `ai/units_bind.rs` and in `ee_mods`. A script sees numbers.
- **Files:** saved games, `config.yaml`, the rows and ids of the db tables in `ee_data`, and the places a scenario saves.
- **The test driver:** the lines of `test.command`, the simulation driver's dumps and digests, and the recorded traces that the golden tests replay.
- **Text ids:** the number of a line in the language catalogs. They are the largest group left and stay on purpose: a type for them is much work for little.

## Validation

The release simulation was built from the base commit and from the converted code. Both played 2,700 game seconds with two hard computer players and seed 2.

| Game | Checksum ticks compared | Decision lines compared | Result |
| --- | ---: | ---: | --- |
| Standard, with autosaves | 3,086 | 5,861 | identical |
| Standard, saved at 1,350 s | 3,086 | 5,857 | identical |
| Large Islands, saved at 1,350 s | 3,086 | 6,121 | identical |
| Late epoch, 3 computer players, saved at 1,350 s | 3,086 | 8,331 | identical |

- Each save was also loaded and played on. The 1,544 ticks after loading match between the two builds and match the game that was never interrupted.
- Save files cannot be compared as whole files. They hold the date, and two sections differ between two runs of the base build. In the converted build only those same two sections differ, by about as many bytes and in the same places give or take one 5-byte entry. What those bytes hold was not traced. Every other section is byte for byte the same.
- Input recordings also vary between runs of one build, because an idle loop writes empty batches with no elapsed time. Without those, the 3,089 records in each recording are the same.
- Only seed 2 was played.

To repeat a comparison, use `tools/sim_oracle.py run` with `--exe`, `--seeds 2` and `--checksums` for each build, then `ticks`.

## Keys in the game crate

`crates/ee_game` no longer names an object by where it is in memory. Counts from the repository root, comment lines left out, `6fbcf56c75` against this change:

| What | Before | After |
| --- | ---: | ---: |
| Lines with a raw pointer type in `ee_game` | 14 | 0 |
| Lines with a raw pointer type in `ee_sim` | 3 | 1 |
| Lines that turn an object's address into a value in `ee_game` | 15 | 0 |
| `type X = usize` aliases outside tests in `ee_game` | 6 | 4 |
| Uses of `P` in `campaign.rs`, `preload_media.rs`, `preload.rs`, `gamecpp/` | 31, 11, 3, 883 | 0, 4, 3, 824 |

```
git grep -nP '\*(mut|const) ' <commit> -- 'crates/ee_game/src/*.rs'
git grep -nP '(as_ptr\(|from_ref\(|from_mut\(|as \*const).*as usize|\b(Arc|Rc)::as_ptr\(' <commit> -- 'crates/ee_game/src/*.rs'
git grep -nP '^\s*(pub(\(\w+\))? )?type \w+ = usize;' <commit> -- 'crates/ee_game/src/*.rs'
git grep -nP '(:\s*|-> |<|\bas )P\b' <commit> -- crates/ee_game/src/gamecpp
```

The line left in `ee_sim` is `open` in `ai/lua_host.rs`. It holds the identities Lua gives its tables (`lua_topointer`), to stop at a table that contains itself. The values are compared and never followed.

| Object | Name now | Issued by |
| --- | --- | --- |
| UI event | `EventKey` | The event table in `ui_runtime/game_event.rs` |
| Hot key | `HotKey` | The live hot key table in `input/hotkeyobj.rs` |
| UI object | None. The one call that used its address gets that UI's queue. | |
| Campaign record | `CampaignKey` | The campaign table in `campaign.rs` |
| Temporary archive | `ArchiveKey` | `menu/file_archive.rs` |
| Selected unit in the render lists | `UnitSlot`, `ObjectSlot` | Its place in the pool, `gamecpp/ro_lists.rs` |
| Sound | `SoundObjectHandle`, the simulation's type | The sound table in `preload_media.rs` |

A new kind of key goes in `KeyKind` (`crates/ee_data/src/keys.rs`). Keep the issuer inside the table that owns the objects, not in a static of its own. "None" is `Option<Key>`.

## The last address alias (25 December)

The remaining `P = usize` declaration in `gamecpp` had no users. It is gone. Messages in the
game use `NetMessage` and the simulation resolves handles against the supplied world. For the
two string types see [the string pass](strings.md).

`preload_media` looks up `GraphicObjectHandle` by media index and keeps sound keys in the
table that owns the sounds. The loader gets the local player's `PlayerId` from the simulation.
The command queue takes the caller's action type. Play uses `GameAction` and the test that
replays recorded calls can still use the numbers from the recording.

## The first blocking unit on a path (batch 52)

A path area and a sector can start on open ground or on a blocking unit. The fill now keeps
the first blocker as an `Option<EeAStarBlocker>`. A unit can already block a tile before it has
a saved number. Its wall or gate still has a player, so the optional `SavedUnitId` lives inside
the blocker with its `PlayerId`.

The area record and the view capture keep the original signed field. All ones means no saved
number. Zero and the other values with the high bit set round-trip unchanged. The Linux path
and identity tests passed all 465 cases, including the last player slot and resetting a fill.

## Trees and ambient sounds (batch 55)

The path fill, removal of a tree and the choice of ambient sound share `ForestKind`. The names
come from `dbambientsounds.csv`. The last group with a positive count supplies the sound. A forest
that loses its last tree keeps its previous group.

Saves keep the signed group number and the three counts in their original order. A saved zero
lets the search continue to the next visible forest. An unknown nonzero number selects the first
sound and stays intact until the counts are evaluated again.

## Diplomacy and influence (batches 76 and 77)

Combat and unit orders now read the same [player record](../../crates/ee_sim/src/units/players/players.rs).
It keeps the full player number from a recording. In combat a missing opponent selects Nature's
column. An invalid recorded number has no column. For example, 257 must never read the stance
towards player 1. The tests also cover slots 0 and 16, and a stance other than 0 or 1.

The [influence map](../../crates/ee_sim/src/cp/influence.rs) has a column for each player in
this game and a final column for the total. A valid player in another game can be outside this
table. The map checks the player before changing either column, so even a direct update cannot
overwrite the total or a neighbour's entry. Removing influence still clamps each result at zero.

The focused runs passed 708 tests for combat and player records and 580 for influence and its
callers.
