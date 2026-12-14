//! Complex-unit research, turret sizing, ground placement and facing.
//! Placement keeps its geometry local across callbacks. Preserve the original
//! single-precision operation order for yaw, height and tile calculations.

use crate::app::capture_record::Record;
use crate::terrain::ground::SlopeAxis;
use crate::units::cu_body::CuHost;
use crate::units::cu_records::{Change, ClassField, Field, Query};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor, um_arctan2};

/// "TQRS", as `EECaptureTag` builds it (the first letter in the low byte)
pub const TQRS: u32 = u32::from_le_bytes(*b"TQRS");

/// Research, model and terrain operations used by complex units.
pub trait CuMoreHost: CuHost {
    fn effect_top(&mut self, unit: u64, current_frame: bool) -> f32;
    fn location_transform(&mut self, unit: u64) -> GeTransformation;
    fn ground_point(&mut self, unit: u64, point: [f32; 3]) -> [f32; 3];
    fn terrain_tilt(&mut self, transform: &GeTransformation, axis: SlopeAxis) -> f32;
    fn top_point_of(&mut self, target: u64) -> Option<[f32; 3]>;
    fn project_target(&mut self, target: u64, point: [f32; 3]) -> [f32; 3];
    fn target_position(&mut self, target: u64) -> [f32; 3];
    fn face(&mut self, unit: u64, mut transform: GeTransformation, yaw: f32) {
        transform.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        self.set_unit_transformation(unit, unit, &transform.m);
    }
    fn queue_uncaptured(&mut self, unit: u64, technology: i32, front: bool);
    /// `EESimCaptureRecord::Active()`
    fn capture_active(&mut self) -> bool;
    /// a record's commit
    fn commit(&mut self, r: &Record);
}

/// `QueueResearch(technology, front)`: the queue's body; a capture records TQRS (the player, unit, class type,
/// technology, front flag and the queue's size before and after).
pub fn queue_research<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, technology: i32, front: bool) {
    if !h.capture_active() {
        h.queue_uncaptured(unit, technology, front);
        return;
    }
    let mut r = Record::new(TQRS);
    r.i32(h.read_record(unit, Query::PlayerId) as i32);
    r.i32(h.read_record(unit, Query::UnitId) as i32);
    r.i32(h.read_record(unit, Query::Class(ClassField::UnitType)) as i32);
    r.i32(technology);
    r.u32(u32::from(front));
    r.u32(h.read_record(unit, Query::QueueSize) as u32);
    h.queue_uncaptured(unit, technology, front);
    r.u32(h.read_record(unit, Query::QueueSize) as u32);
    h.commit(&r);
}

/// `ResizeTurretAngles(count)`: a new array of `count` zeros (none for 0).
pub fn resize_turret_angles<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, count: u32) {
    h.write_record(unit, Change::Field(Field::ClearTurrets));
    if count == 0 {
        h.write_record(unit, Change::Field(Field::ClearTurrets));
    } else {
        h.write_record(unit, Change::Field(Field::NewTurrets(count as usize)));
        for i in 0..count {
            h.write_record(unit, Change::Field(Field::ResetTurret(i as usize)));
        }
    }
}

/// `AddCenterOffset(x, y)`: a tile position to the centre of the unit's footprint.
pub fn add_center_offset<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, x: f32, y: f32) -> (f32, f32) {
    let size = h.read_record(unit, Query::Class(ClassField::TileSize)) as i32;
    if size <= 1 {
        (x + 0.5, y + 0.5)
    } else {
        let x = x + size as f32 * 0.5;
        let size = h.read_record(unit, Query::Class(ClassField::TileSize)) as i32;
        (x, y + size as f32 * 0.5)
    }
}

