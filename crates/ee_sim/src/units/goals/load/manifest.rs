//! The passengers that the goal waits for.

use super::*;

// ---- the unit list (UReferenceContainer: a linear find, each unit referenced once)

pub(in crate::units) enum Edit {
    Replace(Load),
    Container { kind: EEUnitGoalKind, value: Held },
    Destination([f32; 3]),
    Add { kind: EEUnitGoalKind, unit: UnitHandle },
    Remove(UnitHandle),
    Clear,
}

impl Edit {
    pub(in crate::units) fn apply_in(
        self,
        goals: &mut crate::world::goal::Goals,
        goal: impl Into<Option<GoalId>>,
    ) -> GoalEffect {
        let goal = goal.into();
        if let Some(GoalKind::Load(l)) = goals.kind_state_mut(goal) {
            if let Self::Replace(state) = self {
                *l = Arc::new(state);
                return GoalEffect::Done;
            }
            return self.update(Arc::make_mut(l));
        }
        let kind = match self {
            Self::Replace(ref state) => state.kind,
            Self::Container { kind, .. } | Self::Add { kind, .. } => kind,
            _ => return GoalEffect::Done,
        };
        let mut load = Load::empty(kind);
        let effect = self.update(&mut load);
        goals.set_kind_state(goal, GoalKind::Load(load.into()));
        effect
    }
    pub(super) fn update(self, l: &mut Load) -> GoalEffect {
        match self {
            Self::Replace(state) => *l = state,
            Self::Container { value, .. } => l.container = value,
            Self::Destination(point) => l.destination = point,
            Self::Add { unit, .. } => {
                if !l.units.contains(&unit) {
                    l.units.push(unit);
                    return GoalEffect::Reference(unit);
                }
            }
            Self::Remove(unit) => {
                if let Some(at) = l.units.iter().position(|u| *u == unit) {
                    l.units.remove(at);
                    return GoalEffect::Release(unit);
                }
            }
            Self::Clear => return GoalEffect::ReleaseAll(std::mem::take(&mut l.units)),
        }
        GoalEffect::Done
    }
}

pub(in crate::units) fn apply_references(effect: GoalEffect, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    match effect {
        GoalEffect::Reference(unit) => host.reference(unit, sim_world),
        GoalEffect::Release(unit) => host.dereference(unit, sim_world),
        GoalEffect::ReleaseAll(units) => {
            for unit in units {
                host.dereference(unit, sim_world);
            }
        }
        GoalEffect::Done => {}
        GoalEffect::Restored(_) | GoalEffect::Detached(_) | GoalEffect::Final(_) | GoalEffect::Destroy(_) => {
            unreachable!("passenger edits never restore or delete the goal")
        }
    }
}

pub(super) fn add_unit(
    goal: GoalId,
    kind: EEUnitGoalKind,
    unit: UnitHandle,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) {
    apply_references(
        GoalUpdate::Manifest(Edit::Add { kind, unit }).apply_for(host.world_owner(), goal, sim_world),
        host,
        sim_world,
    );
}

pub(super) fn remove_unit(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    apply_references(
        GoalUpdate::Manifest(Edit::Remove(unit)).apply_for(host.world_owner(), goal, sim_world),
        host,
        sim_world,
    );
}

pub(super) fn clear_units(goal: GoalId, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    apply_references(GoalUpdate::Manifest(Edit::Clear).apply_for(host.world_owner(), goal, sim_world), host, sim_world);
}

pub(super) fn has_unit_for(host: &dyn LoadHost, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
    state(host, goal, sim_world).is_some_and(|l| l.units.contains(&unit))
}

#[cfg(test)]
pub(super) fn has_unit(goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).is_some_and(|l| l.units.contains(&unit))
}

pub(super) fn set_container(
    host: &dyn LoadHost,
    goal: GoalId,
    kind: EEUnitGoalKind,
    value: Held,
    sim_world: &mut crate::World,
) {
    GoalUpdate::Manifest(Edit::Container { kind, value }).apply_for(host.world_owner(), goal, sim_world);
}

