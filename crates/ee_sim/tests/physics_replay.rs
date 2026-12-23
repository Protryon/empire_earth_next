//! Check the standalone physics fixture against connected delivery and
//! independent expectations for the clock, RNG, units, and event order.
#[path = "../examples/support/climate.rs"]
pub mod climate;
#[path = "../examples/support/physics.rs"]
mod physics;
use ee_base::random::RandomStream;
use ee_sim::app::{active::StepList, active_ffi::active_set_list_in, capture::Writer};
use ee_sim::game_ids::EECalamityEnum as Calamity;
use ee_sim::ids::{CalamityClassHandle, PlayerId};
use ee_sim::units::physics_tick::CivNotice;
use ee_sim::units::tick_driver::{CivilizationInputs, TickDriver, WeatherManager};
use ee_sim::world::effects::EffectHandle;
use ee_sim::world::game_hooks::{Access, GameWorld, LocalHost, TickHost, WorldStore};
use ee_sim::world::Player;
use ee_sim::World;
use physics::{Driver, Event, AMBIENT, DECAY_MS, TICKS};
use std::rc::Rc;

fn set_fixture_clock(store: &WorldStore, edit: impl FnOnce(&mut ee_sim::units::physics_save::EeUnitsPhysicsSaved)) {
    store.update(|world| {
        let mut saved = world.saved_physics();
        edit(&mut saved);
        world.install_legacy_physics(saved);
    });
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn first_tick_consumes_only_its_own_pending_seed_before_any_random_draw() {
    let mut reference = Driver::new(123);
    let mut restored = Driver::new(123);
    let mut other = Driver::new(123);
    let tick = reference.store.inspect(|world| world.saved_physics()).mCurrentTick;
    restored.store.update(|world| world.restore_gameplay_seed(456));
    restored.store.update(|world| world.fixups.restore_tick(tick, 123));
    other.store.update(|world| world.fixups.restore_tick(tick, 789));
    let expected = reference.step(false);
    assert_eq!(restored.step(false), expected);
    assert_eq!(other.store.inspect(|world| world.gameplay_seed()), 123);
    assert_ne!(other.step(false).seed, expected.seed);
    assert_eq!(restored.step(false), reference.step(false));
}

#[test]
fn parallel_worlds_match_their_serial_replays_across_a_reload() {
    fn replay(seed: u32, connected: bool, reload: bool) -> Vec<physics::Frame> {
        let mut driver = Driver::new(seed);
        let mut frames = Vec::new();
        for tick in 1..=TICKS {
            let frame = driver.step(connected);
            if reload && tick == 24 {
                driver = Driver::restore(driver.checkpoint(&frame));
            }
            frames.push(frame);
        }
        frames
    }

    // The fixtures reuse unit IDs. Reload one match while the other stays live.
    let expected = [replay(123, false, true), replay(456, true, false)];
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for (index, seed) in [123, 456].into_iter().enumerate() {
            let start = &start;
            let reference = &expected[index];
            scope.spawn(move || {
                start.wait();
                let frames = replay(seed, index == 1, index == 0);
                for (tick, (actual, serial)) in frames.iter().zip(reference).enumerate() {
                    assert_eq!(actual, serial, "seed {seed}, tick {}", tick + 1);
                }
            });
        }
    });
}

#[test]
fn standalone_and_connected_ticks_match_through_a_mid_fire_reload() {
    let mut connected = Driver::new(123);
    let mut standalone = Driver::new(123);
    let mut unrelated = Driver::new(456);
    let mut draws = RandomStream::default();
    draws.set_seed(123);
    let mut yaw = 0.;
    let mut stock = 24;
    let [first, second] = AMBIENT;
    let mut remaining = DECAY_MS;
    for n in 1..=TICKS {
        let expected = connected.step(true);
        let other = unrelated.step(false);
        assert_ne!(expected.seed, other.seed);
        let actual = standalone.step(false);
        assert_eq!(actual, expected, "tick {n}");
        assert_eq!(actual.clock.mNumTicksDone, n);
        let paused = (6..9).contains(&n);
        if paused {
            assert_eq!(actual.order, [second]);
        } else {
            assert_eq!(actual.order, if n < 6 { AMBIENT } else { [second, first] });
            remaining[0] = (remaining[0] - 1000).max(0);
        }
        remaining[1] -= 1000;
        assert_eq!(actual.timers, remaining);
        // Arena and player always retain the unit. The active set and
        // update list each retain it once more while it is stepping.
        assert_eq!(actual.holders, [if paused { 2 } else { 4 }, 4]);
        assert_eq!(actual.heal_ms, 10_000. - (n % 10) as f32 * 1000.);
        assert_eq!(actual.weather.environment_ms, (n % 7 == 2).then_some(238_000 + n * 1000));
        if n == 1 {
            assert_eq!(actual.weather.daylight, None);
            assert_ne!(actual.weather.wind, other.weather.wind);
        } else if n == 2 {
            assert_eq!(actual.weather.daylight, Some(0.));
        }
        assert_eq!(actual.area_due, n.is_multiple_of(2));
        assert_eq!(actual.shift_due, n.is_multiple_of(4));
        assert_eq!(actual.resources_due, n == 26);
        let notice = match n {
            3 | 33 => Some(CivNotice::Warning),
            63 => Some(CivNotice::Expired),
            _ => None,
        };
        assert_eq!(actual.civ.notice, notice);
        // Preserve the previous host's draw order independently of both drivers.
        let tick_draw = ee_base::math::um::lrintf(draws.generate());
        assert_eq!(actual.clock.mTickRandom, tick_draw);
        let (angle, wind) = actual.clock.advance_wind(yaw, draws.generate());
        assert_eq!((actual.weather.yaw, actual.weather.wind), (angle, wind));
        yaw = angle;
        if n % 8 == 1 {
            stock = 24;
        }
        let purchase = n.is_multiple_of(2).then_some(stock >= 12);
        if purchase == Some(true) {
            stock -= 12;
        }
        assert_eq!(actual.purchase, purchase);
        assert_eq!(actual.reservations, ((24 - stock) / 12) as u32);
        if n.is_multiple_of(8) {
            let spread = draws.generate() <= 0.75;
            assert_eq!(actual.events.len(), 1 + usize::from(spread));
        }
        assert_eq!(actual.stock, stock);
        assert_eq!(actual.seed, draws.seed());
        if n == 24 {
            assert_eq!(actual.events, [Event::Ignite(0, EffectHandle(4)), Event::Ignite(1, EffectHandle(5))]);
            standalone = Driver::restore(standalone.checkpoint(&actual));
        } else if n == 25 {
            assert_eq!(actual.events, [Event::Finish(EffectHandle(5)), Event::Finish(EffectHandle(4))]);
        }
    }
    assert!(TickDriver::begin(standalone.store.as_ref(), 99_000).is_none());
}

#[test]
fn deferred_presentation_consumes_reserved_handles_without_changing_the_next_tick() {
    let mut immediate = Driver::new(123);
    let mut delayed = Driver::new(123);
    let mut disabled = Driver::new(123);
    let mut inbox = Vec::new();
    for n in 1..=TICKS {
        let expected = immediate.step(true);
        let queued = delayed.step(true);
        let headless = disabled.step(false);
        assert_eq!(queued, expected, "delayed tick {n}");
        assert_eq!(headless, expected, "headless tick {n}");
        let live = expected.passengers.iter().flatten().filter(|(_, _, handle)| *handle != 0).count();
        assert_eq!(immediate.present(n * 1000, expected.events), live);
        inbox.extend(queued.events);
        if n == 25 {
            // Six notifications for the first two ignitions and their
            // finishes, then four more across the checkpoint boundary.
            assert_eq!(inbox.len(), 10);
            assert_eq!(delayed.present(1, inbox.drain(..)), 0);
        }
    }
    assert_eq!(delayed.present(2, inbox), 0);
    assert_eq!(disabled.store.shared().clock.presentation_ms(), 0);
}

