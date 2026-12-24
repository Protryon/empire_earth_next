use super::*;
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::{CalamityClassHandle, GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Trace {
    ActionChanged,
    AddBuildTarget,
    AddPatrolGroup,
    CActionChanged,
    CStartAction,
    ClearReload,
    Complex,
    CreateAt,
    CreateBuilding,
    CurrentPlayerId,
    DeleteGoal,
    FindFreeFarm,
    FullPower,
    GoalClone,
    GoalPatrolGroup,
    GroundPoint,
    HasTileNode,
    IsEpoch,
    LoadValid,
    MaxVelocity,
    NewLoad,
    NodeBundeswehr,
    NodeHero,
    NodeKind,
    NodeMakesUnit,
    ObjectId,
    OrderRepair,
    PlaySound,
    PlayerId,
    SetGoal,
    SetShiftQueued,
    StartAction,
    StatsCreationSound,
    TechNode,
    UpgradeCreationSound,
}

/// A recording host: each statement asked (op, a, b, c, d); its answer from `answers` keyed by (op, a, b, c) (0
/// else). Float answers are kept separately.
#[derive(Default)]
struct Mock {
    rings: Vec<i32>,
    farm_limit: Option<usize>,
    created: Option<[[f32; 4]; 4]>,
    log: Vec<(Trace, u64, u64, i64, i64)>,
    answers: BTreeMap<(Trace, u64, u64, i64), i64>,
    floats: BTreeMap<Trace, f32>,
    rust: Vec<&'static str>,
    loads: Vec<(u8, u64, Vec<u64>, bool)>,
}

impl Mock {
    fn record(&mut self, op: Trace, a: u64, b: u64, c: i64, d: i64) -> i64 {
        self.log.push((op, a, b, c, d));
        self.answers.get(&(op, a, b, c)).copied().unwrap_or_default()
    }
    fn answer(mut self, op: Trace, a: u64, b: u64, c: i64, v: i64) -> Self {
        self.answers.insert((op, a, b, c), v);
        self
    }
    fn float(mut self, op: Trace, v: f32) -> Self {
        self.floats.insert(op, v);
        self
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn asked(&self, op: Trace) -> Vec<(Trace, u64, u64, i64, i64)> {
        self.log.iter().filter(|e| e.0 == op).copied().collect()
    }
}

impl UhHost for Mock {
    fn technology_calamity(
        &mut self,
        player: Option<PlayerHandle>,
        technology: i32,
        _sim_world: &crate::World,
    ) -> Option<crate::tech::calamity_class::ClassSnapshot> {
        let node = self.record(Trace::TechNode, PlayerHandle::opt_u64(player), 0, i64::from(technology), 0) as u64;
        if node == 0 {
            return None;
        }
        self.rust.push("node_calamity");
        (node == 50).then_some(crate::tech::calamity_class::ClassSnapshot {
            handle: Some(CalamityClassHandle::fixture(51)),
            kind: Some(Calamity::kCalamityPlague),
            cast_by_all: true,
            ..Default::default()
        })
    }
    fn create_on_ground(
        &mut self,
        unit_type: i32,
        player: i32,
        [x, y]: [f32; 2],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.log.push((Trace::GroundPoint, 0, 0, 0, 0));
        self.created = Some(ground_transform([x + 1., y + 2., 7.]));
        UnitHandle::from_u64(self.record(Trace::CreateAt, 0, 0, unit_type.into(), player.into()) as u64)
    }
    fn pg_new_with_point(&mut self, player: PlayerHandle, _: [i32; 2], _sim_world: &mut crate::World) -> PatrolGroupId {
        let player = player.raw_u64();
        self.rust.push("new");
        self.record(Trace::PlayerId, player, 0, 0, 0);
        self.rust.push("add");
        self.record(Trace::AddPatrolGroup, player, 70, 0, 0);
        PatrolGroupId::from_parts(70, 1)
    }
    fn pg_goal_point(
        &mut self,
        player: PlayerHandle,
        goal: Option<GoalId>,
        _: [i32; 2],
        _sim_world: &mut crate::World,
    ) {
        let player = player.raw_u64();
        self.record(Trace::GoalPatrolGroup, 0, GoalId::tag(goal), 0, 0);
        self.record(Trace::PlayerId, player, 0, 0, 0);
        self.rust.push("add");
        let group = self.record(Trace::GoalPatrolGroup, 0, GoalId::tag(goal), 0, 0) as u64;
        self.record(Trace::AddPatrolGroup, player, group, 0, 0);
    }
    fn pg_dereference(&mut self, _group: PatrolGroupId, _sim_world: &mut crate::World) {
        self.rust.push("deref");
    }
    fn new_load(
        &mut self,
        kind: u8,
        carrier: u32,
        passengers: &[u32],
        arg: bool,
        _sim_world: &mut crate::World,
    ) -> GoalId {
        let container = self.record(Trace::Complex, carrier as u64, 0, 0, 0) as u64;
        self.loads.push((kind, container, passengers.iter().copied().map(u64::from).collect(), arg));
        GoalId::tagged(*self.answers.get(&(Trace::NewLoad, container, 0, 0)).unwrap_or(&0) as u64).unwrap()
    }
    fn placed_building(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        unit.filter(|_| self.record(Trace::HasTileNode, 0, UnitHandle::opt_u64(unit), 0, 0) != 0)
    }
}

#[test]
fn orders_run_their_statements_in_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    unit_order_repair(&mut h, 1, 2, sim_world);
    assert_eq!(h.ops(), vec![Trace::OrderRepair, Trace::StartAction, Trace::ActionChanged]);
    assert_eq!(h.log[1].3, 5000);
    let mut h = Mock::default();
    unit_add_build_target(&mut h, 1, 2, sim_world);
    assert_eq!(h.ops(), vec![Trace::AddBuildTarget, Trace::SetShiftQueued]);
    let mut h = Mock::default();
    patrol_new_lone(&mut h, PlayerHandle::fixture(9), 1.0, 2.0, sim_world);
    assert_eq!(h.rust, vec!["new", "add", "deref"]);
    assert_eq!(h.asked(Trace::AddPatrolGroup), vec![(Trace::AddPatrolGroup, 9, 70, 0, 0)]);
}

#[test]
fn farms_lists_and_sorting() {
    let mut h = Mock::default().answer(Trace::Complex, 8, 0, 0, 80).answer(Trace::FindFreeFarm, 0, 80, 0, 81).answer(
        Trace::ObjectId,
        0,
        81,
        0,
        9,
    );
    // the mock finds the same farm forever: stop it after two
    let mut out = Vec::new();
    h.farm_limit = Some(2);
    free_farms(&mut h, 8, &mut out);
    assert_eq!(out, vec![9, 9]);
    assert_eq!(h.rings, [1, 2, 3]);
    free_farms(&mut h, 9, &mut out);
    assert!(out.is_empty());
    assert_eq!(h.rings, [1, 2, 3]);
}

#[test]
fn farm_sort_resolves_every_id_before_reordering_and_preserves_duplicates() {
    let mut world = crate::World::new();
    for (id, x, y) in [(1, 3, 5), (2, 9, 9)] {
        let mut farm = Box::new(crate::world::Unit::new(true));
        farm.rts.mUnitID = id;
        farm.rts.mTileX = x;
        farm.rts.mTileY = y;
        let (_, handle) = world.units_mut().insert(farm, false);
        world.unit_ids.register(id, UnitHandle::from_u64(handle));
    }
    let mut farms = [1, 2, 1, 7];
    sort_farms(&world, &mut farms, 3, 4, true);
    assert_eq!(farms, [1, 2, 1, 7]);
    sort_farms(&world, &mut farms[..3], 3, 4, true);
    assert_eq!(farms, [2, 1, 1, 7]);
    sort_farms(&world, &mut farms[..3], 3, 4, false);
    assert_eq!(farms, [1, 1, 2, 7]);
}

fn key(built: bool, paid: bool, x: i32, y: i32) -> FarmKey {
    FarmKey { built, paid, tile_x: x, tile_y: y }
}

/// The C++ comparators as they were written (EETileDistanceLess's, EEFarmDistanceGreater's).
fn less_cpp(a: &FarmKey, b: &FarmKey) -> bool {
    let d = |k| distance_squared(0, 0, k);
    if a.built {
        if !b.built {
            return true;
        }
        return d(a) < d(b);
    }
    if b.built {
        return false;
    }
    if a.paid {
        if !b.paid {
            return true;
        }
        return d(a) < d(b);
    }
    if b.paid {
        return false;
    }
    d(a) < d(b)
}
fn greater_cpp(a: &FarmKey, b: &FarmKey) -> bool {
    let d = |k| distance_squared(0, 0, k);
    if a.built {
        if b.built {
            d(a) > d(b)
        } else {
            false
        }
    } else if b.built {
        true
    } else if a.paid {
        if b.paid {
            d(a) > d(b)
        } else {
            false
        }
    } else if b.paid {
        true
    } else {
        d(a) > d(b)
    }
}

#[test]
fn the_farm_orders_are_the_comparators() {
    let mut keys = Vec::new();
    for built in [false, true] {
        for paid in [false, true] {
            for (x, y) in [(0, 0), (1, 2), (3, 0), (2, 1)] {
                keys.push(key(built, paid, x, y));
            }
        }
    }
    for a in &keys {
        for b in &keys {
            assert_eq!(farm_order(0, 0, a, b, false), less_cpp(a, b), "{a:?} {b:?}");
            assert_eq!(farm_order(0, 0, a, b, true), greater_cpp(a, b), "{a:?} {b:?}");
        }
    }
    assert_eq!(distance_squared(5, 7, &key(false, false, 2, 3)), 25);
}

#[test]
fn the_garrison_rally_load() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Complex, 6, 0, 0, 66).answer(Trace::NewLoad, 66, 0, 0, 60);
    assert_eq!(garrison_rally_load(&mut h, 6, sim_world), None);
    assert_eq!(*h.ops().last().unwrap(), Trace::DeleteGoal);
    assert_eq!(h.loads, vec![(GOAL_LOAD_GARRISON, 66, vec![], true)]);
    let mut h = Mock::default()
        .answer(Trace::Complex, 6, 0, 0, 66)
        .answer(Trace::NewLoad, 66, 0, 0, 60)
        .answer(Trace::LoadValid, 0, 60, 0, 1)
        .answer(Trace::GoalClone, 0, 60, 0, 61);
    assert_eq!(garrison_rally_load(&mut h, 6, sim_world), Some(GoalId::fixture(61)));
    assert_eq!(h.asked(Trace::CStartAction)[0].3, ACTION_PICKED_UP_LOADABLE_UNITS);
    let mut h = h.float(Trace::MaxVelocity, 1.);
    assert_eq!(garrison_rally_load(&mut h, 6, sim_world), Some(GoalId::fixture(61)));
    assert_eq!(h.asked(Trace::CStartAction)[1].3, ACTION_PREPARE_TO_MOVE);
}

