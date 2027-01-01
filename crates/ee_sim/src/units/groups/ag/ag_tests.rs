//! ag.rs' tests over a mock world: groups, units and goals as plain records, every world call logged in order (the
//! statements the C++ bodies made).

use super::*;
use crate::game_ids::TerrainType;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
struct MockGroup {
    units: Vec<UnitHandle>,
    goal: Option<GoalId>,
    action: EEUnitActionID,
    queued: bool,
    moves_together: bool,
    special: bool,
    values: [f32; 17],
}

#[derive(Clone, Copy, Default)]
struct MockGoal {
    kind: Option<EEUnitGoalKind>,
    location: [f32; 3],
    fields: LocationFields,
    target: Option<UnitHandle>,
    storage: Option<UnitHandle>,
    resource: Option<UnitHandle>,
    unload_ok: bool,
    suits: bool,
    convert: bool,
}

#[derive(Default)]
struct Mock {
    groups: BTreeMap<crate::ids::GroupId, MockGroup>,
    units: BTreeMap<UnitHandle, EeUnitsAgUnit>,
    goals: BTreeMap<GoalId, MockGoal>,
    slots: Vec<Slot>,
    next: u64,
    log: Vec<String>,
    plan_reads: std::cell::Cell<usize>,
    replacement: Option<UnitHandle>,
    disable_on_action: Option<UnitHandle>,
    remove_effect: Option<fn(&mut Mock, UnitHandle)>,
    can_attack: bool,
    convert_on_check: Option<GoalId>,
    can_get_to: bool,
    can_take: bool,
    seen: bool,
    tile: Option<(f32, TerrainType)>,
}

impl Mock {
    fn new() -> Self {
        Mock {
            next: 1000,
            can_attack: true,
            can_get_to: true,
            tile: Some((1.0, TerrainType::LAND)),
            ..Default::default()
        }
    }
    fn obj(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
    fn group_of(
        &mut self,
        units: &[UnitHandle],
        goal: impl Into<Option<GoalId>>,
        action: EEUnitActionID,
    ) -> crate::ids::GroupId {
        let goal = goal.into();
        let g = crate::ids::GroupId::from_parts(self.obj() as u32, 1);
        self.groups.insert(g, MockGroup { units: units.to_vec(), goal, action, ..Default::default() });
        g
    }
    fn soldier(&mut self, x: f32, y: f32) -> UnitHandle {
        let u = UnitHandle::from_u64(self.obj()).unwrap();
        let s = EeUnitsAgUnit {
            class_obj: Some(UnitClassHandle::fixture(500)),
            hit_points: 10,
            commandable: 1,
            is_built: 1,
            location: [x, y, 0.0],
            tile: Some((x as i32, y as i32)),
            tile_height: 0.0,
            velocity: 1.0,
            max_velocity: 1.0,
            class_max_velocity: 1.0,
            attack: 3.0,
            category: EEUnitCategory::kUnitCategoryResource,
            unit_type: ClassId::new(0x10),
            formation_slot: 99,
            ..Default::default()
        };
        self.units.insert(u, s);
        u
    }
    fn goal(&mut self, g: MockGoal) -> GoalId {
        let id = GoalId::fixture(self.obj() as u32);
        self.goals.insert(id, g);
        id
    }
    fn set(&mut self, u: UnitHandle, f: impl FnOnce(&mut EeUnitsAgUnit)) {
        f(self.units.get_mut(&u).unwrap())
    }
    fn say(&mut self, s: String) {
        self.log.push(s)
    }
    fn has(&self, s: &str) -> bool {
        self.log.iter().any(|l| l == s)
    }
}

impl AgRecords for Mock {
    fn live_handle(&self, id: u32) -> Option<UnitHandle> {
        self.replacement.or(UnitHandle::from_u64(id.into()))
    }
    fn cast_target(&self, order: CastOrder) -> (Option<crate::ids::TechNodeId>, Option<UnitHandle>) {
        (crate::ids::TechNodeId::tagged(order.technology.raw() as u64), self.live_handle(order.target))
    }

    fn group(&self, g: crate::ids::GroupId) -> EeUnitsAgGroup {
        let m = &self.groups[&g];
        let kind = m.goal.and_then(|goal| self.goals[&goal].kind);
        EeUnitsAgGroup {
            goal: m.goal,
            goal_kind: kind,
            action: m.action,
            count: m.units.len() as u32,
            speed: m.values[0],
            queued: m.queued as u8,
            moves_together: m.moves_together as u8,
            special_attack: m.special as u8,
        }
    }
    fn group_unit(&self, g: crate::ids::GroupId, i: u32) -> Option<UnitHandle> {
        self.groups[&g].units.get(i as usize).copied()
    }
    fn unit(&self, u: impl UnitHandleKey) -> EeUnitsAgUnit {
        u.key().and_then(|u| self.units.get(&u)).copied().unwrap_or_default()
    }
    fn queued_goal(&self, _u: UnitHandle, _q: u32) -> Option<GoalId> {
        None
    }
    fn can_take(&self, _storage: UnitHandle, _t: crate::game_ids::ResourceType) -> bool {
        self.can_take
    }
    fn nearest_footprint(&self, _u: UnitHandle, target: UnitHandle) -> (i32, i32) {
        let t = self.units[&target];
        {
            let (x, y) = t.tile_or_far();
            (x - 1, y)
        }
    }
    fn has_tile(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0
    }
    fn tile_at(&self, _p: [f32; 3]) -> Option<(f32, TerrainType)> {
        self.tile
    }
    fn can_attack_class(&self, _u: UnitHandle, _c: Option<UnitClassHandle>) -> bool {
        self.can_attack
    }
    fn num_cargo(&self, _u: UnitHandle) -> u32 {
        1
    }
    fn tile_units(&self, x: i32, y: i32) -> Vec<UnitHandle> {
        let on = |u: &EeUnitsAgUnit| u.tile == Some((x, y)) && u.tile_size > 1;
        self.units.iter().filter(|(_, u)| on(u)).map(|(&unit, _)| unit).collect()
    }
    fn passable_by(&self, _o: UnitHandle, _b: UnitHandle) -> bool {
        false
    }
    fn can_cast(
        &self,
        u: UnitHandle,
        _spell: (Option<crate::ids::CalamityClassHandle>, Option<crate::ids::TechNodeId>),
    ) -> bool {
        self.units[&u].power >= 5
    }
    fn location_fields(&self, goal: Option<GoalId>) -> LocationFields {
        self.goals[&goal.unwrap()].fields
    }
    fn goal_b1c(&self, goal: Option<GoalId>) -> bool {
        self.goals[&goal.unwrap()].fields.b1c
    }
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        self.goals[&goal.unwrap()].target
    }
    fn is_convert_attack(&self, goal: Option<GoalId>) -> bool {
        self.goals[&goal.unwrap()].convert
    }
    fn heal_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        self.goals[&goal.unwrap()].target
    }
    fn gather_targets(&self, goal: Option<GoalId>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
        let record = self.goals.get(&goal?)?;
        (record.kind == Some(EEUnitGoalKind::kGoalGather)).then_some((record.resource, record.storage))
    }
    fn has_action(&self, class: Option<UnitClassHandle>, action: EEUnitActionID) -> bool {
        class == Some(UnitClassHandle::fixture(99)) && action == EEUnitActionID::kActionGetNextPatrolPoint
    }
    fn patrol_point(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        self.goals[&goal.unwrap()].target
    }
}