#[test]
fn ordered_collision_inputs_change_scheduling_even_when_the_lockstep_sum_matches() {
    use ee_sim::units::tick::{CollisionCommand, CollisionSettings};
    let mut live = Driver::new(123);
    let mut standalone = Driver::new(123);
    let mut reversed = Driver::new(123);
    let mut untouched = Driver::new(123);
    let one = CollisionCommand { unit: 1, mode: -1 };
    let eight = CollisionCommand { unit: 8, mode: -1 };
    let cycle = CollisionCommand { unit: 0, mode: -1 };
    let ignored = CollisionCommand { unit: 4, mode: 0 };
    let commands = [eight, one, cycle, ignored];
    let expected = live.step_with_commands(true, &commands);
    let other = reversed.step_with_commands(false, &[one, eight, cycle, ignored]);
    let baseline = untouched.step(false);
    let actual = standalone.step_with_commands(false, &commands);
    assert_eq!(expected, actual);
    assert_eq!(actual.processed, 4);
    assert_eq!((actual.collision.unit(), actual.collision.flags(), actual.period), (1, 0, 2));
    assert_eq!((other.collision.unit(), other.collision.flags(), other.period), (8, 0, 1));
    assert_eq!((baseline.collision.unit(), baseline.collision.flags(), baseline.period), (16, 15, 1));
    // The network sum includes the input count but does not hash their contents.
    assert_eq!(actual.checksum, baseline.checksum.wrapping_add(4));
    assert_eq!(actual.checksum, other.checksum);
    assert_ne!(actual, other);
    assert!(CollisionSettings::from_saved(16, 16).is_none());

    let mut restored = Driver::restore(standalone.checkpoint(&actual));
    for n in 2..=10 {
        let commands: &[CollisionCommand] = if n == 5 { std::slice::from_ref(&cycle) } else { &[] };
        let expected = live.step_with_commands(true, commands);
        let frame = restored.step_with_commands(false, commands);
        assert_eq!(frame, expected, "tick {n}");
        assert_eq!(frame.period, if (6..9).contains(&n) { 1 } else { 2 });
        assert_eq!(frame.collision.flags(), u32::from(n >= 5));
    }
}

#[test]
fn lockstep_uses_the_linked_actors_live_fields_without_drawing_randomness() {
    use ee_sim::app::active_ffi::active_handles_in;
    use ee_sim::units::sync_checksum::ChecksumParts;
    let mut driver = Driver::new(123);
    let frame = driver.step(false);
    driver.store.update(|world| {
        let handles = active_handles_in(world, StepList::Update);
        assert_eq!(handles.len(), 2);
        assert_eq!(world.checksum_inputs(1).0, 4); // two actors at (1,1), zero HP
        world.units_mut().get_by_handle_mut(handles[0].unwrap()).unwrap().unit.mHitPoints += 7;
        let sum = ChecksumParts::read(world, 1, frame.processed).finish(0, 0, 0);
        assert_eq!(sum, frame.checksum.wrapping_add(7));
        assert_eq!(world.gameplay_seed(), frame.seed);
    });
}

#[test]
fn restored_units_step_backwards_through_the_saved_order() {
    use std::fs::{self, File};
    use std::io::BufWriter;
    struct TraceFile(std::path::PathBuf);
    impl Drop for TraceFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let path = std::env::temp_dir().join(format!("ee-physics-{}-ustm", std::process::id()));
    let file = File::create_new(&path).unwrap();
    let trace = TraceFile(path);
    let mut original = Driver::new(123);
    for _ in 1..24 {
        original.step(true);
    }
    let checkpoint = original.step(true);
    assert_eq!(checkpoint.order, [AMBIENT[1], AMBIENT[0]]);
    let mut restored = Driver::restore(original.checkpoint(&checkpoint));
    // Finish the saved fire before tracing a tick with only unit updates.
    let before = restored.step(false);

    // The USTM digest exposes actual call order even though independent
    // timers would end with the same values in either traversal direction.
    let tag = u32::from_le_bytes(*b"USTM");
    let shared = restored.store.shared();
    let records = shared.recording.connect().unwrap();
    let writer = std::thread::spawn(move || Writer::new(BufWriter::new(file), &[]).run(records));
    shared.recording.only(&[tag]);
    let frame = restored.step(false);
    shared.recording.flush().unwrap();
    drop(shared);
    drop(restored);
    writer.join().unwrap();
    let bytes = fs::read(&trace.0).unwrap();

    // The rotting leaf records kind, unit ID, previous time, tick and new time.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (i, id) in AMBIENT.into_iter().enumerate() {
        let words = [5, id, before.timers[i] as u32, 1000, frame.timers[i] as u32];
        for byte in words.into_iter().flat_map(u32::to_le_bytes) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    let mut payload = Vec::from(before.clock.mNumTicksDone.to_le_bytes());
    payload.extend(2_u32.to_le_bytes());
    payload.extend(hash.to_le_bytes());
    assert_eq!(bytes, ee_sim::app::capture::record_bytes(tag, &payload));
}

#[test]
fn restored_computer_can_scan_before_collection_without_a_game_driver() {
    fn session(computer: bool) -> WorldStore {
        let mut world = World::new();
        let mut seat = Box::new(if computer { Player::new_computer() } else { Player::new() });
        use ee_sim::world::group::{Group, GroupKind};
        let player = world.name_player(&mut seat);
        let mut group = |kind| {
            world.groups_mut().alloc(Group { player: Some(player), kind, ..Default::default() }).to_raw() as usize
        };
        seat.objects.mActiveGroup = ee_sim::ids::GroupId::from_raw(group(GroupKind::Selected) as u64);
        seat.objects.mSelectedGroup = ee_sim::ids::GroupId::from_raw(group(GroupKind::Selected) as u64);
        seat.objects.mGroups = std::array::from_fn(|_| ee_sim::ids::GroupId::from_raw(group(GroupKind::Saved) as u64));
        seat.group_lists = Some(Default::default());
        seat.lists = Some(Box::default());
        seat.rts.mPlayerID = 1;
        world.set_player(PlayerId::new(1).unwrap(), seat);
        let store = WorldStore::new(world);
        store.update(|world| world.set_physics_rate(2, 1.));
        set_fixture_clock(&store, |clock| clock.mTicksToProcess = 2);
        store
    }

    let restored = std::rc::Rc::new(session(true));
    let other = std::rc::Rc::new(session(false));
    let mut replies = ee_sim::ai::llm::ReplyReplay::default();
    for n in 1..=2 {
        let time = 9_000 + n * 1000;
        let admitted = TickDriver::begin(restored.as_ref(), time).unwrap();
        let (tick, capture) = restored.update(|sim_world| {
            admitted
                .civilization(CivilizationInputs::default(), sim_world)
                .0
                .after_civilization(sim_world)
                .weather(0., 0., None, sim_world)
                .0
                .advance_storms(sim_world)
                .0
                .after_weather(sim_world)
                .after_area(sim_world)
                .update_units(None, sim_world)
        });
        capture.unwrap();
        let (tick, ai) = restored.update(|sim_world| {
            tick.after_effects(sim_world).after_calamities(sim_world).after_log(true, &7, sim_world)
        });
        let ai = ai.expect("unscheduled computer");
        assert!(ai.trace_line().is_none());

        // Interleave another session before the restored computer consumes
        // its reply. The other roster must not gain a computer or micro work.
        let admitted = TickDriver::begin(other.as_ref(), time).unwrap();
        let (unrelated, capture) = other.update(|sim_world| {
            admitted
                .civilization(CivilizationInputs::default(), sim_world)
                .0
                .after_civilization(sim_world)
                .weather(0., 0., None, sim_world)
                .0
                .advance_storms(sim_world)
                .0
                .after_weather(sim_world)
                .after_area(sim_world)
                .update_units(None, sim_world)
        });
        capture.unwrap();
        let (unrelated, ai_other) = other.update(|sim_world| {
            unrelated.after_effects(sim_world).after_calamities(sim_world).after_log(false, &8, sim_world)
        });
        assert!(ai_other.is_none());
        other.update(|sim_world| unrelated.finish(time + 2, sim_world));

        // A restored computer can have micro work before collection. With no
        // VM the entire AI phase ends before a script or file is requested.
        ai.replay(&restored, &[], &Default::default(), &mut replies).unwrap();
        restored.update(|sim_world| tick.finish(time + 3, sim_world));
        assert_eq!(restored.inspect(|world| world.saved_physics()).mNumTicksDone, n);
        assert_eq!(other.inspect(|world| world.saved_physics()).mNumTicksDone, n);
    }
    for (time, replaced) in [(12_000, false), (13_000, true)] {
        set_fixture_clock(&restored, |clock| clock.mTicksToProcess = 1);
        let admitted = TickDriver::begin(restored.as_ref(), time).unwrap();
        let (tick, capture) = restored.update(|sim_world| {
            admitted
                .civilization(CivilizationInputs::default(), sim_world)
                .0
                .after_civilization(sim_world)
                .weather(0., 0., None, sim_world)
                .0
                .advance_storms(sim_world)
                .0
                .after_weather(sim_world)
                .after_area(sim_world)
                .update_units(None, sim_world)
        });
        capture.unwrap();
        let (completion, ai) = restored.update(|sim_world| {
            tick.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
        });
        let ai = ai.unwrap();
        if replaced {
            restored.update(|world| *world = World::new());
            assert_eq!(ai.replay(&restored, &[], &Default::default(), &mut replies), Err("AI replay session replaced"));
        } else {
            assert_eq!(
                ai.replay(&other, &[], &Default::default(), &mut replies),
                Err("AI replay belongs to another store")
            );
            restored.update(|sim_world| completion.finish(12003, sim_world));
        }
    }
    replies.finish().unwrap();
}

