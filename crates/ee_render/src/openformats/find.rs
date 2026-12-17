//! The game's models and textures on the data path (R4.3, fifteenth part; GEOpenFormatsFile.cpp before): a model's
//! `<name>.glb`, else `<name>.gltf` with its external buffers, and a texture's `<name>.png` with its further frames
//! `<name>@1.png`, `<name>@2.png`, ... (up to the first missing one), read whole and decoded here (`gltf_to_model`,
//! `png_to_texture`). The path's own order applies among the files found. A file that does not decode stops the game
//! with its name and the problem (`ESVerify`).

use crate::openformats::gltf_to_model;
use ee_base::fs::path_obj::{FoundFile, FsPath};
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use ee_base::png::{png_to_texture, PngTexture};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use ee_sim::geom::collision::{CollisionFrame, CollisionMaterial, CollisionModel, CollisionModelId};
use ee_sim::geom::graphic::{is_turret_name, GraphicGeometry};
use ee_sim::geom::model_info::ModelInfo;
use ee_sim::geom::model_store::{CemModel, SharedFrames};
use std::sync::Mutex;

/// Why a model or a texture was not found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindError {
    /// No file of the name is on the path (or it cannot be read).
    NotFound,
    /// The file is there but does not decode: its name and the problem.
    Invalid { file: Vec<u8>, problem: Vec<u8> },
}

impl FindError {
    /// The message the game stops with: `<file>: <problem>` (None for a missing file).
    pub fn message(&self) -> Option<Vec<u8>> {
        let FindError::Invalid { file, problem } = self else { return None };
        let mut message = file.clone();
        message.extend_from_slice(b": ");
        message.extend_from_slice(problem);
        message.retain(|&b| b != 0);
        Some(message)
    }

    /// The file system status of the C++-shaped callers: `kErrorNotFound` (3) or `kErrorFailed` (9).
    pub fn status(&self) -> i32 {
        match self {
            FindError::NotFound => 3,
            FindError::Invalid { .. } => 9,
        }
    }
}

/// Where the open-format files are read from: the search path's files by name.
pub trait OpenFormatHost {
    /// The whole file `name`, or None when it is not on the path or cannot be read.
    fn read(&self, name: &[u8]) -> Option<Vec<u8>>;
}

/// The game's search path (`FSPath`); no path finds nothing. The path is locked only while a file is looked up.
pub struct FsPathHost<'a>(pub Option<&'a Mutex<FsPath>>);

impl OpenFormatHost for FsPathHost<'_> {
    fn read(&self, name: &[u8]) -> Option<Vec<u8>> {
        // a name with a NUL is never found (the C string stopped there before)
        if name.contains(&0) {
            return None;
        }
        let mut file = self.0?.lock().unwrap_or_else(std::sync::PoisonError::into_inner).find_owned(name).ok()?;
        read_whole(&mut file)
    }
}

/// A whole file's bytes; None when it cannot be read (it is closed after a successful open).
fn read_whole(file: &mut FoundFile) -> Option<Vec<u8>> {
    const K_FILE_ACCESS_READ: u32 = 1;
    file.as_file_mut().open(K_FILE_ACCESS_READ).ok()?;
    let data = file.as_file().length().ok().and_then(|length| {
        let mut data = vec![0; length as usize];
        (length == 0 || file.as_file_mut().read(&mut data) == Ok(length as usize)).then_some(data)
    });
    let _ = file.as_file_mut().close();
    data
}

/// "models\x" -> "models\" (the directory part, with its separator).
fn directory_of(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b'\\' || b == b'/') {
        Some(i) => &name[..=i],
        None => &[],
    }
}

/// A model on the path: `<name>.glb`, else `<name>.gltf` (its external buffers relative to it), decoded with the
/// frames the model shares.
pub fn find_model<H: OpenFormatHost>(host: &H, name: &[u8], shared: &[(u32, i32)]) -> Result<CemModel, FindError> {
    ModelSource::find(host, name)?.decode(host, shared)
}

struct ModelSource {
    file: Vec<u8>,
    source: Vec<u8>,
}

