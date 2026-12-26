use super::*;
use crate::ids::UnitHandleKey;
use crate::units::rust_goal::*;
use std::collections::BTreeMap as Map;

/// Units by handle, the goals' nodes, a log of the world calls and the file.
#[derive(Default)]
pub(crate) struct World {
    goal_count: u32,
    pub(crate) log: Vec<String>,
    pub(crate) text: String,
    pub(crate) file: Vec<String>,
    pub(crate) reads: Vec<i64>,
    pub(crate) units: Map<u64, EeUnitsBuildUnit>,
    pub(crate) refs: Map<UnitHandle, i64>,
    pub(crate) commands: Map<UnitHandle, EEUnitActionID>,
    pub(crate) positions: Map<UnitHandle, [f32; 3]>,
    pub(crate) free_tile: Option<[f32; 3]>,
    pub(crate) surrounding: Vec<(i32, i32)>,
    pub(crate) work_reach: bool,
    pub(crate) afford: bool,
    pub(crate) cinematic: bool,
    pub(crate) friendly: bool,
    pub(crate) clear: bool,
    pub(crate) queued: bool,
    pub(crate) users: i32,
    pub(crate) goal_state: Option<GoalId>,
    /// the gather mock's answers by name
    pub(crate) naval_random: ee_base::random::RandomStream,
    pub(crate) knobs: Map<&'static str, i64>,
    /// the world searches' answers (world.rs): the units in any radius, the footprint's tiles and units, the
    /// blocking and movable units by tile, the tile standing by unit
    pub(crate) radius_units: Vec<UnitHandle>,
    pub(crate) footprint: Vec<(i32, i32)>,
    pub(crate) footprint_units: Vec<UnitHandle>,
    pub(crate) blocking: Map<(i32, i32), Vec<UnitHandle>>,
    pub(crate) movable: Map<(i32, i32), Vec<UnitHandle>>,
    pub(crate) standing: Map<UnitHandle, i32>,
}

pub(crate) const P: PlayerHandle = PlayerHandle::fixture(0x50);
pub(crate) const NODE: TechNodeId = TechNodeId::fixture(0x60);
pub(crate) const CLASS: UnitClassHandle = UnitClassHandle::fixture(0x70);
pub(crate) const B: UnitHandle = UnitHandle::fixture(0x100);
pub(crate) const W: UnitHandle = UnitHandle::fixture(0x200);

impl World {
    fn technology(&self, node: Option<TechNodeId>) -> (i32, i32, i32) {
        if node == Some(NODE) {
            (77, 3, 40)
        } else {
            (0, 0, 0)
        }
    }
    /// Synthetic goal handles belong to this test's mock world.
    pub(crate) fn fresh_goal(&mut self) -> GoalId {
        let goal = GoalId::fixture(0x9000 + self.goal_count * 0x10);
        self.goal_count += 1;
        goal
    }

    pub(crate) fn unit(&mut self, u: impl UnitHandleKey) -> &mut EeUnitsBuildUnit {
        self.units.entry(UnitHandle::opt_u64(u.key())).or_default()
    }
}

impl World {
    pub(crate) fn find_unit(&mut self, id: u32, _complex: bool) -> Option<UnitHandle> {
        if id == 0x0100_0001 {
            Some(B)
        } else {
            None
        }
    }
}

impl GoalHost for World {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        crate::units::rust_goal::TEST_GOAL_OWNER
    }
    fn reference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
        *self.refs.entry(o).or_default() += 1;
    }
    fn dereference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
        *self.refs.entry(o).or_default() -= 1;
    }
    fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
        (u.raw() >> 8) as u32 | 0x0100_0000
    }
    fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
        let x = self.unit(u);
        (i64::from(x.tile_x), i64::from(x.tile_y))
    }
    fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
        true
    }
    fn unit_command(&mut self, u: UnitHandle, _sim_world: &crate::World) -> EEUnitActionID {
        self.commands.get(&u).copied().unwrap_or_default()
    }
    fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {}
    fn start_action(&mut self, u: UnitHandle, a: EEUnitActionID, _sim_world: &mut crate::World) {
        self.log.push(format!("start {u:x} {a:?}"));
    }

    fn unit_position(&mut self, u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
        self.positions.get(&u).copied().unwrap_or([0.0; 3])
    }
    fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
        [x as f32, y as f32, 0.0]
    }
    fn tell_group(&mut self, u: UnitHandle, p: [f32; 3]) {
        self.log.push(format!("tell {u:x} {p:?}"));
    }
    fn set_physics_action(&mut self, u: UnitHandle, a: i64) {
        self.log.push(format!("physics {u:x} {a}"));
    }
    fn set_animation(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
        self.log.push(format!("animation {u:x} {a}"));
    }
    fn drop_path(&mut self, u: UnitHandle) {
        self.log.push(format!("drop path {u:x}"));
    }
    fn new_goal(&mut self, kind: EEUnitGoalKind, arg: bool, _sim_world: &mut crate::World) -> GoalId {
        self.log.push(format!("new goal {} {arg}", kind as u8));
        self.fresh_goal()
    }
    fn file_open(&mut self) -> bool {
        true
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        self.file.push(format!("u{v:x}"));
        0
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.file.push(format!("i{v}"));
        0
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.file.push(format!("b{}", i32::from(v)));
        0
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        *v = self.reads.remove(0) as u32;
        0
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        *v = self.reads.remove(0) as i32;
        0
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        *v = self.reads.remove(0) != 0;
        0
    }
    fn append(&mut self, t: &str) {
        self.text.push_str(t);
    }
}

fn build_amount(
    goal: GoalId,
    worker: UnitHandle,
    preview: bool,
    host: &mut World,
    sim_world: &mut crate::World,
) -> i32 {
    let mut state = get(goal, sim_world);
    let amount = BuildAmount { worker, preview }.compute(&mut state, &mut Fixture { host, arena: sim_world });
    put(goal, state, sim_world);
    amount
}

