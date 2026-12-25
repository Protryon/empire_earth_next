//! The game camera: its moves, the path that a scenario lets it follow, its update every tick and the clipping
//! distances. Its state is [`EeAppCameraFields`], its math `ee_render::view::camera_math`.
//!
//! The key list (of [`EeAppCameraKey`]), the two units it holds on to (by id) and the world (the units, the terrain mesh, the viewport and the switches) are reached
//! through [`CameraHost`]. [`update`] returns what the caller applies after it (the view to the world and the viewport,
//! the mini map's refresh), so no host call here reaches back into the camera.
//!
//! The update runs in the simulation tick, so its `f32` operations keep their order (RUST_PLAN 2.1).

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeQuaternion, GeTransformation, GeVector};
use ee_base::math::um::{um_arccos, um_arctan2};
use ee_render::view::camera_math::{
    self as math, CameraAction, CameraPose, CameraRays, CameraStep, EdgePlanes, Ground,
};
use ee_sim::ids::SavedUnitId;

/// The x of "no location" (`GE3DPoint(-10000, 0, 0)`).
const NO_X: f32 = -10000.0;
#[allow(clippy::approx_constant)] // the original's .rdata value
const DEFAULT_YAW: f32 = 0.7853982;
const ZOOM_HEIGHT: f32 = 0.1;
const ZOOM_HEIGHT_FREE: f32 = 0.0;
const ZOOM_DISTANCE: f32 = -20.5;
const ZOOM_DISTANCE_FREE: f32 = -42.0;
const FOLLOW_RISE: f32 = -0.1;
const UPDATE_ZOOM: f32 = -1.1;
const HALF_PI: f32 = 1.5707964;

/// What the camera's world is set to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CameraSwitches {
    /// The camera moves freely, as the settings allow.
    pub free: bool,
    /// The far zoom distance also outside the free camera.
    pub far_rear: bool,
    /// A cinematic plays.
    pub cinematic: bool,
    /// The view is flat, as in a picture of the whole map.
    pub orthographic: bool,
    pub has_map: bool,
}

/// What the camera asks of a unit that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraUnit {
    pub alive: bool,
    pub on_map: bool,
}

/// What the caller applies after an [`update`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CameraUpdate {
    /// Nothing: the view did not change.
    Same,
    /// The view.
    View,
    /// The view, and the half size of the flat view's rectangle.
    Flat(f32),
}

pub use ee_render::camera::{EeAppCameraFields, EeAppCameraKey};
pub use ee_sim::world::camera_targets::CameraSlot;