impl ModelSource {
    fn find(host: &impl OpenFormatHost, name: &[u8]) -> Result<Self, FindError> {
        for extension in [&b".glb"[..], b".gltf"] {
            let mut file = name.to_vec();
            file.extend_from_slice(extension);
            let Some(source) = host.read(&file) else { continue };
            return Ok(Self { file, source });
        }
        Err(FindError::NotFound)
    }

    fn decode(self, host: &impl OpenFormatHost, shared: &[(u32, i32)]) -> Result<CemModel, FindError> {
        let Self { file, source } = self;
        let directory = directory_of(&file);
        // a glTF's external buffer: its uri relative to the .gltf, with Windows separators
        let mut fetch = |uri: &[u8]| -> Option<Vec<u8>> {
            let mut buffer = directory.to_vec();
            buffer.extend(uri.iter().map(|&b| if b == b'/' { b'\\' } else { b }));
            host.read(&buffer)
        };
        gltf_to_model(&source, Some(&mut fetch), SharedFrames(shared))
            .map_err(|f| FindError::Invalid { file, problem: f.0 })
    }

    fn geometry(self, host: &impl OpenFormatHost, shared: &[(u32, i32)]) -> Option<GraphicGeometry> {
        let doc = super::document::parse(&self.source).ok()?;
        let root = super::import::root_node(&doc)?;
        // Even a model without tags needs its per-frame box. The importer
        // derives it from corrected vertices, independent of declared radii.
        // Keep the previous radius-only fallback for incomplete assets.
        let has_turrets =
            doc.nodes.iter().any(|node| node.mesh != 0 && node.name.as_deref().is_some_and(is_turret_name));
        let fallback = if !has_turrets && super::import::weapon_count(&doc, root).is_none() {
            super::import::declared_radius(&doc, root)
        } else {
            None
        };
        let directory = directory_of(&self.file);
        let mut fetch = |uri: &[u8]| {
            let mut buffer = directory.to_vec();
            buffer.extend(uri.iter().map(|&b| if b == b'/' { b'\\' } else { b }));
            host.read(&buffer)
        };
        match super::import::document_to_model(doc, Some(&mut fetch), SharedFrames(shared)) {
            Ok(model) if model.result.is_ok() => {
                Some(GraphicGeometry::from_model(&ModelInfo::from_cem(&model, shared)))
            }
            _ => fallback.map(|radius| GraphicGeometry { initial_radius: Some(radius), ..Default::default() }),
        }
    }
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct ModelKey {
    name: Vec<u8>,
    frames: Vec<(u32, i32)>,
}

/// One graphic table's model geometry. Normal media loads retain their
/// existing error reporting for invalid files if the game requests them.
pub struct GraphicDefinitions<H> {
    host: H,
    models: std::collections::BTreeMap<ModelKey, GraphicGeometry>,
}

impl<H: OpenFormatHost> GraphicDefinitions<H> {
    pub fn new(host: H) -> Self {
        Self { host, models: Default::default() }
    }

    fn model(&mut self, name: &[u8], frames: &[(u32, i32)]) -> GraphicGeometry {
        if name.is_empty() {
            return GraphicGeometry::default();
        }
        let key = ModelKey { name: name.to_vec(), frames: frames.to_vec() };
        if let Some(model) = self.models.get(&key) {
            return model.clone();
        }
        let model = ModelSource::find(&self.host, name)
            .ok()
            .and_then(|source| source.geometry(&self.host, frames))
            .unwrap_or_default();
        self.models.insert(key, model.clone());
        model
    }

    /// Each animation without a named model reuses the shared model. A
    /// missing named model contributes no tags. Turrets always belong to
    /// the shared model, and only part zero supplies the launch radius.
    pub fn geometry(&mut self, shared: &[u8], parts: [&[u8]; EE_DATA_GRAPHIC_STATES]) -> GraphicGeometry {
        self.for_graphic(shared, parts, &ee_data::tables::graphic_object_default())
    }