struct Fixture<'a> {
    host: &'a mut World,
    arena: &'a mut crate::World,
}
impl Construction for Fixture<'_> {
    fn refund(&mut self, refund: FoundationRefund) -> BuildAction {
        self.host.log.push(format!("refund {:x} {:x}", refund.worker, refund.node.to_raw()));
        refund.destination(self)
    }
    fn attack_part(&self, _worker: UnitHandle, complex: UnitHandle) -> Option<UnitHandle> {
        Some(complex)
    }
    fn in_work_reach(&self, _worker: UnitHandle, _part: UnitHandle) -> bool {
        self.host.work_reach
    }
    fn beside(&mut self, worker: UnitHandle, _site: (Option<UnitClassHandle>, UnitHandle)) -> bool {
        let worker = *self.host.unit(worker);
        self.host.surrounding.contains(&(worker.tile_x, worker.tile_y))
    }
    fn gate_side_part(&self, _target: UnitHandle) -> bool {
        false
    }
    fn footprint_clear(&self, _site: &Build) -> bool {
        self.host.clear
    }
    fn site_free(&self, _site: &Build) -> bool {
        self.host.clear
    }
    fn command(&mut self, worker: UnitHandle) -> EEUnitActionID {
        self.host.unit_command(worker, self.arena)
    }
    fn reset_physics(&mut self, worker: UnitHandle) {
        self.host.set_physics_action(worker, 0);
    }
    fn build(&self, goal: GoalId) -> Build {
        get(goal, self.arena)
    }
    fn other_goal_queued(&self, _worker: UnitHandle, _goal: GoalId) -> bool {
        self.host.queued
    }
    fn farm_users(&mut self, _farm: Option<UnitHandle>) -> u32 {
        self.host.users as u32
    }
    fn begin_work(&mut self, tick: WorkTick) -> Option<PreparedWork> {
        let WorkTick { goal, worker } = tick;
        let initial = get(goal, self.arena);
        let Held::Object(target) = initial.target else { return None };
        let outer = outermost(self.host.build_unit(Some(target), self.arena).complex, self.host, self.arena);
        let o = self.host.build_unit(outer, self.arena);
        let max = o.max_hit_points;
        let work = (o.hit_points < max && !self.host.cinematic).then(|| {
            if !initial.worker_counted {
                self.host.count_builder(outer.unwrap(), BuilderChange::Join);
            }
            let amount = build_amount(goal, worker, false, self.host, self.arena);
            let state = get(goal, self.arena);
            let payer = state.payment_due(self.arena, o.hit_points, o.paid_for).then(|| {
                self.host.unit(outer).paid_for = true;
                self.host.log.push(format!("paid {:x}", outer.unwrap()));
                self.host.build_unit(Some(worker), self.arena).player
            });
            let payer = payer.flatten();
            WorkCredit { amount, node: state.node, repair: state.repair, payer }
        });
        Some(PreparedWork { target, outer, max, work })
    }
    fn pay(&mut self, p: Option<PlayerHandle>, n: Option<TechNodeId>, f: f32) {
        let (p, n) = (PlayerHandle::opt_u64(p), TechNodeId::tag(n));
        self.host.log.push(format!("pay {p:x} {n:x} {f}"));
    }
    fn set_hit_points(&mut self, u: UnitHandle, h: i32) -> Option<IconRefresh> {
        self.host.unit(u).hit_points = h;
        self.host.log.push(format!("hit points {u:x} {h}"));
        None
    }
    fn can_afford_repair(&mut self, _site: (Option<UnitHandle>, UnitHandle), a: i32) -> bool {
        self.host.log.push(format!("afford {a}"));
        self.host.afford
    }

    fn can_produce(&mut self, _target: Option<UnitHandle>, _outer: Option<UnitHandle>) -> bool {
        false
    }
    fn stop_for_work(&mut self, worker: UnitHandle, building: bool) {
        if building {
            self.host.drop_path(worker);
        }
        let action = if building { 6 } else { 3 };
        self.host.log.push(format!("halt {worker:x} {action}"));
    }
    fn fields(&mut self, unit: Option<UnitHandle>) -> EeUnitsBuildUnit {
        self.host.build_unit(unit, self.arena)
    }
    fn build_time(&self, node: Option<TechNodeId>) -> i32 {
        self.host.technology(node).2
    }
    fn timer(&mut self, u: UnitHandle, t: i32) {
        self.host.log.push(format!("timer {u:x} {t}"));
    }
    fn production(&mut self, u: UnitHandle, t: i32) {
        self.host.log.push(format!("production {u:x} {t}"));
    }
}

impl BuildingLinks for Fixture<'_> {
    fn site_fields(&mut self, target: UnitHandle, _basic: bool) -> EeUnitsBuildUnit {
        self.host.build_unit(Some(target), self.arena)
    }
    fn retain_site(&mut self, target: UnitHandle) {
        self.host.reference(target, self.arena);
    }
    fn saved_site(&mut self, id: u32) -> Option<UnitHandle> {
        let unit = self.host.find_unit(id, false);
        if let Some(unit) = unit {
            self.host.reference(unit, self.arena);
        }
        unit
    }
    fn node(&self, _player: Option<PlayerHandle>, _technology: TechnologyId) -> Option<TechNodeId> {
        Some(NODE)
    }
    fn location(&mut self, complex: UnitHandle) -> [f32; 3] {
        self.host.unit_position(complex, self.arena)
    }
}