impl AgHost for Mock {
    fn next_departure(
        &mut self,
        walk: &mut FilterWalk,
        groups: &mut SplitGroups,
        sim_world: &mut crate::World,
    ) -> Option<(UnitHandle, Departure)> {
        self.plan_reads.set(self.plan_reads.get() + 1);
        let (unit, call) = walk.next(self, groups)?;
        if matches!(call, Departure::HoldAttacker) {
            self.say(format!("ref {unit}"));
        }
        if !matches!(call, Departure::CheckRange { .. }) {
            self.remove(walk.group, unit, sim_world);
        }
        Some((unit, call))
    }
    fn advance_plan(&mut self, plan: &mut Plan, _sim_world: &mut crate::World) {
        self.plan_reads.set(self.plan_reads.get() + 1);
        let location = plan.prepare(self, false, |m, _, _| m.can_get_to);
        if let Some((goal, unload)) = location {
            if unload {
                self.groups.get_mut(&plan.group).unwrap().moves_together = true;
            }
            plan.location = Some(self.goals[&goal.unwrap()].location);
        }
    }
    fn remove(&mut self, g: crate::ids::GroupId, u: UnitHandle, _sim_world: &mut crate::World) {
        self.groups.get_mut(&g).unwrap().units.retain(|&x| x != u);
        self.say(format!("remove {g_id} {u}", g_id = g.index()));
        if let Some(effect) = self.remove_effect.take() {
            effect(self, u);
        }
    }
    fn finish(&mut self, g: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.say(format!("finish {g_id}", g_id = g.index()));
    }
    fn request_all_paths(&mut self, g: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.say(format!("paths {g_id}", g_id = g.index()));
    }
    fn request_paths(&mut self, g: crate::ids::GroupId, units: &[UnitHandle], _sim_world: &mut crate::World) {
        let units: Vec<_> = units.iter().map(|unit| unit.raw()).collect();
        self.say(format!("paths {g_id} {units:?}", g_id = g.index()));
    }
    fn send_command(&mut self, g: crate::ids::GroupId, marker: PlannerMarker, _sim_world: &mut crate::World) {
        let (target, command) = marker.shown();
        let target = UnitHandle::opt_u64(target);
        self.say(format!("send {g_id} {target} {effect:#x}", effect = command.effect(), g_id = g.index()));
    }
    fn arrange(
        &mut self,
        g: crate::ids::GroupId,
        center: [f32; 3],
        facing: FormationFacing,
        scan: &mut FormationScan,
        _sim_world: &mut crate::World,
    ) -> Option<FormationStep> {
        if let Some(held) = scan.held_aircraft(self, g, center, facing) {
            return Some(held);
        }
        let first = *self.groups[&g].units.first()?;
        let yaw = match facing {
            FormationFacing::Current => None,
            FormationFacing::Location(goal) => Some(self.location_fields(goal).yaw),
            FormationFacing::Unload(_) => {
                let u = &self.units[&first];
                Some(unload_heading((10, 20), u.tile_or_far()))
            }
        };
        self.say(format!("arrange {g_id} {center:?} {yaw:?}", g_id = g.index()));
        let group = &self.groups[&g];
        let members = group
            .units
            .iter()
            .map(|&unit| {
                let s = &self.units[&unit];
                FormationMember {
                    unit,
                    location: s.location,
                    position: s.location,
                    max_velocity: s.class_max_velocity,
                    inner_sphere: s.inner_sphere,
                    range: 0.,
                }
            })
            .collect();
        Some(FormationStep::Ready(Arrangement {
            slots: self.slots.clone(),
            members,
            speed: group.values[0],
            moves_together: group.moves_together,
        }))
    }
    fn join_split(
        &mut self,
        groups: &mut SplitGroups,
        unit: UnitHandle,
        route: SplitRoute,
        _sim_world: &mut crate::World,
    ) {
        assert!(!self.groups[&groups.parent].units.contains(&unit), "remove from parent before split admission");
        let Some(split) = groups.destination(self, unit, route) else { return };
        let group = *split.get_or_insert_with(|| {
            let group = crate::ids::GroupId::from_parts(self.obj() as u32, 1);
            self.groups.insert(group, MockGroup::default());
            self.say(format!("new group {group_id}", group_id = group.index()));
            group
        });
        self.groups.get_mut(&group).unwrap().units.push(unit);
    }
    fn launch(&mut self, g: crate::ids::GroupId, order: crate::units::ag::SplitOrder, sim_world: &mut crate::World) {
        let crate::units::ag::SplitOrder { group: ng, goal, action, marker } = order;
        let goal = match goal {
            SplitGoal::Move { point, aim } => {
                self.say(format!("formation {ng_id} {g_id}", ng_id = ng.index(), g_id = g.index()));
                let leader = self.unit(first_unit(self, ng)).location;
                self.new_location(SplitGoal::movement(point, aim, leader), sim_world)
            }
            SplitGoal::Attack { target, inherit } => {
                if inherit {
                    self.say(format!("formation {ng_id} {g_id}", ng_id = ng.index(), g_id = g.index()));
                }
                let first = first_unit(self, ng);
                let id =
                    self.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), target, ..Default::default() });
                let (first, target) = (UnitHandle::opt_u64(first), UnitHandle::opt_u64(target));
                self.say(format!("new attack {id} {first} {target}", id = GoalId::tag(id)));
                id
            }
        };
        let queued = self.group(g).queued != 0;
        let (target, command) = marker.shown();
        let target = UnitHandle::opt_u64(target);
        self.say(format!(
            "launch {g_id} {ng_id} goal {goal} {queued} {action:?} {target} {effect:#x}",
            effect = command.effect(),
            ng_id = ng.index(),
            g_id = g.index(),
            goal = GoalId::tag(goal)
        ));
    }
    fn clear_goal_queue(&mut self, u: UnitHandle, q: u32, _sim_world: &mut crate::World) {
        self.say(format!("clear queue {u} {q}"));
    }
    fn clear_goals(&mut self, u: UnitHandle, q: u32, _sim_world: &mut crate::World) {
        self.say(format!("clear goals {u} {q}"));
    }
    fn queue_goal(&mut self, u: UnitHandle, QueueEntry { goal, index: q }: QueueEntry, _sim_world: &mut crate::World) {
        self.say(format!("queue {u} {goal} {q}", goal = GoalId::tag(goal)));
    }
    fn set_flight_goal(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) -> EEUnitActionID {
        self.set_goal(unit, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
        EEUnitActionID::kActionIdle
    }
    fn set_goal(&mut self, u: UnitHandle, QueueEntry { goal, index: q }: QueueEntry, _sim_world: &mut crate::World) {
        self.say(format!("set goal {u} {goal} {q}", goal = GoalId::tag(goal)));
    }
    fn queue_add(&mut self, u: UnitHandle, QueueEntry { goal, index: q }: QueueEntry, _sim_world: &mut crate::World) {
        self.say(format!("add {u} {goal} {q}", goal = GoalId::tag(goal)));
    }
    fn add_time(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.say(format!("time {u}"));
    }
    fn act(&mut self, u: UnitHandle, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.say(format!("act {u} {action:?}"));
        if let Some(next) = self.disable_on_action.take() {
            self.set(next, |s| s.commandable = 0);
        }
    }
    fn squadron(
        &mut self,
        u: UnitHandle,
        goal: Option<GoalId>,
        flag: bool,
        queued: bool,
        _sim_world: &mut crate::World,
    ) {
        self.say(format!("squadron {u} {goal} {flag} {queued}", goal = GoalId::tag(goal)));
    }
    fn clear_gathered(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.say(format!("ungather {u}"));
    }
    fn set_special_attack(&mut self, u: UnitHandle, v: bool, _sim_world: &mut crate::World) {
        self.say(format!("special {u} {v}"));
    }
    fn place_member(
        &mut self,
        u: UnitHandle,
        slot: Slot,
        group: &EeUnitsAgGroup,
        (index, rank): (u32, i32),
        sim_world: &mut crate::World,
    ) -> (FormationPlace, Option<GoalId>) {
        assert_eq!(slot.unit, Some(u));
        let place = FormationPlace::read(self, u, group, index);
        self.say(format!("place {u} {:?} {rank}", place.slot));
        let goal = place.location(slot).map(|l| self.new_location(l, sim_world));
        (place, goal)
    }
    fn can_convert(&mut self, _u: UnitHandle, _t: UnitHandle, _sim_world: &mut crate::World) -> bool {
        if let Some(goal) = self.convert_on_check.take() {
            self.goals.get_mut(&goal).unwrap().convert = true;
        }
        true
    }
    fn seen_by(&mut self, _t: Option<UnitHandle>, _p: Option<PlayerHandle>, _sim_world: &crate::World) -> bool {
        self.seen
    }
    fn can_priest_convert(&mut self, _u: UnitHandle, _t: UnitHandle, _sim_world: &mut crate::World) -> bool {
        true
    }
    fn dereference(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.say(format!("deref {u}"));
    }
    fn rect_closest(&mut self, r: Rect, p: [f32; 2]) -> [f32; 2] {
        [p[0].clamp(r.left, r.right), p[1].clamp(r.top, r.bottom)]
    }
    fn clone_for_yard(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (Option<GoalId>, bool) {
        let append = self.queued_goal(unit, 2).is_some();
        (self.clone_goal(Some(goal), sim_world), append)
    }
    fn clone_goal(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) -> Option<GoalId> {
        let g = self.goals[&goal.unwrap()];
        let c = self.goal(g);
        self.say(format!("clone {goal} {c}", c = GoalId::tag(c), goal = GoalId::tag(goal)));
        Some(c)
    }
    fn delete_goal(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
        self.say(format!("delete {goal}", goal = GoalId::tag(goal)));
    }
    fn new_location(&mut self, l: NewLocation, _sim_world: &mut crate::World) -> GoalId {
        let g =
            self.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalLocation), location: l.point, ..Default::default() });
        self.say(format!(
            "new location {g} {:?} {} {} {} {} {}",
            l.point,
            l.b1c,
            l.forced,
            l.face,
            l.yaw,
            l.group_state,
            g = GoalId::tag(g)
        ));
        g
    }
    fn new_unload(&mut self, u: UnitHandle, [x, y]: [i32; 2], _sim_world: &mut crate::World) -> GoalId {
        let ok = self.goals.values().any(|g| g.unload_ok);
        let g = self.goal(MockGoal {
            kind: Some(EEUnitGoalKind::kGoalUnloadTransport),
            unload_ok: ok,
            ..Default::default()
        });
        self.say(format!("new unload {g} {u} {x} {y}", g = GoalId::tag(g)));
        g
    }
    fn can_unload_at_destination(&mut self, goal: GoalId, _sim_world: &mut crate::World) -> bool {
        self.goals[&goal].unload_ok
    }
    fn prepare_formation_goal(
        &mut self,
        goal: GoalId,
        behind: bool,
        carrier: Option<(UnitHandle, u32)>,
        _sim_world: &mut crate::World,
    ) -> bool {
        if !behind {
            self.say(format!("b1d {goal}", goal = GoalId::tag(goal)));
        } else if self.goals.get(&goal).is_some_and(|g| g.kind == Some(EEUnitGoalKind::kGoalLocation)) {
            self.say(format!("path state {goal}", goal = GoalId::tag(goal)));
        }
        carrier.is_some_and(|(unit, queue)| self.queued_goal(unit, queue).is_none())
    }
    fn set_gather_storage(&mut self, goal: GoalId, storage: UnitHandle, _sim_world: &mut crate::World) {
        self.say(format!("storage {goal} {storage}", goal = GoalId::tag(goal)));
    }
    fn clear_attacker(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) {
        self.say(format!("no attacker {goal}", goal = GoalId::tag(goal)));
    }
    fn suits(&mut self, goal: Option<GoalId>, _u: UnitHandle, _sim_world: &mut crate::World) -> bool {
        self.goals[&goal.unwrap()].suits
    }
    fn set_explore_tile(&mut self, goal: Option<GoalId>, [x, y]: [i32; 2], _sim_world: &mut crate::World) {
        self.say(format!("explore tile {goal} {x} {y}", goal = GoalId::tag(goal)));
    }
}

