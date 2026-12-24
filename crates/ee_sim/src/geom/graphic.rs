//! An owned view of one graphic animation. No pointer into a media table survives a host call.
mod frames;
mod parts;
use super::catalog::ModelId;
use super::model_info::ModelInfo;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
pub use frames::{frame_maps, row_models, ModelKey};
pub use parts::{is_orbital_name, orbital_speed, part_kind, wheel_radius, PartKind};

pub type Tag = (ModelId, u32);

pub struct ModelFrame {
    pub bounds: ee_base::math::types::GeBoundingBox,
    pub internal: ee_base::math::types::GeTransformation,
    pub count: u32,
}

/// Read the count alone for frequent size checks. Copy points only when they will be used.
#[derive(Clone, Copy)]
pub enum Tags {
    Count,
    Weapon,
    WeaponWithTurrets,
    Kind(i32),
}

#[derive(Default)]
pub struct GraphicPart {
    pub main: Option<ModelId>,
    pub model: Option<ModelId>,
    pub sounds: [Option<crate::ids::SoundObjectHandle>; 2],
    pub top: [f32; 3],
    pub default_point: [f32; 3],
    pub turrets: usize,
    /// A missing list and a present empty list differ for carrier and launch decisions.
    pub tag_count: Option<usize>,
    pub points: Vec<Tag>,
    pub turret_models: Vec<Option<ModelId>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurretPart {
    pub position: [f32; 3],
    pub transform: [[f32; 4]; 4],
}

/// Static parts use the shared model's frame zero, in depth-first order.
/// The renderer also uses this scan to associate its model handles with the
/// same angles that the simulation saves and restores.
pub trait PartModels<M: Copy> {
    fn name(&self, model: M) -> Vec<u8>;
    fn internal0(&self, model: M) -> GeTransformation;
    fn sub_models(&self, model: M) -> Vec<M>;
}

pub use ee_models::is_turret_name;

pub fn scan_parts<M: Copy>(
    models: &impl PartModels<M>,
    model: M,
    parent: &GeTransformation,
    visit: &mut impl FnMut(M, &[u8], &GeTransformation),
) {
    let at = parent.compose(&models.internal0(model));
    visit(model, &models.name(model), &at);
    for child in models.sub_models(model) {
        scan_parts(models, child, &at, visit);
    }
}

struct Definition;
impl<'a> PartModels<&'a ModelInfo> for Definition {
    fn name(&self, model: &ModelInfo) -> Vec<u8> {
        model.name.clone()
    }
    fn internal0(&self, model: &ModelInfo) -> GeTransformation {
        model.internal(0).unwrap_or(GeTransformation::IDENTITY)
    }
    fn sub_models(&self, model: &'a ModelInfo) -> Vec<&'a ModelInfo> {
        model.sub_models.iter().filter_map(Option::as_deref).collect()
    }
}

/// Mounts for braking, aiming and angle storage. No renderer handle or
/// reference to the source model survives installation.
#[derive(Clone, Default)]
pub struct TurretLayout(pub(super) Box<[TurretPart]>);

impl TurretLayout {
    pub fn from_model(root: &ModelInfo) -> Self {
        let mut parts = Vec::new();
        scan_parts(&Definition, root, &GeTransformation::IDENTITY, &mut |_, name, at| {
            if is_turret_name(name) {
                let point = at.apply_point(Ge3DPoint::default());
                parts.push(TurretPart { position: [point.x, point.y, point.z], transform: at.m });
            }
        });
        Self(parts.into_boxed_slice())
    }
    pub fn mounts(&self) -> &[TurretPart] {
        &self.0
    }
}

mod target;
pub use target::TargetGeometry;
pub(super) use target::TargetPoints;
mod weapon;
pub use weapon::WeaponMounts;

/// Shared-model mounts and the first animation's frame-zero radius.
/// A named animation replaces the shared radius even when its model is missing.
#[derive(Clone, Default)]
pub struct GraphicGeometry {
    pub layout: TurretLayout,
    pub initial_radius: Option<f32>,
    /// Number of weapon tags for each animation. An absent list leaves the
    /// saved weapon index unchanged during pointer repair.
    pub weapon_counts: [Option<u32>; ee_data::tables::EE_DATA_GRAPHIC_STATES],
    pub targets: TargetGeometry,
    pub weapons: [WeaponMounts; ee_data::tables::EE_DATA_GRAPHIC_STATES],
}

impl GraphicGeometry {
    pub fn from_model(root: &ModelInfo) -> Self {
        let mounts = WeaponMounts::from_model(root);
        let count = (!mounts.is_empty()).then_some(mounts.len() as u32);
        Self {
            targets: TargetGeometry::from_model(root),
            weapons: std::array::from_fn(|_| mounts.clone()),
            layout: TurretLayout::from_model(root),
            initial_radius: Some(root.radius(0).unwrap_or_default()),
            weapon_counts: [count; ee_data::tables::EE_DATA_GRAPHIC_STATES],
        }
    }
}

impl GraphicPart {
    /// Find the first matching part. Absent tags can match a part with no model.
    pub fn turret_for(&self, tag: usize) -> Option<u32> {
        let model = self.points.get(tag).map(|p| p.0);
        self.turret_models.iter().position(|&m| m == model).map(|i| i as u32)
    }
}

/// Scale the basis without changing translation.
pub fn scale(t: &mut ee_base::math::types::GeTransformation, s: f32) {
    for row in &mut t.m[..3] {
        for v in &mut row[..3] {
            *v *= s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carrier_scale_preserves_translation() {
        use ee_base::math::types::{Ge3DPoint, GeTransformation};
        let mut t = GeTransformation { m: [[1., 0., 0., 7.], [0., 1., 0., 8.], [0., 0., 1., 9.], [0., 0., 0., 1.]] };
        scale(&mut t, 2.0);
        let p = t.apply_point(Ge3DPoint { x: 1., y: 2., z: 3. });
        assert_eq!([p.x, p.y, p.z], [9., 12., 15.]);
    }

    #[test]
    fn turret_lookup_matches_first_model_including_missing_tags() {
        let model = ModelId::from_raw(4).unwrap();
        let part = GraphicPart {
            points: vec![(model, 9)],
            turret_models: vec![None, Some(model), Some(model)],
            ..Default::default()
        };
        assert_eq!(part.turret_for(0), Some(1));
        assert_eq!(part.turret_for(1), Some(0));
        assert_eq!(GraphicPart::default().turret_for(0), None);
    }
}
