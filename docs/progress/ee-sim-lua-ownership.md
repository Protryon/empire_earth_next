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
   individual reads and writes outside the order program below. Keeping
   the store alive leaves the world free for reentrant commands. No arena
   borrow spans script execution.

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

### Lua group orders

After argument parsing and budget checks, `ai/units_cases.rs::exec` runs
the entire selection, order and slot restoration program in Rust.
`WorldRead::script_command` checks that the token and mutation owner
refer to the same weak store and upgrades it once. The command owns
only that store until the program returns. Its access descriptor can
read and edit the arena but `tick_session` always returns `None`.
Connected commands use the existing game owner and output sink.

Three group draw sites in `units/host.rs` and `units/ag_host.rs` borrow
the session stream through `gameplay_random`. For example,
`ai.attack_ground` picks an attacker after filtering the group and
`ai.heal` draws an acknowledgement after issuing the order. Both
release the arena before drawing.

### Direct bindings

`ai/units_bind.rs::CommandState` also scopes work that bypasses the order
program. Taking and releasing units, holding a new building or carrier,
granting a garrison, tribute and stance changes use the resolved owner.
The diplomacy guard spans the stance edit and sight and team updates.
Unit reports use it for goal calls. A placement search receives a borrowed
stream from the command store, while live placement keeps the computer
player's session stream.

Wall paths finish before charging for the path length. Wall route
admission can clear the previous request before Lua reads the endpoint
coordinates. Release that guard before the coordinate reads, then use
a second scope for submitting the new request. Consuming a completed
route follows the Lua result table allocation.

The standalone VM owner permits inspections and rejects direct World updates.
Each Lua callback borrows the existing token and owner together. Binding
entry, scratch edits, event queues, diagnostics, query preparation and
message inputs all validate that pair and borrow an editable command for
their Rust work. Only the read handles and state generation can span
Lua operations. This guards World updates at runtime. Inspections can
still reach fields with interior mutability.

The command scope must end before pushing results or otherwise calling
Lua. Do not move it into `with_bindings`, where a Lua error can bypass
destructors. A future conversion of another draw site must preserve
admission and observer ordering. All 27 stream selections and availability checks
in units and combat now request only `gameplay_random`. An admitted Rust
command borrows the stream for nested unit and combat orders too. Only
the tick driver requests `tick_session` in those directories. Weak VM
access outside a command and fixtures retain the draw-specific fallback.
The number of static stream checks remains 27. This separation grants no
new physics permission and removes no World acquisitions.

## Regression coverage

- `standalone_call_pins_its_store_until_return_but_never_between_jobs`
  releases the driver's last reference during print and checks that a
  subsequent job fails before consuming script randomness.
- `standalone_vm_releases_its_original_store_after_a_budget_error`
  checks release after a Lua error and isolation from a replacement store.
- `map_seed_selects_the_player_stream_and_saved_memory_resumes_it` covers
  script RNG continuity. `tests/physics_replay.rs` covers tick refusal in
  `weak_script_access_cannot_consume_a_physics_tick`.
- `a_script_command_lends_the_original_stream_without_tick_authority`
  and `script_commands_reject_another_arenas_player_binding` cover
  command lifetime, authority and identity.
- `lua_group_orders_borrow_the_stream_only_after_admission` checks
  rejection and success for both group operations. Its draw observer
  reenters the store and checks that the stream has no extra owner.
- `placement_budget_failure_releases_the_command_and_keeps_prior_unit_edits`
  exhausts the script budget during repeated site searches after taking
  a worker and filling a garrison. It checks the committed edits, unchanged
  gameplay seed and release of the store.
- `weak_lua_access_can_inspect_but_cannot_edit_its_store` checks direct
  update refusal. `installed_micro_matches_published_inbox_and_metadata_edits`
  compares chat delivery, event reads, script memory and saved AI state
  after the same script runs in both sessions.
