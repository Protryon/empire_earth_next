use super::super::{herd::*, EditUnit, UnitKey};
use super::*;
use crate::astar::continent_grid::TilePoint;
use crate::astar::objects;
use ee_base::math::types::Ge3DPoint;
use ee_data::known;

struct HerdArea(Option<HerdHandle>);
impl Selection for HerdArea {
    type Matched<'w> = &'w objects::EeAStarAreaObj;
    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        objects::area_ref_in(world.areas(), world.towns(), self.0)
    }
}

pub(crate) fn is_placed_animal(w: &crate::World, u: &crate::world::Unit) -> bool {
    let Some(class) = u.unit.unit_class.and_then(|id| w.class(id)) else { return false };
    matches!(class.fields.family, known::family::ANIMAL | known::family::FISH)
        && w.data.find_animal_id(i32::from(class.fields.unit_type.raw())).is_some()
        && u.rts.tile_xy.is_some()
}

/// Resolve a part and its animal class against the same unit arena.
pub fn is_animal_on_map_in(world: &crate::World, unit: UnitHandle, already_complex: bool) -> bool {
    let Some(part) = world.units().get_by_handle(unit) else { return false };
    if already_complex {
        is_placed_animal(world, part)
    } else {
        part.unit.complex_unit.and_then(|id| world.units().get(id)).is_some_and(|u| is_placed_animal(world, u))
    }
}

fn within_range(w: &crate::World, herd: HerdHandle, [x, y]: [i32; 2], continent: u16, radius_squared: i32) -> bool {
    let id = order_terrain(w).map_or(0, |r| r.continent_id_at_in(w, TilePoint { x, y }));
    if id != continent && continent != 0 {
        return false;
    }
    let point = TilePoint::new(x, y);
    let inside = crate::astar::area_ops::hull_contains_in(w, herd, point);
    within_radius([x, y], radius_squared, inside, || {
        crate::astar::area_ops::closest_in(w, herd, point).map(|p| (p.x, p.y)).unwrap_or_default()
    })
}

/// A placed animal has already passed the roster's eligibility check.
/// Read the unit once for the entire candidate walk.
pub(crate) fn placed_animal(world: &crate::World, unit: UnitHandle) -> Option<EeHerdUnit> {
    if !world.units().get_by_handle(unit).is_some_and(|u| is_placed_animal(world, u)) {
        return None;
    }
    crate::cp::read_unit_in(world, unit, |w, u| {
        let mut record = EeHerdUnit::default();
        unit_record(w, u, &mut record);
        record
    })
}

pub(crate) fn can_join(world: &crate::World, herd: HerdHandle, u: &EeHerdUnit) -> bool {
    let Some(fields) = world.areas().herd_fields(herd) else { return false };
    if !fields.has_room_for(u) {
        return false;
    }
    objects::area_ref_in(world.areas(), world.towns(), herd).is_none_or(|a| a.tiles.set.size() == 0)
        || within_range(world, herd, [u.tile.x, u.tile.y], fields.continent, fields.radius_squared)
}

pub(crate) type Game<'a> = crate::cp::player_game::Cp<'a, HerdContext>;

pub(crate) struct HerdContext {
    pub(crate) assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
    data: std::sync::Arc<ee_data::tables::SimulationData>,
    pub(crate) herd: Option<HerdHandle>,
    pub(crate) runtime: objects::AreaRuntime,
}

struct HerdHull<'a> {
    herd: Option<HerdHandle>,
    territory: HerdTerritory<'a>,
}
impl PlayerMutation for HerdHull<'_> {
    type Output = EeHerdRect;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let points: Vec<_> = match self.territory {
            HerdTerritory::Tiles(tiles) => tiles.iter().map(|t| TilePoint { x: t.x, y: t.y }).collect(),
            HerdTerritory::Restore { fields, keep_continent } => {
                fields.target = restore_link(world, fields.target, None);
                let units = &fields.lists.units;
                if !keep_continent && !units.is_empty() {
                    let first = SavedMember(units[0]).handle_in(world);
                    fields.continent = continent_at_unit(world, first);
                }
                if let Some(loaded) = &fields.lists.loaded_tiles {
                    loaded.iter().map(|t| TilePoint { x: t.x, y: t.y }).collect()
                } else {
                    units
                        .iter()
                        .rev()
                        .map(|&id| {
                            SavedMember(id).select_in(world).map_or(TilePoint { x: 0, y: 0 }, |u| {
                                let [x, y] = u.rts.tile_or_far();
                                TilePoint { x, y }
                            })
                        })
                        .collect()
                }
            }
        };
        crate::astar::cm_host::area_create_in(world, self.herd, &points);
        bounds_in(world, self.herd)
    }
}