/// The game's side of the camera: the followed units' handles, the key list and the world. Every call is a read or a
/// write of something that is not the camera's record.
pub trait CameraHost {
    /// the unit of a slot, if it still exists
    fn unit(&mut self, slot: CameraSlot, sim_world: &ee_sim::World) -> Option<SavedUnitId>;
    /// stores a slot's handle (no reference counting)
    fn set_unit(&mut self, slot: CameraSlot, id: Option<SavedUnitId>);
    fn reference(&mut self, id: SavedUnitId, sim_world: &mut ee_sim::World);
    fn dereference(&mut self, id: SavedUnitId, sim_world: &mut ee_sim::World);
    /// None for a unit that no longer exists
    fn unit_state(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<CameraUnit>;
    /// a complex unit's container, else the unit itself
    fn container(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> SavedUnitId;
    /// `GetUnitPoint`: the model centre at camera-focus height, else the tile centre
    fn unit_point(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Ge3DPoint;
    /// a complex unit that does not face the camera: its physical model's location (`GetUnitTurn`'s), else None
    fn unit_location(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<GeTransformation>;
    /// the followed unit's speed times the game speed when it is a complex unit outside a cinematic (`GoTo`'s
    /// following), else None
    fn follow_rate(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<f32>;
    /// a unit of another player than the local one that the local player cannot see (false for one that does not
    /// resolve)
    fn hidden(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> bool;
    fn key_count(&mut self) -> usize;
    fn key(&mut self, index: usize) -> EeAppCameraKey;
    fn clear_keys(&mut self);
    fn switches(&mut self, sim_world: &ee_sim::World) -> CameraSwitches;
    /// `gWorld.transformation` (the pitch of mode 2)
    fn world_transformation(&mut self, sim_world: &ee_sim::World) -> GeTransformation;
    /// `gWorld.camera_yaw`
    fn world_camera_yaw(&mut self, sim_world: &ee_sim::World) -> f32;
    /// the terrain mesh (ee_gfx camera.rs's `Ground`)
    fn valid_tile(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool;
    fn valid_point(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool;
    fn mesh_z(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> f32;
    fn edge_planes(&mut self, sim_world: &ee_sim::World) -> EdgePlanes;
    /// `EEMap::GetScreenLine` of a screen point
    fn screen_line(&mut self, x: f32, y: f32) -> Ge3DLine;
    /// `EEMap::GetLocationOnLine(line, point, true)`: the point when a tile was hit
    fn location_on_line(&mut self, line: &Ge3DLine, sim_world: &ee_sim::World) -> Option<Ge3DPoint>;
    /// the viewport's x centre, y centre and half height
    fn viewport(&mut self) -> (f32, f32, f32);
    /// the viewport camera's position
    fn viewport_camera(&mut self) -> Ge3DPoint;
    fn front_clipping(&mut self) -> f32;
    /// the viewport's front, then rear clipping distance
    fn set_clipping(&mut self, front: f32, rear: f32);
    /// The pitch that the mods have for the camera's
    fn shown_pitch(&mut self, _zoom: f32, _mode: i32, pitch: f32, _sim_world: &ee_sim::World) -> f32 {
        pitch
    }
    /// The rear clipping distance of the normal camera
    fn view_distance(&mut self) -> f32 {
        math::REAR_NORMAL
    }
}

/// The terrain mesh through the host.
struct HostGround<'a, H: CameraHost + ?Sized>(&'a mut H, &'a ee_sim::World);

impl<H: CameraHost + ?Sized> Ground for HostGround<'_, H> {
    fn valid_tile(&mut self, x: f32, y: f32) -> bool {
        self.0.valid_tile(x, y, self.1)
    }
    fn valid_point(&mut self, x: f32, y: f32) -> bool {
        self.0.valid_point(x, y, self.1)
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        self.0.mesh_z(x, y, self.1)
    }
}

fn no_location() -> Ge3DPoint {
    Ge3DPoint::new(NO_X, 0.0, 0.0)
}

/// `GETransformation t; t.SetOrientationYPR(yaw, pitch, roll)` on an identity.
fn ypr(yaw: f32, pitch: f32, roll: f32) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
    t
}

/// `GetPitch(zoom, mode)` (the world's transformation for mode 2).
pub fn pitch<H: CameraHost + ?Sized>(h: &mut H, zoom: f32, mode: i32, sim_world: &ee_sim::World) -> f32 {
    let world = h.world_transformation(sim_world);
    let pitch = math::pitch(zoom, mode, &world);
    h.shown_pitch(zoom, mode, pitch, sim_world)
}

/// `GetOffset(step)`.
pub fn offset(c: &EeAppCameraFields, step: f32) -> Ge3DPoint {
    math::lerp(c.start_offset, c.end_offset, step)
}

/// `GetLocation(step)`.
pub fn location(c: &EeAppCameraFields, step: f32) -> Ge3DPoint {
    math::lerp(c.start_focus, c.end_focus, step)
}

/// `GetViewTurn(step)`.
pub fn view_turn(c: &EeAppCameraFields, step: f32) -> GeTransformation {
    c.start_view_turn.slerp(&c.end_view_turn, step).to_transformation()
}

/// `GetOffsetTurn(step)`.
pub fn offset_turn(c: &EeAppCameraFields, step: f32) -> GeTransformation {
    c.start_offset_turn.slerp(&c.end_offset_turn, step).to_transformation()
}

/// `ResetPath`: drops the keys and unlocks the camera.
pub fn reset_path<H: CameraHost + ?Sized>(c: &mut EeAppCameraFields, h: &mut H) {
    h.clear_keys();
    c.locked = false;
    c.waited = 0.0;
}

/// `ClearUnitA`: stops following the focused unit, releasing it.
pub fn clear_unit_a<H: CameraHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    if let Some(id) = h.unit(CameraSlot::Focus, sim_world) {
        h.set_unit(CameraSlot::Focus, None);
        h.dereference(id, sim_world);
    }
}

/// `ClearUnitB`: stops facing the target unit or point, releasing the unit.
pub fn clear_unit_b<H: CameraHost + ?Sized>(c: &mut EeAppCameraFields, h: &mut H, sim_world: &mut ee_sim::World) {
    let id = h.unit(CameraSlot::Facing, sim_world);
    reset_target(c);
    if let Some(id) = id {
        h.set_unit(CameraSlot::Facing, None);
        h.dereference(id, sim_world);
    }
}

pub(crate) fn reset_target(c: &mut EeAppCameraFields) {
    c.follows_unit_b = false;
    c.target_point.x = NO_X;
}

/// `SetClippingDistances`: the viewport's front and rear clipping distances from the view rays through the screen's
/// centre, top and bottom (fixed ones in the orthographic view).
pub fn set_clipping_distances<H: CameraHost + ?Sized>(c: &EeAppCameraFields, h: &mut H, sim_world: &ee_sim::World) {
    let switches = h.switches(sim_world);
    let perspective = !switches.orthographic;
    let mut rays = CameraRays::default();
    let mut camera = Ge3DPoint::default();
    if perspective {
        let (x, y, half) = h.viewport();
        rays.center = h.screen_line(x, y);
        rays.top = h.screen_line(x, y + half);
        rays.bottom = h.screen_line(x, y - half);
        camera = h.viewport_camera();
    }
    let clipping = math::clipping_distances(
        if perspective { Some(&rays) } else { None },
        camera,
        c.mode,
        c.zoom,
        switches.free,
        switches.far_rear,
        h.view_distance(),
    );
    h.set_clipping(clipping.front, clipping.rear);
}

/// `KeepPose`: the current interpolated pose becomes the next move's start.
pub fn keep_pose(c: &mut EeAppCameraFields) {
    c.start_view_turn = c.start_view_turn.slerp(&c.end_view_turn, c.fraction);
    c.start_offset_turn = c.start_offset_turn.slerp(&c.end_offset_turn, c.fraction);
    c.start_offset = offset(c, c.fraction);
    c.start_focus = location(c, c.fraction);
}

/// `GoTo`: the move from the current pose to a key, at a speed from the distances or the followed unit's velocity.
pub fn go_to<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    key: &EeAppCameraKey,
    sim_world: &ee_sim::World,
) {
    let a = h.unit(CameraSlot::Focus, sim_world);
    // the followed unit's speed is read only when following (as the original did)
    let follow = a.and_then(|a| h.follow_rate(a, sim_world));
    let key = *key;
    keep_pose(c);
    c.end_view_turn = GeQuaternion::from_transformation(&key.view_turn);
    c.end_offset_turn = GeQuaternion::from_transformation(&key.offset_turn);
    c.end_offset = key.offset;
    c.end_focus = key.focus;
    c.wait = key.wait;
    c.changed = key.changed;
    let g = math::go_to_speed(
        c.start_offset,
        c.end_offset,
        c.start_focus,
        c.end_focus,
        key.rate,
        follow.is_some(),
        follow.unwrap_or(0.0),
    );
    if g.snap_offset {
        c.start_offset = c.end_offset;
    }
    if g.snap_focus {
        c.start_focus = c.end_focus;
    }
    c.fraction = 0.0;
    c.rate = g.speed;
    c.waited = 0.0;
}

/// A key from the current end pose: the turns as transformations, the end offset and focus, no wait, rate 1, the
/// jump flag kept.
fn end_key(c: &EeAppCameraFields) -> EeAppCameraKey {
    EeAppCameraKey {
        view_turn: c.end_view_turn.to_transformation(),
        offset_turn: c.end_offset_turn.to_transformation(),
        offset: c.end_offset,
        focus: c.end_focus,
        wait: 0.0,
        rate: 1.0,
        changed: c.changed,
    }
}

/// `NextKey`: the path's next key (locking the camera), or the path's end.
pub fn next_key<H: CameraHost + ?Sized>(c: &mut EeAppCameraFields, h: &mut H, sim_world: &ee_sim::World) {
    c.path_index = c.path_index.wrapping_add(1);
    if c.path_index >= 0 && (c.path_index as usize) < h.key_count() {
        let key = h.key(c.path_index as usize);
        go_to(c, h, &key, sim_world);
        c.locked = true;
        return;
    }
    reset_path(c, h);
}

/// `StartPath`: plays the path from its first key, dropping the followed units (not while a path plays).
pub fn start_path<H: CameraHost + ?Sized>(c: &mut EeAppCameraFields, h: &mut H, sim_world: &mut ee_sim::World) {
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    c.path_index = -1;
    next_key(c, h, sim_world);
}

/// `BuildView(step)`: the view at a point of the move, kept above the ground.
pub fn build_view<H: CameraHost + ?Sized>(
    c: &EeAppCameraFields,
    h: &mut H,
    step: f32,
    sim_world: &ee_sim::World,
) -> GeTransformation {
    let pose = CameraPose {
        view_start: c.start_view_turn,
        view_end: c.end_view_turn,
        offset_start: c.start_offset_turn,
        offset_end: c.end_offset_turn,
        start_offset: c.start_offset,
        end_offset: c.end_offset,
        start_focus: c.start_focus,
        end_focus: c.end_focus,
    };
    let plain = h.unit(CameraSlot::Focus, sim_world).is_none()
        && h.unit(CameraSlot::Facing, sim_world).is_none()
        && !h.switches(sim_world).free
        && !c.locked;
    let front = h.front_clipping();
    math::build_view(&pose, step, c.mode, front, plain, &mut HostGround(h, sim_world))
}

/// `GetGroundPoint(line)`: a scroll line's end clipped to the map edges, on the ground when close or below 0.
pub fn ground_point<H: CameraHost + ?Sized>(
    c: &EeAppCameraFields,
    h: &mut H,
    line: &Ge3DLine,
    sim_world: &ee_sim::World,
) -> Ge3DPoint {
    let planes = h.edge_planes(sim_world);
    let start = offset(c, c.fraction);
    math::ground_point(line, &planes, start, c.mode, &mut HostGround(h, sim_world))
}

/// `GetUnitTurn(unit)`: the unit's heading plus the follow turn and the zoom's pitch, else the current offset turn.
pub fn unit_turn<H: CameraHost + ?Sized>(
    c: &EeAppCameraFields,
    h: &mut H,
    id: Option<SavedUnitId>,
    sim_world: &ee_sim::World,
) -> GeTransformation {
    let pitch = pitch(h, c.zoom, c.mode, sim_world);
    match id.and_then(|id| h.unit_location(id, sim_world)) {
        Some(mut location) => {
            location.m[0][3] = 0.0;
            location.m[1][3] = 0.0;
            location.m[2][3] = 0.0;
            location.rotate(c.turn_yaw, c.turn_pitch, 0.0);
            location.compose(&ypr(0.0, pitch, 0.0))
        }
        None => c.end_offset_turn.to_transformation(),
    }
}

/// `Revolve(angles)`: turns the view turn by a yaw and a pitch as a new move.
pub fn revolve<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    yaw: f32,
    pitch: f32,
    sim_world: &ee_sim::World,
) {
    if c.locked {
        return;
    }
    let rotation = c.end_view_turn.to_transformation();
    let result = rotation.compose(&ypr(0.0, pitch, 0.0));
    let mut key = end_key(c);
    key.view_turn = ypr(yaw, 0.0, 0.0).compose(&result);
    go_to(c, h, &key, sim_world);
}

/// `Rotate(angles)`: turns the offset turn by a yaw and a pitch as a new move.
pub fn rotate<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    yaw: f32,
    pitch: f32,
    sim_world: &ee_sim::World,
) {
    if c.locked {
        return;
    }
    let rotation = c.end_offset_turn.to_transformation();
    let result = rotation.compose(&ypr(0.0, pitch, 0.0));
    let mut key = end_key(c);
    key.offset_turn = ypr(yaw, 0.0, 0.0).compose(&result);
    go_to(c, h, &key, sim_world);
}

/// Whether a unit passed to `MoveTo` is usable: there, alive and on the map.
fn usable<H: CameraHost + ?Sized>(h: &mut H, id: SavedUnitId, sim_world: &ee_sim::World) -> bool {
    h.unit_state(id, sim_world).is_some_and(|unit| unit.alive && unit.on_map)
}

/// Whether a container (or the unit itself) is on the map.
fn on_map<H: CameraHost + ?Sized>(h: &mut H, id: SavedUnitId, sim_world: &ee_sim::World) -> bool {
    h.unit_state(id, sim_world).is_some_and(|unit| unit.on_map)
}

/// `MoveTo`'s arguments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeAppCameraMove {
    pub unit_a: Option<SavedUnitId>,
    pub location_a: Ge3DPoint,
    pub flag_a: bool,
    pub duration: f32,
    pub unit_b: Option<SavedUnitId>,
    pub location_b: Ge3DPoint,
    pub flag_b: bool,
    pub zoom: f32,
    pub turn_yaw: f32,
    pub turn_pitch: f32,
}

impl EeAppCameraMove {
    /// A message follows its subject. When asked to face it, use the same subject as the second target.
    pub(crate) fn for_message(subject: Option<SavedUnitId>, scroll_speed: i32, facing: bool) -> Self {
        Self {
            unit_a: subject,
            location_a: no_location(),
            flag_a: true,
            duration: scroll_speed as f32,
            unit_b: if facing { subject } else { None },
            location_b: no_location(),
            flag_b: false,
            zoom: 0.1,
            turn_yaw: if facing { std::f32::consts::PI } else { 0.0 },
            turn_pitch: 0.0,
        }
    }
}

/// `MoveTo`: a move that focuses on a unit or point and faces another unit or point, optionally following them, with
/// a zoom, a duration and a follow turn.
pub fn move_to<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    m: &EeAppCameraMove,
    sim_world: &mut ee_sim::World,
) {
    let m = *m;
    let mut target = m.location_b;
    let mut turn = false;
    let mut unit_a = m.unit_a.filter(|&id| usable(h, id, sim_world));
    let mut unit_b = m.unit_b.filter(|&id| usable(h, id, sim_world));
    if c.locked {
        return;
    }
    let switches = h.switches(sim_world);
    let free = switches.free;
    c.turn_yaw = m.turn_yaw;
    c.turn_pitch = m.turn_pitch;
    let mut key = EeAppCameraKey { offset: c.end_offset, focus: c.end_focus, ..Default::default() };
    target.x = NO_X;
    key.offset_turn = c.end_offset_turn.to_transformation();
    if m.zoom >= -1.0 {
        let zoom = if m.zoom < 0.0 { 0.0 } else { m.zoom };
        let far = if c.mode != 3 && !free && !switches.far_rear { ZOOM_DISTANCE } else { ZOOM_DISTANCE_FREE };
        let height = if c.mode != 3 && !free { ZOOM_HEIGHT } else { ZOOM_HEIGHT_FREE };
        key.offset.y = (far - height) * zoom + height;
    }
    if let Some(id) = unit_a {
        if h.unit(CameraSlot::Focus, sim_world).is_some() {
            clear_unit_a(h, sim_world);
        }
        if m.zoom >= -1.0 {
            c.zoom = m.zoom;
        }
        let id = h.container(id, sim_world);
        unit_a = Some(id);
        if on_map(h, id, sim_world) {
            if m.flag_a && h.unit(CameraSlot::Focus, sim_world) != unit_a {
                let alive = if h.unit(CameraSlot::Focus, sim_world).is_some() {
                    clear_unit_a(h, sim_world);
                    on_map(h, id, sim_world)
                } else {
                    true
                };
                if alive {
                    h.set_unit(CameraSlot::Focus, unit_a);
                    h.reference(id, sim_world);
                }
            }
            key.focus = h.unit_point(id, sim_world);
            if c.mode == 3 || free {
                key.focus.z += key.offset.y * FOLLOW_RISE;
            }
        }
    } else if m.location_a.x != NO_X {
        if h.unit(CameraSlot::Focus, sim_world).is_some() {
            clear_unit_a(h, sim_world);
        }
        key.focus = m.location_a;
    }
    if let Some(id) = unit_b {
        if h.unit(CameraSlot::Facing, sim_world).is_some() {
            clear_unit_b(c, h, sim_world);
        }
        if m.zoom >= -1.0 {
            c.zoom = m.zoom;
        }
        let id = h.container(id, sim_world);
        unit_b = Some(id);
        if on_map(h, id, sim_world) {
            if m.flag_b {
                if h.unit(CameraSlot::Facing, sim_world) != unit_b {
                    let alive = if h.unit(CameraSlot::Facing, sim_world).is_some() {
                        clear_unit_b(c, h, sim_world);
                        on_map(h, id, sim_world)
                    } else {
                        true
                    };
                    if alive {
                        h.set_unit(CameraSlot::Facing, unit_b);
                        h.reference(id, sim_world);
                        c.follows_unit_b = true;
                    }
                } else {
                    c.follows_unit_b = true;
                }
            } else {
                c.follows_unit_b = false;
            }
            target = h.unit_point(id, sim_world);
        }
    } else if m.location_b.x != NO_X {
        if h.unit(CameraSlot::Facing, sim_world).is_some() {
            clear_unit_b(c, h, sim_world);
        }
        target = m.location_b;
        if m.flag_b {
            c.target_point = m.location_b;
        }
    }
    'done: {
        if target.x != NO_X {
            if unit_a.is_some() && unit_a == unit_b {
                key.offset_turn = unit_turn(c, h, unit_a, sim_world);
            } else {
                if m.location_a.x != NO_X && m.location_b.x != NO_X {
                    if c.mode == 2 || m.zoom < -1.0 {
                        break 'done;
                    }
                    if c.mode == 3 || free {
                        key.focus.z += key.offset.y * FOLLOW_RISE;
                    }
                    c.zoom = m.zoom;
                    let p = pitch(h, m.zoom, c.mode, sim_world);
                    key.offset_turn.set_orientation(RotationOrder::Ypr, DEFAULT_YAW, p, 0.0);
                }
                turn = true;
            }
        } else if c.mode != 2 && m.zoom >= -1.0 {
            let p = pitch(h, m.zoom, c.mode, sim_world);
            if c.turn_yaw == 0.0 {
                key.offset_turn.set_orientation(RotationOrder::Ypr, DEFAULT_YAW, p, 0.0);
            } else {
                let yaw = h.world_camera_yaw(sim_world);
                key.offset_turn.set_orientation(RotationOrder::Ypr, yaw, p, 0.0);
            }
        }
    }
    key.view_turn = GeTransformation::IDENTITY;
    key.wait = 0.0;
    key.rate = if m.duration != 0.0 { 1.0 / m.duration } else { 0.0 };
    key.changed = m.duration == 0.0;
    go_to(c, h, &key, sim_world);
    if turn {
        let mut direction = GeVector::new(target.x - key.focus.x, target.y - key.focus.y, target.z - key.focus.z);
        direction.normalize();
        key.offset_turn.set_orientation(
            RotationOrder::Ypr,
            um_arctan2(-direction.x, direction.y),
            um_arccos(-direction.z) - HALF_PI,
            0.0,
        );
        go_to(c, h, &key, sim_world);
    }
}