#[test]
fn compute_values_averages_caps_and_inverts() {
    let v = compute_values(2.0, [[1.0, 2.0, 0.5, 4.0], [5.0, 2.0, 1.5, 0.0]].into_iter());
    // speed: mean 3 capped at 2 x 1 = 2; acceleration 2; turn speed: mean 1 capped at 1; turn acceleration: mean 2
    // capped at 2 x 0 = 0
    assert_eq!(&v[0..3], &[2.0, 5.0, 1.0]);
    assert_eq!(&v[3..6], &[2.0, 2.0, 2.0]);
    assert_eq!(&v[6..9], &[1.0, 1.5, 0.5]);
    assert_eq!(&v[9..12], &[0.0, 4.0, 0.0]);
    assert_eq!(&v[12..16], &[0.5, 0.5, 1.0, 0.0]);
    assert_eq!(v[16], 2.0);
    // an empty group: zeros, the minimums at FLT_MAX, the factor kept
    let v = compute_values(2.0, std::iter::empty());
    assert_eq!((v[0], v[2], v[5], v[8], v[11], v[16]), (0.0, FLT_MAX, FLT_MAX, FLT_MAX, FLT_MAX, 2.0));
}

#[test]
fn keep_filters_remove_in_index_order() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let a = m.soldier(0.0, 0.0);
    let b = m.soldier(1.0, 0.0);
    let c = m.soldier(2.0, 0.0);
    m.set(a, |u| u.attack = 0.0);
    m.set(b, |u| (u.attack, u.unit_type) = (0.0, known::unit::HURRICANE));
    m.set(c, |u| u.is_built = 0);
    let g = m.group_of(&[a, b, c], None, EEUnitActionID::kActionIdle);
    keep_attackers(&mut m, g, sim_world);
    assert_eq!(m.groups[&g].units, vec![b]);
    assert_eq!(
        m.log,
        vec![format!("remove {g_id} {a}", g_id = g.index()), format!("remove {g_id} {c}", g_id = g.index())]
    );
    m.set(b, |u| u.max_velocity = 0.0);
    keep_mobile(&mut m, g, sim_world);
    assert!(m.groups[&g].units.is_empty());
}

