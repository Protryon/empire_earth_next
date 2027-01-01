use super::*;

use crate::units::patrol_group as pg;
use crate::units::player::PlayerQuery;
use crate::world::game_hooks::GameWorld;

use crate::units::ag_host::AgGame;
use crate::units::group_host::GameGroups;
use crate::units::group_obj::{self as go, GroupHost};
use crate::units::unit_queries::UnitQueries;

impl GameHost<&dyn GameWorld> {
    /// Route decisions use the selection's current leader. Resolve both
    /// the slot and the live object before any goal or point creation.
    fn route_leader<R>(
        &self,
        member: OrderMember,
        plan: impl FnOnce(u32, crate::units::unit_queries::Target<'_>) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        (|world: &crate::World| {
            let id = member.resolve(|group, index| member_in(world, group, index))?;
            Some(plan(id, UnitQueries::order(id).resolve(world)))
        })(sim_world)
    }

    fn collect_farms(
        &self,
        search: crate::units::grp_fwd_view::FarmSearch,
        out: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) {
        let notes = self.owner.update_in(sim_world, |world| search.collect(world, out));
        notes.publish(sim_world);
    }

    fn view_of<R>(
        &self,
        id: u32,
        f: impl FnOnce(&crate::World, &crate::world::UnitView) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        if id == EE_UNIT_ID_NONE {
            return None;
        }
        let key = crate::units::rec::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(id));
        crate::units::rec::with_world_unit_in(
            self.owner,
            key,
            |world, id, _| crate::world::UnitView::from_world_id(world, id).as_ref().map(|u| f(world, u)),
            sim_world,
        )
        .flatten()
    }
}

fn selected_object(world: &crate::World, unit: u32, u: &crate::world::UnitView) -> EeUnitRecord {
    let class = u.class_in(world);
    let (x, y) = u.tile_or_far();
    EeUnitRecord {
        id: unit,
        hit_points: u.hit_points(),
        category: class.map(|c| c.category()),
        unit_type: class.map(|c| c.unit_type()),
        command: if u.is_complex() { u.command_type() } else { EEUnitActionID::kActionInvalid },
        tile_x: x,
        tile_y: y,
        goal_kind: None,
        domains: class.map_or(Domains::NONE, |c| c.domains()),
        land_building: class.is_some_and(|c| c.land_building()),
        ..EeUnitRecord::default()
    }
}

use crate::units::uh_body::{self as uh, game::UhGame};

/// Freeze IDs before an order can change membership, preserving holes.
fn member_ids(world: &crate::World, group: GroupRef, out: &mut Vec<u32>) {
    out.clear();
    let GroupRef::Live(group) = group else {
        return;
    };
    out.extend(go::members(world, group).iter().map(|&member| go::command_id(world, member)));
}

fn member_in(world: &crate::World, group: GroupRef, index: usize) -> Option<u32> {
    let GroupRef::Live(group) = group else {
        return None;
    };
    let &handle = go::members(world, group).get(index)?;
    Some(go::command_id(world, handle))
}

