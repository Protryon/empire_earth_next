//! The camera's host (game core lane, round 11, lane B; was EECameraControl.cpp's `EECameraHost`, `EECameraUnit`
//! and `AddKey`): ee_game app camera_ffi.rs's callback answered in Rust, each C++ call or member a one-statement
//! case of EECameraControl.cpp's `EECore10OpD7`. The context is the
//! camera; a unit is resolved from its id each call (NULL for none or one that no longer resolves).
//!
//! The camera runs on the UI thread and the physics thread's update (the tour draws it; the app capture profile
//! compares CAMU).
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_render::camera::GameCamera;

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_render::gfx::camera::EeGfxEdgePlanes;

use crate::app::camera::{
    self, CameraHost, EeAppCameraFields, EeAppCameraKey, EeAppCameraMove, EE_APP_CAMERA_ALIVE, EE_APP_CAMERA_CINEMATIC,
    EE_APP_CAMERA_EXISTS, EE_APP_CAMERA_FAR_REAR, EE_APP_CAMERA_FREE, EE_APP_CAMERA_HAS_MAP, EE_APP_CAMERA_NO_UNIT,
    EE_APP_CAMERA_ON_MAP, EE_APP_CAMERA_ORTHOGRAPHIC, EE_APP_CAMERA_UNIT_A, EE_APP_CAMERA_UNIT_B,
};

use super::records::UnitKey;
use super::P;

/// The tile coordinate of a unit off the map.
const OFF_MAP: i32 = -10000;

fn publish(fields: &EeAppCameraFields, targets: &GameCamera) {
    targets.publish(ee_render::camera::CameraSnapshot {
        focus: camera::location(fields, fields.fraction),
        end_focus: fields.end_focus,
        zoom: fields.zoom,
        mode: fields.mode,
    });
}

#[cfg(not(test))]
pub(super) fn initialize(targets: &GameCamera) {
    let rec = EeAppCameraFields::default();
    targets.edit_fields(|fields| *fields = rec);
    publish(&rec, targets);
    targets.take_target_reset();
    targets.set_unit(EE_APP_CAMERA_UNIT_A, EE_APP_CAMERA_NO_UNIT);
    targets.set_unit(EE_APP_CAMERA_UNIT_B, EE_APP_CAMERA_NO_UNIT);
}

mod scenario;

#[cfg(not(test))]
pub(super) struct ScenarioCamera<'a> {
    owner: &'a crate::sim_world::WorldCell,
}

/// The camera is unavailable until its game record has been constructed.
#[cfg(not(test))]
pub(super) fn scenario_controls(owner: &crate::sim_world::WorldCell) -> Option<ScenarioCamera<'_>> {
    owner.camera.snapshot()?;
    Some(ScenarioCamera { owner })
}

#[cfg(not(test))]
impl ScenarioCamera<'_> {
    fn apply(&self, command: scenario::Command<'_>, sim_world: &mut ee_sim::World) {
        scenario_camera(self.owner, command, sim_world);
    }

    pub(super) fn save_camera(&self, manager: ee_sim::ids::ScenarioManagerId, sim_world: &mut ee_sim::World) {
        scenario::Cinematic { manager }.save(|command, sim_world| self.apply(command, sim_world), sim_world);
    }
    pub(super) fn restore_camera(&self, manager: ee_sim::ids::ScenarioManagerId, sim_world: &mut ee_sim::World) {
        scenario::Cinematic { manager }.restore(|command, sim_world| self.apply(command, sim_world), sim_world);
    }
    pub(super) fn clear_dialog_camera(&self, sim_world: &mut ee_sim::World) {
        self.apply(scenario::Command::ClearA, sim_world);
        self.apply(scenario::Command::ClearB, sim_world);
        self.apply(scenario::Command::SetMode(0), sim_world);
    }
    pub(super) fn zoom(&self) -> f32 {
        self.owner.camera.zoom()
    }
    pub(super) fn path_progress(&self) -> (u32, u32) {
        let count = self.owner.camera.edit_keys(|keys| keys.len()) as u32;
        (count, edit_target_fields(&self.owner.camera, |f| f.path_index as u32))
    }
    pub(super) fn reset_path(&self, sim_world: &mut ee_sim::World) {
        self.apply(scenario::Command::ResetPath, sim_world);
    }
    pub(super) fn reset_turn(&self, sim_world: &mut ee_sim::World) {
        self.apply(scenario::Command::TurnReset, sim_world);
    }
    pub(super) fn cinematic_mode(&self, zoom: Option<f32>, sim_world: &mut ee_sim::World) {
        self.apply(scenario::Command::SetMode(3), sim_world);
        if let Some(level) = zoom {
            self.apply(scenario::Command::SetZoom(level), sim_world);
        }
    }
}

