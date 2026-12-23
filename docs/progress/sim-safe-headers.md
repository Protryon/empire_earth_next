# Published simulation headers

## Ownership and reads

[WorldPublication and PublishedWorld](../../crates/ee_sim/src/world/view.rs) are transferable between threads. A script or scheduler can keep the publication and clone it to create a fresh `WorldRead` for each callback. The read token and its views remain thread-bound. A publication grants access to header copies only. Resolving a player, tile or map still requires access to the corresponding arena.

[WorldCell](../../crates/ee_game/src/sim_world.rs) provides four copy functions for the RTS record, world fields, game options and lobby options. The [source](../../crates/ee_sim/src/world/view/header.rs) holds a weak reference to the session. Each read upgrades that reference for the duration of the copy and uses the [host record locks](../../crates/ee_game/src/gamecpp/global_objects.rs). Shutdown can release the host storage and physics clock even if a script retains the publication. Once the host session has expired, its handle is zero and header reads return default values. A replacement session cannot supply those reads.

Each `HeaderValue` owns one record. Reads made before a callback keep their original values. Obtain a fresh copy after a callback to see any changes. Separate reads can observe separate updates. Code that needs a consistent frame must still use the appropriate world access scope. Campaign strings remain in the game host. Physics and scenario code use their session owner to read those strings.

## Header and arena views

| Entry point | Result | Available operations |
|---|---|---|
| `WorldRead::view()` or `WorldView::header_of(world)` | `Option<WorldView>` | Copies of header records, clock samples, player and map identities |
| `WorldView::from_world(world)` or `header.in_arena(world)` | `ArenaView` when a header is present | Header reads and live player and map lookups |
| `WorldRead::arena_view()` | `Option<ArenaView>` | Live lookups when the token directly borrows the world |

The header type has no `player()`, `current_player()` or `map()` method. Bind it to an arena inside the store access scope when following links. The lookup checks the published handle against the arena. A staged editor map can remain published while a different map is active. The published map resolves by its own handle. Calling `arena_view.header()` returns the header without retaining the arena reference in that value.

## Standalone simulations

`WorldRecords::standalone` copies all four records. The standalone source stores scalar fields and numeric identities behind a shared read/write lock. The conversion back to the legacy record shape supplies opaque handles for lookups. It never loads memory through them. Cloning a publication shares that source. Creating another standalone source with equal values gives it a different identity, which allows the AI replay admission check to detect replacement.

Scenario instructions update the cinematic flag, saved speed, speed and daylight through the owned record. The time of day and both light directions change under one write lock. Fixtures that install players or replace a scenario manager after publication explicitly call `replace_standalone_rts` or `replace_standalone_fields` with the new values. Mutating the original staging values alone cannot change an existing publication.

## Replay and lobby changes

Host publication identity includes both the session and the static reader table. Comparing the addresses of the reference fields in two separate publications incorrectly reported a source replacement even when they shared the same table. The comparison now uses the table references themselves. A fresh publication from the same host can pass the source check during AI replay.

A civilization grant can read lobby settings again after an upgrade effect. Standalone callers publish a lobby change with `replace_standalone_lobby_options`. Updating the original fixture alone had left two tests reading the old custom-civilization rule. The tests now update the shared source between purchases and retain the original checks for refusal, budget changes and grant order. Connected sessions already sample the live lobby on each read.

## Validation

The header unit tests cover source identity, expired sessions, independent copies, numeric handle round trips and synchronous scenario edits. The publication test moves the publication to another thread and obtains a new token there. The standalone suites cover replay admission, casting and scenario instructions.

```sh
cargo test -p ee_sim --lib world::view::
cargo test -p ee_sim --features test-rng --test standalone_ai --test standalone_cast --test standalone_scenario
cargo check -p ee_game
```