#[test]
fn empty_and_missing_slots_commit_one_tick_without_an_extra_unit_phase() {
    use ee_sim::units::player_tick::UnitUpdates;

    let store = WorldStore::new(World::new());
    let shared = store.shared();
    store.update(|world| world.collision_settings.set_unit(16));
    for (expected_ticks, ids) in [(1, &[][..]), (2, &AMBIENT[..])] {
        store.update(|world| active_set_list_in(world, StepList::Update, ids));
        store.update(|world| world.label_draws(42));
        let mut updates = UnitUpdates::new(None, &shared.recording);
        let mut phases = 0;
        while let Some(phase) = store.update(|sim_world| updates.run(&store, sim_world)) {
            store.update(|world| phase.prepare(world));
            phases += 1;
        }
        store.inspect(|world| updates.finish(world.saved_physics().mNumTicksDone, world)).unwrap();
        assert_eq!(phases, ids.len().max(1));
        assert_eq!(store.inspect(World::tick_count), expected_ticks);
        assert_eq!(store.inspect(World::draw_label), 42);
    }
}

fn install_active_area(world: &mut World) -> ee_sim::ids::AreaEffectHandle {
    use ee_sim::tech::area_effect::EeAreaEffectCount;
    use ee_sim::world::heads::AreaEffectHead;

    // Keep an independent reference to inspect after the manager releases its own.
    let id = world.area_effects.effects.insert(AreaEffectHead {
        template: None,
        count: EeAreaEffectCount { mReferenceCount: 1 },
        fields: Default::default(),
    });
    world.area_effects.effects.retain(id);
    world.active_area_effects.items.push(id);
    id
}

#[test]
fn area_rebuild_releases_only_the_due_sessions_previous_list() {
    fn session(clock_ms: f32) -> (WorldStore, ee_sim::ids::AreaEffectHandle) {
        let store = WorldStore::new(World::new());
        store.update(|world| world.set_physics_rate(2, 1.));
        set_fixture_clock(&store, |clock| {
            clock.mTicksToProcess = 1;
            clock.mAreaEffectsClock = clock_ms;
        });
        let id = store.update(install_active_area);
        (store, id)
    }

    let due = session(1800.);
    let waiting = session(0.);
    for ((store, id), expected) in [(&due, true), (&waiting, false)] {
        let tick = TickDriver::begin(store, 1).unwrap();
        let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
        let (storms, _) =
            store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
        let (paths, update) = store.update(|sim_world| storms.advance_storms(sim_world));
        assert!(update.is_none());
        // Standalone delivery keeps pending output until the caller takes it.
        store.update(|world| world.request_replant(77));
        let area = store.update(|sim_world| paths.after_weather(sim_world));
        assert_eq!(area.area_due, expected);
        assert!(store.update(World::take_outputs).unwrap().iter().any(|event| {
            matches!(event, ee_sim::world::outputs::Output::ProposeReplant { unit_id } if unit_id.raw() == 77)
        }));
        store.inspect(|world| {
            assert_eq!(world.active_area_effects.is_empty(), expected);
            assert_eq!(
                world.area_effects.effects.read(*id, |effect| effect.count.mReferenceCount),
                if expected { 1 } else { 2 }
            );
        });
    }
}