#[test]
fn research_reports_epoch_bits() {
    let mut h = Mock::default().answer(Trace::TechNode, 9, 0, 2, 50).answer(Trace::NodeKind, 0, 50, 0, 3).answer(
        Trace::IsEpoch,
        0,
        0,
        2,
        1,
    );
    assert_eq!(
        research_node(&mut h, PlayerHandle::fixture(9), 2),
        (EE_UNITS_RESEARCH_FOUND | EE_UNITS_RESEARCH_EPOCH, 3)
    );
}

#[test]
fn the_cheats_units() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::CreateAt, 0, 0, 7, 40)
        .answer(Trace::HasTileNode, 0, 40, 0, 1)
        .answer(Trace::UpgradeCreationSound, 0, 0, 7, 41)
        .answer(Trace::CurrentPlayerId, 0, 0, 0, 2);
    hack_create_unit(&mut h, 7, 1.0, 2.0, 2, sim_world);
    let mut expected = ee_base::math::types::GeTransformation::default();
    expected.set_orientation(ee_base::math::transform::RotationOrder::Ypr, std::f32::consts::PI, 0., 0.);
    expected.m[0][3] = 2.;
    expected.m[1][3] = 4.;
    expected.m[2][3] = 7.;
    assert_eq!(h.created, Some(expected.m));
    assert_eq!(
        h.ops(),
        vec![
            Trace::GroundPoint,
            Trace::CreateAt,
            Trace::HasTileNode,
            Trace::ClearReload,
            Trace::FullPower,
            Trace::UpgradeCreationSound,
            Trace::CurrentPlayerId,
            Trace::PlaySound,
        ]
    );
    let mut h = Mock::default().answer(Trace::CurrentPlayerId, 0, 0, 0, 1);
    hack_create_building(&mut h, 7, 3, 4, 2, |_, _sim_world| panic!("unplaced building completed"), sim_world);
    assert_eq!(h.asked(Trace::CreateBuilding), vec![(Trace::CreateBuilding, 7, 2, 3, 4)]);
    assert!(h.asked(Trace::StatsCreationSound).is_empty());
}

