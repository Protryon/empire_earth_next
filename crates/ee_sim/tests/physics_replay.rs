//! Replay a small, fixed scenario through the same tick phases as ee_game.
//! The connected driver consumes batches immediately. The standalone driver
//! drains the World at tick boundaries, without a game, renderer or device.
use ee_base::random::RandomStream;
use ee_data::tables::{EeDataWorldEntry, SimulationData};
use ee_data::world_constants::EEWorldConstant;
use ee_sim::app::{
    active::{update_active_units, StepList},
    active_ffi::{active_list_in, active_set_list_in, queue_unit_in},
};
use ee_sim::ids::{ActionHandle, ClassId, PlayerId, TechNodeId};
use ee_sim::tech::calamity_class::EE_CALAMITY_FUNCTOR_FIRE;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::tech::pricing::PreparedCost;
use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory};
use ee_sim::units::physics_save::{self, EeUnitsPhysicsSaved, PhysicsSave};
use ee_sim::units::physics_tick::{CivNotice, CivTimer, PhysicsTick, Weather};
use ee_sim::units::save_prim::{Primitive, SaveIo};
use ee_sim::units::{kinds::EE_OBJECT_COMPLEX_UNIT, player_kind};
use ee_sim::units::{player, script};
use ee_sim::world::effect_store::EffectStore;
use ee_sim::world::effects::{EffectHandle, EffectPlace};
use ee_sim::world::game_hooks::{Access, GameWorld, OutputBatch, OutputSink, WorldStore};
use ee_sim::world::graphic_effects::EffectRow;
use ee_sim::world::outputs::Output;
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;
use std::collections::VecDeque;
use std::sync::Mutex;

const TICKS: u32 = 66;
const AMBIENT: [u32; 2] = [0x0100_0065, 0x0100_0066];
const DECAY_MS: [i32; 2] = [40_000, 75_000];

struct Driver {
    store: WorldStore,
    delivered: Mutex<Vec<Output>>,
    player: u64,
    passengers: [u64; 2],
    ambient: [u64; 2],
    technology: TechNodeId,
    effects: EffectStore,
    time_of_day: f32,
    yaw: f32,
    next_environment: u32,
}

impl GameWorld for Driver {
    fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
        Access::Connected { store: &self.store, sink: self }
    }
}

impl OutputSink for Driver {
    fn deliver(&self, batch: OutputBatch<'_>) {
        let records = batch.into_records();
        self.delivered.lock().unwrap().extend(records);
    }
}

#[derive(Debug, PartialEq)]
enum Event {
    Ignite(usize, EffectHandle),
    Finish(EffectHandle),
}

#[derive(Debug, PartialEq)]
struct Frame {
    clock: EeUnitsPhysicsSaved,
    civ: CivTimer,
    weather: Weather,
    heal_ms: f32,
    resources_due: bool,
    area_due: bool,
    shift_due: bool,
    seed: u32,
    stock: i32,
    passengers: [(i32, bool, u32); 2],
    events: Vec<Event>,
    order: Vec<u32>,
    timers: [i32; 2],
    holders: [u32; 2],
}

impl Driver {
    fn new(seed: u32) -> Self {
        let mut world = World::new();
        let mut world_entries =
            vec![EeDataWorldEntry::default(); EEWorldConstant::kWorldWonderHealEpochStep as usize + 1];
        world_entries[EEWorldConstant::kWorldWonderHealEpochStep as usize].mLongValue = 3;
        world_entries[EEWorldConstant::kWorldWonderHealAmount as usize].mLongValue = 10;
        world.install_data(SimulationData { world_entries, ..Default::default() }.into());
        let slot = PlayerId::new(1).unwrap();
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = 1;
        pl.fields.mHealsUnits = true;
        pl.saved.mHealTimer = 10_000.;
        pl.lists = Some(Box::default());
        let player = pl.as_handle();
        world.set_player(slot, pl);
        world.initialize_player_groups(slot);
        let tree = world.tech_mut().new_tree();
        world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let technology = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(technology).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, technology);
        world.tech_mut().node_data_mut(technology).unwrap().fields.mCosts[2] = 12;