impl Host for GameHost<&dyn GameWorld> {
    fn command_unit(
        &mut self,
        id: u32,
        viewer: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> crate::units::group::CommandUnit {
        sim_world.command_unit(id, viewer)
    }
    fn airport_selection(
        &mut self,
        selection: GroupRef,
        player: Option<PlayerHandle>,
        target: Option<crate::units::rally::AirportTarget>,
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<(EeUnitRecord, bool)> {
        let mut result = None;
        self.read_group(selection, ids, GroupRead::Airport { player, target, result: &mut result }, sim_world);
        result
    }
    fn rally_source(
        &mut self,
        id: SavedUnitId,
        target: Option<SavedUnitId>,
        sim_world: &crate::World,
    ) -> Option<RallySource> {
        sim_world.rally_source(id, target)
    }
    fn unload_goal(
        &mut self,
        group: GroupRef,
        tile: [f32; 2],
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<GoalHandle> {
        use crate::units::goal_obj::GoalMutation;
        use crate::units::goal_spec::{finish, Order};
        let prepared = self.owner.update_in(sim_world, |w| {
            member_ids(w, group, ids);
            let first = *ids.first()?;
            Order::Spec(&EeGoalSpec::Unload { first, tile, b1c: false }).prepare_in(w)
        })?;
        GoalHandle::live(Some(finish(self.owner, prepared, sim_world)))
    }
    fn read_group(
        &mut self,
        group: GroupRef,
        out: &mut Vec<u32>,
        request: GroupRead<'_>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        let mut request = request;
        let pending = {
            let world = &*sim_world;
            member_ids(world, group, out);
            if let GroupRead::Airport { player, target, result } = &mut request {
                let player = *player;
                **result = target.as_ref().zip(player).and_then(|(target, player)| target.resolve(world, player));
            }
            request.needs_draw(out).then(|| world.defer_gameplay_draw())
        };
        request.finish(
            self,
            out,
            |host, len, sim_world| {
                let draw = pending?.finish(host.owner, sim_world)?;
                Some(ee_base::random::RandomStream::integer_from_draw(draw, 0, len as i32 - 1) as usize)
            },
            sim_world,
        )
    }
    fn goal_new(&mut self, spec: &EeGoalSpec, sim_world: &mut crate::World) -> Option<GoalHandle> {
        // SAFETY: the sweep runs on the simulation's thread holding the world (goal_spec.rs)
        GoalHandle::live(crate::units::goal_spec::new_goal_in(self.owner, spec, sim_world))
    }
    fn goal_release(&mut self, goal: GoalHandle, sim_world: &mut crate::World) {
        crate::units::goal_obj::delete_goal_in(self.owner, goal.id(), sim_world);
    }
    // SAFETY (each call below): the references are objects the host handed out (the sender, its selection, a
    // group from active_group_new) and live for the body's call
    fn active_group_new(&mut self, player: Option<PlayerHandle>, sim_world: &mut crate::World) -> GroupRef {
        GroupRef::Live(go::new(
            &mut GameGroups::for_owner(self.owner),
            crate::world::group::GroupKind::Active,
            player,
            0,
            sim_world,
        ))
    }
    fn form_group(
        &mut self,
        player: Option<PlayerHandle>,
        selection: GroupRef,
        formation: Formation,
        sim_world: &mut crate::World,
    ) -> Option<GroupRef> {
        let GroupRef::Live(selection) = selection else {
            return None;
        };
        let player = player?;
        let (group, resource) =
            go::form_group(&mut GameGroups::for_owner(self.owner), player, selection, formation, sim_world)?;
        if resource.is_some() {
            crate::units::ag::spread_around_resource(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group,
                resource,
                sim_world,
            );
        }
        Some(GroupRef::Live(group))
    }
    fn group_release(&mut self, group: GroupRef, sim_world: &mut crate::World) {
        go::dereference(&mut GameGroups::for_owner(self.owner), group.id(), sim_world)
    }
    fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        let Some(player) = player else { return };
        GameGroups::for_owner(self.owner).player_groups_push(
            player,
            crate::units::group_obj::GroupList::Pending,
            group.id(),
            sim_world,
        )
    }
    fn queued_heading(&mut self, group: GroupRef, to: [f32; 2], sim_world: &crate::World) -> Option<f32> {
        go::queued_heading(sim_world, group.id(), to)
    }
    fn group_keep_mobile(&mut self, group: GroupRef, sim_world: &mut crate::World) {
        crate::units::ag::keep_mobile(&mut AgGame { owner: self.owner, markers: self.markers }, group.id(), sim_world)
    }
    fn group_order(
        &mut self,
        group: GroupRef,
        goal: GroupGoal,
        queued: bool,
        action: EEUnitActionID,
        start: GroupStart,
        sim_world: &mut crate::World,
    ) {
        let mut game = AgGame { owner: self.owner, markers: self.markers };
        game.issue(group.id(), goal, queued, action, start, sim_world);
    }
    fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        let Some(player) = player else { return };
        crate::units::selection::acknowledge_group(self.owner, player, group.id(), sim_world);
    }
    // SAFETY (each call below): plain values, and objects the host handed out as above; a unit id the host
    // resolves through the registry (the units a body names are alive for its call)
    fn map_height(&mut self, x: f32, y: f32, sim_world: &crate::World) -> Option<f32> {
        // The order grid is rectangular but the playable mesh is a
        // diamond. Only valid tiles own all four points for interpolation.
        if !(x.is_finite() && y.is_finite() && x >= 0. && y >= 0.) {
            return None;
        }
        crate::units::rec::MapSource::Order.read(
            self.owner,
            |_, map| {
                let terrain = &map.terrain;
                terrain.is_valid_tile(x as u32, y as u32).then(|| terrain.mesh_z(x, y))
            },
            sim_world,
        )?
    }
    fn group_keep_ground_attackers(&mut self, group: GroupRef, sim_world: &mut crate::World) {
        go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 1, sim_world)
    }
    fn send_group_command(
        &mut self,
        group: GroupRef,
        target: u32,
        player: Option<PlayerHandle>,
        command: CommandMarker,
        queue: i32,
        sim_world: &mut crate::World,
    ) {
        if self.markers {
            crate::units::ag_host::MarkerSource::Player { player, target, queue }.send(group.id(), command, sim_world);
        }
    }
    fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, sim_world: &mut crate::World) {
        let Some(player) = player else { return };
        crate::units::selection::Speaker::Live(unit).play(&mut GameGroups::for_owner(self.owner), player, sim_world)
    }
    fn patrol_leader(
        &mut self,
        member: OrderMember,
        nearest: bool,
        sim_world: &crate::World,
    ) -> Option<(u32, Option<u32>)> {
        self.route_leader(
            member,
            |unit, order| {
                let point = if nearest { order.town_patrol_point(self.town_capture) } else { None };
                (unit, point)
            },
            sim_world,
        )
    }
    fn patrol_add_unit_tile(
        &mut self,
        unit: u32,
        target: u32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        if let Some(player) = player {
            pg::PatrolAppend::Target { unit, target }.issue(self.owner, player, sim_world)
        }
    }
    fn unit_patrol_group(&mut self, unit: u32, sim_world: &crate::World) -> Option<PatrolGroupId> {
        self.view_of(unit, |_, u| u.patrol_group_id(), sim_world).flatten()
    }
    fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], sim_world: &mut crate::World) {
        crate::units::ag::spread_around_tile(
            &mut AgGame { owner: self.owner, markers: self.markers },
            group.id(),
            [x as i32, y as i32],
            false,
            sim_world,
        )
    }
    fn unit_add_build_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
        uh::unit_add_build_target(&mut UhGame(self.owner), unit, target, sim_world)
    }
    fn unit_order_repair(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
        uh::unit_order_repair(&mut UhGame(self.owner), unit, target, sim_world)
    }
    fn group_add_member(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
        go::CommandMember::Linked(unit).join(self.owner, group.id(), sim_world)
    }
    fn group_keep_non_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World) {
        go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 0, sim_world)
    }
    fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, sim_world: &mut crate::World) {
        if let Some(player) = player {
            uh::patrol_new_lone(&mut UhGame(self.owner), player, x, y, sim_world)
        }
    }
    fn patrol_target(
        &mut self,
        member: OrderMember,
        player: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> Option<PatrolTarget> {
        self.route_leader(
            member,
            |unit, order| {
                if order.world.command_unit(unit, None).unit_type == Some(known::unit::PATHPOINT) {
                    let route = order.world.command_member(unit).and_then(|u| u.patrol_group_id());
                    PatrolTarget::Insert(PatrolInsert {
                        unit,
                        object: order.handle,
                        route,
                        sender: order.sender_id(player),
                    })
                } else {
                    PatrolTarget::Goal(order.patrol_route())
                }
            },
            sim_world,
        )
    }
    fn patrol_insert_point_at(
        &mut self,
        at: PatrolInsert,
        x: f32,
        y: f32,
        _: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        if let Some(route) = at.route {
            pg::game_insert_at(self.owner, route, x, y, at.sender, at.object, sim_world)
        }
    }
    fn patrol_add_point(
        &mut self,
        route: Option<PatrolGroupId>,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        if let Some((group, player)) = route.zip(player) {
            pg::PatrolAppend::Tile { group, at: [x as i32, y as i32] }.issue(self.owner, player, sim_world)
        }
    }
    fn goal_patrol_add_point(
        &mut self,
        goal: &GoalHandle,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        // a goal the host created and nothing consumed yet
        if let Some(player) = player {
            uh::goal_patrol_add_point(&mut UhGame(self.owner), Some(goal.id()), x, y, player, sim_world)
        }
    }
    fn group_spread_around_unit(
        &mut self,
        group: GroupRef,
        target: u32,
        [x, y]: [i64; 2],
        sim_world: &mut crate::World,
    ) {
        let target = crate::units::ag::SpreadTarget::Live(target);
        crate::units::ag::spread_around_unit(
            &mut AgGame { owner: self.owner, markers: self.markers },
            group.id(),
            target,
            [x as i32, y as i32],
            sim_world,
        )
    }
    fn unit_complex_id(&mut self, unit: u32, sim_world: &crate::World) -> u32 {
        // `GetComplexUnit()`: `complex_unit`
        self.view_of(unit, |world, u| u.complex_unit_in(world).map_or(EE_UNIT_ID_NONE, |c| c.id()), sim_world)
            .unwrap_or(EE_UNIT_ID_NONE)
    }
    fn path_to_point(
        &mut self,
        member: OrderMember,
        x: f32,
        y: f32,
        sim_world: &crate::World,
    ) -> Option<(f32, f32, f32)> {
        self.route_leader(member, |_, order| order.path_to_point(x, y), sim_world)
    }
    fn group_keep_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World) {
        go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 2, sim_world)
    }
    fn wall_plan(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        start: (f32, f32),
        end: (f32, f32),
        sim_world: &mut crate::World,
    ) -> Vec<Option<UnitHandle>> {
        let mut pieces = Vec::new();
        let Some(player) = player else { return pieces };
        crate::units::uu_ffi::plan_wall_in(
            self.owner,
            ([start.0, start.1], [end.0, end.1]),
            crate::units::uu_ffi::WallSource::Technology { player, technology },
            crate::units::uu_world::WallPlacement::Foundation,
            false,
            &mut pieces,
            sim_world,
        );
        pieces
    }
    fn wall_build(&mut self, group: GroupRef, pieces: &[Option<UnitHandle>], sim_world: &mut crate::World) {
        crate::units::uu_ffi::build_wall(self.owner, group.id(), pieces, sim_world)
    }
    fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], sim_world: &mut crate::World) {
        crate::units::ag::spread_around_tile(
            &mut AgGame { owner: self.owner, markers: self.markers },
            group.id(),
            [x as i32, y as i32],
            true,
            sim_world,
        )
    }
    fn unit_can_unload(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
        self.choose_transport(&[unit], None, sim_world).is_some()
    }
    fn choose_transport(
        &mut self,
        ids: &[u32],
        goal: Option<&GoalHandle>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        let (unit, assignment) = (|world: &crate::World| {
            let id = ids.iter().copied().find(|&id| crate::units::goal_spec::can_unload_in(world, id))?;
            let assignment = goal.map(|g| crate::units::goal_spec::transport_assignment(world, g.id(), id));
            Some((id, assignment))
        })(sim_world)?;
        // SetTransport can release the old transport and re-enter the world.
        if let Some((call, complex)) = assignment {
            call.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::Unit(complex), sim_world);
        }
        Some(unit)
    }
    fn goal_can_unload(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> bool {
        // SAFETY: as above
        crate::units::goal_spec::can_unload_goal_in(self.owner, goal.id(), sim_world)
    }
    fn building_technology(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        builder: BuildingRequest,
        sim_world: &mut crate::World,
    ) -> Option<(u32, ClassId, i32)> {
        use std::ops::ControlFlow::{Break, Continue};
        let player = player?;
        sim_world.prepare_update(|world| {
            let Some(unit) = builder.first(|group| member_in(world, group, 0)) else { return Break(None) };
            let Some((class, capitols)) =
                crate::units::commands::BuildingTechnology(technology).read(world, Some(player))
            else {
                return Break(None);
            };
            let choice = (unit, class, capitols);
            if matches!(builder, BuildingRequest::Preview(_)) {
                return Break(Some(choice));
            }
            if BuildingRequest::blocked(class, capitols) {
                return Break(None);
            }
            // CanProduce may initialize a computer player's population cap.
            Continue(move |world: &mut crate::World| {
                crate::units::player_kind::can_produce_in(
                    world,
                    player,
                    (Some(technology), Some(known::unit::CITIZEN), 1),
                    true,
                    3,
                    None,
                )
                .then_some(choice)
            })
        })
    }
    fn can_place_on_tile(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        sim_world: &crate::World,
    ) -> bool {
        // EECanPlaceOnTile(player, type, x, y, false, true) (uu_ffi.rs)
        crate::units::uu_ffi::can_build_at(self.owner, player, unit_type, [x as i32, y as i32], true, sim_world)
    }
    fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, sim_world: &mut crate::World) {
        self.collect_farms(crate::units::grp_fwd_view::FarmSearch::Site(unit), out, sim_world)
    }
    fn sort_farms(&mut self, farms: &mut [u32], worker: u32, greater: bool, sim_world: &crate::World) -> (i64, i64) {
        UnitQueries::order(worker).inspect_target_for(
            self.owner,
            |order| {
                let at = order.world.unit_record(worker).map_or((0, 0), |u| (u.tile_x, u.tile_y));
                uh::sort_farms(order.world, farms, at.0, at.1, greater);
                at
            },
            sim_world,
        )
    }
    fn unit_add_farm_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
        crate::units::cu_cargo::BuildOrder::Live { unit, target }.append(self.owner, sim_world);
    }
    fn unit_order_build(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
        crate::units::cu_cargo::BuildOrder::Live { unit, target }
            .repair(&mut crate::units::cu_body::game::Game::for_owner(self.owner), sim_world);
    }
    fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, sim_world: &mut crate::World) {
        uh::unit_start_action(&mut UhGame(self.owner), unit, action, sim_world)
    }
    fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, sim_world: &crate::World) -> u32 {
        sites.clear();
        let mut notes = crate::units::gather_world::FarmNotes::default();
        let farm = UnitQueries::order(unit).inspect_target_for(
            self.owner,
            |order| {
                let farm = order.load_farm();
                if farm != EE_UNIT_ID_NONE {
                    let handles = notes.drop_sites(order.world, order.target(farm));
                    sites.extend(
                        handles
                            .iter()
                            .map(|&site| order.world.units().get_by_handle(site).map_or(0, |u| u.rts.unit_id)),
                    );
                }
                farm
            },
            sim_world,
        );
        notes.publish(sim_world);
        farm
    }
    fn can_take(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
        UhGame(self.owner).can_deliver(unit, target, false, sim_world)
    }
    fn can_drop_carried(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
        UhGame(self.owner).can_deliver(unit, target, true, sim_world)
    }
    fn unit_drop_gathered(&mut self, unit: u32, sim_world: &mut crate::World) {
        crate::units::cu_misc::replace_resource(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::units::step::StepUnit::Live(unit),
            None,
            sim_world,
        );
    }
    fn prepare_shifted_work(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
        let handle = crate::units::ffi::UnitLookup::Live.resolve_in(sim_world, unit);
        let Some(worker) = sim_world.units_mut().get_by_handle_mut(handle) else { return false };
        let cx = &mut worker.complex;
        // The first repair can still be waiting for the idle action, even
        // before the worker has a goal. Include it in queue_and_refresh.
        if !cx.citizen_build_queue.is_empty() {
            cx.has_shift_queued_build = true;
            return true;
        }
        cx.goal_state.is_some()
    }
    fn work_farm(&mut self, farm: u32, unit: u32, queued: bool, sim_world: &mut crate::World) {
        crate::units::uu_body::work_farm(
            &mut crate::units::uu_body::game::Game::for_owner(self.owner),
            farm,
            unit,
            queued,
            sim_world,
        );
    }
    fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, sim_world: &mut crate::World) {
        // the unit's SetGoal(goal, 0, 0) (goals.rs); the unit takes the goal
        crate::units::goals::set_order_goal(self.owner, unit, goal.id(), sim_world);
    }
    fn finish_pending_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        let Some(player) = player else { return };
        GameGroups::for_owner(self.owner).end_order(group.id(), go::OrderEnd::FinishPending(player), sim_world);
    }
    fn calamity_of(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        sim_world: &crate::World,
    ) -> Option<(Option<CalamityClassHandle>, Option<EECalamityEnum>, bool)> {
        let (class, kind, all) = uh::calamity_of(&mut UhGame(self.owner), player, technology, sim_world);
        class.map(|class| (Some(class), kind, all))
    }
    fn cast_member(
        &mut self,
        player: Option<PlayerHandle>,
        request: CastRequest<OrderMember>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        (|world: &crate::World| {
            let request = request.resolve(|group, index| member_in(world, group, index))?;
            Some((request.unit, request.read(world, player)))
        })(sim_world)
    }
    fn caster(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        unit: u32,
        check: CastCheck,
        sim_world: &crate::World,
    ) -> Option<Eligibility> {
        {
            let world = sim_world;
            crate::units::commands::Caster { unit, technology, check }.read(world, player)
        }
    }
    fn unit_player(&mut self, unit: u32, sim_world: &crate::World) -> Option<PlayerHandle> {
        // the unit's player
        self.view_of(unit, |world, u| u.player_in(world).map(|p| p.key()), sim_world).flatten()
    }
    fn group_split_calamity_casters(
        &mut self,
        group: GroupRef,
        class: Option<CalamityClassHandle>,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        target: u32,
        sim_world: &mut crate::World,
    ) {
        crate::units::ag::split_calamity_casters(
            &mut AgGame { owner: self.owner, markers: self.markers },
            group.id(),
            crate::units::ag::CastOrder { player, class, technology, target },
            sim_world,
        );
    }
    fn goal_clone(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> Option<GoalHandle> {
        // SAFETY: a goal the host created and nothing consumed
        GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal.id(), sim_world))
    }
    fn group_remove_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
        // `UnitOf(unit)->GetComplexUnit()`
        let complex = self.view_of(unit, |world, u| u.complex_key_in(world), sim_world);
        if let Some(complex) = complex.flatten() {
            go::remove_unit(&mut GameGroups::for_owner(self.owner), group.id(), complex, sim_world)
        }
    }
    fn unit_clear_goals(&mut self, unit: u32, sim_world: &mut crate::World) {
        crate::units::cu_life::clear_actor_goals(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::units::step::StepUnit::Live(unit),
            0,
            sim_world,
        );
    }
    fn player_selection(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> GroupRef {
        {
            let world = sim_world;
            crate::world::PlayerView::from_world_handle(world, player).map_or(GroupRef::default(), |p| {
                p.player().objects.active_group.map_or(GroupRef::Missing, GroupRef::Live)
            })
        }
    }
    fn rally_attack(
        &mut self,
        target: u32,
        viewer: Option<PlayerHandle>,
        aircraft: Option<u32>,
        sim_world: &crate::World,
    ) -> bool {
        UnitQueries::order(target).inspect_target_for(
            self.owner,
            |order| order.rally_attack(target, viewer, aircraft),
            sim_world,
        )
    }
    fn unit_max_hit_points(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.view_of(unit, |_, u| u.stats().map_or(0, |s| s.upgrade().fields.max_hit_points), sim_world).unwrap_or(0)
    }
    fn unit_garrison_capacity(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.view_of(
            unit,
            |world, u| u.class_in(world).map_or(0, |c| c.unit_class().fields.garrison_capacity),
            sim_world,
        )
        .unwrap_or(0)
    }
    fn unit_has_tile_node(&mut self, unit: u32, sim_world: &crate::World) -> bool {
        self.view_of(unit, |_, u| u.has_tile_node(), sim_world).unwrap_or(false)
    }
    fn next_rally_member(
        &mut self,
        units: &mut std::vec::IntoIter<u32>,
        building_type: Option<ClassId>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        if units.len() == 0 {
            return None;
        }
        units.find_map(|unit| {
            let airplane = sim_world.rally_member(unit, building_type)?;
            if crate::units::rally::needs_rally_queue(building_type, airplane)
                && sim_world.command_member(unit)?.goal_queue_count_in(sim_world) < 2
            {
                return None;
            }
            Some((unit, airplane))
        })
    }
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: RallySlot, sim_world: &mut crate::World) {
        let index = queue.record();
        let actor = crate::units::goals::QueuePass::clear_order(self.owner, unit, queue.index(), sim_world);
        crate::units::cu_misc::finish_queue_clear(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            actor,
            index,
            sim_world,
        );
    }
    fn unit_clear_all_goal_queues(&mut self, unit: u32, sim_world: &mut crate::World) {
        crate::units::cu_small::clear_actor_queues(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::units::goals::QueueActor::Live(unit),
            sim_world,
        );
    }
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: RallySlot, sim_world: &mut crate::World) {
        crate::units::goals::queue_and_refresh(
            self.owner,
            UnitQueries::order(unit),
            crate::units::goals::QueueEntry { index: queue.index(), goal: Some(goal.id()) },
            sim_world,
        )
    }
    fn unit_queue_timer(&mut self, unit: u32, queue: RallySlot, ms: i32, sim_world: &mut crate::World) {
        use crate::units::{
            goal_obj::GoalMutation,
            goals::{QueueCommand, TimerUpdate},
        };
        let update = TimerUpdate::Restart { delay: ms };
        (unit, QueueCommand::Timer { index: queue.index(), update }).commit_for(self.owner, sim_world);
    }
    fn unit_goal_clone(&mut self, unit: u32, sim_world: &mut crate::World) -> Option<GoalHandle> {
        // goal_state->Clone()
        let goal = self.view_of(unit, |_, u| u.goal_id(), sim_world).flatten()?;
        // SAFETY: the unit's live goal
        GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal, sim_world))
    }
    fn garrison_rally_load(&mut self, garrison: u32, sim_world: &mut crate::World) -> Option<GoalHandle> {
        GoalHandle::live(uh::garrison_rally_load(&mut UhGame(self.owner), garrison, sim_world))
    }
    fn object_record(&mut self, unit: u32, sim_world: &crate::World) -> Option<EeUnitRecord> {
        self.view_of(unit, |world, u| selected_object(world, unit, u), sim_world)
    }
    fn unit_air_traffic_type(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.view_of(
            unit,
            |world, u| u.class_in(world).map_or(0, |c| c.unit_class().fields.air_traffic_type),
            sim_world,
        )
        .unwrap_or(0)
    }
    fn unit_queue_clear(&mut self, unit: u32, queue: RallySlot, sim_world: &mut crate::World) {
        crate::units::goals::clear_order_queue(self.owner, unit, queue.index(), sim_world);
    }
    fn unit_clear_air_traffic(&mut self, unit: u32, sim_world: &mut crate::World) {
        crate::units::atc::clear_order(self.owner, unit, sim_world);
    }
    fn unit_refresh_goals(&mut self, unit: u32, sim_world: &mut crate::World) {
        use crate::units::{goal_obj::GoalMutation, goals::QueueCommand};
        (unit, QueueCommand::Refresh).commit_for(self.owner, sim_world);
    }
    fn unit_clear_build_targets(&mut self, unit: u32, sim_world: &mut crate::World) {
        use crate::units::{
            cu_world::{drain_build_targets, BuildQueueStep},
            step::StepUnit,
        };
        drain_build_targets(self.owner, StepUnit::Live(unit), BuildQueueStep::Start, sim_world);
    }
    fn unit_action_changed(&mut self, unit: u32, sim_world: &mut crate::World) {
        UnitQueries::order(unit)
            .inspect_target_for(
                self.owner,
                |order| crate::units::uck_kinds::ActionChange::for_unit(order.world, order.handle),
                sim_world,
            )
            .deliver(self.owner, sim_world);
    }
    fn unit_halt(&mut self, unit: u32, sim_world: &mut crate::World) {
        use crate::units::{
            cu_world::{drain_build_targets, BuildQueueStep},
            step::StepUnit,
        };
        let handle = drain_build_targets(self.owner, StepUnit::Live(unit), BuildQueueStep::Start, sim_world);
        crate::units::cu_misc::finish_halt(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            handle,
            sim_world,
        );
    }
    fn unit_load_traits(&mut self, unit: u32, sim_world: &crate::World) -> LoadTraits {
        UnitQueries::order(unit).inspect_target_for(self.owner, |order| order.load_traits(), sim_world)
    }
    fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
        self.view_of(
            part,
            |world, unit| {
                let id = unit.complex_unit_in(world)?.id();
                if id == EE_UNIT_ID_NONE {
                    return None;
                }
                let carrier = UnitQueries::order(id).resolve(world);
                Some(LoadCarrier {
                    id,
                    goal: LoadGoalRef::live(carrier.load_goal(kind)),
                    traits: carrier.load_traits(),
                })
            },
            sim_world,
        )?
    }
    fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], sim_world: &mut crate::World) {
        if units.is_empty() {
            return;
        }
        let Some(goal) = goal.id() else { return };
        crate::units::goal_calls::append_load_order(
            self.owner,
            crate::units::load::AddPassengers::Registered(goal, units),
            sim_world,
        );
    }
    fn load_goal_new(
        &mut self,
        kind: EEUnitGoalKind,
        carrier: u32,
        units: &[u32],
        flag: bool,
        sim_world: &mut crate::World,
    ) -> LoadGoalRef {
        LoadGoalRef::live(Some(crate::units::goal_calls::load_order(self.owner, kind, flag, carrier, units, sim_world)))
    }
    fn load_goal_fields(&mut self, goal: LoadGoalRef, sim_world: &crate::World) -> (bool, i32, i32) {
        crate::units::load::order_fields(self.owner, goal.id(), sim_world)
    }
    fn load_goal_clone(&mut self, goal: LoadGoalRef, sim_world: &mut crate::World) -> Option<GoalHandle> {
        // SAFETY: a live load goal the unit's queue holds
        GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal.id(), sim_world))
    }
    fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, sim_world: &mut crate::World) {
        crate::units::goals::set_order_goal(self.owner, unit, goal.id().expect("a load goal"), sim_world);
    }
    fn order_warning(
        &mut self,
        player: Option<PlayerHandle>,
        [x, y]: [i64; 2],
        warning: OrderWarning,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{player::PlayerEdit, player_events::EventBatch};
        let Some(player) = player else { return };
        let mut batch = EventBatch::message(player, (x as i32, y as i32), warning.message());
        while let Some(boundary) = PlayerEdit::run(self.owner, player, |edit| batch.advance(edit.world), sim_world) {
            boundary.deliver(self.owner, sim_world);
        }
    }
    fn group_add_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
        go::CommandMember::Live(unit).join(self.owner, group.id(), sim_world)
    }
    fn transport_filter(
        &mut self,
        transport: u32,
        units: &mut Vec<u32>,
        rejected: &mut Vec<u32>,
        sim_world: &crate::World,
    ) {
        // the kept ids in place, the rejected as the first `gone` of a zeroed buffer as long as the units
        let (kept, out) = crate::units::ucn_noted::filter_order(self.owner, transport, units, sim_world);
        let gone = units.len() - kept.len().min(units.len());
        let mut buffer = vec![0u32; units.len()];
        for (slot, id) in buffer.iter_mut().zip(out) {
            *slot = id;
        }
        units.truncate(kept.len());
        let n = units.len();
        units.copy_from_slice(&kept[..n]);
        rejected.extend_from_slice(&buffer[..gone]);
    }
    fn unit_queue_research(&mut self, unit: u32, technology: TechnologyId, front: bool, sim_world: &mut crate::World) {
        crate::units::cu_cargo::queue_order(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            technology,
            front,
            sim_world,
        );
    }
    fn hack_placement(
        &mut self,
        sender: Option<PlayerHandle>,
        request: hack::Request,
        sim_world: &crate::World,
    ) -> (Option<ClassId>, Option<hack::Placement>) {
        request.read(sim_world, sender)
    }
    fn hack_create_unit(&mut self, unit_type: ClassId, x: f32, y: f32, player: PlayerId, sim_world: &mut crate::World) {
        uh::hack_create_unit(&mut UhGame(self.owner), unit_type, x, y, player, sim_world)
    }
}

