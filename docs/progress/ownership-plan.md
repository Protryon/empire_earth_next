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

[Group storage](../../crates/ee_sim/src/units/group_obj.rs) already uses generational IDs. Its `G` alias still represents a packed key as a pointer. [GroupRef::legacy](../../crates/ee_sim/src/units/host.rs) converts it back to that form.

- Start with tests for deletion and slot reuse, a missing group, and save/restore of active and saved groups. Check membership order, goal ownership, and selection markers.
- Remove the pointer alias and conversion, then propagate `GroupId` and `Option<GroupId>` through storage, orders, formation and host callers. Decode persisted or protocol values at their boundary. Keep any required external ABI conversion isolated and documented.
- Verify the original bytes and deterministic behavior. A generational key is scoped to its owning world. Do not assume identical keys in different worlds denote the same group.

**Exit** — no pointer-shaped group identity in internal Rust calls, no `GroupRef::legacy`, and a stale key cannot affect a reused slot. This work can run alongside physics after the baseline checkpoint. Validate the combined tree before starting the UI migration.

## 3. Retire the shared screen dispatcher

Start at the seven direct `game_calls::call(` sites in five adapters under menu, civilization and lobby. Inventory indirect imports, macros and fallbacks before deleting anything. Trace [game_calls](../../crates/ee_game/src/ui_host/game_calls.rs) through [game_calls_more](../../crates/ee_game/src/ui_host/game_calls_more.rs) and [screens_calls](../../crates/ee_game/src/ui_host/screens_calls.rs). The 176 editor, 121 menu and 90 HUD integer-signature matches are search leads, not a count of reachable operations.

1. Record the live caller, operation, payload, result and side effects for each reachable branch. Mark test-only and unreachable branches separately.
2. Migrate one complete flow first, from the lobby's option change through network publication and loading. Cover both successful and rejected changes, host and joiner, and callback order. Remove that flow's fallback arms in the same change.
3. Migrate menu navigation, campaign editing, civilization choice and post-game actions. Use direct controller methods for synchronous queries and owned commands for deferred work. Keep recorded numbers in trace decoders and required wire formats.
4. Delete the fallback chain once all production callers are gone. Remove obsolete fake methods. List any independent editor or HUD dispatchers separately before choosing another target.

**Exit** — no production path through the three-function chain, no replacement generic opcode envelope, unchanged replay fixtures, and passing LAN and editor checks. Keep controllers that own gameplay decisions shared with hotkeys, networking or the simulation driver.

## Verification and reporting

For each milestone, record the removed interface, remaining callers, ownership and lock changes, and evidence for the relevant failure cases. If deleting an interface exposes another owner, document that dependency and resolve it before taking on unrelated files.

Run focused tests during development. Before accepting a milestone, run the [existing validation procedure](screens.md#reproducing-the-checks), workspace checks with tests and examples, formatting, the unsafe ratchet and C interface classification. Serialize builds that replace the same test executable. Compare the release simulation's 3,086 records, all 2,400 records after reload and the editor's 9,358 lines against the same-format reference. Exercise two-client LAN chat and play. Preserve fixtures and report any mismatch before changing the reference.
