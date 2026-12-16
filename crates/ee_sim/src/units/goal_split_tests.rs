use super::*;
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, the first ints), its answer from `answers` (0 by default).
#[derive(Default)]
struct Mock {
    log: Vec<(GoalOp, u64, u64, [i64; 4])>,
    answers: BTreeMap<(GoalOp, u64), i64>,
    reads: BTreeMap<(u64, u8), i64>,
    positions: BTreeMap<u64, [f32; 3]>,
    deposits: Vec<(u64, u64)>,
    float_answer: f32,
    load: Option<Deposit>,
    rate: GatherTime,
}

impl Mock {
    fn answer(mut self, op: GoalOp, a: u64, value: i64) -> Self {
        self.answers.insert((op, a), value);
        self
    }
    fn with_read(mut self, unit: u64, what: UnitRead, value: i64) -> Self {
        self.reads.insert((unit, what as u8), value);
        self
    }
    fn ops(&self) -> Vec<GoalOp> {
        self.log.iter().map(|e| e.0).collect()
    }
}

impl GoalSplitHost for Mock {
    fn research_building(&mut self, worker: u64, building: u64) -> u64 {
        assert!(self.log.is_empty());
        assert_eq!((worker, building), (2, 9));
        60
    }
    fn needs_energy_wall(&mut self, player: u64, building: u64) -> bool {
        assert_eq!(self.ops(), [GoalOp::CheckButtons, GoalOp::SetBuilt]);
        assert_eq!((player, building), (60, 9));
        true
    }
    fn raw(&mut self, op: GoalOp, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> i64 {
        self.log.push((op, a, b, [io.i[0], io.i[1], io.i[2], io.i[3]]));
        match op {
            GoalOp::SoundParameters => {
                io.f[0] = self.float_answer;
            }
            GoalOp::FindRendezvous => {
                assert_eq!(io.list, [31, 11, 31]);
                io.i[2] += 10;
            }
            GoalOp::TransportUnloadTiles => {
                io.i[2] = (io.i[2] as i32 + 10) as i64;
            }
            GoalOp::CalamityClassOf => {
                io.i[1..6].copy_from_slice(&[2, 75, 12, 1, 25]);
            }
            _ => {}
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
    fn read(&mut self, unit: u64, what: UnitRead) -> i64 {
        *self.reads.get(&(unit, what as u8)).unwrap_or(&0)
    }
    fn contact_positions(&mut self, target: u64, unit: u64) -> [[f32; 3]; 2] {
        [self.positions[&target], self.positions[&unit]]
    }
    fn deposit_load(&mut self, unit: u64, container: u64) {
        self.deposits.push((unit, container));
    }
    fn deposit(&mut self, unit: u64, container: u64) -> Option<Deposit> {
        assert_eq!((unit, container), (2, 9));
        self.load
    }
    fn gather_time(&mut self, unit: u64, resource: u64) -> i32 {
        assert_eq!((unit, resource), (2, 9));
        self.rate.work_ticks()
    }
}

fn io_ints(ints: &[i64]) -> EeUnitsGoalIo {
    let mut io = EeUnitsGoalIo::default();
    io.i[..ints.len()].copy_from_slice(ints);
    io
}

#[test]
fn a_plain_operation_is_not_split() {
    let mut h = Mock::default();
    assert_eq!(split(&mut h, GoalOp::DropPath, 1, 0, &mut EeUnitsGoalIo::default()), None);
    assert!(h.log.is_empty());
}

#[test]
fn start_action_changes_the_action_unless_asked_not_to() {
    let mut h = Mock::default();
    split(&mut h, GoalOp::StartAction, 5, 0, &mut io_ints(&[6000, 0]));
    assert_eq!(h.ops(), [GoalOp::BeginAction, GoalOp::ActionChanged]);
    assert_eq!(h.log[0].3[0], 6000);
    let mut h = Mock::default();
    split(&mut h, GoalOp::StartAction, 5, 0, &mut io_ints(&[6000, 1]));
    assert_eq!(h.ops(), [GoalOp::BeginAction]);
}

#[test]
fn tell_group_only_with_a_group() {
    let mut h = Mock::default();
    split(&mut h, GoalOp::TellGroup, 3, 0, &mut EeUnitsGoalIo::default());
    assert!(h.log.is_empty());
    let mut h = Mock::default().with_read(3, UnitRead::ActiveGroup, 77);
    split(&mut h, GoalOp::TellGroup, 3, 0, &mut EeUnitsGoalIo::default());
    assert_eq!(h.ops(), [GoalOp::NotifyGroup]);
}

#[test]
fn goal_diagnostics_are_local_to_the_call() {
    let first = EeUnitsGoalHost::default();
    let second = EeUnitsGoalHost::default();
    first.append("debug");
    second.append("other");
    first.append(" line");
    assert_eq!(first.context.dump.into_inner(), "debug line");
    assert_eq!(second.context.dump.into_inner(), "other");
}

#[test]
fn the_calamity_class_of_a_technology() {
    let mut h = Mock::default();
    let mut io = io_ints(&[12]);
    assert_eq!(split(&mut h, GoalOp::CalamityClass, 4, 0, &mut io), Some(0));
    assert_eq!(h.ops(), [GoalOp::PlayerTech]);
    let mut h = Mock::default().answer(GoalOp::PlayerTech, 4, 40).answer(GoalOp::NodeCalamity, 40, 23).answer(
        GoalOp::CalamityClassOf,
        0,
        230,
    );
    assert_eq!(split(&mut h, GoalOp::CalamityClass, 4, 0, &mut io), Some(230));
    assert_eq!(&io.i[..6], &[23, 2, 75, 12, 1, 25]);
    assert_eq!(h.log.len(), 3);
    assert_eq!(h.log[2].3[0], 23);
}

#[test]
fn contact_range_hands_the_squared_distance() {
    let mut h = Mock::default();
    h.positions.insert(1, [1.0, 2.0, 3.0]);
    h.positions.insert(2, [4.0, 6.0, 3.0]);
    struct Spy(Mock, f32);
    impl GoalSplitHost for Spy {
        fn raw(&mut self, op: GoalOp, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> i64 {
            self.1 = io.f[0];
            self.0.raw(op, a, b, io)
        }
        fn read(&mut self, unit: u64, what: UnitRead) -> i64 {
            self.0.read(unit, what)
        }
        fn contact_positions(&mut self, target: u64, unit: u64) -> [[f32; 3]; 2] {
            assert_eq!((target, unit), (2, 1));
            self.0.contact_positions(target, unit)
        }
        fn deposit_load(&mut self, unit: u64, container: u64) {
            self.0.deposit_load(unit, container)
        }
        fn deposit(&mut self, unit: u64, container: u64) -> Option<Deposit> {
            self.0.deposit(unit, container)
        }
        fn gather_time(&mut self, unit: u64, resource: u64) -> i32 {
            self.0.gather_time(unit, resource)
        }
    }
    let mut s = Spy(h, 0.0);
    split(&mut s, GoalOp::ContactRange, 1, 2, &mut EeUnitsGoalIo::default());
    assert_eq!(s.1, 25.0);
    assert_eq!(s.0.ops(), [GoalOp::InContactRange]);
}

#[test]
fn the_unload_tiles_go_through_the_buffer() {
    let mut h = Mock::default().answer(GoalOp::IsTransport, 2, 1);
    let mut io = io_ints(&[1, 2, 3, 4, 5, 6, 7, 8]);
    split(&mut h, GoalOp::FindUnloadTiles, 2, 0, &mut io);
    assert_eq!(io.i, [1, 2, 13, 4, 5, 6, 7, 8]);

    let mut h = Mock::default();
    split(&mut h, GoalOp::FindUnloadTiles, 2, 0, &mut io);
    assert_eq!(h.ops(), [GoalOp::IsTransport, GoalOp::AirplaneUnloadTiles]);
    let mut io = EeUnitsGoalIo { list: vec![31, 11, 31], ..Default::default() };
    let mut h = Mock::default();
    split(&mut h, GoalOp::Rendezvous, 2, 0, &mut io);
    assert_eq!(io.i[2], 10);
    assert_eq!(h.ops(), [GoalOp::FindRendezvous]);
    // the transport base's rendezvous: the unit's own tile twice
    let mut h = Mock::default().with_read(2, UnitRead::TileX, 11).with_read(2, UnitRead::TileY, 12);
    let mut io = io_ints(&[0, 0, 0, 0, 1]);
    split(&mut h, GoalOp::Rendezvous, 2, 0, &mut io);
    assert_eq!(&io.i[..4], &[11, 12, 11, 12]);
    assert!(h.log.is_empty());
}

#[test]
fn sounds_play_with_the_units_parameters() {
    let mut h = Mock::default().answer(GoalOp::SoundGet, 0, 33);
    split(&mut h, GoalOp::UnloadSound, 2, 0, &mut io_ints(&[0]));
    assert_eq!(h.log[0].3[0], 0x184);
    assert_eq!(h.ops(), [GoalOp::SoundGet, GoalOp::SoundParameters, GoalOp::SoundPlay]);
    let mut h = Mock::default().answer(GoalOp::SpaceUnloadSound, 0, 498);
    split(&mut h, GoalOp::UnloadSound, 2, 0, &mut io_ints(&[1]));
    assert_eq!(h.ops(), [GoalOp::SpaceUnloadSound, GoalOp::SoundGet]);
    assert_eq!(h.log[1].3[0], 498);
}

#[test]
fn a_deposit_needs_a_load_the_container_takes() {
    let mut world = crate::World::new();
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.unit.mResourceType = 3;
    let (id, source) = world.units_mut().insert(carrier, false);
    let (dest, container) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for (amount, kind, allowed) in [(0, 1, false), (-1, 3, false), (5, 4, false), (5, 1, true), (5, 3, true)] {
        world.units_mut().get_mut(id).unwrap().unit.mResourceAmount = amount;
        world.units_mut().get_mut(dest).unwrap().unit.mResourceType = kind;
        let mut h = Mock { load: Deposit::read(&world, source, container), ..Default::default() };
        split(&mut h, GoalOp::Deposit, 2, 9, &mut EeUnitsGoalIo::default());
        if allowed {
            assert_eq!(h.deposits, [(2, 9)])
        } else {
            assert!(h.deposits.is_empty())
        }
    }
    assert!(Deposit::read(&world, source, 0).is_none());
}

#[test]
fn completing_a_building() {
    let mut h = Mock::default().answer(GoalOp::CurrentPlayer, 0, 60).answer(GoalOp::CreationSound, 9, 5);
    split(&mut h, GoalOp::CompleteBuilding, 2, 9, &mut io_ints(&[1]));
    assert_eq!(
        h.ops(),
        [
            GoalOp::CheckButtons,
            GoalOp::SetBuilt,
            GoalOp::SpaceWall,
            GoalOp::CurrentPlayer,
            GoalOp::CreationSound,
            GoalOp::PlaySample,
            GoalOp::RefreshGroup
        ]
    );
    assert_eq!(h.log[0].1, 60);
    assert_eq!(h.log[0].3[0], 1);
}

#[test]
fn the_parts_loops() {
    let mut h = Mock::default().answer(GoalOp::NextPart, 2, 3).answer(GoalOp::NextPart, 3, 4);
    split(&mut h, GoalOp::FillParts, 2, 0, &mut EeUnitsGoalIo::default());
    let filled: Vec<u64> = h.log.iter().filter(|e| e.0 == GoalOp::FullHitPoints).map(|e| e.1).collect();
    assert_eq!(filled, [3, 4]);
    let mut h =
        Mock::default().answer(GoalOp::NextPart, 2, 3).answer(GoalOp::UnitPlayer, 2, 1).answer(GoalOp::SoundGet, 0, 8);
    split(&mut h, GoalOp::FoundationStarted, 2, 9, &mut io_ints(&[1]));
    assert_eq!(
        h.ops(),
        [
            GoalOp::UnitPlayer,
            GoalOp::CurrentPlayer,
            GoalOp::WonderChat,
            GoalOp::SoundGet,
            GoalOp::SoundPlayPlain,
            GoalOp::LoadClassMedia,
            GoalOp::LoadMedia,
            GoalOp::PostUnloadClass,
            GoalOp::NextPart,
            GoalOp::SetHitPoints,
            GoalOp::LoadClassMedia,
            GoalOp::LoadMedia,
            GoalOp::PostUnloadClass,
            GoalOp::PartFinished,
            GoalOp::NextPart,
            GoalOp::PartFinished
        ]
    );
    assert_eq!((h.log[10].1, h.log[10].2), (3, 3));
}

#[test]
fn cancelling_a_foundation_refunds_five_resources() {
    let mut h = Mock::default().answer(GoalOp::ScaledCost, 9, 25);
    split(&mut h, GoalOp::CancelFoundation, 2, 9, &mut io_ints(&[40]));
    assert_eq!(h.log.len(), 11);
    assert_eq!(h.log[1], (GoalOp::ScaledCost, 9, 40, [2, 0, 0, 0]));
    assert_eq!(h.log[10], (GoalOp::AddResource, 9, 0, [6, 25, 0, 0]));
}

#[test]
fn the_hunt_and_the_gathering() {
    let mut h = Mock::default().with_read(9, UnitRead::HitPoints, 10);
    assert_eq!(split(&mut h, GoalOp::Hunt, 2, 9, &mut io_ints(&[1])), Some(0));
    let mut h = h.answer(GoalOp::FindAction, 2, 1);
    assert_eq!(split(&mut h, GoalOp::Hunt, 2, 9, &mut io_ints(&[1])), Some(1));
    assert_eq!(&h.ops()[1..], [GoalOp::FindAction, GoalOp::SetAttackGoal, GoalOp::BeginAction, GoalOp::ActionChanged]);
    let mut h = Mock::default();
    split(&mut h, GoalOp::TakeOne, 9, 2, &mut EeUnitsGoalIo::default());
    assert_eq!(h.log, [(GoalOp::DepleteOne, 9, 0, [0; 4]), (GoalOp::CreditGatherer, 2, 9, [0; 4])]);
    // the work timer: the variant's factor for all but stone
    let mut h = Mock { rate: GatherTime { ticks: 3, work_factor: Some(1.5) }, ..Default::default() };
    split(&mut h, GoalOp::WorkTimer, 2, 9, &mut EeUnitsGoalIo::default());
    assert_eq!(h.log, [(GoalOp::SetWorkTimer, 2, 0, [4, 0, 0, 0])]);
    h.log.clear();
    h.rate.work_factor = None;
    split(&mut h, GoalOp::WorkTimer, 2, 9, &mut EeUnitsGoalIo::default());
    assert_eq!(h.log, [(GoalOp::SetWorkTimer, 2, 0, [3, 0, 0, 0])]);
}

#[test]
fn gather_timing_uses_the_work_factor_from_the_same_world_as_the_unit() {
    use crate::world::{Unit, UnitClassUpgrade};
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};

    fn fixture(factor: f32) -> (crate::World, u64, u64) {
        let mut world = crate::World::new();
        let mut data = SimulationData::default();
        data.variants.push(EeDataGameVariantFields { mWorkTimeFactor: factor, ..Default::default() });
        world.install_data(std::sync::Arc::new(data));
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mGatherTimes[0] = 8;
        let mut worker = Box::new(Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        let (_, unit) = world.units_mut().insert(worker, true);
        let mut wood = Box::new(Unit::new(false));
        wood.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        wood.unit.mResourceType = 3;
        let (_, resource) = world.units_mut().insert(wood, false);
        (world, unit, resource)
    }

    let (a, worker_a, wood_a) = fixture(1.5);
    let (b, worker_b, wood_b) = fixture(0.5);
    let first = GatherTime::read(&a, worker_a, wood_a);
    assert_eq!(GatherTime::read(&b, worker_b, wood_b).work_ticks(), 4);
    assert_eq!(first.work_ticks(), 12);
}

#[test]
fn a_resource_without_a_rate_still_controls_variant_scaling() {
    let mut world = crate::World::new();
    let mut resource = Box::new(crate::world::Unit::new(false));
    resource.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    resource.unit.mResourceType = RESOURCE_STONE as u32;
    let (id, handle) = world.units_mut().insert(resource, false);
    let stone = GatherTime::read(&world, 0, handle);
    assert_eq!(stone.work_factor, None);
    assert_eq!(stone.work_ticks(), 0);
    assert_eq!(stone.ticks, 0);
    world.units_mut().get_mut(id).unwrap().unit.mResourceType = u32::MAX;
    let unknown = GatherTime::read(&world, 0, handle);
    assert!(unknown.work_factor.is_some());
    assert_eq!(unknown.ticks, 0);
}
