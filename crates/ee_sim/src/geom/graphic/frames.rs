//! Resolve animation frame sharing and assemble geometry at table installation.
use super::GraphicGeometry;
use ee_data::tables::{
    graphic_frame_maps, EeDataGraphicObjectFields, GraphicFramePart, EE_DATA_GRAPHIC_STATES as PARTS,
};
use std::collections::BTreeMap;

/// The shared-frame maps of the 14 parts (`std::map<unsigned long, long> theFrames[15]`, the shared model's last):
/// each slot's entries in frame order, a frame's first value kept (`std::map::insert`); and each part's slot.
pub fn frame_maps(parts: &[GraphicFramePart<'_>]) -> (Vec<Vec<(u32, i32)>>, Vec<i32>) {
    let mut maps: Vec<BTreeMap<u32, i32>> = vec![BTreeMap::new(); PARTS + 1];
    let slots = graphic_frame_maps(parts, |slot, frame, value| {
        maps[slot as usize].entry(frame).or_insert(value);
    });
    let frames = maps.into_iter().map(|m| m.into_iter().collect()).collect();
    (frames, slots)
}

/// Gameplay attachment points share tag arrays exactly like the renderer.
fn graphic_frames(f: &EeDataGraphicObjectFields, names: [&[u8]; PARTS]) -> (Vec<Vec<(u32, i32)>>, Vec<i32>) {
    let parts = std::array::from_fn::<_, PARTS, _>(|i| GraphicFramePart {
        frame_count: f.frame_counts[i],
        shares: f.shares_frames[i],
        start: f.start_frames[i],
        last: f.last_frames[i],
        model: Some(names[i]),
    });
    frame_maps(&parts)
}

/// One decoded model: its file and the frames that share another frame's vertices.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelKey {
    pub name: Vec<u8>,
    pub frames: Vec<(u32, i32)>,
}

impl ModelKey {
    /// The model with every frame's own vertices.
    pub fn unshared(name: &[u8]) -> Self {
        Self { name: name.to_vec(), frames: Vec::new() }
    }
}

/// The shared model of a graphic row, and the model of each animation that names one of its own (None: the shared
/// model). A model is loaded for the first animation that names it, with that one's frames, and the later ones share it.
pub fn row_models(
    shared: &[u8],
    parts: [&[u8]; PARTS],
    fields: &EeDataGraphicObjectFields,
) -> (ModelKey, [Option<ModelKey>; PARTS]) {
    let (frames, slots) = graphic_frames(fields, parts);
    let named = parts.map(|name| {
        if name.is_empty() || name == shared {
            return None;
        }
        let first = parts.iter().position(|&part| part == name)?;
        let shares = fields.frame_counts[first] > 4 && fields.shares_frames[first];
        let frames = if shares { frames[slots[first] as usize].clone() } else { Vec::new() };
        Some(ModelKey { name: name.to_vec(), frames })
    });
    (ModelKey { name: shared.to_vec(), frames: frames[PARTS].clone() }, named)
}

impl GraphicGeometry {
    /// Each animation without a named model reuses the shared model. A
    /// missing named model contributes no tags. Turrets always belong to
    /// the shared model, and only part zero supplies the launch radius.
    pub fn assemble(
        shared: &[u8],
        parts: [&[u8]; PARTS],
        fields: &EeDataGraphicObjectFields,
        mut lookup: impl FnMut(&[u8], &[(u32, i32)]) -> GraphicGeometry,
    ) -> Self {
        let (main, named) = row_models(shared, parts, fields);
        let mut geometry = lookup(&main.name, &main.frames);
        for (slot, key) in named.iter().enumerate() {
            let Some(key) = key else { continue };
            let model = lookup(&key.name, &key.frames);
            geometry.targets.replace_part(slot, &model.targets);
            geometry.weapons[slot] = model.weapons[0].clone().for_separate_model(&geometry.layout);
            geometry.weapon_counts[slot] = model.weapon_counts[0];
            if slot == 0 {
                geometry.initial_radius = model.initial_radius;
            }
        }
        geometry
    }
}
