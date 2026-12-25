# Simulation output authority audit

Static trace of `4c55bf78cf` with delivery and technology media updates through round 190 for the [deterministic engine plan](ee-sim-deterministic-engine.md). **Turret geometry now survives media unload, and queued draws no longer delay effect unit releases.** Remaining risks include live model and tag reads, renderer-held units and shared effect IDs.

This audit identifies branches and writes in code. It does not establish a first divergent tick or claim a measured checksum difference. Paths start at [S, ee_sim/src](../../crates/ee_sim/src), [G, ee_game/src](../../crates/ee_game/src) or [R, ee_render/src](../../crates/ee_render/src). Dispatch lines refer to [G/sim_world.rs, WorldCell::dispatch_outputs](../../crates/ee_game/src/sim_world.rs#L654) at this revision.

## Delivery and reentry

The [output enum](../../crates/ee_sim/src/world/outputs.rs#L46) has **28 production variants**. Eight can wait in a scoped phase. The other 20 require synchronous delivery when connected. `UpgradeMedia` and `Researched` exist only in unit tests.

* An update releases the world borrow before dispatch. A barrier flushes the pending prefix in [S/world/game_hooks.rs:476](../../crates/ee_sim/src/world/game_hooks.rs#L476). An output handler can reenter and deliver a nested batch before the next item in the original one. G/physics.rs:1061,1086 scopes deferral through G/sim_world.rs:588.
* G/sim_world.rs:623–633 binds the farm transport for a proposal batch. Every production batch ends with `release_retired`, even if it contained no media request. The last reader of an old graphics table may have just released a row.
* Standalone stores retain ordinary outputs for collection. Connected sessions deliver presentation requests to their sink. Both run [upgrade transactions](../../crates/ee_sim/src/units/players/upgrade_media.rs) inside simulation. Prior deferred notifications flush before resolving the player and slot. The driver releases the arena before waiting or delivering a member, then resolves the next slot after delivery. Game test dispatch also skips `Llm`, `Effect`, `FinishFire`, `DestroyEffect` and `PlayerAlert`. Compare real production paths.

## Media and audio

### Rule data and graphic residency

`7f0eca7bf8` closed the turret residency dependency. G/preload_media.rs:913–944 installs immutable layouts during table loading. R/openformats/find.rs:150–167 decodes matching model definitions once per name. Missing definitions, failed decoding and models without mounts get empty layouts. [S/geom/graphic_store.rs:256–281](../../crates/ee_sim/src/geom/graphic_store.rs#L256) reads the installed count and transforms independently of mutable render parts. Standalone setup must supply equivalent layouts with the same content.

There are **ten direct turret count reads** under S/units, S/combat and S/world at this revision.

| Consumers | Consequence |
| --- | --- |
| [S/units/pm_host.rs:295](../../crates/ee_sim/src/units/movement/pm_host.rs#L295) → [S/units/pm.rs:1346–1364](../../crates/ee_sim/src/units/movement/pm/mod.rs#L1346) | For non-air braking, a positive count chooses `spin_down_from`. Zero chooses `turn_toward` or a bearing-based turn. Air always spins down. |
| S/units/uc_body.rs:846,1912, S/combat/cg_query.rs:397, S/combat/world.rs:844 | Turret transforms and aiming depend on parts. The zero case skips `aim.turn` and changes the turret flag in the shot plan. |
| S/units/cu_life.rs:302, S/units/host_fwd.rs:684 | Unit model and part handling uses the same installed layout. |
| S/units/unit_file.rs:261, S/world/load_queue.rs:119, S/units/dop_repair/game.rs:33 | Save, restore and repair consult model part counts. Check compatibility across different media availability. |

`GraphicMedia` (703) still loads a pinned row via G/preload_media.rs:54–80. G/preload_media.rs:220–282 and R/gfx/gobj_media.rs:156–305 mutate model handles, tags, parts and collision storage. Since `cc3476dd1e`, logic bomb launch and disable heights use the installed root radius for animation zero. Model metadata can supply the radius before an external buffer is verified. Missing or invalid radius lists require geometry import. Check tag positions, collision and animation timing separately.

### Separate loader bookkeeping from rule changes

| Barrier and dispatch | What a missing consumer skips |
| --- | --- |
| `TechMedia` 716 | G/sim_world.rs now receives only a button handle with its load flag or a sleep. S/tech/node_media.rs resolves each item and sound against the issuing session, then emits `GraphicMedia` or `SoundMedia`. Later rows are selected after callbacks. Area graphics and their optional media object are visited before sleep, including duplicates. Class, button and obsolete-class upgrades run via the simulation driver. See [the standalone reference-count regression](../../crates/ee_sim/tests/standalone_tech_media.rs). |
| `OrderMedia` 699 | Retained sounds and camera shake. Since `0d9abc2644`, [ClassSnapshot](../../crates/ee_sim/src/tech/calamity_record.rs) submits class and button upgrades in asset order at cast, save repair and teardown. [Standalone tests](../../crates/ee_sim/tests/standalone_cast.rs) cover overlapping casts and the caster changing owners. |
| `SoundMedia` 706–710 | The simulator clears a missing catalog link during the upgrade scan. An unavailable device sample no longer clears an installed link. The game releases the sample on the matching unload, including after a failed first load. |
| `Audio` 698, `ScenarioSound` 712 | Voice control and playback in G/preload_media.rs. No device result is returned to the simulation in these arms. |

Round 178 removed the production `UpgradeMedia` output and the game-side driver. The [connected cast regression](../../crates/ee_sim/tests/standalone_cast.rs) checks upgrade counts directly when the caster changes owners. The sink handles sounds and graphics while the simulation acquires and releases class and button references.

Round 190 removes the device failure callback from `SoundMedia`. The
[upgrade scan](../../crates/ee_sim/src/units/players/upgrade_media.rs) advances one
slot at a time. A stale catalog handle is a content error in both connected
and standalone sessions. A missing sample file or device is local to the
game. The media loader counts a failed acquisition until release. Keeping
the slot allows that release to occur and preserves later cue selection.
The [connected regression](../../crates/ee_game/src/sim_world.rs) installs
a session row without a game sample and checks the link through load and
unload. Continue checking nested loads and unload balance when moving
physical references and loader waits outside the rule path.

## Effects, groups and swaps

### Area icons and saved counters

The [unit rebuild](../../crates/ee_sim/src/units/unit/cu_world/mod.rs) resets
`mNumAreaEffects` and increments it once per installed template. Initial
placement skips that increment. Running saves restore the archived counter
after rebuilding. The counter can remain positive without a corresponding
icon, so consuming it at rebuild time would change the save.

The issuing [World](../../crates/ee_sim/src/world/effects.rs) accepts
square and circular icons on a unit with a complex parent. Scripted unit
placements follow the same path. The output carries the source generation
and any reserved handle. Each [effect update](../../crates/ee_sim/src/world/effect_store.rs)
drains cancellations first, then resolves admitted icons in newest-first
order. A dead source retires without consuming a count. A live source
consumes at most one positive signed count on its current complex parent.
Only surviving icons need the viewer, group and ghost projection.

**Intentional compatibility change.** Low detail used to prevent creation or
discard an icon during pointer repair. That could change saved counters,
unit lifetimes and later effect IDs. Detail now hides the projection while
the icon still steps, holds its source and survives save/load. The standard
running save layout is unchanged. Portable checkpoints add the count only
when nonzero and identify icon records by their saved graphic definition.

Connected play, including EE-SIM, still installs the manager during world
setup. That manager owns the effect list and runs the simulation cursor
between other effects. A connected session missing its manager between games
has no running list. Linked effects created directly by the manager still
use its creation path and shared handle sequence. A standalone server uses
the [session list](../../crates/ee_sim/src/world/effect_store/offline.rs)
without a renderer. Start that session before draining setup outputs. The
[headless checks](../../crates/ee_sim/tests/standalone_projectiles.rs)
cover discarded projections, detail changes, cancellation, swaps, duplicate
icons and restoration onto new unit generations.

### Projectiles and other live effects

Round 173 adds a [standalone projectile manager](../../crates/ee_sim/src/world/effect_store/offline.rs).
It consumes typed requests while leaving ordered outputs available to the
caller. It applies cancellations and impacts after units, then releases the
target, graphic and attachment in that order. A release checks the retained
generation because teardown can reenter. The live manager continues to own
its references. Compare both against the cases below, especially saved IDs
when other visual effects allocate handles between shots.

`Effect` (663), `FinishFire` (682) and `DestroyEffect` (693) reach R/gfx/sim_effects.rs. Creation receives a session read view, but rendering still resolves the current manager. A missing effect makes fire completion a no-op. Three dependencies need checks.

1. **Unit lifetime.** [R/gfx/effect_obj.rs:428](../../crates/ee_render/src/gfx/effect_obj.rs#L428) retains a unit. Since `e4f7e222f4`, manager retirement at 462–510 releases targets and attachments even when queued draws retain media. Replacement at 947–965 transfers holders. Legacy marching-line endpoints at 208–211 lack generation IDs. [S/units/cu_fwd_view.rs:29–103](../../crates/ee_sim/src/units/unit/cu_fwd_view.rs#L29) changes arena counts and dispatches the last dereference to complex or simple unit teardown. Without a visual holder, that teardown can run earlier. Use generation-checked visual snapshots or make any required hold and release follow simulation events. Check destruction order, saved references and arena reuse.
2. **Handle sequence.** S/world/effects.rs:149–170 reserves handles for retained effects before delivery and also supports unreserved emissions. R/gfx/manager_obj.rs:352 activates the manager with the session counter. S/world/effect_store.rs:159–198 draws new handles from it. Skipping allocations for local effects can shift later reserved IDs. Separate local visual IDs from saved identities and test old saves, two sessions and late destruction. A different handle alone does not prove combat drift.
3. **Projectile timing.** Since `bdd0e04c8c`, [ShotFlight and ProjectileHit](../../crates/ee_sim/src/world/effect_store/tracer.rs) calculate flight and apply recoil to the retained unit generation. Since `fbfde6db02`, the simulation store advances shot and beam deadlines after queued cancellations, before drawing. The live manager still owns the store and decides when to create and step effects. Launch geometry uses the weapon tag and model endpoint. Linked effects are created before recoil draws. Keep that order while separating impact settlement from presentation delivery. Test a stale target, a beam on a tick boundary and two draws on an eligible hit.

`SwapCamera` (736) resolves a held pair. S/world/outputs.rs:281–292 updates contagion and scenario references before `SwapEffects` (737) transfers renderer references. Preserve that order. Since `ab512e45f9`, `GroupMarker` (738) carries decided placements and queue indices. G/gamecpp/message.rs:887–921 checks local state and creates visuals. It no longer chooses a goal. Include markers in the allocation test.

## Gameplay transitions and returned inputs

Round 180 adds synchronous `Insurance`, `Adaptation` and `ScenarioSoundFile`
outputs. Simulation supplies values and a filename. The game localizes
the announcements and handles one-shot playback. No device handle returns
to simulation.

Round 179 replaces the direct simulation chat post with `ResultAnnouncement`.
A result change queues an owned name and outcome, publishes the announcement,
then rechecks the player before committing the result. Victory sweeps expose
the same values through their existing event. Only the game looks up localized
text and formats the chat message.


All 20 calamity kinds now start, update and retire in S. The old `StartCalamity` output is gone. See the [execution boundary](ee-sim-calamity-boundary.md). `Contagion` (671), `ObserveOrder` (700) and `ObserveCalamity` (701) record already-decided transitions. Preserve nested capture order and compare with recording off.

Two outputs can lead to later inputs. Omitting the consumer can change the input stream. Isolate that from a comparison using identical accepted inputs.

* `ProposeReplant` (727, barrier) sends a saved unit ID through the bound farm transport. Only the accepted record in S/netmsg/bodies.rs:529 applies the order. Since `b730f30e84`, replay must preserve full IDs, fast selection ordering and duplicate accepted commands while suppressing live resubmission.
* `Llm` (659, deferrable) dispatches through G/ai_host.rs. G/physics.rs:1089 polls `take_response` for the input tick. Preserve the request identity, delivery tick and accepted response or cancellation introduced by `fbf43f5f1a`. Replay without network access.

## Deferred notifications

The seven remaining deferrable variants are `PlayerAlert` (695), `ShowEpochName` (715), `RefreshGroup` (719), `WonderStarted` (724), `MayNotUnpack` (732), `UpdateJit` (735) and `ImprovementRejected` (739). These deliver alerts, form refreshes, chat and rejection feedback. S writes the epoch name before the refresh. No gameplay result was found returning from these arms.

## Feedback outside the output enum

* **Dialog timing.** G/iced_ui/hud_dialog.rs:75 can advance using wall time. G/sim_world.rs:172–176 maps a UI key to the logical `DialogId` introduced in `dcbd57e039`. S/scenario/round.rs:109 accepts a matching completion. Replay the accepted tick once, including pause, timeout and manual dismissal cases.
* **Camera and result.** G/gamecpp/scenario_host.rs:223 reads zoom and scroll settings. S/scenario/round.rs:545 clears `mIsMovingCamera` on reaching the start. The flag enters capture at S/scenario/sm_capture.rs:800 and is serialized. The shared cursor at S/scenario/round.rs:324–385 resumes trigger scanning in the same update after camera work. Verify flag parity separately from trigger outcomes. S/scenario/entry.rs:527 drives the round and returns the victory check. Rendering no longer gates cinematic exit.
* **Historical timing guard.** The 3,000 ms ending deadline in `5de1e0e348` changed seed 2 from 3,330 SMUP records to 3,326. Consuming the ending flag after capture on the issuing update restored all 21 scenario golden digests on that build, including SMUP `3330 1237004413d2b0c8`. Trigger delay and letterbox animation keep the 3,000 ms duration.
* **Weather.** S/app/storm_state.rs and S/world/environment.rs own storm state. G/gamecpp/weather.rs:78–135,228 projects movement and supplies missing visual geometry for archives. Keep testing a filtered visual and a corrupt original archive separately. Only the corrupt archive should fail.

## Verification order

1. Run identical content and accepted inputs with a live loader and with no media consumer. Compare a turreted non-air unit braking, aiming and firing, then save and reload it. Include turretless and air controls. Check turn rate, yaw, shot origin and tick, part counts and random stream positions.
2. Repeat with effects suppressed, delayed and destroyed during swaps. Compare holder counts, last releases, unit reuse and saved handles separately from the gameplay digest.
3. Vary class preload order, missing samples, failed graphics loads, capture and HUD timing independently. Replay accepted farm, AI and dialog inputs without resubmitting them. Retain the first differing tick, ordered inputs and outputs, state digest and stream positions. Test standalone and connected production paths before removing a barrier.
