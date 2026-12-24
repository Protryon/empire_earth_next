//! What the fixture asks the game and does in it: one typed function each.
//!
//! Only harness sessions (the tour, gates.sh's games) run the fixture.

use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_sim::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use ee_sim::unit_ids::{EEUnitActionID, EEUnitGoalKind};
use ee_sim::World;

use crate::gamecpp as gc;
use crate::lle::nemsg::{self, NetMessage};
use crate::sim_world::WorldCell;

// ---- the process and the input

/// The game's debug output (PlatDebugOutput: the renderer's log, EE-AI lines, ...) and its fault report to stderr.
pub fn install_reports() {
    ee_base::plat_core::sim::set_debug_handler(debug_to_stderr);
    crate::sim_driver::fault::install("EE-AOC");
}

/// The hooks that tell the fixture of box selections and of the messages the physics executes.
pub fn install_hooks() {
    super::boxsel::LASSO_ON.store(true, std::sync::atomic::Ordering::SeqCst);
    crate::physics::install_message_hook(message_hook);
}

/// Where the game's pointer is; None without a mouse.
fn mouse() -> Option<(f32, f32)> {
    crate::rts::mouse::present().then(|| {
        let at = crate::rts::mouse::position();
        (at.x, at.y)
    })
}

/// The pointer set to `(x, y)` -> where it is then (the game clamps it); None without a mouse.
pub fn mouse_set(x: f32, y: f32) -> Option<(f32, f32)> {
    mouse()?;
    gc::mouse_set_position_xy(x, y);
    mouse()
}

/// The pointer put back at `at` when it is elsewhere -> whether it was; None without a mouse.
pub fn mouse_fix(at: (f32, f32)) -> Option<bool> {
    let moved = mouse()? != at;
    if moved {
        gc::mouse_set_position_xy(at.0, at.1);
    }
    Some(moved)
}

/// Which of Shift and Control are down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Nothing,
    Shift,
    Other,
}

impl Held {
    fn of(modifiers: u32) -> Self {
        match modifiers & 3 {
            0 => Self::Nothing,
            1 => Self::Shift,
            _ => Self::Other,
        }
    }
    pub fn now() -> Self {
        Self::of(ee_base::input::system::keyboard_modifiers())
    }
}

/// The chat log's test line.
pub fn add_chat_line() {
    gc::wstr::add_chat_text(b"TEST chat line: the chat display (EEUICChatLine)");
}

/// A game message of the fixture's own.
pub enum Message<'a> {
    /// EEMSelectTheseUnits
    Select(&'a [i64]),
    /// EEMKillUnit: the first selected unit
    Kill,
    /// EEMPathTo
    Walk(f32, f32),
    /// EEMStopActiveGroup
    Halt,
}

/// The units' ids as a message holds them, in 32 bits.
fn wire_ids(ids: &[i64]) -> Vec<i32> {
    ids.iter().map(|&id| id as i32).collect()
}

/// Sends `message` as local input by a UI action, as the UI's own buttons do (on the UI thread).
pub fn send(message: Message<'_>) {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V, Ids};
    use ee_sim::message_ids::EEMessageID as M;
    let message = match message {
        Message::Select(ids) => new_record(M::kMessageSelectTheseUnits as u8, &[V::ids(Ids::Units(&wire_ids(ids)))]),
        Message::Kill => new_record(M::kMessageKillUnit as u8, &[V::integer(0)]),
        Message::Walk(x, y) => new_record(
            M::kMessagePathTo as u8,
            &[V::float(0.0), V::float(x), V::float(y), V::integer(0), V::integer(1), V::integer(0), V::integer(0)],
        ),
        Message::Halt => new_record(M::kMessageStopActiveGroup as u8, &[]),
    };
    crate::sim_driver::sed_run::post_call(move || {
        crate::gamecpp::net::global().local_input(message, None).ok();
    });
}

// ---- the clocks, the window and the camera

/// The harness clock: its factor, and the platform's milliseconds.
pub struct Clock {
    pub factor: (i64, i64),
    pub ms: i64,
}

pub fn clock() -> Clock {
    let (num, den) = ee_base::plat_core::time::time_factor();
    Clock { factor: (num as i64, den as i64), ms: ee_base::plat_core::time::milliseconds() as i64 }
}

/// The physics' state: its game time, its ticks done, the average work of one (ms) and its ticks a second.
pub struct Physics {
    pub ms: i64,
    pub ticks: i64,
    pub over: bool,
    pub average_ms: i64,
    pub per_second: i64,
}

