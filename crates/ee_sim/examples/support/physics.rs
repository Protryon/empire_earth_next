//! Replay a small, fixed scenario through the same tick phases as ee_game.
//! The connected driver consumes batches immediately. The standalone driver
//! drains the World at tick boundaries, without a game, renderer or device.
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
use ee_sim::units::physics_tick::{CivTimer, PhysicsTick, Weather};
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

pub(super) const TICKS: u32 = 66;
pub(super) const AMBIENT: [u32; 2] = [0x0100_0065, 0x0100_0066];
pub(super) const DECAY_MS: [i32; 2] = [40_000, 75_000];

pub(super) struct Driver {
    pub(super) store: WorldStore,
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
pub(super) enum Event {
    Ignite(usize, EffectHandle),
    Finish(EffectHandle),
}

#[derive(Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) clock: EeUnitsPhysicsSaved,
    pub(super) civ: CivTimer,
    pub(super) weather: Weather,
    pub(super) time_of_day: f32,
    pub(super) next_environment: u32,
    pub(super) last_effect: u32,
    pub(super) heal_ms: f32,
    pub(super) resources_due: bool,
    pub(super) area_due: bool,
    pub(super) shift_due: bool,
    pub(super) seed: u32,
    pub(super) stock: i32,
    pub(super) passengers: [(i32, bool, u32); 2],
    pub(super) events: Vec<Event>,
    pub(super) order: Vec<u32>,
    pub(super) timers: [i32; 2],
    pub(super) holders: [u32; 2],
}

impl Driver {
    pub(super) fn new(seed: u32) -> Self {
        Self::with_ticks(seed, TICKS)
    }

    pub(super) fn with_ticks(seed: u32, ticks: u32) -> Self {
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
            // Keep one timer active throughout long runs. The other reaches
            // zero while the fixture is still adding and removing effects.
            unit.complex.mRottingAwayTime =
                if i == 1 { DECAY_MS[i].max(i32::try_from(ticks * 1000).unwrap()) } else { DECAY_MS[i] };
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
            s.mTicksToProcess = ticks;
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

    pub(super) fn step(&mut self, connected: bool) -> Frame {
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
            time_of_day: self.time_of_day,
            next_environment: self.next_environment,
            last_effect: self.effects.last_handle(),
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

    pub(super) fn checkpoint(&self, frame: &Frame) -> Archive {
        assert_eq!(self.store.shared().clock.saved().mNumTicksDone, frame.clock.mNumTicksDone);
        let mut archive = Archive::clock(frame);
        assert_eq!(frame.order.len(), self.ambient.len());
        for &id in &frame.order {
            archive.write_ulong(id);
        }
        for timer in frame.timers {
            archive.write_long(timer);
        }
        archive.write_float(frame.time_of_day);
        archive.write_float(frame.weather.yaw);
        archive.write_ulong(frame.next_environment);
        archive.write_float(frame.heal_ms);
        archive.write_long(frame.stock);
        archive.write_ulong(frame.last_effect);
        for (hp, deletable, handle) in frame.passengers {
            archive.write_long(hp);
            archive.write_bool(deletable);
            archive.write_ulong(handle);
        }
        archive
    }

    pub(super) fn restore(mut archive: Archive) -> Self {
        let mut driver = Self::new(1);
        let mut clock = EeUnitsPhysicsSaved::default();
        assert_eq!(physics_save::load(&mut archive, &mut clock, 0, 285), 0);
        archive.read_float(&mut clock.mShiftModeClock);
        archive.read_long(&mut clock.mTickRandom);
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
pub(super) struct Archive {
    pub(super) words: VecDeque<u32>,
    seed: u32,
}

impl Archive {
    pub(super) fn clock(frame: &Frame) -> Self {
        let mut archive = Self { seed: frame.seed, words: VecDeque::new() };
        assert_eq!(physics_save::save(&mut archive, &frame.clock), 0);
        // Fixture extension only. The game's codec omits shift polling debt
        // and the current tick's draw. Allow checkpoints between polls.
        archive.write_float(frame.clock.mShiftModeClock);
        archive.write_long(frame.clock.mTickRandom);
        archive
    }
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
