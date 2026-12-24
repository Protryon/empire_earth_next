//! Complex-unit research, ground placement and facing.
//! Placement keeps its geometry local across callbacks. Preserve the original
//! single-precision operation order for yaw, height and tile calculations.

use crate::app::capture_record::Record;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::terrain::ground::SlopeAxis;
use crate::units::cu_body::CuHost;
use crate::units::cu_records::{ClassField, FloatField, Query};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor, um_arctan2};

/// "TQRS", as `EECaptureTag` builds it (the first letter in the low byte)
pub const TQRS: u32 = u32::from_le_bytes(*b"TQRS");

pub enum TargetPoint {
    Position([f32; 3]),
    ModelTop([f32; 3]),
}

/// Research, model and terrain operations used by complex units.
pub trait CuMoreHost: CuHost {
    #[cfg(test)]
    fn effect_top(&mut self, unit: Option<UnitHandle>, current_frame: bool, sim_world: &mut crate::World) -> f32;
    fn location_transform(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GeTransformation;
    #[cfg(test)]
    fn ground_point(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World) -> [f32; 3];
    #[cfg(test)]
    fn terrain_tilt(&mut self, transform: &GeTransformation, axis: SlopeAxis, sim_world: &mut crate::World) -> f32;
    fn target_point(&mut self, target: Option<UnitHandle>, sim_world: &crate::World) -> TargetPoint;
    fn project_target(&mut self, target: Option<UnitHandle>, point: [f32; 3], sim_world: &crate::World) -> [f32; 3];
    fn face(
        &mut self,
        unit: Option<UnitHandle>,
        mut transform: GeTransformation,
        yaw: f32,
        sim_world: &mut crate::World,
    ) {
        transform.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        self.set_unit_transformation(unit, unit, &transform.m, sim_world);
    }
    #[cfg(test)]
    fn queue_uncaptured(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        front: bool,
        sim_world: &mut crate::World,
    );
}

pub(super) fn research_prefix(
    owner: std::sync::Arc<crate::app::capture::Recording>,
    technology: TechnologyId,
    front: bool,
    mut read: impl FnMut(Query) -> i64,
) -> Record {
    let mut r = Record::for_recording(TQRS, owner);
    r.i32(read(Query::PlayerId) as i32);
    r.i32(read(Query::UnitId) as i32);
    r.i32(read(Query::Class(ClassField::UnitType)) as i32);
    r.i32(technology.raw());
    r.u32(u32::from(front));
    r.u32(read(Query::QueueSize) as u32);
    r
}

#[cfg(test)]
/// `QueueResearch(technology, front)`: the queue's body; a capture records TQRS (the player, unit, class type,
/// technology, front flag and the queue's size before and after). The caller commits the returned record.
pub fn queue_research<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: TechnologyId,
    front: bool,
    owner: Option<std::sync::Arc<crate::app::capture::Recording>>,
    sim_world: &mut crate::World,
) -> Option<Record> {
    let Some(owner) = owner else {
        h.queue_uncaptured(unit, technology, front, sim_world);
        return None;
    };
    let mut r = research_prefix(owner, technology, front, |query| h.read_record(unit, query, sim_world));
    h.queue_uncaptured(unit, technology, front, sim_world);
    r.u32(h.read_record(unit, Query::QueueSize, sim_world) as u32);
    Some(r)
}

/// `AddCenterOffset(x, y)`: a tile position to the centre of the unit's footprint.
pub fn add_center_offset<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: f32,
    y: f32,
    sim_world: &mut crate::World,
) -> (f32, f32) {
    let size = h.read_record(unit, Query::Class(ClassField::TileSize), sim_world) as i32;
    let offset = size.max(1) as f32 * 0.5;
    (x + offset, y + offset)
}

/// The graphic, pose and build progress belong to one unit generation.
/// Read the graphic library only after releasing the arena borrow.
pub(crate) struct EffectHeight {
    graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
    models: std::sync::Arc<crate::geom::catalog::ModelCatalog>,
    graphic: Option<crate::ids::GraphicObjectHandle>,
    animation: usize,
    frame: u32,
    location: GeTransformation,
    scale: f32,
    progress: Option<f32>,
}

