# Simulation output authority audit

Static trace of `67d9a64ac6` for the [deterministic engine plan](ee-sim-deterministic-engine.md). **The media consumer can change how units brake.** Loading graphics populates model parts that the simulation reads to choose a turn algorithm. Effects also retain simulation units, and the renderer can initiate their final release. These are the first two dependencies to remove before treating a disconnected renderer as interchangeable with a live one.

This audit identifies branches and writes in code. It does not establish a first divergent tick or claim a measured checksum difference. Paths start at [S, ee_sim/src](../../crates/ee_sim/src), [G, ee_game/src](../../crates/ee_game/src) or [R, ee_render/src](../../crates/ee_render/src). Dispatch lines refer to [G/sim_world.rs, WorldCell::dispatch_outputs](../../crates/ee_game/src/sim_world.rs#L654) at this revision.

## Delivery and reentry

The [output enum](../../crates/ee_sim/src/world/outputs.rs#L46) has **25 production variants**. Eight can wait in a scoped phase. The other 17 require synchronous delivery when connected. `Researched` is test only.

* An update releases the world borrow before dispatch. A barrier flushes the pending prefix in [S/world/game_hooks.rs:476](../../crates/ee_sim/src/world/game_hooks.rs#L476). An output handler can reenter and deliver a nested batch before the next item in the original one. G/physics.rs:1061,1086 scopes deferral through G/sim_world.rs:588.
* G/sim_world.rs:623–633 binds the farm transport for a proposal batch. Every production batch ends with `release_retired`, even if it contained no media request. The last reader of an old graphics table may have just released a row.
* Standalone stores retain ordinary outputs for collection. [S/world/outputs.rs:140–161](../../crates/ee_sim/src/world/outputs.rs#L140) intercepts a submitted `UpgradeMedia` for both standalone access modes and runs the driver synchronously. A connected sink that ignores every output skips that work. Game test dispatch also skips `Llm`, `Effect`, `FinishFire`, `DestroyEffect` and `PlayerAlert`. Compare real production paths.

## Media and audio

### 1. Separate simulation model data from graphic residency

`GraphicMedia` (703) enters G/preload_media.rs:54–80. The first acquisition loads a pinned row. G/preload_media.rs:220–282 gives R/gfx/gobj_media.rs:156–305 access to mutable models, tags, parts and collision storage. Final unload resets `GraphicParts`. [S/geom/graphic_store.rs:232](../../crates/ee_sim/src/geom/graphic_store.rs#L232) reads the current turret vector length and returns zero for a missing row. A session with no loader and no preinstalled parts can therefore supply zero for a turreted model.

There are **ten direct turret count reads** under S/units, S/combat and S/world at this revision.

| Consumers | Consequence |
| --- | --- |
| [S/units/pm_host.rs:295](../../crates/ee_sim/src/units/pm_host.rs#L295) → [S/units/pm.rs:1346–1364](../../crates/ee_sim/src/units/pm.rs#L1346) | For non-air braking, a positive count chooses `spin_down_from`. Zero chooses `turn_toward` or a bearing-based turn. Air always spins down. |
| S/units/uc_body.rs:846,1912, S/combat/cg_query.rs:397, S/combat/world.rs:844 | Turret transforms and aiming depend on parts. The zero case skips `aim.turn` and changes the turret flag in the shot plan. |
| S/units/cu_life.rs:302, S/units/host_fwd.rs:684 | Unit model and part handling consults the same live storage. |
| S/units/unit_file.rs:261, S/world/load_queue.rs:119, S/units/dop_repair/game.rs:33 | Save, restore and repair consult model part counts. Check compatibility across different media availability. |

Fix the source of these reads together. Install deterministic per-model data with match content before unit creation and restore. Keep texture uploads and renderer residency separate. Preserve the distinction between a legitimately turretless model and missing required content. A count alone cannot supply the positions and transforms read by aiming. Also trace tags, collision, animation timing and radii. For example S/tech/calamity_bomb_fx.rs:26–61 adjusts launch height using model geometry, which can change the captured start point. Damage divergence there is unproven.

### 2. Separate loader bookkeeping from rule changes

| Barrier and dispatch | What a missing consumer skips |
| --- | --- |
| `UpgradeMedia` 702 | G/sim_world.rs:637–652 and S/world/game_hooks.rs:379 run the same `UpgradeDriver` for direct requests. Its steps in S/units/upgrade_media.rs update counts and links and can initiate more class, template, research or sound work. The standalone shortcut covers direct submissions only. |
| `TechMedia` 716 | S/tech/node_media.rs:60–78 emits ordered class and button work. G/tech_tree/host.rs:18–70 processes area templates, buttons, items, sounds and a sleep. Class paths in G/preload.rs:41–56 and G/gamecpp/mod.rs:614–620 submit further upgrade work. Dropping the outer request also skips these nested submissions. |
| `OrderMedia` 699 | G/gamecpp/calamity_objects.rs:355–405 handles retained sounds and camera shake. Its class loader at 511–535 also enters S/units/player_rest.rs:824 for on-demand unit media checks, then loads class and button media. These requests carry live handles. |
| `SoundMedia` 706–710 | On nonzero loader status G calls S/units/upgrade_media.rs:94–99 to clear a still-matching pending sound slot. No consumer means no failure write. This affects later cues. No combat dependency was established. |
| `Audio` 698, `ScenarioSound` 712 | Voice control and playback in G/preload_media.rs. No device result is returned to the simulation in these arms. |

Keep any required class transitions in S before publishing presentation work. Move device failures, physical references and sleeps out of the rule path. Test nested class loads, unload balance and stale sound failures after replacement. Preserve the current signal and link checks until the pending state moves.

## Effects, groups and swaps

**Second priority after model data.** `Effect` (663), `FinishFire` (682) and `DestroyEffect` (693) reach R/gfx/sim_effects.rs. Creation receives a session read view, but rendering still resolves the current manager. A missing effect makes fire completion a no-op. Two separate dependencies need checks.

1. **Unit lifetime.** [R/gfx/effect_obj.rs:426](../../crates/ee_render/src/gfx/effect_obj.rs#L426) retains a unit. Destruction at 517–551 and replacement at 891–909 release or transfer holders. Legacy marching-line endpoints at 206–209 lack generation IDs. [S/units/cu_fwd_view.rs:29–103](../../crates/ee_sim/src/units/cu_fwd_view.rs#L29) changes arena counts and dispatches the last dereference to complex or simple unit teardown. Without a visual holder, that teardown can run earlier. Use generation-checked visual snapshots or make any required hold and release follow simulation events. Check destruction order, saved references and arena reuse.
2. **Handle sequence.** S/world/effects.rs:149–170 reserves handles for retained effects before delivery and also supports unreserved emissions. R/gfx/manager_obj.rs:352 activates the manager with the session counter. S/world/effect_store.rs:159–198 draws new handles from it. Skipping allocations for local effects can shift later reserved IDs. Separate local visual IDs from saved identities and test old saves, two sessions and late destruction. A different handle alone does not prove combat drift.

`SwapCamera` (736) resolves a held pair. S/world/outputs.rs:281–292 updates contagion and scenario references before `SwapEffects` (737) transfers renderer references. Preserve that order. Since `ab512e45f9`, `GroupMarker` (738) carries decided placements and queue indices. G/gamecpp/message.rs:887–921 checks local state and creates visuals. It no longer chooses a goal. Include markers in the allocation test.

## Gameplay transitions and returned inputs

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
