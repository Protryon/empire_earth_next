//! Simulation operations used by the next AI engine, including resource centres,
//! population, reflex orders, and synchronization checksums.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::units::rust_goal::GoalAction;

use crate::ai::CpHandle;
use crate::astar::cm::EeAStarCmTable;
use crate::cp::lists::EeCpDangerZone;
use crate::cp::player_game::{self as pl, ctx_of_in};
use crate::cp::{place_game as pg, player_world as pw};

/// `kActionPrepareToMove`
const ACTION_PREPARE_TO_MOVE: i64 = 8000;

/// Population / drop-off queries on a computer player.
#[derive(Clone, Copy)]
pub(super) enum PopQuery {
    TotalNoPending,
    Limit,
    TotalWithPending,
    BaseLimit,
    Cap,
    DropOffDistance,
}

/// Which unit handle to read from a goal.
#[derive(Clone, Copy)]
pub(super) enum GoalTargetKind {
    Gather,
    Attack,
    Build,
}

pub(super) fn area_hull(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    tile: [i32; 2],
) -> Option<(i32, i32)> {
    owner.inspect(|world| {
        let area = crate::units::player_rest::nearest_area(
            &mut crate::units::player_rest::game::Towns(world),
            player,
            tile[0],
            tile[1],
            true,
        );
        if area == 0 {
            return None;
        }
        let p = crate::astar::hull::EeHullPoint { x: tile[0], y: tile[1] };
        crate::astar::area_ops::closest_in(world, area, p).map(|q| (q.x, q.y))
    })
}

pub(super) fn forests_len(owner: &dyn crate::world::game_hooks::GameWorld) -> usize {
    cm_table(owner, EeAStarCmTable::Forests).len()
}

pub(super) fn forest_id(owner: &dyn crate::world::game_hooks::GameWorld, index: usize) -> i32 {
    let h = cm_table(owner, EeAStarCmTable::Forests).get(index).copied().unwrap_or(0);
    if h != 0 {
        owner.inspect(|w| crate::astar::objects::inspect_forest_in(w, h, |f| f.id as i32)).unwrap_or(-1)
    } else {
        -1
    }
}

pub(super) fn forest_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    index: usize,
    tile: [i32; 2],
    hull: bool,
) -> (i32, i32) {
    let h = cm_table(owner, EeAStarCmTable::Forests).get(index).copied().unwrap_or(0);
    if h == 0 {
        return (0, 0);
    }
    owner
        .inspect(|w| {
            let area = crate::astar::objects::area_ref_in(w.areas(), w.towns(), h)?;
            if hull {
                let q = crate::astar::area_ops::closest_hull_point(
                    &w.shared.recording,
                    &area.area,
                    crate::astar::hull::EeHullPoint { x: tile[0], y: tile[1] },
                );
                Some((q.x, q.y))
            } else {
                let q = area.tiles.set.closest_point(crate::astar::continent_grid::EePoint { x: tile[0], y: tile[1] });
                Some((q.x, q.y))
            }
        })
        .unwrap_or((0, 0))
}

pub(super) fn town_tile_raw(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle) -> Option<(i32, i32)> {
    ctx_of_in(owner, me.0).town_tile().map(|t| (t[0], t[1]))
}

pub(super) fn population(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, query: PopQuery) -> i64 {
    let ctx = ctx_of_in(owner, me.0);
    match query {
        PopQuery::TotalNoPending => pw::total_population(owner, me.0, true, false),
        PopQuery::Limit => pl::population_limit_in(owner, me.0) as i64,
        PopQuery::TotalWithPending => pw::total_population(owner, me.0, true, true),
        PopQuery::BaseLimit => i64::from(pw::base_population_limit(owner, me.0)),
        PopQuery::Cap => ctx.read_fields_in(owner, |f| f.mPopulationCap as i64),
        PopQuery::DropOffDistance => ctx.read_fields_in(owner, |f| f.mDropOffDistance as i64),
    }
}

pub(super) fn rc_count(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle) -> usize {
    ctx_of_in(owner, me.0).read_fields_in(owner, |fields| fields.lists().centers.len())
}

pub(super) fn rc_info(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, k: usize) -> [i64; 3] {
    pg::center_info(owner, &ctx_of_in(owner, me.0), k)
}

pub(super) fn rc_unit(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, k: usize, u: usize) -> u64 {
    pg::center_unit(owner, &ctx_of_in(owner, me.0), k, u)
}

