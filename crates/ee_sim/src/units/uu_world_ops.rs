//! Compound unit operations preserve the order of model queries, actions and trace events.

use crate::ids::{PlayerHandle, SavedUnitId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;

/// the UUTL notes' third values (the C++'s UUEvent)
const EVENT_BUILD_TARGET: i32 = 1;
const EVENT_RESTART: i32 = 2;
/// `kUnitTypePathPoint`
const TYPE_PATH_POINT: i32 = ee_data::known::unit::PATHPOINT;
/// a gate's rise
const GATE_RISE_Z: f32 = 1.2;
/// `kUnitTypeWallSpace`
const TYPE_WALL_SPACE: i32 = ee_data::known::unit::B_WALL_SPACE;

/// Read-only unit data for one uninterrupted part of an operation.
/// Calls that may change the world are unavailable until this borrow ends.
pub trait Records {
    fn top_point(&mut self, unit: Option<UnitHandle>) -> Option<[f32; 3]>;
    fn box_top(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    fn unit_id(&mut self, unit: Option<UnitHandle>) -> i32;
    fn class_type(&mut self, unit: Option<UnitHandle>) -> i32;
    fn space_wall_available(&mut self, player: Option<PlayerHandle>) -> bool;
    fn deletable(&mut self, unit: Option<UnitHandle>) -> bool;
    fn resource_amount(&mut self, unit: Option<UnitHandle>) -> i32;
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle>;
    fn transport_capacity(&mut self, unit: Option<UnitHandle>) -> i32;
    fn cargo_room(&mut self, unit: Option<UnitHandle>) -> i32;
    fn is_wall_not_tower(&mut self, unit: Option<UnitHandle>) -> bool;
    fn tile_visibility(&mut self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32;
    fn max_hit_points(&mut self, unit: Option<UnitHandle>) -> i32;
    fn paid(&mut self, unit: Option<UnitHandle>) -> bool;
    fn category(&mut self, unit: Option<UnitHandle>) -> Option<EEUnitCategory>;
    fn complex_built(&mut self, unit: Option<UnitHandle>) -> bool;
    fn unit_under_mouse(&mut self) -> Option<SavedUnitId>;
    fn world_unit(&mut self, id: SavedUnitId) -> Option<UnitHandle>;
    fn type_weight(&mut self, kind: i32) -> i32;
    fn type_can_enter(&mut self, unit: Option<UnitHandle>, kind: i32) -> bool;
    fn stats_scale(&mut self, unit: Option<UnitHandle>) -> f32;
    fn complex_hp(&mut self, unit: Option<UnitHandle>) -> f32;
    fn complex_max_hp(&mut self, unit: Option<UnitHandle>) -> f32;
    fn hit_points(&mut self, unit: Option<UnitHandle>) -> i32;
    fn position(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    fn has_complex(&mut self, unit: Option<UnitHandle>) -> bool;
    fn is_ambient(&mut self, unit: Option<UnitHandle>) -> bool;
    fn gate_positions(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2];
    fn scale(&mut self, unit: Option<UnitHandle>) -> f32;
    fn apply(&mut self, unit: Option<UnitHandle>, point: [f32; 3]) -> [f32; 3];
}

/// Simulation operations used by the live world and the order-checking tests.
pub trait UuOps {
    fn read<R>(&mut self, f: impl FnOnce(&mut dyn Records) -> R, sim_world: &crate::World) -> R;
    fn add_build_target(&mut self, unit: Option<UnitHandle>, piece: Option<UnitHandle>, sim_world: &mut crate::World);
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn start_idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn player_kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn step_aside(&mut self, movement: super::uu_world::SiteMove, sim_world: &mut crate::World);
    fn create_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        x: i32,
        y: i32,
        foundation: bool,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, amount: i32, sim_world: &mut crate::World);
    fn add_unseen(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn pay(&mut self, class: Option<UnitClassHandle>, player: Option<PlayerHandle>, sim_world: &mut crate::World);
    fn finish_wall(
        &mut self,
        unit: Option<UnitHandle>,
        completed_by: Option<Option<PlayerHandle>>,
        sim_world: &mut crate::World,
    );
    /// `UUEvent(a, b, c)` (TEST ONLY: UUTL)
    fn note_event(&mut self, words: [i32; 3], sim_world: &crate::World) {
        super::uu_note::event(sim_world, words);
    }
    /// `ee_units_uu_shape_wall(complex, corner, raised)`
    fn shape_new_wall(
        &mut self,
        piece: Option<UnitHandle>,
        at: [i32; 2],
        corner: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
}

/// Capture both IDs while the group's live slot is still borrowed.
pub(super) fn build_target_note(
    records: &mut dyn Records,
    unit: Option<UnitHandle>,
    piece: Option<UnitHandle>,
) -> [i32; 3] {
    [records.unit_id(unit), records.unit_id(piece), EVENT_BUILD_TARGET]
}

/// the goals cleared and the idle action restarted, with its UUTL note
pub fn restart_idle<H: UuOps + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let a = h.read(|r| r.unit_id(unit), sim_world);
    h.note_event([a, 0, EVENT_RESTART], sim_world);
    h.clear_goals(unit, sim_world);
    h.start_idle(unit, sim_world);
    h.action_changed(unit, sim_world);
}

/// The resource check is last and only runs on removable ambient units.
pub(super) fn ambient_resource(r: &mut (impl Records + ?Sized), unit: Option<UnitHandle>) -> Option<bool> {
    if !r.is_ambient(unit) || r.class_type(unit) == TYPE_PATH_POINT || !r.deletable(unit) {
        return None;
    }
    Some(r.resource_amount(unit) != 0)
}

/// Complete removal after the borrowed scan has emptied the unit.
pub(super) fn kill_ambient(h: &mut impl UuOps, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.kill(unit, sim_world);
    h.player_kill(unit, sim_world);
}

pub(super) fn step_aside(h: &mut impl UuOps, movement: super::uu_world::SiteMove, sim_world: &mut crate::World) {
    let [x, y] = movement.at;
    h.note_event([movement.id, x, y], sim_world);
    h.step_aside(movement, sim_world);
}

/// `EEEditorCanPlace`'s transport under the mouse takes a unit of the type
pub fn editor_transport_takes(r: &mut impl Records, player: Option<PlayerHandle>, unit_type: i32) -> bool {
    let Some(id) = r.unit_under_mouse() else { return false };
    let carrier = r.world_unit(id);
    let transport = if carrier.is_some() { r.complex(carrier) } else { None };
    transport.is_some()
        && r.player(transport) == player
        && r.transport_capacity(carrier) > 0
        && r.cargo_room(transport) >= r.type_weight(unit_type)
        && r.type_can_enter(transport, unit_type)
}

pub(super) fn needs_energy_wall(r: &mut dyn Records, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
    r.class_type(unit) == TYPE_WALL_SPACE && r.space_wall_available(player)
}

/// `EEPlanWall`'s new piece (its CreateUnit, shape, health, payment and paid flag, in the C++'s order)
#[allow(clippy::too_many_arguments)]
pub fn make_wall_piece<H: UuOps + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    x: i32,
    y: i32,
    corner: i32,
    placement: &mut crate::units::uu_world::WallPlacement<'_>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    use crate::units::uu_world::WallPlacement;
    let foundation = matches!(placement, WallPlacement::Foundation);
    let piece = h.create_unit(class, player, x, y, foundation, sim_world);
    let complex = h.shape_new_wall(piece, [x, y], corner, sim_world);
    match placement {
        WallPlacement::Foundation => {
            h.set_hit_points(piece, 1, sim_world);
            // (the original calls RTSTile::GetVisibility out of line through a helper level, 0x2035cf)
            if h.read(|r| r.tile_visibility(piece, player) > 0 && r.tile_visibility(piece, player) <= 1, sim_world) {
                h.add_unseen(piece, sim_world);
            }
            h.pay(class, player, sim_world);
        }
        WallPlacement::Complete(complete) => {
            let maximum = h.read(|r| r.max_hit_points(piece), sim_world);
            h.set_hit_points(piece, maximum, sim_world);
            complete(complex, sim_world);
        }
    }
    h.finish_wall(complex, (!foundation).then_some(player), sim_world);
    piece
}

/// Keep the original operand order for partially built walls.
fn scaled_rise(r: &mut (impl Records + ?Sized), wall: Option<UnitHandle>, z: f32) -> f32 {
    let rise = z * r.stats_scale(wall);
    if r.complex_built(wall) {
        return rise;
    }
    let hp = r.complex_hp(wall);
    let max = r.complex_max_hp(wall);
    (hp / max) * rise
}

/// Gates have a fixed rise. All other frames resolve from the installed geometry
/// table, so no renderer callback separates the frame from its transform.
pub fn wall_rise<H: UuOps + ?Sized>(h: &mut H, wall: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
    h.read(
        |r| {
            let z = if r.category(wall) == Some(EEUnitCategory::kUnitCategoryGate) {
                GATE_RISE_Z
            } else {
                let top = r.box_top(wall);
                r.apply(wall, top)[2]
            };
            scaled_rise(r, wall, z)
        },
        sim_world,
    )
}

/// Transform a dead unit's model top when available, otherwise return its position.
pub fn drop_point(r: &mut dyn Records, target: Option<UnitHandle>) -> [f32; 3] {
    if r.hit_points(target) > 0 || !r.has_complex(target) {
        return r.position(target);
    }
    let Some(mut top) = r.top_point(target) else { return r.position(target) };
    top[0] *= r.scale(target);
    top[1] *= r.scale(target);
    r.apply(target, top)
}

#[cfg(test)]
#[path = "uu_world_ops_tests.rs"]
mod tests;