/// The follow move `Update`, `SetZoom` and `SetMode` restart: the followed units and target as they are.
fn refollow<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    duration: f32,
    zoom: f32,
    sim_world: &mut ee_sim::World,
) {
    let a = h.unit(CameraSlot::Focus, sim_world);
    let b = h.unit(CameraSlot::Facing, sim_world);
    let m = EeAppCameraMove {
        unit_a: a,
        location_a: no_location(),
        flag_a: a.is_some(),
        duration,
        unit_b: b,
        location_b: c.target_point,
        flag_b: c.target_point.x != NO_X || b.is_some(),
        zoom,
        turn_yaw: c.turn_yaw,
        turn_pitch: c.turn_pitch,
    };
    move_to(c, h, &m, sim_world);
}

/// `SetZoom`: the zoom, re-aimed at the current focus and target over 0.3 s (not while a path plays).
pub fn set_zoom<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    zoom: f32,
    sim_world: &mut ee_sim::World,
) {
    if c.locked {
        return;
    }
    c.zoom = zoom;
    refollow(c, h, 0.3, zoom, sim_world);
}

/// `SetMode`: the mode, then the zoom again.
pub fn set_mode<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    mode: i32,
    sim_world: &mut ee_sim::World,
) {
    c.mode = mode;
    set_zoom(c, h, c.zoom, sim_world);
}