/// Apply one scenario command to the live camera.
#[cfg(not(test))]
fn scenario_camera(owner: &crate::sim_world::WorldCell, command: scenario::Command<'_>, sim_world: &mut ee_sim::World) {
    use scenario::Command as Cmd;
    let camera = &owner.camera;
    let mut host = CameraIoHost::new(sim_world, owner, camera);
    match command {
        Cmd::SetOffset(pt) => host.apply(|c, h| camera::set_offset(c, h, *pt, true, sim_world)),
        Cmd::SetLocation(pt) => host.apply(|c, h| camera::set_location(c, h, *pt, true, false, sim_world)),
        Cmd::SetViewTurn(t) => host.apply(|c, h| camera::set_view_turn(c, h, t, true, sim_world)),
        Cmd::SetOffsetTurn(t) => host.apply(|c, h| camera::set_offset_turn(c, h, t, true, sim_world)),
        Cmd::GetMode(out) => *out = edit_target_fields(camera, |f| f.mode),
        Cmd::GetZoom(out) => *out = camera.zoom(),
        Cmd::GetOffset(pt) => *pt = host.edit(|c| camera::offset(c, c.fraction)),
        Cmd::GetLocation(pt) => *pt = host.edit(|c| camera::location(c, c.fraction)),
        Cmd::GetViewTurn(t) => *t = host.edit(|c| camera::view_turn(c, c.fraction)),
        Cmd::GetOffsetTurn(t) => *t = host.edit(|c| camera::offset_turn(c, c.fraction)),
        Cmd::ResetPath => host.apply(camera::reset_path),
        Cmd::ClearA => camera::clear_unit_a(&mut host, sim_world),
        Cmd::ClearB => host.apply(|c, h| camera::clear_unit_b(c, h, sim_world)),
        Cmd::TurnReset => host.edit(|f| f.turn_yaw = 0.),
        Cmd::SetMode(mode) => host.set_mode(mode, sim_world),
        Cmd::SetChanged => host.edit(camera::set_changed),
        Cmd::Update => super::camera_host::update(owner, &owner.shared(), 0., sim_world),
        Cmd::SetZoom(level) => host.apply(|c, h| camera::set_zoom(c, h, level, sim_world)),
    }
}

fn sync_target_fields(targets: &GameCamera, f: &mut EeAppCameraFields) {
    if targets.take_target_reset() {
        camera::reset_target(f);
    }
}

fn edit_target_fields<R>(targets: &GameCamera, body: impl FnOnce(&mut EeAppCameraFields) -> R) -> R {
    targets.edit_fields(|f| {
        sync_target_fields(targets, f);
        body(f)
    })
}

/// Field-only operations consume pending resets but do not republish the
/// camera. Keep the record borrow scoped and free of host callbacks.
fn edit_fields<R>(owner: &crate::sim_world::WorldCell, body: impl FnOnce(&mut EeAppCameraFields) -> R) -> R {
    edit_target_fields(&owner.camera, body)
}

/// Resolve a followed unit using the same live-unit policy as the camera.
pub(crate) fn unit(
    _owner: &crate::sim_world::WorldCell,
    targets: &GameCamera,
    slot: u32,
    sim_world: &ee_sim::World,
) -> P {
    let id = targets.unit(slot);
    if id == EE_APP_CAMERA_NO_UNIT {
        return 0;
    }
    {
        let w = sim_world;
        ee_sim::ids::UnitHandle::opt_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, id))
    }
}

// ---- the world's camera by path (were the hosts' `gWorld.mCameraControl.X()` cases)

/// `StartPath`.
pub fn start_path(sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    CameraIoHost::new(sim_world, owner, &owner.camera).apply(|c, h| camera::start_path(c, h, sim_world));
}

/// `MoveTo`.
pub fn move_to(m: &EeAppCameraMove, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    CameraIoHost::new(sim_world, owner, &owner.camera).apply(|c, h| camera::move_to(c, h, m, sim_world));
}

/// `SetViewTurn`.
pub fn set_view_turn(
    t: &GeTransformation,
    immediate: bool,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    CameraIoHost::new(sim_world, owner, &owner.camera)
        .apply(|c, h| camera::set_view_turn(c, h, t, immediate, sim_world));
}

/// `SetOffsetTurn`.
pub fn set_offset_turn(
    t: &GeTransformation,
    immediate: bool,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    CameraIoHost::new(sim_world, owner, &owner.camera)
        .apply(|c, h| camera::set_offset_turn(c, h, t, immediate, sim_world));
}

/// The offset turn that looks at this unit, or the no-unit target.
#[cfg(not(test))]
pub(super) fn unit_turn(
    unit: usize,
    sim_world: &ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) -> GeTransformation {
    let id = if unit == 0 {
        EE_APP_CAMERA_NO_UNIT
    } else {
        crate::rts::units::unit_handle_id(&super::records::with_unit(unit, |rec| rec.rts, sim_world))
    };
    CameraIoHost::new(sim_world, owner, &owner.camera).apply(|c, h| camera::unit_turn(c, h, id, sim_world))
}

/// `SetChanged`.
pub fn set_changed(owner: &crate::sim_world::WorldCell) {
    edit_fields(owner, camera::set_changed);
}

/// `SetZoom` (`ResetZoom` is `set_zoom(1.0)`).
pub fn set_zoom(zoom: f32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    CameraIoHost::new(sim_world, owner, &owner.camera).apply(|c, h| camera::set_zoom(c, h, zoom, sim_world));
}

/// `SetMode`.
pub fn set_mode(mode: i32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    CameraIoHost::new(sim_world, owner, &owner.camera).apply(|c, h| camera::set_mode(c, h, mode, sim_world));
}

/// `GetLocation(fraction, out)`.
pub fn location(owner: &crate::sim_world::WorldCell) -> Ge3DPoint {
    edit_fields(owner, |f| camera::location(f, f.fraction))
}

