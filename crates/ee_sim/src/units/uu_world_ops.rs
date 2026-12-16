//! Compound unit operations preserve the order of model queries, actions and trace events.

/// the UUTL notes' third values (the C++'s UUEvent)
const EVENT_BUILD_TARGET: i32 = 1;
const EVENT_RESTART: i32 = 2;
/// `kUnitTypePathPoint`
const TYPE_PATH_POINT: i32 = 0xdf;
/// `kUnitCategoryGate`
const CATEGORY_GATE: i32 = 0x19;
/// a gate's rise
const GATE_RISE_Z: f32 = 1.2;
/// `kUnitTypeWallSpace`
const TYPE_WALL_SPACE: i32 = 0x2fe;

/// Read-only unit data for one uninterrupted part of an operation.
/// Calls that may change the world are unavailable until this borrow ends.
pub trait Records {
    type Model;
    fn model(&mut self, unit: u64) -> Self::Model;
    fn utility_stream(&self) -> Option<super::notes::NoteStream<128>>;
    fn unit_id(&mut self, unit: u64) -> i32;
    fn class_type(&mut self, unit: u64) -> i32;
    fn space_wall_available(&mut self, player: u64) -> bool;
    fn deletable(&mut self, unit: u64) -> bool;
    fn resource_amount(&mut self, unit: u64) -> i32;
    fn complex(&mut self, unit: u64) -> u64;
    fn player(&mut self, unit: u64) -> u64;
    fn transport_capacity(&mut self, unit: u64) -> i32;
    fn cargo_room(&mut self, unit: u64) -> i32;
    fn is_wall_not_tower(&mut self, unit: u64) -> bool;
    fn tile_visibility(&mut self, unit: u64, player: u64) -> u32;
    fn max_hit_points(&mut self, unit: u64) -> i32;
    fn paid(&mut self, unit: u64) -> bool;
    fn category(&mut self, unit: u64) -> i32;
    fn complex_built(&mut self, unit: u64) -> bool;
    fn unit_under_mouse(&mut self) -> i32;
    fn world_unit(&mut self, id: i32) -> u64;
    fn type_weight(&mut self, kind: i32) -> i32;
    fn type_can_enter(&mut self, unit: u64, kind: i32) -> bool;
    fn stats_scale(&mut self, unit: u64) -> f32;
    fn complex_hp(&mut self, unit: u64) -> f32;
    fn complex_max_hp(&mut self, unit: u64) -> f32;
    fn hit_points(&mut self, unit: u64) -> i32;
    fn position(&mut self, unit: u64) -> [f32; 3];
    fn has_complex(&mut self, unit: u64) -> bool;
    fn is_ambient(&mut self, unit: u64) -> bool;
    fn gate_positions(&mut self, gate: u64) -> [[f32; 3]; 2];
    fn scale(&mut self, unit: u64) -> f32;
    fn apply(&mut self, unit: u64, point: [f32; 3]) -> [f32; 3];
}

/// Simulation operations used by the live world and the order-checking tests.
pub trait UuOps {
    type Model;
    fn read<R>(&mut self, f: impl FnOnce(&mut dyn Records<Model = Self::Model>) -> R) -> R;
    fn add_build_target(&mut self, unit: u64, piece: u64);
    fn clear_goals(&mut self, unit: u64);
    fn start_idle(&mut self, unit: u64);
    fn action_changed(&mut self, unit: u64);
    fn kill(&mut self, unit: u64);
    fn player_kill(&mut self, unit: u64);
    fn step_aside(&mut self, movement: super::uu_world::SiteMove);
    fn create_unit(&mut self, class: u64, player: u64, x: i32, y: i32, foundation: bool) -> u64;
    fn set_hit_points(&mut self, unit: u64, amount: i32);
    fn add_unseen(&mut self, unit: u64);
    fn pay(&mut self, class: u64, player: u64);
    fn add_construction_site(&mut self, unit: u64);
    fn space_energy_wall(&mut self, unit: u64);
    fn ensure_paid(&mut self, unit: u64);
    fn top_point(&mut self, model: Self::Model) -> Option<[f32; 3]>;
    fn box_top(&mut self, model: Self::Model) -> [f32; 3];
    /// `UUEvent(a, b, c)` (TEST ONLY: UUTL)
    fn note_event(&mut self, stream: Option<super::notes::NoteStream<128>>, words: [i32; 3]) {
        super::uu_note::event(stream, words);
    }
    /// `ee_units_uu_shape_wall(complex, corner, raised)`
    fn shape_new_wall(&mut self, piece: u64, at: [i32; 2], corner: i32) -> u64;
}

/// `AddBuildTarget` with its UUTL note
pub fn add_build_target<H: UuOps + ?Sized>(h: &mut H, unit: u64, piece: u64) {
    let (a, b, stream) = h.read(|records| (records.unit_id(unit), records.unit_id(piece), records.utility_stream()));
    h.note_event(stream, [a, b, EVENT_BUILD_TARGET]);
    h.add_build_target(unit, piece);
}

/// the goals cleared and the idle action restarted, with its UUTL note
pub fn restart_idle<H: UuOps + ?Sized>(h: &mut H, unit: u64) {
    let (a, stream) = h.read(|r| (r.unit_id(unit), r.utility_stream()));
    h.note_event(stream, [a, 0, EVENT_RESTART]);
    h.clear_goals(unit);
    h.start_idle(unit);
    h.action_changed(unit);
}

