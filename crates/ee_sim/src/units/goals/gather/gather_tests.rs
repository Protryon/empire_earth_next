use super::*;
use crate::units::build::tests::{world, World, B, P, W};
use crate::units::rust_goal::*;

fn change(goal: GoalId, f: impl FnOnce(&mut Gather), sim_world: &mut crate::World) {
    let mut g = get(goal, sim_world);
    f(&mut g);
    put(goal, g, sim_world);
}

const R: UnitHandle = UnitHandle::fixture(0x300);
const R2: UnitHandle = UnitHandle::fixture(0x400);
const S2: UnitHandle = UnitHandle::fixture(0x500);

#[test]
fn stopping_reads_the_current_resource_and_resuming_preserves_its_replacement() {
    use crate::units::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let gather = Gather { resource: Held::Object(R), waiting: true, ..Gather::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().complex.current_physics_action = 6;
    assert_eq!((Stop::ReadResource, goal, unit).prepare_in(&mut world), Some(R));
    assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 0);
    assert_eq!(state_in(&world, goal), gather);
    let replacement = Gather { resource: Held::Object(R2), ..gather };
    world.goals_mut().set_kind_state(goal, GoalKind::Gather(replacement));
    world.units_mut().get_mut(key).unwrap().complex.current_physics_action = 4;
    (Stop::Resume, goal, unit).prepare_in(&mut world);
    assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 0);
    assert_eq!(state_in(&world, goal), Gather { waiting: false, gathering: true, ..replacement });
}

#[test]
fn path_activation_uses_the_last_waypoint_on_the_worker() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let gather = Gather { waiting: true, waiting_area: [3., 4., 2.], ..Gather::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.waypoints = Some(Box::<crate::units::waypoints::EeUnitsWaypoints>::default());
    let (key, unit) = world.units_mut().insert(worker, true);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    for (point, reached) in [([3., 4., 0.], true), ([3., 6., 0.], false)] {
        session.0.lock().unwrap().units_mut().get_mut(key).unwrap().waypoints.as_mut().unwrap().add(point, [0.; 3]);
        host.path_taken(goal, unit, &mut session.0.lock().unwrap());
        assert_eq!(session.0.lock().unwrap().goals().get(goal).unwrap().is_active, reached);
    }
}

#[test]
fn reservation_updates_the_original_gather_goal_even_if_the_unit_has_left_its_group() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let gather = Gather { resource: Held::Object(R), ..Gather::empty() };
    world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
    let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    let point = [5.5, 7.5, 1.0];
    Destination::Gather(goal).reserve(&mut host, unit, point, &mut session.0.lock().unwrap());
    assert_eq!(
        host.world_owner().update(|sim_world| state_for(host.world_owner(), goal, sim_world)),
        Gather { destination: point, ..gather }
    );
}

#[test]
fn finishing_after_reentry_resets_the_active_path_and_preserves_the_original_order_links() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let gather = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let next = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    for id in [gather, next] {
        let g = world.goals_mut().get_mut(id).unwrap();
        g.path_attempts = 5;
        g.state =
            GoalKind::Gather(Gather { resource: Held::Object(R2), gathering: true, waiting: true, ..Gather::empty() });
    }
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.active_goal = Some(next);
    let (_, unit) = world.units_mut().insert(u, false);
    ResetPath(Some(gather)).apply(&mut world, unit);
    let original = world.goals().get(gather).unwrap();
    assert_eq!(original.path_attempts, 5);
    assert!(matches!(&original.state,GoalKind::Gather(g) if g.resource==Held::Object(R2)&&g.waiting&&!g.gathering));
    let active = world.goals().get(next).unwrap();
    assert_eq!(active.path_attempts, 0);
    assert!(matches!(&active.state,GoalKind::Gather(g) if g.gathering));
    world.goals_mut().remove(gather);
    ResetPath(Some(gather)).apply(&mut world, unit);
    assert!(world.goals().get(gather).is_none());
}

