use super::*;
use crate::units::rust_goal::*;
use std::collections::BTreeMap as Map;

/// Units by handle (their class and own fields, locations, tiles), the goals of each unit and a log.
#[derive(Default)]
struct World {
    log: Vec<String>,
    text: String,
    file: Vec<String>,
    reads: Vec<String>,
    classes: Map<UnitHandle, LoadClass>,
    units: Map<UnitHandle, LoadUnit>,
    locations: Map<UnitHandle, [f32; 3]>,
    tiles: Map<UnitHandle, (i64, i64)>,
    commands: Map<UnitHandle, EEUnitActionID>,
    goals: Map<UnitHandle, (GoalId, EEUnitGoalKind)>,
    refs: Map<UnitHandle, i64>,
    transport: bool,
    can_load: bool,
    blocked: bool,
    garrison_ok: bool,
    cargo_result: i64,
    upgrade: (bool, u16, bool),
    random: ee_base::random::RandomStream,
    animation: i64,
    same_player: bool,
    queued_kind: i64,
    next_goal: u32,
}
const C: UnitHandle = UnitHandle::fixture(0xc00);
const U1: UnitHandle = UnitHandle::fixture(0x100);
const U2: UnitHandle = UnitHandle::fixture(0x200);
const U3: UnitHandle = UnitHandle::fixture(0x300);

impl World {
    fn boarding_sample(&mut self, handle: UnitHandle, sim_world: &crate::World) -> Option<([f32; 3], Tile)> {
        let (x, y) = self.unit_tile(handle, sim_world);
        Some((self.unit_location(handle, sim_world), (x as i32, y as i32)))
    }