#[test]
fn cheat_completes_the_placed_building() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::CreateBuilding, 7, 2, 3, 42).answer(Trace::HasTileNode, 0, 42, 0, 1);
    let mut completed = None;
    hack_create_building(&mut h, 7, 3, 4, 2, |unit, _sim_world| completed = Some(unit), sim_world);
    assert_eq!(completed, Some(UnitHandle::fixture(42)));
}

#[test]
fn calamities_and_ghosts() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::TechNode, 9, 0, 3, 50);
    assert_eq!(calamity_of(&mut h, Some(crate::ids::PlayerHandle::fixture(9)), 4, sim_world), (None, 0, false));
    assert!(h.rust.is_empty());
    assert_eq!(
        calamity_of(&mut h, Some(crate::ids::PlayerHandle::fixture(9)), 3, sim_world),
        (Some(crate::ids::CalamityClassHandle::fixture(51)), 7, true)
    );
    assert_eq!(h.rust, ["node_calamity"]);
}

#[test]
fn ghost_requires_a_live_image_of_this_unit_on_its_current_tile() {
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::map::Map::new(1.0));
    map.rts.mSize = 1;
    map.rts.mU19561C = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    let id = w.register_doppelganger(Default::default());
    map.tile_mut(0, 0).unwrap().add_doppelganger(id);
    w.install_map(map);
    let (key, unit) = w.units_mut().insert_unit(Box::new(crate::world::unit::Unit::new(false)), false);
    let handle = Some(unit);
    assert!(!unit_ghost_seen(&w, handle));
    w.units_mut().get_mut(key).unwrap().rts.mTile = Some(crate::ids::TilePos::new(0, 0));
    assert!(!unit_ghost_seen(&w, handle));
    w.doppelganger_mut(id).unwrap().base.mUnit = crate::units::obj_fields::ImageLink::Live(unit);
    assert!(unit_ghost_seen(&w, handle));
    w.remove_doppelganger(id);
    assert!(!unit_ghost_seen(&w, handle));
}

