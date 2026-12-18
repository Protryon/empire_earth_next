# Idiomatic Rust across the workspace

For the December 18 controller split, current paths, measurements and remaining work, see [Game controllers after the iced migration](progress/screens.md).

Reviewed on 2026-12-16 on `rust`. The original review covered `359fa00cd0`. The figures below
were refreshed at `57eba22f6a` across 14 crates, 2,371 tracked Rust files and 1,013,036 lines.

**The biggest safety concern is in game record access. The biggest design opportunity is in
simulation object identity.** We have good generational storage, but many callers still pass
interchangeable integers. A few safe helpers also return mutable references whose lifetimes
the caller can choose. Those helpers deserve attention before another pass at reducing
the number of `unsafe` blocks.

## How far along are we?

The original review estimated roughly 40% idiomatic Rust, 45% mostly safe Rust retaining
C/C++ conventions and 15% heavily C-style Rust. These are impressions from reading representative
modules alongside the workspace scan. We did not classify each line or prove the safe interfaces sound.

| Dimension | Reviewer's rating out of 10 |
| --- | ---: |
| Rust language adoption | 9.5 |
| Reduction in explicit unsafe code | 9 |
| Ownership architecture | 6 |
| Type-driven design | 5 |
| Idiomatic APIs | 5 |
| Removal of inherited C++ design | 5 |
| Overall | 6 |

These ratings give context for the original assessment. For tracking progress, use the specific
API changes and checks below. A lower count can mean code was removed, moved into a helper,
or replaced by a different representation. The workspace's crate composition also changed.

| Source pattern | Dec 6, `4444de19ab` | Dec 16, `359fa00cd0` | Dec 16, `57eba22f6a` |
| --- | ---: | ---: | ---: |
| Explicit `unsafe {}` blocks | 15,275 | 2,392 | 2,392 |
| Raw pointer type matches | 26,796 | 7,000 | 7,001 |
| Potentially unconstrained mutable return lifetimes | 210 | 139 | 137 |
| Function signatures mentioning `u64` | 7,720 | 12,844 | 12,843 |

Since December 6, explicit unsafe blocks fell 84% and raw pointer matches fell 74%.
Signatures mentioning `u64` rose 66%. Ordinary counters, timestamps and other numeric values
also match. The counts alone cannot establish how many pointers became integer handles.

At the refreshed revision there were also 1,885 `fn ee_*` names, 442 `repr(C` matches,
101 `thread_local!` invocations and three `static mut` declarations. Review each in context.
For example, [database record layouts](../crates/ee_data/src/tables.rs) supply field names
and widths to data tooling. Preserve required file and ABI layouts at their boundaries.

## Crate map

The counts include tests and generated Rust. The last column summarizes the sampled design.

| Crate | Lines | Unsafe blocks | Assessment |
| --- | ---: | ---: | --- |
| `ee_sim` | 385,064 | 19 | Typed arenas and borrowed world state coexist with pervasive integer handles. |
| `ee_game` | 291,184 | 51 | Strong iced UI, older screen adapters and high-risk record access in `gamecpp`. |
| `ee_render` | 108,328 | 564 | New renderer uses owned state. Older GE, GFX and DX7 paths retain pointer dispatch. |
| `ee_won_net` | 68,871 | 1,218 | Opaque pointers, callback tables and manual lifetime conventions. Reduced to 44,751 lines and 921 blocks by the WON Internet removal ([progress](progress/won-internet-removal.md)). |
| `ee_base` | 49,073 | 136 | Mostly idiomatic with platform-specific low-level code. |
| `ee_won_lobby` | 48,559 | 404 | Legacy object and callback interfaces remain widespread. Reduced to 36,705 lines and 295 blocks by the WON Internet removal. |
| `ee_data` | 19,499 | 0 | Layout-driven records alongside Rust conversion code. |
| `ee_audio` | 13,248 | 0 | Mixer, conductor, sound objects and sound manager are typed handles with `Option`/`Result` calls. |
| `ee_net` | 12,665 | 0 | Typed hosts coexist with integer operation dispatch. |
| `ee_iced` | 9,664 | 0 | Strong use of Rust UI types. |
| `ee_lobby_api` | 3,194 | 0 | Typed protocol events and errors. |
| `ee_net_tcp` | 2,405 | 0 | Small, largely idiomatic transport layer. |
| `ee_won_core` | 1,092 | 0 | Focused shared model types. |
| `xtask` | 190 | 0 | Straightforward Rust tooling. |