    pub(crate) fn find_unit(&mut self, id: u32, _complex: bool) -> Option<UnitHandle> {
        if id == u32::MAX || id == 0x0200_0099 {
            None
        } else {
            UnitHandle::from_u64(u64::from(id & 0xff_ffff) << 8)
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
        (u.raw() >> 8) as u32 | 0x0200_0000
    }
    fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
        self.tiles.get(&u).copied().unwrap_or((0, 0))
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

    fn unit_position(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
        [0.0; 3]
    }
    fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
        [x as f32 + 0.5, y as f32 + 0.5, 1.0]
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
    fn drop_path(&mut self, _u: UnitHandle) {}
    fn new_goal(&mut self, k: EEUnitGoalKind, a: bool, _sim_world: &mut crate::World) -> GoalId {
        self.log.push(format!("new goal {} {a}", k as u8));
        self.next_goal += 1;
        GoalId::fixture(self.next_goal)
    }
    fn file_open(&mut self) -> bool {
        true
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        self.file.push(format!("u{v}"));
        0
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.file.push(format!("i{v}"));
        0
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.file.push(format!("b{}", u8::from(v)));
        0
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        if self.reads.is_empty() {
            return 5;
        }
        *v = self.reads.remove(0)[1..].parse().unwrap();
        0
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        if self.reads.is_empty() {
            return 5;
        }
        *v = self.reads.remove(0)[1..].parse().unwrap();
        0
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        if self.reads.is_empty() {
            return 5;
        }
        *v = &self.reads.remove(0)[1..] == "1";
        0
    }
    fn append(&mut self, t: &str) {
        self.text.push_str(t);
    }
}

impl ManifestLinks for (&mut World, &mut crate::World) {
    fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
        self.0.find_unit(id, false)
    }
    fn install(&mut self, goal: GoalId, state: Load) {
        put_for(self.0, goal, state, self.1);
    }
    fn retain(&mut self, unit: UnitHandle) {
        self.0.reference(unit, self.1);
    }
    fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle) {
        add_unit(manifest.goal, manifest.kind, unit, self.0, self.1);
    }
}
impl LoadHost for World {
    fn restore_manifest(&mut self, goal: GoalId, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> i32 {
        ManifestKey { goal, kind }.link(state_or(self, goal, kind, sim_world), &mut (self, sim_world))
    }
    fn load_class(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> LoadClass {
        u.and_then(|u| self.classes.get(&u)).copied().unwrap_or_default()
    }
    fn load_unit(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> LoadUnit {
        u.and_then(|u| self.units.get(&u)).copied().unwrap_or_default()
    }
    fn unit_location(&mut self, u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
        self.locations.get(&u).copied().unwrap_or([0.0; 3])
    }
    fn boarding_line(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> Option<(Tile, Tile)> {
        state(self, goal, sim_world)?.boarding_line(unit, |handle| self.boarding_sample(handle, sim_world))
    }
    fn line_blocked(&mut self, f: Tile, t: Tile, _sim_world: &crate::World) -> bool {
        self.log.push(format!("line {f:?} {t:?}"));
        self.blocked
    }
    fn transport_kind(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
        i64::from(self.transport)
    }
    fn can_load(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> bool {
        self.log.push(format!("can load {c:x} {u:x}"));
        self.transport && self.can_load
    }
    fn boarding_location(
        &mut self,
        u: UnitHandle,
        c: UnitHandle,
        l: [f32; 3],
        out: &mut [f32; 3],
        _sim_world: &crate::World,
    ) {
        self.log.push(format!("boarding {u:x} {c:x} {l:?}"));
        *out = [l[0] + 1.0, l[1], l[2]];
    }
    fn pick_tile_near(&mut self, u: UnitHandle, c: UnitHandle, out: &mut [f32; 3], _sim_world: &crate::World) -> bool {
        self.log.push(format!("pick {u:x} {c:x}"));
        *out = [7.0, 7.0, 0.0];
        !self.blocked
    }
    fn rendezvous_tiles(
        &mut self,
        c: Option<UnitHandle>,
        units: &[UnitHandle],
        base: bool,
        tiles: &mut [Tile; 2],
        _sim_world: &crate::World,
    ) {
        let units: Vec<_> = units.iter().map(|unit| unit.raw()).collect();
        self.log.push(format!("rendezvous {c:x} {units:x?} {base}", c = UnitHandle::opt_u64(c)));
        *tiles = [(30, 31), (32, 33)];
    }
    fn center_offset(&mut self, _c: UnitHandle, p: &mut [f32; 2], _sim_world: &mut crate::World) {
        p[0] += 0.5;
        p[1] += 1.5;
    }
    fn garrison_plan(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (LoadClass, Option<(Option<ClassId>, bool)>) {
        let class = self.load_class(container, sim_world);
        self.log.push(format!("upgrade of {}", class.garrison_technology.raw()));
        let (node, upgrade, available) = self.upgrade;
        (class, node.then_some((Some(ClassId::new(upgrade)), available)))
    }
    fn contains_passenger(&mut self, u: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool {
        self.log.push(format!("goal of {u:x} false"));
        self.goals.get(&u).is_some_and(|&(goal, kind)| is_load(kind) && has_unit(goal, unit, sim_world))
    }
    fn remove_passenger(
        &mut self,
        u: UnitHandle,
        unit: UnitHandle,
        current_kind: Option<EEUnitGoalKind>,
        sim_world: &mut crate::World,
    ) {
        self.log.push(format!("goal of {u:x} {}", current_kind.is_some()));
        if let Some(&(goal, kind)) = self.goals.get(&u) {
            if current_kind.map_or_else(|| is_load(kind), |k| k == kind) {
                remove_unit(goal, unit, self, sim_world);
            }
        }
    }
    fn replacement(
        &mut self,
        _: UnitHandle,
        _: Option<UnitHandle>,
        check_queue: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Replacement {
        if check_queue.is_some() && self.queued_kind == EEUnitGoalKind::kGoalLoadGarrison as i64 {
            Replacement::ClearGarrison
        } else if self.same_player {
            Replacement::SamePlayer
        } else {
            Replacement::OtherPlayer
        }
    }
    fn clear_goals(&mut self, u: UnitHandle, i: i64, _sim_world: &mut crate::World) {
        self.log.push(format!("clear {u:x} {i}"));
    }
    fn holder(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> Option<UnitHandle> {
        None
    }
    fn deposit(&mut self, u: UnitHandle, c: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("deposit {u:x} {c:x}", c = UnitHandle::opt_u64(c)));
    }
    fn garrison_unit(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> bool {
        self.log.push(format!("garrison {c:x} {u:x}"));
        self.garrison_ok
    }
    fn load_cargo(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> i64 {
        self.log.push(format!("cargo {c:x} {u:x}"));
        self.cargo_result
    }
    fn carried(&mut self, c: UnitHandle, u: UnitHandle, garrison: bool, sim_world: &crate::World) -> bool {
        self.load_unit(Some(c), sim_world).hit_points > 0
            && if garrison { self.hit_points(u, sim_world) <= 0 } else { u == U1 }
    }
    fn play_sound(&mut self, u: UnitHandle, s: i64, _sim_world: &mut crate::World) {
        self.log.push(format!("sound {u:x} {s:#x}"));
    }
    fn loading_action(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<LoadingAction> {
        let load = state(self, goal, sim_world)?;
        let command = self.unit_command(unit, sim_world);
        if LoadingAction::waiting(command) {
            self.set_physics_action(unit, 3);
            self.log.push("read animation".into());
            return (!matches!(self.animation, 7 | 8))
                .then(|| LoadingAction::Animate(waiting_animation(self.random.generate(), || false)));
        }
        LoadingAction::prepare(
            load,
            command,
            |l| l.boarding_line(unit, |handle| self.boarding_sample(handle, sim_world)),
            |unit, index| {
                Some(crate::units::uu_body::Replacement {
                    unit: Some(unit),
                    class: crate::ids::UnitClassHandle::from_u64(index.raw().into()),
                    player: crate::ids::RecordedPlayer::from(crate::ids::PlayerId::GAIA),
                })
            },
        )
    }
    fn replace_class(&mut self, r: crate::units::uu_body::Replacement, _sim_world: &mut crate::World) {
        self.log.push(format!(
            "replace {:x} {}",
            crate::ids::UnitHandle::opt_u64(r.unit),
            crate::ids::UnitClassHandle::opt_u64(r.class) as i32
        ));
    }
    fn hit_points(&mut self, u: UnitHandle, _sim_world: &crate::World) -> i32 {
        self.units.get(&u).map_or(0, |x| x.hit_points)
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.file.push(format!("f{v}"));
        0
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        if self.reads.is_empty() {
            return 5;
        }
        *v = self.reads.remove(0)[1..].parse().unwrap();
        0
    }
}

fn world() -> World {
    let mut w = World { garrison_ok: true, animation: 3, next_goal: 0x9000, ..Default::default() };
    w.classes.insert(
        C,
        LoadClass {
            garrison_capacity: 5,
            transport_capacity: 10,
            garrison_technology: TechnologyId::new(77),
            unit_type: ClassId::new(0x29),
            tile_size: 3,
            load_range: 2.5,
            ..Default::default()
        },
    );
    w.units.insert(C, LoadUnit { hit_points: 100, garrison_count: 1, cargo_room: 4, ..Default::default() });
    for (u, x) in [(U1, 10.0f32), (U2, 11.0), (U3, 40.0)] {
        w.classes.insert(u, LoadClass { weight: 2, inner_sphere: 1.0, can_garrison: true, ..Default::default() });
        w.units.insert(u, LoadUnit { hit_points: 20, ..Default::default() });
        w.locations.insert(u, [x, 10.0, 0.0]);
        w.tiles.insert(u, (x as i64, 10));
    }
    w.locations.insert(C, [12.0, 10.0, 0.0]);
    w.tiles.insert(C, (12, 10));
    w
}

#[test]
fn container_departure_matches_the_order_generation_and_detaches_before_release() {
    use crate::units::dop_records::RecordUpdate;
    let mut w = crate::World::new();
    let active = w.goals_mut().alloc(EEUnitGoalKind::kGoalLoadTransport, false, 0);
    let current = w.goals_mut().alloc(EEUnitGoalKind::kGoalLoadGarrison, false, 0);
    for (id, kind) in [(active, EEUnitGoalKind::kGoalLoadTransport), (current, EEUnitGoalKind::kGoalLoadGarrison)] {
        let mut state = Load::empty(kind);
        state.units = vec![U1, U2];
        w.goals_mut().set_kind_state(id, GoalKind::Load(state.into()));
    }
    let mut container = Box::new(crate::world::Unit::new(true));
    container.complex.active_goal = Some(active);
    container.complex.goal_state = Some(current);
    let (_, handle) = w.units_mut().insert(container, false);
    let leave =
        |world: &mut crate::World, current_kind| RemovePassenger { unit: U1, current_kind }.apply(world, handle);
    assert!(matches!(leave(&mut w, Some(EEUnitGoalKind::kGoalLoadTransport)), GoalEffect::Done));
    assert!(contains_in(&w, current, U1));
    assert!(matches!(leave(&mut w, Some(EEUnitGoalKind::kGoalLoadGarrison)), GoalEffect::Release(U1)));
    assert!(!contains_in(&w, current, U1));
    assert!(contains_in(&w, active, U1));
    assert!(matches!(leave(&mut w, None), GoalEffect::Release(U1)));
    assert!(matches!(leave(&mut w, None), GoalEffect::Done));
    assert!(contains_in(&w, active, U2));
    w.goals_mut().remove(active);
    let replacement = w.goals_mut().alloc(EEUnitGoalKind::kGoalLoadTransport, false, 0);
    let mut state = Load::empty(EEUnitGoalKind::kGoalLoadTransport);
    state.units.push(U1);
    w.goals_mut().set_kind_state(replacement, GoalKind::Load(state.into()));
    assert!(matches!(leave(&mut w, None), GoalEffect::Done));
    assert!(contains_in(&w, replacement, U1));
}

#[test]
fn saved_manifest_retains_each_passenger_once_in_file_order() {
    use crate::units::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    let mut register = |saved| {
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.complex_unit = Some(key);
        world.unit_ids.register(saved, Some(handle));
        (key, handle)
    };
    let (ship_id, ship) = register(1);
    let (first_id, first) = register(2);
    let (second_id, second) = register(3);
    let kind = EEUnitGoalKind::kGoalLoadTransport;
    let goal = world.goals_mut().alloc(kind, false, 0);
    let mut load = Load::empty(kind);
    load.container = Held::Saved(1);
    load.unit_ids = vec![3, 84, 2, 3];
    world.goals_mut().set_kind_state(goal, GoalKind::Load(load.into()));
    let keys = [ship_id, first_id, second_id];
    let counts = keys.map(|id| world.units().holders(id).unwrap());
    assert_eq!(ManifestKey { goal, kind }.prepare_in(&mut world), 0);
    let load = state_in(&world, goal).unwrap();
    assert_eq!(load.container, Held::of(Some(ship)));
    assert_eq!(load.units, [second, first]);
    assert!(load.unit_ids.is_empty());
    assert_eq!(keys.map(|id| world.units().holders(id).unwrap()), counts.map(|count| count + 1));
}

#[test]
fn passenger_scan_refreshes_after_replacement_and_rejects_a_retired_goal() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadTransport, false, 0);
    for passengers in [vec![U2, U1], vec![U3]] {
        let mut load = Load::empty(EEUnitGoalKind::kGoalLoadTransport);
        load.units = passengers.clone();
        world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Load(load.into()));
        assert_eq!(passengers_in(&world, goal), passengers);
    }
    world.goals_mut().remove(goal);
    assert!(passengers_in(&world, goal).is_empty());
}

#[test]
fn load_order_reads_one_manifest_and_ignores_retired_goals() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadGarrison, false, 0);
    let mut load = Load::empty(EEUnitGoalKind::kGoalLoadGarrison);
    load.valid = true;
    load.unit_tile = (-7, 14);
    world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Load(load.into()));
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| order_fields(&owner, goal, sim_world)),
        (true, -7, 14)
    );
    owner.0.lock().unwrap().goals_mut().remove(goal);
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| order_fields(&owner, goal, sim_world)),
        (false, 0, 0)
    );
}

#[test]
fn manifest_edits_preserve_saved_ids_and_reference_order() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let goal = GoalId::fixture(0x5050);
    let mut initial = Load::empty(EEUnitGoalKind::kGoalLoadTransport);
    initial.unit_ids = vec![111, 222];
    put(goal, initial, sim_world);
    add_unit(goal, EEUnitGoalKind::kGoalLoadTransport, U1, &mut w, sim_world);
    add_unit(goal, EEUnitGoalKind::kGoalLoadTransport, U1, &mut w, sim_world);
    add_unit(goal, EEUnitGoalKind::kGoalLoadTransport, U2, &mut w, sim_world);
    assert_eq!(w.refs[&U1], 1);
    let original = get(goal, sim_world).unwrap();
    assert!(Arc::ptr_eq(&original, &get(goal, sim_world).unwrap()));
    remove_unit(goal, U1, &mut w, sim_world);
    assert_eq!(original.units, [U1, U2]);
    assert!(!Arc::ptr_eq(&original, &get(goal, sim_world).unwrap()));
    remove_unit(goal, U1, &mut w, sim_world);
    assert_eq!(w.refs[&U1], 0);
    assert_eq!(get(goal, sim_world).unwrap().units, vec![U2]);
    clear_units(goal, &mut w, sim_world);
    assert_eq!(w.refs[&U2], 0);
    let l = get(goal, sim_world).unwrap();
    assert!(l.units.is_empty());
    assert_eq!(l.unit_ids, vec![111, 222]);
    destroy(goal, &mut w, sim_world);
}

