//! Frame data for one animation. Keep only the weapon points and the
//! transforms on their paths to the root. No renderer model IDs survive.
use super::{is_turret_name, GeTransformation, ModelInfo};
use crate::units::uc_create::TagChain;
use std::sync::Arc;

type Transforms = Arc<[GeTransformation]>;

struct Mount {
    points: Box<[[f32; 3]]>,
    chain: Box<[Transforms]>,
    turret: Option<u32>,
}

#[derive(Clone, Default)]
pub struct WeaponMounts {
    mounts: Arc<[Mount]>,
    turrets: usize,
    separate_model: bool,
    present: bool,
}

impl WeaponMounts {
    pub fn from_model(root: &ModelInfo) -> Self {
        let mut mounts = Vec::new();
        let mut turrets = 0;
        collect(root, &mut Vec::new(), &mut mounts, &mut turrets);
        Self { present: !mounts.is_empty(), mounts: mounts.into(), turrets, separate_model: false }
    }

    /// Parts from a different named model never match the shared model's
    /// turret identities, even when the node names happen to be identical.
    pub fn for_separate_model(mut self, shared: &super::TurretLayout) -> Self {
        self.separate_model = true;
        self.turrets = shared.mounts().len();
        self
    }
    pub(in crate::geom) fn for_row(mut self, turrets: usize, present: bool) -> Self {
        self.turrets = turrets;
        self.present = present;
        self
    }
    pub fn list_present(&self) -> bool {
        self.present
    }
    pub fn is_empty(&self) -> bool {
        self.mounts.is_empty()
    }
    pub fn len(&self) -> usize {
        self.mounts.len()
    }
    pub fn turrets(&self) -> usize {
        self.turrets
    }
    pub fn turret_for(&self, index: usize) -> Option<u32> {
        if self.separate_model {
            return None;
        }
        self.mounts.get(index)?.turret
    }
    pub fn chain(&self, index: usize, frame: u32) -> Option<TagChain> {
        let mount = self.mounts.get(index)?;
        let frame = frame as usize;
        let point = mount.points.get(frame).copied().unwrap_or_default();
        // The child and parent may not have the same number of frames.
        // Keep identity steps for missing frames, including in captures.
        let transforms = mount
            .chain
            .iter()
            .map(|path| {
                let step = path.get(frame).unwrap_or(&GeTransformation::IDENTITY);
                std::array::from_fn(|i| step.m[i / 4][i % 4])
            })
            .collect();
        Some(TagChain { point, transforms })
    }
}

fn collect(node: &ModelInfo, path: &mut Vec<Transforms>, mounts: &mut Vec<Mount>, turrets: &mut usize) {
    let turret = is_turret_name(&node.name).then(|| {
        let index = *turrets;
        *turrets += 1;
        index as u32
    });
    path.push(node.frames.iter().map(|frame| frame.internal).collect());
    for (index, name) in node.tag_point_names.iter().enumerate() {
        if !crate::geom::tags::is_weapon_mount(name) {
            continue;
        }
        let points = (0..node.frames.len())
            .map(|frame| {
                let p = node.tag_point(index, frame).unwrap_or_default();
                [p.x, p.y, p.z]
            })
            .collect();
        mounts.push(Mount { points, chain: path.iter().rev().cloned().collect(), turret });
    }
    for child in node.sub_models.iter().flatten() {
        collect(child, path, mounts, turrets);
    }
    path.pop();
}

#[test]
fn installed_weapons_match_shared_frames_and_preserve_the_full_chain() {
    use crate::geom::model_info::tests::sample;
    let (mut source, shared) = sample();
    source.tag_point_names[0] = b"weapon_mount_a".to_vec();
    source.sub_models[0].name = b"turret_head".to_vec();
    let root = ModelInfo::from_cem(&source, &shared);
    let mounts = WeaponMounts::from_model(&root);
    assert_eq!(mounts.len(), 2);
    assert!(mounts.list_present());
    assert_eq!(mounts.turret_for(0), None);
    assert_eq!(mounts.turret_for(1), Some(0));
    let child = root.sub_model(0).unwrap();
    for (index, source) in [&root, child].into_iter().enumerate() {
        for frame in [0, 1, 2, 3, u32::MAX] {
            let tag = mounts.chain(index, frame).unwrap();
            let p = source.tag_point(0, frame as usize).unwrap_or_default();
            assert_eq!(tag.point, [p.x, p.y, p.z]);
            let transforms = source.chain_at(frame as usize);
            assert_eq!(tag.transforms.len(), transforms.len());
            let expected = transforms.iter().fold(p, |at, t| t.apply_point(at));
            assert_eq!(tag.offset(), expected);
        }
    }
    drop(root);
    assert_eq!(mounts.chain(0, 2).unwrap().point, [7., 0., 0.]);
    assert!(mounts.chain(2, 0).is_none());
    let empty = WeaponMounts::default().for_row(0, true);
    assert!(empty.is_empty() && empty.list_present());
    assert!(!WeaponMounts::default().list_present());
}
