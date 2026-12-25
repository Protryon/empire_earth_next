# Retiring legacy game and simulation interfaces

## Baseline and decision

Start from the [validated working tree](screens.md#three-follow-up-rounds-on-december-18) on top of `91c1c9c002`. Preserve that tree in a separate checkpoint before implementation, including the new statistics and UI signal files. Keep unrelated local files out of the checkpoint.

The last three rounds removed 586 overlapping source matches. Of those, 162 were C primitive mentions and 112 were function names. Simulation integer dispatch stayed at 191 matches. The [census](../../tools/port/unsafe_census.py) counts parameters named `kind` alongside `op`, and a pointer hidden in a `usize` can escape detection. Keep the census as a regression check. Measure completion by which interfaces and dependencies disappear.

## 1. Make the physics worker session-owned from creation through shutdown

The scheduler already retains an `Arc`. [Physics](../../crates/ee_game/src/physics.rs) still stores a copyable address and [records](../../crates/ee_game/src/gamecpp/records.rs) reconstructs a reference from it. The starting tree has 56 textual calls to `with_physics(` and 12 to `Physics::current(` under `crates/ee_game/src`.

1. Map startup, scheduler callbacks, queued work and shutdown. Add tests for two independent sessions and a delayed callback after one shuts down. Define which pending requests finish and which are rejected, using the existing shutdown and reentrant save tests as the contract.
2. Keep the owning reference in the session lifecycle. Give synchronous worker code a borrow, queued producers a session-specific sender, and clock readers the existing shared clock. Avoid a strong reference cycle between the worker and session. Release queue locks before callbacks.
3. Remove the address constructor and global accessor. Follow compiler errors through the game, UI, editor, simulation driver and fixture probes, passing the narrowest dependency from the caller. Replace presence checks with session state.
4. Delete the unsafe reconstruction and global slot. Verify no live path fetches the worker by address or uses a replacement singleton. Exercise teardown, save during a callback, reload, and LAN startup.

**Exit** — zero calls to both legacy accessors, no `gPhysics` dependency in executable code, and no cross-session command delivery. Report any new synchronization, including lock order.

## 2. Carry GroupId through the simulation

[Group storage](../../crates/ee_sim/src/units/groups/group_obj/mod.rs) already uses generational IDs. Its `G` alias still represents a packed key as a pointer. [GroupRef::legacy](../../crates/ee_sim/src/units/goals/host/mod.rs) converts it back to that form.

- Start with tests for deletion and slot reuse, a missing group, and save/restore of active and saved groups. Check membership order, goal ownership, and selection markers.
- Remove the pointer alias and conversion, then propagate `GroupId` and `Option<GroupId>` through storage, orders, formation and host callers. Decode persisted or protocol values at their boundary. Keep any required external ABI conversion isolated and documented.
- Verify the original bytes and deterministic behavior. A generational key is scoped to its owning world. Do not assume identical keys in different worlds denote the same group.

**Exit** — no pointer-shaped group identity in internal Rust calls, no `GroupRef::legacy`, and a stale key cannot affect a reused slot. This work can run alongside physics after the baseline checkpoint. Validate the combined tree before starting the UI migration.

## 3. Retire the shared screen dispatcher

Start at the seven direct `game_calls::call(` sites in five adapters under menu, civilization and lobby. Inventory indirect imports, macros and fallbacks before deleting anything. Trace [game_calls](../../crates/ee_game/src/ui_host/game_calls.rs) through the former `game_calls_more` and `screens_calls` modules. The 176 editor, 121 menu and 90 HUD integer-signature matches are search leads, not a count of reachable operations.

1. Record the live caller, operation, payload, result and side effects for each reachable branch. Mark test-only and unreachable branches separately.
2. Migrate one complete flow first, from the lobby's option change through network publication and loading. Cover both successful and rejected changes, host and joiner, and callback order. Remove that flow's fallback arms in the same change.
3. Migrate menu navigation, campaign editing, civilization choice and post-game actions. Use direct controller methods for synchronous queries and owned commands for deferred work. Keep recorded numbers in trace decoders and required wire formats.
4. Delete the fallback chain once all production callers are gone. Remove obsolete fake methods. List any independent editor or HUD dispatchers separately before choosing another target.

**Exit** — no production path through the three-function chain, no replacement generic opcode envelope, unchanged replay fixtures, and passing LAN and editor checks. Keep controllers that own gameplay decisions shared with hotkeys, networking or the simulation driver.

## Verification and reporting

For each milestone, record the removed interface, remaining callers, ownership and lock changes, and evidence for the relevant failure cases. If deleting an interface exposes another owner, document that dependency and resolve it before taking on unrelated files.

Run focused tests during development. Before accepting a milestone, run the [existing validation procedure](screens.md#reproducing-the-checks), workspace checks with tests and examples, formatting, the unsafe ratchet and C interface classification. Serialize builds that replace the same test executable. Compare the release simulation's 3,086 records, all 2,400 records after reload and the editor's 9,358 lines against the same-format reference. Exercise two-client LAN chat and play. Preserve fixtures and report any mismatch before changing the reference.

## Implementation results

The checkpoint is `413e1b53ad`. The earlier sections describe that starting point.

1. **Session worker** · `d1ecad4215` removed the address constructor, global worker slot, lookup helpers and process-wide HUD time cache. The session holds the worker behind a mutex. A caller clones the handle and drops the slot guard before accessing the worker. Queue guards release before callbacks. The [lifetime and queue tests](screens-commands.md) cover delayed delivery, reentrant saves and shutdown. The two `with_physics` calls in the scenario host configure simulation builders. They do not fetch a worker. In `76a03dc232` the seed, camera and multiplayer save chunks share one generic tag layout. The multiplayer chunk retains the worker while saving. Its in-memory reference never enters the file.
2. **Group identity** · `9b6da5aabb` removed the simulated pointer alias and `GroupRef::legacy`. [Selection, orders and membership](screens-sim.md#world-owned-group-ids) carry generational keys. Missing selections and dry-run indices stay distinct. Tests cover slot reuse, stale markers, absent selection and equal keys in different worlds. Two old tests compared a packed key to its bare slot number. They now compare against the key issued by the arena.
3. **Shared screen dispatch** · The [inventory](screens-dispatch.md) identifies 88 operations with production callers and ten obsolete operations. All five entry adapters bypass the old chain. The two fallback modules are deleted. [Named operations](../../crates/ee_game/src/ui_host/game_calls.rs) receive the required arguments directly. [Screen recording](../../crates/ee_game/src/ui_host/screen_replay.rs) and [HUD replay](../../crates/ee_game/src/hud/main_game/replay.rs) decode old operations under `cfg(test)`. Live trace writers still emit the historical numeric records. See [lobby](screens-lobby.md), [menus](screens-menus.md), [HUD](screens-hud.md), [editor](screens-editor.md) and [input](screens-input.md) for individual contracts.

### Remaining boundaries

The next independent dispatch target is [editor effects](../../crates/ee_game/src/editor/editor_effects.rs). Trace the callers of its numeric `op` through editor tabs and their recordings before removing it. [Form controls](../../crates/ee_game/src/menu/menus_ffi.rs), toolkit, game view and HUD message handling still have their own dispatch. They no longer forward to the removed chain. The [record helpers](../../crates/ee_game/src/gamecpp/records.rs) still reconstruct references from raw addresses. Replacing those requires identifying the owner of each allocation and tying its borrow to that owner. Numeric group fields remain in view, game and persistence adapters.

### Verification on December 18

The game, renderer and simulation passed 9,045 tests with four ignored. Workspace checks including tests and examples, formatting, C interface classification and the unsafe ratchet against `413e1b53ad` passed. Compiler warnings remain. The game has 37 unsafe blocks, down from 38. The simulation has 13 and the renderer has 12. The game has 53 C-layout declarations, down from 54. The census still finds 576 game and 191 simulation integer dispatch signatures, including ordinary integer parameters. The three removed interfaces have no remaining production callers.

The [release checks](screens.md#reproducing-the-checks) matched all 3,086 checksum records in 45 game minutes and all 2,400 after loading at minute ten. Both editor runs matched all 9,358 lines from the version 287 comparison. LAN chat and 15 seconds of play passed at ticks 787 and 786.

The screen trace comparison used a release build before integrating the new controllers and a build after integration. Both include the session worker. The earlier build predates the final optional selection changes. The older C++ traces already disagree with that earlier Rust build, including the first editor lock marker. No fixtures were regenerated.

On the first editor run a recurring view query straddled the version string read. The first reader gets thread number one, so the two threads traded numbers. After exchanging those labels all 25,312 records following startup matched. The repeat with the same binary passed the standard `tools/sgvw.py compare` check on all 25,315 lines.

The first live tour timed out after the log reported the pause menu push, before publication of the options form. Two concurrent retries on the same binary with 60 and 12 seconds of play passed rendering, input and view checks, including opening and closing diplomacy, options and chat. Both matched all 54 distinct pre-migration Rust screen records with `tools/sgvw.py compare --set`. The timeout remains unexplained. If it recurs, capture the game and communications thread stacks between the push of form 28 and publication of the navigation stack.

The initial game test build had started before the shared save layout change. A separate run against the final game sources passed all 2,410 enabled game tests with three ignored. This repeats the game portion of the total above.

The [simulation safety report](sim-zero-unsafe.md) tracks the compiler ban on unsafe code, the accepted Lua boundary and the remaining record adapters.