#[test]
fn planning_skips_ineligible_members_until_an_action_changes_the_next_one() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal = m.goal(MockGoal::default());
    let [skip, first, changed, last] = [0., 1., 2., 3.].map(|x| m.soldier(x, 0.));
    for unit in [first, changed, last] {
        m.set(unit, |s| s.can_attack_ground = 1);
    }
    let group = m.group_of(&[skip, first, changed, last], goal, EEUnitActionID::kActionAttackLocation);
    m.disable_on_action = Some(changed);
    plan(&mut m, group, sim_world);
    assert_eq!(m.plan_reads.get(), 2);
    assert!(m.has(&format!("act {first} kActionPrepareToMove")));
    assert!(m.has(&format!("act {last} kActionPrepareToMove")));
    assert!(!m.has(&format!("act {changed} kActionPrepareToMove")));
    assert!(!m.has(&format!("act {skip} kActionPrepareToMove")));
}

#[test]
fn plan_dropoff_queues_takes_or_moves_beside_the_storage() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let storage = m.soldier(10.0, 10.0);
    m.set(storage, |u| u.tile_size = 3);
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), storage: Some(storage), ..Default::default() });
    let busy = m.soldier(0.0, 0.0);
    let carrying = m.soldier(1.0, 0.0);
    let empty = m.soldier(2.0, 0.0);
    let current = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), ..Default::default() });
    m.set(busy, |u| u.goal_state = Some(current));
    m.set(carrying, |u| (u.resource_amount, u.goal_state) = (5, Some(current)));
    m.can_take = true;
    let g = m.group_of(&[busy, carrying, empty], goal, EEUnitActionID::kActionDropoffResource);
    m.groups.get_mut(&g).unwrap().queued = true;
    plan(&mut m, g, sim_world);
    // the busy unit queues a copy; the carrying one (also busy) too; the empty one moves beside the storage
    assert!(m.log[0].starts_with(&format!("clone {goal}", goal = GoalId::tag(goal))));
    assert!(m.log[1].starts_with(&format!("queue {busy}")));
    assert!(m.log[3].starts_with(&format!("queue {carrying}")));
    assert!(m.has(&format!("act {empty} kActionPrepareToMove")));
    assert!(m.log.iter().any(|l| l.starts_with("new location") && l.contains("[9.0, 10.0, 0.0] true true false")));
    // not queued: the carrying unit keeps its gather goal with the new storage
    m.log.clear();
    m.groups.get_mut(&g).unwrap().queued = false;
    plan(&mut m, g, sim_world);
    assert!(m.has(&format!("ungather {carrying}")));
    assert!(m.has(&format!("storage {current} {storage}", current = GoalId::tag(current))));
    assert!(m.has(&format!("act {carrying} kActionMoveToStorage")));
}

/// A right click on a drop site with a gathering group: the carriers go to deposit and keep their gather goal (its
/// storage the drop site), an empty gatherer keeps gathering (no Location goal, no new action), and only a member with
/// no gather goal walks beside the storage.
#[test]
fn plan_dropoff_keeps_empty_gatherers_on_their_resource() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let storage = m.soldier(10.0, 10.0);
    let resource = m.soldier(4.0, 4.0);
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), storage: Some(storage), ..Default::default() });
    let carrying = m.soldier(1.0, 0.0);
    let waiting = m.soldier(2.0, 0.0);
    let idle = m.soldier(3.0, 0.0);
    let carried =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), resource: Some(resource), ..Default::default() });
    let waited =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), resource: Some(resource), ..Default::default() });
    m.set(carrying, |u| (u.resource_amount, u.goal_state) = (5, Some(carried)));
    m.set(waiting, |u| u.goal_state = Some(waited));
    m.can_take = true;
    let g = m.group_of(&[carrying, waiting, idle], goal, EEUnitActionID::kActionDropoffResource);
    plan(&mut m, g, sim_world);
    assert!(m.has(&format!("storage {carried} {storage}", carried = GoalId::tag(carried))));
    assert!(m.has(&format!("act {carrying} kActionMoveToStorage")));
    assert!(
        !m.log.iter().any(|l| l.contains(&format!(" {waiting} ")) || l.ends_with(&format!(" {waiting}"))),
        "{:?}",
        m.log
    );
    assert!(!m.has(&format!("storage {waited} {storage}", waited = GoalId::tag(waited))));
    assert!(m.has(&format!("act {idle} kActionPrepareToMove")));
}