impl ResearchQueries for Mock {
    fn research_properties(&mut self, player: PlayerHandle, technology: i32) -> Option<ResearchProperties> {
        let node = self.record(Trace::TechNode, player.raw_u64(), 0, i64::from(technology), 0) as u64;
        (node != 0).then(|| ResearchProperties {
            kind: self.record(Trace::NodeKind, 0, node, 0, 0) as i32,
            hero: self.record(Trace::NodeHero, 0, node, 0, 0) != 0,
            bundeswehr: self.record(Trace::NodeBundeswehr, 0, node, 0, 0) != 0,
            makes_unit: self.record(Trace::NodeMakesUnit, 0, node, 0, 0) != 0,
            epoch: self.record(Trace::IsEpoch, 0, 0, i64::from(technology), 0) != 0,
        })
    }
}

impl UnitOrders for Mock {
    fn start_unit_action(&mut self, id: u32, action: OrderAction, _sim_world: &mut crate::World) {
        if let OrderAction::Linked(value) = action {
            self.record(Trace::StartAction, id as u64, 0, value, 0);
            self.record(Trace::ActionChanged, id as u64, 0, 0, 0);
            return;
        }
        let action = action.resolve(|| {
            self.record(Trace::MaxVelocity, id as u64, 0, 0, 0);
            self.floats.get(&Trace::MaxVelocity).copied().unwrap_or_default()
        });
        self.record(Trace::CStartAction, id as u64, 0, action, 0);
        self.record(Trace::CActionChanged, id as u64, 0, 0, 0);
    }
    fn create_building(
        &mut self,
        kind: i32,
        player: i32,
        tile: [i32; 2],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let [x, y] = tile.map(i64::from);
        UnitHandle::from_u64(self.record(Trace::CreateBuilding, kind as u64, player as u64, x, y) as u64)
    }
    fn add_build_target(&mut self, id: u32, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::AddBuildTarget, id as u64, target as u64, 0, 0);
        self.record(Trace::SetShiftQueued, id as u64, 0, 0, 0);
    }
    fn order_repair(&mut self, id: u32, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::OrderRepair, id as u64, target as u64, 0, 0);
    }
    fn set_goal(&mut self, id: u32, goal: GoalId, _sim_world: &mut crate::World) {
        self.record(Trace::SetGoal, id as u64, GoalId::tag(goal), 0, 0);
    }
    fn load_valid(&mut self, goal: GoalId, _sim_world: &crate::World) -> bool {
        self.record(Trace::LoadValid, 0, GoalId::tag(goal), 0, 0) != 0
    }
    fn delete_goal(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
        self.record(Trace::DeleteGoal, 0, GoalId::tag(goal), 0, 0);
    }
    fn goal_clone(&mut self, goal: GoalId, _sim_world: &mut crate::World) -> Option<GoalId> {
        GoalId::tagged(self.record(Trace::GoalClone, 0, GoalId::tag(goal), 0, 0) as u64)
    }
    fn free_farm_ids(&mut self, unit: u32, out: &mut Vec<u32>) {
        let site = self.record(Trace::Complex, unit as u64, 0, 0, 0) as u64;
        if site == 0 {
            return;
        }
        collect_farm_ids(out, |ring| {
            self.rings.push(*ring);
            if let Some(left) = &mut self.farm_limit {
                if *left == 0 {
                    return None;
                }
                *left -= 1;
            }
            *ring += 1;
            let farm = self.record(Trace::FindFreeFarm, 0, site, 0, 0) as u64;
            (farm != 0).then(|| self.record(Trace::ObjectId, 0, farm, 0, 0) as u32)
        });
    }
}

