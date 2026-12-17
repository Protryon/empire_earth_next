# AI script ownership

A standalone Lua job can keep its original store alive for the duration of
the protected call. It needs no global, thread-local state or additional VM
field. All source paths below are relative to `crates/ee_sim/src`.

## Session lifetime

1. `units/tick_ai.rs` admits replay on the supplied standalone store.
   `ai/next_schedule.rs` checks the turn and players. For an existing VM,
   `LuaHost::replay_matches` checks the original weak store identity, AI
   session, player pointer and publication before reusing the closures.
2. `ai/next_game.rs` builds `ScriptInputs::standalone` and opens the VM
   for strategy and micro calls. The player can retain `NextState.lua`
   between turns. A persistent strong store there would create the cycle
   `WorldStore → World → player → NextState → LuaHost → WorldStore`.
3. `ai/lua_host.rs` keeps `BindingOwner::Standalone(Weak<WorldStore>)`.
   `LuaHost::call` upgrades it before installing a job. A closed session
   fails with `Status::NoState` before executing Lua. The local strong
   reference survives result conversion and error handling. A Lua error can
   jump out of a binding without running its Rust destructors, so this
   reference lives above `lua_pcall`. Connected jobs already use the
   permanent game cell through `BindingOwner::Game`.
4. `with_bindings` obtains the owner and read token from this interpreter's
   allocator. `ai/units_bind.rs` constructs `BindingWorld` for the player.
   `world/view.rs` and `world/game_hooks.rs` still resolve weak access at
   individual reads and writes. Keeping the store alive leaves the world
   free for reentrant commands. No arena borrow spans script execution.

## Random draws and remaining work

`ai.random` uses `Host.rng` in `lua_random`, with SplitMix and rejection
sampling. Script memory saves and restores that stream. Gameplay commands
use the separate simulation stream in `SharedWorld.random`.

At `2d1b682e58`, `rg 'tick_session\(' units combat -g '!tick_driver.rs'`
finds 27 static sites in 21 files. This counts stream selection and
availability checks. It does not establish which are reachable from Lua.
Connected and standalone drivers can borrow the stream directly.
`Access::StandaloneVm` receives no tick session. For example,
`units/uu_body.rs` reads a conversion plan and clones the world's stream
handle only when a draw is needed and no stream was supplied. It releases
the world before drawing. In `combat/shot_view.rs`, only `Resume::Draw`
needs that handle, which expires before the next callback.

A call-local strong reference cannot safely yield a Rust borrow through
the interpreter's long-lived allocator. To remove individual stream
clones, first isolate a command after argument parsing and budget checks
in `ai/units_bind.rs`. In a Rust-only section that cannot raise a Lua
error, upgrade the original store and lend the command its random stream.
Drop that guard before touching the Lua API again. Preserve each draw's
admission condition, command ordering and callback boundaries. Keep tick
admission separate so a script cannot consume a physics tick. Do not
retain a stream on the VM or extend a reference through a raw pointer.

## Regression coverage

- `standalone_call_pins_its_store_until_return_but_never_between_jobs`
  releases the driver's last reference during print and checks that a
  subsequent job fails before consuming script randomness.
- `standalone_vm_releases_its_original_store_after_a_budget_error`
  checks release after a Lua error and isolation from a replacement store.
- `map_seed_selects_the_player_stream_and_saved_memory_resumes_it` covers
  script RNG continuity. `tests/physics_replay.rs` covers tick refusal in
  `weak_script_access_cannot_consume_a_physics_tick`.