        let class_id = ClassId::new(3);
        let mut class = UnitClass::new();
        class.fields.mIsDeletable = true;
        world.unit_classes_mut().insert(class_id, class);
        let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let passengers = [101, 102].map(|id| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mUnitID = id;
            unit.rts.mPlayer = Some(slot);
            unit.unit.mUnitClass = Some(class_id);
            unit.unit.mHitPoints = 100;
            unit.complex.mIsDeletable = true;
            unit.complex.mPreviousPart = Some(carrier);
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            handle
        });

        let action = EEUnitActionID::kActionUnitRotting as u32;
        let mut script = Box::<script::Script>::default();
        script.actions.insert(action as i32, Box::new(script::Action::new(action)));
        let mut ambient_class = UnitClass::new();
        ambient_class.fields.mCategory = EEUnitCategory::kUnitCategoryAmbient as u32;
        ambient_class.links.mAIScript = script.install(&mut world, b"ambient");
        let command = ActionHandle::from_u64(script::class_action(&world, &ambient_class, action as i32)).unwrap();
        let ambient_id = ClassId::new(4);
        world.unit_classes_mut().insert(ambient_id, ambient_class);
        let ambient = [0, 1].map(|i| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mUnitID = AMBIENT[i];
            unit.rts.mTileX = 1;
            unit.rts.mTileY = 1;
            unit.rts.mPlayer = Some(slot);
            unit.unit.mUnitClass = Some(ambient_id);
            unit.complex.mCommand = Some(command);
            unit.complex.mRottingAwayTime = DECAY_MS[i];
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            handle
        });
        let shared = &world.shared;
        shared.graphic_effects.replace(vec![Some(EffectRow {
            fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 0x3e, ..Default::default() },
            object: 0,
            linked: [0; 3],
        })]);
        let mut effects = EffectStore::new();
        effects.activate(&shared.effect_handles);
        shared.random.set_seed(seed);
        shared.clock.set_rate(1, 1.0);
        shared.clock.update(|s| {
            s.mGameClock = 238_000.;
            s.mTicksToProcess = TICKS;
            s.mCivTimerRuns = true;
            s.mTimeOfDayRuns = true;
            s.mTimeOfDayStep = -0.002;
            s.mResourceTimerPending = true;
        });
        shared.clock.publish();
        let store = WorldStore::new(world);
        let refs = player::refs_of(&store, player).unwrap();
        for unit in ambient {
            player::with_ref(&refs, |p| p.add_unit(&store, unit, true));
        }
        Self {
            store,
            ambient,
            delivered: Mutex::default(),
            player,
            passengers,
            technology,
            effects,
            time_of_day: 0.999,
            yaw: 0.,
            next_environment: 239_000,
        }
    }

    fn step(&mut self, connected: bool) -> Frame {
        let owner: &dyn GameWorld = if connected { &*self } else { &self.store };
        let shared = self.store.shared();
        let n = shared.clock.saved().mNumTicksDone + 1;
        // Restart the first unit at the back of the active list. This
        // differs from creation order across the mid-fire checkpoint.
        if n == 6 || n == 9 {
            owner.update(|world| queue_unit_in(world, self.ambient[0], n == 9));
        }
        let start = n * 1000;
        let tick = PhysicsTick::begin(&shared, start).unwrap();
        update_active_units(owner);
        let civ = tick.civilization(true, true, true);
        let resources_due = tick.resource_timer_due(264);
        // Enable storms after one overdue step. A fixed seven-second
        // interval puts the following deadline just beyond the checkpoint.
        let deadline = (n > 1).then_some(self.next_environment);
        let weather = tick.advance_weather(self.time_of_day, self.yaw, deadline);
        if let Some(mut paths) = ee_sim::astar::pm::PathUpdate::begin(owner) {
            while let Some(phase) = paths.run() {
                use ee_sim::astar::pm::PathPhase;
                match phase {
                    PathPhase::Read(schedule) => owner.inspect(|world| schedule.prepare(world)),
                    PathPhase::Stranded(report) => owner.update(|world| report.prepare(world)),
                    PathPhase::Repair(mut repair) => {
                        while let Some(next) = owner.update(|world| repair.advance(world)).commit() {
                            repair = next;
                        }
                    }
                }
            }
        }
        let area_due = tick.area_check_due();
        let shift_due = tick.shift_check_due();
        let mut updates = tick.player_tick().update_units(None, 16);
        while let Some(phase) = updates.run(owner) {
            owner.update(|world| phase.prepare(world));
        }
        updates.finish().unwrap();
        let income = shared.random.generate_int(10, 20);
        owner.update(|world| {
            player_kind::add_resource_in(world, self.player, 2, income);
            if area_due {
                let price = PreparedCost::in_world(world, self.technology, 3).resource(2, 1.0);
                assert_eq!(price, 12);
                player_kind::take_resource_in(world, self.player, 2, price);
            }
        });

        let fire = ContagionFunctor {
            fields: EeContagionFunctorFields { mKind: EE_CALAMITY_FUNCTOR_FIRE, mUpdates: 1, ..Default::default() },
            effects: [shared.graphic_effects.get(0), 0, 0],
        };
        if n.is_multiple_of(8) {
            for unit in self.passengers {
                fire.infect(owner, unit, Cast::default());
            }
        } else if n % 8 == 1 {
            for unit in self.passengers.into_iter().rev() {
                fire.cure(owner, unit);
            }
        }
        ee_sim::app::active::flush_world(owner);
        tick.finish(start + 9);
        self.time_of_day = weather.daylight.unwrap_or(self.time_of_day);
        self.yaw = weather.yaw;
        if let Some(time) = weather.environment_ms {
            self.next_environment = time + 7000;
        }

        let queued = self.store.update(World::take_outputs);
        let records = if connected {
            assert!(queued.is_none());
            std::mem::take(&mut *self.delivered.lock().unwrap())
        } else {
            assert!(self.delivered.lock().unwrap().is_empty());
            queued.unwrap_or_default()
        };
        // Normalize only arena addresses. Keep event order and saved IDs exact.
        let events = records
            .into_iter()
            .map(|output| match output {
                Output::Effect { request, reserved: Some(handle) } => {
                    assert_eq!(request.graphic_effect, shared.graphic_effects.get(0) as u64);
                    let EffectPlace::Unit { unit, .. } = request.place else { panic!("unexpected effect placement") };
                    Event::Ignite(self.passengers.iter().position(|&h| h == unit).unwrap(), handle)
                }
                Output::FinishFire(handle) => Event::Finish(handle),
                other => panic!("unexpected output {other:?}"),
            })
            .collect();
        self.store.inspect(|world| Frame {
            clock: shared.clock.saved(),
            civ,
            weather,
            heal_ms: world.player_by_handle(self.player).unwrap().saved.mHealTimer,
            resources_due,
            area_due,
            shift_due,
            seed: shared.random.seed(),
            stock: world.player_by_handle(self.player).unwrap().saved.mResourceCaps[2],
            passengers: self.passengers.map(|handle| {
                let u = world.units().get_by_handle(handle).unwrap();
                (u.unit.mHitPoints, u.complex.mIsDeletable, u.complex.mFireEffect.mValue)
            }),
            events,
            order: active_list_in(world, StepList::Update),
            holders: self.ambient.map(|handle| world.unit_holders(world.unit_id_of_handle(handle).unwrap()).unwrap()),
            timers: self.ambient.map(|handle| world.units().get_by_handle(handle).unwrap().complex.mRottingAwayTime),
        })
    }

    fn checkpoint(&self, frame: &Frame) -> Archive {
        let mut archive = Archive { seed: frame.seed, words: VecDeque::new() };
        assert_eq!(physics_save::save(&mut archive, &frame.clock), 0);
        // Fixture-specific payload. The production clock codec above omits
        // shift polling debt, so checkpoint at a complete polling interval.
        assert_eq!(frame.clock.mShiftModeClock, 0.);
        assert_eq!(frame.order.len(), self.ambient.len());
        for &id in &frame.order {
            archive.write_ulong(id);
        }
        for timer in frame.timers {
            archive.write_long(timer);
        }
        archive.write_float(self.time_of_day);
        archive.write_float(self.yaw);
        archive.write_ulong(self.next_environment);
        archive.write_float(frame.heal_ms);
        archive.write_long(frame.stock);
        archive.write_ulong(self.effects.last_handle());
        for (hp, deletable, handle) in frame.passengers {
            archive.write_long(hp);
            archive.write_bool(deletable);
            archive.write_ulong(handle);
        }
        archive
    }

    fn restore(mut archive: Archive) -> Self {
        let mut driver = Self::new(1);
        let mut clock = EeUnitsPhysicsSaved::default();
        assert_eq!(physics_save::load(&mut archive, &mut clock, 0, 285), 0);
        driver.store.shared().clock.update(|s| *s = clock);
        driver.store.shared().random.set_seed(archive.seed);
        // Both ambient units are active at this checkpoint. Transfer
        // their registration references before restoring the saved order.
        update_active_units(&driver.store);
        driver.store.update(|world| {
            let mut ids = [0; 2];
            for id in &mut ids {
                archive.read_ulong(id);
            }
            active_set_list_in(world, StepList::Update, &ids);
            for handle in driver.ambient {
                archive.read_long(&mut world.units_mut().get_by_handle_mut(handle).unwrap().complex.mRottingAwayTime);
            }
        });
        archive.read_float(&mut driver.time_of_day);
        archive.read_float(&mut driver.yaw);
        archive.read_ulong(&mut driver.next_environment);
        let mut last = 0;
        driver.store.update(|world| {
            let saved = &mut world.player_by_handle_mut(driver.player).unwrap().saved;
            archive.read_float(&mut saved.mHealTimer);
            archive.read_long(&mut saved.mResourceCaps[2]);
            archive.read_ulong(&mut last);
            for passenger in driver.passengers {
                let u = world.units_mut().get_by_handle_mut(passenger).unwrap();
                archive.read_long(&mut u.unit.mHitPoints);
                archive.read_bool(&mut u.complex.mIsDeletable);
                archive.read_ulong(&mut u.complex.mFireEffect.mValue);
            }
        });
        driver.effects.set_last_handle(last);
        assert!(archive.words.is_empty());
        driver
    }
}