impl PlacementServices for Mock {
    fn finish_placement(&mut self, source: Creation, player: i64, _sim_world: &mut crate::World) {
        let upgrade = match source {
            Creation::Unit { kind, unit } => {
                let handle = UnitHandle::opt_u64(unit);
                if self.record(Trace::HasTileNode, 0, handle, 0, 0) != 0 {
                    self.record(Trace::ClearReload, 0, handle, 0, 0);
                    self.record(Trace::FullPower, 0, handle, 0, 0);
                }
                self.record(Trace::UpgradeCreationSound, 0, 0, i64::from(kind), player) as u64
            }
            Creation::Building(_) => 0,
        };
        if player != i64::from(self.record(Trace::CurrentPlayerId, 0, 0, 0, 0) as u32) {
            return;
        }
        let sound = match source {
            Creation::Unit { .. } => upgrade,
            Creation::Building(unit) => {
                self.record(Trace::StatsCreationSound, 0, UnitHandle::opt_u64(unit), 0, 0) as u64
            }
        };
        if sound != 0 {
            self.record(Trace::PlaySound, 0, sound, 0, 0);
        }
    }
}

#[test]
fn research_uses_the_registered_nodes_own_class() {
    let mut world = crate::World::new();
    use crate::units::player::PlayerQuery;
    assert!(ResearchOptions(1).read(&world, None).is_none());
    let node = world.tech_mut().new_node(false);
    assert!(!ResearchProperties::from_node(&world, node).hero);
    let data = world.tech_mut().new_data();
    world.tech_mut().fields_mut(node).mData = Some(data);
    let fields = &mut world.tech_mut().data_mut(data).unwrap().fields;
    fields.mUnitClass = 7;
    fields.mMakesUnit = true;
    fields.mKind = 4;
    let mut class = crate::world::UnitClass::new();
    class.fields.mAIKind = crate::unit_ids::EEUnitAIKind::kAIKindHero as u32;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(7), class);
    let props = ResearchProperties::from_node(&world, node);
    assert!(props.hero && props.makes_unit);
    assert_eq!(props.kind, 4);
    world.tech_mut().data_mut(data).unwrap().fields.mUnitClass = 0;
    assert!(!ResearchProperties::from_node(&world, node).hero);
}