/// `GetEffectHeight(current_frame)`: the model's top for effects, scaled by build progress while unbuilt.
pub fn effect_height<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, current_frame: bool) -> f32 {
    let z = h.effect_top(unit, current_frame);
    let scale = f32::from_bits(h.read_record(unit, Query::Scale) as u32);
    let mut height = scale * z;
    if h.read_record(unit, Query::Built) == 0 {
        let hit_points = h.read_record(unit, Query::HitPoints) as i32;
        let max = h.read_record(unit, Query::MaxHitPoints) as i32;
        height *= hit_points as f32 / max as f32;
    }
    height
}

/// `PlaceOnGround(point)`: on the ground at the point, yawed as it was and pitched and rolled with the terrain when
/// its class does.
pub fn place_on_ground<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, point: [f32; 3]) {
    let mut geometry =
        Geometry { transform: h.location_transform(unit), point: h.ground_point(unit, point), ..Geometry::default() };
    geometry.position_at_point();
    geometry.apply_up();
    let up = geometry.vector;
    let yaw = um_arctan2(-up[0], up[1]);
    let mut pitch = 0.0;
    let mut roll = 0.0;
    if h.read_record(unit, Query::Class(ClassField::Pitches)) != 0 {
        pitch = h.terrain_tilt(&geometry.transform, SlopeAxis::Pitch);
    }
    if h.read_record(unit, Query::Class(ClassField::Rolls)) != 0 {
        roll = h.terrain_tilt(&geometry.transform, SlopeAxis::Roll);
    }
    geometry.transform.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
    h.pm_set_location(unit, &geometry.transform.m);
}

/// `FaceToward(point)`: level, facing the point.
pub fn face_toward<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, point: [f32; 3]) {
    let transform = h.location_transform(unit);
    let l = [transform.m[0][3], transform.m[1][3]];
    let dy = point[1] - l[1];
    let yaw = um_arctan2(-(point[0] - l[0]), dy);
    h.face(unit, transform, yaw);
}

/// `FaceTowardSquare(x, y, size)`: level, facing the centre of the square of tiles.
pub fn face_toward_square<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, x: i32, y: i32, size: i32) {
    let transform = h.location_transform(unit);
    let half = size as f32 * 0.5;
    let tx = floor(x as f32 + half) as i32;
    let ty = floor(y as f32 + half) as i32;
    let l = [transform.m[0][3], transform.m[1][3]];
    let yaw = um_arctan2(-((tx as f32 + 0.5) - l[0]), (ty as f32 + 0.5) - l[1]);
    h.face(unit, transform, yaw);
}

/// `FaceTarget(target)`: a large target's footprint centre, else its scaled top point (or its position).
pub fn face_target<H: CuMoreHost + ?Sized>(h: &mut H, unit: u64, target: u64) {
    let size = h.read_peer(unit, target, Query::Class(ClassField::TileSize)) as i32;
    if size > 1 {
        let x = h.read_peer(unit, target, Query::TileX) as i32;
        let y = h.read_peer(unit, target, Query::TileY) as i32;
        face_toward_square(h, unit, x, y, size);
        return;
    }
    let point = if let Some(top) = h.top_point_of(target) {
        let scale = f32::from_bits(h.read_peer(unit, target, Query::ComplexScale) as u32);
        h.project_target(target, [top[0] * scale, top[1] * scale, top[2]])
    } else {
        h.target_position(target)
    };
    face_toward(h, unit, point);
}

/// A placement owns its intermediate geometry across terrain callbacks.
struct Geometry {
    transform: ee_base::math::types::GeTransformation,
    point: [f32; 3],
    vector: [f32; 3],
}

impl Default for Geometry {
    fn default() -> Self {
        Self { transform: ee_base::math::types::GeTransformation::IDENTITY, point: [0.0; 3], vector: [0.0; 3] }
    }
}

impl Geometry {
    fn position_at_point(&mut self) {
        for (row, coord) in self.transform.m.iter_mut().zip(self.point) {
            row[3] = coord;
        }
    }

