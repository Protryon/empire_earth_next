//! The game's models and textures on the data path (R4.3, fifteenth part; GEOpenFormatsFile.cpp before): a model's
//! `<name>.glb`, else `<name>.gltf` with its external buffers, and a texture's `<name>.png` with its further frames
//! `<name>@1.png`, `<name>@2.png`, ... (up to the first missing one), read whole and decoded here (`gltf_to_model`,
//! `png_to_texture`). The path's own order applies among the files found. A file that does not decode stops the game
//! with its name and the problem (`ESVerify`).

use crate::openformats::gltf_to_model;
use ee_base::fs::path_obj::{FoundFile, FsPath};
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use ee_base::png::{png_to_texture, PngTexture};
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

    fn geometry(self, host: &impl OpenFormatHost) -> Option<GraphicGeometry> {
        let doc = super::document::parse(&self.source).ok()?;
        let root = super::import::root_node(&doc)?;
        // Most shared models declare radii and have no mounts. These need
        // neither external geometry buffers nor animation decoding.
        let has_mounts =
            doc.nodes.iter().any(|node| node.mesh != 0 && node.name.as_deref().is_some_and(is_turret_name));
        if !has_mounts {
            if let Some(radius) = super::import::declared_radius(&doc, root) {
                return Some(GraphicGeometry { initial_radius: Some(radius), ..Default::default() });
            }
        }
        drop(doc);
        // Shared frames remap vertices and tags only. The radius and transform
        // belong to the original frame even when its arrays are shared.
        let model = self.decode(host, &[]).ok()?;
        model.result.ok()?;
        Some(GraphicGeometry::from_model(&ModelInfo::from_cem(&model, &[])))
    }
}

/// One graphic table's model geometry. Normal media loads retain their
/// existing error reporting for invalid files if the game requests them.
pub struct GraphicDefinitions<H> {
    host: H,
    models: std::collections::BTreeMap<Vec<u8>, GraphicGeometry>,
}

impl<H: OpenFormatHost> GraphicDefinitions<H> {
    pub fn new(host: H) -> Self {
        Self { host, models: Default::default() }
    }

    fn model(&mut self, name: &[u8]) -> GraphicGeometry {
        if name.is_empty() {
            return GraphicGeometry::default();
        }
        if let Some(model) = self.models.get(name) {
            return model.clone();
        }
        let model =
            ModelSource::find(&self.host, name).ok().and_then(|source| source.geometry(&self.host)).unwrap_or_default();
        self.models.insert(name.to_vec(), model.clone());
        model
    }

    /// Part zero defaults to the shared model only when it has no name.
    /// Turrets always come from the shared model.
    pub fn geometry(&mut self, shared: &[u8], part_zero: &[u8]) -> GraphicGeometry {
        let mut geometry = self.model(shared);
        if !part_zero.is_empty() && part_zero != shared {
            geometry.initial_radius = self.model(part_zero).initial_radius;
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
    let center = model.center;

    let lod_indices = (0..counts.lod)
        .map(|i| {
            let lod = model.lods.get(i);
            let polygons = match lod.and_then(|lod| lod.created) {
                Some(count) => count,
                None if i == 0 => counts.polygon,
                None => 0,
            };
            let mut indices = vec![0u16; polygons * 3];
            for (dst, &index) in indices.iter_mut().zip(lod.map_or(&[][..], |lod| &lod.indices)) {
                *dst = index as u16;
            }
            indices
        })
        .collect();

    let materials = (0..counts.material)
        .map(|i| {
            let mut mat = CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 0); counts.lod] };
            if let Some(src) = model.materials.get(i) {
                for (range, &value) in mat.lod_ranges.iter_mut().zip(&src.lod_ranges) {
                    *range = value;
                }
                mat.vertex_start = src.vertex_start;
            }
            mat
        })
        .collect();

    let mut sorted = shared.to_vec();
    sorted.sort_by_key(|e| e.0);
    sorted.dedup_by_key(|e| e.0);

    let mut vertex_arrays: Vec<Vec<Ge3DPoint>> = Vec::new();
    let mut frame_slots: Vec<Option<usize>> = vec![None; counts.frame];
    for (i, slot) in frame_slots.iter_mut().enumerate() {
        if sorted.binary_search_by_key(&(i as u32), |e| e.0).is_err() {
            *slot = Some(vertex_arrays.len());
            vertex_arrays.push(vec![Ge3DPoint::default(); counts.vertex]);
        }
    }
    for &(i, offset) in &sorted {
        if i as usize >= counts.frame {
            continue;
        }
        let source = (offset as u32).wrapping_add(i);
        frame_slots[i as usize] = frame_slots.get(source as usize).copied().flatten();
    }

    let unit_box = GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0));
    let mut frames: Vec<CollisionFrame> = frame_slots
        .iter()
        .map(|&vertex_slot| CollisionFrame {
            internal_transform: GeTransformation::IDENTITY,
            radius: 0.0,
            bbox: unit_box,
            vertex_slot,
        })
        .collect();

    for (i, frame) in model.frames.iter().enumerate().take(counts.frame) {
        if let Some(Some(slot)) = frame_slots.get(frame.target).copied() {
            for (dst, point) in vertex_arrays[slot].iter_mut().zip(&frame.points) {
                *dst = *point;
            }
        }
        frames[i] = CollisionFrame {
            internal_transform: frame.transform,
            radius: frame.radius,
            bbox: frame.bounding_box(),
            vertex_slot: frames[i].vertex_slot,
        };
    }

    // the collision store keeps the GE's 32-bit level count
    let lod_count = counts.lod as u32;
    Some(CollisionModel { has_parent, center, lod_count, materials, lod_indices, vertex_arrays, frames, sub_models })
}

/// A texture on the game's search path (`FSPath`); no path finds nothing.
pub fn find_texture_in_path(path: Option<&Mutex<FsPath>>, name: &[u8]) -> Result<PngTexture, FindError> {
    verified(find_texture(&FsPathHost(path), name))
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