impl BuildHost for World {
    fn build_unit(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsBuildUnit {
        if u.is_none() {
            return EeUnitsBuildUnit::default();
        }
        *self.unit(u)
    }
    fn create_build(&mut self, goal: GoalId, site: BuildSite, sim_world: &mut crate::World) {
        let build = Build::at_site(&mut Fixture { host: self, arena: sim_world }, site);
        put(goal, build, sim_world);
    }
    fn restore_build(&mut self, goal: GoalId, version: SaveVersion, sim_world: &mut crate::World) -> i32 {
        let mut b = get(goal, sim_world);
        let result = b.repair_links(&mut Fixture { host: self, arena: sim_world }, version);
        put(goal, b, sim_world);
        result
    }
    fn check_site(&mut self, check: SiteCheck, sim_world: &mut crate::World) -> bool {
        let mut b = get(check.goal, sim_world);
        let answer = check.test(&mut b, &mut Fixture { host: self, arena: sim_world });
        if matches!(answer, SiteAnswer::Repair { .. }) {
            put(check.goal, b, sim_world);
        }
        answer.resolve(check.worker, &mut Fixture { host: self, arena: sim_world }).finish(self, sim_world)
    }
    fn advance_work(&mut self, phase: WorkPhase, sim_world: &mut crate::World) -> Option<WorkPause> {
        phase.advance(&mut Fixture { host: self, arena: sim_world })
    }
    fn identity(&mut self, goal: GoalId, sim_world: &crate::World) -> BuildIdentity {
        let state = get(goal, sim_world);
        let target = match state.target {
            Held::Object(t) => Some(self.unit_id(t, sim_world)),
            _ => None,
        };
        BuildIdentity {
            state,
            player: if state.player == Some(P) { 2 } else { 0 },
            target,
            class_type: if state.class == Some(CLASS) { 11 } else { 0 },
            node: self.technology(state.node).0,
        }
    }
    fn count_builder(&mut self, u: UnitHandle, change: BuilderChange) {
        let d = change.apply(&mut self.unit(u).builders, true);
        if d != 0 {
            self.log.push(format!("builders {u:x} {d}"));
        }
    }
    fn complete_building(&mut self, w: UnitHandle, o: UnitHandle, t: ClassId) {
        self.unit(o).built = true;
        self.log.push(format!("complete {w:x} {o:x} {}", t.raw()));
    }
    fn play_effect(&mut self, u: UnitHandle, e: Option<TechnologyId>, _sim_world: &mut crate::World) {
        self.log.push(format!("effect {u:x} {}", TechnologyId::to_record(e)));
    }
    fn finish_production(&mut self, u: UnitHandle, goal: GoalId) -> bool {
        self.log.push(format!("production {u:x} 0"));
        self.goal_state == Some(goal)
    }
    fn face_target(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("face {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
    }
    fn fill_parts(&mut self, o: UnitHandle) {
        self.log.push(format!("fill {o:x}"));
    }
    fn next_free_tile(
        &mut self,
        _u: UnitHandle,
        _t: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        self.free_tile
    }
    fn remove_foundation(&mut self, outer: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("cancel {outer:x}"));
    }
    fn location_goal(&mut self, u: UnitHandle, p: [f32; 3], _sim_world: &mut crate::World) {
        self.log.push(format!("location goal {u:x} {p:?}"));
    }
    fn help_build_nearby(&mut self, u: UnitHandle, t: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("help {u:x} {t:x}"));
    }
    fn tend_next_farm(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("tend {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
    }
    fn gather_near(&mut self, u: UnitHandle, t: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("gather near {u:x} {t:x}"));
    }
    fn build_event(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        let b = state(self, goal, sim_world);
        let (p, t, r) = (b.player, b.target.object(), b.repair);
        self.log.push(format!("event {:x} {:x} {r}", PlayerHandle::opt_u64(p), UnitHandle::opt_u64(t)));
    }
    fn abandon_building(&mut self, u: UnitHandle, t: Option<UnitHandle>) {
        self.log.push(format!("abandoned {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
    }
    fn prepare_step(&mut self, step: BuildStep, sim_world: &mut crate::World) -> Option<BuildAction> {
        step.advance(&mut Fixture { host: self, arena: sim_world })
    }
    fn assign_gather(
        &mut self,
        worker: UnitHandle,
        r: Option<UnitHandle>,
        s: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.log.push(format!("new gather {r:x} {s:x} false", r = UnitHandle::opt_u64(r), s = UnitHandle::opt_u64(s)));
        self.set_goal(worker, GoalId::fixture(0x7777), 0, 0, sim_world);
    }
    fn set_goal(&mut self, u: UnitHandle, g: GoalId, q: i32, f: i32, _sim_world: &mut crate::World) {
        self.log.push(format!("set goal {u:x} {:x} {q} {f}", g.index()));
    }
    fn nearest_site(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> Option<UnitHandle> {
        None
    }
    fn clear_site(&mut self, t: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("clear site {t:x}"));
    }
    fn friendly(&mut self, _p: Option<PlayerHandle>, _u: UnitHandle, _sim_world: &crate::World) -> bool {
        self.friendly
    }
    fn foundation_started(&mut self, (o, t): (Option<UnitHandle>, UnitHandle), node: Option<TechNodeId>) {
        let w = self.technology(node).1 == 4;
        self.unit(o).foundation = false;
        self.log.push(format!("foundation {o:x} {t:x} {w}", o = UnitHandle::opt_u64(o)));
    }
    fn goal_arg(&mut self, _g: GoalId, _sim_world: &crate::World) -> bool {
        true
    }
    fn deposit(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("deposit {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.file.push(format!("f{v}"));
        0
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        *v = f32::from_bits(self.reads.remove(0) as u32);
        0
    }
}

/// A house at (10, 20) of size 2, 100 of 400 hit points, unbuilt; a citizen worker.
pub(crate) fn world() -> World {
    let mut w = World { work_reach: true, afford: true, friendly: true, ..Default::default() };
    *w.unit(B) = EeUnitsBuildUnit {
        complex: Some(B),
        unit_class: Some(CLASS),
        player: Some(P),
        first: Some(B),
        unit_type: ClassId::new(11),
        tile_size: 2,
        category: EEUnitCategory::kUnitCategoryAirplane,
        table_technology: Some(TechnologyId::new(500)),
        hit_points: 100,
        max_hit_points: 400,
        tile_x: 10,
        tile_y: 20,
        build_time_scale: 1.0,
        tile_node: true,
        tile: true,
        valid: true,
        paid_for: true,
        ..Default::default()
    };
    *w.unit(W) = EeUnitsBuildUnit {
        complex: Some(W),
        player: Some(P),
        first: Some(W),
        category: EEUnitCategory::kUnitCategoryLandCitizen,
        tile_x: 9,
        tile_y: 20,
        repair_rate: 2,
        work_rate: 1000,
        line_of_sight: 4.0,
        location: [9.5, 20.5, 0.0],
        human: true,
        ..Default::default()
    };
    w.positions.insert(B, [10.5, 20.5, 0.0]);
    w
}

fn goal(w: &mut World, sim_world: &mut crate::World) -> GoalId {
    let g = w.fresh_goal();
    create(g, Some(P), Some(B), w, sim_world);
    g
}

#[test]
fn build_goal_records_the_workers_current_owner_during_allocation() {
    use super::super::goal_obj::GoalSeed;
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(id, Box::new(crate::world::Player::new()));
    let (key, worker) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.goals_mut().enable_fixture_orders();
    let mut site = Box::new(crate::world::Unit::new(false));
    site.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    let target = world.units_mut().insert(site, false).1;
    let new_order =
        |world: &mut crate::World| GoalSeed::BuildByWorker { worker, target }.insert_in(world, true).unwrap();
    let missing = new_order(&mut world);
    assert_eq!(state_in(&world, missing).player, None);
    world.units_mut().get_mut(key).unwrap().rts.player = Some(id);
    let goal = new_order(&mut world);
    assert_eq!(state_in(&world, goal).player, world.player_key(id));
    assert_eq!(world.goals().kind(goal), Some(EEUnitGoalKind::kGoalBuildRepair));
}

#[test]
fn construction_and_legacy_repair_bind_the_site_before_returning() {
    use crate::units::goal_obj::{GoalLinks, GoalMutation, GoalSeed};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let class = crate::ids::ClassId::new(2);
    let mut building = crate::world::UnitClass::new();
    building.fields.unit_type = ClassId::new(2);
    building.fields.technology = Some(TechnologyId::new(71));
    building.fields.tile_size = 4;
    world.unit_classes_mut().insert(class, building);
    let mut site = Box::new(crate::world::Unit::new(false));
    site.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    site.rts.tile_xy = Some([3, 6]);
    site.unit.unit_class = Some(class);
    let (key, target) = world.units_mut().insert(site, false);
    world.unit_ids.register(10, Some(target));
    let goal = GoalSeed::Build { player: None, target: Some(target) }.insert_in(&mut world, false).unwrap();
    let b = state_in(&world, goal);
    assert_eq!((b.target, b.technology, b.scale), (Held::of(Some(target)), Some(TechnologyId::new(71)), 4));
    assert_eq!(b.location, [3.5, 6.5, 0.]);
    assert_eq!(world.units().holders(key), Some(2));
    assert!(world.unit_ids.unregister(10, Some(target)));
    for minor in [76, 254] {
        let goal = GoalSeed::Bare(EEUnitGoalKind::kGoalBuildRepair).insert_in(&mut world, false).unwrap();
        let saved = Build { target: Held::Saved(10), worker_counted: true, location: [20., 30., 1.], ..Build::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Build(saved));
        assert_eq!((goal, GoalLinks::SavedBuild(SaveVersion::minor(minor))).prepare_in(&mut world), 0);
        let restored = state_in(&world, goal);
        assert_eq!(restored.target, Held::of(Some(target)));
        assert_eq!(restored.worker_counted, minor > 76);
        assert_eq!(restored.location, if minor == 76 { b.location } else { saved.location });
    }
    assert_eq!(world.units().holders(key), Some(4));
}

#[test]
fn retirement_releases_builders_immediately_but_keeps_the_base_for_a_final_holder() {
    use crate::units::goal_obj::GoalMutation;
    use crate::units::rust_goal::GoalEffect;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let mut site = Box::new(crate::world::Unit::new(true));
    site.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    site.complex.num_builders = 2;
    let (key, target) = world.units_mut().insert(site, true);
    world.units_mut().add_holder(key);
    let mut goal = || {
        let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 1);
        let state = Build { worker_counted: true, target: Held::Object(target), ..Build::empty() };
        world.goals_mut().set_kind_state(id, GoalKind::Build(state));
        id
    };
    let first = goal();
    let second = goal();
    assert!(matches!((Some(first), GoalUpdate::Delete).prepare_in(&mut world), GoalEffect::Done));
    assert!(world.goals().get(first).is_none());
    assert_eq!(world.units().get(key).unwrap().complex.num_builders, 1);
    assert_eq!(world.units().holders(key), Some(1));
    let GoalEffect::Final(release) = (Some(second), GoalUpdate::Delete).prepare_in(&mut world) else {
        panic!("last holder must yield to unit teardown")
    };
    assert_eq!(release.unit, Some(target));
    assert!(matches!(world.goals().get(second).unwrap().state, GoalKind::Empty));
    assert_eq!(world.units().get(key).unwrap().complex.num_builders, 0);
    // LastDereference keeps the final holder visible through model cleanup.
    assert_eq!(world.units().holders(key), Some(1));
    let crate::units::cu_records::Release::Complex(model) = release.release else {
        panic!("a complex building must release its model first");
    };
    let mut step = crate::units::step::UnitStep::for_tick(&mut world, target);
    let cleared = crate::units::cu_small::ModelPlacement::cleared();
    assert_eq!(model.finish_free_node(&mut step, cleared, true), Ok(true));
    assert_eq!(world.units().holders(key), Some(0));
}

#[test]
fn creation_copy_and_texts() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    let b = get(g, sim_world);
    assert_eq!(b.target, Held::Object(B));
    assert_eq!(b.location, [10.5, 20.5, 0.0]);
    assert_eq!(b.center, [11.5, 21.5, 0.0]);
    assert_eq!(
        (b.technology, b.target_type.raw(), b.scale, b.node, b.repair),
        (Some(TechnologyId::new(500)), 11, 2, Some(NODE), false)
    );
    assert_eq!(w.refs[&B], 1);
    // a built building is repaired (never a farm)
    w.unit(B).built = true;
    let r = w.fresh_goal();
    create(r, Some(P), Some(B), &mut w, sim_world);
    assert!(get(r, sim_world).repair);
    destroy(r, &mut w, sim_world);
    let mut io = EeUnitsGoalIo::default();
    body(GoalAction::Clone, g, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
    let copy = io.goal.unwrap();
    assert_eq!(get(copy, sim_world).target, Held::Object(B));
    assert_eq!(w.refs[&B], 2);
    debug_line(g, &mut w, sim_world);
    assert_eq!(w.text, "build at 10,20, obj 11 (false):");
    w.text.clear();
    dump(g, &mut w, sim_world);
    assert!(w
        .text
        .starts_with("OUT OF SYNCH DUMP:  EEUGBuildRepair Target Location (10.500000, 20.500000, 0.000000)\n"));
    assert!(w.text.contains("EEUGBuildRepair Target Unit ID #01000001\n"));
    assert!(w.text.contains("EEUGBuildRepair Target Tech Tree Node ID 77\n"));
    let expected = (10.5f32.to_bits() as i32)
        .wrapping_add(20.5f32.to_bits() as i32)
        .wrapping_add(11.5f32.to_bits() as i32)
        .wrapping_add(21.5f32.to_bits() as i32)
        .wrapping_add(2 + 0x0100_0001 + 500 + 11 + 2 + 11 + 77);
    assert_eq!(checksum(g, &mut w, sim_world), i64::from(expected));
    destroy(copy, &mut w, sim_world);
    destroy(g, &mut w, sim_world);
    assert_eq!(w.refs[&B], 0);
}

#[test]
fn foundation_refunds_resolve_each_credit_owner_and_finish_at_the_latest_site() {
    use crate::units::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    let [first, second] = [1, 2].map(|slot| crate::ids::PlayerId::new(slot).unwrap());
    for id in [first, second] {
        world.set_player(id, Box::new(crate::world::Player::new()));
    }
    let mut site = Box::new(crate::world::Unit::new(true));
    site.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (site_id, outer) = world.units_mut().insert(site, false);
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.rts.player = Some(first);
    let (key, worker) = world.units_mut().insert(builder, false);
    let tech = world.tech_mut();
    let node = tech.new_node(false);
    let data = tech.new_data();
    let tree = tech.new_tree();
    tech.fields_mut(node).tree = Some(tree);
    tech.fields_mut(node).data = Some(data);
    tech.data_mut(data).unwrap().fields.costs = [0, 0, 10, 20, 30, 40, 50];
    let mut next = BuildStep::Refund(FoundationRefund { outer, worker, node, credit: None, point: [0.; 3] });
    for resource in ResourceType::STOCKED {
        let Some(BuildAction::Price(quote)) = next.prepare_in(&mut world) else { panic!("expected price") };
        assert_eq!(quote.resource, resource);
        next = quote.finish(&world);
        if resource == ResourceType::FOOD {
            world.units_mut().get_mut(key).unwrap().rts.player = Some(second);
            world.tech_mut().data_mut(data).unwrap().fields.costs[3] = 25;
        }
    }
    world.units_mut().get_mut(site_id).unwrap().physical_model.location.m[0][3] = 22.;
    let Some(BuildAction::Location { point, cancel: None, .. }) = next.prepare_in(&mut world) else {
        panic!("expected destination")
    };
    assert_eq!(point[0], 22.);
    assert_eq!(&world.player(first).unwrap().saved.resource_caps[2..7], &[0; 5]);
    assert_eq!(&world.player(second).unwrap().saved.resource_caps[2..7], &[10, 25, 30, 40, 50]);
}

#[test]
fn a_cinematic_pauses_building_but_still_schedules_the_next_tick() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    w.log.clear();
    w.cinematic = true;
    work(g, W, &mut w, sim_world);
    assert_eq!(w.unit(B).hit_points, 100);
    assert!(!get(g, sim_world).worker_counted);
    assert_eq!(w.log, ["timer 200 1000"]);
    w.cinematic = false;
    work(g, W, &mut w, sim_world);
    assert_eq!(w.unit(B).hit_points, 400);
    destroy(g, &mut w, sim_world);
}

#[test]
fn work_ticks_and_the_first_tick_correction() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    // 400 hp over 40 s, factor 1, 1 builder: 400 / (40 * 1) = 10 a second, the work rate 1000: 10000 -> 400 max
    work(g, W, &mut w, sim_world);
    assert_eq!(w.unit(B).builders, 1);
    assert!(get(g, sim_world).worker_counted);
    let first = get(g, sim_world).first_tick_amount;
    // rate = 400 / (40 * (3 / 3)) = 10; ceil(1000 * 10 / 1) = 10000, capped by max 400, then by the 300 missing
    assert_eq!(first, 300);
    assert_eq!(w.unit(B).hit_points, 400);
    assert!(w.log.contains(&"production 200 0".to_string()));
    assert!(w.log.contains(&"timer 200 1000".to_string()));
    // a second worker's preview leaves the counting alone
    w.unit(B).hit_points = 200;
    let amount = build_amount(g, W, true, &mut w, sim_world);
    assert!(get(g, sim_world).worker_counted && !get(g, sim_world).first_tick_adjusted);
    assert_eq!(amount, 200);
    // the second real tick is corrected by the first's
    let amount = build_amount(g, W, false, &mut w, sim_world);
    assert_eq!(amount, 200 * 2 - 300);
    assert!(get(g, sim_world).first_tick_adjusted);
    destroy(g, &mut w, sim_world);
    assert_eq!(w.unit(B).builders, 0);
}

