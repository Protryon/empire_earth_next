# Simulation output authority audit

Static trace of `3a2b559f78` for the [deterministic engine plan](ee-sim-deterministic-engine.md). The [output enum](../../crates/ee_sim/src/world/outputs.rs#L46) has **23 production variants** and one test variant. The highest priorities are the calamity start callback, externally returned commands and scenario progress driven by rendering or the HUD. Dropping the output sink would change gameplay. Checking only its match arms would miss other sources of feedback.

Paths below start at [S, ee_sim/src](../../crates/ee_sim/src), [G, ee_game/src](../../crates/ee_game/src) or [R, ee_render/src](../../crates/ee_render/src). Line numbers in the dispatch column refer to [G/sim_world.rs, WorldCell::dispatch_outputs](../../crates/ee_game/src/sim_world.rs#L638) at the audited revision. These are code paths, with no runtime comparison or claim of observed checksum drift.

## Changes in rounds 136 through 143

The historical StartCalamity row below is closed. All 20 class kinds now
use sim-owned records on cast and restore. The game no longer decides
whether to register, update or retire an order. Capture and audio observe
the same ordered transitions. Camera shake remains local, and the random
stream advances independently of graphics setup success. See the
[execution boundary](ee-sim-calamity-boundary.md).

## Changes in rounds 134 and 135

`OrderMedia` handles sound nodes and asset lifetimes for morale and logic
bomb. These requests carry live addresses and require immediate delivery
when a game is connected. A standalone session skips them. Simulation
owns the two timers, buff counters, disable flags, effect reservations,
and retirement. Capture still observes the before and after states. See
the [remaining fourteen classes](ee-sim-calamity-boundary.md).

## Changes in rounds 131 and 132

`ObserveOrder` carries capture points for conscription, line of sight and
the two special orders. Game capture pairs nested prefixes and writes the
records. Simulation executes the actions with or without a sink. The
[remaining 16 classes](ee-sim-calamity-boundary.md) still need game
delivery of `StartCalamity` and game class callbacks during the tick.

## Changes in rounds 129 and 130

The tables below describe the original audit revision. The following changes
affect what a standalone runner must still supply.

* `9e586d49dd` adds `ObserveCalamity` for capture. Special attack and
  special location orders register before observation. Other classes still
  require the synchronous `StartCalamity` transition. Check cast rejection,
  event order and destruction with recording enabled and disabled.
* `ab512e45f9` makes `GroupMarker` carry the decided placement and queue
  index. Stale attachments use a generation check. Compare goal state with
  delayed delivery and no consumer.
* The 3,000 ms scenario deadline in `5de1e0e348` changed seed 2 from
  3,330 SMUP records to 3,326. Rounds 191–197 kept the ending flag set.
  EE-SIM skips render frames, so the old zoom test passed on the first
  request. The compatibility fix consumes that flag after capture on the
  issuing update for every host. The trigger delay and letterbox animation
  retain the original 3,000 ms duration. The corrected
  build matched all 21 scenario golden digests on seed 2, including SMUP
  `3330 1237004413d2b0c8`. The other 81 digests matched round 128.
* `bb2df0c7a0` preserves storm geometry through graphics filtering.
  Verify both an absent visual and an invalid original archive. Only the
  latter should fail restoration.
* `fbf43f5f1a` keys AI response delivery by tick and request. Playback still
  needs the same recorded input stream.
* `dcbd57e039` replaces a bare dialog completion with a logical
  `DialogId`. The presenter keeps its own UI queue key. The manager accepts
  the matching completion once, before checking pause. A replay still needs
  the accepted input tick. A HUD timeout must not become an unrecorded
  gameplay decision.
* `b730f30e84` separates `ProposeReplant` from `AcceptedReplant`.
  A proposal can leave over the live transport. Only an accepted entry
  applies the order, at its original position after fast selection. The
  high bits of a saved ID matter. Two accepted entries for the same farm
  remain two commands. The first read resolves the target and captures
  selection length. The second read site resumes iteration after callbacks
  that may change the remaining members.

For the remaining startup callbacks, see the
[calamity migration plan](ee-sim-calamity-boundary.md).

## Delivery and reentry

[WorldAccess::ready_outputs](../../crates/ee_sim/src/world/game_hooks.rs#L429) and [WorldCell::defer_outputs](../../crates/ee_game/src/sim_world.rs#L570) determine delivery. An update commits and releases its world borrow before dispatch. A handler may borrow the same world again and publish further outputs. A nested batch can therefore run before the next item in the original batch. Preserve that ordering when moving work across the boundary.

* **Barrier** means synchronous delivery, flushing the pending prefix first. All 15 production variants outside `Output::can_defer` default to this mode.
* **Deferred** means eligible to wait inside an explicit phase, with immediate delivery otherwise. G/physics.rs around 1110 and 1157 scopes this around unit updates and subsequent work. Eight variants qualify. Eligibility says nothing about later responses.
* G/sim_world.rs captures the farm transport for a batch. Every production batch ends with G/preload_media.rs `release_retired`, even when no media event was present. A concurrent reader may just have released the last graphic reference.
* The game test dispatcher ignores Llm, Effect, FinishFire, DestroyEffect and PlayerAlert. Standalone simulation output collection also differs from the game. In particular S/world/outputs.rs `MediaRequest::submit` can apply an upgrade synchronously through the store. Tests using these paths alone cannot establish production parity.

## Gameplay transitions and returned inputs

| Variant | Dispatch | Consumer and authority | Risk and next action |
| --- | --- | --- | --- |
| `StartCalamity` | Barrier 683 | S/tech/calamity_record.rs emits a cast. G/gamecpp/calamity_objects.rs `start_cast` (438) reenters the world for `start.begin`, acquires the class, allocates the object, loads media, then binds the target and tile links. It may create contagion. G/gamecpp/calamity_capture.rs `ee_gamecpp_capture_calamity_start` (704) calls `calamity_objects::run_class(Phase::Start)` **even with recording off**. The result controls registration versus deletion before completion. | **Critical.** Move the entire start decision and its lifetime, target, random draws, cleanup and registration into S. Keep capture observation at the same point. Compare successful, failed and contagion casts with capture on and off. |
| `Replant` | Barrier 709 | S/units/cu_body.rs and uu_body.rs emit a farm ID. G/sim_world.rs `transport_for` selects the route. G/gamecpp/session_objs.rs `FarmTransport::replant` upgrades a weak reference and makes a `kMessageReplantFarms` record. Server `process_local_user_input` or client `process_user_input` submits it. No route means no submission. S/netmsg/bodies.rs resolves owner and `UnitCommand::Replant`, G/gamecpp/message.rs (1078) calls S/units/uc_create.rs `game::replant`. | **High.** This is an order proposal. Preserve transport validation, acceptance tick and order. Replay only the accepted input once, with live resubmission disabled. Test missing route, client and host. |
| `Llm` | Deferred 643 | G/ai_host.rs `LlmInbox::dispatch` holds a pending response by request ID and calls `ee_net::llm::dispatch_on_active_runtime`. G/physics.rs (1165) polls `take_response` for `tick.start`. An empty receiver waits, a disconnect yields an empty response. | **High.** Network completion changes which tick sees input. Record request identity, player, accepted response or cancellation and delivery tick. Exclude credentials and disable network calls on replay. |
| `Contagion` | Barrier 655 | S/world/outputs.rs `contagion_event` publishes for active capture. G/gamecpp/calamity_capture.rs `ee_gamecpp_capture_contagion_event` receives helper fields or operations 7, 8, 9 for damage, infection and cure. No world edit found in this observer. | Low gameplay risk. Preserve nested CONT record order and compare state with recording disabled. Distinguish this observer from the cast helper above. |

## Media and audio

| Variant | Dispatch | Consumer and authority | Risk and next action |
| --- | --- | --- | --- |
| `UpgradeMedia` | Barrier 684 | G/sim_world.rs `WorldCell::apply_upgrade` (619) drives S/units/upgrade_media.rs `UpgradeDriver`. Preparation and waits inspect state, advancement updates it and may deliver class, template, research and sound work recursively. Media counts and links survive the callback. | High reentry risk. Preserve balanced references and release the borrow around loading. Separate gameplay metadata from loader success and compare game and standalone upgrade outcomes. |
| `SoundMedia` | Barrier 688 | G/preload_media.rs `sound_media` checks the sample and loads or unloads it. A nonzero status with an upgrade source calls `WorldCell::update` then S/units/upgrade_media.rs `UpgradeSound::failed` (95). It clears the still-matching pending slot, checking the signal, link and upgrade. | Confirmed world feedback affecting later sound cues. Gameplay drift unproven. Keep failure bookkeeping with playback and test missing samples and replacement while pending. |
| `GraphicMedia` | Barrier 685 | G/preload_media.rs `graphic_request` takes a pinned row into `use_graphic`. `graphic_load_step` passes collision storage, data path and user texture settings to `ee_gfx_gobj_load`. Unload clears parts. Retirement follows release of the row. | Potential rule-data coupling. S/units/uc_anim.rs reads graphic metadata for timing, fallback, sound frames and `fire_on_attack_frame`. Verify whether missing graphics change projectile timing, origins, collision or random draws. Freeze rule metadata in match content. |
| `TechMedia` | Barrier 698 | G/tech_tree/host.rs `media` reads button data from the owner, invokes area `template_media`, item preload or `sound_object_load`. Class work calls `preload::set_unit_class_media` or `gamecpp::player_class_media` including button work. Sleep calls `ee_base::plat_core::time::sleep(1)`. | Reentrant reads and loader work, wall-time wait and player handle lifetime. Separate counts and immutable class data from loading. Keep waiting outside the tick. |
| `Audio` | Barrier 682 | G/preload_media.rs `Voices::deliver` uses the shared sound catalog, one-shots, play or reuse by logical voice ID and voice controls. No device result returned to simulation here. | Low. Keep physical retries and voice mapping in the consumer. Compare logical events when muted. |
| `ScenarioSound` | Barrier 694 | S/scenario/event.rs queues a nonzero handle. G/preload_media.rs `play_sound(sound.get(), 1.0, 0.0, 1.0)` has no return path to scenario state. | Low. Preserve sample lifetime. Test silence separately from the dialog completion path below. |

## Effects, groups and swaps

| Variant | Dispatch | Consumer and authority | Risk and next action |
| --- | --- | --- | --- |
| `Effect` | Barrier 647 | G/sim_world.rs checks access and builds a session-specific `WorldRead`. R/gfx/sim_effects.rs `RenderEffects::create` may reenter setup, use the current `ffi_manager::create` with a reserved handle or `place_decal` with visibility settings and effect random draws. | Mixed session and current-manager ownership. Separate visual IDs and random streams, then test two sessions with overlapping IDs and decals suppressed. |
| `DestroyEffect` | Barrier 677 | R/gfx/sim_effects.rs `RenderEffects::destroy` calls `ffi_manager::destroy` on the current manager using the raw handle. | Lifetime risk. Bind the render handle to its session and test late destruction after replacement. |
| `FinishFire` | Barrier 666 | R/gfx/sim_effects.rs `RenderEffects::kind` selects `finish_damaged` to set the finished flag, destroys other kinds and ignores missing handles. | Keep handle generation and teardown order. Verify absent and recycled handles. |
| `SwapCamera` | Barrier 718 | G/physics.rs `swap_camera` calls G/gamecpp/camera_io.rs `swap_unit`. The owner is read again to resolve targets and follow or clear camera state. | Preserve the held unit pair during reads. Verify swaps with and without an active follow target. |
| `SwapEffects` | Barrier 719 | G/physics.rs `swap_effects` calls R/gfx/ffi_manager.rs `ee_gfx_manager_replace_unit` on the current renderer. S/world/outputs.rs `begin_unit_swap` sends camera work first. `finish_unit_swap` updates contagion and scenario references before publishing effect replacement. | Keep simulation reference updates independent of render delivery. Test old and new ID lifetime and order through both callbacks. |
| `GroupMarker` | Barrier 720 | G/gamecpp/message.rs `group_marker` (1276) obtains ambient `sim_world::cell()`, checks pause and reads group, formation and queue state. Its `super::goal_location` call may replace the goal, as noted near 1378, before local visual effects. | High priority to prove read purity. Snapshot marker coordinates at command execution. Compare goal queues and targets with markers suppressed. |

## Deferred notifications

| Variant | Dispatch | Consumer and authority | Risk and next action |
| --- | --- | --- | --- |
| `PlayerAlert` | Deferred 679 | G/gamecpp/player_hosts.rs `AlertChannels::deliver` opens, loads or closes channels, plays if idle, updates minimap pings or posts HUD text. | Low. Preserve channel order and keep device idle decisions local. |
| `RefreshGroup` | Deferred 701 | G/screens/ui_objects.rs `main_game_form` presence gates G/gamecpp/records.rs `with_main_form` setting `mRefreshGroup`. | Low. Test absent form and repeated refresh. |
| `WonderStarted` | Deferred 706 | G/gamecpp/unit_ai_host.rs `wonder_started_chat` formats localized text for `wstr::add_chat_text`. | Low. Retain detached player bytes and name ID. |
| `MayNotUnpack` | Deferred 714 | G/gamecpp/message.rs `msg_chat_text(ChatText::MayNotUnpack, true)` gives local feedback. | Low. Verify suppression leaves the rejection unchanged. |
| `UpdateJit` | Deferred 717 | G/gamecpp/msg_direct.rs `ui_update_jit` requests `ui.posts.refresh_group`. | Low. Keep this a UI refresh and test without the HUD. |
| `ImprovementRejected` | Deferred 721 | G/gamecpp/message.rs `improvement_feedback` plays button audio and posts nonempty chat text. | Low. Check empty text and muted audio after rejection. |
| `ShowEpochName` | Deferred 697 | S/world/outputs.rs `show_epoch_name` writes `mEpochNameID` before dispatch. G/tech_tree/host.rs `show_epoch_name` posts 0x404 to refresh the form. | Low. Keep the ID write in the simulation and test with no form. |
| `Researched` | Test only | S/world/outputs.rs test observation, no production game arm. | Keep fixture coverage independent of the production transport. |

## Feedback outside the output enum

1. **Cinematic exit depends on rendering.** G/gamecpp/render_object.rs `frame_clocks_and_camera` (454–512) advances zoom using elapsed wall time and writes `gF4BE374`. G/gamecpp/scenario_host.rs `update_manager` (270) passes it to S/scenario/round.rs `Letterbox::report` (254). Exact equality to 1.0 permits `EndClear` to reset `mIsEndingCinematic`. S/scenario/entry.rs (520) reaches S/scenario/cinematic.rs `exit_cinematic`, clearing the mode and restoring speed. Timer offsets were already applied in `end` before letterbox out. Cinematic state changes the delta in S/scenario/round.rs `advance` and gates result handling in G/physics.rs (1189–1204). A stalled renderer can delay exit. Drive completion by logical ticks or an explicit recorded acknowledgment. Also isolate the start-camera path in G/gamecpp/scenario_host.rs `move_camera_to_start`, which uses zoom and scroll settings before trigger processing. Its effect on trigger results needs verification.
2. **HUD timing can resume scenarios.** G/iced_ui/hud_dialog.rs `pump` uses `now_ms` and can finish a dialog. G/screens/cpp_direct.rs `sc_mg_show_dialog` posts 0x508. G/physics.rs (979) handles it when `gScenarioSimDialogs` is false. G/gamecpp/scenario_host.rs `show_dialog` clears `mIsShowingDialog` and continues through presentation, a pause guard, `Dialog::resume` and `post_dialog`. S/scenario/cinematic.rs `prepare_end` checks the dialog state and queue. G/sim_driver/sim_ops.rs (99) has a separate automatic path. Accept a single ordered completion input per dialog and test auto-advance, manual dismissal and duplicate messages.
3. **Storm state depends on effect objects.** G/gamecpp/weather.rs `storm_begin` (128) chooses a route and footprint with environment randomness and creates weather through the effects world. The manager supplies effect references and bounds. `storm_is_over` checks for a missing effect or state 6. Center and tile count queries near 313 and 328 feed storm work, and save handling near 267 uses an effect handle. Give the simulation ownership of shape, draw order, position and lifetime. Check loss of the visual effect and mid-storm save/restore.

## Verification order

Start with the same scenario, seed and accepted inputs in two sessions. Run one normally and the other with delayed frames and no HUD. Compare cinematic flags, timer deltas, trigger order, speed and result tick at each boundary. Then vary graphic and sound availability, storm rendering and capture independently. For each first difference retain the tick, ordered inputs and outputs, authoritative state digest and random stream positions. Repeat with local and remote replant routes and recorded AI responses. Keep the gameplay callbacks active until their transitions have moved into the simulation.
