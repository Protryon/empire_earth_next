//! Movement and pathfinding for live units.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::units::cls_host::ClsGame;
use crate::units::cls_move::{self as mv, MoveHost};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::uu::{EeUnitsUuUnit, SearchHost, UuHost};
use crate::units::uu_ffi;

use crate::units::uu_tiles::Tile;

use crate::units::{goal_obj, rec, waypoints};
/// A unit's tile (`GetTileX()`, `GetTileY()`).
fn tile_of(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> (i32, i32) {
    rec::with_unit_in(owner, unit, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or((0, 0))
}

/// A unit's player's id (`mPlayer->GetPlayerID()`).
fn player_of(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> i64 {
    rec::with_unit_and_class_in(owner, unit, |w, u, _| {
        u.rts.mPlayer.and_then(|id| w.player(id)).map(|pl| i64::from(pl.raw_id()))
    })
    .flatten()
    .unwrap_or(0)
}

fn point(p: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x: p[0], y: p[1], z: p[2] }
}

impl MoveHost for ClsGame<'_> {
    fn flee_sight(&mut self, unit: u64) -> (Option<f32>, std::sync::Arc<crate::world::game_hooks::SharedWorld>) {
        use super::uu::PlacementReader;
        super::uu_cases::read_records_in(self.owner, |records| {
            let sight = (records.placed(unit, None).0.player_id != 0).then(|| {
                let u = crate::world::UnitView::from_world_handle(records.0, unit).expect("a live unit");
                crate::units::unit_geom::line_of_sight(&u)
            });
            (sight, records.0.shared.clone())
        })
    }
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        self.queries.unit(obj)
    }
    fn route<R>(&mut self, class: u64, unit: u64, read: impl FnOnce(mv::Route<'_>) -> R) -> R {
        super::unit_queries::UnitQueries { unit, class }.inspect_link_for(self.owner, |world, u| {
            let origin = u.map_or([0.; 3], |u| {
                let t = &u.physical_model.location;
                [t.x(), t.y(), t.z()]
            });
            read(mv::Route {
                path: u.and_then(|u| u.waypoints.as_deref()),
                origin,
                domains: world.unit_classes().by_handle(class).map_or(0, |c| c.fields.mDomains),
                unit_domains: u
                    .and_then(|u| u.unit.mUnitClass)
                    .and_then(|id| world.class(id))
                    .map_or(0, |c| c.fields.mDomains),
            })
        })
    }
    fn melee_approach(&mut self, unit: u64, attack: u64) -> Option<(f32, bool)> {
        rec::with_unit_and_class_in(self.owner, unit, |world, u, cls| {
            let fields = &cls?.fields;
            let record = world.goals().get_raw(attack)?;
            let moving_melee = fields.mIsMelee && u.complex.mVelocity > 0.;
            if !moving_melee || record.kind != crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8 {
                return None;
            }
            let first = match &record.state {
                crate::world::GoalKind::AttackUnit(a) => a.sidestep == 0,
                _ => true,
            };
            Some((fields.mInnerCollisionSphere, first))
        })
        .flatten()
    }
    fn motion<R>(&mut self, obj: u64, f: impl FnOnce(mv::Motion<'_>) -> R) -> Option<R> {
        if obj == 0 {
            return None;
        }
        crate::units::step::UnitStep::for_owner(self.owner, obj, |step| {
            let u = step.world.units_mut().get_mut(step.key?)?;
            Some(f(mv::Motion { tile: [u.rts.mTileX, u.rts.mTileY], record: &u.unit, cx: &mut u.complex }))
        })
    }
    fn unit_class_fields(&mut self, obj: u64) -> EeUnitsUnitClassFields {
        rec::with_unit_and_class_in(self.owner, obj, |_, _, cls| cls.map(|c| c.fields)).flatten().unwrap_or_default()
    }
    fn unit_tile(&mut self, obj: u64) -> Tile {
        rec::with_unit_in(self.owner, obj, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or([0, 0])
    }
    fn position(&mut self, obj: u64) -> Ge3DPoint {
        point(self.queries.position(obj))
    }
    fn location(&mut self, unit: u64) -> GeTransformation {
        self.queries.location(unit)
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        let map = self.queries.map();
        self.queries.map_tile(map, x, y)
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        self.queries.tile_height(tile)
    }
    fn tile_units(&mut self, tile: u64) -> Vec<u64> {
        let mut out = Vec::new();
        if tile != 0 {
            self.queries.tile_units(tile, &mut out);
        }
        out
    }
    fn closest_tile_height(&mut self, p: Ge3DPoint) -> Option<f32> {
        let tile = crate::terrain::ground::closest_tile(self.owner, [p.x, p.y, p.z]).0;
        (tile != 0).then(|| self.queries.tile_height(tile))
    }
    fn passable_by(&mut self, obj: u64, by: u64) -> bool {
        self.queries.passable_by(obj, by)
    }
    fn can_stand_on(&mut self, tile: Tile, unit: u64) -> bool {
        uu_ffi::can_stand_on_in(self.owner, tile, unit)
    }
    fn tile_top_above(&mut self, x: i32, y: i32) -> bool {
        uu_ffi::tile_top_above_in(self.owner, [x, y], 0.0, true).0
    }
    fn unit_tiles(&mut self, unit: u64, margin: f32) -> Vec<Tile> {
        // `EEGetUnitTiles` (53) on an empty vector, noted as its entry point notes it
        crate::units::uu_ffi::unit_tiles_in(self.owner, unit, margin)
    }
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile> {
        self.queries.tile_line(capture, from, to, ends, thin)
    }
    fn move_in_direction(
        &mut self,
        recording: &crate::app::capture::Recording,
        x: f32,
        y: f32,
        direction: i32,
        distance: i32,
    ) -> [f32; 2] {
        uu_ffi::move_in_direction(recording, x, y, direction, distance)
    }
    fn turn_away(&mut self, shared: &crate::world::game_hooks::SharedWorld, direction: i32, spread: bool) -> i32 {
        uu_ffi::ee_units_uu_turn_away(shared, direction, i32::from(spread))
    }
    fn pursuer_of(&mut self, unit: u64) -> u64 {
        crate::units::uu_search::game::pursuer_of_in(self.owner, unit)
    }
    fn direction_to(&mut self, recording: &crate::app::capture::Recording, from: u64, to: u64) -> i32 {
        // `EEGetDirectionTo` of the two units' tiles (its UUNT note)
        let (a, b) = super::uu_cases::read_records_in(self.owner, |reader| {
            let tile = |unit| rec::unit_in(reader.0, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            (tile(from), tile(to))
        });
        uu_ffi::tile_direction(recording, a, b)
    }
    fn path_stride(&mut self, unit: u64) -> mv::PathStride {
        rec::with_unit_and_class_in(self.owner, unit, |w, u, class| {
            let rates = crate::units::pm_flight::rates_in(w, u);
            mv::PathStride::new(rates.linear.max, rates.angular.max, class.map_or(0.0, |c| c.fields.mCruiseAltitude))
        })
        .unwrap_or_else(|| mv::PathStride::new(0.0, 0.0, 0.0))
    }
    fn random_1_2(&mut self, random: &ee_base::random::RandomStream) -> i32 {
        random.generate_int(1, 2)
    }
    fn goal(&mut self, unit: u64) -> u64 {
        crate::units::cls_host::current_goal(self.owner, unit)
    }
    fn active_goal(&mut self, unit: u64) -> u64 {
        rec::with_unit_in(self.owner, unit, |u| u.complex.mActiveGoal.map_or(0, crate::ids::GoalId::to_raw))
            .unwrap_or_default()
    }
    fn blocking_unit(&mut self, unit: u64) -> (u64, crate::units::uu_line::CombatCapture) {
        crate::units::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |w, u| {
            (
                w.units().handle_of_opt(u.and_then(|u| u.complex.mBlockingUnit)),
                crate::units::uu_line::CombatCapture::new(&w.shared.recording),
            )
        })
    }
    fn last_attacker(&mut self, unit: u64) -> u64 {
        crate::units::unit_queries::UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |w, u| w.units().handle_of_opt(u.and_then(|u| u.complex.mLastAttacker)))
    }
    fn clear_last_attacker(&mut self, unit: u64) {
        let attacker = self.last_attacker(unit);
        if attacker != 0 {
            crate::units::cu_fwd_view::release_unit_ref_in(self.owner, attacker);
        }
        self.edit_cx(unit, |cx| cx.mLastAttacker = None);
    }
    fn goal_base(&mut self, goal: u64) -> crate::units::goal_obj::GoalBaseSnapshot {
        self.owner.inspect(|w| goal_obj::goal_base_in(w, goal)).unwrap_or_default()
    }
    fn goal_location(&mut self, goal: u64) -> Ge3DPoint {
        let mut p = [0.; 3];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Location,
            goal,
            0,
            &mut p,
            true,
        );
        point(p)
    }
    fn goal_destination(&mut self, goal: u64, unit: u64, from: Ge3DPoint) -> Ge3DPoint {
        let mut p = [from.x, from.y, from.z];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Destination,
            goal,
            unit,
            &mut p,
            true,
        );
        point(p)
    }
    fn sidestep(&mut self, attack: u64, change: crate::combat::goal_attack::Sidestep) {
        self.owner.update(|w| change.apply_in(w, attack));
    }
    fn retarget_candidate(&mut self, attack: u64, goal: u64) -> Option<u64> {
        super::uu_cases::read_records_in(self.owner, |view| mv::retarget_candidate(view.0, attack, goal))
    }
    fn stop_and_check_wood(&mut self, unit: u64, goal: u64) -> bool {
        // The blocker callback may have changed the unit. The movement
        // decision still uses the original goal generation.
        crate::units::step::UnitStep::for_owner(self.owner, unit, |step| {
            if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                mv::Motion { tile: [u.rts.mTileX, u.rts.mTileY], record: &u.unit, cx: &mut u.complex }
                    .stop_for_collision();
            }
            const RESOURCE_WOOD: u32 = 3;
            let link = goal_obj::GoalLink::read(step.world, crate::ids::GoalId::from_raw(goal));
            link.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalGather)
                && step
                    .world
                    .units()
                    .get_by_handle(link.gather_resource())
                    .is_some_and(|u| u.unit.mResourceType == RESOURCE_WOOD)
        })
    }
    fn ignore_target(&mut self, unit: u64, target: u64) {
        crate::units::cu_small::ignore_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            target,
        );
    }
    fn melee_retarget(&mut self, unit: u64, target: u64, attack: u64) -> bool {
        // units round 19 (was the C++ case over EEFOFindNewTargetInMeleeRange): `EEFindNewTarget(the melee screen of
        // (unit, target), attack, unit, its tile, 1, target && target's class mIsWall, 1)`
        use crate::units::uu_search::{game::find_new_target_screened, TargetScreen};
        let range = crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, target, (-10000.0, -10000.0));
        let (publication, (x, y), wall) = super::uu_cases::read_records_in(self.owner, |view| {
            let world = view.0;
            let tile = rec::unit_in(world, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            let wall = rec::unit_in(world, target)
                .and_then(|u| world.class(u.unit.mUnitClass?))
                .is_some_and(|c| c.fields.mIsWall);
            (crate::units::uu_search::game::SearchSource::read(world), tile, wall)
        });
        find_new_target_screened(
            self.owner,
            Some(publication),
            &TargetScreen::Melee { unit, range },
            attack,
            unit,
            x,
            y,
            1,
            u8::from(wall),
            1,
        ) != 0
    }
    fn set_blocking_unit(&mut self, unit: u64, blocker: u64) {
        crate::units::cu_world::set_blocking_unit(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            blocker,
        );
    }
    fn drop_path(&mut self, unit: u64) {
        waypoints::drop_path(self.owner, unit);
    }
    fn add_waypoint(&mut self, unit: u64, p: Ge3DPoint, snap: bool) {
        waypoints::add(self.owner, unit, [p.x, p.y, p.z], snap);
    }
    fn next_waypoint(&mut self, unit: u64) {
        waypoints::advance_waypoint_in(self.owner, unit);
    }
    fn clear_bounded_tiles(&mut self, unit: u64) {
        self.edit_cx(unit, |cx| cx.mBoundedPathTiles.clear());
    }
    fn push_bounded_tile(&mut self, unit: u64, tile: Tile) {
        self.edit_cx(unit, |cx| {
            cx.mBoundedPathTiles.push(crate::world::unit_fields::EeUnitsTilePoint { mX: tile[0], mY: tile[1] })
        });
    }
    fn find_bounded_path(&mut self, unit: u64, kind: i32, to: Tile) -> Vec<Ge3DPoint> {
        // FindBoundedPath(unit, the map, kind, its tile, to, path, 50) (pm_entry.rs, its PMRQ record)
        let from = tile_of(self.owner, unit);
        let map = crate::units::rec::MapSource::Active(0).read(self.owner, |_, m| m.as_handle()).unwrap_or(0);
        // SAFETY: as above
        let (_, path) = {
            crate::astar::pm_entry::find_bounded_path(
                self.owner,
                unit,
                map,
                kind,
                (from.0 as i32, from.1 as i32),
                (to[0], to[1]),
                50,
            )
        };
        path.iter().map(|p| Ge3DPoint { x: p.x, y: p.y, z: p.z }).collect()
    }
    fn merge_waypoints(&mut self, unit: u64, path: &mut Vec<Ge3DPoint>) {
        // EEPathManager::MergeWaypoints(path, the unit's waypoints) (waypoints.rs)
        let mut p: Vec<[f32; 3]> = path.iter().map(|q| [q.x, q.y, q.z]).collect();
        if let Some(locs) = self.route(0, unit, |route| route.path.map(|l| l.locations())) {
            crate::units::waypoints::merge(&mut p, &locs);
        }
        *path = p.iter().map(|q| Ge3DPoint { x: q[0], y: q[1], z: q[2] }).collect();
    }
    fn start_action(&mut self, unit: u64, action: i32) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            i64::from(action),
        );
    }
    fn action_changed(&mut self, class: u64, unit: u64) {
        crate::units::uck_kinds::game::action_changed_in(self.owner, class, unit);
    }
    fn update_water_state(&mut self, unit: u64) {
        crate::units::cu_misc::update_water_state(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            true,
        );
    }
    fn cancel_paths(&mut self, unit: u64) {
        crate::units::waypoints::cancel_paths(self.owner, unit);
    }
    fn request_path(&mut self, unit: u64, goal: u64, to: Tile, location: &GeTransformation) {
        use crate::astar::modifier_obj::{handle_of, new_enemy_avoidance};
        use crate::units::step::UnitStep;
        let owner = self.owner;
        let (origin, mv::PathOptions { revs, graph, arg8 }) =
            UnitStep::for_owner(owner, unit, |step| step.begin_path_request(goal, location));
        let (from, modifier) = match origin {
            mv::PathOrigin::Ready(tile) => (tile, None),
            mv::PathOrigin::CheckAvoidance(player) => {
                let modifier = crate::cp::player_game::avoids_enemies_in(owner, player, unit)
                    .then(|| new_enemy_avoidance(self.owner, player_of(self.owner, unit) as u32));
                let tile = UnitStep::for_owner(owner, unit, |step| step.finish_path_request(goal));
                (tile, modifier)
            }
        };
        crate::astar::pm::call(
            self.owner,
            crate::astar::pm::PathCall::RequestUnitPath {
                unit,
                from,
                to: (to[0], to[1]),
                unlimited: false,
                revs: i64::from(revs),
                graph,
                modifier: handle_of(modifier.as_ref()),
                arg8,
            },
        );
        drop(modifier);
    }
    fn flee_goal(&mut self, unit: u64, to: [f32; 2], keep: bool) {
        let goal = crate::units::goal_calls::goal_new_location_in(
            self.owner,
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [to[0], to[1], 0.],
                forced_move: true,
                ..Default::default()
            },
        );
        crate::units::goals::unit_set_goal_in(
            self.owner,
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
            keep,
        );
    }
}