#[test]
fn resource_lookup_is_scoped_to_the_goal_arena() {
    let mut world = crate::World::new();
    let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let goal = id;
    assert_eq!(resource_of_in(&world, goal), None);
    for (resource, expected) in [(Held::Saved(42), None), (Held::Object(R), Some(R)), (Held::None, None)] {
        let gather = Gather { resource, ..Gather::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
        assert_eq!(resource_of_in(&world, goal), expected);
        assert_eq!(resource_of_in(&crate::World::new(), goal), None);
    }
    world.goals_mut().remove(id);
    assert_eq!(resource_of_in(&world, goal), None);
}

fn knob(w: &World, name: &str) -> i64 {
    w.knobs.get(name).copied().unwrap_or(0)
}

impl GatherHost for World {
    fn change_link(&mut self, goal: GoalId, link: GatherLink, new: Option<UnitHandle>, sim_world: &mut crate::World) {
        if let GatherLink::ReplaceStorage(old) = link {
            let s = state(self, goal, sim_world).storage.object();
            let Some(old) = old.filter(|_| s == old) else { return };
            if self.build_unit(new, sim_world).player == self.build_unit(s, sim_world).player {
                let new = new.expect("the replacement");
                Edit::Storage(Held::Object(new)).apply_for(self, goal, sim_world);
                self.reference(new, sim_world);
            } else {
                Edit::Storage(Held::None).apply_for(self, goal, sim_world);
            }
            self.dereference(old, sim_world);
            return;
        }
        let g = state(self, goal, sim_world);
        let (old, edit) = match link {
            GatherLink::Resource => (g.resource.object(), Edit::Resource(Held::of(new))),
            _ => (g.storage.object(), Edit::Storage(Held::of(new))),
        };
        if let Some(old) = old {
            self.dereference(old, sim_world);
        }
        edit.apply_for(self, goal, sim_world);
        if let Some(new) = new {
            self.reference(new, sim_world);
        }
    }
    fn install_gather(
        &mut self,
        goal: GoalId,
        resource: Option<UnitHandle>,
        storage: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let mut g = Gather::empty();
        g.resource = Held::of(resource);
        g.storage = Held::of(storage);
        put_for(self, goal, g, sim_world);
        for unit in [resource, storage].into_iter().flatten() {
            self.reference(unit, sim_world);
        }
        if let Some(at) = resource.or(storage) {
            let (x, y) = self.unit_tile(at, sim_world);
            let d = self.tile_location(x, y, sim_world);
            Edit::InitialPoint(d).apply_for(self, goal, sim_world);
        }
    }

    fn farm_tile(&mut self, f: UnitHandle, n: UnitHandle, _sim_world: &crate::World) -> (i32, i32) {
        self.log.push(format!("farm tile {f:x} {n:x}"));
        (7, 8)
    }
    fn resource_spot(&mut self, _u: UnitHandle, r: UnitHandle, out: &mut [f32; 3], _sim_world: &crate::World) -> bool {
        if knob(self, "spot") as u64 == r.raw_u64() {
            *out = [1.0, 2.0, 3.0];
            return true;
        }
        false
    }
    fn next_resource(
        &mut self,
        _u: UnitHandle,
        r: Option<UnitHandle>,
        k: ResourceType,
        passed: &[UnitHandle],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.log.push(format!("next resource {r:x} {} {}", k.raw(), passed.len(), r = UnitHandle::opt_u64(r)));
        UnitHandle::from_u64(knob(self, "next") as u64)
    }
    fn find_storage(&mut self, _u: UnitHandle, n: bool, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        self.log.push(format!("find storage {n}"));
        UnitHandle::from_u64(knob(self, "storage") as u64)
    }
    fn free_tile(&mut self, _u: UnitHandle, s: UnitHandle, out: &mut [f32; 3], _sim_world: &crate::World) -> bool {
        if knob(self, "free") as u64 == s.raw_u64() {
            *out = [4.0, 5.0, 6.0];
            return true;
        }
        false
    }
    fn tile_height(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> f32 {
        2.5
    }
    fn at_resource_spot(&mut self, _u: UnitHandle, _r: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        true
    }
    fn next_farm(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("next farm {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
    }
    fn storage_search(
        &mut self,
        _u: UnitHandle,
        _command: EEUnitActionID,
        _sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        match knob(self, "search") {
            -1 => None,
            s => Some(UnitHandle::from_u64(s as u64)),
        }
    }
    fn gather_spot(&mut self, _u: UnitHandle, _r: Option<UnitHandle>, _sim_world: &crate::World) -> Option<[f32; 3]> {
        (knob(self, "gather spot") != 0).then_some([30.5, 40.5, 1.0])
    }
    fn begin_gathering(&mut self, u: UnitHandle, r: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("begin {u:x} {r:x}"));
    }
    fn deposit_load(&mut self, u: UnitHandle, s: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("deposit load {u:x} {s:x}", s = UnitHandle::opt_u64(s)));
    }
    fn next_tree(
        &mut self,
        _u: UnitHandle,
        _r: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        UnitHandle::from_u64(knob(self, "tree") as u64)
    }
    fn build_farms(&mut self, u: UnitHandle, g: GoalId, sim_world: &mut crate::World) {
        self.log.push(format!("build farms {u:x}"));
        // the C++ sets the storage through the goal's accessor
        set_storage(g, Some(S2), self, sim_world);
    }
    fn hunt(&mut self, unit: UnitHandle, (goal, r): (GoalId, UnitHandle), sim_world: &mut crate::World) -> bool {
        crate::units::rust_goal::GoalHost::set_physics_action(self, unit, 0);
        let a = self.goal_arg(goal, sim_world);
        self.log.push(format!("hunt {r:x} {a}"));
        knob(self, "hunt") != 0
    }
    fn set_gathered(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("gathered {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
    }
    fn gather_room(
        &mut self,
        u: UnitHandle,
        _r: Option<UnitHandle>,
        arrival: Option<Arrival>,
        sim_world: &mut crate::World,
    ) -> bool {
        if arrival.is_some() {
            self.set_gathered(u, None, sim_world);
        }
        let room = knob(self, "room") != 0;
        let Some(arrival) = arrival else { return room };
        if room && arrival.near(self.unit(u).location, get(arrival.goal, sim_world).waiting_area) {
            return true;
        }
        Edit::Wait.apply(arrival.goal, sim_world);
        false
    }
    fn path_taken(&mut self, goal: GoalId, _unit: UnitHandle, sim_world: &mut crate::World) {
        let active = match get(goal, sim_world).path_end([30.5, 40.5, 0.0], |_| false) {
            PathEnd::Active(flag) => flag,
            PathEnd::Resource(_) => true,
        };
        self.log.push(format!("active {active}"));
    }
    fn restore_target(
        &mut self,
        goal: GoalId,
        target: SavedTarget,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let (id, c) = target.request();
        let live = self.find_unit(id, c);
        let handle = if live.is_some() {
            live
        } else if id == 0x0100_0004 && !c {
            Some(R2)
        } else {
            None
        };
        target.link(handle).apply_for(self, goal, sim_world);
        handle
    }
    fn at_resource(&mut self, _u: UnitHandle, _r: UnitHandle, _sim_world: &mut crate::World) -> bool {
        true
    }
    fn at_storage(&mut self, _u: UnitHandle, _s: UnitHandle, _sim_world: &crate::World) -> bool {
        false
    }
    fn line_to_unit_blocked(&mut self, _u: UnitHandle, t: UnitHandle, _sim_world: &crate::World) -> bool {
        t == B
    }
    fn accessible(&mut self, _u: UnitHandle, _r: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        true
    }
    fn path_length(&mut self, _u: UnitHandle, t: (i32, i32), _sim_world: &mut crate::World) -> f32 {
        if t == (5, 6) {
            10000.0
        } else {
            3.0
        }
    }
    fn gather_work(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(format!("work {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
    }
    fn naval_search(
        &mut self,
        _u: UnitHandle,
        _goal: GoalId,
        _sim_world: &mut crate::World,
    ) -> (i64, Option<UnitHandle>) {
        (knob(self, "naval"), Some(R2))
    }
    fn reset_active_path(&mut self, u: UnitHandle, finished: Option<GoalId>, sim_world: &mut crate::World) {
        self.log.push(format!("reset path {u:x}"));
        if let Some(goal) = finished {
            Edit::Finish.apply(goal, sim_world);
        }
    }
}

/// The house B as the storage, a stone mine R at (5, 6) of size 2 with 40 left.
fn gather_world() -> World {
    let mut w = world();
    *w.unit(R) = EeUnitsBuildUnit {
        complex: Some(R),
        tile_size: 2,
        category: EEUnitCategory::kUnitCategoryAirplane,
        tile_x: 5,
        tile_y: 6,
        resource_type: ResourceType::STONE,
        resource_amount: 40,
        valid: true,
        ..Default::default()
    };
    *w.unit(R2) = EeUnitsBuildUnit {
        complex: Some(R2),
        tile_x: 9,
        tile_y: 9,
        resource_type: ResourceType::WOOD,
        ..Default::default()
    };
    *w.unit(S2) = EeUnitsBuildUnit { complex: Some(S2), player: Some(P), ..Default::default() };
    w
}

fn goal(w: &mut World, sim_world: &mut crate::World) -> GoalId {
    let g = w.fresh_goal();
    create(g, Some(R), Some(B), w, sim_world);
    g
}

#[test]
fn last_resource_release_keeps_old_link_until_resume() {
    use crate::units::goal_obj::GoalMutation;
    let mut w = crate::World::new();
    let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let (_, old) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (key, next) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let before = w.units().holders(key).unwrap();
    Edit::Resource(Held::of(Some(old))).apply_in(w.goals_mut(), goal);
    let change = ChangeLink { goal, link: GatherLink::Resource, unit: Some(next), resumed: false };
    assert_eq!(change.prepare_in(&mut w).unwrap().unit, Some(old));
    assert_eq!(state_in(&w, goal).handles(), (Some(old), None));
    assert_eq!(w.units().holders(key), Some(before));
    Edit::Wait.apply_in(w.goals_mut(), goal);
    assert!(ChangeLink { resumed: true, ..change }.prepare_in(&mut w).is_none());
    assert_eq!(state_in(&w, goal).handles(), (Some(next), None));
    assert!(state_in(&w, goal).waiting);
    assert_eq!(w.units().holders(key), Some(before + 1));
}

#[test]
fn initial_gather_retains_both_roles_and_uses_the_active_tile() {
    use crate::units::goal_obj::GoalMutation;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.terrain.create_flat_mesh(8, 8);
    map.rts.size = 16;
    map.reserve_tiles(1);
    map.reset_grid(16 * 16);
    let (slot, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(8, 8, Some(slot));
    w.install_map(map);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.tile_xy = Some([8, 8]);
    let (key, unit) = w.units_mut().insert(u, false);
    let before = w.units().holders(key).unwrap();
    for (resource, inc) in [(None, 1), (Some(unit), 3)] {
        let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        NewGather { goal, resource, storage: Some(unit) }.prepare_in(&mut w);
        let Some(GoalKind::Gather(g)) = w.goals().kind_state(goal) else { panic!("missing gather") };
        assert_eq!(g.handles(), (resource, Some(unit)));
        assert_eq!(g.destination, [8.5, 8.5, 0.]);
        assert_eq!(g.waiting_area, g.destination);
        assert_eq!(w.units().holders(key), Some(before + inc));
    }
}

#[test]
fn creation_copy_texts_and_checksum() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    let s = get(g, sim_world);
    assert_eq!((s.resource, s.storage), (Held::Object(R), Held::Object(B)));
    assert_eq!((s.destination, s.waiting_area), ([5.0, 6.0, 0.0], [5.0, 6.0, 0.0]));
    assert_eq!((w.refs[&R], w.refs[&B]), (1, 1));
    change(g, |s| s.gathering = true, sim_world);
    let mut io = EeUnitsGoalIo::default();
    body(GoalAction::Clone, g, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
    let copy = io.goal.unwrap();
    assert_eq!(get(copy, sim_world), get(g, sim_world));
    assert_eq!(w.refs[&R], 2);
    debug_line(g, &mut w, sim_world);
    assert_eq!(w.text, "gather(uid 3, at 5,6, type 4, amount 40):");
    w.text.clear();
    dump(g, &mut w, sim_world);
    assert!(w.text.starts_with("OUT OF SYNCH DUMP:  EEUGGather - Waiting Area X: 5.000000\n"));
    assert!(w.text.contains("Resource Target ID: #01000003\n"));
    assert!(w.text.contains("Storage Target ID: #01000001\n"));
    let expected = (5.0f32.to_bits() as i32)
        .wrapping_mul(2)
        .wrapping_add((6.0f32.to_bits() as i32).wrapping_mul(2))
        .wrapping_add(0x0100_0003 + 0x0100_0001 + 1);
    assert_eq!(checksum(g, &mut w, sim_world), i64::from(expected));
    assert_eq!(start_action(get(g, sim_world)), EEUnitActionID::kActionMoveToWaitingArea);
    destroy(copy, &mut w, sim_world);
    destroy(g, &mut w, sim_world);
    assert_eq!((w.refs[&R], w.refs[&B]), (0, 0));
}

#[test]
fn live_gather_field_edits_preserve_previous_updates() {
    let sim_world = &mut crate::World::new();
    let goal = crate::units::goal_obj::goal_new(EEUnitGoalKind::kGoalGather, false, sim_world);
    Edit::Resource(Held::Object(R)).apply(goal, sim_world);
    Edit::Storage(Held::Object(B)).apply(goal, sim_world);
    assert_eq!(gather_units(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world), (Some(R), Some(B)));
    put(goal, Gather::empty(), sim_world);
    assert_eq!(gather_units(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world), (None, None));
    crate::units::goal_obj::dealloc(goal, sim_world);
}

#[test]
fn path_end_checks_only_the_current_destination() {
    let mut g = Gather {
        waiting: true,
        waiting_area: [1., 1., 5.],
        gathering: true,
        resource: Held::Object(R),
        storage: Held::Object(B),
        ..Gather::empty()
    };
    assert!(matches!(g.path_end([1., 1., 0.], |_| unreachable!()), PathEnd::Active(true)));
    assert!(matches!(g.path_end([1., 1., 4.], |_| unreachable!()), PathEnd::Active(false)));
    g.waiting = false;
    assert!(matches!(g.path_end([1.; 3], |_| unreachable!()), PathEnd::Resource(R)));
    g.resource = Held::None;
    assert!(matches!(g.path_end([1.; 3], |_| unreachable!()), PathEnd::Active(false)));
    g.gathering = false;
    assert!(matches!(g.path_end([1.; 3], |storage| storage == B), PathEnd::Active(true)));
}

#[test]
fn early_gather_reads_preserve_fields_and_exclude_callback_first_operations() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    let mut io = EeUnitsGoalIo::default();
    let before = get(g, sim_world);
    assert_eq!(before.handles(), (Some(R), Some(B)));
    assert_eq!((before.gathering, before.waiting), (false, false));
    assert_eq!(
        body(
            GoalAction::Evaluate,
            g,
            GoalArgs::Event(Some(W), EEUnitTriggerID::kTriggerStorageFound),
            &mut io,
            &mut w,
            sim_world
        ),
        1
    );
    for action in [GoalAction::Step, GoalAction::PathTaken, GoalAction::Load, GoalAction::Save] {
        assert!(GatherRead::for_action(action).is_none());
    }
    destroy(g, &mut w, sim_world);
}

#[test]
fn steps() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    w.commands.insert(W, EEUnitActionID::kActionFindStorage);
    w.knobs.insert("search", -1);
    step(g, W, &mut w, sim_world);
    assert_eq!(get(g, sim_world).storage, Held::Object(B));
    w.knobs.insert("search", S2.raw_u64() as i64);
    step(g, W, &mut w, sim_world);
    assert_eq!(get(g, sim_world).storage, Held::Object(S2));
    assert_eq!((w.refs[&B], w.refs[&S2]), (0, 1));
    w.commands.insert(W, EEUnitActionID::kActionFindNewResource);
    w.knobs.insert("next", R2.raw_u64() as i64);
    step(g, W, &mut w, sim_world);
    assert_eq!(get(g, sim_world).resource, Held::Object(R2));
    assert_eq!(w.log.last().unwrap(), "next resource 300 4 0");
    w.log.clear();
    w.commands.insert(W, EEUnitActionID::kActionMoveToStorage);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["physics 200 0", "build farms 200"]);
    w.commands.insert(W, EEUnitActionID::kActionMoveToResource);
    w.knobs.insert("tree", R.raw_u64() as i64);
    step(g, W, &mut w, sim_world);
    let s = get(g, sim_world);
    assert_eq!((s.resource, s.gathering, s.waiting), (Held::Object(R), true, false));
    w.log.clear();
    w.commands.insert(W, EEUnitActionID::kActionWaitForOpenPosition);
    w.knobs.insert("naval", 3);
    step(g, W, &mut w, sim_world);
    assert!(!get(g, sim_world).gathering);
    w.knobs.insert("naval", 0);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["start 200 kActionIdle"]);
    w.log.clear();
    w.commands.insert(W, EEUnitActionID::kActionNotifyWaitingCitizen);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["gathered 200 0", "reset path 200"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn approaching_a_farm_rechecks_the_waiting_area_after_release() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.unit_type = known::unit::B_FARM;
    world.unit_classes_mut().insert(class, fields);
    let mut farm = Box::new(crate::world::Unit::new(false));
    farm.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    farm.unit.unit_class = Some(class);
    let (_, r) = world.units_mut().insert(farm, false);
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (_, unit) = world.units_mut().insert(worker, true);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let arrival = Arrival { goal, center: [12., 0.] };
    Edit::WaitingArea([30., 0., 0.]).apply_in(world.goals_mut(), goal);
    crate::units::step::UnitStep::for_tick(&mut world, unit).acquire_resource(Some(r));
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &owner);
    // A trigger sees this worker using the only slot. Arrival drops its
    // own claim before checking the same farm.
    assert!(!host.gather_room(unit, Some(r), None, &mut owner.0.lock().unwrap()));
    assert!(host.gather_room(unit, Some(r), Some(arrival), &mut owner.0.lock().unwrap()));
    let mut world = owner.0.into_inner().unwrap();
    assert_eq!(world.units_mut().resource_users(r), 0);
    assert!(world.units().get_by_handle(unit).unwrap().complex.gathered_resource.is_none());
    Edit::WaitingArea([15., 0., 0.]).apply_in(world.goals_mut(), goal);
    assert!(!arrival.approach(&mut world, unit, Some(r)));
    assert!(state_in(&world, goal).waiting);
}

#[test]
fn arriving_at_the_resource() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    w.commands.insert(W, EEUnitActionID::kActionMoveToWaitingArea);
    // no gather spot: idle
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["physics 200 0", "start 200 kActionIdle"]);
    w.log.clear();
    // a spot and room; the gatherer at (9.5, 20.5) is 14 tiles off the mine's centre (6, 7), nearer than the spot
    w.knobs.insert("gather spot", 1);
    w.knobs.insert("room", 1);
    step(g, W, &mut w, sim_world);
    assert_eq!(get(g, sim_world).waiting_area, [30.5, 40.5, 1.0]);
    assert_eq!(w.log, ["physics 200 0", "gathered 200 0", "start 200 kActionMoveToResource"]);
    w.log.clear();
    // no room: it waits
    w.knobs.insert("room", 0);
    step(g, W, &mut w, sim_world);
    assert!(get(g, sim_world).waiting && !get(g, sim_world).gathering);
    assert_eq!(location(get(g, sim_world)), [5.0, 6.0, 0.0]);
    // an animal is hunted
    w.log.clear();
    w.unit(R).family = known::family::ANIMAL;
    w.knobs.insert("hunt", 1);
    step(g, W, &mut w, sim_world);
    assert_eq!(w.log, ["physics 200 0", "hunt 300 true"]);
    destroy(g, &mut w, sim_world);
}