pub fn physics(owner: &WorldCell, sim_world: &World) -> Option<Physics> {
    let physics = owner.try_physics()?;
    let status = gc::records::PhysicsStatus::of(sim_world);
    Some(Physics {
        ms: i64::from(status.game_ms),
        ticks: i64::from(status.ticks),
        over: status.game_over,
        average_ms: i64::from(status.average_ms),
        per_second: i64::from(physics.worker().rts.ticks_per_second.get()),
    })
}

/// The communications: the ticks processed and the last one received, and the local server's physics tick (the PT its
/// latest communications tick lets the physics run to) and PTs a communications tick; -1 without a local server.
pub struct Comms {
    pub processed: i64,
    pub last: i64,
    pub paused: bool,
    pub multiplayer: bool,
    pub server_tick: i64,
    pub server_rate: i64,
}

pub fn comms() -> Option<Comms> {
    if !gc::net::present() {
        return None;
    }
    let net = gc::net::global();
    let (server_tick, server_rate) = net.server.as_ref().map_or((-1, -1), |server| {
        let tick: i64 = server.current_physics_tick().unwrap_or(0).into();
        (tick, server.pts_per_ct().map(u32::from).unwrap_or(0).into())
    });
    Some(Comms {
        processed: i64::from(net.cts_processed()),
        last: net.next_tick().map_or(-2, |next| i64::from(next.wrapping_sub(1) as i32)),
        paused: net.is_paused(),
        multiplayer: net.is_multiplayer(),
        server_tick,
        server_rate,
    })
}

/// The game view's rectangle.
pub fn view_rect(owner: &WorldCell) -> GeRectangle {
    owner.camera.viewport().view_rectangle
}

/// The camera on a map: its focus, the end of its move, its zoom and mode, the map's size, and whether the focus and
/// the end are points of the terrain mesh.
#[derive(Default)]
pub struct Camera {
    pub focus: [f32; 3],
    pub end: [f32; 2],
    pub zoom: f32,
    pub mode: i64,
    pub map_size: i64,
    pub on_mesh: [bool; 2],
}

pub fn camera(owner: &WorldCell, sim_world: &World) -> Option<Camera> {
    crate::sim_driver::sim_host::world_map_and_lock(sim_world).0?;
    // The scroll check compares polls a second apart.
    let cam = owner.camera.snapshot()?;
    let on_mesh = |x, y| gc::camera_io::mesh_valid(gc::map::map_in(sim_world), x, y, false, sim_world);
    let map = sim_world.rts_record.map.is_some();
    Some(Camera {
        focus: [cam.focus.x, cam.focus.y, cam.focus.z],
        end: [cam.end_focus.x, cam.end_focus.y],
        zoom: cam.zoom,
        mode: i64::from(cam.mode),
        map_size: if map { gc::records::world_map_rts(sim_world).size as i64 } else { 0 },
        on_mesh: [on_mesh(cam.focus.x, cam.focus.y), on_mesh(cam.end_focus.x, cam.end_focus.y)],
    })
}

/// Centres the camera on a tile, as the mini map's click does.
#[cfg(not(test))]
pub fn center_camera((x, y): (i64, i64), sim_world: &mut World) {
    let kind = crate::commands::game_actions::ActionKind::CenterCamera;
    let mut camera = gc::game_actions_cpp_host::GameAction::new(kind);
    crate::commands::game_actions_ffi::set_location(&mut camera, x as i32, y as i32, sim_world);
}
#[cfg(test)]
pub fn center_camera(_: (i64, i64), _: &mut World) {}

// ---- the units

/// The local player's active group's units; None without a player or a group.
pub fn active_group(sim_world: &World) -> Option<Vec<UnitHandle>> {
    let player = ee_sim::world::WorldView::from_world(sim_world)?.current_player()?.key();
    let group = ee_sim::units::player_lists::active_group(sim_world, player)?;
    Some(ee_sim::units::group_obj::members(sim_world, group).to_vec())
}

/// The unit `id` in the player's own list.
#[cfg(not(test))]
pub fn player_unit(player: PlayerHandle, id: i64, sim_world: &World) -> Option<UnitHandle> {
    ee_sim::units::player_units::player_unit_in(sim_world, player, id as u32)?.key()
}
#[cfg(test)]
pub fn player_unit(_: PlayerHandle, _: i64, _: &World) -> Option<UnitHandle> {
    None
}