/// `SetChanged`: the camera jumps to its target on the next update, unless a path plays.
pub fn set_changed(c: &mut EeAppCameraFields) {
    if !c.locked {
        c.changed = true;
    }
}

/// `Scroll(dx, dy)`: the focus moved over the ground by a screen delta scaled by the zoom, kept inside the map;
/// leaves the free camera mode outside cinematics.
pub fn scroll<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    dx: f32,
    dy: f32,
    sim_world: &mut ee_sim::World,
) {
    let (x, y, half) = h.viewport();
    let scale = c.zoom + 0.5; // the zoom before a mode switch below resets it
    let switches = h.switches(sim_world);
    let minimum = math::minimum_height(c.mode);
    let p = pitch(h, c.zoom, c.mode, sim_world);
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    c.turn_yaw = 0.0;
    c.turn_pitch = 0.0;
    if !switches.cinematic && c.mode == 3 {
        set_mode(c, h, 0, sim_world);
        set_zoom(c, h, 1.0, sim_world);
    }
    let direction = math::scroll_direction(&c.view, dx, dy, scale);
    let mut target = location(c, c.fraction);
    let line = Ge3DLine { start: target, direction };
    target = ground_point(c, h, &line, sim_world);
    let start = offset(c, c.fraction);
    if math::scroll_is_near(start) {
        let line = h.screen_line(x, y + half);
        if let Some(mut ground) = h.location_on_line(&line, sim_world) {
            ground.z += minimum;
            if ground.z > target.z {
                target.z = ground.z;
            }
        }
    }
    if switches.has_map {
        let planes = h.edge_planes(sim_world);
        target = math::clamp_to_map(target, &planes);
    }
    let mut key = end_key(c);
    key.focus = target;
    if c.mode != 2 {
        key.offset_turn = ypr(DEFAULT_YAW, p, 0.0);
        c.changed = true;
    }
    key.changed = c.changed;
    go_to(c, h, &key, sim_world);
    c.start_focus.x = c.end_focus.x;
    c.start_focus.y = c.end_focus.y;
}