/// In-memory primitive stream for the production physics codec.
struct Archive {
    words: VecDeque<u32>,
    seed: u32,
}

impl PhysicsSave for Archive {
    fn save_rts(&mut self) -> i32 {
        self.write_ulong(self.seed)
    }
    fn load_rts(&mut self) -> i32 {
        self.seed = self.words.pop_front().unwrap();
        0
    }
}

impl SaveIo for Archive {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use Primitive::*;
        match field {
            WriteU32(value) => self.words.push_back(value),
            WriteI32(value) => self.words.push_back(value as u32),
            WriteF32(value) => self.words.push_back(value.to_bits()),
            WriteBool(value) => self.words.push_back(value.into()),
            ReadU32(value) => *value = self.words.pop_front().unwrap(),
            ReadI32(value) => *value = self.words.pop_front().unwrap() as i32,
            ReadF32(value) => *value = f32::from_bits(self.words.pop_front().unwrap()),
            ReadBool(value) => *value = self.words.pop_front().unwrap() != 0,
            ReadU16(_) | WriteU16(_) => unreachable!(),
        }
        0
    }
}

#[test]
fn standalone_and_connected_ticks_match_through_a_mid_fire_reload() {
    let mut connected = Driver::new(123);
    let mut standalone = Driver::new(123);
    let mut unrelated = Driver::new(456);
    let draws = RandomStream::default();
    draws.set_seed(123);
    let mut yaw = 0.;
    let mut stock = 0;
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
        let (angle, wind) = actual.clock.advance_wind(yaw, &draws);
        assert_eq!((actual.weather.yaw, actual.weather.wind), (angle, wind));
        yaw = angle;
        stock += draws.generate_int(10, 20) - if actual.area_due { 12 } else { 0 };
        assert_eq!(actual.stock, stock);
        assert_eq!(actual.seed, draws.seed());
        if n == 24 {
            assert_eq!(actual.events, [Event::Ignite(0, EffectHandle(5)), Event::Ignite(1, EffectHandle(6))]);
            standalone = Driver::restore(standalone.checkpoint(&actual));
        } else if n == 25 {
            assert_eq!(actual.events, [Event::Finish(EffectHandle(6)), Event::Finish(EffectHandle(5))]);
        }
    }
    assert!(PhysicsTick::begin(&standalone.store.shared(), 99_000).is_none());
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
    shared.recording.attach(BufWriter::new(file), &[]).unwrap();
    shared.recording.only(&[tag]);
    let frame = restored.step(false);
    shared.recording.flush().unwrap();
    drop(shared);
    drop(restored);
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
    use ee_sim::ai::next_game::schedule::Tick;

    let mut world = World::new();
    let slot = PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    assert!(Tick::begin_in(&world, 10_000, false, &7).is_none());

    // A restored computer can already have micro work before the published
    // roster gets rebuilt. With no VM, its scan finishes in a single edit.
    let mut restored = World::new();
    let mut seat = Box::new(Player::new_computer());
    seat.rts.mPlayerID = 1;
    restored.set_player(slot, seat);
    let tick = Tick::begin_in(&restored, 10_000, true, &7).expect("unscheduled computer");
    assert!(tick.trace_line().is_none());
    let mut run = tick.start(None);
    assert!(Tick::begin_in(&world, 11_000, false, &8).is_none());
    assert!(!run.advance_in(&mut restored));
    assert!(Tick::begin_in(&restored, 11_000, false, &8).is_some());
}

#[test]
fn empty_and_missing_slots_commit_one_tick_without_an_extra_unit_phase() {
    use ee_sim::units::player_tick::PlayerTick;
    use std::sync::atomic::Ordering;

    let store = WorldStore::new(World::new());
    let shared = store.shared();
    let tick = PlayerTick { game_time: 0, elapsed: 0.0, tick_ms: 16 };
    for (expected_ticks, ids) in [(1, &[][..]), (2, &AMBIENT[..])] {
        store.update(|world| active_set_list_in(world, StepList::Update, ids));
        shared.stepping_unit.store(42, Ordering::Relaxed);
        let mut updates = tick.update_units(None, 16);
        let mut phases = 0;
        while let Some(phase) = updates.run(&store) {
            store.update(|world| phase.prepare(world));
            phases += 1;
        }
        updates.finish().unwrap();
        assert_eq!(phases, ids.len().max(1));
        assert_eq!(store.inspect(World::tick_count), expected_ticks);
        assert_eq!(shared.stepping_unit.load(Ordering::Relaxed), 0);
    }
}
