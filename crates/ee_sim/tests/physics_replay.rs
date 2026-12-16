//! Replay a small, fixed scenario through the same tick phases as ee_game.
//! The connected driver consumes batches immediately. The standalone driver
//! drains the World at tick boundaries, without a game, renderer or device.
use ee_sim::ids::{ClassId, PlayerId, TechNodeId};
use ee_sim::tech::calamity_class::EE_CALAMITY_FUNCTOR_FIRE;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::tech::pricing::PreparedCost;
use ee_sim::units::physics_save::{self, EeUnitsPhysicsSaved, PhysicsSave};
use ee_sim::units::physics_tick::{CivNotice, CivTimer, PhysicsTick};
use ee_sim::units::save_prim::{Primitive, SaveIo};
use ee_sim::units::{kinds::EE_OBJECT_COMPLEX_UNIT, player_kind};
use ee_sim::world::effect_store::EffectStore;
use ee_sim::world::effects::{EffectHandle, EffectPlace};
use ee_sim::world::game_hooks::{Access, GameWorld, OutputBatch, OutputSink, WorldStore};
use ee_sim::world::graphic_effects::EffectRow;
use ee_sim::world::outputs::Output;
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;
use std::collections::VecDeque;
use std::sync::{atomic::AtomicBool, Mutex};

const TICKS: u32 = 66;

struct Driver {
    store: WorldStore,
    teams: AtomicBool,
    delivered: Mutex<Vec<Output>>,
    player: u64,
    passengers: [u64; 2],
    technology: TechNodeId,
    effects: EffectStore,
}

impl GameWorld for Driver {
    fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
        Access::Connected { store: &self.store, has_teams: &self.teams, sink: self }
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
    resources_due: bool,
    area_due: bool,
    shift_due: bool,
    seed: u32,
    stock: i32,
    passengers: [(i32, bool, u32); 2],
    events: Vec<Event>,
}

impl Driver {
    fn new(seed: u32) -> Self {
        let mut world = World::new();
        let slot = PlayerId::new(1).unwrap();
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = 1;
        pl.lists = Some(Box::default());
        pl.group_lists = Some(Default::default());
        let player = pl.as_handle();
        world.set_player(slot, pl);
        let tree = world.tech_mut().new_tree();
        let technology = world.tech_mut().new_node(false);
        let data = world.tech_mut().new_data();
        world.tech_mut().fields_mut(technology).mTree = Some(tree);
        world.tech_mut().fields_mut(technology).mData = Some(data);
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
            s.mResourceTimerPending = true;
        });
        shared.clock.publish();
        Self {
            store: WorldStore::new(world),
            teams: AtomicBool::default(),
            delivered: Mutex::default(),
            player,
            passengers,
            technology,
            effects,
        }
    }

    fn step(&self, connected: bool) -> Frame {
        let owner: &dyn GameWorld = if connected { self } else { &self.store };
        let shared = self.store.shared();
        let n = shared.clock.saved().mNumTicksDone + 1;
        let start = n * 1000;
        let tick = PhysicsTick::begin(owner, start).unwrap();
        let civ = tick.civilization(true, true, true);
        let resources_due = tick.resource_timer_due(264);
        let area_due = tick.advance_paths();
        let shift_due = tick.shift_check_due();
        let income = shared.random.generate_int(10, 20);
        player_kind::add_resource(owner, self.player, 2, income);
        if area_due {
            let price = owner.inspect(|w| PreparedCost::in_world(w, self.technology, 3).resource(2, 1.0));
            assert_eq!(price, 12);
            player_kind::take_resource(owner, self.player, 2, price);
        }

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
        tick.finish(start + 9);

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
        })
    }

    fn checkpoint(&self, frame: &Frame) -> Archive {
        let mut archive = Archive { seed: frame.seed, words: VecDeque::new() };
        assert_eq!(physics_save::save(&mut archive, &frame.clock), 0);
        // Fixture-specific payload. The production clock codec above omits
        // shift polling debt, so checkpoint at a complete polling interval.
        assert_eq!(frame.clock.mShiftModeClock, 0.);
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
        let mut last = 0;
        driver.store.update(|world| {
            archive.read_long(&mut world.player_by_handle_mut(driver.player).unwrap().saved.mResourceCaps[2]);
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
    let connected = Driver::new(123);
    let mut standalone = Driver::new(123);
    let unrelated = Driver::new(456);
    let mut stock = 0;
    for n in 1..=TICKS {
        let expected = connected.step(true);
        let other = unrelated.step(false);
        assert_ne!(expected.seed, other.seed);
        let actual = standalone.step(false);
        assert_eq!(actual, expected, "tick {n}");
        assert_eq!(actual.clock.mNumTicksDone, n);
        assert_eq!(actual.area_due, n.is_multiple_of(2));
        assert_eq!(actual.shift_due, n.is_multiple_of(4));
        assert_eq!(actual.resources_due, n == 26);
        let notice = match n {
            3 | 33 => Some(CivNotice::Warning),
            63 => Some(CivNotice::Expired),
            _ => None,
        };
        assert_eq!(actual.civ.notice, notice);
        assert!((10..=20).contains(&(actual.stock - stock + if actual.area_due { 12 } else { 0 })));
        stock = actual.stock;
        if n == 24 {
            assert_eq!(actual.events, [Event::Ignite(0, EffectHandle(5)), Event::Ignite(1, EffectHandle(6))]);
            standalone = Driver::restore(standalone.checkpoint(&actual));
        } else if n == 25 {
            assert_eq!(actual.events, [Event::Finish(EffectHandle(6)), Event::Finish(EffectHandle(5))]);
        }
    }
    assert!(PhysicsTick::begin(&standalone.store, 99_000).is_none());
}