#[test]
fn creation_of_both_kinds() {
    let sim_world = &mut crate::World::new();
    // a garrison: the entrance point, (1.2 x 3)^2, a capitol with no upgrade node is valid at its capacity
    let mut w = world();
    let g = GoalId::fixture(0x5001);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1, U2], &mut w, sim_world);
    let l = get(g, sim_world).unwrap();
    assert_eq!((l.container_tile, l.unit_tile), ((12, 10), (12, 10)));
    assert_eq!(l.destination, [12.5, 11.5, 0.0]);
    assert_eq!(l.distance, (3.0f32 * 1.2f32) * (3.0f32 * 1.2f32));
    assert_eq!((l.valid, l.upgrade_number(), l.cost), (true, 0, 5));
    assert_eq!((w.refs[&C], w.refs[&U1], w.refs[&U2]), (1, 1, 1));
    // the upgrade node: the class taken, valid only when available
    w.upgrade = (true, 55, false);
    let g2 = GoalId::fixture(0x5002);
    create(g2, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[], &mut w, sim_world);
    let l = get(g2, sim_world).unwrap();
    assert_eq!((l.valid, l.upgrade_number(), l.cost), (false, 55, 0));
    // a small building: at least 2 (2 x 2)
    w.classes.get_mut(&C).unwrap().tile_size = 1;
    w.upgrade = (true, 56, true);
    let g3 = GoalId::fixture(0x5003);
    create(g3, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1], &mut w, sim_world);
    let l = get(g3, sim_world).unwrap();
    assert_eq!((l.distance, l.valid, l.upgrade_number(), l.cost), (4.0, true, 56, 5));
    // a transport: its class's tiles, ceil((2.5 + 0.5)^2) = 9; no units: the base rule, the range alone
    let t = GoalId::fixture(0x5004);
    w.log.clear();
    create(t, EEUnitGoalKind::kGoalLoadTransport, Some(C), &[U1, U2], &mut w, sim_world);
    assert_eq!(w.log, ["rendezvous c00 [100, 200] false"]);
    let l = get(t, sim_world).unwrap();
    assert_eq!((l.container_tile, l.unit_tile, l.distance, l.destination), ((30, 31), (32, 33), 9.0, [0.0; 3]));
    let t2 = GoalId::fixture(0x5005);
    w.log.clear();
    create(t2, EEUnitGoalKind::kGoalLoadTransport, Some(C), &[], &mut w, sim_world);
    assert_eq!(w.log, ["rendezvous c00 [] true"]);
    assert_eq!(get(t2, sim_world).unwrap().distance, 7.0);
    for x in [g, g2, g3, t, t2] {
        destroy(x, &mut w, sim_world);
    }
    assert!(w.refs.values().all(|r| *r == 0));
}

