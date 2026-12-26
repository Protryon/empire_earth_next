//! The model `GEModel::StoreLoaded` stores ('GEModel Load.cpp'): the counts, names, polygon lists, material ranges,
//! frames and sub-models, as the original's `.cem` chunk readers left them. The game's models are glTF files only
//! (docs/RUST_PLAN.md D9). The optional glTF decoder fills a [`CemModel`] for both simulation and rendering.
//!
//! The lists keep the reader's shape: a model the reader refused has no counts and stores nothing, and a material's
//! values come in the order the C++ sets them.

use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation, GeVector};

/// The polygon, vertex, tag point, material, frame, sub-model and LOD counts (`GEModel`'s members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub polygon: usize,
    pub vertex: usize,
    pub tag_point: usize,
    pub material: usize,
    pub frame: usize,
    pub sub_model: usize,
    pub lod: usize,
}

/// The frames a model shares with a neighbour (`ioTextures`, a `std::map<unsigned long, long>` from frame to offset),
/// sorted by frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct SharedFrames<'a>(pub &'a [(u32, i32)]);

impl SharedFrames<'_> {
    pub fn get(&self, frame: u32) -> Option<i32> {
        let first = self.0.partition_point(|&(key, _)| key < frame);
        self.0.get(first).filter(|&&(key, _)| key == frame).map(|&(_, offset)| offset)
    }
}

/// The named material tinted by the owner, even when it shares a texture with the model's body.
pub fn player_color_material(name: &[u8]) -> bool {
    name == b"player color"
}

/// One material: its name, texture index, each LOD's polygon start and length, its vertex range, and the texture
/// file name (`mTextureFilenames[i]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CemMaterial {
    pub name: Vec<u8>,
    pub texture_index: u32,
    /// Each LOD's (polygon start, polygon count), one per LOD of the model.
    pub lod_ranges: Vec<(u32, u32)>,
    pub vertex_start: u32,
    pub vertex_count: u32,
    pub texture_filename: Vec<u8>,
}

/// One LOD's polygons: the array LOD 0 gets from the allocation, a later LOD's from its count (`created`); the
/// vertex indices set, three per polygon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CemPolygons {
    pub created: Option<usize>,
    pub indices: Vec<u32>,
}

/// One frame. The vertices and tag points go into the arrays of frame `target` (the last frame for a frame the
/// model shares, where the original's `LoadFrameChunk` put them); the radius, transform and box are the frame's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CemFrame {
    pub radius: f32,
    pub target: usize,
    pub points: Vec<Ge3DPoint>,
    pub normals: Vec<GeVector>,
    pub uvs: Vec<[f32; 2]>,
    pub tag_points: Vec<Ge3DPoint>,
    pub transform: GeTransformation,
    /// The box's corners: bottom left front, top right back.
    pub bbox: [Ge3DPoint; 2],
}

impl CemFrame {
    /// `GEBoundingBox::Load`: the corners as read and their dimensions (no reordering, unlike `Define`).
    pub fn bounding_box(&self) -> GeBoundingBox {
        let [bottom_left_front, top_right_back] = self.bbox;
        GeBoundingBox {
            bottom_left_front,
            top_right_back,
            width: top_right_back.x - bottom_left_front.x,
            height: top_right_back.z - bottom_left_front.z,
            depth: top_right_back.y - bottom_left_front.y,
        }
    }
}

/// Why a model was not loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelError {
    /// The reader refused the model (no polygons, vertices, materials or frames, or a model after a refused
    /// sub-model in the same file): `kErrorFailed`.
    Refused,
}

impl ModelError {
    /// The original's status code (`kErrorFailed`, 9).
    pub fn status(self) -> i32 {
        match self {
            ModelError::Refused => 9,
        }
    }
}

/// A model as `GEModel::StoreLoaded` takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct CemModel {
    /// Whether the model loaded.
    pub result: Result<(), ModelError>,
    /// The counts the model's arrays are allocated with (`AllocateInternalData`); none for a refused model.
    pub counts: Option<Counts>,
    pub name: Vec<u8>,
    pub center: Ge3DPoint,
    pub lods: Vec<CemPolygons>,
    pub materials: Vec<CemMaterial>,
    pub tag_point_names: Vec<Vec<u8>>,
    pub frames: Vec<CemFrame>,
    /// The sub-models (each with its own result).
    pub sub_models: Vec<CemModel>,
}

impl CemModel {
    /// A model the reader refused: no counts, nothing stored.
    pub fn refused() -> Self {
        CemModel { result: Err(ModelError::Refused), ..CemModel::default() }
    }

    /// The load's status code (`kErrorOK` 0, else the error's).
    pub fn status(&self) -> i32 {
        self.result.map_or_else(ModelError::status, |()| 0)
    }
}

impl Default for CemModel {
    /// An empty model that loaded.
    fn default() -> Self {
        CemModel {
            result: Ok(()),
            counts: None,
            name: Vec::new(),
            center: Ge3DPoint::default(),
            lods: Vec::new(),
            materials: Vec::new(),
            tag_point_names: Vec::new(),
            frames: Vec::new(),
            sub_models: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_frames_are_looked_up_by_frame() {
        let entries = [(1, -1), (3, -1), (7, 2)];
        let s = SharedFrames(&entries);
        assert_eq!(s.get(1), Some(-1));
        assert_eq!(s.get(7), Some(2));
        assert_eq!(s.get(0), None);
        assert_eq!(s.get(4), None);
        assert_eq!(SharedFrames::default().get(0), None);
    }

    #[test]
    fn a_refused_model_stores_nothing() {
        let m = CemModel::refused();
        assert!(m.counts.is_none() && m.frames.is_empty() && m.sub_models.is_empty());
        assert_eq!(m.status(), 9);
        assert_eq!(CemModel::default().status(), 0);
    }
}