/// `SetLocation`.
pub fn set_location(
    location: &Ge3DPoint,
    immediate: bool,
    follow_terrain: bool,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    CameraIoHost::new(sim_world, owner, &owner.camera)
        .apply(|c, h| camera::set_location(c, h, *location, immediate, follow_terrain, sim_world));
}

/// `EECameraID`: a unit's handle id, or none.
fn unit_id(_owner: &crate::sim_world::WorldCell, unit: P, sim_world: &ee_sim::World) -> u32 {
    if unit != 0 {
        crate::gamecpp::records::with_unit_in(unit, |u| u.rts.mUnitID as u32, sim_world)
    } else {
        EE_APP_CAMERA_NO_UNIT
    }
}

/// `Follow(unit, flag, duration, turn yaw, turn pitch)` (an EEUnit, or none).
pub fn follow(
    unit: P,
    flag: bool,
    duration: f32,
    yaw: f32,
    pitch: f32,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    let owner = world_cell;
    let id = unit_id(owner, unit, sim_world);
    CameraIoHost::new(sim_world, owner, &owner.camera)
        .apply(|c, h| camera::follow(c, h, id, flag, duration, yaw, pitch, sim_world));
}

/// Replace paired targets as one follow operation. Clearing A can
/// release a unit, so resolve B again afterwards before clearing it.
pub(crate) fn swap_unit(
    owner: &crate::sim_world::WorldCell,
    targets: &GameCamera,
    old: P,
    new: P,
    sim_world: &mut ee_sim::World,
) {
    let mut host = CameraIoHost::new(sim_world, owner, targets);
    let (a, b) = {
        let w = &*sim_world;
        let resolve = |slot| {
            ee_sim::ids::UnitHandle::opt_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, targets.unit(slot)))
        };
        (resolve(EE_APP_CAMERA_UNIT_A), resolve(EE_APP_CAMERA_UNIT_B))
    };
    if b == old && a == old {
        let id = if new == 0 {
            EE_APP_CAMERA_NO_UNIT
        } else {
            {
                let w = &*sim_world;
                w.units().get_by_handle(new as u64).expect("replacement unit").rts.mUnitID
            }
        };
        host.apply(|c, h| {
            let (face, yaw, pitch) = (c.follows_unit_b, c.turn_yaw, c.turn_pitch);
            camera::follow(c, h, id, face, 1., yaw, pitch, sim_world)
        });
    } else {
        if a == old {
            camera::clear_unit_a(&mut host, sim_world);
        }
        if unit(owner, targets, EE_APP_CAMERA_UNIT_B, sim_world) == old {
            host.apply(|c, h| camera::clear_unit_b(c, h, sim_world));
        }
    }
}

// ---- the screens' camera calls (were EEScreens.cpp's, EEUIFMainGame.cpp's and EEUserInterface.cpp's shims)

/// `SetChanged`.
pub fn ee_screenscpp_camera_set_changed(owner: &crate::sim_world::WorldCell) {
    set_changed(owner);
}

/// `SetLocation((x, y, z), flag1, flag2)`.
pub fn ee_screenscpp_camera_set_location(
    x: f32,
    y: f32,
    z: f32,
    immediate: bool,
    follow_terrain: bool,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    set_location(&Ge3DPoint::new(x, y, z), immediate, follow_terrain, sim_world, owner);
}

/// `Follow(unit, follow, 1, 0, 0)`.
pub fn ee_screenscpp_camera_follow(
    unit: Option<ee_sim::ids::UnitHandle>,
    flag: bool,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) {
    follow(ee_sim::ids::UnitHandle::opt_raw(unit), flag, 1.0, 0.0, 0.0, sim_world, world_cell);
}

/// A unit's state bits (`EE_APP_CAMERA_EXISTS`, `_ALIVE`, `_ON_MAP`): 0 for none.
pub fn unit_state(exists: bool, hit_points: i32, tile_x: i32, tile_y: i32) -> u32 {
    if !exists {
        return 0;
    }
    EE_APP_CAMERA_EXISTS
        | if hit_points > 0 { EE_APP_CAMERA_ALIVE } else { 0 }
        | if tile_x != OFF_MAP && tile_y != OFF_MAP { EE_APP_CAMERA_ON_MAP } else { 0 }
}

/// The world's switches as the camera's flag bits.
pub fn switches(free: bool, far_rear: bool, cinematic: bool, orthographic: bool, has_map: bool) -> u32 {
    [
        (free, EE_APP_CAMERA_FREE),
        (far_rear, EE_APP_CAMERA_FAR_REAR),
        (cinematic, EE_APP_CAMERA_CINEMATIC),
        (orthographic, EE_APP_CAMERA_ORTHOGRAPHIC),
        (has_map, EE_APP_CAMERA_HAS_MAP),
    ]
    .iter()
    .fold(0, |bits, &(on, bit)| if on { bits | bit } else { bits })
}

/// Direct Rust [`CameraHost`] implementation for the world's `EECameraControl`.
pub(crate) struct CameraIoHost<'a> {
    map: P,
    owner: &'a dyn ee_sim::world::game_hooks::GameWorld,
    targets: &'a GameCamera,
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    refs: Option<&'a dyn Fn(bool, u32, usize, &mut ee_sim::World)>,
}