#[test]
fn deferred_reachability_keeps_the_member_and_tile_selected_before_delivery() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let resource = m.soldier(7., 8.);
    let worker = m.soldier(1., 0.);
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), resource: Some(resource), ..Default::default() });
    let group = m.group_of(&[worker], goal, EEUnitActionID::kActionGatherResource);
    let mut cursor = Plan::new(group);
    assert_eq!(cursor.advance(&m), None);
    // Delivery changes the resource before the continent test can run.
    m.set(resource, |s| s.tile.as_mut().unwrap().0 = 90);
    m.can_get_to = false;
    plan_from(&mut m, cursor, sim_world);
    assert_eq!(m.plan_reads.get(), 1);
    assert!(m.has(&format!("act {worker} kActionPrepareToMove")));
    assert!(m.log.iter().any(|line| line.starts_with("new location") && line.contains("[7.0, 8.0, 0.0]")));
}

#[test]
fn deferred_gather_resumes_even_when_the_runner_retains_outputs() {
    let mut m = Mock::new();
    let resource = m.soldier(7., 8.);
    let worker = m.soldier(1., 0.);
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), resource: Some(resource), ..Default::default() });
    let group = m.group_of(&[worker], goal, EEUnitActionID::kActionGatherResource);
    let mut cursor = Plan::new(group);
    cursor.prepare(&mut m, true, |_, _, _| panic!("must defer once"));
    cursor.prepare(&mut m, true, |_, unit, tile| {
        assert_eq!((unit, tile), (worker, (7, 8)));
        false
    });
    assert!(matches!(cursor.pending, Some((_, MemberOrder::Gather { reachable: Some(false), .. }))));
}

#[test]
fn changing_jobs_abandons_a_suspended_hunt_unless_queued() {
    for (action, reachable) in [
        (EEUnitActionID::kActionGatherResource, true),
        (EEUnitActionID::kActionGatherResource, false),
        (EEUnitActionID::kActionDropoffResource, true),
    ] {
        for queued in [false, true] {
            let mut world = crate::World::new();
            let mut m = Mock::new();
            let prey = m.soldier(3., 4.);
            let attack = m.goal(MockGoal {
                kind: Some(EEUnitGoalKind::kGoalAttackUnit),
                target: Some(prey),
                ..Default::default()
            });
            let hunt = m.goal(MockGoal {
                kind: Some(EEUnitGoalKind::kGoalGather),
                resource: Some(prey),
                ..Default::default()
            });
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.push_owned_goal_queue(Box::new(super::super::goals::EeUnitsGoalQueue {
                goals: vec![Some(attack), Some(hunt)],
                ..Default::default()
            }));
            let id = world.units_mut().insert(unit, false).0;
            let worker = world.units().key_of(id).unwrap();
            m.units.insert(worker, EeUnitsAgUnit { goal_state: Some(attack), commandable: 1, ..Default::default() });
            let site = m.soldier(7., 8.);
            let goal = m.goal(MockGoal {
                kind: Some(EEUnitGoalKind::kGoalGather),
                resource: Some(site),
                storage: Some(site),
                ..Default::default()
            });
            let g = m.group_of(&[worker], goal, action);
            m.can_get_to = reachable;
            m.groups.get_mut(&g).unwrap().queued = queued;
            plan(&mut m, g, &mut world);
            assert_eq!(m.has(&format!("clear queue {worker} 0")), !queued, "{:?}", m.log);
            let expected = if queued { "queue" } else { "set goal" };
            assert!(m.log.iter().any(|line| line.starts_with(&format!("{expected} {worker} "))), "{:?}", m.log);
        }
    }
}

#[test]
fn unchanged_gather_goal_continues_to_the_next_member_in_the_same_read() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let resource = m.soldier(7., 8.);
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalGather), resource: Some(resource), ..Default::default() });
    let busy = m.soldier(1., 0.);
    let idle = m.soldier(2., 0.);
    m.set(busy, |s| s.goal_state = Some(goal));
    let g = m.group_of(&[busy, idle], goal, EEUnitActionID::kActionGatherResource);
    plan(&mut m, g, sim_world);
    assert_eq!(m.plan_reads.get(), 3);
    assert!(!m.has(&format!("act {busy} kActionMoveToWaitingArea")));
    assert!(m.has(&format!("act {idle} kActionMoveToWaitingArea")));
}

#[test]
fn plan_attack_unit_by_kind() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(20.0, 20.0);
    m.set(target, |u| u.complex = Some(target));
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), target: Some(target), ..Default::default() });
    let airport = m.soldier(0.0, 0.0);
    m.set(airport, |u| u.unit_type = known::unit::B_AIRPORT);
    let held = m.soldier(1.0, 0.0);
    m.set(held, |u| (u.category, u.container) = (EEUnitCategory::kUnitCategoryAirplane, Some(UnitHandle::fixture(77))));
    let landed = m.soldier(2.0, 0.0);
    m.set(landed, |u| (u.category, u.velocity) = (EEUnitCategory::kUnitCategoryPlanetSpaceship, 0.0));
    let carrier = m.soldier(3.0, 0.0);
    m.set(carrier, |u| u.ai_kind = AiKind::AIRCRAFT_CARRIER);
    let plain = m.soldier(4.0, 0.0);
    let priest = m.soldier(5.0, 0.0);
    m.set(priest, |u| u.is_priest = 1);
    let g = m.group_of(&[airport, held, landed, carrier, plain, priest], goal, EEUnitActionID::kActionAttackEnemyUnit);
    m.groups.get_mut(&g).unwrap().special = true;
    plan(&mut m, g, sim_world);
    assert!(m.has(&format!("squadron {airport} {goal} true false", goal = GoalId::tag(goal))));
    assert!(m.has(&format!("act {airport} kActionAirportOpen")));
    assert!(m.has(&format!("time {held}")));
    assert!(m.has(&format!("act {landed} kActionTakeoff")));
    assert!(m.has(&format!("clear queue {carrier} 1")));
    assert!(m.has(&format!("act {carrier} kActionAirportOpen")));
    assert!(m.has(&format!("act {plain} kActionInitialAttackState")));
    let act = m.log.iter().position(|l| *l == format!("act {plain} kActionInitialAttackState")).unwrap();
    assert_eq!(m.log[act + 1], format!("special {plain} true"));
    assert!(m.has(&format!("act {priest} kActionConvertEnemyUnit")));
    assert_eq!(m.log.last().unwrap(), &format!("no attacker {goal}", goal = GoalId::tag(goal)));
    // the plain attack clears the queue before its copy
    let clear = m.log.iter().position(|l| *l == format!("clear queue {plain} 0")).unwrap();
    assert!(m.log[clear + 1].starts_with(&format!("clone {goal}", goal = GoalId::tag(goal))));
}