#[test]
fn a_repair_preview_and_tick_use_the_linked_building_and_live_worker() {
    use super::super::rust_goal::{EeUnitsGoalHost, OpHost};
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    let mut insert = |health, repair, rate| {
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.max_hit_points = 400;
        stats.fields.repair_rate = repair;
        stats.fields.work_rate = rate;
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.hit_points = health;
        unit.unit.stats = Some(world.register_upgrade(stats));
        world.units_mut().insert(unit, false)
    };
    let (worker_id, worker) = insert(20, 2, 650);
    let (id, outer) = insert(100, 0, 0);
    let (target_id, target) = insert(400, 0, 0);
    let building = world.units_mut().get_mut(id).unwrap();
    building.unit.complex_unit = Some(id);
    building.complex.is_built = true;
    building.complex.num_builders = 1;
    world.units_mut().get_mut(target_id).unwrap().unit.complex_unit = Some(id);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let b = Build { target: Held::Object(target), repair: true, ..Build::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Build(b));
    let worker_view = crate::world::UnitView::from_world_id(&world, worker_id).unwrap();
    assert!(active_target_in(&world, &worker_view).is_none());
    world.units_mut().get_mut(worker_id).unwrap().complex.active_goal = Some(goal);
    let worker_view = crate::world::UnitView::from_world_id(&world, worker_id).unwrap();
    assert_eq!(active_target_in(&world, &worker_view).unwrap().key(), target);
    assert!(active_target_in(&crate::World::new(), &worker_view).is_none());
    world.units_mut().get_mut(worker_id).unwrap().complex.active_goal = None;
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    assert!(evaluate(
        goal,
        worker,
        EEUnitTriggerID::kTriggerCannotAffordRepair,
        &mut host,
        &mut session.0.lock().unwrap()
    ));
    assert_eq!(state(&host, goal, &session.0.lock().unwrap()).first_tick_amount, 8);
    assert!(!state(&host, goal, &session.0.lock().unwrap()).worker_counted);
    host.world_owner().update(|world| {
        world.units_mut().get_mut(id).unwrap().complex.num_builders = 0;
    });
    let tick = host.world_owner().update(|world| WorkTick { goal, worker }.prepare_in(world)).unwrap();
    assert_eq!((tick.target, tick.outer, tick.max), (target, Some(outer), 400));
    let credit = tick.work.unwrap();
    assert_eq!((credit.amount, credit.payer, credit.repair), (8, None, true));
    assert!(state(&host, goal, &session.0.lock().unwrap()).worker_counted);
    work(goal, worker, &mut host, &mut session.0.lock().unwrap());
    host.world_owner().inspect(|world| {
        assert_eq!(world.units().get(id).unwrap().complex.num_builders, 1);
        assert_eq!(world.units().get(id).unwrap().unit.hit_points, 100);
        assert_eq!(world.units().get(worker_id).unwrap().complex.work_timer, 1000);
    });
    // Keep the same worker and site but switch to an already paid build.
    // No callbacks are due and both timers must commit with the hit points.
    host.world_owner().update(|world| {
        let mut build = state_in(world, goal);
        build.repair = false;
        GoalUpdate::Build(build).apply_in(world.goals_mut(), goal);
        let builder = &mut world.units_mut().get_mut(worker_id).unwrap().complex;
        builder.work_timer = 0;
        builder.production_time = 37;
        assert!(WorkPhase::Begin(WorkTick { goal, worker }).advance(world).is_none());
        let builder = &world.units().get(worker_id).unwrap().complex;
        assert_eq!((builder.work_timer, builder.production_time), (1000, 0));
        assert_eq!(world.units().get(id).unwrap().unit.hit_points, 108);
    });
    host.schedule(worker, BuildSchedule::WaitForSite, &mut session.0.lock().unwrap());
    host.world_owner().inspect(|world| {
        assert_eq!(world.units().get(worker_id).unwrap().complex.current_physics_action, 3);
    });
    host.schedule(
        worker,
        BuildSchedule::Begin { target: Some(target), complex: Some(outer), node: None },
        &mut session.0.lock().unwrap(),
    );
    host.world_owner().update(|world| {
        assert_eq!(world.units().get(worker_id).unwrap().complex.current_physics_action, 6);
        let builder = &mut world.units_mut().get_mut(worker_id).unwrap().complex;
        assert_eq!(builder.work_timer, 1000);
        builder.production_time = 37;
        let building = world.units_mut().get_mut(id).unwrap();
        building.complex.is_built = false;
    });
    host.schedule(worker, BuildSchedule::Tick { outer: Some(outer), paid_work: None }, &mut session.0.lock().unwrap());
    host.world_owner().inspect(|world| {
        let builder = &world.units().get(worker_id).unwrap().complex;
        assert_eq!((builder.work_timer, builder.production_time), (650, 37));
    });
}

