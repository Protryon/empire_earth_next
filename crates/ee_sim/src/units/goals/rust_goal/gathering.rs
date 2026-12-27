//! The goal's host for gathering.

use super::*;

/// Read the goal's resource, classify it and gather the inputs to the
/// fish search together. Facing the target and drawing both allow reentry.
struct StartNavalSearch {
    unit: UnitHandle,
    goal: GoalId,
}

impl goal_obj::GoalMutation for StartNavalSearch {
    type Pending =
        std::ops::ControlFlow<super::super::world::NavalAction, (UnitHandle, crate::world::game_hooks::PendingDraw)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::super::world::NavalAction;
        use std::ops::ControlFlow::{Break, Continue};
        let Self { unit, goal } = self;
        let Some(resource) = super::super::gather::resource_of_in(world, goal) else { return Break(NavalAction::Idle) };
        let target = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
        let kind = target.class_in(world).map(|class| class.unit_type()).unwrap_or_default();
        let worker = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        let computer = worker.player_in(world).is_some_and(|p| p.has_computer_player());
        if let Some(action) = NavalAction::immediate(resource, kind, computer, || {
            let range = ee_base::math::um::indefinite::lrintf(unit_line_of_sight(&worker) * 5.);
            (target.resource_type(), range)
        }) {
            return Break(action);
        }
        let wait = world.defer_gameplay_draw();
        UnitEdit::PhysicsAction(4).apply_in(world, unit);
        Continue((resource, wait))
    }
}

impl crate::units::world::GatheringHost for OpHost<'_> {
    fn harvest(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> super::super::world::Harvest {
        use super::super::world::Harvest;
        super::super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
            self.owner,
            |worker| {
                let world = worker.world;
                let u = worker.view();
                let r = crate::world::UnitView::from_world_handle(world, resource);
                let class = r.as_ref().and_then(|r| r.class_in(world));
                Harvest {
                    worker_category: u.as_ref().and_then(|v| v.class_in(world)).map(|c| c.category()),
                    animation: u.filter(|v| v.is_complex()).map_or(0, |v| v.complex_fields().animation as i32),
                    category: class.as_ref().map(|c| c.category()),
                    hit_points: r.as_ref().map_or(0, |v| v.hit_points() as i32),
                    resource_type: r.as_ref().map_or(ResourceType::NONE, |v| v.resource_type()),
                    unit_type: class.map(|c| c.unit_type()).unwrap_or_default(),
                }
            },
            sim_world,
        )
    }
    fn take_hit(&mut self, resource: Option<UnitHandle>, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        if let Some(resource) = resource {
            use super::super::cu_records::{FloatField, RecordQuery};
            let damage =
                ee_base::math::um::lrintf(FloatField::Attack.live_in(self.owner, unit.into(), sim_world)) as i64;
            super::super::eu_hit::game::run_take_hit(self.owner, (resource, Some(unit)), damage, 0, 1, sim_world);
        }
        #[cfg(test)]
        {
            let _ = (resource, unit);
        }
    }
    fn finish_work(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        take: bool,
        sim_world: &mut crate::World,
    ) {
        use super::super::world::GatherStep;
        let phase = if take {
            // Depletion may retire the worker or change its previous resource.
            #[cfg(not(test))]
            super::super::eu_body::game::deplete_resource_in(self.owner, resource, 1, sim_world);
            GatherStep::Credit
        } else {
            GatherStep::Regrow
        };
        GoalPhase::Gather(resource, phase).run(self.owner, unit, sim_world);
    }
    fn prepare_tools(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::super::cu_misc::prepare_tools(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = unit;
            false
        }
    }
    fn adopt_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        work: super::super::world::AdoptResource,
        sim_world: &mut crate::World,
    ) {
        GoalPhase::Gather(resource, super::super::world::GatherStep::Adopt(work)).run(self.owner, unit, sim_world);
    }
    fn find_fish(
        &mut self,
        unit: UnitHandle,
        search: super::super::world::FishSearch,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let super::super::world::FishSearch { fish, kind, range } = search;
        #[cfg(not(test))]
        {
            ResourceSearch { unit, resource: Some(fish), kind, taken: &[], farms: true }
                .around(self.owner, fish, range, sim_world)
                .0
        }
        #[cfg(test)]
        {
            let _ = (unit, fish, range, kind);
            None
        }
    }
    fn naval_start(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> super::super::world::NavalAction {
        use super::super::world::NavalAction;
        use goal_obj::GoalMutation;
        use std::ops::ControlFlow::{Break, Continue};
        match (StartNavalSearch { unit, goal }).commit_for(self.owner, sim_world) {
            Break(done) => done,
            Continue((resource, wait)) => {
                self.face_target(unit, Some(resource), sim_world);
                wait.finish(self.owner, sim_world).map_or(NavalAction::Idle, NavalAction::Wait)
            }
        }
    }
    fn can_fire_over_walls(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            unit,
            |_, u| u.stats().is_some_and(|s| s.upgrade().fields.can_fire_over_walls),
            sim_world,
        )
    }
}