#[test]
fn plan_heal_sends_heal_or_move() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(7.0, 8.0);
    let goal = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalHealUnit),
        target: Some(target),
        suits: true,
        ..Default::default()
    });
    let a = m.soldier(0.0, 0.0);
    let g = m.group_of(&[a], goal, EEUnitActionID::kActionHealUnit);
    plan(&mut m, g, sim_world);
    assert!(m.has(&format!("act {a} kActionTurnToFaceHealee")));
    assert_eq!(m.log.last().unwrap(), &format!("send {g_id} {target} 0xba", g_id = g.index()));
    m.goals.get_mut(&goal).unwrap().suits = false;
    m.log.clear();
    plan(&mut m, g, sim_world);
    assert!(m.log.iter().any(|l| l.starts_with("new location") && l.contains("[7.0, 8.0, 0.0] false true")));
    assert_eq!(m.log.last().unwrap(), &format!("send {g_id} {target} 0xb8", g_id = g.index()));
}

#[test]
fn lay_out_near_takes_the_nearest_free_slot_slowest_first() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: [5.0, 5.0, 0.0],
        fields: LocationFields { b1c: true, forced: false, should_face: true, yaw: 0.25 },
        ..Default::default()
    });
    let fast = m.soldier(4.0, 4.0);
    let slow = m.soldier(6.0, 6.0);
    m.set(slow, |u| u.class_max_velocity = 0.5);
    let g = m.group_of(&[fast, slow], goal, EEUnitActionID::kActionPrepareToMove);
    m.slots = vec![
        Slot { position: [6.0, 5.0, 0.0], heading: 0.1, unit: None },
        Slot { position: [4.0, 5.0, 0.0], heading: 0.2, unit: None },
    ];
    plan(&mut m, g, sim_world);
    assert_eq!(m.log[0], format!("arrange {g_id} [5.0, 5.0, 0.0] Some(0.25)", g_id = g.index()));
    // the slow unit first: (6, 6) is nearer slot 0; the fast one takes slot 1
    assert_eq!(m.log[1], format!("place {slow} Some(0) 0"));
    assert!(m.log[2].starts_with("new location") && m.log[2].contains("[6.0, 5.0, 0.0] true false true 0.1 1"));
    assert!(m.has(&format!("place {fast} Some(1) 2")));
    assert!(m.has(&format!("act {fast} kActionPrepareToMove")));
    assert_eq!(m.log.last().unwrap(), &format!("paths {g_id}", g_id = g.index()));
}

#[test]
fn lay_out_far_orders_slots_and_units_across_the_move() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: [50.0, 0.0, 0.0],
        ..Default::default()
    });
    let a = m.soldier(0.0, 3.0);
    let b = m.soldier(0.0, 0.0);
    let g = m.group_of(&[a, b], goal, EEUnitActionID::kActionPrepareToMove);
    m.slots = vec![
        Slot { position: [50.0, 0.0, 0.0], ..Default::default() },
        Slot { position: [50.0, 3.0, 0.0], ..Default::default() },
    ];
    plan(&mut m, g, sim_world);
    // the move is along x: the slot and the unit nearer y 0 weigh less and pair
    assert!(m.has(&format!("place {b} Some(0) 0")));
    assert!(m.has(&format!("place {a} Some(1) 2")));
}

#[test]
fn lay_out_gives_held_aircraft_both_queues_and_queued_units_paths() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalLocation), location: [5.0, 5.0, 0.0], ..Default::default() });
    let held = m.soldier(0.0, 0.0);
    m.set(held, |u| (u.category, u.container) = (EEUnitCategory::kUnitCategoryAirplane, Some(UnitHandle::fixture(9))));
    let busy = m.soldier(4.0, 4.0);
    let idle = m.soldier(6.0, 6.0);
    let current = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalLocation), ..Default::default() });
    m.set(busy, |u| u.goal_state = Some(current));
    let g = m.group_of(&[held, busy, idle], goal, EEUnitActionID::kActionPrepareToMove);
    m.groups.get_mut(&g).unwrap().queued = true;
    m.slots = vec![
        Slot { position: [4.0, 4.0, 0.0], unit: None, heading: 0.0 },
        Slot { position: [6.0, 6.0, 0.0], unit: None, heading: 0.0 },
    ];
    plan(&mut m, g, sim_world);
    assert_eq!(m.log[0], format!("clear queue {held} 0"));
    assert_eq!(m.log[1], format!("clear queue {held} 1"));
    assert!(m.log[2].starts_with("new location"));
    assert!(m.log[3].starts_with(&format!("add {held}")) && m.log[3].ends_with(" 0"));
    assert!(m.log[5].starts_with(&format!("add {held}")) && m.log[5].ends_with(" 1"));
    assert_eq!(m.log[6], format!("time {held}"));
    assert_eq!(m.log[7], format!("remove {g_id} {held}", g_id = g.index()));
    assert!(m.log.iter().any(|l| l.starts_with("path state")));
    assert!(m.log.iter().any(|l| l.starts_with(&format!("queue {busy}"))));
    assert_eq!(m.log.last().unwrap(), &format!("paths {g_id} [{idle}]", g_id = g.index()));
}