#[test]
fn pending_path_output_precedes_area_rebuild_and_can_retire_the_session() {
    struct Connected {
        store: WorldStore,
        replace: bool,
    }
    impl GameWorld for Connected {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Connected {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<ee_sim::world::outputs::Output>, world: &mut World) {
            for output in batch {
                let ee_sim::world::outputs::Output::ProposeReplant { unit_id } = output else { continue };
                match unit_id.raw() {
                    // PathUpdate opens the first edit. Queue another notice
                    // for the edit consuming the area interval.
                    1 => world.request_replant(2),
                    2 => {
                        assert_eq!(world.saved_physics().mAreaEffectsClock, 300.);
                        assert!(!world.active_area_effects.is_empty());
                        if self.replace {
                            *world = World::new();
                            install_active_area(world);
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    for replace in [false, true] {
        let owner = Connected { store: WorldStore::default(), replace };
        owner.store.update(|world| {
            world.set_physics_rate(2, 1.);
            install_active_area(world);
        });
        set_fixture_clock(&owner.store, |clock| {
            clock.mTicksToProcess = 1;
            clock.mAreaEffectsClock = 1800.;
        });
        let tick = TickDriver::begin(&owner, 1).unwrap();
        let (resources, _) =
            owner.store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
        let (storms, _) =
            owner.store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
        let (paths, _) = owner.store.update(|sim_world| storms.advance_storms(sim_world));
        owner.store.update(|world| world.request_replant(1));
        assert!(paths.after_weather_connected(&physics::Connected(&owner)).area_due);
        owner.store.inspect(|world| {
            // The old World's interval is consumed before the replacement, whose own clock stays as it came.
            let elapsed = if replace { 0. } else { 300. };
            assert_eq!(world.saved_physics().mAreaEffectsClock, elapsed);
            assert_eq!(!world.active_area_effects.is_empty(), replace);
        });
    }
}

#[test]
fn shared_tick_reads_shift_after_area_and_publishes_completion_last() {
    let store = WorldStore::new(World::new());
    store.update(ee_sim::astar::pm::install);
    store.update(|world| world.set_physics_rate(2, 1.));
    set_fixture_clock(&store, |clock| {
        clock.mTicksToProcess = 1;
        clock.mAreaEffectsClock = 1800.;
        clock.mShiftModeClock = 0.;
    });
    let tick = TickDriver::begin(&store, 1).unwrap();
    let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
    let (storms, _) =
        store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
    let (paths, update) = store.update(|sim_world| storms.advance_storms(sim_world));
    assert!(update.is_none());
    let area = store.update(|sim_world| paths.after_weather(sim_world));
    assert!(area.area_due);
    assert!(
        store.update(|sim_world| ee_sim::astar::pm::PathUpdate::begin(&store, sim_world).is_some()),
        "path queues still held during area check"
    );
    assert_eq!(store.inspect(|world| world.saved_physics()).mAreaEffectsClock, 300.);
    assert_eq!(store.inspect(|world| world.saved_physics()).mShiftModeClock, 0.);
    set_fixture_clock(&store, |clock| clock.mShiftModeClock = 3700.);
    let players = store.update(|sim_world| area.after_area(sim_world));
    assert!(players.shift_due);
    assert_eq!(store.inspect(|world| world.saved_physics()).mShiftModeClock, 200.);
    assert_eq!(store.inspect(World::tick_count), 0);
    let (completion, capture) = store.update(|sim_world| players.update_units(None, sim_world));
    capture.unwrap();
    assert_eq!(store.inspect(World::tick_count), 1);
    assert_eq!(store.inspect(|world| world.saved_physics()).mNumTicksDone, 0);
    let (completion, ai) = store.update(|sim_world| {
        completion.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
    });
    assert!(ai.is_none());
    store.update(|sim_world| completion.finish(10, sim_world));
    assert_eq!(store.inspect(|world| world.saved_physics()).mNumTicksDone, 1);
    assert!(TickDriver::begin(&store, 11).is_none());
}

fn through_log<'a>(
    owner: &'a dyn GameWorld,
    store: &WorldStore,
    rate: u32,
    start: u32,
) -> ee_sim::units::tick_driver::TickCompletion<'a> {
    store.update(|world| {
        world.set_physics_rate(rate, 1.);
        let mut saved = world.saved_physics();
        saved.mTicksToProcess = 1;
        world.install_legacy_physics(saved);
    });
    let tick = TickDriver::begin(owner, start).unwrap();
    let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
    let (storms, _) =
        store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
    let (paths, _) = store.update(|sim_world| storms.advance_storms(sim_world));
    let (after, capture) =
        store.update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
    capture.unwrap();
    let (completion, ai) = store
        .update(|sim_world| after.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world));
    assert!(ai.is_none());
    completion
}

#[test]
fn final_delivery_precedes_tick_completion() {
    struct Connected(WorldStore);
    impl GameWorld for Connected {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Connected {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver(&self, batch: Vec<ee_sim::world::outputs::Output>) {
            for output in batch {
                if let ee_sim::world::outputs::Output::ProposeReplant { .. } = output {
                    set_fixture_clock(&self.0, |saved| {
                        assert_eq!(saved.mNumTicksDone, 0);
                        saved.mGameStarted = true;
                    });
                }
            }
        }
    }
    let owner = Connected(WorldStore::default());
    let completion = through_log(&owner, &owner.0, 2, 11);
    owner.0.update(|world| world.request_replant(17));
    assert!(completion.finish_connected(23, &physics::Connected(&owner)));
    let saved = owner.0.inspect(|world| world.saved_physics());
    assert_eq!(saved.mNumTicksDone, 1);
    assert!(!saved.mGameStarted);
}

#[test]
fn stale_completion_cannot_consume_the_replacement_start_notification() {
    let store = WorldStore::default();
    let completion = through_log(&store, &store, 2, 11);
    store.update(|world| {
        *world = World::new();
        world.mark_game_started(&world.shared.clone());
    });
    assert!(!store.update(|sim_world| completion.finish(23, sim_world)));
    let replacement = store.inspect(|world| world.saved_physics());
    assert!(replacement.mGameStarted);
    assert_eq!(replacement.mNumTicksDone, 0);
}

#[test]
fn interleaved_completions_keep_the_session_that_admitted_each_tick() {
    let first = WorldStore::new(World::new());
    let second = WorldStore::new(World::new());
    let a = through_log(&first, &first, 2, 11);
    let b = through_log(&second, &second, 4, 20);
    set_fixture_clock(&first, |saved| saved.mGameStarted = true);
    assert!(!second.update(|world| b.finish(27, world)));
    assert!(first.inspect(|world| world.saved_physics()).mGameStarted);
    assert_eq!(second.inspect(|world| world.saved_physics()).mTickWorkSum, 7);
    assert_eq!(first.inspect(|world| world.saved_physics()).mNumTicksDone, 0);
    assert!(first.update(|sim_world| a.finish(23, sim_world)));
    assert!(!first.inspect(|world| world.saved_physics()).mGameStarted);
    assert_eq!(first.inspect(|world| world.saved_physics()).mTickWorkSum, 12);
    assert_eq!(first.inspect(|world| world.saved_physics()).mGameTime, 500);
    assert_eq!(second.inspect(|world| world.saved_physics()).mGameTime, 250);
    assert_eq!(second.inspect(|world| world.saved_physics()).mNumTicksDone, 1);
}

#[test]
fn terminal_tick_consumes_the_draw_without_admitting_active_units() {
    use ee_sim::app::active_ffi::active_list_in;
    let store = WorldStore::new(World::new());
    store.update(|world| active_set_list_in(world, StepList::Activate, &AMBIENT));
    store.update(|world| world.set_physics_rate(2, 1.));
    set_fixture_clock(&store, |clock| {
        clock.mTicksToProcess = 1;
        clock.mGameStarted = true;
        clock.mGameOver = true;
    });
    let seed = store.inspect(World::gameplay_seed);
    assert!(TickDriver::begin(&store, 7).is_none());
    assert_ne!(store.inspect(World::gameplay_seed), seed);
    assert!(store.inspect(|world| world.saved_physics()).mGameStarted);
    assert_eq!(store.inspect(|world| world.saved_physics()).mTicksToProcess, 0);
    assert_eq!(store.inspect(|world| active_list_in(world, StepList::Activate)), AMBIENT);
    assert_eq!(store.inspect(World::tick_count), 0);
}

#[test]
fn civil_and_weather_boundaries_resample_the_clock_in_the_admitted_session() {
    // Each session has the same immutable 264-second deadline. Delivering
    // the first server notice moves only its own clock to that deadline.
    let first = Driver::new(37);
    let other = Driver::new(37);
    for driver in [&first, &other] {
        set_fixture_clock(&driver.store, |clock| clock.mGameClock = 240_000.);
    }
    let seed = other.store.inspect(World::gameplay_seed);
    let tick = TickDriver::begin(first.store.as_ref(), 5).unwrap();
    assert_eq!(tick.clock_ms(), 241_000.);
    assert!(tick.needs_civilization_inputs());
    let mut observer = Player::new();
    observer.rts.mObserverMode = true;
    let (resources, notice) = first.store.update(|sim_world| {
        tick.civilization(
            CivilizationInputs { server: true, ..Default::default() }.with_local(Some(&observer)),
            sim_world,
        )
    });
    assert!(!notice.blink);
    assert_eq!(notice.notice, Some(CivNotice::Warning));
    assert!(first.store.inspect(|world| world.saved_physics()).mResourceTimerPending);
    set_fixture_clock(&first.store, |clock| clock.mGameClock = 264_000.);
    let weather = first.store.update(|sim_world| resources.after_civilization(sim_world));
    assert!(weather.resources_due);
    assert!(!weather.manufacturing_notice(4, None));
    assert!(!first.store.inspect(|world| world.saved_physics()).mResourceTimerPending);
    set_fixture_clock(&first.store, |clock| clock.mGameTime = 265_000);
    let (storms, result) = first
        .store
        .update(|sim_world| weather.weather(0., 0., Some(WeatherManager::ClockOnly { deadline: 265_000 }), sim_world));
    let (paths, update) = first.store.update(|sim_world| storms.advance_storms(sim_world));
    assert!(update.is_none());
    assert_eq!(result.environment_ms, Some(265_000));
    let (completion, capture) = first
        .store
        .update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
    capture.unwrap();
    let (completion, ai) = first.store.update(|sim_world| {
        completion.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
    });
    assert!(ai.is_none());
    first.store.update(|sim_world| completion.finish(10, sim_world));
    assert_eq!(other.store.inspect(World::gameplay_seed), seed);
    assert_eq!(other.store.inspect(|world| world.saved_physics()).mGameClock, 240_000.);
    assert!(other.store.inspect(|world| world.saved_physics()).mResourceTimerPending);

    let tick = TickDriver::begin(other.store.as_ref(), 5).unwrap();
    let (resources, timer) = other.store.update(|sim_world| {
        tick.civilization(CivilizationInputs { server: true, scenario_game: true, ..Default::default() }, sim_world)
    });
    assert_eq!(timer.notice, None);
    assert!(!other.store.inspect(|world| world.saved_physics()).mCivTimerRuns);
    let weather = other.store.update(|sim_world| resources.after_civilization(sim_world));
    assert!(!weather.resources_due);
    let (storms, result) = other
        .store
        .update(|sim_world| weather.weather(0., 0., Some(WeatherManager::ClockOnly { deadline: 265_000 }), sim_world));
    let (paths, update) = other.store.update(|sim_world| storms.advance_storms(sim_world));
    assert!(update.is_none());
    assert_eq!(result.environment_ms, None);
    let (completion, capture) = other
        .store
        .update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
    capture.unwrap();
    let (completion, ai) = other.store.update(|sim_world| {
        completion.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
    });
    assert!(ai.is_none());
    other.store.update(|sim_world| completion.finish(10, sim_world));
}

#[test]
fn post_unit_callbacks_can_change_the_cast_queue_and_the_log_clock() {
    use ee_sim::tech::calamity_class::ClassSnapshot;
    use ee_sim::world::heads::CalamityHead;
    let store = WorldStore::new(World::new());
    store.update(|world| world.set_physics_rate(2, 1.));
    set_fixture_clock(&store, |clock| clock.mTicksToProcess = 1);
    let tick = TickDriver::begin(&store, 5000).unwrap();
    let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
    let (storms, _) =
        store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
    let (paths, update) = store.update(|sim_world| storms.advance_storms(sim_world));
    assert!(update.is_none());
    let (units, capture) =
        store.update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
    capture.unwrap();

    let before = store.inspect(|world| world.saved_physics());
    set_fixture_clock(&store, |clock| {
        clock.mGameTime = -1;
        clock.mTickTime = 125.;
        clock.mTickSeconds = 0.125;
    });
    let sampled = store.inspect(|world| units.effect_tick(world));
    assert_eq!((sampled.game_time, sampled.game_time_bits), (-1, u32::MAX));
    assert_eq!((sampled.tick_time, sampled.tick_seconds), (125., 0.125));
    assert_eq!(sampled.game_clock, before.mGameClock);
    set_fixture_clock(&store, |clock| *clock = before);

    let sight = ClassSnapshot {
        handle: CalamityClassHandle::from_u64(1),
        kind: Some(Calamity::kCalamityLineOfSight),
        lifetime: 500.,
        ..Default::default()
    };
    store.update(|world| world.calamity_classes.replace_classes(vec![Some(sight)]));
    let activate = |age| {
        let mut head = Box::new(CalamityHead::empty());
        head.links.mClass = sight.handle;
        head.fields.mTimeAlive = age;
        store.update(|w| w.active_casts.activate_order(head, &sight))
    };

    // Delivery changes the elapsed time and installs a cast. A second
    // cast arriving after the sample must still get that same 250 ms.
    set_fixture_clock(&store, |clock| clock.mTickTime = 250.);
    assert_eq!(activate(250.).1, 0);
    let phase = store.inspect(|world| units.after_effects(world));
    set_fixture_clock(&store, |clock| {
        clock.mTickTime = 120.;
        clock.mGameTime = 750;
    });
    assert_eq!(activate(250.).1, 1);
    let (survivor, slot) = activate(0.);
    assert_eq!(slot, 2);

    // Two retirements shift the survivor into slot zero. The log takes
    // the new game time only once the simulation finishes the sweep.
    let log = store.update(|sim_world| phase.after_calamities(sim_world));
    assert_eq!(store.inspect(|w| w.active_casts.active_handles()), [survivor]);
    set_fixture_clock(&store, |clock| clock.mGameTime = 800);
    assert_eq!(log.time(), 750);
    let (completion, ai) = store.inspect(|sim_world| log.after_log(false, &0, sim_world));
    assert!(ai.is_none());
    store.update(|sim_world| completion.finish(5010, sim_world));
}

#[test]
fn replay_retires_a_restored_conscription_before_the_log_phase() {
    use ee_sim::tech::calamity_class::ClassSnapshot;
    use ee_sim::world::heads::CalamityHead;

    for connected in [false, true] {
        let mut driver = Driver::new(123);
        let class = ClassSnapshot {
            handle: CalamityClassHandle::from_u64(1),
            kind: Some(Calamity::kCalamityConscription),
            ..Default::default()
        };
        driver.store.update(|world| world.calamity_classes.replace_classes(vec![Some(class)]));
        let mut record = Box::new(CalamityHead::empty());
        record.links.mClass = class.handle;
        driver.store.update(|w| w.active_casts.activate_order(record, &class));
        let expected = Driver::new(123).step(connected);
        assert_eq!(driver.step(connected), expected);
        assert_eq!(driver.store.inspect(|w| w.active_casts.active_count()), 0);
    }
}

#[test]
fn server_repairs_before_input_and_never_overwrites_unspent_ticks() {
    use ee_sim::netmsg::batch::TickHeader;
    use ee_sim::netmsg::bodies::DaylightCommand;
    use ee_sim::units::tick_driver::offline::{Batch, Server, ServerError, Turn};
    use ee_sim::world::game_hooks::RestoreRecord;
    let driver = Driver::with_ticks(123, 0);
    let store = &driver.store;
    store.update(|world| {
        world.retire_clock();
        world.set_loaded_seed(Some(1234));
        world.fixups.restore_tick(40, 234);
        world.fixups.restore(RestoreRecord::Dump("unused".into()));
    });
    let mut server = Server::default();
    let batch = |ticks| Batch {
        header: TickHeader { inputs: 0, ticks, speed_divisor: 1 },
        ticks_per_second: 1,
        cheats_enabled: false,
        messages: &mut [],
    };
    let step = server.step(store, Some(batch(0)), Turn::default());
    assert_eq!(step.skipped_dumps, ["unused"]);
    assert!(step.tick.unwrap().is_none());
    assert_eq!(store.inspect(World::gameplay_seed), 234);
    assert_eq!(store.inspect(|world| world.saved_physics()).mCurrentTick, 40);
    // A stale multiplayer seed must not overwrite the later tick repair.
    assert!(server.step(store, None, Turn::default()).tick.unwrap().is_none());
    assert_eq!(store.inspect(World::gameplay_seed), 234);
    store.update(|world| world.set_loaded_seed(Some(345)));
    assert!(server.step(store, None, Turn::default()).tick.unwrap().is_none());
    assert_eq!(store.inspect(World::gameplay_seed), 345);
    store.update(|world| world.restore_gameplay_seed(456));
    assert!(server.step(store, None, Turn::default()).tick.unwrap().is_none());
    assert_eq!(store.inspect(World::gameplay_seed), 456);
    let first = server.step(store, Some(batch(2)), Turn::default());
    assert!(first.tick.unwrap().is_some());
    assert!(first.skipped_dumps.is_empty());
    assert_eq!(store.inspect(|world| world.saved_physics()).mTicksToProcess, 1);
    server.cursor.pending_daylight.push(DaylightCommand::Snap);
    let before = store.inspect(|world| world.saved_physics());
    let rejected = server.step(store, Some(batch(1)), Turn::default());
    assert!(matches!(rejected.tick, Err(ServerError::OutstandingTicks)));
    assert_eq!(store.inspect(|world| world.saved_physics()), before);
    assert_eq!(server.cursor.pending_daylight, [DaylightCommand::Snap]);
    // A stray supplement must not consume pending daylight or tick debt.
    use ee_sim::netmsg::bodies::replay::{Error, Supplement};
    let stray = || Turn { message_fields: &[Supplement::Chat(b"orphan")], ..Default::default() };
    assert!(batch(0).checkpoint(&stray()).is_err());
    // Debt takes precedence even when the incoming fields are malformed.
    assert!(matches!(server.step(store, Some(batch(1)), stray()).tick, Err(ServerError::OutstandingTicks)));
    assert!(matches!(server.step(store, None, stray()).tick, Err(ServerError::Input(Error::Count))));
    assert_eq!(store.inspect(|world| world.saved_physics()), before);
    assert_eq!(server.cursor.pending_daylight, [DaylightCommand::Snap]);
    let second = server.step(store, None, Turn::default()).tick.unwrap().unwrap();
    assert_eq!(second.time_of_day, 0.35);
    assert_eq!(server.time_of_day, second.time_of_day);
    assert_eq!(server.yaw, second.weather.yaw);
    assert_eq!(store.inspect(|world| world.saved_physics()).mTicksToProcess, 0);
    assert_eq!(store.inspect(|world| world.saved_physics()).mNumTicksDone, 2);
    assert_eq!(store.inspect(|world| world.saved_physics()).mCurrentTick, 42);
    let before = store.inspect(|world| world.saved_physics());
    assert!(matches!(server.step(store, Some(batch(1)), stray()).tick, Err(ServerError::Input(Error::Count))));
    assert_eq!(store.inspect(|world| world.saved_physics()), before);
    assert!(store.inspect(|world| world.published_physics()).is_none());
    assert!(store.update(World::take_outputs).is_none());
}

#[test]
fn saved_command_tape_supplies_selection_and_daylight_without_regenerating_inputs() {
    use ee_sim::message_ids::EEMessageID;
    use ee_sim::units::tick_driver::offline::{RestoredBatch, Turn};
    let saved = physics::checkpoint_batch(8, &[], None, None);
    let mut restored = RestoredBatch::restore(&saved).unwrap();
    let (batch, turn) = restored.resume(Turn::default());
    assert!(turn.scenario_game);
    assert_eq!(turn.local, PlayerId::new(1));
    assert_eq!(batch.header.ticks, 1);
    assert_eq!(batch.messages.len(), 1);
    assert_eq!(batch.messages[0].fast, 7);
    assert_eq!(batch.messages[0].kind, EEMessageID::kMessageSnapToDaylight as u8);
}

#[test]
fn match_resume_rejects_missing_weather_and_excess_fixture_refunds() {
    use ee_sim::units::tick_driver::offline::Server;
    let mut server = Server::default();
    assert!(Driver::match_driver(123, 0, None).unwrap().restore_match(0, &server).is_err());
    server.weather = Some(WeatherManager::Installed { manager: weather_key(1), schedule: Default::default() });
    assert!(Driver::match_driver(123, 0, None).unwrap().restore_match(3, &server).is_err());
    assert!(Driver::match_driver(123, 0, None).unwrap().restore_match(2, &server).is_ok());
}

#[test]
fn player_timing_is_fixed_in_the_first_sweep_edit() {
    use ee_sim::units::player_tick::UnitUpdates;
    let driver = Driver::new(123);
    let store = driver.store.as_ref();
    let shared = store.shared();
    let slot = PlayerId::new(1).unwrap();
    let remaining = || store.inspect(|world| world.player(slot).unwrap().saved.mHealTimer);
    let before = remaining();
    let mut updates = UnitUpdates::new(None, &shared.recording);
    let start = store.update(|sim_world| updates.run(store, sim_world).unwrap());
    set_fixture_clock(store, |clock| clock.mTickTimeMs = 125);
    store.update(|world| start.prepare(world));
    assert_eq!(remaining(), before);
    set_fixture_clock(store, |clock| clock.mTickTimeMs = 250);
    while let Some(phase) = store.update(|sim_world| updates.run(store, sim_world)) {
        store.update(|world| phase.prepare(world));
    }
    store.inspect(|world| updates.finish(world.saved_physics().mNumTicksDone, world)).unwrap();
    assert_eq!(remaining(), before - 125.);
}

#[test]
fn unit_enters_ai_in_the_same_edit_that_resolves_its_registration() {
    use ee_sim::units::player_tick::UnitUpdates;
    let driver = Driver::new(123);
    let store = driver.store.as_ref();
    let unit = AMBIENT[0];
    store.update(|world| active_set_list_in(world, StepList::Update, &[unit]));
    let shared = store.shared();
    let mut updates = UnitUpdates::new(None, &shared.recording);
    let label = || store.inspect(World::draw_label);
    let mut entered = false;
    while let Some(phase) = store.update(|sim_world| updates.run(store, sim_world)) {
        let before = label();
        store.update(|world| phase.prepare(world));
        entered |= before == 0 && label() == unit;
    }
    store.inspect(|world| updates.finish(world.saved_physics().mNumTicksDone, world)).unwrap();
    assert!(entered);
    assert_eq!(label(), 0);
}

/// The class of two units, the command they follow and their state before the first tick.
struct Turn {
    action: ee_sim::unit_ids::EEUnitActionID,
    class: fn(&mut ee_sim::world::UnitClass),
    unit: fn(&mut ee_sim::world::Unit),
}

/// The phases of three ticks, and all they can change: both units, the random draws and the outputs. With `changes`,
/// both units must end different from how they began.
fn play(recorded: bool, changes: bool, turn: &Turn) -> (usize, String) {
    use ee_sim::ids::{ActionHandle, SavedUnitId};
    use ee_sim::units::{player_tick::UnitUpdates, script};
    let action = turn.action;
    let driver = Driver::new(123);
    let store = driver.store.as_ref();
    let shared = store.shared();
    let records = recorded.then(|| shared.recording.connect().unwrap());
    let class = ee_sim::ids::ClassId::new(9);
    store.update(|world| {
        let mut kind = ee_sim::world::UnitClass::new();
        (turn.class)(&mut kind);
        let mut commands = Box::<script::Script>::default();
        commands.actions.insert(action as i32, Box::new(script::Action::new(action as u32)));
        kind.links.mAIScript = commands.install(world, b"turn");
        let command = ActionHandle::from_u64(script::class_action(world, &kind, action as i32));
        world.unit_classes_mut().insert(class, kind);
        active_set_list_in(world, StepList::Update, &AMBIENT);
        for id in AMBIENT {
            let id = world.units().id_by_saved(SavedUnitId::new(id)).unwrap();
            let unit = world.units_mut().get_mut(id).unwrap();
            unit.unit.mUnitClass = Some(class);
            unit.unit.mHitPoints = 10;
            unit.complex.mCommand = command;
            (turn.unit)(unit);
        }
    });
    let units = || {
        let unit = |id| store.inspect(|w| format!("{:?}", w.units().get_by_saved(SavedUnitId::new(id)).unwrap()));
        AMBIENT.map(unit)
    };
    let start = units();
    let mut phases = 0;
    for tick in 1..=3 {
        set_fixture_clock(store, |clock| {
            clock.mTickTimeMs = 125;
            clock.mTickSeconds = 0.125;
            clock.mGameTime = 238_000 + tick * 125;
        });
        let mut updates = UnitUpdates::new(None, &shared.recording);
        while let Some(phase) = store.update(|world| updates.run(store, world)) {
            store.update(|world| phase.prepare(world));
            phases += 1;
        }
        store.inspect(|world| updates.finish(world.saved_physics().mNumTicksDone, world)).unwrap();
    }
    drop(records);
    let units = units();
    // Two turns that did nothing would also be equal.
    assert!(!changes || units.iter().zip(&start).all(|(now, start)| now != start), "a unit had no turn");
    let state = store.update(|world| {
        let outputs = world.take_outputs().map_or(0, |outputs| outputs.len());
        format!("{units:?} seed {} label {} outputs {outputs}", world.gameplay_seed(), world.draw_label())
    });
    (phases, state)
}

/// A recorded sweep gives every unit its full turn. Without a recording, a fish with nothing going on takes the short
/// one, in the phase of the unit before it. Both must leave the same world.
#[test]
fn the_short_turn_of_a_fish_leaves_what_the_full_one_does() {
    use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory};
    use ee_sim::world::{unit_fields::EeUnitsOrbital, Unit, UnitClass};
    const FOOD: i32 = 300;

    fn class(fish: &mut UnitClass) {
        fish.fields.mCategory = EEUnitCategory::kUnitCategoryNaval as u32;
        fish.fields.mUnitType = ee_data::known::unit::RES_FISH as u32;
        fish.fields.mResourceAmount = FOOD;
    }
    fn swimming(fish: &mut Unit) {
        fish.unit.mResourceAmount = FOOD;
        fish.complex.mNumOrbitals = 2;
        fish.complex.mOrbitals = [0.5, -2.75].map(|speed| EeUnitsOrbital { model: None, speed, angle: 3.0 }).to_vec();
    }

    use EEUnitActionID::{kActionIdle, kActionUnitRotting};
    /// Its name, whether the short turn is taken, the command and the change to both units.
    type Case = (&'static str, bool, EEUnitActionID, fn(&mut Unit));
    let cases: [Case; 9] = [
        ("swimming", true, kActionIdle, swimming),
        ("a trigger time that has passed", true, kActionIdle, |fish| {
            swimming(fish);
            fish.complex.mNextTriggerTime = 1;
        }),
        ("rotting", false, kActionUnitRotting, swimming),
        ("dead", false, kActionIdle, |fish| {
            swimming(fish);
            fish.unit.mHitPoints = 0;
        }),
        ("fished", false, kActionIdle, |fish| {
            swimming(fish);
            fish.unit.mResourceAmount -= 1;
        }),
        ("empty", false, kActionIdle, |fish| {
            swimming(fish);
            fish.unit.mResourceAmount = 0;
        }),
        ("attacked", false, kActionIdle, |fish| {
            swimming(fish);
            fish.complex.mNumAttackers = 1;
        }),
        ("off the map", false, kActionIdle, |fish| {
            swimming(fish);
            fish.rts.mTileX = -10000;
        }),
        ("disabled", false, kActionIdle, |fish| {
            swimming(fish);
            fish.complex.mIsDisabled = true;
        }),
    ];
    for (name, short, action, unit) in cases {
        let turn = Turn { action, class, unit };
        let (full_phases, full) = play(true, short, &turn);
        let (phases, state) = play(false, short, &turn);
        assert_eq!(state, full, "{name}");
        assert_eq!(phases < full_phases, short, "{name}: {phases} phases, {full_phases} in full");
    }
}

/// A recorded physics step always runs in full. Without a recording, the step of a unit that stands still and touches
/// nothing ends before that. Both must leave the same world.
#[test]
fn a_physics_step_with_nothing_to_do_leaves_what_the_full_one_does() {
    use ee_sim::unit_ids::{EEUnitActionID::kActionIdle, EEUnitCategory};
    use ee_sim::units::pm::Kind;
    use ee_sim::world::{Unit, UnitClass};

    fn standing(unit: &mut Unit) {
        unit.complex.mCurrentPhysicsAction = 3;
    }
    /// Its name, whether every step changes both units, and their state before the first tick.
    type Case = (&'static str, bool, fn(&mut Unit));
    let cases: [Case; 7] = [
        ("standing", false, standing),
        ("dead", false, |unit| unit.complex.mCurrentPhysicsAction = 6),
        ("stopping", true, |unit| {
            unit.complex.mCurrentPhysicsAction = 2;
            unit.complex.mVelocity = 1.;
        }),
        ("braking", true, |unit| {
            standing(unit);
            unit.complex.mVelocity = 1.;
        }),
        ("levelling its roll", true, |unit| {
            standing(unit);
            unit.complex.mRoll = 0.3;
        }),
        ("after a collision", true, |unit| {
            standing(unit);
            unit.complex.mCollisionResolutionCount = 200.;
        }),
        ("touching a unit that has gone", false, |unit| {
            standing(unit);
            unit.complex.mIsCollidable = 1;
            unit.add_contact_head(ee_sim::ids::UnitHandle::from_u64(1234).unwrap());
        }),
    ];
    type KindCase = (Kind, fn(&mut UnitClass));
    let kinds: [KindCase; 2] = [
        (Kind::Land, |class| {
            class.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen as u32;
            class.links.mPhysicsModel = Some(Kind::Land);
        }),
        (Kind::Naval, |class| {
            class.fields.mCategory = EEUnitCategory::kUnitCategoryNaval as u32;
            class.links.mPhysicsModel = Some(Kind::Naval);
        }),
    ];
    for (kind, class) in kinds {
        for (name, changes, unit) in cases {
            let turn = Turn { action: kActionIdle, class, unit };
            assert_eq!(play(false, changes, &turn).1, play(true, changes, &turn).1, "{kind:?} {name}");
        }
    }
}

#[test]
#[should_panic(expected = "foreign unit recording")]
fn a_sweep_cannot_record_a_second_session_with_the_same_unit_ids() {
    use ee_sim::units::player_tick::UnitUpdates;
    let first = Driver::new(123);
    let second = Driver::new(123);
    let shared = first.store.shared();
    let mut updates = UnitUpdates::new(None, &shared.recording);
    let phase = second.store.update(|sim_world| updates.run(second.store.as_ref(), sim_world).unwrap());
    second.store.update(|world| phase.prepare(world));
}

#[test]
fn weak_script_access_cannot_consume_a_physics_tick() {
    let driver = Driver::new(321);
    let weak = std::rc::Rc::downgrade(&driver.store);
    set_fixture_clock(&driver.store, |clock| clock.mTicksToProcess = 1);
    let before = driver.store.inspect(|world| world.saved_physics());
    let seed = driver.store.inspect(World::gameplay_seed);
    assert!(TickDriver::begin(&weak, 42).is_none());
    assert_eq!(driver.store.inspect(|world| world.saved_physics()), before);
    assert_eq!(driver.store.inspect(World::gameplay_seed), seed);
    assert!(TickDriver::begin(driver.store.as_ref(), 42).is_some());
}

#[test]
fn tick_keeps_the_manufacturing_delay_installed_before_the_draw() {
    use std::sync::Arc;
    let driver = Driver::new(37);
    let store = &driver.store;
    store.update(|world| world.observe_draws(|_, world| world.install_data(Arc::default())));
    let tick = TickDriver::begin(store.as_ref(), 5).unwrap();
    store.update(World::ignore_draws);
    let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
    // The original table delays manufacturing until 264s. The empty replacement has no delay.
    assert!(!store.update(|sim_world| resources.after_civilization(sim_world).resources_due));
    assert!(store.inspect(|world| world.saved_physics()).mResourceTimerPending);
}

#[test]
fn pending_output_can_reseed_before_both_tick_and_wind_draws() {
    struct Connected(WorldStore);
    impl GameWorld for Connected {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Connected {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<ee_sim::world::outputs::Output>, world: &mut World) {
            for output in batch {
                if let ee_sim::world::outputs::Output::ProposeReplant { unit_id } = output {
                    let saved = world.saved_physics();
                    assert_eq!(saved.mGameTime, 500);
                    assert_eq!(saved.mTicksToProcess, u32::from(unit_id.raw() == 123));
                    world.restore_gameplay_seed(unit_id.raw());
                }
            }
        }
    }

    let owner = Connected(WorldStore::default());
    owner.0.update(|world| {
        world.set_physics_rate(2, 1.);
        world.admit_live_batch(1);
        world.request_replant(123);
    });
    let tick = TickDriver::begin(&owner, 14).unwrap();
    let mut expected = RandomStream::default();
    expected.set_seed(123);
    assert_eq!(
        owner.0.inspect(|world| world.saved_physics()).mTickRandom,
        ee_base::math::um::lrintf(expected.generate())
    );
    assert_eq!(owner.0.inspect(World::gameplay_seed), expected.seed());

    let weather = owner.0.update(|sim_world| {
        tick.civilization(CivilizationInputs::default(), sim_world).0.after_civilization(sim_world)
    });
    owner.0.update(|world| world.request_replant(456));
    expected.set_seed(456);
    let (yaw, wind) = owner.0.inspect(|world| world.saved_physics()).advance_wind(0., expected.generate());
    let (storms, sample) = weather.weather_connected(0., 0., None, &physics::Connected(&owner));
    assert_eq!((sample.yaw, sample.wind), (yaw, wind));
    assert_eq!(owner.0.inspect(World::gameplay_seed), expected.seed());
    assert!(owner.0.update(|sim_world| storms.advance_storms(sim_world).1.is_none()));
}

#[test]
fn replacing_the_arena_during_output_cancels_the_pending_draw() {
    struct Replacing(WorldStore);
    impl GameWorld for Replacing {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Replacing {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<ee_sim::world::outputs::Output>, world: &mut World) {
            for output in batch {
                if matches!(output, ee_sim::world::outputs::Output::ProposeReplant { .. }) {
                    *world = World::new();
                    world.restore_gameplay_seed(72);
                    world.storms.install_manager(weather_key(1));
                }
            }
        }
    }
    for wind in [false, true] {
        let owner = Replacing(WorldStore::default());
        owner.0.update(|world| {
            world.set_physics_rate(2, 1.);
            world.admit_live_batch(1);
            world.storms.install_manager(weather_key(1));
        });
        let weather = wind.then(|| {
            let tick = TickDriver::begin(&owner, 14).unwrap();
            owner.0.update(|sim_world| {
                tick.civilization(CivilizationInputs::default(), sim_world).0.after_civilization(sim_world)
            })
        });
        owner.0.update(|world| world.request_replant(123));
        if let Some(weather) = weather {
            let manager = WeatherManager::Installed { manager: weather_key(1), schedule: Default::default() };
            let (storms, sample) = weather.weather_connected(0.1, 0.25, Some(manager), &physics::Connected(&owner));
            assert_eq!((sample.yaw, sample.daylight, sample.environment_ms), (0.25, None, None));
            assert!(owner.0.update(|sim_world| storms.advance_storms(sim_world).1.is_none()));
        } else {
            assert!(TickDriver::begin(&owner, 14).is_none());
        }
        assert_eq!(owner.0.inspect(|world| world.gameplay_seed()), 72);
    }
}

#[test]
fn tick_draw_can_reenter_before_debt_is_consumed_and_replace_the_arena() {
    for (replace, enabled) in [(false, false), (false, true), (true, false)] {
        let store = Rc::new(WorldStore::default());
        store.update(|world| {
            world.set_physics_rate(2, 1.);
            world.admit_live_batch(1);
        });
        let retired = std::sync::Arc::new(std::sync::Mutex::new(None));
        let old = retired.clone();
        store.update(|world| {
            world.observe_draws(move |_, world| {
                let mut saved = world.saved_physics();
                assert_eq!((saved.mGameTime, saved.mTicksToProcess), (500, 1));
                if replace {
                    *old.lock().unwrap() = Some(std::mem::replace(world, World::new()));
                    world.admit_live_batch(7);
                } else {
                    saved.mCivTimerRuns = enabled;
                    saved.mTicksToProcess = 4;
                    saved.mTickStartTime = 12;
                    world.install_legacy_physics(saved);
                }
            });
        });
        let tick = TickDriver::begin(store.as_ref(), 14);
        store.update(World::ignore_draws);
        let saved = store.inspect(|world| world.saved_physics());
        if replace {
            assert!(tick.is_none());
            assert_eq!((saved.mGameTime, saved.mTicksToProcess), (0, 7));
            let retired = retired.lock().unwrap().take().expect("the replaced World");
            assert_eq!(retired.saved_physics().mTicksToProcess, 1);
        } else {
            let tick = tick.unwrap();
            assert_eq!(tick.clock_ms(), 500.);
            assert_eq!(tick.needs_civilization_inputs(), enabled);
            set_fixture_clock(&store, |clock| clock.mCivTimerRuns = false);
            let (_, timer) = store.update(|sim_world| {
                tick.civilization(CivilizationInputs { local_pending: true, ..Default::default() }, sim_world)
            });
            assert!(!timer.blink);
            assert_eq!((saved.mPreviousTickStartTime, saved.mTickStartTime, saved.mTicksToProcess), (12, 14, 3));
        }
    }
}

#[test]
fn weather_cannot_reuse_a_manager_slot_from_a_replacement_world() {
    let store = WorldStore::default();
    store.update(|world| {
        world.set_standalone_rate(2, 1.);
        world.admit_live_batch(1);
        world.storms.install_manager(weather_key(1));
    });
    let tick = TickDriver::begin(&store, 10).unwrap();
    let weather = store.update(|sim_world| {
        tick.civilization(CivilizationInputs::default(), sim_world).0.after_civilization(sim_world)
    });
    store.update(|world| {
        *world = World::new();
        world.storms.install_manager(weather_key(1));
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mTimeOfDayRuns: true,
            ..world.saved_physics()
        });
    });
    let before = store.inspect(|world| (world.saved_physics(), world.gameplay_seed()));
    let manager = WeatherManager::Installed { manager: weather_key(1), schedule: Default::default() };
    let (storms, sample) = store.update(|sim_world| weather.weather(0.1, 0.25, Some(manager), sim_world));
    assert_eq!((sample.yaw, sample.daylight, sample.environment_ms), (0.25, None, None));
    assert!(store.update(|sim_world| storms.advance_storms(sim_world).1.is_none()));
    assert_eq!(store.inspect(|world| (world.saved_physics(), world.gameplay_seed())), before);
}

/// What a tick delivers, in order, with the World each delivery finds. The three calls that edit the World several
/// times are the host's own; the edits between them queue notices as the game's do.
#[test]
fn a_connected_tick_delivers_its_outputs_in_order() {
    struct Host {
        store: WorldStore,
        trace: std::sync::Mutex<Vec<String>>,
    }
    impl Host {
        /// The game's edit: what it queued is delivered before it returns.
        fn edit<R>(&self, edit: impl FnOnce(&mut World) -> R) -> R {
            (self as &dyn TickHost).edit(edit)
        }
        fn note(&self, what: &str) {
            self.store.inspect(|world| self.note_in(world, what));
        }
        fn note_in(&self, world: &World, what: &str) {
            let saved = world.saved_physics();
            let areas = world.active_area_effects.items.len();
            let line = format!(
                "{what} time {} area {} areas {areas} done {} seed {}",
                saved.mGameTime,
                saved.mAreaEffectsClock,
                saved.mNumTicksDone,
                world.gameplay_seed()
            );
            self.trace.lock().unwrap().push(line);
        }
    }
    impl GameWorld for Host {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Host {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<ee_sim::world::outputs::Output>, world: &mut World) {
            for output in batch {
                let ee_sim::world::outputs::Output::ProposeReplant { unit_id } = output else {
                    self.note_in(world, "other");
                    continue;
                };
                self.note_in(world, &format!("replant {}", unit_id.raw()));
                // A handler edits the World as well. Its notice comes before the rest of this batch.
                if unit_id.raw() < 100 {
                    (self as &dyn GameWorld).update_in(world, |world| world.request_replant(unit_id.raw() + 100));
                }
            }
        }
    }

    let host = Host { store: WorldStore::default(), trace: Default::default() };
    host.store.update(|world| {
        world.set_standalone_rate(2, 1.);
        world.restore_gameplay_seed(123);
        world.storms.install_manager(weather_key(1));
        install_active_area(world);
    });
    set_fixture_clock(&host.store, |clock| {
        clock.mTicksToProcess = 1;
        clock.mAreaEffectsClock = 1800.;
    });
    // left by an earlier edit that did not deliver
    let queue = |ids: [u32; 2]| host.store.update(|world| ids.map(|id| world.request_replant(id)));
    let tick = TickDriver::begin(&host, 1).unwrap();
    let weather =
        host.edit(|world| tick.civilization(CivilizationInputs::default(), world).0.after_civilization(world));
    queue([1, 2]);
    let manager = WeatherManager::Installed { manager: weather_key(1), schedule: Default::default() };
    let (storms, sample) = weather.weather_connected(0.1, 0.25, Some(manager), &physics::Connected(&host));
    host.note(&format!("weather {:08x}", sample.yaw.to_bits()));
    let (paths, _) = host.edit(|world| storms.advance_storms(world));
    queue([3, 4]);
    let area = paths.after_weather_connected(&physics::Connected(&host));
    assert!(area.area_due);
    host.note("after the areas");
    let (after, capture) = host.edit(|world| area.after_area(world).update_units(None, world));
    capture.unwrap();
    let (completion, ai) =
        host.edit(|world| after.after_effects(world).after_calamities(world).after_log(false, &0, world));
    assert!(ai.is_none());
    queue([5, 6]);
    completion.finish_connected(23, &physics::Connected(&host));
    host.note("done");
    assert!(host.store.update(World::take_outputs).is_none());
    let trace = host.trace.into_inner().unwrap();
    // Taken from the tick that locked the store by itself in each of the three calls.
    assert_eq!(
        trace,
        [
            "replant 1 time 500 area 1800 areas 1 done 0 seed 28854610",
            "replant 101 time 500 area 1800 areas 1 done 0 seed 28854610",
            "replant 2 time 500 area 1800 areas 1 done 0 seed 28854610",
            "replant 102 time 500 area 1800 areas 1 done 0 seed 28854610",
            "weather 3f28476e time 500 area 1800 areas 1 done 0 seed 1248692941",
            "replant 3 time 500 area 1800 areas 1 done 0 seed 858830767",
            "replant 103 time 500 area 1800 areas 1 done 0 seed 858830767",
            "replant 4 time 500 area 1800 areas 1 done 0 seed 858830767",
            "replant 104 time 500 area 1800 areas 1 done 0 seed 858830767",
            "after the areas time 500 area 300 areas 0 done 0 seed 858830767",
            "replant 5 time 500 area 300 areas 0 done 0 seed 858830767",
            "replant 105 time 500 area 300 areas 0 done 0 seed 858830767",
            "replant 6 time 500 area 300 areas 0 done 0 seed 858830767",
            "replant 106 time 500 area 300 areas 0 done 0 seed 858830767",
            "done time 500 area 300 areas 0 done 1 seed 858830767",
        ]
    );
}