#[test]
fn farm_lookup_uses_the_complex_owners_id_and_rejects_reused_slots() {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let mut farm = Box::new(Unit::new(true));
    farm.rts.mUnitID = 27;
    let (id, _) = world.units_mut().insert(farm, false);
    let mut part = Box::new(Unit::new(false));
    part.rts.mUnitID = 7;
    part.unit.mComplexUnit = Some(id);
    let class = crate::ids::ClassId::new(12);
    part.unit.mUnitClass = Some(class);
    let (_, part) = world.units_mut().insert_unit(part, false);
    let handle = Some(part);
    assert_eq!(farm_id(&world, handle), NONE);
    world.unit_classes_mut().insert(class, UnitClass::new());
    assert_eq!(farm_id(&world, handle), NONE);
    let mut fields = UnitClass::new();
    fields.fields.mUnitType = UNIT_TYPE_FARM;
    world.unit_classes_mut().insert(class, fields);
    assert_eq!(farm_id(&world, handle), 27);
    world.units_mut().remove(id);
    world.units_mut().insert(Box::new(Unit::new(true)), false);
    assert_eq!(farm_id(&world, handle), NONE);
}

#[test]
fn resource_delivery_checks_the_load_only_for_non_farm_orders() {
    let mut w = crate::World::new();
    let (carrier_id, carrier) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let (site_id, site) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    w.units_mut().get_mut(carrier_id).unwrap().unit.mResourceType = 7;
    w.units_mut().get_mut(site_id).unwrap().unit.mResourceType = 7;
    assert!(accepts_delivery(&w, Some(carrier), Some(site), None));
    assert!(!accepts_delivery(&w, Some(carrier), Some(site), Some(9)));
    let load = |w: &mut crate::World, amount| {
        w.units_mut().get_mut(carrier_id).unwrap().unit.mResourceAmount = amount;
    };
    let rts = &mut w.units_mut().get_mut(carrier_id).unwrap().rts;
    rts.mUnitID = 9;
    rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    crate::units::us_fill::insert(&mut w, carrier, Some((0, None)));
    load(&mut w, 0);
    assert!(!accepts_delivery(&w, Some(carrier), Some(site), Some(9)));
    load(&mut w, 1);
    assert!(accepts_delivery(&w, Some(carrier), Some(site), Some(9)));
    w.units_mut().get_mut(site_id).unwrap().unit.mResourceType = 6;
    assert!(!accepts_delivery(&w, Some(carrier), Some(site), Some(9)));
    w.units_mut().get_mut(site_id).unwrap().unit.mResourceType = 1;
    assert!(accepts_delivery(&w, Some(carrier), Some(site), Some(9)));
    assert!(!accepts_delivery(&w, None, Some(site), None));
    assert!(!accepts_delivery(&w, Some(carrier), None, None));
}