/// `SetOffset(point, immediate)`: the camera offset as a new move, dropping the followed units.
pub fn set_offset<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    point: Ge3DPoint,
    immediate: bool,
    sim_world: &mut ee_sim::World,
) {
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    let mut key = end_key(c);
    key.offset = point;
    go_to(c, h, &key, sim_world);
    if immediate {
        c.start_offset = c.end_offset;
    }
}

/// `SetViewTurn(t, immediate)`.
pub fn set_view_turn<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    t: &GeTransformation,
    immediate: bool,
    sim_world: &mut ee_sim::World,
) {
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    let mut key = end_key(c);
    key.view_turn = *t;
    go_to(c, h, &key, sim_world);
    if immediate {
        c.start_view_turn = c.end_view_turn;
    }
}

/// `SetOffsetTurn(t, immediate)`.
pub fn set_offset_turn<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    t: &GeTransformation,
    immediate: bool,
    sim_world: &mut ee_sim::World,
) {
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    let mut key = end_key(c);
    key.offset_turn = *t;
    go_to(c, h, &key, sim_world);
    if immediate {
        c.start_offset_turn = c.end_offset_turn;
    }
}

/// `SetLocation(location, immediate, follow terrain)`: the focus as a new move, on the terrain when asked.
pub fn set_location<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    location: Ge3DPoint,
    immediate: bool,
    follow_terrain: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut location = location;
    let minimum = math::minimum_height(c.mode);
    if c.locked {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    let switches = h.switches(sim_world);
    if !switches.orthographic && follow_terrain {
        if h.valid_tile(location.x, location.y, sim_world) {
            location.z = h.mesh_z(location.x, location.y, sim_world) + minimum;
            if location.z < 0.0 && !switches.free {
                location.z = minimum;
            }
        } else {
            location.z = minimum;
        }
    }
    let mut key = end_key(c);
    key.focus = location;
    go_to(c, h, &key, sim_world);
    if immediate {
        c.start_focus = c.end_focus;
    }
}