#[test]
fn a_garrison_order_without_a_building_has_no_meeting_point() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = GoalId::fixture(0x5001);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, None, &[], &mut w, sim_world);
    assert_eq!(*get(g, sim_world).unwrap(), Load { distance: 4.0, ..Load::empty(EEUnitGoalKind::kGoalLoadGarrison) });
    assert!(w.refs.values().all(|r| *r == 0));
    destroy(g, &mut w, sim_world);
}

#[test]
fn the_unit_list_the_copy_and_the_texts() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = GoalId::fixture(0x5101);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1, U1, U2], &mut w, sim_world);
    assert_eq!(get(g, sim_world).unwrap().units, [U1, U2]);
    let mut io = EeUnitsGoalIo::default();
    body(
        GoalAction::LoadAddUnit,
        EEUnitGoalKind::kGoalLoadGarrison,
        g,
        GoalArgs::Unit(Some(U3)),
        &mut io,
        &mut w,
        sim_world,
    );
    assert_eq!(get(g, sim_world).unwrap().units, [U1, U2, U3]);
    // the base goal's answers the classes keep: Suits true (a replaced building's goal follows it), 6 attempts
    assert_eq!(
        body(
            GoalAction::Suits,
            EEUnitGoalKind::kGoalLoadGarrison,
            g,
            GoalArgs::Unit(Some(U2)),
            &mut io,
            &mut w,
            sim_world
        ),
        1
    );
    assert_eq!(
        body(
            GoalAction::MaxPathAttempts,
            EEUnitGoalKind::kGoalLoadTransport,
            g,
            GoalArgs::None,
            &mut io,
            &mut w,
            sim_world
        ),
        6
    );
    let fields = get(g, sim_world).unwrap();
    assert_eq!((fields.container(), fields.container_tile, fields.unit_tile), (Some(C), (12, 10), (12, 10)));
    assert_eq!(load_unit_tile(crate::units::rust_goal::TEST_GOAL_OWNER, g, sim_world), [12, 10]);
    assert!(is_valid(crate::units::rust_goal::TEST_GOAL_OWNER, g, sim_world));
    // the copy: everything referenced again, the destination the container tile
    let copy = clone_order(&get(g, sim_world).unwrap(), true, &mut w, sim_world);
    let c = get(copy, sim_world).unwrap();
    assert_eq!((c.units.len(), c.destination, c.cost, c.valid), (3, [12.0, 10.0, 0.0], 5, true));
    assert_eq!((w.refs[&C], w.refs[&U1]), (2, 2));
    // the checksum: the destination's bits, 3 units, the tiles, the id, the distance's bits, valid, cost, upgrade
    let l = get(g, sim_world).unwrap();
    let mut want = 12.5f32.to_bits().wrapping_add(11.5f32.to_bits()).wrapping_add(3);
    want = want.wrapping_add(12 + 10 + 12 + 10).wrapping_add(0x0200_000c).wrapping_add(l.distance.to_bits());
    want = want.wrapping_add(1 + 5);
    assert_eq!(checksum(g, &mut w, sim_world), i64::from(want as i32));
    w.text.clear();
    debug_line(g, &mut w, sim_world);
    assert_eq!(w.text, "Load Garrison");
    w.text.clear();
    dump(g, &mut w, sim_world);
    assert!(w.text.starts_with(
        "OUT OF SYNCH DUMP:  EEUGLoadGarrison - Garrison upgrade is 0\n\
         OUT OF SYNCH DUMP:  EEUGLoadGarrison - Garrison Cost is 5\n\
         OUT OF SYNCH DUMP:  EEUGLoadGarrison - Is Valid is 1\n\
         OUT OF SYNCH DUMP:  EEUGLoadContainer - Actual Destination X: 12.500000\n"
    ));
    assert!(w.text.contains("Container Unit ID is #0200000c\n"));
    assert!(w.text.ends_with("Minimum Loading Distance Squared is 12.960001\n"));
    destroy(g, &mut w, sim_world);
    destroy(copy, &mut w, sim_world);
    assert!(w.refs.values().all(|r| *r == 0));
}