impl EffectHeight {
    pub(crate) fn read(world: &crate::World, unit: Option<UnitHandle>, record: Option<&crate::world::Unit>) -> Self {
        use super::cu_records::RecordQuery;
        let graphic = record.and_then(|u| {
            let class = u.unit.unit_class.and_then(|id| world.class(id));
            super::uu_body::linked_graphic(world, u, class)
        });
        let scale = FloatField::Scale.resolve(world, unit);
        let progress = (Query::Built.get(world, unit) == 0).then(|| {
            let hp = Query::HitPoints.get(world, unit) as i32;
            let max = Query::MaxHitPoints.get(world, unit) as i32;
            hp as f32 / max as f32
        });
        Self {
            graphics: world.graphics().clone(),
            models: world.graphics().models().clone(),
            graphic,
            animation: record.map_or(0, |u| u.complex.animation as usize),
            frame: record.map_or(0, |u| u.physical_model.frame),
            location: GeTransformation { m: record.map_or([[0.; 4]; 4], |u| u.physical_model.location.m) },
            scale,
            progress,
        }
    }

    pub(crate) fn resolve(self, current_frame: bool) -> f32 {
        let frame = if current_frame { self.frame } else { 0 };
        let source = self.graphics.model(self.graphic, self.animation);
        let top = self.models.frame(source, frame).bounds.top_right_back;
        let height = self.scale * self.location.apply_point(top).z;
        self.progress.map_or(height, |fraction| height * fraction)
    }
}

/// `GetEffectHeight(current_frame)`: the model's top for effects, scaled by build progress while unbuilt.
#[cfg(not(test))]
pub fn effect_height<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    current_frame: bool,
    sim_world: &crate::World,
) -> f32 {
    super::unit_queries::UnitQueries { unit, class: None }
        .inspect_link_for(h.world_owner(), |world, record| EffectHeight::read(world, unit, record), sim_world)
        .resolve(current_frame)
}

#[cfg(test)]
pub fn effect_height<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    current_frame: bool,
    sim_world: &mut crate::World,
) -> f32 {
    let z = h.effect_top(unit, current_frame, sim_world);
    let scale = h.read_record(unit, FloatField::Scale, sim_world);
    let mut height = scale * z;
    if h.read_record(unit, Query::Built, sim_world) == 0 {
        let hit_points = h.read_record(unit, Query::HitPoints, sim_world) as i32;
        let max = h.read_record(unit, Query::MaxHitPoints, sim_world) as i32;
        height *= hit_points as f32 / max as f32;
    }
    height
}

/// `PlaceOnGround(point)`: on the ground at the point, yawed as it was and pitched and rolled with the terrain when
/// its class does.
#[cfg(not(test))]
pub(crate) fn place_on_ground(world: &mut crate::World, unit: impl Into<super::step::StepUnit>, point: [f32; 3]) {
    super::step::UnitStep::resolve(world, unit).settle_on_ground(Some(point));
}

#[cfg(test)]
pub fn place_on_ground<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    point: [f32; 3],
    sim_world: &mut crate::World,
) {
    let geometry = Geometry {
        transform: h.location_transform(unit, sim_world),
        point: h.ground_point(unit, point, sim_world),
        ..Geometry::default()
    };
    let pose = geometry.settle(|t, axis| {
        let field = match axis {
            SlopeAxis::Pitch => ClassField::Pitches,
            SlopeAxis::Roll => ClassField::Rolls,
        };
        if h.read_record(unit, Query::Class(field), sim_world) != 0 {
            h.terrain_tilt(t, axis, sim_world)
        } else {
            0.
        }
    });
    h.pm_set_location(unit, &pose.m, sim_world);
}