#[test]
fn lay_out_unload_sends_the_unload_command() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalUnloadTransport),
        location: [5.0, 5.0, 0.0],
        unload_ok: true,
        ..Default::default()
    });
    let t = m.soldier(10.0, 10.0);
    m.set(t, |u| u.is_transport = 1);
    let g = m.group_of(&[t], goal, EEUnitActionID::kActionUnloadTransport);
    m.slots = vec![Slot { position: [5.5, 4.5, 0.0], ..Default::default() }];
    plan(&mut m, g, sim_world);
    assert!(m.groups[&g].moves_together);
    assert_eq!(m.plan_reads.get(), 1);
    // heading from the first unit's tile (10, 10) to the destination (10, 20)
    assert_eq!(
        m.log[0],
        format!("arrange {g_id} [5.0, 5.0, 0.0] {:?}", Some(um::um_arctan2(-0.0, 10.0)), g_id = g.index())
    );
    assert!(m.log.iter().any(|l| l.starts_with("new unload") && l.ends_with(&format!("{t} 5 4"))));
    assert!(m.has(&format!("send {g_id} 0 0xbb", g_id = g.index())));
}

#[test]
fn unit_spread_batches_the_attacker_filter_and_every_supported_member() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(8., 9.);
    let members = [0., 1., 2., 3.].map(|x| m.soldier(x, 0.));
    let g = m.group_of(&members, None, EEUnitActionID::kActionIdle);
    spread_around_unit(&mut m, g, SpreadTarget::Handle(Some(target)), [8, 9], sim_world);
    assert_eq!(m.plan_reads.get(), 1);
    assert_eq!(m.groups[&g].units, members);
    assert!(m.log.is_empty());
}

#[test]
fn spread_around_unit_splits_the_unable() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(9.0, 9.0);
    let able = m.soldier(0.0, 0.0);
    let ranged = m.soldier(1.0, 0.0);
    m.set(ranged, |u| (u.range, u.line_of_sight) = (5.0, 2.0));
    m.can_attack = false;
    m.seen = false;
    m.set(able, |u| u.unit_type = known::unit::CP_MISSILE_BASE);
    let g = m.group_of(&[able, ranged], None, EEUnitActionID::kActionIdle);
    spread_around_unit(&mut m, g, SpreadTarget::Live(target.raw() as u32), [9, 9], sim_world);
    // the ranged unit is unseen: removed, kept out of the split (slow); nothing splits
    assert_eq!(m.groups[&g].units, vec![able]);
    assert!(!m.log.iter().any(|l| l.starts_with("new group")));
    m.set(ranged, |u| u.range = 1.0);
    m.groups.get_mut(&g).unwrap().units.push(ranged);
    m.log.clear();
    spread_around_unit(&mut m, g, SpreadTarget::Live(target.raw() as u32), [9, 9], sim_world);
    let ng = crate::ids::GroupId::from_parts(
        m.log.iter().find_map(|l| l.strip_prefix("new group ")).unwrap().parse().unwrap(),
        1,
    );
    let heading = um::um_arctan2(-(9.0 + 0.5 - 1.0), 9.0 + 0.5 - 0.0);
    assert!(m
        .log
        .iter()
        .any(|l| l.starts_with("new location") && l.contains(&format!("[9.0, 9.0, 0.0] true true true {heading} 0"))));
    assert!(m.log.last().unwrap().starts_with(&format!("launch {g_id} {ng_id}", ng_id = ng.index(), g_id = g.index())));
}

#[test]
fn spread_around_tile_moves_beside_a_building() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let building = m.soldier(5.0, 5.0);
    m.set(building, |u| (u.tile_size, u.commandable, u.category) = (2, 0, EEUnitCategory::kUnitCategoryLandCitizen));
    let citizen = m.soldier(0.0, 0.0);
    m.set(citizen, |u| u.category = EEUnitCategory::kUnitCategoryLandCitizen);
    let soldier = m.soldier(1.0, 1.0);
    let g = m.group_of(&[citizen, soldier], None, EEUnitActionID::kActionIdle);
    spread_around_tile(&mut m, g, [5, 5], false, sim_world);
    assert_eq!(m.groups[&g].units, vec![citizen]);
    assert!(m.log.iter().any(|l| l.starts_with("new location") && l.contains("[4.0, 5.0, 0.0]")));
    // for an unload, the transports stay
    let t = m.soldier(2.0, 2.0);
    m.set(t, |u| u.is_transport = 1);
    let g2 = m.group_of(&[citizen, t], None, EEUnitActionID::kActionIdle);
    spread_around_tile(&mut m, g2, [5, 5], true, sim_world);
    assert_eq!(m.groups[&g2].units, vec![t]);
}

#[test]
fn animal_split_checks_attack_eligibility_and_destination_after_removal() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(9., 9.);
    m.set(target, |t| t.family = known::family::ANIMAL);
    let unit = m.soldier(1., 1.);
    let group = m.group_of(&[unit], None, EEUnitActionID::kActionIdle);
    m.remove_effect = Some(|m, _| {
        m.can_attack = false;
        m.units.values_mut().find(|u| u.family == known::family::ANIMAL).unwrap().tile.as_mut().unwrap().0 = 7;
    });
    spread_around_resource(&mut m, group, Some(target), sim_world);
    assert_eq!(m.plan_reads.get(), 2);
    assert!(m.log.iter().any(|l| l.starts_with("new location") && l.contains("[7.5, 9.5, 0.0]")));
    assert!(!m.log.iter().any(|l| l.starts_with("new attack")));
}

#[test]
fn calamity_split_rechecks_health_before_creating_the_attack_group() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let unit = m.soldier(1., 1.);
    let group = m.group_of(&[unit], None, EEUnitActionID::kActionIdle);
    m.remove_effect = Some(|m, u| m.set(u, |s| s.hit_points = 0));
    split_calamity_casters(
        &mut m,
        group,
        CastOrder {
            class: Some(crate::ids::CalamityClassHandle::fixture(1)),
            technology: TechnologyId::new(2),
            target: 0,
            player: None,
        },
        sim_world,
    );
    assert_eq!(
        m.log,
        [format!("ref {unit}"), format!("remove {group_id} {unit}", group_id = group.index()), format!("deref {unit}")]
    );
}

