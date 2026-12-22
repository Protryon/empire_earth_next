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

## Post-game statistics and navigation

The archive belongs to `ee_sim::World`. At match teardown, `gamecpp/world_stats.rs` computes scores and publishes all player records, names, series, and match metadata together as an `Arc<StatsHistory>`. This archive survives player teardown. Initializing the game or starting another match replaces it with an empty result. The WSTA capture reads the same archive directly.

A post-game dispatch or iced text read holds one archive snapshot. A nested navigation event can replace the world's archive without changing the data being displayed. The five starting resource amounts still come from the active options and resource table. `menu/post_game_calls.rs` projects the metadata and the selected player into the summary, including all 31 series maxima, final territory, increase count, and second epoch point. Graph builders borrow point slices. This removes the process-wide history mutex, scratch series mutex, and 33 per-field shims in the retired `gamecpp/stats_history.rs`.

The UI skips the summary only for a single record, which represents Gaia. Its numeric query survives solely in the original navigation trace replay. A missing current record leaves the summary slot zero. An out-of-range player record uses white, slot 255, and zero epoch points. An existing, cleared player has one initial zero epoch point.

The focused checks include isolated worlds, a retained snapshot across teardown and reset, field projection, terminated names, graph rendering, and the original navigation trace.

```sh
cargo test -p ee_game --lib post_game
cargo test -p ee_game --lib ui_runtime::ui_game
cargo test -p ee_game --lib game_view_calls
cargo test -p ee_game --lib world_stats
```

The [post-game recording reader](../../crates/ee_game/src/menu/post_game/golden.rs) decodes a 44-byte history and 216-byte player records using their original little-endian field offsets. These sizes belong to the archived test data. The production summary types have native Rust layout. An earlier replay used Rust field offsets and read a non-boolean byte as a flag after the layout changed. The decoder now checks the recorded lengths, skips the two padding bytes after the player flags and retains strict boolean checks and the original event hashes.

## Physics commands and worker delivery

A `Physics` sender holds an `Arc<EePhysicsObject>` belonging to one session. Synchronous code borrows that object's fields. The scheduler no longer transports or reconstructs a worker address. The session stores its worker under a short mutex. Lookup clones the reference and releases the mutex before any queue operations, frame guards or callbacks. Delayed HUD callbacks use a weak reference to the original worker so they cannot select a different session.

`WorkerMessage` describes the game messages delivered by the scheduler. The dialog key and load/save request occupy the first payload word. Daylight changes still take effect in queue order. Unrecognized IDs continue to the RTS handler. Posting clones the thread handle before sending, preserving the no-op when the thread is absent. The old six-integer dispatch for thread posts and the untyped pointer forwards have been removed.

Focused checks include `worker_messages_keep_only_their_own_payloads`, `explicit_hud_times_split_at_minute_boundaries` and the `rts::physics` scheduler tests.

## Physics worker ownership

Construction takes the session from the supplied world, initializes the save lock and starts the scheduler waiting on an event. Startup installs the worker on its owning `WorldCell` and publishes the clock before releasing that event. The worker borrows the long-lived cell and owns the shared state separately. The session clock supplies the current timer interval, game time and tick count. The old process-wide HUD time cache is gone.

Quit runs while queued messages can still reach the worker. After its completion signal, shutdown detaches that specific worker, retires its clock, closes admission and releases pending messages. The scheduler holds a reference until it has returned from the loop. A delayed callback can retain the object, but sending through its retired queues cannot target a replacement worker.

The tests `a_worker_can_return_after_the_shutdown_callback`, `the_physics_thread_quits_before_detach`, `delayed_detach_cannot_clear_another_worker_or_session` and `construction_makes_the_events_timer_thread_and_lock_in_order` cover lifetime and ordering.

## Physics queue and dispatch

The remaining 13 `EePhysCpp` operations and the six-integer argument buffer are gone. Input counters and the last checksum use the worker record directly. Network sends use the engine slot constants. Pause and response logging use the available server handle. The options button blinks only on the main game form.

Save requests use a FIFO of `PendingMessage` owners shared with the network input code. A direct queue call retains an extra reference. Worker delivery transfers an existing reference. The batch holds the reentrant save lock, and each pop releases the queue mutex before game code runs. Each request remains alive while the save handler borrows it and is released before the next pop. Requests appended during a callback join the same batch. One response carries the final request tick. A pending simulation tick still defers the batch. Initialization and teardown release unprocessed references.

`save_batch_includes_reentrant_requests_and_releases_each_reference` checks order, the final result, and reference counts around nested enqueue. `physics_is_borrowed_shared_nested_and_from_two_threads` checks teardown with 1,000 pending references across two producers.

The server queue now resides on its worker. The global address-indexed queue map has been removed. The existing reentrant server lock protects batch framing. Inside it, a worker-local mutex covers one push, pop or close. Closing takes the remaining queue in one operation. Message release happens outside the queue mutex. Late server inputs transfer their reference to the closed queue, which releases it immediately. Late direct save requests retain nothing after shutdown removes the save lock.

The tests `late_server_input_releases_its_reference_without_reaching_a_new_queue` and `delayed_save_callback_cannot_reopen_a_retired_queue` cover delayed work and independent sessions. Scheduler tests exercise the real worker fields, including partial loads and the ten saved fields. Network and file calls still have test adapters.

## Options and save/load game effects

The in-game options controller now makes ten calls through eight named `OptionsHost` methods. The save/load controller makes seven calls through five named `SaveLoadHost` methods. Both hosts post events through the same helper. These 17 sites bypass the former game dispatcher. Navigation, model controls, text and game-view queries retain their existing adapters. The retired effect numbers are available only to test replay.

Opening the options form pauses the game. After the first communications tick the host posts a user-pause action, while a client sends a pause request. Returning to the editor uses the active UI's session for the physics stop message. Play Scenario posts once before switching forms. Cancel restores the saved main form, queuing a resume only when the user has not explicitly paused.

A running host sends the pending save to players. The editor and pre-game forms post a local save action. Existing files still require confirmation. Completion can dispatch another event inside the save call, so the controller releases the saved-state mutex before handing off work.

The options and save/load golden drivers exercise the typed methods directly against their original 2,000-case recordings. The iced pause-menu host also checks that opening the form requests a pause. Focused test filters are `main_game_options`, `save_load` and `pause_menu`.