    pub fn for_graphic(
        &mut self,
        shared: &[u8],
        parts: [&[u8]; EE_DATA_GRAPHIC_STATES],
        fields: &ee_data::tables::EeDataGraphicObjectFields,
    ) -> GraphicGeometry {
        let (frames, slots) = crate::gfx::gobj_media::graphic_frames(fields, parts);
        let mut geometry = self.model(shared, &frames[EE_DATA_GRAPHIC_STATES]);
        for (slot, name) in parts.into_iter().enumerate() {
            if name.is_empty() || name == shared {
                continue;
            }
            // A named model is loaded on the first matching slot. Later
            // slots with the same name share its tag arrays.
            let first = parts.iter().position(|&part| part == name).unwrap();
            let map = if fields.mFrameCounts[first] > 4 && fields.mSharesFrames[first] {
                frames[slots[first] as usize].as_slice()
            } else {
                &[]
            };
            let model = self.model(name, map);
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

/// A texture on the path: `<name>.png` and its further frames `<name>@1.png`, ... (up to the first missing one),
/// decoded. A frame that does not decode is reported under the first file's name.
pub fn find_texture<H: OpenFormatHost>(host: &H, name: &[u8]) -> Result<PngTexture, FindError> {
    let mut first = name.to_vec();
    first.extend_from_slice(b".png");
    let frame = host.read(&first).ok_or(FindError::NotFound)?;
    let mut frames = vec![frame];
    for i in 1u32.. {
        let mut file = name.to_vec();
        file.extend_from_slice(format!("@{i}.png").as_bytes());
        let Some(frame) = host.read(&file) else { break };
        frames.push(frame);
    }
    let slices: Vec<&[u8]> = frames.iter().map(|f| f.as_slice()).collect();
    png_to_texture(&slices).map_err(|f| FindError::Invalid { file: first, problem: f.0 })
}

/// A file that does not decode stops the game with `<file>: <problem>` (`ESVerify`); the result is passed on.
fn verified<T>(result: Result<T, FindError>) -> Result<T, FindError> {
    if let Some(message) = result.as_ref().err().and_then(FindError::message) {
        ee_base::error::verify_bytes(b"openformats", 0, &message);
    }
    result
}

/// A model on the game's search path (`FSPath` handle), its meshes preloaded straight into the renderer's `MeshTable`
/// when the wgpu models pass is active (R4.1).
pub fn find_model_in_path(
    path: Option<&Mutex<FsPath>>,
    name: &[u8],
    shared: &[(u32, i32)],
) -> Result<CemModel, FindError> {
    let model = verified(find_model(&FsPathHost(path), name, shared))?;
    #[cfg(not(test))]
    crate::gx::ffi::with_active_renderer(|r| {
        r.preload_cem_model(&model, shared);
    });
    Ok(model)
}

/// Converts a decoded [`CemModel`] node into sim-owned [`CollisionModel`] data matching the original's
/// `GEModel::AllocateInternalData` + `StoreLoaded` (the model cache's store) bit-for-bit (vertex/triangle ordering, shared frames, materials, transforms, radii, boxes).
pub fn cem_to_collision_model(
    model: &CemModel,
    shared: &[(u32, i32)],
    has_parent: bool,
    sub_models: Vec<CollisionModelId>,
) -> Option<CollisionModel> {
    let counts = model.counts?;
    let polygon_count = counts.polygon;
    let vertex_count = counts.vertex;
    let material_count = counts.material;
    let frame_count = counts.frame;
    let lod_count = counts.lod;

    let mut center = Ge3DPoint::default();
    for (k, v) in model.center.iter().take(3).enumerate() {
        match k {
            0 => center.x = *v,
            1 => center.y = *v,
            _ => center.z = *v,
        }
    }

    let mut lod_indices = Vec::with_capacity(lod_count as usize);
    for i in 0..lod_count {
        let mut indices = if i == 0 { vec![0u16; polygon_count as usize * 3] } else { Vec::new() };
        if let Some(lod) = model.lods.get(i as usize) {
            if let Some(count) = lod.created {
                indices = vec![0u16; count as usize * 3];
            }
            if !indices.is_empty() {
                for (k, &idx) in lod.indices.iter().enumerate() {
                    if let Some(dst) = indices.get_mut(k) {
                        *dst = idx as u16;
                    }
                }
            }
        }
        lod_indices.push(indices);
    }

    let lods = lod_count as usize;
    let mut materials = Vec::with_capacity(material_count as usize);
    for i in 0..material_count {
        let mut mat = CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 0); lods] };
        if let Some(src) = model.materials.get(i as usize) {
            for (k, &value) in src.values.iter().enumerate() {
                if k == 0 {
                    continue;
                } else if k <= 2 * lods {
                    let lod = (k - 1) / 2;
                    if (k - 1) % 2 == 0 {
                        mat.lod_ranges[lod].0 = value;
                    } else {
                        mat.lod_ranges[lod].1 = value;
                    }
                } else if k == 2 * lods + 1 {
                    mat.vertex_start = value;
                }
            }
        }
        materials.push(mat);
    }