pub(super) fn is_load(kind: EEUnitGoalKind) -> bool {
    matches!(kind, EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison)
}

pub(in crate::units) fn contains_in(world: &crate::World, goal: impl Into<Option<GoalId>>, unit: UnitHandle) -> bool {
    world
        .goals()
        .get(goal)
        .is_some_and(|g| is_load(g.kind) && matches!(&g.state,GoalKind::Load(l) if l.units.contains(&unit)))
}

/// Resolve the order and remove the passenger in the same generation.
/// Dereferencing the removed unit happens after the World borrow ends.
pub(in crate::units) struct RemovePassenger {
    pub unit: UnitHandle,
    pub current_kind: Option<EEUnitGoalKind>,
}

impl crate::units::dop_records::RecordUpdate<UnitHandle> for RemovePassenger {
    type Output = GoalEffect;
    fn apply(self, world: &mut crate::World, container: UnitHandle) -> Self::Output {
        let cx = &world.units().get_by_handle(container).expect("a unit handle").complex;
        let link = if self.current_kind.is_some() { cx.goal_state } else { cx.active_goal };
        let Some(record) = link.and_then(|id| world.goals_mut().get_mut(id)) else { return GoalEffect::Done };
        let matches = self.current_kind.map_or_else(|| is_load(record.kind), |kind| record.kind == kind);
        match &mut record.state {
            GoalKind::Load(l) if matches => Edit::Remove(self.unit).update(Arc::make_mut(l)),
            _ => GoalEffect::Done,
        }
    }
}

// ---- the capacities (the classes' virtuals)

/// `GetFreeCapacity`: the garrison's free places, the transport's cargo room.
pub(super) fn free_capacity(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    let c = l.container.object();
    let unit = host.load_unit(c, sim_world);
    if l.garrison() {
        host.load_class(c, sim_world).garrison_capacity.wrapping_sub(unit.garrison_count)
    } else {
        unit.cargo_room
    }
}

/// `GetRemainingLoad`: the garrison's cost less the garrisoned, the transport's units' weights.
pub(super) fn remaining_load(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    if l.garrison() {
        return l.cost.wrapping_sub(host.load_unit(l.container.object(), sim_world).garrison_count);
    }
    l.units.iter().fold(0i32, |s, u| s.wrapping_add(host.load_class(Some(*u), sim_world).weight))
}

/// `IsLoadable`: a listed unit within loading distance of the container with a clear line to it.
pub(super) fn is_loadable(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &crate::World) -> bool {
    #[cfg(test)]
    return host.boarding_line(goal, unit, sim_world).is_some_and(|(from, to)| !host.line_blocked(from, to, sim_world));
    #[cfg(not(test))]
    super::super::goal_obj::read_goal(
        host.world_owner(),
        goal,
        |record| {
            let world = record.world;
            let Some(GoalKind::Load(load)) = record.kind else { return false };
            load.boarding_line_in(world, unit)
                .is_some_and(|(from, to)| !super::super::uu_ffi::line_blocked_in(world, from.into(), to.into()).blocked)
        },
        sim_world,
    )
}

// ---- creation

/// The garrison's `ComputeRendezvous`: the building's tile for both, the destination its entrance point.
fn garrison_rendezvous(l: &mut Load, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    let Held::Object(c) = l.container else { return };
    let (x, y) = host.unit_tile(c, sim_world);
    let mut point = [x as i32 as f32, y as i32 as f32];
    host.center_offset(c, &mut point, sim_world);
    l.container_tile = (x as i32, y as i32);
    l.unit_tile = l.container_tile;
    l.destination[0] = point[0];
    l.destination[1] = point[1];
}

/// Resolve the current building and technology together after rendezvous.
pub(super) fn garrison_initialize(l: &mut Load, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    garrison_rendezvous(l, host, sim_world);
    let (class, upgrade) = host.garrison_plan(l.container.object(), sim_world);
    let d = class.tile_size as f32 * 1.2f32;
    let m = if 2.0f32 > d { 2.0f32 } else { d };
    l.distance = m * m;
    l.valid = false;
    if let Some((upgrade, available)) = upgrade {
        l.upgrade = upgrade;
        if available {
            l.cost = class.garrison_capacity;
            l.valid = true;
        }
    } else if class.unit_type == known::unit::B_CAPITOL || class.unit_type == known::unit::B_GRANARY_IMPROVED {
        l.upgrade = None;
        l.valid = true;
        l.cost = class.garrison_capacity;
    }
}

