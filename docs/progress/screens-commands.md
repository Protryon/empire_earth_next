# Game commands after the iced migration

## Ownership

The game command queue and execution code live under `crates/ee_game/src/commands`. Iced, world input, network callbacks, and the simulation driver all post work. A command can outlive the screen that posted it.

- `queue.rs` owns pending work and the undo and redo history. Posting a registry ID retains a reference without borrowing a world. Posting an owned action transfers its initial reference. Lobby transitions, minimap gestures, and driver requests travel by value.
- `runtime.rs` runs the queue against the session supplied at dispatch. The queue mutex covers individual pushes and pops. Callbacks run after releasing it, so a callback can post more work.
- `game_actions.rs` handles the 27 action kinds. Constructors, registry entries, editor selections, and dispatch use `ActionKind`. The action trace reader translates historical integer codes. Adding a kind requires updating the exhaustive dispatch match.
- `game_actions_ffi.rs` binds execution to a `CommandContext` built from the supplied world scope and session. The HUD no longer carries a queued session for commands.
- `game_actions_host.rs` still translates the lower-level message, scroll polling, and network operations. The registry and ownership of native resources remain in `gamecpp/game_actions_cpp_host.rs`.

## Camera and minimap commands

`ViewCommand` carries camera placement, zoom preservation, change notification, follow, scrolling, stop-follow, and minimap refresh. The host reads zoom and projects minimap points through dedicated methods. The HUD and game action paths share the same minimap matrix and projection arithmetic. Both use the matrix current at dispatch.

The action resolves a saved unit ID when the queue runs. A missing target ends the action. A live target must have a tile node and be a camera object. Only then does a nonzero handle cross into the synchronous follow call. The follow sequence resets zoom, enters mode 3, focuses the object, marks the camera changed, updates with zero elapsed time, and returns to mode 2.

The original camera and minimap operation numbers 27 and 28 now exist only in `game_actions_golden.rs` for replay. Focused tests check location before zoom, an expired follow target, the order of follow operations, and the direction of a scroll request.

## Lock and replay contracts

The queue host exposes retain, release, run, undo, and undo eligibility as separate methods. Only the test replay still uses the original numeric queue calls. `ui_host/ui_calls.rs` acquires the UI copy lock and then the paired world writer for a nonempty batch. Its guard drops them in reverse order, including during unwinding. A nested writer uses the existing thread-local nesting logic.

The queue replay covers 2,000 operations, including repeated posts and the 100-action history limit. The action replay checks 805 reference cases. Both move with their original traces. Separate tests cover minimap ordering, cancellation, transfer of owned actions, and cleanup of batch locks after a panic.

Run the focused checks from the repository root.

```sh
cargo check -p ee_game --lib
cargo test -p ee_game --lib commands::
cargo test -p ee_game --lib unwinding_an_action_releases_both_locks_in_reverse_order
```

## Remaining work

The lower-level host still dispatches numeric operations with argument arrays. Replace those by operation family while keeping the trace adapter in tests. The game action registry still uses numeric IDs, and the runtime queue still belongs to the process-wide UI. Moving the queue to the game session requires updating all posting threads and defining how shutdown cancels their work. The existing game host treats its actions as non-undoable. The history replay exercises undoable entries through its test host.