impl OpHost<'_> {
    /// The class predicate for CanLoad and CanUnloadAt is distinct from
    /// the kind mask used by the rendezvous and unload methods.
    pub(super) fn transport_class(&self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitClassHandle> {
        super::super::rec::with_unit_and_class_in(
            self.owner,
            unit,
            |_, _, class| class.filter(|c| c.fields.is_transport()).map(|c| c.as_handle()),
            sim_world,
        )
        .flatten()
    }
}

/// Use one path snapshot for the endpoint, the reach test and activation.
struct GatherPath {
    unit: UnitHandle,
    goal: GoalId,
}

impl goal_obj::GoalMutation for GatherPath {
    type Pending = ();
    fn prepare_in(self, world: &mut crate::World) {
        use super::super::gather::PathEnd;
        let Self { unit, goal } = self;
        let worker = world.units().get_by_handle(unit).expect("a live worker");
        // Failed searches can also deliver no usable waypoint.
        let active = worker.waypoints.as_deref().and_then(|path| path.back()).is_some_and(|last| {
            let point = last.location;
            let end = super::super::gather::state_in(world, goal).path_end(point, |storage| {
                let s = crate::world::UnitView::from_world_handle(world, storage).expect("a unit handle");
                let c = s.complex_unit_in(world).expect("a storage's complex unit");
                let range = inner_sphere(world, &s) * std::f32::consts::SQRT_2;
                distance_squared_2d(world, &c, point[0], point[1]) <= range * range
            });
            match end {
                PathEnd::Active(flag) => flag,
                PathEnd::Resource(resource) => {
                    super::super::uu_direct::within_reach_in(world, Some(unit), Some(resource), Some(point))
                }
            }
        });
        if !active
            && worker.complex.goal_state == Some(goal)
            && crate::units::step::UnitStep::for_tick(world, unit).defer_fishing()
        {
            return;
        }
        GoalUpdate::Active(active).apply_in(world.goals_mut(), goal);
    }
}

/// Whether a worker is on its farm's tile, or within reach of another resource.
pub(in crate::units) fn resource_in_reach(
    world: &crate::World,
    worker: &crate::world::UnitView<'_>,
    resource: UnitHandle,
) -> bool {
    let farm = crate::world::UnitView::from_world_handle(world, resource)
        .expect("a unit handle")
        .class_in(world)
        .is_some_and(|c| c.unit_type() == known::unit::B_FARM);
    if !farm {
        return super::super::uu_direct::within_reach_in(world, Some(worker.key()), Some(resource), None);
    }
    let (x, y) = worker.tile_or_far();
    super::super::rec::MapSource::Order
        .select(world)
        .and_then(|map| map.tile(x, y))
        .is_some_and(|tile| tile.has_unit(resource))
}

pub(in crate::units) fn is_naval_citizen(world: &crate::World, unit: &crate::world::UnitView<'_>) -> bool {
    unit.class_in(world).is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryNavalCitizen)
}