#[test]
fn a_visible_rally_target_uses_the_saved_class_even_while_ids_are_shadowed() {
    use crate::ids::{ClassId, SavedUnitId};
    let mut w = crate::World::new();
    let class = ClassId::new(4);
    w.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (_, old) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let mut fresh = Box::new(crate::world::Unit::new(true));
    fresh.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    fresh.unit.mUnitClass = Some(class);
    let (key, _) = w.units_mut().insert(fresh, true);
    w.units_mut().register_saved_id(SavedUnitId::new(42), key);
    w.unit_ids.register(42, old);
    let order = UnitQueries::order(42).resolve(&w);
    assert_eq!(order.handle, Some(old));
    assert!(order.rally_attack(42, None, None));
    assert!(!order.rally_attack(42, None, Some(77)));
    assert!(rally_targetable(&w, 42, Some(old), true));
    assert!(!rally_targetable(&w, 42, Some(old), false));
    assert!(!rally_targetable(&w, u32::MAX, Some(old), true));
    w.units_mut().remove(key);
    assert!(!rally_targetable(&w, 42, Some(old), true));
}

fn order_map() -> Box<crate::world::Map> {
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 8;
    map.terrain.create_flat_mesh(4, 4);
    map.reserve_tiles(64);
    map.reset_grid(64);
    for y in 0..8 {
        for x in 0..8 {
            let (index, _) = map.take_next_tile(2.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    map
}

#[test]
fn off_map_projection_uses_published_terrain_and_only_reads_active_tiles() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut header = FakeWorld::default();
    let mut map = order_map();
    world.name_map(&mut map);
    let (_, x, y) = crate::terrain::ground::closest_tile_in(&map, [-0.5, 2.5, 0.]);
    let center = (x as f32 + 0.5, y as f32 + 0.5);
    header.rts.mMap = Some(world.install_map(map));
    world.set_standalone_rate(2, 1.);
    assert_eq!(UnitQueries::order(3).resolve(&world).path_to_point(-1.7, 2.5), (center.0, center.1, 2.));
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(UnitQueries::order(3).resolve(&world).path_to_point(-1.7, 2.5), (center.0, center.1, 2.));
    world.install_map(order_map());
    assert_eq!(UnitQueries::order(3).resolve(&world).path_to_point(-1.7, 2.5), (center.0, center.1, 0.));
}

#[test]
fn live_actor_stops_at_the_first_blocking_footprint() {
    let mut world = crate::World::new();
    let mut map = order_map();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mBlocksTile = true;
    class.fields.mTileSize = 3;
    world.unit_classes_mut().insert(class_id, class);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.mTileX = 7;
    actor.rts.mTileY = 6;
    let (_, actor) = world.units_mut().insert(actor, false);
    world.unit_ids.register(3, UnitHandle::from_u64(actor));
    let mut building = Box::new(crate::world::Unit::new(true));
    building.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    building.rts.mTileX = 4;
    building.rts.mTileY = 4;
    building.unit.mUnitClass = Some(class_id);
    building.unit.mHitPoints = 100;
    let (id, building) = world.units_mut().insert(building, false);
    map.tile_mut(4, 5).unwrap().add_unit_raw(UnitHandle::from_u64(building).unwrap());
    map.tile_mut(4, 5).unwrap().set_height(-1.);
    world.install_map(map);
    assert_eq!(UnitQueries::order(3).resolve(&world).path_to_point(4.2, 5.9), (6.5, 6.5, 2.));
    assert_eq!(UnitQueries::order(4).resolve(&world).path_to_point(4.2, 5.9), (4.2, 5.9, 0.));
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert_eq!(UnitQueries::order(3).resolve(&world).path_to_point(4.2, 5.9), (4.2, 5.9, 0.));
}

#[test]
fn boarding_uses_live_class_stats_and_the_requested_goal_generation() {
    use crate::units::boarding::GOAL_LOAD_TRANSPORT;
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32;
    class.fields.mCanGarrison = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mMaxVelocity = 1.;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mStats = Some(world.register_upgrade(stats));
    unit.unit.mUnitClass = Some(class_id);
    let queued = world.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0);
    let active = world.goals_mut().alloc(GOAL_LOAD_TRANSPORT, false, 0);
    unit.complex.mGoalState = Some(queued);
    unit.complex.mActiveGoal = Some(active);
    let (_, handle) = world.units_mut().insert(unit, false);
    world.unit_ids.register(3, UnitHandle::from_u64(handle));
    let order = UnitQueries::order(3).resolve(&world);
    assert_eq!(order.load_traits(), EE_UNITS_LOAD_TRANSPORT | EE_UNITS_LOAD_CAN_GARRISON | EE_UNITS_LOAD_MOVES);
    assert_eq!(order.load_goal(GOAL_LOAD_GARRISON), Some(queued));
    assert_eq!(order.load_goal(GOAL_LOAD_TRANSPORT), Some(active));
    assert_eq!(order.load_goal(4), None);
    world.goals_mut().remove(queued);
    world.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0);
    assert_eq!(UnitQueries::order(3).resolve(&world).load_goal(GOAL_LOAD_GARRISON), None);
    assert_eq!(UnitQueries::order(4).resolve(&world).load_traits(), 0);
}