/// The resource check is last and only runs on removable ambient units.
pub(super) fn ambient_resource(r: &mut (impl Records + ?Sized), unit: u64) -> Option<bool> {
    if !r.is_ambient(unit) || r.class_type(unit) == TYPE_PATH_POINT || !r.deletable(unit) {
        return None;
    }
    Some(r.resource_amount(unit) != 0)
}

/// Complete removal after the borrowed scan has emptied the unit.
pub(super) fn kill_ambient(h: &mut impl UuOps, unit: u64) {
    h.kill(unit);
    h.player_kill(unit);
}

pub(super) fn step_aside(
    h: &mut impl UuOps,
    movement: super::uu_world::SiteMove,
    stream: Option<super::notes::NoteStream<128>>,
) {
    let [x, y] = movement.at;
    h.note_event(stream, [movement.id, x, y]);
    h.step_aside(movement);
}

/// `EEEditorCanPlace`'s transport under the mouse takes a unit of the type
pub fn editor_transport_takes<H: UuOps + ?Sized>(h: &mut H, player: u64, unit_type: i32) -> bool {
    h.read(|r| {
        let id = r.unit_under_mouse();
        if id == -1 {
            return false;
        }
        let carrier = r.world_unit(id);
        let transport = if carrier != 0 { r.complex(carrier) } else { 0 };
        transport != 0
            && r.player(transport) == player
            && r.transport_capacity(carrier) > 0
            && r.cargo_room(transport) >= r.type_weight(unit_type)
            && r.type_can_enter(transport, unit_type)
    })
}

/// `EEPlanWall`'s new piece (its CreateUnit, shape, health, payment and paid flag, in the C++'s order)
pub fn make_wall_piece<H: UuOps + ?Sized>(
    h: &mut H,
    class: u64,
    player: u64,
    x: i32,
    y: i32,
    corner: i32,
    placement: &mut crate::units::uu_world::WallPlacement<'_>,
) -> u64 {
    use crate::units::uu_world::WallPlacement;
    let foundation = matches!(placement, WallPlacement::Foundation);
    let piece = h.create_unit(class, player, x, y, foundation);
    let complex = h.shape_new_wall(piece, [x, y], corner);
    match placement {
        WallPlacement::Foundation => {
            h.set_hit_points(piece, 1);
            // (the original calls RTSTile::GetVisibility out of line through a helper level, 0x2035cf)
            if h.read(|r| r.tile_visibility(piece, player) > 0 && r.tile_visibility(piece, player) <= 1) {
                h.add_unseen(piece);
            }
            h.pay(class, player);
            if h.read(|r| r.is_wall_not_tower(complex)) {
                h.add_construction_site(complex);
            }
        }
        WallPlacement::Complete(complete) => {
            let maximum = h.read(|r| r.max_hit_points(piece));
            h.set_hit_points(piece, maximum);
            complete(complex);
            if h.read(|r| r.class_type(complex) == TYPE_WALL_SPACE && r.space_wall_available(player)) {
                h.space_energy_wall(complex);
            }
        }
    }
    h.ensure_paid(complex);
    piece
}

/// Keep the original operand order for partially built walls.
fn scaled_rise(r: &mut (impl Records + ?Sized), wall: u64, z: f32) -> f32 {
    let rise = z * r.stats_scale(wall);
    if r.complex_built(wall) {
        return rise;
    }
    let hp = r.complex_hp(wall);
    let max = r.complex_max_hp(wall);
    (hp / max) * rise
}

enum Projection<T, M> {
    Ready(T),
    Model(M),
}

/// A gate uses a fixed height. Other pieces consume the frame bounds before
/// resolving the current location, scale and construction progress together.
pub fn wall_rise<H: UuOps + ?Sized>(h: &mut H, wall: u64) -> f32 {
    let top = match h.read(|r| {
        if r.category(wall) == CATEGORY_GATE {
            Projection::Ready(scaled_rise(r, wall, GATE_RISE_Z))
        } else {
            Projection::Model(r.model(wall))
        }
    }) {
        Projection::Ready(rise) => return rise,
        Projection::Model(model) => h.box_top(model),
    };
    h.read(|r| {
        let z = r.apply(wall, top)[2];
        scaled_rise(r, wall, z)
    })
}

/// Transform a dead unit's model top when available, otherwise return its position.
pub fn drop_point<H: UuOps + ?Sized>(h: &mut H, target: u64) -> [f32; 3] {
    // The model lookup can change the unit. Re-read its transform or
    // fallback position only after the graphic query has returned.
    let top = match h.read(|r| {
        if r.hit_points(target) > 0 || !r.has_complex(target) {
            Projection::Ready(r.position(target))
        } else {
            Projection::Model(r.model(target))
        }
    }) {
        Projection::Ready(position) => return position,
        Projection::Model(model) => h.top_point(model),
    };
    h.read(|r| {
        let Some(mut top) = top else { return r.position(target) };
        top[0] *= r.scale(target);
        top[1] *= r.scale(target);
        r.apply(target, top)
    })
}

#[cfg(test)]
#[path = "uu_world_ops_tests.rs"]
mod tests;