/// Whether the player may delete the unit.
pub fn can_delete(unit: UnitHandle, sim_world: &World) -> bool {
    ee_sim::units::cu_world::can_delete(sim_world, Some(unit))
}

/// The id of the unit the game's own picker finds at a point of the window (`prefer`: its resource preference).
pub fn pick(owner: &WorldCell, (x, y): (f32, f32), prefer: bool, sim_world: &mut World) -> Option<i64> {
    let unit = gc::picker::pick_default_at(owner, [x, y], i32::from(prefer), false, sim_world)?;
    Some(gc::unit_id(unit, sim_world))
}

/// The world's point under a point of the window, on a tile that the local player sees.
pub fn seen_point(owner: &WorldCell, (x, y): (f32, f32), sim_world: &mut World) -> Option<[f32; 3]> {
    let pick = gc::utilities::point_unit_or_tile(&owner.camera, Ge2DPoint { x, y }, true, sim_world);
    let tile = pick.tile.and_then(|tile| tile.key()).filter(|_| pick.hit)?;
    let seen = gc::map::Sight::capture(gc::map::local(sim_world), sim_world).seen(Some(tile), sim_world);
    seen.then_some([pick.position.x, pick.position.y, pick.position.z])
}

/// The square of the unit's distance to a point.
pub fn distance_squared(owner: &WorldCell, unit: UnitHandle, to: [f32; 3], sim_world: &mut World) -> f32 {
    ee_sim::units::uc_rest::game::distance_3d(owner, Some(unit), to, sim_world)
}

/// The continents let the unit reach a tile.
pub fn can_get_to(unit: UnitHandle, (x, y): (i64, i64), sim_world: &mut World) -> bool {
    ee_sim::astar::cm_unit::can_get_to_unit(sim_world, Some(unit), x as i32, y as i32)
}

/// The unit's class has the action that asks for the next patrol point.
pub fn asks_for_patrol_points(unit: UnitHandle, sim_world: &World) -> bool {
    gc::records::read_unit_in(
        gc::records::UnitKey::of(unit),
        |world, unit| {
            let class = world.class(unit.unit.unit_class?)?;
            let action = EEUnitActionID::kActionGetNextPatrolPoint;
            Some(ee_sim::units::script::class_action(world, class, action).is_some())
        },
        sim_world,
    )
    .unwrap_or(false)
}

/// The patrol route of the unit's nearest town (as EEMPatrol(-1) takes it): the id of its point nearest the unit, and
/// that point's route.
pub fn nearest_route(
    owner: &WorldCell,
    unit: UnitHandle,
    sim_world: &mut World,
) -> Option<(i64, Option<PatrolGroupId>)> {
    let mut game = ee_sim::units::cu_body::game::Game::for_owner(owner);
    let town = ee_sim::units::cu_world::find_nearest_town(&mut game, Some(unit), sim_world)?;
    let route = sim_world.towns().get(town)?.town.patrol_group?;
    let point = gc::records::read_unit_in(
        gc::records::UnitKey::of(unit),
        |world, unit| {
            let route = world.patrol_groups().get(route)?;
            route.closest(world.units(), [unit.rts.tile_x, unit.rts.tile_y])
        },
        sim_world,
    )?;
    let group = gc::records::with_unit(point, |rec| rec.complex.patrol_group, sim_world);
    Some((gc::unit_id(point, sim_world), group))
}

/// The last goal of the unit's own queue.
pub fn last_queued(unit: UnitHandle, sim_world: &World) -> Option<GoalId> {
    gc::records::try_with_unit_in(unit, |u| *u.owned_goal_queue(0)?.goals.last()?, sim_world)?
}

/// The units a citizen is to build or repair.
pub fn build_queue(unit: UnitHandle, sim_world: &World) -> Vec<Option<UnitHandle>> {
    let queue = gc::records::with_unit(unit, |u| u.complex.citizen_build_queue.to_vec(), sim_world);
    queue.into_iter().map(|id| id.and_then(|id| sim_world.units().key_of(id))).collect()
}

/// What a unit's goal is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Gather(Option<UnitHandle>),
    Location([f32; 2]),
    Attack(Option<UnitHandle>),
    Ground([f32; 2]),
    Patrol {
        to: Option<UnitHandle>,
        route: Option<PatrolGroupId>,
    },
    Build,
    Explore,
    /// Another kind, or none when the goal is gone.
    Other(Option<EEUnitGoalKind>),
}