/// `Follow(unit, face, duration, yaw, pitch)`: follows a unit (and faces it), unless it is another player's unit the
/// local player cannot see.
#[allow(clippy::too_many_arguments)]
pub fn follow<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    id: Option<SavedUnitId>,
    face: bool,
    duration: f32,
    yaw: f32,
    pitch: f32,
    sim_world: &mut ee_sim::World,
) {
    if id.is_some_and(|id| h.hidden(id, sim_world)) {
        return;
    }
    clear_unit_a(h, sim_world);
    clear_unit_b(c, h, sim_world);
    c.turn_yaw = yaw;
    c.turn_pitch = pitch;
    let m = EeAppCameraMove {
        unit_a: id,
        location_a: no_location(),
        flag_a: true,
        duration,
        unit_b: id.filter(|_| face),
        location_b: no_location(),
        flag_b: face,
        zoom: c.zoom,
        turn_yaw: yaw,
        turn_pitch: pitch,
    };
    move_to(c, h, &m, sim_world);
}

/// Whether `Update` drops a followed unit: dead, off the map, or (outside the free camera) another player's unit the
/// local player cannot see.
fn lost<H: CameraHost + ?Sized>(c: &EeAppCameraFields, h: &mut H, id: SavedUnitId, sim_world: &ee_sim::World) -> bool {
    !usable(h, id, sim_world) || (c.mode != 3 && h.hidden(id, sim_world))
}