#[test]
fn farm_payment_is_committed_before_reentry_and_uses_the_live_worker_owner() {
    let mut world = crate::World::new();
    let player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    let player_handle = world.name_player(&mut player);
    world.set_player(player_id, player);
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.rts.player = Some(player_id);
    let (_, worker) = world.units_mut().insert(builder, false);
    let mut farm = Box::new(crate::world::Unit::new(true));
    farm.rts.unit_id = 62;
    farm.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    farm.unit.hit_points = 1;
    let (_, outer) = world.units_mut().insert(farm, true);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let state = Build {
        target_type: known::unit::B_FARM,
        target: Held::Object(outer),
        player: Some(player_handle),
        ..Build::empty()
    };
    world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Build(state));
    let identity = BuildIdentity::read(crate::units::goal_obj::GoalRecord::in_world(&world, goal));
    assert_eq!((identity.player, identity.target, identity.class_type, identity.node), (7, Some(62), 0, 0));
    assert_eq!(state.prepare_payment(&mut world, worker, Some(outer)), Some(player_handle));
    assert!(world.units().get_by_handle(outer).unwrap().complex.is_paid_for);
    assert_eq!(state.prepare_payment(&mut world, worker, Some(outer)), None);
}

#[test]
fn finish_uses_the_workers_player_and_rechecks_the_goal_after_starting_a_mine() {
    use crate::units::goal_obj::{GoalMutation, GoalRecord};
    let mut world = crate::World::new();
    let pid = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(pid, Box::new(crate::world::Player::new()));
    let mut builder = Box::new(crate::world::Unit::new(true));
    builder.rts.player = Some(pid);
    let (_, worker) = world.units_mut().insert(builder, false);
    let key = crate::ids::ClassId::new(10);
    let mut mine = crate::world::UnitClass::new();
    mine.fields.category = EEUnitCategory::kUnitCategoryMiningBuilding;
    mine.fields.unit_type = ClassId::new(10);
    world.unit_classes_mut().insert(key, mine);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 250;
    let mut part = Box::new(crate::world::Unit::new(true));
    part.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    part.unit.stats = Some(world.register_upgrade(stats));
    part.unit.unit_class = Some(key);
    let (part_key, target) = world.units_mut().insert(part, false);
    let mut mine = Box::new(crate::world::Unit::new(true));
    mine.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    mine.unit.unit_class = Some(key);
    mine.complex.next_part = Some(part_key);
    mine.complex.num_builders = 1;
    mine.unit.hit_points = -1;
    let (id, outer) = world.units_mut().insert(mine, false);
    world.units_mut().get_mut(part_key).unwrap().unit.complex_unit = Some(id);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let mut state = Build { target: Held::Object(target), worker_counted: true, ..Build::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
    assert!(ReadySite::read(GoalRecord::in_world(&world, goal), worker).is_none());
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 1;
    let site = ReadySite::read(GoalRecord::in_world(&world, goal), worker).unwrap();
    assert_eq!(site.outer, outer);
    assert_eq!(site.new_building.unwrap().player, world.player_key(pid));
    let mut parts = FinishParts { goal, outer, current: Some(outer) };
    match (&mut parts).prepare_in(&mut world) {
        Some(PartCallback::Gather) => {}
        Some(PartCallback::Selected(ui)) => panic!("unexpected UI post {ui:?}"),
        None => panic!("mine should gather"),
    }
    assert_eq!(world.units().get(part_key).unwrap().unit.hit_points, 250);
    assert_eq!(world.units().get(id).unwrap().complex.num_builders, 1);
    state.worker_counted = false;
    world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
    assert!((&mut parts).prepare_in(&mut world).is_none());
    assert_eq!(world.units().get(id).unwrap().complex.num_builders, 1);
    state.worker_counted = true;
    world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
    assert!((&mut parts).prepare_in(&mut world).is_none());
    assert_eq!(world.units().get(id).unwrap().complex.num_builders, 0);
    assert!(!state_in(&world, goal).worker_counted);
}

#[test]
fn checksum_uses_the_build_target_at_preparation_time() {
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let mut building = Box::new(crate::world::Unit::new(true));
    building.rts.unit_id = 62;
    let (key, outer) = world.units_mut().insert(building, true);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let state = Build { target: Held::Object(outer), ..Build::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
    let expected = i64::from(TechnologyId::to_record(None) + 62);
    let (_, _, prepared) =
        crate::units::goal_obj::GoalRecord::in_world(&world, goal).prepare(Some(goal), GoalAction::Checksum);
    world.units_mut().get_mut(key).unwrap().rts.unit_id = 22;
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert_eq!(
        (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| prepared.invoke_in(
            &session,
            GoalArgs::None,
            sim_world
        )),
        expected
    );
    assert_eq!(
        (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            crate::units::goal_obj::invoke_in(&session, goal, GoalAction::Checksum, GoalArgs::None, sim_world)
        }),
        expected - 40
    );
}

#[test]
fn foundation_resume_charges_the_current_owner_and_refreshes_the_worker_timer() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    w.unit(B).built = true;
    w.unit(B).foundation = true;
    let g = goal(&mut w, sim_world);
    w.log.clear();
    let pause = w.advance_work(WorkPhase::Begin(WorkTick { goal: g, worker: W }), sim_world).unwrap();
    assert!(matches!(&pause.effect, WorkEffect::Foundation(target) if *target == B));
    assert_eq!(w.unit(B).hit_points, 108);
    assert!(!w
        .log
        .iter()
        .any(|line| line.starts_with("pay ") || line.starts_with("timer ") || line.starts_with("production ")));
    let resume = pause.resume(&mut w, sim_world);
    w.unit(B).player = Some(PlayerHandle::fixture(0x91));
    w.unit(B).built = false;
    w.unit(W).work_rate = 713;
    let start = w.log.len();
    assert!(w.advance_work(resume, sim_world).is_none());
    assert_eq!(w.log[start], format!("pay 91 60 {}", 8.0f32 / 400.0));
    assert!(w.log[start + 1].starts_with("production 200 "));
    assert_eq!(w.log[start + 2], "timer 200 713");
    destroy(g, &mut w, sim_world);
}