pub fn goal(owner: &WorldCell, goal: GoalId, sim_world: &mut World) -> Goal {
    use EEUnitGoalKind as K;
    let kind = gc::goal_kind(goal, sim_world);
    match kind {
        Some(K::kGoalGather) => Goal::Gather(ee_sim::units::gather::gather_units_in(sim_world, Some(goal)).0),
        Some(K::kGoalLocation) => {
            let at = ee_sim::units::goal_calls::location_goal_point_in(sim_world, Some(goal));
            Goal::Location([at.x, at.y])
        }
        Some(K::kGoalAttackUnit) => {
            Goal::Attack(ee_sim::combat::goal_attack::attack_of_for(owner, Some(goal), sim_world).target)
        }
        Some(K::kGoalAttackGround) => {
            let at = ee_sim::combat::goal_objects::ground_target_point_for(owner, Some(goal), sim_world);
            Goal::Ground([at.x, at.y])
        }
        Some(K::kGoalPatrol) => {
            let (route, to) = ee_sim::units::patrol::route_in(sim_world, Some(goal));
            Goal::Patrol { to, route }
        }
        Some(K::kGoalBuildRepair) => Goal::Build,
        Some(K::kGoalExplore) => Goal::Explore,
        kind => Goal::Other(kind),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_holds_the_low_half_of_each_id() {
        assert_eq!(wire_ids(&[-1, i64::from(u32::MAX), 0x1_0000_0002]), [-1, -1, 2]);
    }

    #[test]
    fn shift_alone_is_told_from_the_other_modifiers() {
        assert_eq!(
            [0, 1, 2, 3, 4].map(Held::of),
            [Held::Nothing, Held::Shift, Held::Other, Held::Other, Held::Nothing]
        );
    }

    #[test]
    fn a_unit_or_goal_that_is_gone_answers_without_a_panic() {
        let sim_world = &mut World::new();
        let owner = crate::sim_world::cell();
        let unit = sim_world.units_mut().insert(Box::new(ee_sim::world::Unit::new(true)), false);
        sim_world.units_mut().remove(unit.0);
        let unit = unit.1;
        assert!(!can_get_to(unit, (0, 0), sim_world));
        assert!(!can_delete(unit, sim_world));
        assert!(!asks_for_patrol_points(unit, sim_world));
        assert_eq!(nearest_route(owner, unit, sim_world), None);
        assert_eq!(last_queued(unit, sim_world), None);
        assert_eq!(active_group(sim_world), None);
        let gone = sim_world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, true, 0);
        sim_world.goals_mut().remove(gone);
        assert_eq!(goal(owner, gone, sim_world), Goal::Other(None));
    }
}

/// The debug line the debugger harness read (no debugger runs under the fixture driver): "debugstring <text>", with a
/// new line unless the text ends in one (was EETestFixture.cpp's DebugToStderr).
pub fn debug_line(text: &[u8]) -> Vec<u8> {
    let mut line = b"debugstring ".to_vec();
    line.extend_from_slice(text);
    if text.last() != Some(&10) {
        line.push(10); // a new line
    }
    line
}

/// set_debug_handler's handler: the line on the C library's stderr, flushed.
fn debug_to_stderr(text: &std::ffi::CStr) {
    crate::sim_driver::stdio::write(2, &debug_line(text.to_bytes()), true);
}

/// gEEMessageExecutedTestHook (EEPhysics::DrainInput, the world's write lock held): an input message before (phase
/// 0) and after (1) it executes, and whether the local player sent it (was EETestFixture.cpp's MessageHook).
fn message_hook(
    fixture_owner: &crate::sim_world::WorldCell,
    message: &NetMessage,
    phase: i32,
    sim_world: &mut ee_sim::World,
) {
    let current = crate::gamecpp::map::local(sim_world);
    let sender = crate::gamecpp::world::player_by_slot(nemsg::originating_slot(message), sim_world);
    let local = current.is_some() && sender == current;
    super::orders::message(fixture_owner, message, local, phase, sim_world);
}

#[cfg(test)]
mod debug_line_tests {
    #[test]
    fn a_new_line_unless_the_text_ends_in_one() {
        assert_eq!(super::debug_line(b"GX up"), b"debugstring GX up\x0a");
        assert_eq!(super::debug_line(b"x\x0a"), b"debugstring x\x0a");
        assert_eq!(super::debug_line(b""), b"debugstring \x0a");
    }
}