#[test]
fn destinations() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    // dropping off: the free tile by the storage
    w.knobs.insert("free", B.raw_u64() as i64);
    let mut out = [0.0; 3];
    destination(g, W, &mut out, &mut w, sim_world);
    assert_eq!(out, [4.0, 5.0, 6.0]);
    assert_eq!(get(g, sim_world).destination, out);
    // gathering wood with no spot: the next resource, which has one
    change(g, |s| s.gathering = true, sim_world);
    w.unit(R).resource_type = ResourceType::WOOD;
    w.knobs.insert("next", R2.raw_u64() as i64);
    w.knobs.insert("spot", R2.raw_u64() as i64);
    destination(g, W, &mut out, &mut w, sim_world);
    assert_eq!(out, [1.0, 2.0, 3.0]);
    assert_eq!(get(g, sim_world).resource, Held::Object(R2));
    // a farm: the tile nearest the gatherer
    w.unit(R2).unit_type = known::unit::B_FARM;
    destination(g, W, &mut out, &mut w, sim_world);
    assert_eq!(out, [7.5, 8.5, 3.0]);
    assert!(w.log.contains(&"farm tile 400 200".to_string()));
    // nothing: the gatherer's tile at its height
    change(
        g,
        |s| {
            s.gathering = false;
            s.storage = Held::None;
        },
        sim_world,
    );
    destination(g, W, &mut out, &mut w, sim_world);
    assert_eq!(out, [9.0, 20.0, 2.5]);
    change(g, |s| s.storage = Held::Object(B), sim_world);
    destroy(g, &mut w, sim_world);
}

