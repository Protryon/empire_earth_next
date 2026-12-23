//! Simulation operations used by the next AI engine, including resource centres,
//! population, reflex orders, and synchronization checksums.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::goals::CombatOrder;

use crate::astar::cm::EeAStarCmTable;
use crate::cp::player_world as pw;

/// `kActionPrepareToMove`
const ACTION_PREPARE_TO_MOVE: i64 = 8000;

pub(super) fn area_hull(world: &crate::World, player: PlayerHandle, tile: [i32; 2]) -> Option<(i32, i32)> {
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
}

/// Table entries and forest IDs are distinct. Sorting follows table order,
/// while later resource searches look the saved IDs up as indices.
pub(super) struct Forests<'w> {
    world: &'w crate::World,
    handles: &'w [Option<crate::ids::AreaHandle>],
}

impl<'w> Forests<'w> {
    pub(super) fn new(world: &'w crate::World) -> Self {
        let handles = crate::astar::world_view::search_terrain(world)
            .map_or(&[][..], |r| &r.tables().tables[EeAStarCmTable::Forests as usize][..]);
        Self { world, handles }
    }

    pub(super) fn len(&self) -> usize {
        self.handles.len()
    }

    pub(super) fn id(&self, index: usize) -> Option<u16> {
        let handle = (*self.handles.get(index)?)?;
        let id = crate::astar::objects::inspect_forest_in(self.world, handle, |f| f.id as i32)?;
        (id >= 0).then_some(id as u16)
    }

    pub(super) fn point(&self, index: u16, x: i32, y: i32, hull: bool) -> (i32, i32) {
        let h = self.handles.get(index as usize).copied().flatten();
        let Some(area) = crate::astar::objects::area_ref_in(self.world.areas(), self.world.towns(), h) else {
            return (0, 0);
        };
        if hull {
            let q = crate::astar::area_ops::closest_hull_point(
                &self.world.shared.recording,
                &area.area,
                crate::astar::hull::EeHullPoint { x, y },
            );
            (q.x, q.y)
        } else {
            let q = area.tiles.set.closest_point(crate::astar::continent_grid::TilePoint { x, y });
            (q.x, q.y)
        }
    }
}

fn order_common(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    reference: bool,
    order: CombatOrder,
    sim_world: &mut crate::World,
) {
    if reference {
        crate::units::cu_fwd_view::add_unit_ref_in(owner, crate::ids::UnitHandle::from_u64(unit), sim_world);
    }
    pw::clear_goals(owner, unit, sim_world);
    order.assign(owner, UnitHandle::from_u64(unit), sim_world);
    pw::start_action(owner, unit, ACTION_PREPARE_TO_MOVE, sim_world);
    if reference {
        crate::units::cu_fwd_view::release_unit_ref_in(owner, crate::ids::UnitHandle::from_u64(unit), sim_world);
    }
}

pub(super) fn order_attack(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    target: u64,
    reference: bool,
    sim_world: &mut crate::World,
) {
    order_common(
        owner,
        unit,
        reference,
        CombatOrder::Attack { target: UnitHandle::from_u64(target), flag: false },
        sim_world,
    );
}

pub(super) fn order_move(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    tile: [i32; 2],
    sim_world: &mut crate::World,
) {
    order_common(owner, unit, true, CombatOrder::ForcedMove([tile[0] as f32, tile[1] as f32, 0.]), sim_world);
}

/// EE-SIM's AREAS line: the continent manager's areas (serial/kind), its serial counter and its lists' sizes.
pub(super) fn areas_line(w: &crate::World) -> Vec<u8> {
    let Some(r) = crate::astar::world_view::search_terrain(w) else {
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
        let kind = crate::astar::objects::inspect_area_in(w, a.area, |r, _| r.area_type as i64).unwrap_or(-1);
        l.push_str(&format!(" {}/{}", a.serial as u32, kind));
    }
    l.push('\n');
    l.into_bytes()
}