/// `EEUnitClass::FindPath(unit)`.
pub fn ee_units_mv_find_path(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::find_path(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::NextWaypoint(unit)`.
pub fn ee_units_mv_next_waypoint(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::next_waypoint(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::AddWaypointAt(unit, x, y, z, snap)`.
pub fn ee_units_mv_add_waypoint_at_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    x: f32,
    y: f32,
    z: f32,
    snap: u8,
) {
    mv::add_waypoint_at(&mut ClsGame::new(owner), unit, x, y, z, snap != 0);
}

/// `EEUnitClass::PathToward(unit, from, to, snap)` (the points' x, y, z).
#[allow(clippy::too_many_arguments)] // the two points' coordinates
pub fn ee_units_mv_path_toward_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    fx: f32,
    fy: f32,
    fz: f32,
    tx: f32,
    ty: f32,
    tz: f32,
    snap: u8,
) {
    let (from, to) = (Ge3DPoint { x: fx, y: fy, z: fz }, Ge3DPoint { x: tx, y: ty, z: tz });
    mv::path_toward(&mut ClsGame::new(owner), unit, from, to, snap != 0);
}

/// `EEUnitClass::PathToGoal(unit)`.
pub fn ee_units_mv_path_to_goal(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::path_to_goal(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::Flee(unit)`.
pub fn ee_units_mv_flee(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::flee(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::FleeAttacker(unit)`.
pub fn ee_units_mv_flee_attacker(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::flee_attacker(&mut ClsGame::new(owner), class, unit);
}