#[test]
fn triggers_and_the_path() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerBlockedByWall, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerResourceCapacityEmpty, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerResourceCapacityFilled, &mut w, sim_world));
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerResourceDepleted, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerResourceInRange, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerStorageFound, &mut w, sim_world));
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerStorageDestroyed, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerGoalIsStorage, &mut w, sim_world));
    assert!(!evaluate(g, W, EEUnitTriggerID::kTriggerCannotPathToTarget, &mut w, sim_world));
    change(g, |s| s.gathering = true, sim_world);
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerCannotPathToTarget, &mut w, sim_world));
    assert!(evaluate(g, W, EEUnitTriggerID::kTriggerUnitFacingNotRequired, &mut w, sim_world));
    w.path_taken(g, W, sim_world);
    change(
        g,
        |s| {
            s.gathering = false;
            s.waiting = true;
            s.waiting_area = [30.5, 40.5, 2.0];
        },
        sim_world,
    );
    w.path_taken(g, W, sim_world);
    change(g, |s| s.waiting = false, sim_world);
    w.path_taken(g, W, sim_world);
    assert_eq!(w.log, ["active true", "active true", "active false"]);
    // the storage taken over by another player: dropped
    replace_unit(g, Some(B), Some(S2), &mut w, sim_world);
    assert_eq!(get(g, sim_world).storage, Held::Object(S2));
    w.unit(R2).player = Some(crate::ids::PlayerHandle::fixture(0x51));
    replace_unit(g, Some(S2), Some(R2), &mut w, sim_world);
    assert_eq!(get(g, sim_world).storage, Held::None);
    assert_eq!((w.refs[&B], w.refs[&S2]), (0, 0));
    destroy(g, &mut w, sim_world);
}