/// The transport's `ComputeRendezvous`: its class picks both tiles (its base class's rule without units).
pub(super) fn transport_rendezvous(l: &mut Load, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let mut tiles = [l.container_tile, l.unit_tile];
    host.rendezvous_tiles(l.container.object(), &l.units, l.units.is_empty(), &mut tiles, sim_world);
    (l.container_tile, l.unit_tile) = (tiles[0], tiles[1]);
}

/// The transport's `ComputeLoadDistance`: the load range plus half the first unit's inner sphere, squared, rounded
/// up.
pub(super) fn transport_distance(l: &mut Load, mut class: impl FnMut(Option<UnitHandle>) -> LoadClass) {
    let half = match l.units.first() {
        Some(u) => class(Some(*u)).inner_sphere * 0.5f32,
        None => 0.0f32,
    };
    let range = class(l.container.object()).load_range;
    let sum = (f64::from(range) + f64::from(half)) as f32;
    l.distance = um_ceil(sum * sum) as f32;
}

/// Installing holders has no external callbacks. Publish the complete list
/// before the class chooses the rendezvous tiles, preserving the original
/// manifest snapshot across any reentrant edits during that choice.
pub(in crate::units) struct NewManifest {
    pub(in crate::units) goal: GoalId,
    load: Option<Load>,
}

impl NewManifest {
    pub(in crate::units) fn install(
        world: &mut crate::World,
        goal: GoalId,
        container: Option<UnitHandle>,
        units: &[UnitHandle],
    ) -> Self {
        let kind = world.goals().kind(goal);
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return Self { goal, load: None };
        }
        let Some(kind) = kind.filter(|&kind| is_load(kind)) else {
            return Self { goal, load: None };
        };
        let manifest = ManifestKey { goal, kind };
        world.install(goal, Load { container: Held::of(container), ..Load::empty(kind) });
        if let Some(container) = container {
            world.retain(container);
        }
        for &unit in units {
            world.board(&manifest, unit);
        }
        Self { goal, load: state_in(world, goal).map(Arc::unwrap_or_clone) }
    }

    pub(in crate::units) fn rendezvous(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) {
        let Some(load) = &mut self.load else { return };
        let table = super::super::rust_goal::EeUnitsGoalHost::default();
        let mut host = super::super::rust_goal::OpHost::with_owner(&table, owner);
        if load.garrison() {
            garrison_initialize(load, &mut host, sim_world);
        } else {
            transport_rendezvous(load, &mut host, sim_world);
        }
    }
    /// Read the two class fields after rendezvous and publish the selected
    /// tiles in that same borrow, still addressing the original generation.
    pub(in crate::units) fn publish(self, world: &mut crate::World) -> GoalId {
        let Some(mut load) = self.load else { return self.goal };
        if world.goals().get(self.goal).is_none() {
            return self.goal;
        }
        if !load.garrison() {
            transport_distance(&mut load, |unit| {
                let Some(unit) = unit else { return LoadClass::default() };
                let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
                super::super::rust_goal::load_class_in(world, &view)
            });
        }
        world.install(self.goal, load);
        self.goal
    }
}

/// The registered units of a load order, in the list's order.
pub(in crate::units) fn passengers_of(world: &crate::World, ids: &[u32]) -> Vec<UnitHandle> {
    super::super::uh_body::units_in(world, ids).into_iter().flatten().collect()
}

/// Existing orders append in command order. An absent unit takes no place in
/// the list. A stale or unrelated goal cannot acquire a holder.
pub(crate) enum AddPassengers<'a> {
    Registered(GoalId, &'a [u32]),
    Handles(GoalId, &'a [UnitHandle]),
}