fn continent_at_unit(world: &crate::World, unit: Option<UnitHandle>) -> u16 {
    let (x, y) = crate::world::UnitView::from_world_handle(world, unit).map(|u| u.tile_or_far()).unwrap_or_default();
    let Some(r) = order_terrain(world) else { return 0 };
    if (x as u32) < r.width && (y as u32) < r.height {
        r.continent_id_at_in(world, TilePoint { x: x as i32, y: y as i32 })
    } else {
        0
    }
}

pub(crate) fn admit(
    world: &mut crate::World,
    herd: Option<HerdHandle>,
    fields: &EeHerdFields,
    unit: UnitHandle,
) -> Option<(EeHerdUnit, u16)> {
    // A populated territory accepts members unconditionally.
    // A new herd still requires an eligible animal and an open slot.
    let occupied = HerdArea(herd).select_in(world).is_some_and(|a| a.tiles.set.size() != 0);
    let mut u = member_record(world, unit);
    if !occupied
        && (!fields.has_room_for(&u) || !world.units().get_by_handle(unit).is_some_and(|v| is_placed_animal(world, v)))
    {
        return None;
    }
    let continent = continent_at_unit(world, Some(unit));
    (u.initialized, u.graze_time) = JoinHerd { unit, herd }.apply_in(world);
    Some((u, continent))
}

impl<'a> Game<'a> {
    pub(crate) fn for_herd(
        owner: &'a dyn GameWorld,
        herd: Option<HerdHandle>,
        runtime: objects::AreaRuntime,
        inputs: objects::HerdInputs,
    ) -> Self {
        Self { owner, ctx: HerdContext { herd, runtime, assets: inputs.assets, data: inputs.data } }
    }

    fn with_unit<R>(
        &self,
        handle: Option<UnitHandle>,
        read: impl FnOnce(&crate::World, &crate::world::Unit) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        UnitKey::from(handle).read_for(self.owner, |w, id| Some(read(w, w.units().get(id)?)), sim_world).flatten()
    }

    fn detach_unit(
        &self,
        handle: UnitHandle,
        change: impl FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.notify(EditUnit(UnitKey::from(handle), change), sim_world)
    }

    fn edit_unit(
        &self,
        handle: UnitHandle,
        change: impl FnOnce(&mut crate::world::Unit),
        sim_world: &mut crate::World,
    ) {
        self.detach_unit(
            handle,
            |unit| {
                change(unit);
                None
            },
            sim_world,
        );
    }

    /// `CanStandOn` (0xa1e75): walkable terrain, passable units and no other herd member (the `input` units) there.
    fn stand(
        &self,
        handle: UnitHandle,
        tile: EeHerdPoint,
        members: &[Option<SavedUnitId>],
        sim_world: &crate::World,
    ) -> bool {
        let (Ok(x), Ok(y)) = (u16::try_from(tile.x), u16::try_from(tile.y)) else { return false };
        let pos = crate::ids::TilePos::new(x, y);
        self.with_unit(
            Some(handle),
            |world, mover| {
                stand_nodes(world, mover, pos, members).is_some_and(|mut nodes| {
                    nodes.all(|(unit, blocked)| {
                        unit.is_some_and(|unit| {
                            crate::units::unit_calls::game::is_passable_by_in(world, unit, Some(handle))
                        }) && !blocked
                    })
                })
            },
            sim_world,
        )
        .unwrap_or(false)
    }