#[test]
fn save_load_and_repair() {
    let sim_world = &mut crate::World::new();
    let mut w = gather_world();
    let g = goal(&mut w, sim_world);
    assert_eq!(save(g, SaveVersion::minor(272), &mut w, sim_world), 0);
    assert_eq!(w.file, ["u1000003", "u1000001", "b0", "f5", "f6", "f0", "b0", "f5", "f6", "f0"]);
    destroy(g, &mut w, sim_world);
    // the resource gone from the world: its loaded ghost; the storage found
    let l = w.fresh_goal();
    put(l, Gather::empty(), sim_world);
    let f = |v: f32| i64::from(v.to_bits());
    w.reads = vec![0x0100_0004, 0x0100_0001, 1, f(1.0), f(2.0), f(3.0), 0, f(4.0), f(5.0), f(6.0)];
    assert_eq!(load(l, &mut w, sim_world), 0);
    assert_eq!(repair(l, &mut w, sim_world), 0);
    let s = get(l, sim_world);
    assert_eq!((s.resource, s.storage, s.gathering), (Held::Object(R2), Held::Object(B), true));
    assert_eq!((s.waiting_area, s.destination), ([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]));
    destroy(l, &mut w, sim_world);
    // no resource saved: the flags cleared, the storage kept
    let l = w.fresh_goal();
    put(l, Gather::empty(), sim_world);
    w.reads = vec![i64::from(u32::MAX), 0x0100_0001, 1, 0, 0, 0, 1, 0, 0, 0];
    assert_eq!(load(l, &mut w, sim_world), 0);
    assert_eq!(repair(l, &mut w, sim_world), 0);
    let s = get(l, sim_world);
    assert_eq!((s.resource, s.storage, s.gathering, s.waiting), (Held::None, Held::Object(B), false, false));
    destroy(l, &mut w, sim_world);
    assert_eq!(w.refs[&B], 0);
}