#[test]
fn steps_triggers_and_loading() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let t = GoalId::fixture(0x5201);
    w.transport = true;
    w.can_load = true;
    create(t, EEUnitGoalKind::kGoalLoadTransport, Some(C), &[U1, U2, U3], &mut w, sim_world);
    // loadable: 10 -> 12 (4 <= 9) with a clear line; U3 is too far (784)
    w.log.clear();
    assert!(is_loadable(t, U1, &mut w, sim_world));
    assert_eq!(w.log, ["line (10, 10) (12, 10)"]);
    assert!(!is_loadable(t, U3, &mut w, sim_world));
    // the triggers
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerGoalIsLoadContainer, &mut w, sim_world));
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerContainerInRange, &mut w, sim_world));
    assert!(!evaluate(t, C, EEUnitTriggerID::kTriggerContainerInRange, &mut w, sim_world));
    assert!(evaluate(t, U1, EVENT_CARRIED, &mut w, sim_world));
    assert!(!evaluate(t, U2, EVENT_CARRIED, &mut w, sim_world));
    assert!(!evaluate(t, U1, EEUnitTriggerID::kTriggerContainerIsFull, &mut w, sim_world));
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerMoreLoadableUnitsToPickUp, &mut w, sim_world));
    assert!(!evaluate(t, U1, EEUnitTriggerID::kTriggerExtraLoadableUnitsBumped, &mut w, sim_world));
    assert!(!evaluate(t, U1, EEUnitTriggerID::kTriggerContainerIsDead, &mut w, sim_world));
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerContainerHasLostGoal, &mut w, sim_world));
    w.goals.insert(C, (t, EEUnitGoalKind::kGoalLoadTransport));
    assert!(!evaluate(t, U1, EEUnitTriggerID::kTriggerContainerHasLostGoal, &mut w, sim_world));
    // the rendezvous: (10 - 32)^2 + (10 - 33)^2 > 1
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerHaveNotReachedRendezvousPoint, &mut w, sim_world));
    assert!(evaluate(t, U1, EEUnitTriggerID::kTriggerUnitFacingNotRequired, &mut w, sim_world));
    // the destinations: the container its tile; a loadable unit stays; another boards at the class's spot
    let mut out = [0.0f32; 3];
    w.log.clear();
    destination(t, C, &mut out, &mut w, sim_world);
    assert_eq!(out, [30.5, 31.5, 1.0]);
    destination(t, U1, &mut out, &mut w, sim_world);
    assert_eq!(out, [10.0, 10.0, 0.0]);
    destination(t, U3, &mut out, &mut w, sim_world);
    assert_eq!(out, [33.5, 33.5, 1.0]);
    assert_eq!(get(t, sim_world).unwrap().destination, out);
    assert_eq!(w.log.last().unwrap(), "tell 300 [33.5, 33.5, 1.0]");
    // Reject distant units before tracing. A blocked line keeps the passenger listed.
    w.commands.insert(U3, EEUnitActionID::kActionLoadIntoContainer);
    w.log.clear();
    step(t, U3, &mut w, sim_world);
    assert!(w.log.is_empty());
    w.commands.insert(U1, EEUnitActionID::kActionLoadIntoContainer);
    w.blocked = true;
    step(t, U1, &mut w, sim_world);
    assert_eq!(w.log, ["line (10, 10) (12, 10)"]);
    assert!(has_unit(t, U1, sim_world));
    w.blocked = false;
    // the load: the unit leaves the container's own goal, boards, the sound
    w.log.clear();
    step(t, U1, &mut w, sim_world);
    assert_eq!(w.log, ["line (10, 10) (12, 10)", "goal of c00 true", "cargo c00 100", "sound c00 0x183"]);
    assert!(!has_unit(t, U1, sim_world), "the container's goal (this one) dropped it");
    // refused: idle
    w.cargo_result = CARGO_REFUSED;
    add_unit(t, EEUnitGoalKind::kGoalLoadTransport, U1, &mut w, sim_world);
    w.goals.clear();
    w.log.clear();
    step(t, U1, &mut w, sim_world);
    assert_eq!(w.log[2..], ["cargo c00 100".to_string(), "start 100 kActionIdle".to_string()]);
    // giving up: off both goals; waiting: the animation by the draw
    w.commands.insert(U2, EEUnitActionID::kActionCannotReachContainer);
    step(t, U2, &mut w, sim_world);
    assert!(!has_unit(t, U2, sim_world));
    w.commands.insert(U3, EEUnitActionID::kActionWaitForTransport);
    w.log.clear();
    w.random.set_seed(1);
    step(t, U3, &mut w, sim_world);
    assert_eq!(w.log, ["physics 300 3", "read animation", "animation 300 7"]);
    assert_eq!(w.random.seed(), ee_base::random::URandom::new(1).next_in_series());
    w.random.set_seed(8000);
    w.log.clear();
    step(t, U3, &mut w, sim_world);
    assert_eq!(w.log, ["physics 300 3", "read animation", "animation 300 8"]);
    let seed = w.random.seed();
    assert_eq!(seed, ee_base::random::URandom::new(8000).next_in_series());
    for animation in [7, 8] {
        w.animation = animation;
        w.log.clear();
        step(t, U3, &mut w, sim_world);
        assert_eq!(w.log, ["physics 300 3", "read animation"]);
        assert_eq!(w.random.seed(), seed);
    }
    // bumped when full
    w.units.get_mut(&C).unwrap().cargo_room = 0;
    w.commands.insert(U3, EEUnitActionID::kActionBumpExtraLoadableUnits);
    step(t, U3, &mut w, sim_world);
    assert_eq!(get(t, sim_world).unwrap().units.len(), 0);
    destroy(t, &mut w, sim_world);
    assert!(w.refs.values().all(|r| *r == 0));

    // a garrison: cost met idles; the upgrade replaces the building; its triggers
    let g = GoalId::fixture(0x5202);
    w.upgrade = (true, 61, true);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1], &mut w, sim_world);
    w.commands.insert(U1, EEUnitActionID::kActionLoadIntoContainer);
    w.log.clear();
    step(g, U1, &mut w, sim_world);
    assert_eq!(
        w.log,
        ["line (10, 10) (12, 10)", "goal of c00 true", "deposit 100 c00", "garrison c00 100", "sound c00 0x86"]
    );
    w.garrison_ok = false;
    w.log.clear();
    step(g, U1, &mut w, sim_world);
    assert_eq!(w.log[3..], ["garrison c00 100".to_string(), "start 100 kActionIdle".to_string()]);
    w.commands.insert(C, EEUnitActionID::kActionGarrisonUpgrade);
    w.log.clear();
    step(g, C, &mut w, sim_world);
    assert_eq!(w.log, ["replace c00 61"]);
    assert!(!evaluate(g, U1, EEUnitTriggerID::kTriggerContainerInRange, &mut w, sim_world), "upgrading");
    w.commands.insert(C, EEUnitActionID::kActionInvalid);
    assert!(evaluate(g, U1, EEUnitTriggerID::kTriggerContainerInRange, &mut w, sim_world));
    assert!(!evaluate(g, U1, EEUnitTriggerID::kTriggerGarrisonCostMet, &mut w, sim_world));
    assert!(evaluate(g, U1, EEUnitTriggerID::kTriggerGoalIsLoadGarrison, &mut w, sim_world));
    assert!(!evaluate(g, U1, EEUnitTriggerID::kTriggerNoMoreWaypoints, &mut w, sim_world));
    assert!(!evaluate(g, U1, EVENT_CARRIED, &mut w, sim_world));
    // the start: a living unit
    w.log.clear();
    start(g, U1, &mut w, sim_world);
    w.units.get_mut(&U1).unwrap().hit_points = 0;
    start(g, U1, &mut w, sim_world);
    assert_eq!(w.log, ["start 100 kActionPrepareToMove"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn replacing_units() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let t = GoalId::fixture(0x5301);
    create(t, EEUnitGoalKind::kGoalLoadTransport, Some(C), &[U1, U2], &mut w, sim_world);
    // another player: the listed unit is only dropped
    replace_unit(t, Some(U1), Some(U3), None, &mut w, sim_world);
    assert_eq!(get(t, sim_world).unwrap().units, [U2]);
    w.same_player = true;
    replace_unit(t, Some(U2), Some(U1), None, &mut w, sim_world);
    assert_eq!(get(t, sim_world).unwrap().units, [U1]);
    replace_unit(t, Some(C), Some(UnitHandle::fixture(0xd00)), None, &mut w, sim_world);
    assert_eq!(get(t, sim_world).unwrap().container, Held::Object(UnitHandle::fixture(0xd00)));
    destroy(t, &mut w, sim_world);
    // the garrison: a unit whose next goal is a garrison clears it instead
    let g = GoalId::fixture(0x5302);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1], &mut w, sim_world);
    w.queued_kind = EEUnitGoalKind::kGoalLoadGarrison as i64;
    w.log.clear();
    replace_unit(g, Some(C), Some(UnitHandle::fixture(0xd00)), Some(U1), &mut w, sim_world);
    assert_eq!(w.log, ["clear 100 1"]);
    assert_eq!(get(g, sim_world).unwrap().container, Held::Object(C));
    w.queued_kind = -1;
    w.tiles.insert(UnitHandle::fixture(0xd00), (50, 60));
    replace_unit(g, Some(C), Some(UnitHandle::fixture(0xd00)), Some(U1), &mut w, sim_world);
    let l = get(g, sim_world).unwrap();
    assert_eq!((l.container, l.container_tile), (Held::Object(UnitHandle::fixture(0xd00)), (50, 60)));
    destroy(g, &mut w, sim_world);
    assert_eq!(w.refs[&C], 0);
    assert!(w.refs.values().all(|r| *r == 0));
}