impl crate::units::research::ResearchRead for &crate::World {
    fn research_node(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
    ) -> Option<crate::units::research::ResearchNode> {
        let world = *self;
        let node = uh::ResearchOptions(technology).read(world, player)?;
        Some(crate::units::research::ResearchNode {
            kind: node.kind,
            hero: node.hero,
            scenario: node.hero && crate::units::player::Scenario.read(world, player),
            bundeswehr: node.bundeswehr,
            makes_unit: node.makes_unit,
            epoch: node.epoch,
        })
    }
    fn research_candidate(&mut self, unit: u32, building_type: Option<ClassId>) -> crate::units::research::Candidate {
        let world = *self;
        world
            .command_member(unit)
            .map(|u| {
                let complex = u.complex_unit_in(world).map_or(EE_UNIT_ID_NONE, |c| c.id());
                let selected = world.unit_record(unit).unwrap_or_else(|| selected_object(world, unit, &u));
                crate::units::research::Candidate::check(
                    complex,
                    Some(selected),
                    building_type,
                    || {
                        u.class_in(world).is_some_and(|c| {
                            crate::units::cls_answers::shares_research(
                                &c.unit_class().fields,
                                building_type.unwrap_or_default(),
                            )
                        })
                    },
                    // The fallback object record deliberately is not built.
                    || world.unit_record(complex).is_some_and(|record| record.built),
                )
            })
            .unwrap_or(crate::units::research::Candidate { complex: EE_UNIT_ID_NONE, eligible: false })
    }
    fn unit_research_state(&mut self, unit: u32) -> (usize, Option<TechnologyId>, bool) {
        // GetBuildQueueSize(), current_research, is_disabled
        self.command_member(unit)
            .map(|u| {
                let complex = u.complex_fields();
                (u.build_queue_len(), complex.current_research, complex.is_disabled)
            })
            .unwrap_or_default()
    }