#[cfg(not(test))]
impl super::step::UnitStep<'_> {
    /// A map-wide refresh excludes cameras and unplaced units. Explicit
    /// placements also run for units being placed for the first time.
    fn settle_on_ground(self, point: Option<[f32; 3]>) {
        use crate::terrain::ground::{project_in, record_tilt, sample_tilt};
        const CAMERA_OBJECT: u32 = ee_data::known::unit::X_CAMERA_OBJECT as u32;
        let Some((record, class)) = super::rec::unit_and_class_in(self.world, self.handle) else {
            return;
        };
        let transform = GeTransformation { m: record.physical_model.location.m };
        let at = match point {
            Some(point) => point,
            None if record.rts.tile_node.is_some() && class.is_some_and(|c| c.fields.unit_type != CAMERA_OBJECT) => {
                [transform.x(), transform.y(), transform.z()]
            }
            None => return,
        };
        let mut point = project_in(self.world, None, at);
        if let Some(c) = class {
            let f = &c.fields;
            super::uck_dispatch::project_ground(f.category, f.unit_type, f.cruise_altitude, &mut point, |x, y| {
                super::rec::MapSource::Order.select(self.world).expect("terrain map").terrain.mesh_z(x, y)
            });
        }
        let geometry = Geometry { transform, point, ..Geometry::default() };
        let pose = geometry.settle(|t, axis| {
            let field = match axis {
                SlopeAxis::Pitch => ClassField::Pitches,
                SlopeAxis::Roll => ClassField::Rolls,
            };
            if Query::Class(field).get(self.world, self.unit()) == 0 {
                return 0.;
            }
            let (slope, stream) = sample_tilt(self.world, super::rec::MapSource::Active(None), t, axis);
            record_tilt(stream, slope, t, axis)
        });
        super::uc_body::UnitEdit::Transform(pose.m).apply_in(self.world, self.unit());
    }
}

/// `FaceToward(point)`: level, facing the point.
pub fn face_toward<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    point: [f32; 3],
    sim_world: &mut crate::World,
) {
    let transform = h.location_transform(unit, sim_world);
    let l = [transform.m[0][3], transform.m[1][3]];
    let dy = point[1] - l[1];
    let yaw = um_arctan2(-(point[0] - l[0]), dy);
    h.face(unit, transform, yaw, sim_world);
}

/// `FaceTowardSquare(x, y, size)`: level, facing the centre of the square of tiles.
pub fn face_toward_square<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i32,
    y: i32,
    size: i32,
    sim_world: &mut crate::World,
) {
    let transform = h.location_transform(unit, sim_world);
    let half = size as f32 * 0.5;
    let tx = floor(x as f32 + half) as i32;
    let ty = floor(y as f32 + half) as i32;
    let l = [transform.m[0][3], transform.m[1][3]];
    let yaw = um_arctan2(-((tx as f32 + 0.5) - l[0]), (ty as f32 + 0.5) - l[1]);
    h.face(unit, transform, yaw, sim_world);
}

/// `FaceTarget` for a unit that turns on its own tile, as a worker does every tick: the way to the target. The full
/// placement keeps the unit's own x, y and height too, whatever the ground does, and touches its tile, contacts and
/// path only on a change of tile, so only the rotation changes. `None` when that placement has to decide: on another
/// tile, or for a walking or swimming unit, whose animation it switches by the water there.
fn turn_in_place(world: &crate::World, unit: &crate::world::Unit, target: Option<UnitHandle>) -> Option<[f32; 2]> {
    let at = [0, 1].map(|axis: usize| unit.physical_model.location.m[axis][3]);
    if at.map(floor) != [unit.rts.tile_x, unit.rts.tile_y] {
        return None;
    }
    if matches!(i64::from(unit.complex.animation), super::cu_world::ANIMATION_WALK | super::cu_world::ANIMATION_SWIM) {
        return None;
    }
    let target = world.units().get_by_handle(target)?;
    let class = target.unit.unit_class.and_then(|id| world.class(id));
    let tile = [target.rts.tile_x, target.rts.tile_y].map(|tile| tile as f32);
    let size = class.map_or(0, |c| c.fields.tile_size);
    let point = if size > 1 {
        tile.map(|corner| floor(corner + size as f32 * 0.5) as f32 + 0.5)
    } else if let Some(part) = target.unit.complex_unit {
        let model = &world.units().get(part)?.physical_model;
        let graphic = super::uu_body::linked_graphic(world, target, class);
        match world.graphics().top_point(graphic) {
            Some([x, y, z]) => {
                let top = ee_base::math::types::Ge3DPoint::new(x * model.scale, y * model.scale, z);
                let top = model.location.apply_point(top);
                [top.x, top.y]
            }
            None => [model.location.m[0][3], model.location.m[1][3]],
        }
    } else {
        tile.map(|corner| corner + 0.5)
    };
    Some([point[0] - at[0], point[1] - at[1]])
}