impl<'a> CameraIoHost<'a> {
    pub(crate) fn new(
        sim_world: &ee_sim::World,
        owner: &'a dyn ee_sim::world::game_hooks::GameWorld,
        targets: &'a GameCamera,
    ) -> Self {
        Self {
            map: sim_world.rts_record.mMap as P,
            owner,
            targets,
            #[cfg(test)]
            refs: None,
        }
    }

    fn resolve_live(&self, id: u32, sim_world: &ee_sim::World) -> usize {
        if id == EE_APP_CAMERA_NO_UNIT {
            return 0;
        }
        ee_sim::ids::UnitHandle::opt_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id))
    }

    fn read_active<R>(
        &self,
        id: u32,
        read: impl FnOnce(&ee_sim::World, &ee_sim::world::unit::Unit) -> Option<R>,
        sim_world: &ee_sim::World,
    ) -> Option<R> {
        if id == EE_APP_CAMERA_NO_UNIT {
            return None;
        }
        (|world: &ee_sim::World| {
            let unit = ee_sim::units::ffi::resolve_unit_in(world, id)?;
            read(world, unit)
        })(sim_world)
    }
}

impl CameraIoHost<'_> {
    #[cfg(not(test))]
    pub(crate) fn revolve(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World) {
        self.apply(|c, h| camera::revolve(c, h, yaw, pitch, sim_world));
    }

    #[cfg(not(test))]
    pub(crate) fn rotate(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World) {
        self.apply(|c, h| camera::rotate(c, h, yaw, pitch, sim_world));
    }

    #[cfg(not(test))]
    pub(crate) fn scroll(&mut self, dx: f32, dy: f32, sim_world: &mut ee_sim::World) {
        self.apply(|c, h| camera::scroll(c, h, dx, dy, sim_world));
    }

    /// The camera-object action targets the same unit in both slots, with
    /// no follow transition and no explicit location.
    #[cfg(not(test))]
    pub(crate) fn focus_unit(&mut self, unit: P, sim_world: &mut ee_sim::World) {
        let id = if unit == 0 {
            EE_APP_CAMERA_NO_UNIT
        } else {
            crate::rts::units::unit_handle_id(&super::records::with_unit(unit, |rec| rec.rts, sim_world))
        };
        let off = Ge3DPoint::new(-10000., 0., 0.);
        let target = EeAppCameraMove {
            unit_a: id,
            location_a: off,
            flag_a: false,
            duration: 0.,
            unit_b: id,
            location_b: off,
            flag_b: false,
            zoom: 0.,
            turn_yaw: 0.,
            turn_pitch: 0.,
        };
        self.apply(|c, h| camera::move_to(c, h, &target, sim_world));
    }

    #[cfg(not(test))]
    pub(crate) fn set_mode(&mut self, mode: i32, sim_world: &mut ee_sim::World) {
        self.apply(|c, h| camera::set_mode(c, h, mode, sim_world));
    }

    pub(crate) fn set_zoom(&mut self, zoom: f32, sim_world: &mut ee_sim::World) {
        self.apply(|c, h| camera::set_zoom(c, h, zoom, sim_world));
    }

    pub(crate) fn set_changed(&self) {
        self.edit(camera::set_changed);
    }

    pub(super) fn location(&self) -> Ge3DPoint {
        self.edit(|f| camera::location(f, f.fraction))
    }

    pub(crate) fn set_location(
        &mut self,
        location: Ge3DPoint,
        immediate: bool,
        follow_terrain: bool,
        sim_world: &mut ee_sim::World,
    ) {
        self.apply(|c, h| camera::set_location(c, h, location, immediate, follow_terrain, sim_world));
    }

    /// Whether a press on the map lets go of the unit that the camera follows: a mod may keep it.
    fn follow_ends(&mut self, sim_world: &ee_sim::World) -> bool {
        use crate::mods::presentation;
        use ee_data::mod_events::{ScriptValue, ViewEvent};
        if !presentation::hears(ViewEvent::CameraFollowEnds) {
            return true;
        }
        match self.unit(EE_APP_CAMERA_UNIT_A, sim_world) {
            EE_APP_CAMERA_NO_UNIT => true,
            id => {
                let unit = [ScriptValue::Whole(id.into())];
                presentation::ask_yes(sim_world, ViewEvent::CameraFollowEnds, &unit, true)
            }
        }
    }

    /// Hack mode releases both targets before the map point is inspected.
    pub(crate) fn clear_targets(&mut self, sim_world: &mut ee_sim::World) {
        if !self.follow_ends(sim_world) {
            return;
        }
        camera::clear_unit_a(self, sim_world);
        self.apply(|c, h| camera::clear_unit_b(c, h, sim_world));
    }

    /// Camera mode starts the original one-second transition to no unit.
    pub(crate) fn stop_following(&mut self, sim_world: &mut ee_sim::World) {
        if !self.follow_ends(sim_world) {
            return;
        }
        self.apply(|c, h| camera::follow(c, h, EE_APP_CAMERA_NO_UNIT, false, 1., 0., 0., sim_world));
    }

    pub(super) fn reset_for_start(&mut self, sim_world: &mut ee_sim::World) {
        self.apply(|c, h| camera::clear_unit_b(c, h, sim_world));
        camera::clear_unit_a(self, sim_world);
        self.apply(camera::reset_path);
        self.set_zoom(1., sim_world);
    }

    #[cfg(test)]
    fn sync_target(&self, f: &mut EeAppCameraFields) {
        sync_target_fields(self.targets, f);
    }
    fn edit<R>(&self, body: impl FnOnce(&mut EeAppCameraFields) -> R) -> R {
        edit_target_fields(self.targets, body)
    }
    pub(super) fn snapshot(&self) -> EeAppCameraFields {
        self.edit(|c| *c)
    }
    /// Copy in and out so callbacks can re-enter with no live record borrow.
    pub(super) fn apply<R>(&mut self, body: impl FnOnce(&mut EeAppCameraFields, &mut Self) -> R) -> R {
        let mut c = self.snapshot();
        let result = body(&mut c, self);
        self.targets.edit_fields(|fields| *fields = c);
        publish(&c, self.targets);
        result
    }
}