    let mut sorted = shared.to_vec();
    sorted.sort_by_key(|e| e.0);
    sorted.dedup_by_key(|e| e.0);

    let mut vertex_arrays: Vec<Vec<Ge3DPoint>> = Vec::new();
    let mut frame_slots: Vec<Option<usize>> = vec![None; frame_count as usize];
    for i in 0..frame_count {
        if sorted.binary_search_by_key(&i, |e| e.0).is_err() {
            let slot = vertex_arrays.len();
            vertex_arrays.push(vec![Ge3DPoint::default(); vertex_count as usize]);
            frame_slots[i as usize] = Some(slot);
        }
    }
    for &(i, offset) in &sorted {
        if i >= frame_count {
            continue;
        }
        let source = (offset as u32).wrapping_add(i);
        frame_slots[i as usize] = frame_slots.get(source as usize).copied().flatten();
    }

    let unit_box = GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0));
    let mut frames: Vec<CollisionFrame> = (0..frame_count as usize)
        .map(|i| CollisionFrame {
            internal_transform: GeTransformation::IDENTITY,
            radius: 0.0,
            bbox: unit_box,
            vertex_slot: frame_slots[i],
        })
        .collect();

    for i in 0..frame_count {
        let Some(frame) = model.frames.get(i as usize) else { continue };
        if let Some(radius) = frame.radius {
            frames[i as usize].radius = radius;
        }
        if let Some(Some(slot)) = frame_slots.get(frame.target as usize).copied() {
            let verts = &mut vertex_arrays[slot];
            for (k, point) in frame.points.iter().enumerate() {
                if let Some(dst) = verts.get_mut(k) {
                    *dst = *point;
                }
            }
        }
        let t = &mut frames[i as usize].internal_transform;
        for (k, value) in frame.transform.iter().take(16).enumerate() {
            t.m[k / 4][k % 4] = *value;
        }
        let b = &mut frames[i as usize].bbox;
        for (k, value) in frame.bbox.iter().take(6).enumerate() {
            match k {
                0 => b.bottom_left_front.x = *value,
                1 => b.bottom_left_front.y = *value,
                2 => b.bottom_left_front.z = *value,
                3 => b.top_right_back.x = *value,
                4 => b.top_right_back.y = *value,
                _ => b.top_right_back.z = *value,
            }
        }
        if frame.bbox.len() == 6 {
            b.width = b.top_right_back.x - b.bottom_left_front.x;
            b.height = b.top_right_back.z - b.bottom_left_front.z;
            b.depth = b.top_right_back.y - b.bottom_left_front.y;
        }
    }

    Some(CollisionModel { has_parent, center, lod_count, materials, lod_indices, vertex_arrays, frames, sub_models })
}

/// A texture on the game's search path (`FSPath`); no path finds nothing.
pub fn find_texture_in_path(path: Option<&Mutex<FsPath>>, name: &[u8]) -> Result<PngTexture, FindError> {
    verified(find_texture(&FsPathHost(path), name))
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
