# Computer player strategy ownership

The computer player now owns an optional Rust strategy in `EeCpObjects`. The first assignment, load or scheduled turn creates the strategy. Callers that only check readiness use `has_strategy()`. This removes the opaque state pointer, manual allocation and reclamation, and unchecked mutable record access from `ai/next_game.rs`.

## Scope of each borrow

- `LiveNext` wraps an `Arc<Mutex<NextState>>` for one player. Operations can retain the strategy briefly after releasing the player borrow. `apply` confines mutable access to its closure.
- The scheduler removes the interpreter before invoking Lua. Memory serialization also takes the interpreter out. Replacement returns the displaced interpreter so its finalizers run after unlocking the strategy. Trace and error output uses owned samples captured from the supplied world.
- Retirement takes the strategy out of the player once. The caller releases this owner after the roster edit. An outstanding clone keeps the retired state alive until it finishes and cannot update a new strategy for the same player.
- Strategy continuations retain the player handle and re-resolve its seat on each borrow. Reflexes capture command targets and combat facts before issuing orders. Scans retain a prefetched unit ID across callbacks, then follow later links in the current arena.

The save payload remains the existing `next_save` encoding. Neither synchronization nor the runtime owner is serialized.

## Lua queries and orders

A Lua callback keeps a command seat with player identity and scalar values. A strategy read resolves a separate `Seat` that borrows the current world. Neither a Lua result push nor a goal callback retains a `PlayerView` or `UnitView` from a previous read.

- Player names go into the Lua job's byte storage before pushing results. Tuning captures the numeric behavior fields without cloning the player's linked lists. Unit reports capture visible facts, then resolve the unit again after goal logic to read cargo and production.
- Published headers resolve player handles against the supplied arena. Headerless replay resolves installed players directly. An empty published roster stays empty, even when installed players exist.
- Commands temporarily borrow a network slot. The dispatcher carries the resolved sender handle and the saved slot through execution. Local orders sample the sender and group before mutating the world. Selection cleanup looks up the current group after restoring the slot.

## Validation

The `ai::units_command` tests cover roster precedence, borrowed-slot collisions, local order execution and slot restoration. The AI unit suite covers isolated replacement of a detached strategy, computer identity during finalization, retirement order and cursor continuity across roster edits. Run `cargo test -p ee_sim --lib ai::` for these checks. Run `cargo check -p ee_sim --lib` as well because the gameplay scheduler is excluded from the unit test build. Standalone AI integration tests exercise the gameplay path with Lua.