/// `Update(elapsed)`: drops followed units that died or went out of sight, refollows, steps the move or the path and
/// builds the view.
pub fn update<H: CameraHost + ?Sized>(
    c: &mut EeAppCameraFields,
    h: &mut H,
    elapsed: f32,
    sim_world: &mut ee_sim::World,
) -> CameraUpdate {
    if h.unit(CameraSlot::Focus, sim_world).is_some_and(|id| lost(c, h, id, sim_world)) {
        clear_unit_a(h, sim_world);
    }
    if h.unit(CameraSlot::Facing, sim_world).is_some_and(|id| lost(c, h, id, sim_world)) {
        clear_unit_b(c, h, sim_world);
    }
    if h.unit(CameraSlot::Focus, sim_world).is_some()
        || h.unit(CameraSlot::Facing, sim_world).is_some()
        || c.target_point.x != NO_X
    {
        let duration = if c.changed { 0.0 } else { 1.0 };
        refollow(c, h, duration, UPDATE_ZOOM, sim_world);
    }
    let switches = h.switches(sim_world);
    if !switches.has_map {
        return CameraUpdate::Same;
    }
    let mut step = CameraStep {
        fraction: c.fraction,
        rate: c.rate,
        wait: c.wait,
        waited: c.waited,
        changed: c.changed,
        locked: c.locked,
    };
    let action = math::step(&mut step, elapsed);
    c.fraction = step.fraction;
    c.waited = step.waited;
    c.changed = step.changed;
    match action {
        CameraAction::Stay => return CameraUpdate::Same,
        CameraAction::NextKey => {
            next_key(c, h, sim_world);
            return CameraUpdate::Same;
        }
        CameraAction::Show => {}
    }
    if !switches.orthographic {
        c.view = build_view(c, h, c.fraction, sim_world);
        return CameraUpdate::View;
    }
    let point = location(c, c.fraction);
    let off = offset(c, c.fraction);
    let view = math::ortho_view(point, off.y);
    c.view = view.view;
    CameraUpdate::Flat(view.size)
}