#[test]
fn repairs_pay_and_foundations_start() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    w.unit(B).built = true;
    let g = goal(&mut w, sim_world);
    assert!(get(g, sim_world).repair);
    // repair: ceil(2 * 0.01 * 400) = 8; ceil(3 / (1 + 2) * 8) with this builder counted = 8
    work(g, W, &mut w, sim_world);
    assert!(w.log.contains(&"afford 8".to_string()));
    assert_eq!(w.unit(B).hit_points, 108);
    assert!(w.log.contains(&format!("pay 50 60 {}", 8.0f32 / 400.0)));
    destroy(g, &mut w, sim_world);
    // a foundation at 1 hit point of a farm: paid for, started
    let mut w = world();
    let u = w.unit(B);
    u.unit_type = known::unit::B_FARM;
    u.hit_points = 1;
    u.paid_for = false;
    u.foundation = true;
    let g = goal(&mut w, sim_world);
    work(g, W, &mut w, sim_world);
    let i = w.log.iter().position(|l| l == "paid 100").unwrap();
    assert_eq!(w.log[i + 1], "pay 50 60 1");
    assert!(w.log.contains(&"foundation 100 100 false".to_string()));
    destroy(g, &mut w, sim_world);
}

#[test]
fn animation_can_complete_a_site_and_deposit_can_change_the_remaining_work() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    w.commands.insert(W, EEUnitActionID::kActionRepairBuilding);
    let command = BuildStep::Command(WorkTick { goal: g, worker: W });
    let Some(BuildAction::Begin { target, complex, node, .. }) = w.prepare_step(command, sim_world) else {
        panic!("expected building animation");
    };
    assert!(w.log.is_empty());
    w.unit(B).built = true;
    let animated = BuildStep::Animated { worker: W, target, complex, node };
    let Some(BuildAction::Deposit { complex, schedule }) = w.prepare_step(animated, sim_world) else {
        panic!("a completed building must accept the worker's load before scheduling");
    };
    assert_eq!(complex, B);
    assert!(w.log.is_empty());
    w.unit(B).hit_points = 300;
    w.schedule(W, schedule, sim_world);
    assert_eq!(w.log, ["timer 200 1000", "production 200 10", "drop path 200", "halt 200 6"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn steps_and_triggers() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    w.commands.insert(W, EEUnitActionID::kActionRepairBuilding);
    step(g, W, &mut w, sim_world);
    assert_eq!(
        w.log,
        [
            "effect 200 500",
            "face 200 100",
            "animation 200 1",
            "timer 200 1000",
            // 40 * (300 / 400)
            "production 200 30",
            "drop path 200",
            "halt 200 6"
        ]
    );
    w.log.clear();
    w.commands.insert(W, EEUnitActionID::kActionWaitForBuildSiteToClear);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["halt 200 3", "animation 200 7", "clear site 100"]);
    w.log.clear();
    w.commands.insert(W, EEUnitActionID::kActionTaskSmartCitizen);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["help 200 100"]);
    w.log.clear();
    w.queued = true;
    step(g, W, &mut w, sim_world);
    assert!(w.log.is_empty());
    w.commands.insert(W, EEUnitActionID::kActionConvertToLocationGoal);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["location goal 200 [10.5, 20.5, 0.0]"]);
    w.log.clear();
    // triggers
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerBuildingDestroyed, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerGoalIsBuild, &mut w, sim_world));
    w.surrounding = vec![(9, 20)];
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
    w.surrounding = vec![(9, 21)];
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
    // within 4 * 4 + 2 of the centre (11.5, 21.5): 4 + 1 = 5
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteVisible, &mut w, sim_world));
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteClear, &mut w, sim_world));
    assert_eq!(w.log, ["clear site 100"]);
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerUnitFacingNotRequired, &mut w, sim_world));
    // not finished yet
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerBuildingRepaired, &mut w, sim_world));
    w.unit(B).hit_points = 400;
    w.goal_state = Some(g);
    w.log.clear();
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBuildingRepaired, &mut w, sim_world));
    assert_eq!(w.log, ["complete 200 100 11", "effect 200 100000", "production 200 0", "fill 100"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn farm_repair_needs_reach_but_not_an_adjacent_tile() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    w.surrounding.clear();
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
    for kind in [known::unit::B_FARM, known::unit::B_ROBOTIC_FARM] {
        w.unit(B).unit_type = kind;
        w.work_reach = true;
        assert!(evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
        w.work_reach = false;
        assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
    }
    destroy(g, &mut w, sim_world);
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBuildingRepaired, &mut w, sim_world));
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerRepairSiteInRange, &mut w, sim_world));
}