impl GatherHost for OpHost<'_> {
    fn gather_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GatherUnit {
        let Some(unit) = unit else { return GatherUnit::default() };
        read_unit_for(self.owner, unit, GatherUnit::read, sim_world)
    }
    fn farm_tile(&mut self, farm: UnitHandle, near: UnitHandle, sim_world: &crate::World) -> (i32, i32) {
        // the farm's footprint (noted) sorted the MSVC way by EETileDistanceLess(near's tile): the nearest first
        let (mut tiles, (cx, cy)) = read_unit_for(
            self.owner,
            near,
            |world, n| (super::super::uu_direct::footprint_in(world, Some(farm)), n.tile_or_far()),
            sim_world,
        );
        let d = |t: &[i32; 2]| {
            let dy = (cy as i32).wrapping_sub(t[1]);
            let dx = (cx as i32).wrapping_sub(t[0]);
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut tiles, |a, b| d(a) < d(b));
        (tiles[0][0], tiles[0][1])
    }
    fn resource_spot(
        &mut self,
        unit: UnitHandle,
        resource: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::find_resource_spot(self.owner, Some(unit), Some(resource), out, sim_world)
    }
    fn next_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        kind: ResourceType,
        passed: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            ResourceSearch { unit, resource, kind, taken: passed, farms: true }.near_worker(self.owner, sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, resource, kind, passed);
            None
        }
    }
    fn find_storage(&mut self, unit: UnitHandle, new: bool, sim_world: &mut crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            StorageRequest::Worker { any: new }.find(self.owner, Some(unit), sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, new);
            None
        }
    }
    fn free_tile(
        &mut self,
        unit: UnitHandle,
        storage: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::find_next_free_tile(self.owner, Some(unit), Some(storage), out, sim_world)
    }
    fn tile_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32 {
        read_unit_for(self.owner, unit, |world, u| u.tile_in(world).expect("a unit's tile").height(), sim_world)
    }
    fn at_resource_spot(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        resource.is_some_and(|resource| {
            read_unit_for(
                self.owner,
                unit,
                |mut world, _| super::super::gather_world::at_resource_spot(&mut world, unit, Some(resource)),
                sim_world,
            )
        })
    }
    fn next_farm(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::gather_world::next_farm(self, unit, resource, sim_world);
    }
    fn storage_search(
        &mut self,
        unit: UnitHandle,
        command: EEUnitActionID,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        // ReleaseFireEffect may change the command. Only its pre-release
        // value determines whether the AI selection is cleared.
        #[cfg(not(test))]
        super::super::cu_misc::release_fire_effect(
            &mut super::super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            sim_world,
        );
        #[cfg(not(test))]
        let found = StorageRequest::Released { command }.find(self.owner, Some(unit), sim_world);
        #[cfg(test)]
        let found = {
            let _ = (unit, command);
            None
        };
        Some(found)
    }
    fn gather_spot(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        // EEGatherFindSpot (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_find_spot(self.owner, unit, resource, sim_world);
        #[cfg(test)]
        {
            let _ = (unit, resource);
            None
        }
    }
    fn begin_gathering(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World) {
        crate::units::world::begin_gathering(self, unit, resource, sim_world);
    }
    fn deposit_load(&mut self, unit: UnitHandle, storage: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::uu_direct::deposit_load(self.owner, Some(unit), storage, sim_world);
    }
    fn next_tree(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            super::super::uu_gather_tree::game::next_tree_to_gather(self.owner, Some(unit), resource, sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
            None
        }
    }
    fn build_farms(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) {
        crate::units::world::build_farms(self, unit, goal, sim_world);
    }
    fn hunt(&mut self, unit: UnitHandle, (goal, resource): (GoalId, UnitHandle), sim_world: &mut crate::World) -> bool {
        let order = goals::WorkerOrder::Hunt { worker: unit, goal, resource };
        if !order.assign(self.owner, sim_world) {
            return false;
        }
        self.start_action(unit, goals::WorkerOrder::HUNT_ACTION, sim_world);
        true
    }
    fn set_gathered(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::super::cu_misc::set_gathered_resource(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                resource,
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
        }
    }
    fn gather_room(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        arrival: Option<super::super::gather::Arrival>,
        sim_world: &mut crate::World,
    ) -> bool {
        super::super::cu_misc::gather_room(self.owner, unit.into(), resource, arrival, sim_world)
    }
    fn path_taken(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World) {
        use goal_obj::GoalMutation;
        GatherPath { unit, goal }.commit_for(self.owner, sim_world);
    }
    fn at_resource(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World) -> bool {
        // IsAtResource: on its farm's tile or within reach of another resource; a land gatherer faces it
        let (result, naval) = read_unit_for(
            self.owner,
            unit,
            |world, u| (resource_in_reach(world, u, resource), is_naval_citizen(world, u)),
            sim_world,
        );
        if result && !naval {
            BuildHost::face_target(self, unit, Some(resource), sim_world);
        }
        result
    }
    fn at_storage(&mut self, unit: UnitHandle, storage: UnitHandle, sim_world: &crate::World) -> bool {
        // IsAtStorage: within the storage's inner radius squared times sqrt 2 (DistanceSquaredTo: y first)
        read_unit_for(
            self.owner,
            storage,
            |world, s| {
                let c = s.complex_unit_in(world).expect("a storage's complex unit");
                let (a, b) = (
                    c.location_in(world),
                    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").location_in(world),
                );
                let dy = a[1] - b[1];
                let dx = a[0] - b[0];
                let range = inner_sphere(world, s);
                dx * dx + dy * dy <= range * range * std::f32::consts::SQRT_2
            },
            sim_world,
        )
    }
    fn line_to_unit_blocked(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::super::uu_line::line_blocked_for(self.owner, Some(unit), Some(target), sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn accessible(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        // EEGatherAccessible (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_accessible(self.owner, unit, resource, sim_world);
        #[cfg(test)]
        {
            let _ = (unit, resource);
            false
        }
    }
    fn path_length(&mut self, unit: UnitHandle, tile: (i32, i32), sim_world: &mut crate::World) -> f32 {
        crate::units::uu_direct::path_length_to(self.owner, Some(unit), [tile.0, tile.1], 0x10, false, sim_world)
    }
    fn gather_work(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::world::gather_work(self, unit, resource, sim_world);
    }
    fn naval_search(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (i64, Option<UnitHandle>) {
        crate::units::world::naval_search(self, unit, goal, sim_world)
    }
    fn reset_active_path(&mut self, unit: UnitHandle, finished: Option<GoalId>, sim_world: &mut crate::World) {
        use crate::units::dop_records::RecordUpdate;
        crate::units::gather::ResetPath(finished).commit_in(self.owner, unit, sim_world);
    }
}

impl crate::units::gather_world::GatherWorldHost for OpHost<'_> {
    fn start_only(&mut self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
    }
    fn choose_farm(
        &mut self,
        search: super::super::gather_world::FarmChoice,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::super::goal_obj::GoalMutation;
        let (target, notes) = search.commit_for(self.owner, sim_world);
        notes.publish(sim_world);
        target
    }
    fn find_mine(
        &mut self,
        search: &super::super::gather_world::MineSearch,
        taken: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Option<UnitHandle>) {
        #[cfg(not(test))]
        {
            use super::super::gather_world::NEAR_BUILDING_RANGE;
            let (nearest, taken) =
                ResourceSearch { unit: search.worker, resource: None, kind: ResourceType::ANY, taken, farms: false }
                    .around(self.owner, search.storage, NEAR_BUILDING_RANGE, sim_world);
            (nearest, taken)
        }
        #[cfg(test)]
        {
            let _ = (search, taken);
            (None, taken.first().copied())
        }
    }
    fn assign_mine(
        &mut self,
        search: &mut super::super::gather_world::MineSearch,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        goals::WorkerOrder::Mine { search, resource }.assign(self.owner, sim_world)
    }
}