## What to reuse

- [Arena](../crates/ee_sim/src/arena.rs) uses typed keys and generations to reject stale IDs.
  Its two-entry mutable lookup uses disjoint slice borrows. [Groups](../crates/ee_sim/src/world/group.rs)
  already exposes `get(GroupId) -> Option<&Group>` and a mutable counterpart tied to the store.
- [Iced UI](../crates/ee_game/src/iced_ui/lobby_internet.rs) uses enums for connection status,
  subviews and modal state. Across 82,702 lines in `ee_game/src/iced_ui`, the scan found no
  explicit unsafe blocks, raw pointer types or `ee_*` function definitions.
- [SceneState](../crates/ee_render/src/renderer/scene_state.rs) owns renderer state and exposes
  ordinary methods. The 16,129 lines in `ee_render/src/renderer` contain no explicit unsafe
  blocks or raw pointer types.
- [Lobby events](../crates/ee_lobby_api/src/event.rs) show how each operation can carry its
  own typed payload. This is a useful model for internal dispatch too.

## Priorities and verification

### P0 — Tie mutable references to their owners

[gamecpp/records.rs](../crates/ee_game/src/gamecpp/records.rs#L30) exposes this helper.
[`P`](../crates/ee_game/src/gamecpp/mod.rs) is an alias for `usize`.

```rust
pub(crate) fn at_head_mut<'a, T>(object: P, offset: usize) -> &'a mut T {
    // SAFETY: the caller holds a live object handle for the record's layout offset.
    unsafe { &mut *at_head(object, offset) }
}
```

The caller chooses the type and lifetime. A live address alone cannot guarantee alignment,
the correct type, continued validity or exclusive access.

Settings are done: `records::settings<'a>()` and `global_objects::with_pref` are gone. The
owner, [global_objects](../crates/ee_game/src/gamecpp/global_objects.rs), gives
`with_settings(|s| ..)` (shared, nests), `with_settings_mut(|s| ..)` (exclusive) and
`settings_snapshot()`. A lock separates threads, and a per-thread mark panics on any access
nested inside a writer, so two mutable borrows cannot overlap. Both `unsafe` dereferences
sit there with SAFETY notes. `settings_addr()` is only the address of the string and
option slots.

The scan flagged 113 candidates in `gamecpp` out of 137 workspace-wide, down from 115 of
139 in the first review. These are review targets. No runtime failure was established.

Player records are next. Borrow the actual owner, return shared references for
reads and tie mutable results to `&mut self` or a guard. Where a raw boundary is unavoidable,
isolate it and document how the caller proves validity and exclusivity. Verify that safe callers
cannot hold two mutable borrows of the same record or retain one after the owner is dropped.
Include nested callbacks in the review.

Open: the database objects. [db_tables](../crates/ee_data/src/db_tables.rs)' `EeDbPtrTable`
(the terrains, cliff terrains, terrain colours and the media table) holds the addresses of
objects that ee_game allocates and frees itself ([db_media](../crates/ee_game/src/gamecpp/db_media.rs),
[preload_media](../crates/ee_game/src/preload_media.rs)). `at`, `set` and `snapshot` hand them
out as `*mut c_void`, and ee_game reads them back through `records::terrain(addr)` and
`at_head_mut`. No C++ caller is left, so nothing outside Rust needs the addresses. The fix is
ownership: the tables own the objects as Rust values (a `Vec` of typed rows, or `Arc`s where a
loaded medium outlives a table reload), and callers take indices or typed handles with shared
reads and scoped mutation. Two constraints: the media rows' load counts
([`EeDataMediaUse`](../crates/ee_data/src/media.rs)) are shared with the loading threads, and
[`SimulationData`](../crates/ee_data/src/simulation_data.rs) snapshots the media addresses for
the sim. Both need a stable identity, which is an index or a handle, not the address. This
waits until the gamecpp FileHandle passes settle, because db_media, preload_media and records
are being edited on other machines.

#### P0 progress, 2026-12-16 (lane p0-gamecpp, slice 1: players, gWorld's records, units)

Owners chosen, per record family:

- Players (`RTSPlayer`/`EEPlayer` fields, saved fields): the World, through the game's
  `WorldCell`. `records::with_player(pl, |p| ..)` / `with_player_mut` (and `try_` forms
  returning `Option`) borrow `World::player_by_handle(_mut)` inside `cell().inspect/update`.
  Copies for reads: `player_rts`, `player_saved`, `player_id`. A nested World access on the
  same thread panics (the cell's `RefCell`), so two `&mut` to one player cannot coexist.
  `pl_rts_mut`, `pl_saved_mut`, `pl_fields_mut`, `cp_fields_mut` and their read forms are gone.
- Presentation reads of a player (map sight, minimap, picker, render views) can run in a draw
  pass or inside a World borrow, so they go through one audited copy,
  `records::presented_player(pl)`, which reads the fields by value without making a reference.
- gWorld's two plain records (`RTSWorld` rts, `EEWorld` fields): their owner stays
  global_objects. The settings lock was generalised to `RecordLock` (an `RwLock` plus a
  per-thread mark: a nested access inside a writer panics), one per record:
  `with_world_rts(_mut)`, `with_world_fields(_mut)`, copies `world_rts()`/`world_fields()`.
  The two `unsafe` dereferences are `read_member`/`edit_member`. ee_sim's `WorldView` still
  reads them by address outside the lock (documented there). **Into World later**: these are
  sim state.
- Units, classes, upgrades: the World's arenas, `with_unit(_mut)`, `with_class(_mut)`,
  `with_upgrade`.
- Handle parameters that only located gWorld were dropped (`num_players()`, `current()`,
  `set_game_speed(speed)`, `ee_gamecpp_world_set_time_of_day(t)`, the influence and effect
  manager `AppCmd`s, ...).

Scan (the patterns of "Reproducing the review"; ee_game, in brackets its gamecpp):

| revision | lifetimes | raw | blocks | `fn ee_` |
| --- | --- | --- | --- | --- |
| e3ca04faf5 (lane start) | 120 (110) | 962 (653) | 51 (29) | 498 (267) |
| origin/rust 3d31eaf9f8 | 112 (102) | 811 (540) | 43 (22) | 496 (266) |
| p0-gamecpp slice 1 (merged) | 80 (70) | 801 (532) | 48 (27) | 496 (266) |

The unsafe census now counts the explicit World accesses (`world_hook`, `world_wrapped`): they
were hidden behind `at_head_mut` before, not new. Passing `&World` down to them is world work.
The added `unsafe` blocks are the two gWorld record accessors, the two option-member
projections (which borrowed all of `WorldM` before) and `presented_player`.

Left in gamecpp: `at_head`/`at_head_mut` themselves and their callers in calamity, environment,
state, options, physics, terrain, persist helpers, weather, `rts/world.rs` through `WorldCpp`, and
the render lanes' `uc`/`stats` readers.

#### P0 progress, 2026-12-17 (slice 2: game options, calamities)

- Game options (`GameOptions` and its player slots, in gWorld, the lobby and the settings): one
  `OPTIONS` `RecordLock`. Copies `options(o)`, `options_player(slot)`, `world_options(w)`,
  `state_options(st)`, `lobby_options()`; writes `edit_options`, `edit_options_player`,
  `edit_world_options`, `edit_state_options`, `edit_lobby_options`. `opt_mut`,
  `opt_player_mut`, `world_options_mut` and `g_state_options` are gone.
- Calamities (an active calamity's head, a calamity class record): one `CALAMITIES`
  `RecordLock`. Copies `calamity_fields`, `calamity_links`, `calamity_class`; `with_calamity`,
  `edit_calamity`, `edit_calamity_class`. `cal_mut`, `kl_mut`, `cal_tail`, `cal_links` are gone.
  The contagion runtime's `timers()` (two `&mut` out of the host) became `update_timers()`, so
  the host borrows both records for the arithmetic alone. ee_sim's `Calamities` keeps its own
  locks for the same heads; **into World later**, with the options.
- Both families share one audited pair, `read_record`/`edit_record` in global_objects, with one
  SAFETY note. Tests: `options_records_are_borrowed_one_writer_at_a_time`,
  `calamity_records_are_borrowed_one_writer_at_a_time`.

| revision | lifetimes | raw | blocks | `fn ee_` |
| --- | --- | --- | --- | --- |
| render-batch 4dd8be946a | 94 (87) | 723 (458) | 41 (21) | 474 (253) |
| p0-gamecpp slice 2 6748d87a10 | 49 (42) | 718 (455) | 46 (26) | 474 (253) |

Left: the contagion functors (`fobj`/`functor`), the raw option addresses handed to
`app::game_options` (`opt_fields`, `world_options_at`), environment, state, physics, terrain,
weather, `rts/world.rs` (`WorldCpp`) and the render lanes' `uc`/`stats`.

### P1 — Carry typed IDs through simulation callers

[Group access](../crates/ee_sim/src/units/group_obj.rs#L65) exposes a packed generational key
as a pointer-shaped token. This particular token is never dereferenced. The interface still
loses the distinction between different kinds of object.

```rust
pub type G = *mut EeUnitsGroup;

fn raw_of(g: G) -> u64 {
    g as usize as u64
}

pub fn player_of_in(w: &World, g: u64) -> u64 {
    w.groups().get_raw(g).map_or(0, |gr| gr.player)
}
```

In `ee_sim/src/units`, 9,369 of 17,120 signature matches mention `u64`. Start with the group
and player path. Change stored links, host traits and callers together. A possible target
after migrating the player field to `Option<PlayerId>` is shown below.

```rust
impl World {
    pub fn group_player(&self, group: GroupId) -> Option<PlayerId> {
        self.groups().get(group)?.player
    }
}
```

Keep raw conversions at serialization or external boundaries. Preserve the distinction between
saved IDs and live keys. Use `Option` for absence and a specific error when callers must distinguish
a stale key from a missing owner. Check deleted and reused slots, wrong-kind IDs, old save loading,
deterministic iteration and replay parity.

### P1 — Reduce manual ownership in WON

`ee_won_net` and `ee_won_lobby` contain 1,622 of 2,392 explicit unsafe blocks (68%).
[Core hooks](../crates/ee_won_net/src/cppcore.rs#L121) pass completion and operation objects
as `*mut c_void` through unsafe callbacks. Trace who owns each operation through completion,
cancellation and shutdown. Replace internal callbacks with typed events or methods, use weak
back-references where ownership cycles exist, and retire unused adapters. Preserve protocol
behavior and test cancellation, disconnect, reconnect and late completions.

### P2 — Replace generic dispatch, status codes and hidden state

- Done: the [audio mixer](../crates/ee_audio/src/sound/mixerobj.rs) uses a non-reused
  `MixerId` handle. `get` returns `Option<MixerId>`, while `use_mixer` and `initialize` return
  `Result<(), MixerError>` (`NotFound`, `Failed`, `Invalid`, `ModuleWalk`). Per-mixer calls are
  `MixerId` methods that return `None` for a removed mixer, and `process_message` takes a
  `WindowMessage`. One `Mixers` owner holds the entries, the registry and the active mixer, and
  tests cover invalid and removed mixers.
- Done: the [music conductor](../crates/ee_audio/src/sound/conductorobj.rs) is a non-reused
  `ConductorId` (`MixerId::conductor` returns `Option<ConductorId>`) held by one `Conductors`
  owner. Its calls are `ConductorId` methods: value reads return `Option` (`fields`, `playing`,
  `score`, `score_id`, `music_folder`), `load_score` returns the id as `Result<i32, _>`, and
  every status call returns `Result<(), ConductorError>`. The decision layer
  ([`conductor.rs`](../crates/ee_audio/src/sound/conductor.rs)) returns the same type. The
  engine's distinct codes stay distinct variants: `Music` (1), `NotFound` (3), `Busy` (5,
  retried by the song unload), `Secondary` (9, queueing a secondary score) and `Invalid` (9, a
  destroyed handle). `result_code` gives the code back where a caller passes it on (the game
  view's `u32` dispatch, the media table's load result) and for the C++-derived goldens. The
  startup's old "OK or 2" test is plain success: the conductor never answers 2.
- Done: the [sound objects](../crates/ee_audio/src/sound/objects.rs) are `Node`, `Sample`
  and `Score` handle methods with no `ee_sound_` prefix. Reads return `Option` for a missing
  object, the field stores (`store_*`, `store_wave`) are separate from the calls that go
  through the sample's mixer (`set_volume`, `set_pan`, ...; these still return the
  plug-in's code), and a sample's file name has no trailing NUL. Nodes that game records
  hold as raw values go through `node_reference` and `node_dereference`. Slots are still
  reused.
- Done: the [sound manager](../crates/ee_audio/src/sound/managerobj.rs) is a non-reused
  `SoundManagerId` (the game's `gSoundManager`; `globals::sound_manager()` reads it as an
  `Option`), and every call is a method on it. Ids come back as `Option<u32>` (`load`,
  `play`, `sample_id`, `node_instance_id`; `None` for the engine's none), nodes as
  `Option<Node>` (`play_node`, `get_and_reference`), value reads as `Option<T>` (`None`: no
  such manager), and status calls as `Result<(), SoundError>`. The decision layer
  ([`manager.rs`](../crates/ee_audio/src/sound/manager.rs)) returns the same type. The codes a
  caller can see stay distinct variants: `Failed` (9: unloading a sample that is not loaded,
  `set_max_channels(0)`), `NoCategory` (-1 from `set_category_priority`), `Mixer(code)` (the
  plug-in's own code from a sample's volume, pan or pitch, the channels, the master volume,
  the latency, the mix-ahead) and `Invalid` (9: a destroyed handle, as the facade answered).
  `result_code` gives the code back for the game view's `u32` dispatch and the goldens. The
  calls that always answered OK (`stop`, `stop_node`, `stop_all_one_shots`,
  `register_one_shot`, `set_muted`, `set_path`) return nothing, and `mixer_value(which)` and
  `node_set(which)` are separate methods. The menu music takes the handle. Tests cover a
  never-made and a destroyed handle and each error code.
- Done: the sound ids at the game's edges. The [menu music](../crates/ee_audio/src/sound/menu_music.rs)
  host keeps its track as `Option<u32>` and its playing instance as `Option<Node>` (`load` answers
  `None` on failure, `play` `None` for no node; with no track loaded it still plays the engine's
  none id, as the golden's `play -1` lines require). The iced theme's `SoundCache`, the UI
  thread's `sound_manager()` (`Option<SoundManagerId>`), the scenario briefing's instance,
  `startup::load_sound` (`Option<(sample, instance)>`), the media table's sample loader and
  the sound objects' `so_play`/`so_play_once` use `Option`s. Raw values stay where a boundary
  needs them: the screens' shim out parameters and `startup::NO_SOUND` for `EELoadSound`'s
  callers, ee_sim's scenario binding (`(u32, u32)`), the `EeScreensGameView` record
  (`#[repr(C)]` sound manager and conductor), the main form's `EeScreensMainFormIo` numbers,
  the host op protocols (`ScenarioHost::call`, the civ builder's `CBW_SOUND_*` ops with the
  C++ "0 failed" check, the menu form's play time), the WON lobby's `EeWonEeSoundOp` host
  (`isize`, defined in `ee_won_lobby`), node references game records hold (`Node::from_raw`),
  and the media row's sample member (0 unloaded, `u32::MAX` after a failed load: the release
  hands it to the manager and the animation sounds compare it with a node's sample, whose none
  is also `u32::MAX`). The server's out-of-sync sample (`server_direct.rs`) is left for the
  net owner. `uit_globals::conductor()` still answers the `gConductor` mixer as a `usize`.
- Done: the [network](../crates/ee_net/src/net/ffi.rs) hosts are typed, one method per
  operation. The queues' host is `QueueServices`: record-file statuses as
  `Result<(), FileError>` carrying the engine's code, `FileAccess` for the open mode; the
  queues' own `QHost` file calls and `RecPlay::record_mode_file` return the same `Result`. The
  client's host is [`ClientServices`](../crates/ee_net/src/net/ffi_client.rs), the server's
  and its message manager's [`ServerServices`](../crates/ee_net/src/net/ffi_server.rs). The
  server answers the manager's calls on its own fields itself (`Back` implements
  `msgmgr::Host`) and hands the rest to its host's `ManagerHost`. Clock, events, threads and
  the protocol are always the engine's own; the unreachable non-TCP routing went with the op
  codes. The server golden replays unchanged, and tests cover call order, arguments, answers
  and error codes. Communications state, servers and clients are `CommsId`, `ServerId` and
  `ClientId` handles: never null and never reused, so a stale handle finds nothing. A call on
  a missing object (never made, or freed) does nothing: value reads answer `None` and
  operations `Err(NetError::Gone)`, whose `code()` is `kErrorNotFound` for a caller that
  passes a status on. The game's `Net` holds them as `Option`s and calls their methods
  instead of checking `!= 0`; its getters state the 0 they answer without a session, and
  operations whose object is gone are discarded with `.ok()` where nothing is left to act
  on. A connect, or a walk over the detected games, through a missing client fails instead
  of answering OK. The engine statuses the handles returned are `Result`s too: connect,
  search, broadcast and input calls fail with `NetError::Engine(code)` (the engine's or
  plug-in's own code), `disconnect` with `NotConnected`, `xfer_file_to_client` answers the
  transfer's id or `XferRefused`, and `detected_game` the game or the plug-in's code.
  `status_code` gives the code back to the op dispatch that passes it on, and the game's
  `input_status` keeps the OK an input without a session has always answered there. Tests
  cover never-made and freed handles and the codes. [Texture operations](../crates/ee_render/src/ge/texobj.rs) still
  use the op-plus-`usize` convention.
- Move mutable globals to the owner that controls their lifetime. Verify initialization,
  repeated teardown and independent instances. Keep thread-local state where thread affinity
  is an actual requirement.

### P3 — Clean up names and comments

Remove obsolete C++ descriptions, prefixes and redundant wrappers as interfaces change.
For example, the opening comment in `group_obj.rs` still describes addresses, while the
group type documents packed generational keys. Keep useful provenance and layout constraints.
`ee_net`'s Rust-only `ee_net_pr_*` functions dropped the `ee_net_` prefix; their module
already names them. The `ee_data_*` table calls went the same way. A loader reads
each record as its `Db*` type (`from_bytes`, `SIZE`) and copies it with the `*_fields`
functions. The lists are `EeDataList` methods, and values come back as values (`player_color`,
`ai_targeting_table`) instead of out parameters. Open: the sim's upgrade and behaviour handles
([`SimulationData`](../crates/ee_data/src/simulation_data.rs) `upgrade_handle`,
`behavior_handle`) are still the list entries' heap addresses. ee_sim's unit class links store
them (`UpgradeDataHandle`), so changing them to indices is a sim change. The client, server and communications calls are methods of their handles.

## Reproducing the review

Run the following from the repository root with Python 3 and Git. The scan reads committed
Rust files under `crates/` without switching branches. Replace the final revision with `HEAD`
for a new comparison. It strips line comments approximately and uses text patterns, so
strings, macros, formatting and unusual signatures can produce missed or extra matches.
It counts explicit blocks separately from unsafe function declarations. The lifetime pattern
looks for a safe function returning `&'a mut` without a reference in the matched parameter list.

```sh
python3 - <<'PY'
import collections
import re
import subprocess
import tarfile

patterns = {
    "blocks": rb"\bunsafe\s*\{",
    "raw": rb"\*(?:const|mut)\s",
    "lifetimes": rb"(?m)^\s*(?:pub(?:\([^)]*\))? )?fn \w+<'a[^>]*>\([^&()]*\) -> &'a mut ",
    "signatures": rb"\bfn\s+\w+[^;{}]*(?=[;{])",
    "u64": rb"\bfn\s+\w+[^;{}]*?\bu64\b[^;{}]*(?=[;{])",
    "prefix": rb"\bfn ee_",
    "layout": rb"repr\(C",
    "tls": rb"thread_local!",
    "static_mut": rb"\bstatic mut\b",
}
for rev in ("4444de19ab", "359fa00cd0", "57eba22f6a"):
    counts = collections.defaultdict(collections.Counter)
    with subprocess.Popen(["git", "archive", rev, "crates"], stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as archive:
            for entry in archive:
                if not entry.name.endswith(".rs"):
                    continue
                data = archive.extractfile(entry).read()
                code = re.sub(rb"//[^\n]*", b"", data)
                row = {k: len(re.findall(p, code)) for k, p in patterns.items()}
                row.update(files=1, lines=data.count(b"\n"))
                parts = entry.name.split("/")
                for key in ("all", parts[1], "/".join(parts[1:4])):
                    counts[key].update(row)
        if git.wait():
            raise SystemExit("git archive failed")
    for key in sorted(counts):
        if "/" not in key or key.endswith(("/units", "/gamecpp", "/iced_ui", "/renderer")):
            print(rev, key, dict(counts[key]))
PY
```

`cargo clippy --workspace --all-targets` passed on Linux at both December 16 revisions.
Clippy cannot establish
aliasing guarantees or decide whether an integer represents the right domain object.
For the design constraints, see the [object model plan](progress/unsafe-phase3-plan.md)
and [modernization plan](MODERNIZATION_PLAN.md).