pub(super) fn rc_center(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, k: usize) -> [i32; 2] {
    let mut tile = [0i32; 2];
    pg::center_get_center_at(owner, &ctx_of_in(owner, me.0), k, &mut tile);
    tile
}

pub(super) fn goal_unit(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, target: GoalTargetKind) -> u64 {
    if matches!(target, GoalTargetKind::Attack) {
        return crate::combat::goal_attack::attack_of_for(owner, goal).target;
    }
    let what = match target {
        GoalTargetKind::Gather => GoalAction::GatherFields,
        GoalTargetKind::Build => GoalAction::BuildFields,
        GoalTargetKind::Attack => unreachable!(),
    };
    let mut io = crate::units::rust_goal::EeUnitsGoalIo::default();
    crate::units::goal_obj::invoke_io_in(owner, goal, what, (0, 0), &mut io) as u64
}

pub(super) fn danger_count(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle) -> usize {
    ctx_of_in(owner, me.0).read_fields_in(owner, |fields| fields.lists().zones.len())
}

pub(super) fn danger_at(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, i: usize) -> EeCpDangerZone {
    ctx_of_in(owner, me.0).read_fields_in(owner, |fields| fields.lists().zones[i])
}

pub(super) fn danger_add(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, zone: EeCpDangerZone) {
    ctx_of_in(owner, me.0).edit_fields_in(owner, |fields| fields.lists_mut().zones.push(zone));
}

pub(super) fn danger_erase(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, i: usize) {
    ctx_of_in(owner, me.0).edit_fields_in(owner, |fields| fields.lists_mut().zones.remove(i));
}

fn order_common(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, reference: bool, set_goal: impl FnOnce()) {
    if reference {
        crate::units::cu_fwd_view::add_unit_ref_in(owner, unit);
    }
    pw::clear_goals(owner, unit);
    set_goal();
    pw::start_action(owner, unit, ACTION_PREPARE_TO_MOVE);
    if reference {
        crate::units::cu_fwd_view::release_unit_ref_in(owner, unit);
    }
}

pub(super) fn order_attack(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, target: u64, reference: bool) {
    order_common(owner, unit, reference, || {
        let goal = crate::units::goal_calls::attack_in(owner, false, unit, target, false);
        crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { goal, index: 0 }, false);
    });
}

pub(super) fn order_move(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, tile: [i32; 2]) {
    order_common(owner, unit, true, || {
        let goal = crate::units::goal_calls::goal_new_location_in(
            owner,
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [tile[0] as f32, tile[1] as f32, 0.],
                forced_move: true,
                ..Default::default()
            },
        );
        crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { goal, index: 0 }, false);
    });
}

fn cm_table(owner: &dyn crate::world::game_hooks::GameWorld, t: crate::astar::cm::EeAStarCmTable) -> &'static [u64] {
    owner
        .inspect(|w| crate::astar::world_view::RegisteredManager::in_world(w).record())
        .map_or(&[], |r| &r.tables().tables[t as usize][..])
}

/// EE-SIM's AREAS line: the continent manager's areas (serial/kind), its serial counter and its lists' sizes.
pub(super) fn areas_line(owner: &dyn crate::world::game_hooks::GameWorld) -> Vec<u8> {
    owner.inspect(areas_line_in)
}

fn areas_line_in(w: &crate::World) -> Vec<u8> {
    let Some(r) = crate::astar::world_view::RegisteredManager::in_world(w).record() else {
        return b"\n".to_vec();
    };
    let n = |t: EeAStarCmTable| r.tables().tables[t as usize].len();
    let areas = &r.tables().areas;
    let mut l = format!(
        "AREAS digest={:08x} last={} continents={} hills={} pathareas={} sectors={} subsectors={} chokepoints={} forests={} areas={}:",
        crate::astar::cm_io::regions_digest_in(w, r),
        r.last_serial as u32,
        n(EeAStarCmTable::Continents),
        n(EeAStarCmTable::Hills),
        n(EeAStarCmTable::PathAreas),
        n(EeAStarCmTable::PathSectors),
        n(EeAStarCmTable::PathSubSectors),
        n(EeAStarCmTable::ChokePoints),
        n(EeAStarCmTable::Forests),
        areas.len(),
    );
    for a in areas.iter() {
        let kind = if a.area != 0 {
            crate::astar::objects::inspect_area_in(w, a.area, |r, _| r.area_type as i64).unwrap_or(-1)
        } else {
            -1
        };
        l.push_str(&format!(" {}/{}", a.serial as u32, kind));
    }
    l.push('\n');
    l.into_bytes()
}
