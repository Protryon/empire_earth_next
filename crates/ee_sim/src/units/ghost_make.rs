//! The placement ghosts' creation (the units' lane, round 7; were EEGhostUnit.cpp): `EEGhostUnit::Create` (a unit's
//! ghost, an airport's runways, a granary's farm ghosts), `CreateGate` (a gate's three parts) and `EEBuildWallGhosts`
//! (one ghost per planned wall tile). Construction follows the original statement order.

use crate::ids::{GhostId, PlayerHandle, UnitClassHandle};
use crate::units::{ghost_body::*, obj_fields::GhostEdit};
/// `kUnitTypeAirport`, `kUnitTypeAirportRunway`, the granaries, `kUnitTypeRoboticFarm`
const UNIT_TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
const UNIT_TYPE_AIRPORT_RUNWAY: i64 = ee_data::known::unit::B_AIRPORT_RUNWAY as i64;
const UNIT_TYPE_GRANARY: i64 = ee_data::known::unit::B_GRANARY as i64;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = ee_data::known::unit::B_GRANARY_IMPROVED as i64;
const UNIT_TYPE_ROBOTIC_FARM: i64 = ee_data::known::unit::B_ROBOTIC_FARM as i64;
/// `kUnitCategoryMiningBuilding`
const CATEGORY_MINING_BUILDING: i64 = 0x18;
/// .rdata 0x446dc0: the four facing yaws
const WALL_ROTATIONS: [f32; 4] = [0.0, std::f32::consts::PI, -std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2];
/// the gate's direction for the creation and its three parts
const GATE_DIRECTION: i64 = 2;
const GATE_PARTS: [i64; 3] = [0, 2, 4];
/// the robotic farm piece's corner animation
const ANIMATION_CORNER: i64 = 0xb;

enum Piece {
    Ordinary,
    RoboticFarm,
    GateOrWall,
}

fn new_ghost<H: GhostHost + ?Sized>(
    h: &mut H,
    class: Class,
    player: Option<PlayerHandle>,
    piece: Piece,
    rotation: f32,
    sim_world: &mut crate::World,
) -> Option<GhostId> {
    let g = h.create(class, player, sim_world)?;
    // Special pieces still need their part-dependent pose before publication.
    let target = match piece {
        Piece::Ordinary => GhostEdit::Publish(g),
        Piece::GateOrWall | Piece::RoboticFarm => GhostEdit::Update(g),
    };
    h.edit_ghosts(
        |r| {
            r.edit(target, |o| o.yaw(if class.fixed { 0. } else { rotation }));
        },
        sim_world,
    );
    Some(g)
}

pub fn create<H: GhostHost + ?Sized>(
    h: &mut H,
    kind: i64,
    player: Option<PlayerHandle>,
    rotation: f32,
    is_move: bool,
    sim_world: &mut crate::World,
) {
    let [class, runway] = h.read_ghosts(|r| r.classes([kind, UNIT_TYPE_AIRPORT_RUNWAY]), sim_world);
    let _lock = h.lock();
    h.clear(sim_world);
    let mut g = new_ghost(h, class, player, Piece::Ordinary, rotation, sim_world);
    if kind == UNIT_TYPE_AIRPORT {
        for _ in 0..3 {
            g = new_ghost(h, runway, player, Piece::Ordinary, rotation, sim_world);
        }
    }
    if matches!(class.kind, UNIT_TYPE_GRANARY_IMPROVED | UNIT_TYPE_GRANARY) && !is_move {
        let piece = h.read_ghosts(|r| r.class(r.farm_type(player)), sim_world);
        let side = (class.size as i32).max(3);
        for i in 0..side * side - 1 {
            if piece.kind == UNIT_TYPE_ROBOTIC_FARM {
                g = new_ghost(h, piece, player, Piece::RoboticFarm, rotation, sim_world);
                let (part, corner) = h.wall_piece(if i >= 4 { i + 1 } else { i });
                let Some(g) = g else { continue };
                h.edit_ghosts(
                    |h| {
                        if corner {
                            h.animate(g, ANIMATION_CORNER as i32);
                        }
                        h.edit(GhostEdit::Publish(g), |o| o.yaw(WALL_ROTATIONS[part]));
                    },
                    sim_world,
                );
            } else {
                g = new_ghost(h, piece, player, Piece::Ordinary, rotation, sim_world);
            }
        }
    }
    if let Some(g) = g.filter(|_| class.category == CATEGORY_MINING_BUILDING) {
        h.edit_ghosts(|r| r.edit(g, |o| o.fields.mUnitSet = class.overlap), sim_world);
    }
    h.changed(false);
}

pub fn create_gate<H: GhostHost + ?Sized>(
    h: &mut H,
    rotation: f32,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    let class = h.read_ghosts(|r| r.gate_class(class), sim_world);
    let _lock = h.lock();
    h.clear(sim_world);
    for part in GATE_PARTS {
        let Some(g) = new_ghost(h, class, player, Piece::GateOrWall, rotation, sim_world) else { continue };
        h.edit_ghosts(
            |r| {
                r.turn_gate(g, GATE_DIRECTION as i32, part as i32);
                r.add(g);
            },
            sim_world,
        );
    }
    h.changed(false);
}

pub fn build_wall_ghosts<H: GhostHost + ?Sized>(
    h: &mut H,
    tiles: &[[i32; 2]],
    corners: &[i32],
    technology: i64,
    player: Option<PlayerHandle>,
    rotation: f32,
    sim_world: &mut crate::World,
) {
    assert_eq!(tiles.len(), corners.len());
    let class = h.read_ghosts(|r| r.wall_class(player, technology), sim_world);
    let _lock = h.lock();
    h.clear(sim_world);
    for (&[x, y], &corner) in tiles.iter().zip(corners) {
        let Some(g) = new_ghost(h, class, player, Piece::GateOrWall, rotation, sim_world) else { continue };
        let on_map = h.edit_ghosts(
            |r| {
                let on_map = r.terrain(x.into(), y.into()).is_some();
                r.orient_wall(g, corner);
                r.edit(GhostEdit::Publish(g), |o| {
                    o.tile(x, y);
                    if !on_map {
                        o.fields.mCanPlace = false;
                    }
                });
                on_map
            },
            sim_world,
        );
        if on_map {
            fill_square(h, g, sim_world);
        }
        let cx = x as f32 + 0.5;
        let cy = y as f32 + 0.5;
        h.edit_ghosts(
            |r| {
                let mut z = if on_map { r.mesh_height(cx, cy) } else { 0. };
                if z < 0. {
                    z = 0.;
                }
                r.edit(g, |o| o.position([cx, cy, z]));
            },
            sim_world,
        );
    }
    h.changed(true);
}

#[cfg(test)]
#[path = "ghost_make_tests.rs"]
mod tests;