#[test]
fn gate_checks_follow_the_complex_and_blocked_farms_do_not_send_clear_orders() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    let gate = UnitHandle::fixture(0x300);
    w.unit(B).category = EEUnitCategory::kUnitCategoryGate;
    w.unit(B).complex = Some(gate);
    w.unit(gate).command = EEUnitActionID::kActionClosed;
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerRepairIsSpecialUnit, &mut w, sim_world));
    w.unit(gate).command = EEUnitActionID::kActionInvalid;
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerRepairIsSpecialUnit, &mut w, sim_world));
    w.log.clear();
    for kind in [known::unit::B_FARM, known::unit::B_ROBOTIC_FARM] {
        w.unit(B).unit_type = kind;
        assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteClear, &mut w, sim_world));
    }
    assert!(w.log.is_empty());
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteValid, &mut w, sim_world));
    w.clear = true;
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteValid, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBuildSiteClear, &mut w, sim_world));
    destroy(g, &mut w, sim_world);
}

#[test]
fn replacing_the_building_and_next_work() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    let n = UnitHandle::fixture(0x300);
    *w.unit(n) = EeUnitsBuildUnit { complex: Some(n), ..Default::default() };
    replace_unit(g, Some(B), Some(n), &mut w, sim_world);
    assert_eq!(get(g, sim_world).target, Held::Object(n));
    assert_eq!((w.refs[&B], w.refs[&n]), (0, 1));
    w.friendly = false;
    replace_unit(g, Some(n), Some(B), &mut w, sim_world);
    assert_eq!(get(g, sim_world).target, Held::None);
    destroy(g, &mut w, sim_world);
    // a farm nobody works: a gather goal
    let mut w = world();
    w.unit(B).unit_type = known::unit::B_FARM;
    let g = goal(&mut w, sim_world);
    w.commands.insert(W, EEUnitActionID::kActionTaskSmartCitizen);
    w.unit(W).shift_queued_build = true;
    w.queued = true;
    step(g, W, &mut w, sim_world);
    assert!(w.log.is_empty());
    w.queued = false;
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["new gather 100 0 false", "set goal 200 7777 0 0", "start 200 kActionMoveToResource"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn save_load_and_repair() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = goal(&mut w, sim_world);
    assert_eq!(save(g, SaveVersion::minor(254), &mut w, sim_world), 0);
    assert_eq!(w.file, ["u1000001", "b0", "b0", "i0", "b0", "f10.5", "f20.5", "f0", "f11.5", "f21.5", "f0"]);
    w.file.clear();
    assert_eq!(save(g, SaveVersion::minor(253), &mut w, sim_world), 0);
    assert_eq!(w.file.len(), 5);
    destroy(g, &mut w, sim_world);
    // a 0.253 save: the site from the building's position
    let l = w.fresh_goal();
    put(l, Build::empty(), sim_world);
    w.reads = vec![0x0100_0001, 1, 0, 5, 0];
    assert_eq!(load(l, SaveVersion::minor(253), &mut w, sim_world), 0);
    assert_eq!(get(l, sim_world).target, Held::Saved(0x0100_0001));
    assert_eq!(repair(l, SaveVersion::minor(253), &mut w, sim_world), 0);
    let b = get(l, sim_world);
    assert_eq!((b.target, b.player, b.node, b.first_tick_amount), (Held::Object(B), Some(P), Some(NODE), 5));
    assert!(b.worker_counted);
    assert_eq!(b.location, [10.5, 20.5, 0.0]);
    destroy(l, &mut w, sim_world);
    // a 0.254 save keeps the saved site; an old one (0.76) clears the count; a gone building: 3
    let l = w.fresh_goal();
    put(l, Build::empty(), sim_world);
    let f = |v: f32| i64::from(v.to_bits());
    w.reads = vec![0x0100_0001, 1, 0, 5, 0, f(3.0), f(4.0), f(0.0), f(4.0), f(5.0), f(0.0)];
    assert_eq!(load(l, SaveVersion::minor(254), &mut w, sim_world), 0);
    assert_eq!(repair(l, SaveVersion::minor(254), &mut w, sim_world), 0);
    assert_eq!(get(l, sim_world).location, [3.0, 4.0, 0.0]);
    destroy(l, &mut w, sim_world);
    let l = w.fresh_goal();
    put(l, Build::empty(), sim_world);
    w.reads = vec![0x0100_0099, 1, 0, 5, 0];
    assert_eq!(load(l, SaveVersion::minor(0x4c), &mut w, sim_world), 0);
    assert_eq!(repair(l, SaveVersion::minor(0x4c), &mut w, sim_world), 3);
    assert_eq!((get(l, sim_world).target, get(l, sim_world).worker_counted), (Held::None, false));
    destroy(l, &mut w, sim_world);
}