/// Whether [`face_target`] would change nothing.
pub(super) fn faces_target(world: &crate::World, unit: &crate::world::Unit, target: UnitHandle) -> bool {
    turn_in_place(world, unit, Some(target)).is_some_and(|way| unit.faces(way))
}

/// `FaceTarget(target)`: a large target's footprint centre, else its scaled top point (or its position).
pub fn face_target<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if let Some(id) = sim_world.units().id_of_handle(unit) {
        let way = sim_world.units().get(id).and_then(|u| turn_in_place(sim_world, u, target));
        if let (Some(way), Some(unit)) = (way, sim_world.units_mut().get_mut(id)) {
            unit.turn(way);
            return;
        }
    }
    let size = h.read_peer(unit, target, Query::Class(ClassField::TileSize), sim_world) as i32;
    if size > 1 {
        let x = h.read_peer(unit, target, Query::TileX, sim_world) as i32;
        let y = h.read_peer(unit, target, Query::TileY, sim_world) as i32;
        face_toward_square(h, unit, x, y, size, sim_world);
        return;
    }
    face_point_target(h, unit, target, sim_world);
}

pub(super) fn face_point_target<H: CuMoreHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let point = match h.target_point(target, sim_world) {
        TargetPoint::ModelTop(top) => {
            let scale = h.read_peer(unit, target, FloatField::ComplexScale, sim_world);
            h.project_target(target, [top[0] * scale, top[1] * scale, top[2]], sim_world)
        }
        TargetPoint::Position(position) => position,
    };
    face_toward(h, unit, point, sim_world);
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
    fn settle(mut self, mut tilt: impl FnMut(&GeTransformation, SlopeAxis) -> f32) -> GeTransformation {
        self.position_at_point();
        self.apply_up();
        let yaw = um_arctan2(-self.vector[0], self.vector[1]);
        let pitch = tilt(&self.transform, SlopeAxis::Pitch);
        let roll = tilt(&self.transform, SlopeAxis::Roll);
        self.transform.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
        self.transform
    }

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

    use crate::units::host_fwd::unit_transform;
    impl CuMoreHost for Game<'_> {
        fn location_transform(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GeTransformation {
            unit.map_or_else(Default::default, |unit| GeTransformation {
                m: unit_transform(self.world_owner(), unit, sim_world),
            })
        }
        fn target_point(&mut self, target: Option<UnitHandle>, sim_world: &crate::World) -> TargetPoint {
            use crate::units::uu_world_ops::UuOps;
            let mut ops = crate::units::uu_cases::OwnedOps(self.world_owner());
            ops.read(
                |r| {
                    if r.has_complex(target) {
                        if let Some(top) = r.top_point(target) {
                            return TargetPoint::ModelTop(top);
                        }
                    }
                    TargetPoint::Position(r.position(target))
                },
                sim_world,
            )
        }
        fn project_target(
            &mut self,
            target: Option<UnitHandle>,
            point: [f32; 3],
            sim_world: &crate::World,
        ) -> [f32; 3] {
            let loc = crate::units::unit_queries::UnitQueries { unit: target, class: None }.inspect_link_for(
                self.world_owner(),
                |world, source| {
                    let complex = source.and_then(|u| world.units().get(u.unit.complex_unit?));
                    GeTransformation { m: complex.map_or([[0.; 4]; 4], |u| u.physical_model.location.m) }
                },
                sim_world,
            );
            let pt = loc.apply_point(ee_base::math::types::Ge3DPoint::new(point[0], point[1], point[2]));
            [pt.x, pt.y, pt.z]
        }
    }

    /// EEMap::PlaceUnitOnGround only settles placed, non-camera units.
    pub fn place_unit_on_ground(world: &mut crate::World, unit: Option<UnitHandle>) {
        crate::units::step::UnitStep::for_tick(world, unit).settle_on_ground(None);
    }

    /// Safe internal entry for `AddCenterOffset`.
    pub(crate) fn center_offset(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        x: f32,
        y: f32,
        sim_world: &mut crate::World,
    ) -> (f32, f32) {
        add_center_offset(&mut Game::for_owner(owner), unit, x, y, sim_world)
    }
}

#[cfg(test)]
#[path = "cu_more_tests.rs"]
mod tests;