    /// `GiveGoal` (0xa31b4): a live, enabled, placed animal takes the goal and starts the action; else the goal is
    /// deleted.
    fn give_goal(
        &self,
        handle: Option<UnitHandle>,
        goal: Option<crate::ids::GoalId>,
        keep: bool,
        action: EEUnitActionID,
        sim_world: &mut crate::World,
    ) -> bool {
        let ok = self
            .with_unit(
                handle,
                |_, u| u.unit.hit_points > 0 && !u.complex.is_disabled && u.rts.tile_xy.is_some(),
                sim_world,
            )
            .unwrap_or(false);
        if let Some(handle) = handle.filter(|_| ok) {
            let owner = self.owner;
            crate::units::goals::set_goal(
                handle,
                goal,
                keep,
                0,
                &mut crate::units::goals::ScopedGoals(owner),
                sim_world,
            );
            crate::units::cu_body::start_action(
                &mut crate::units::cu_body::game::Game::for_owner(owner),
                Some(handle),
                action,
                sim_world,
            );
            crate::units::uck_kinds::game::current_action(owner, Some(handle), false, sim_world);
            return true;
        }
        if goal.is_some() {
            crate::units::goal_obj::goal_delete_in(self.owner, goal, sim_world);
        }
        false
    }
}

impl HerdHost for Game<'_> {
    fn random_long(&mut self, min: i32, max: i32, sim_world: &mut crate::World) -> i32 {
        ee_base::random::RandomStream::integer_from_draw(self.draw(sim_world), min, max)
    }
    fn cancel_request(&mut self, request: crate::ids::PathRequestId, sim_world: &mut crate::World) {
        crate::astar::request::cancel_and_release(self.owner, request, sim_world);
    }
    fn this(&self) -> Option<HerdHandle> {
        self.ctx.herd
    }
    fn animal_fields(&mut self, animal: u64) -> ee_data::tables::EeDataAnimalFields {
        self.ctx.data.animal_fields(animal).unwrap_or_default()
    }
    fn unit(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> EeHerdUnit {
        let mut r = EeHerdUnit::default();
        self.read_unit(u, |w, u| unit_record(w, u, &mut r), sim_world);
        r
    }
    fn member(&mut self, id: Option<SavedUnitId>, sim_world: &crate::World) -> Member {
        SavedMember(id).read_for(self.owner, |_, u| Member::from(u), sim_world).unwrap_or_default()
    }
    fn reference(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        crate::units::cu_fwd_view::add_unit_ref_in(self.owner, Some(u), sim_world);
    }
    fn dereference(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        crate::units::cu_fwd_view::release_unit_ref_in(self.owner, Some(u), sim_world);
    }
    fn set_herd(&mut self, u: UnitHandle, herd: Option<HerdHandle>, sim_world: &mut crate::World) {
        self.edit_unit(u, |u| u.complex.herd = herd, sim_world)
    }
    fn set_graze(
        &mut self,
        timers: GrazeTimers<'_>,
        sim_world: &mut crate::World,
    ) -> Option<(Vec<EeHerdPoint>, EeHerdUnit)> {
        self.notify(timers, sim_world)
    }
    fn draw(&mut self, sim_world: &mut crate::World) -> f32 {
        herd_draw(self.owner, &self.ctx.assets, sim_world)
    }
    fn game_time(&mut self) -> i32 {
        self.ctx.runtime.time.unwrap_or(-1)
    }
    fn targets(&mut self, query: TargetQuery, fields: &EeHerdFields, sim_world: &mut crate::World) -> Targets {
        use std::ops::ControlFlow::{Break, Continue};
        let mut next = TargetSearch::Begin { hunter: self.ctx.herd, fields, data: &self.ctx.data, query };
        loop {
            match self.notify(next, sim_world) {
                Break((targets, measurements)) => {
                    measurements.commit();
                    return targets;
                }
                Continue((release, region)) => {
                    release.finish(self.owner, sim_world);
                    next = TargetSearch::Resume(region);
                }
            }
        }
    }
    fn area_create(&mut self, territory: HerdTerritory<'_>, sim_world: &mut crate::World) -> EeHerdRect {
        self.notify(HerdHull { herd: self.ctx.herd, territory }, sim_world)
    }
    fn stand(
        &mut self,
        u: UnitHandle,
        tile: EeHerdPoint,
        members: &[Option<SavedUnitId>],
        sim_world: &crate::World,
    ) -> bool {
        Self::stand(self, u, tile, members, sim_world)
    }
    fn animal(&mut self, index: i32) -> u64 {
        self.ctx.data.animal_handle(index)
    }
    fn flee(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        let class = self.with_unit(Some(u), |w, _| crate::units::rec::unit_class_handle_in(w, u), sim_world).flatten();
        crate::units::cls_move_host::class_flee(self.owner, class, Some(u), sim_world);
    }
    fn can_damage(&mut self, unit: UnitHandle, ammo: i32, sim_world: &crate::World) -> bool {
        self.read_unit(unit, |w, u| vulnerable(w, u, ammo), sim_world).unwrap_or(false)
    }
    fn clear_attacker(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        if let Some(attacker) = self.detach_unit(u, |u| u.complex.last_attacker.take(), sim_world) {
            self.dereference(attacker, sim_world)
        }
    }
    fn held(&mut self, u: UnitHandle, index: usize, sim_world: &crate::World) -> Option<(UnitHandle, f32)> {
        self.with_unit(
            Some(u),
            |w, u| {
                let child = w.units().get(u.complex.held_units.get(index).copied().flatten()?)?;
                Some((child.key()?, child.complex.growth))
            },
            sim_world,
        )
        .flatten()
    }
    fn waypoint(&mut self, u: Option<UnitHandle>, index: usize, sim_world: &crate::World) -> Ge3DPoint {
        let [x, y, z] = self
            .with_unit(u, |_, u| u.waypoints.as_deref()?.get(index).map(|w| w.location), sim_world)
            .flatten()
            .unwrap_or_default();
        Ge3DPoint { x, y, z }
    }
    fn position(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> Ge3DPoint {
        self.with_unit(
            u,
            |_, u| {
                let m = u.physical_model.location.m;
                Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] }
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    fn distance_squared(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        self.with_unit(
            a,
            |w, u| {
                let other = w.units().get_by_handle(b)?;
                Some((u.physical_model.location.m, other.physical_model.location.m))
            },
            sim_world,
        )
        .flatten()
        .map_or(0., |(ma, mb)| crate::units::u12a_small::game::cu_distance_squared(&ma, &mb))
    }
    fn next_exit(
        &mut self,
        walk: &mut ExitWalk<'_>,
        sim_world: &mut crate::World,
    ) -> Option<(Option<UnitHandle>, EeHerdPoint)> {
        let (unit, point) = terrain_point(
            self.owner,
            &self.ctx.assets,
            |world| {
                let unit = walk.next_unit(world);
                (unit, unit.map(|_| TerrainTarget::Edge))
            },
            sim_world,
        );
        Some((unit?, point.unwrap_or(EeHerdPoint::new(OFF_MAP, OFF_MAP))))
    }
    fn flags(&mut self) -> (bool, bool) {
        self.ctx.runtime.transition
    }
    fn goal_attack(&mut self, u: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        let goal = crate::units::goal_calls::attack_in(self.owner, true, u, target, false, sim_world);
        self.give_goal(u, Some(goal), false, EEUnitActionID::kActionInitialAttackState, sim_world)
    }
    fn goal_move(
        &mut self,
        u: Option<UnitHandle>,
        at: Ge3DPoint,
        move_goal: MoveGoal,
        sim_world: &mut crate::World,
    ) -> bool {
        let goal = crate::units::goal_calls::goal_new_location_in(
            self.owner,
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [at.x, at.y, at.z],
                forced_move: move_goal.forced,
                should_face: move_goal.face,
                yaw: move_goal.heading,
                ..Default::default()
            },
            sim_world,
        );
        self.give_goal(u, Some(goal), move_goal.keep, EEUnitActionID::kActionPrepareToMove, sim_world)
    }
}

enum GrazingWork {
    Sample { unit: UnitHandle, area: Option<AreaRef>, origin: EeHerdPoint, continent: u16 },
    Move { unit: UnitHandle, tile: EeHerdPoint, side: i32 },
    ChooseMother,
    Birth(Option<(UnitHandle, BirthPlan)>),
}

fn grazing_member(world: &crate::World, id: Option<SavedUnitId>) -> (Option<UnitHandle>, EeHerdUnit) {
    let handle = SavedMember(id).handle_in(world);
    let mut info = EeHerdUnit::default();
    crate::cp::read_unit_in(world, handle, |w, u| unit_record(w, u, &mut info));
    (handle, info)
}

impl GrazingWalk {
    fn advance(&mut self, world: &crate::World, fields: &EeHerdFields) -> Option<GrazingWork> {
        if let Some((unit, tile, continent)) = self.check.take() {
            if let Some(side) = destination(world, tile, continent) {
                return Some(GrazingWork::Move { unit, tile, side });
            }
        }
        while let Some(id) = self.next_id(fields) {
            let (unit, u) = grazing_member(world, Some(id));
            // (a member that is gone has no command, so it is never due)
            let Some(unit) = unit.filter(|_| self.due(fields, &u)) else { continue };
            let manager = order_terrain(world);
            let area = manager.and_then(|r| r.tables().area(fields.graze_area_id));
            let EeHerdPoint { x, y } = u.tile;
            let continent = manager.map_or(0, |r| r.continent_id_at_in(world, TilePoint { x, y }));
            return Some(GrazingWork::Sample { unit, area, origin: u.tile, continent });
        }
        if !self.birth_due(fields) {
            return None;
        }
        let Some(prefer) = self.prefer_young else { return Some(GrazingWork::ChooseMother) };
        let animals = fields.lists.units.iter().rev().map(|&id| grazing_member(world, id));
        let parent = find_mother(animals, prefer);
        let plan = parent.and_then(|parent| Some((parent, Birth { parent, animal: fields.animal }.select_in(world)?)));
        Some(GrazingWork::Birth(plan))
    }
}

impl HerdTickHost for Game<'_> {
    fn area_point(&mut self, area: AreaRef, sim_world: &mut crate::World) -> EeHerdPoint {
        terrain_point(self.owner, &self.ctx.assets, |_| ((), Some(TerrainTarget::Area(area))), sim_world)
            .1
            .unwrap_or_default()
    }
    fn formation(
        &mut self,
        plan: Formation,
        ids: &[Option<SavedUnitId>],
        sim_world: &mut crate::World,
    ) -> (Vec<Option<UnitHandle>>, Vec<Slot>) {
        let mut next = CirclePlacement::Start(plan, ids, &self.ctx.assets);
        loop {
            match self.notify(next, sim_world) {
                std::ops::ControlFlow::Break(result) => return result,
                std::ops::ControlFlow::Continue(circle) => {
                    let radius = circle_radius(herd_draw(self.owner, &self.ctx.assets, sim_world));
                    next = CirclePlacement::Resume(circle, radius);
                }
            }
        }
    }
    fn next_grazing(
        &mut self,
        walk: &mut GrazingWalk,
        fields: &EeHerdFields,
        sim_world: &mut crate::World,
    ) -> Option<Grazing> {
        let (work, point) = terrain_point(
            self.owner,
            &self.ctx.assets,
            |world| {
                let work = walk.advance(world, fields);
                let target = match &work {
                    Some(GrazingWork::Sample { area, .. }) => area.map(TerrainTarget::Area),
                    _ => None,
                };
                (work, target)
            },
            sim_world,
        );
        Some(match work? {
            GrazingWork::Sample { unit, area, origin, continent } => {
                let tile = if area.is_none() { origin } else { point? };
                Grazing::Sample { unit, area, tile, continent }
            }
            GrazingWork::Move { unit, tile, side } => Grazing::Move { unit, tile, side },
            GrazingWork::ChooseMother => Grazing::ChooseMother,
            GrazingWork::Birth(plan) => {
                if let Some((parent, plan)) = plan {
                    self.birth(parent, plan, sim_world);
                }
                Grazing::ResetBirthTimer
            }
        })
    }
}
impl Game<'_> {
    fn birth(&mut self, parent: UnitHandle, plan: BirthPlan, sim_world: &mut crate::World) {
        let now = self.ctx.runtime.time.unwrap_or(0) as u32;
        let created = crate::units::uck_dispatch::game::create_unit(
            self.owner,
            plan.class,
            None,
            plan.tile,
            plan.player,
            false,
            sim_world,
        );
        // Creation can reenter AssignHerds. Validate the resulting object
        // and initialize its scale and timers in one world edit.
        let young = self.notify(Newborn { class: plan.class, created, growth: plan.growth, now }, sim_world);
        crate::units::cu_small::hold_unit(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            Some(parent),
            young,
            sim_world,
        );
    }
}