impl CameraHost for CameraIoHost<'_> {
    fn shown_pitch(&mut self, zoom: f32, mode: i32, pitch: f32, sim_world: &ee_sim::World) -> f32 {
        crate::mods::presentation::pitch(sim_world, zoom, mode, pitch)
    }
    fn view_distance(&mut self) -> f32 {
        crate::mods::active().camera.view_distance.unwrap_or(ee_render::gfx::camera::REAR_NORMAL)
    }
    fn unit(&mut self, slot: u32, sim_world: &ee_sim::World) -> u32 {
        let id = self.targets.unit(slot);
        if self.resolve_live(id, sim_world) != 0 {
            id
        } else {
            EE_APP_CAMERA_NO_UNIT
        }
    }
    fn set_unit(&mut self, slot: u32, id: u32) {
        self.targets.set_unit(slot, id);
    }
    fn reference(&mut self, id: u32, sim_world: &mut ee_sim::World) {
        let unit = self.resolve_live(id, sim_world);
        #[cfg(test)]
        if let Some(refs) = self.refs {
            refs(true, id, unit, sim_world);
            return;
        }
        crate::gamecpp::unit_reference(self.owner, unit, sim_world);
    }
    fn dereference(&mut self, id: u32, sim_world: &mut ee_sim::World) {
        let unit = self.resolve_live(id, sim_world);
        #[cfg(test)]
        if let Some(refs) = self.refs {
            refs(false, id, unit, sim_world);
            return;
        }
        crate::gamecpp::unit_dereference(self.owner, unit, sim_world);
    }
    fn unit_state(&mut self, id: u32, sim_world: &ee_sim::World) -> u32 {
        self.read_active(id, |_, u| Some(unit_state(true, u.unit.mHitPoints, u.rts.mTileX, u.rts.mTileY)), sim_world)
            .unwrap_or(0)
    }
    fn container(&mut self, id: u32, sim_world: &ee_sim::World) -> u32 {
        self.read_active(
            id,
            |world, unit| {
                let complex = world.units().get(unit.unit.mComplexUnit?)?;
                Some(world.units().get(complex.complex.mContainer?)?.rts.mUnitID)
            },
            sim_world,
        )
        .unwrap_or(id)
    }
    fn unit_point(&mut self, id: u32, sim_world: &ee_sim::World) -> Ge3DPoint {
        super::camera_host::unit_point_in(self.owner, UnitKey::Active(id), sim_world)
    }
    fn unit_location(&mut self, id: u32, sim_world: &ee_sim::World) -> Option<GeTransformation> {
        self.read_active(
            id,
            |world, unit| {
                let complex = world.units().get(unit.unit.mComplexUnit?)?;
                let class = world.class(unit.unit.mUnitClass?)?;
                (!class.fields.mFacesCamera).then_some(complex.physical_model.location)
            },
            sim_world,
        )
    }
    fn follow_rate(&mut self, id: u32, sim_world: &ee_sim::World) -> Option<f32> {
        let velocity = self.read_active(
            id,
            |world, unit| Some(world.units().get(unit.unit.mComplexUnit?)?.complex.mVelocity),
            sim_world,
        )?;
        (!sim_world.world_record.mInCinematic).then_some(velocity * sim_world.rts_record.mGameSpeed)
    }
    fn hidden(&mut self, id: u32, sim_world: &ee_sim::World) -> bool {
        let Some((unit, owner)) = self.read_active(
            id,
            |world, unit| Some((unit.as_handle(), unit.rts.mPlayer.map_or(0, |pid| world.player_handle(pid)))),
            sim_world,
        ) else {
            return false;
        };
        let current = super::records::PublishedWorld::from_world(sim_world).current() as u64;
        current != 0
            && owner != current
            && !ee_sim::combat::cg_query::is_seen_by_for(
                self.owner,
                ee_sim::ids::UnitHandle::from_u64(unit),
                ee_sim::ids::PlayerHandle::from_u64(current),
                true,
                sim_world,
            )
    }
    fn key_count(&mut self) -> usize {
        self.targets.edit_keys(|keys| keys.len())
    }
    fn key(&mut self, index: usize) -> EeAppCameraKey {
        self.targets.edit_keys(|keys| keys.get(index).copied()).unwrap_or_default()
    }
    fn clear_keys(&mut self) {
        self.targets.edit_keys(Vec::clear);
    }
    fn flags(&mut self, sim_world: &ee_sim::World) -> u32 {
        switches(
            self.targets.free(),
            super::records::with_settings(|s| s.mB5C6), // gFarRearClipping
            sim_world.world_record.mInCinematic,
            super::orthographic(),
            self.map != 0,
        )
    }
    fn world_transformation(&mut self, sim_world: &ee_sim::World) -> GeTransformation {
        sim_world.rts_record.mTransformation
    }
    fn world_camera_yaw(&mut self, sim_world: &ee_sim::World) -> f32 {
        sim_world.rts_record.mCameraYaw
    }
    fn valid_tile(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
        mesh_valid(self.map, x, y, true, sim_world)
    }
    fn valid_point(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
        mesh_valid(self.map, x, y, false, sim_world)
    }
    fn mesh_z(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> f32 {
        crate::rts::map::read_terrain(self.map, |t| t.mesh_z(x, y), sim_world)
    }
    fn edge_planes(&mut self, sim_world: &ee_sim::World) -> EeGfxEdgePlanes {
        // the world's terrain's four edge planes (GetFrontPlane .. GetRightPlane)
        let [front, back, left, right] = crate::rts::map::read_terrain(self.map, |t| *t.planes(), sim_world);
        EeGfxEdgePlanes { front, back, left, right }
    }
    fn screen_line(&mut self, x: f32, y: f32) -> Ge3DLine {
        super::map::screen_line(ee_base::math::types::Ge2DPoint { x, y })
    }
    fn location_on_line(&mut self, line: &Ge3DLine, sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
        let (tile, point) = super::map_more::location_on_line(self.map as usize, line, true, sim_world);
        point.filter(|_| tile != 0)
    }
    fn viewport(&mut self) -> (f32, f32, f32) {
        let x = super::rast::game_viewport().x_center;
        let y = super::rast::game_viewport().y_center;
        let z = super::rast::game_viewport().half_height;
        (x, y, z)
    }
    fn viewport_camera(&mut self) -> Ge3DPoint {
        let camera = super::rast::game_viewport().camera.m;
        Ge3DPoint::new(camera[0][3], camera[1][3], camera[2][3])
    }
    fn front_clipping(&mut self) -> f32 {
        super::rast::game_viewport().front_clipping_distance
    }
    fn set_clipping(&mut self, front: f32, rear: f32) {
        let viewport = super::rast::update_game_viewport(|viewport| {
            viewport.set_front_clipping_distance(front);
            viewport.set_rear_clipping_distance(rear);
            *viewport
        });
        self.targets.set_projection(viewport, super::orthographic());
    }
}