#[test]
fn split_calamity_casters_holds_a_reference_across_the_removal() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(9.0, 9.0);
    let caster = m.soldier(0.0, 0.0);
    m.set(caster, |u| (u.has_special_attack, u.power) = (1, 5));
    let weak = m.soldier(1.0, 0.0);
    m.set(weak, |u| (u.has_special_attack, u.power) = (1, 1));
    let g = m.group_of(&[caster, weak], None, EEUnitActionID::kActionIdle);
    m.groups.get_mut(&g).unwrap().queued = true;
    // A removal callback can replace a live ID while the split is in progress.
    m.remove_effect = Some(|m, u| m.replacement = Some(u));
    split_calamity_casters(
        &mut m,
        g,
        CastOrder {
            class: Some(crate::ids::CalamityClassHandle::fixture(1)),
            technology: TechnologyId::new(2),
            target: target.raw() as u32,
            player: None,
        },
        sim_world,
    );
    assert_eq!(m.live_handle(target.raw() as u32), Some(weak));
    assert!(m.log.iter().any(|l| l.starts_with("new attack ") && l.ends_with(&format!(" {target}"))));
    assert_eq!(m.groups[&g].units, vec![caster]);
    let r = m.log.iter().position(|l| *l == format!("ref {weak}")).unwrap();
    assert_eq!(m.log[r + 1], format!("remove {g_id} {weak}", g_id = g.index()));
    assert!(m.log[r + 3] == format!("deref {weak}") || m.log[r + 2] == format!("deref {weak}"));
    assert!(m.log.last().unwrap().contains(&"true kActionAttackEnemyUnit 0 0xb8".to_string()));
}

#[test]
fn reserved_destinations() {
    let mut g = crate::world::Group::default();
    g.destinations.insert(0, [1.0, 1.0, 0.0]);
    g.destinations.insert(2, [10.0, 10.0, 0.0]);
    let radius = |id| (id == 2).then_some(2.0);
    // Exact hits succeed even for a missing unit and without a region grid.
    assert!(reserved_by(&g, [1.0, 1.0, 0.0], |_| unreachable!()));
    assert!(cell_taken_by(&g, [1.0, 1.0, 0.0], 0));
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.init_unit_regions(2, 8);
    world.install_map(map);
    assert!(!is_cell_taken(&world, &g, [15.9, 8.0, 0.0]));
    world.set_standalone_rate(2, 1.);
    assert!(is_cell_taken(&world, &g, [15.9, 8.0, 0.0]));
    assert!(!is_cell_taken(&world, &g, [16.0, 8.0, 0.0]));
    assert!(!reserved_by(&g, [1.1, 1.0, 0.0], radius));
    assert!(reserved_by(&g, [10.5, 10.5, 0.0], radius));
    assert!(!reserved_by(&g, [11.0, 10.0, 0.0], radius));
    assert!(cell_taken_by(&g, [15.9, 8.0, 0.0], 8));
    assert!(!cell_taken_by(&g, [16.0, 8.0, 0.0], 8));
}

#[test]
fn plan_explore_and_patrol() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let goal = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalExplore), ..Default::default() });
    let airport = m.soldier(3.0, 4.0);
    m.set(airport, |u| u.unit_type = known::unit::B_AIRPORT);
    let g = m.group_of(&[airport], goal, EEUnitActionID::kActionFindUnexploredArea);
    plan(&mut m, g, sim_world);
    let c = m.next;
    assert!(m.has(&format!("explore tile {c} 3 4")));
    assert!(m.has(&format!("squadron {airport} {c} false false")));
    assert!(m.has(&format!("act {airport} kActionFindUnexploredArea")));
    assert!(m.has(&format!("act {airport} kActionAirportOpen")));
    let point = m.soldier(8.0, 9.0);
    let patrol =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalPatrol), target: Some(point), ..Default::default() });
    let walker = m.soldier(0.0, 0.0);
    let g = m.group_of(&[walker], patrol, EEUnitActionID::kActionMoveToNextPatrolPoint);
    m.log.clear();
    plan(&mut m, g, sim_world);
    assert!(m.log[0].starts_with("new location") && m.log[0].contains("[8.0, 9.0, 0.0] true true"));
    assert!(m.has(&format!("act {walker} kActionPrepareToMove")));
    m.set(walker, |u| {
        u.detached = 1;
        u.class_obj = Some(UnitClassHandle::fixture(99));
    });
    m.log.clear();
    plan(&mut m, g, sim_world);
    assert!(m.has(&format!("act {walker} kActionGetNextPatrolPoint")));
    assert!(!m.log.iter().any(|entry| entry.starts_with("new location")));
}

#[test]
fn member_scan_resumes_on_the_shifted_member_after_removal() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::new();
    let first = h.soldier(0., 0.);
    let second = h.soldier(0., 1.);
    let last = h.soldier(0., 2.);
    let group = h.group_of(&[first, second, last], None, EEUnitActionID::kActionInvalid);
    h.set(second, |s| s.hit_points = 0);
    let dead = |s: &EeUnitsAgUnit| s.hit_points <= 0;
    let (index, unit, _) = next_member(&h, group, 0, dead).unwrap();
    assert_eq!((index, unit), (1, second));
    h.remove(group, unit, sim_world);
    h.set(last, |s| s.hit_points = 0);
    let (index, unit, _) = next_member(&h, group, index, dead).unwrap();
    assert_eq!((index, unit), (1, last));
}

#[test]
fn crusader_uses_the_goal_after_the_conversion_check() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    let target = m.soldier(7.0, 8.0);
    m.set(target, |u| u.complex = Some(target));
    let goal =
        m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), target: Some(target), ..Default::default() });
    let unit = m.soldier(0.0, 0.0);
    m.set(unit, |s| (s.is_priest, s.is_crusader) = (1, 1));
    let group = m.group_of(&[unit], goal, EEUnitActionID::kActionAttackEnemyUnit);
    plan(&mut m, group, sim_world);
    assert!(m.has(&format!("act {unit} kActionInitialAttackState")));
    m.log.clear();
    m.convert_on_check = Some(goal);
    plan(&mut m, group, sim_world);
    assert!(m.has(&format!("act {unit} kActionConvertEnemyUnit")));
    assert!(!m.has(&format!("act {unit} kActionInitialAttackState")));
}

#[test]
fn planner_markers_encode_targets_and_command_ids() {
    let [first, second] = [17, 21].map(|n| Some(UnitHandle::fixture(n)));
    assert_eq!(PlannerMarker::Move(first).shown(), (first, CommandMarker::Move));
    assert_eq!(PlannerMarker::Move(None).shown(), (None, CommandMarker::Move));
    assert_eq!(PlannerMarker::Attack(second).shown(), (second, CommandMarker::Attack));
    assert_eq!(PlannerMarker::Heal(first).shown(), (first, CommandMarker::Target));
    assert_eq!(PlannerMarker::Unload.shown(), (None, CommandMarker::Unload));
}