#[test]
fn attack_order_uses_the_live_targets_family_and_flare_flag() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.mFamily = 0;
    let class_id = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class_id, class);
    let mut row = [0; crate::combat::DAMAGE_COLUMNS];
    row[1] = 100;
    world.unit_classes_mut().damage = crate::combat::damage_table::DamageTables::build(&[row], 1., 1., 1.);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(class_id);
    let (_, handle) = world.units_mut().insert(unit, false);
    world.unit_ids.register(3, UnitHandle::from_u64(handle));
    assert!(UnitQueries::order(3).resolve(&world).attackable(1));
    assert!(!UnitQueries::order(3).resolve(&world).attackable(0));
    world.unit_classes_mut().get_mut(class_id).unwrap().fields.mIsFlare = true;
    assert!(!UnitQueries::order(3).resolve(&world).attackable(1));
}

#[test]
fn transport_registry_preserves_order_duplicates_and_missing_units() {
    let mut world = crate::World::new();
    let mut passenger = Box::new(crate::world::Unit::new(true));
    passenger.rts.mUnitID = 17;
    let (_, handle) = world.units_mut().insert(passenger, false);
    world.unit_ids.register(17, UnitHandle::from_u64(handle));
    let units = units_in(&world, &[17, 8, 17]);
    assert_eq!(units, [handle, 0, handle].map(UnitHandle::from_u64));
    assert_eq!(ids_of(&world, &units), [17, 0, 17]);
}

#[test]
fn order_targets_follow_live_registry_replacements_but_explicit_queries_keep_their_source() {
    let mut world = crate::World::new();
    let mut first = Box::new(crate::world::Unit::new(true));
    first.rts.mUnitID = 23;
    let (_, original) = world.units_mut().insert_unit(first, true);
    world.unit_ids.register(23, original);
    let direct = UnitQueries { unit: original, class: None };
    let order = UnitQueries::order(23);
    assert_eq!(order.resolve(&world).handle, Some(original));
    world.unit_ids.unregister(23, original);
    assert!(order.resolve(&world).unit().is_none());
    assert_eq!(direct.resolve(&world).unit().unwrap().rts.mUnitID, 23);
    let mut second = Box::new(crate::world::Unit::new(true));
    second.rts.mUnitID = 23;
    let (_, replacement) = world.units_mut().insert(second, true);
    world.unit_ids.register(23, UnitHandle::from_u64(replacement));
    assert_eq!(order.resolve(&world).unit().unwrap().as_handle(), replacement);
    assert_eq!(direct.resolve(&world).unit().unwrap().as_handle(), original.raw_u64());
    assert_eq!(ids_of(&world, &[Some(original), UnitHandle::from_u64(replacement), Some(original)]), [23, 23, 23]);
}