#[test]
fn save_load_repair_by_version() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let g = GoalId::fixture(0x5401);
    create(g, EEUnitGoalKind::kGoalLoadGarrison, Some(C), &[U1, U2], &mut w, sim_world);
    assert_eq!(save(g, &mut w, sim_world), 0);
    assert_eq!(
        w.file,
        [
            "u33554444",
            "u2",
            "u33554433",
            "u33554434",
            "f12.960001",
            "f12.5",
            "f11.5",
            "f0",
            "i12",
            "i10",
            "i12",
            "i10",
            "i5",
            "i0",
            "b1"
        ]
    );
    let other = GoalId::fixture(0x5402);
    put(other, Load::empty(EEUnitGoalKind::kGoalLoadGarrison), sim_world);
    w.reads = w.file.clone();
    assert_eq!(load(other, EEUnitGoalKind::kGoalLoadGarrison, SaveVersion::minor(0x10c), &mut w, sim_world), 0);
    assert!(w.reads.is_empty());
    assert_eq!(repair(other, EEUnitGoalKind::kGoalLoadGarrison, &mut w, sim_world), 0);
    let (a, b) = (get(g, sim_world).unwrap(), get(other, sim_world).unwrap());
    assert_eq!(a, b);
    // before 0.221: one point (floored) for both tiles, then the destination
    let old = GoalId::fixture(0x5403);
    put(old, Load::empty(EEUnitGoalKind::kGoalLoadTransport), sim_world);
    w.reads = ["u33554444", "u1", "u33554433", "f4", "f-2.5", "f7.25", "f1", "f2", "f3"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(load(old, EEUnitGoalKind::kGoalLoadTransport, SaveVersion::minor(0xdc), &mut w, sim_world), 0);
    let l = get(old, sim_world).unwrap();
    assert_eq!((l.container_tile, l.unit_tile, l.destination), ((-3, 7), (-3, 7), [1.0, 2.0, 3.0]));
    assert_eq!(l.unit_ids, [0x0200_0001]);
    // a container gone: 3, none, the ids forgotten
    let gone = GoalId::fixture(0x5404);
    put(gone, Load::empty(EEUnitGoalKind::kGoalLoadTransport), sim_world);
    w.reads =
        ["u33554585", "u0", "f1", "f0", "f0", "f0", "i0", "i0", "i0", "i0"].iter().map(|s| s.to_string()).collect();
    assert_eq!(load(gone, EEUnitGoalKind::kGoalLoadTransport, SaveVersion::minor(0x10c), &mut w, sim_world), 0);
    assert_eq!(repair(gone, EEUnitGoalKind::kGoalLoadTransport, &mut w, sim_world), 3);
    assert_eq!(get(gone, sim_world).unwrap().container, Held::None);
    // a short file: the failing status
    w.reads = vec!["u33554444".into()];
    assert_eq!(load(gone, EEUnitGoalKind::kGoalLoadTransport, SaveVersion::minor(0x10c), &mut w, sim_world), 5);
    for x in [g, other, old, gone] {
        destroy(x, &mut w, sim_world);
    }
}