    fn apply_up(&mut self) {
        let v = self.transform.apply_vector(ee_base::math::types::GeVector::new(0.0, 1.0, 0.0));
        self.vector = [v.x, v.y, v.z];
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_body::game::Game;

    use crate::units::host_fwd::{unit_frame, unit_model, unit_position, unit_transform};
    impl CuMoreHost for Game {
        fn effect_top(&mut self, unit: u64, current_frame: bool) -> f32 {
            let frame = if current_frame { unit_frame(unit) } else { 0 };
            let anim = crate::units::rec::with_unit(unit, |u| u.complex.mAnimation as usize).unwrap_or(0);
            let assets = crate::world::game_hooks::shared();
            let source = assets.graphics.model(unit_model(unit), anim);
            let top = assets.models.frame(source, frame).bounds.top_right_back;
            self.location_transform(unit).apply_point(top).z
        }
        fn location_transform(&mut self, unit: u64) -> GeTransformation {
            GeTransformation { m: unit_transform(unit) }
        }
        fn ground_point(&mut self, unit: u64, point: [f32; 3]) -> [f32; 3] {
            let mut pt = crate::terrain::ground::project(0, point);
            crate::units::uck_dispatch::game::run_dispatch(
                crate::units::cls_dispatch::EE_UNITS_BODY_GROUND_LOCATION,
                (crate::units::rec::unit_class_handle(unit), 0),
                (0, 0, 0),
                Some(&mut pt),
            );
            pt
        }
        fn terrain_tilt(&mut self, transform: &GeTransformation, axis: SlopeAxis) -> f32 {
            crate::terrain::ground::terrain_tilt(crate::units::rec::MapSource::Active(0), transform, axis)
        }
        fn top_point_of(&mut self, target: u64) -> Option<[f32; 3]> {
            if !crate::units::rec::with_unit(target, |u| u.unit.mComplexUnit.is_some()).unwrap_or(false) {
                return None;
            }
            let part = crate::world::game_hooks::shared().graphics.part(
                unit_model(target),
                0,
                crate::geom::graphic::Tags::Count,
            );
            part.main.is_some().then_some(part.top)
        }
        fn project_target(&mut self, target: u64, point: [f32; 3]) -> [f32; 3] {
            let loc = self.location_transform(crate::units::rec::complex_handle(target));
            let pt = loc.apply_point(ee_base::math::types::Ge3DPoint::new(point[0], point[1], point[2]));
            [pt.x, pt.y, pt.z]
        }
        fn target_position(&mut self, target: u64) -> [f32; 3] {
            unit_position(target)
        }

        fn queue_uncaptured(&mut self, unit: u64, technology: i32, front: bool) {
            crate::units::cu_cargo::queue_research(&mut Game::default(), unit, i64::from(technology), front);
        }
        fn capture_active(&mut self) -> bool {
            crate::app::capture_record::active()
        }
        fn commit(&mut self, r: &Record) {
            r.commit();
        }
    }

    /// EEMap::PlaceUnitOnGround only settles placed, non-camera units.
    /// Snapshot the position before the ground query and movement callbacks.
    pub fn place_unit_on_ground(unit: u64) {
        const CAMERA_OBJECT: u32 = 0x167;
        let at = crate::units::rec::with_unit_class(unit, |u, class| {
            if u.rts.mTileNode.is_none() || class.fields.mUnitType == CAMERA_OBJECT {
                return None;
            }
            let t = &u.physical_model.location;
            Some([t.x(), t.y(), t.z()])
        })
        .flatten();
        if let Some(point) = at {
            place_on_ground(&mut Game::default(), unit, point);
        }
    }

    /// Safe internal entry for `AddCenterOffset`.
    pub(crate) fn center_offset(unit: u64, x: f32, y: f32) -> (f32, f32) {
        add_center_offset(&mut Game::default(), unit, x, y)
    }
}

#[cfg(test)]
#[path = "cu_more_tests.rs"]
mod tests;