    fn building(&mut self, id: u32) -> Option<ClassId> {
        self.unit_record(id).filter(|u| u.owner == id >> 24 && u.hit_points > 0).and_then(|u| u.unit_type)
    }
    fn members(&mut self, selection: GroupRef, ids: &mut Vec<u32>) {
        member_ids(self, selection, ids);
    }
    fn alive(&mut self, id: u32) -> bool {
        self.unit_record(id)
            .map_or_else(|| self.command_member(id).is_some_and(|u| u.hit_points() > 0), |u| u.hit_points > 0)
    }
}

impl ConstructionHost for GameHost<&dyn GameWorld> {
    fn granary_farms(&mut self, building: u32, first: u32, farms: &mut Vec<u32>, sim_world: &mut crate::World) {
        self.collect_farms(crate::units::grp_fwd_view::FarmSearch::Granary { building, first }, farms, sim_world)
    }

    fn make_building(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        sim_world: &mut crate::World,
    ) -> u32 {
        let Some(player) = player else { return EE_UNIT_ID_NONE };
        let building =
            crate::units::uu_body::game::place(self.owner, player, unit_type, [x as i32, y as i32], sim_world);
        if building.is_none() {
            return EE_UNIT_ID_NONE;
        }
        UnitQueries { unit: building, class: None }.inspect_target_for(
            self.owner,
            |target| target.unit().map_or(0, |u| u.rts.unit_id),
            sim_world,
        )
    }

    fn hack_create_building(
        &mut self,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        player: PlayerId,
        sim_world: &mut crate::World,
    ) {
        uh::hack_create_building(
            &mut UhGame(self.owner),
            unit_type,
            x,
            y,
            player,
            |complex, sim_world| {
                crate::units::cu_body::game::complete_building(self.owner, Some(complex), false, sim_world);
            },
            sim_world,
        )
    }
}