/// Append to the path unless the running camera has locked it.
#[cfg(not(test))]
pub(super) fn add_key(owner: &crate::sim_world::WorldCell, key: EeAppCameraKey) {
    if !edit_fields(owner, |f| f.locked) {
        owner.camera.edit_keys(|keys| keys.push(key));
    }
}

/// `gWorld.GetMap()->mTerrainMesh->GetIsValidTile` (`tile`) or `GetIsValidPoint` at the floored coordinates.
pub(crate) fn mesh_valid(map: P, x: f32, y: f32, tile: bool, sim_world: &ee_sim::World) -> bool {
    let (tx, ty) = (ee_base::math::um::floor_unsigned(x) as u32, ee_base::math::um::floor_unsigned(y) as u32);
    crate::rts::map::read_terrain(
        map,
        |terrain| {
            if tile {
                terrain.is_valid_tile(tx, ty)
            } else {
                terrain.is_valid_point(tx, ty)
            }
        },
        sim_world,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_units_state_bits() {
        assert_eq!(unit_state(false, 10, 0, 0), 0);
        assert_eq!(unit_state(true, 10, 3, 4), EE_APP_CAMERA_EXISTS | EE_APP_CAMERA_ALIVE | EE_APP_CAMERA_ON_MAP);
        assert_eq!(unit_state(true, 0, OFF_MAP, 4), EE_APP_CAMERA_EXISTS);
        assert_eq!(unit_state(true, 1, 4, OFF_MAP), EE_APP_CAMERA_EXISTS | EE_APP_CAMERA_ALIVE);
    }

    #[test]
    fn the_switches_bits() {
        assert_eq!(switches(false, false, false, false, false), 0);
        assert_eq!(
            switches(true, false, true, false, true),
            EE_APP_CAMERA_FREE | EE_APP_CAMERA_CINEMATIC | EE_APP_CAMERA_HAS_MAP
        );
        assert_eq!(switches(false, true, false, true, false), EE_APP_CAMERA_FAR_REAR | EE_APP_CAMERA_ORTHOGRAPHIC);
    }
}

#[cfg(test)]
mod reading_tests {
    use super::*;

    struct TestOwner(parking_lot::ReentrantMutex<ee_sim::world::game_hooks::WorldAccess>);

    impl TestOwner {
        fn new(world: ee_sim::World) -> Self {
            Self(parking_lot::ReentrantMutex::new(ee_sim::world::game_hooks::WorldAccess::new(world)))
        }
        fn shared(&self) -> std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
            self.0.lock().shared()
        }
        fn camera<'a>(&'a self, targets: &'a GameCamera) -> CameraIoHost<'a> {
            self.0.lock().inspect(|world| CameraIoHost::new(world, self, targets))
        }
    }

    impl ee_sim::world::game_hooks::GameWorld for TestOwner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&ee_sim::World)) {
            self.0.lock().inspect(f);
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut ee_sim::World)) {
            self.0.lock().update(f);
        }
    }

    #[test]
    fn release_resets_only_the_owning_camera_once() {
        let world_a = TestOwner::new(ee_sim::World::new());
        let world_b = TestOwner::new(ee_sim::World::new());
        let targets = GameCamera::default();
        let other = GameCamera::default();
        let mut first = world_a.camera(&targets);
        let second = world_b.camera(&other);
        first.set_unit(EE_APP_CAMERA_UNIT_B, 73);
        targets.release(EE_APP_CAMERA_UNIT_B, |id| assert_eq!(id, 73));
        let mut fields =
            EeAppCameraFields { follows_unit_b: true, target_point: Ge3DPoint::new(9., 8., 7.), ..Default::default() };
        second.sync_target(&mut fields);
        assert!(fields.follows_unit_b);
        assert_eq!(fields.target_point.x, 9.);
        first.sync_target(&mut fields);
        assert!(!fields.follows_unit_b);
        assert_eq!(fields.target_point, Ge3DPoint::new(-10000., 8., 7.));
        fields.follows_unit_b = true;
        first.sync_target(&mut fields);
        assert!(fields.follows_unit_b);
    }

    #[test]
    fn independent_owners_resolve_matching_unit_ids_and_release_references_once_on_reentry() {
        use std::cell::RefCell;
        use std::collections::BTreeMap;

        fn build_world(serial: u32, specs: &[(u32, i32, (i32, i32), f32)]) -> (TestOwner, Vec<usize>) {
            let mut world = ee_sim::World::new();
            // Two worlds number their records alike: the second one leaves out the first serials.
            world.skip_handles(serial);
            let (player, handles) = {
                let w = &mut world;
                let tree = {
                    let tech = w.tech_mut();
                    let tree = tech.new_tree();
                    let epoch = tech.prepare_epoch(tree, 0);
                    let citizen = tech.prepare_node(epoch);
                    tech.node_data_mut(citizen).unwrap().fields.mID =
                        ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
                    tech.index_database_node(epoch, 0, citizen);
                    tree
                };
                let mut pl = Box::new(ee_sim::world::Player::new());
                pl.rts.mPlayerID = 1;
                pl.objects.mTechnologies = Some(tree);
                pl.lists = Some(Box::default());
                let player = w.register_unplaced_player(pl);
                let class_id = ee_sim::ids::ClassId::new(1);
                let mut cls = ee_sim::world::UnitClass::new();
                cls.fields.mFacesCamera = false;
                w.unit_classes_mut().insert(class_id, cls);
                let mut stats = ee_sim::world::UnitClassUpgrade::new(None);
                stats.fields.mCameraFocus = 0.5;
                let stats_handle = w.register_upgrade(stats);
                let mut out = Vec::new();
                for &(id, hp, (tx, ty), pos_x) in specs {
                    let mut unit = Box::new(ee_sim::world::Unit::new(true));
                    unit.rts.mUnitID = id;
                    unit.rts.mTileX = tx;
                    unit.rts.mTileY = ty;
                    unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                    unit.unit.mHitPoints = hp;
                    unit.unit.mUnitClass = Some(class_id);
                    unit.unit.mStats = Some(stats_handle);
                    unit.physical_model.scale = 1.0;
                    unit.physical_model.location.m[0][3] = pos_x;
                    unit.physical_model.built = Some(ee_sim::world::unit::BuiltModel {
                        volumes: ee_sim::world::unit::ModelVolumes {
                            center: Ge3DPoint::new(0.0, 0.0, 0.0),
                            radius: 1.0,
                            bbox: ee_base::math::types::GeBoundingBox { height: 4.0, ..Default::default() },
                        },
                        mesh: Default::default(),
                    });
                    let (uid, handle) = w.units_mut().insert(unit, false);
                    w.units_mut().get_mut(uid).unwrap().unit.mComplexUnit = Some(uid);
                    w.player_by_handle_mut(player)
                        .unwrap()
                        .lists
                        .as_mut()
                        .unwrap()
                        .pending
                        .push(ee_sim::ids::UnitHandle::from_u64(handle).unwrap());
                    out.push(handle as usize);
                }
                (player, out)
            };
            let owner = TestOwner::new(world);
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|world| ee_sim::units::player_units::add_pending_units(&owner, player, true, false, world));
            (owner, handles)
        }

        let shared_id = 0x0100_0007;
        let next_id = 0x0100_0008;
        let (first_world, first_handles) =
            build_world(0, &[(shared_id, 50, (3, 4), 12.0), (next_id, 25, (6, 7), 34.0)]);
        let (second_world, second_handles) = build_world(9, &[(shared_id, 0, (OFF_MAP, 4), 99.0)]);
        let first_shared = first_world.shared();
        let second_shared = second_world.shared();

        let first_camera = GameCamera::new(first_shared.camera.clone());
        let second_camera = GameCamera::new(second_shared.camera.clone());
        let mut first_host = first_world.camera(&first_camera);
        let mut second_host = second_world.camera(&second_camera);

        // Identical unit IDs resolve independently in each owner.
        assert_eq!(
            (&first_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| first_host.unit_state(shared_id, sim_world)),
            EE_APP_CAMERA_EXISTS | EE_APP_CAMERA_ALIVE | EE_APP_CAMERA_ON_MAP
        );
        assert_eq!(
            (&second_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| second_host.unit_state(shared_id, sim_world)),
            EE_APP_CAMERA_EXISTS
        );
        assert_eq!(
            (&first_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| first_host.unit_point(shared_id, sim_world)),
            Ge3DPoint::new(12.0, 0.0, 2.0)
        );
        assert_eq!(
            (&second_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| second_host.unit_point(shared_id, sim_world)),
            Ge3DPoint::new(99.0, 0.0, 2.0)
        );
        assert_eq!(
            (&second_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| second_host.unit_state(next_id, sim_world)),
            0
        );

        let counts: RefCell<BTreeMap<(u32, usize), i32>> = RefCell::new(BTreeMap::new());
        let switched = std::cell::Cell::new(false);
        let first_owner: &dyn ee_sim::world::game_hooks::GameWorld = &first_world;
        let callback = |is_ref: bool, id: u32, handle: usize, sim_world: &mut ee_sim::World| {
            // Verify the callback sees the same live generation.
            assert_ne!(handle, 0);
            let verified =
                ee_sim::ids::UnitHandle::opt_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id));
            assert_eq!(verified, handle);
            *counts.borrow_mut().entry((id, handle)).or_default() += if is_ref { 1 } else { -1 };
            if !is_ref && id == shared_id && !switched.replace(true) {
                let mut nested_host = CameraIoHost { map: 0, owner: first_owner, targets: &first_camera, refs: None };
                // Re-entering clear_unit_a during dereference must not release shared_id twice.
                assert_eq!(nested_host.unit(EE_APP_CAMERA_UNIT_A, sim_world), EE_APP_CAMERA_NO_UNIT);
                camera::clear_unit_a(&mut nested_host, sim_world);
            }
        };
        let mut first_host = CameraIoHost { map: 0, owner: first_owner, targets: &first_camera, refs: Some(&callback) };

        second_host.set_unit(EE_APP_CAMERA_UNIT_A, shared_id);
        assert_eq!(
            (&second_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| second_host.unit(EE_APP_CAMERA_UNIT_A, sim_world)),
            shared_id
        );

        let mut fields = EeAppCameraFields::default();
        first_owner.update(|sim_world| {
            camera::follow(&mut fields, &mut first_host, shared_id, true, 1.0, 0.0, 0.0, sim_world)
        });
        assert_eq!(counts.borrow().get(&(shared_id, first_handles[0])).copied(), Some(2));
        assert!(!counts.borrow().contains_key(&(shared_id, second_handles[0])));

        // Switch target in first_world; reentrant clear inside dereference releases shared_id once per slot
        // and leaves second_world's camera slot untouched.
        first_owner
            .update(|sim_world| camera::follow(&mut fields, &mut first_host, next_id, false, 1.0, 0.0, 0.0, sim_world));
        assert!(switched.get());
        assert_eq!(
            (&first_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| first_host.unit(EE_APP_CAMERA_UNIT_A, sim_world)),
            next_id
        );
        assert_eq!(
            (&first_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| first_host.unit(EE_APP_CAMERA_UNIT_B, sim_world)),
            EE_APP_CAMERA_NO_UNIT
        );
        assert_eq!(
            (&second_world as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| second_host.unit(EE_APP_CAMERA_UNIT_A, sim_world)),
            shared_id
        );
        assert_eq!(counts.borrow().get(&(shared_id, first_handles[0])).copied(), Some(0));
        assert_eq!(counts.borrow().get(&(next_id, first_handles[1])).copied(), Some(1));

        first_owner.update(|sim_world| camera::clear_unit_a(&mut first_host, sim_world));
        assert_eq!(counts.borrow().get(&(next_id, first_handles[1])).copied(), Some(0));
    }

    #[test]
    fn camera_readings_change_only_after_publication() {
        let other = GameCamera::default();
        let targets = GameCamera::default();
        assert_eq!(targets.zoom(), 0.0);
        assert!(targets.snapshot().is_none());
        let mut camera = EeAppCameraFields::default();
        publish(&camera, &targets);
        let before = (camera.zoom, camera.mode);
        camera.zoom = 0.8125;
        camera.mode = 3;
        camera.start_focus = Ge3DPoint { x: 2., y: 4., z: 6. };
        camera.end_focus = Ge3DPoint { x: 6., y: 8., z: 10. };
        camera.fraction = 0.25;
        let old = targets.snapshot().unwrap();
        assert_eq!((old.zoom, old.mode), before);
        assert_eq!((targets.zoom(), targets.snapshot().unwrap().mode), before);
        publish(&camera, &targets);
        assert_eq!(targets.zoom(), 0.8125);
        assert_eq!(targets.snapshot().unwrap().mode, 3);
        targets.edit_keys(|keys| keys.push(EeAppCameraKey::default()));
        assert!(other.edit_keys(|keys| keys.is_empty()));
        assert!(other.snapshot().is_none());
        assert_eq!(other.zoom(), 0.0);
        let updated = targets.snapshot().unwrap();
        assert_eq!((updated.zoom, updated.mode), (0.8125, 3));
        assert_eq!((updated.focus.x, updated.focus.y, updated.focus.z), (3., 5., 7.));
        assert_eq!((updated.end_focus.x, updated.end_focus.y), (6., 8.));
    }
}