#[test]
fn a_farmer_knows_its_farm_in_range_once_it_has_turned_to_it() {
    use crate::world::{Map, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 12;
    map.reserve_tiles(1);
    map.reset_grid(144);
    let (slot, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(6, 6, Some(slot));
    let class = crate::ids::ClassId::new(1);
    let mut farm_class = UnitClass::new();
    farm_class.fields.unit_type = known::unit::B_FARM;
    world.unit_classes_mut().insert(class, farm_class);
    let [(worker, _), (farm, handle)] = [None, Some(class)].map(|class| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.tile_xy = Some([6, 6]);
        unit.rts.is_valid = true;
        unit.unit.unit_class = class;
        world.units_mut().insert(unit, true)
    });
    let m = &mut world.units_mut().get_mut(worker).unwrap().physical_model.location.m;
    [m[0][3], m[1][3]] = [6.25, 6.75];
    let resource = handle;
    map.tile_mut(6, 6).unwrap().add_unit_raw(resource);
    world.install_map(map);
    world.set_standalone_rate(1, 1.);
    let gather = Gather { resource: Held::Object(resource), ..Gather::empty() };
    let known = |world: &crate::World, gather: Gather| {
        gather.known_answer(world, world.units().get(worker).unwrap(), EEUnitTriggerID::kTriggerResourceInRange)
    };
    assert_eq!(known(&world, gather), None, "it has yet to turn");
    world.units_mut().get_mut(worker).unwrap().turn([0.25, -0.25]);
    assert_eq!(known(&world, gather), Some(true));
    world.units_mut().get_mut(worker).unwrap().rts.tile_xy.get_or_insert_default()[0] = 5;
    assert_eq!(known(&world, gather), Some(false), "off the farm");
    world.units_mut().get_mut(worker).unwrap().rts.tile_xy.get_or_insert_default()[0] = 6;
    world.units_mut().get_mut(farm).unwrap().rts.is_valid = false;
    assert_eq!(known(&world, gather), Some(false), "the farm is gone");
    assert_eq!(known(&world, Gather::empty()), Some(false));
}
