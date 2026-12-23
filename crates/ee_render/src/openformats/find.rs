//! The game's models and textures on the data path (R4.3, fifteenth part; GEOpenFormatsFile.cpp before): a model's
//! `<name>.glb`, else `<name>.gltf` with its external buffers, and a texture's `<name>.png` with its further frames
//! `<name>@1.png`, `<name>@2.png`, ... (up to the first missing one), read whole and decoded here (`gltf_to_model`,
//! `png_to_texture`). The path's own order applies among the files found. A file that does not decode stops the game
//! with its name and the problem (`ESVerify`).

use crate::openformats::gltf_to_model;
use ee_base::fs::path_obj::{FoundFile, FsPath};
use ee_base::png::{png_to_picture, png_to_texture, Failure, PngTexture};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use ee_sim::geom::catalog::{CatalogBuilder, ModelCatalog};
use ee_sim::geom::graphic::{GraphicGeometry, ModelKey};
use ee_sim::geom::model_info::ModelInfo;
use ee_sim::geom::model_store::{CemModel, SharedFrames};
use ee_sim::geom::model_tree::ModelTree;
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

    fn geometry(
        self,
        host: &impl OpenFormatHost,
        shared: &[(u32, i32)],
        keep: impl FnOnce(&CemModel),
    ) -> Option<GraphicGeometry> {
        let directory = directory_of(&self.file);
        let mut fetch = |uri: &[u8]| {
            let mut buffer = directory.to_vec();
            buffer.extend(uri.iter().map(|&b| if b == b'/' { b'\\' } else { b }));
            host.read(&buffer)
        };
        match ee_models::geometry(&self.source, Some(&mut fetch), SharedFrames(shared))? {
            ee_models::Geometry::Model(model) => {
                keep(&model);
                Some(GraphicGeometry::from_model(&ModelInfo::from_cem(&model, shared)))
            }
            ee_models::Geometry::Radius(radius) => {
                Some(GraphicGeometry { initial_radius: Some(radius), ..Default::default() })
            }
        }
    }
}

/// One graphic table's model geometry. Normal media loads retain their
/// existing error reporting for invalid files if the game requests them.
pub struct GraphicDefinitions<H> {
    host: H,
    models: std::collections::BTreeMap<ModelKey, GraphicGeometry>,
    catalog: Option<CatalogBuilder>,
}

impl<H: OpenFormatHost> GraphicDefinitions<H> {
    pub fn new(host: H) -> Self {
        Self { host, models: Default::default(), catalog: None }
    }

    /// Keep every decoded model for [`Self::finish_catalog`].
    pub fn with_catalog(host: H) -> Self {
        Self { catalog: Some(Default::default()), ..Self::new(host) }
    }

    /// The geometry of the row at `index` of the graphic table, which joins the catalog.
    pub fn for_row(
        &mut self,
        index: usize,
        shared: &[u8],
        parts: [&[u8]; EE_DATA_GRAPHIC_STATES],
        fields: &ee_data::tables::EeDataGraphicObjectFields,
    ) -> GraphicGeometry {
        if let Some(catalog) = &mut self.catalog {
            catalog.add_row(index, shared, parts, fields);
        }
        if fields.mMediaIndex == 0 {
            return GraphicGeometry::default();
        }
        self.for_graphic(shared, parts, fields)
    }

    pub fn finish_catalog(self) -> ModelCatalog {
        self.catalog.unwrap_or_default().finish()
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
            .and_then(|source| {
                source.geometry(&self.host, frames, |model| {
                    if let Some(catalog) = &mut self.catalog {
                        catalog.add_model(key.clone(), ModelTree::from_cem(model, frames));
                    }
                })
            })
            .unwrap_or_default();
        self.models.insert(key, model.clone());
        model
    }

    pub fn geometry(&mut self, shared: &[u8], parts: [&[u8]; EE_DATA_GRAPHIC_STATES]) -> GraphicGeometry {
        self.for_graphic(shared, parts, &ee_data::tables::graphic_object_default())
    }

    pub fn for_graphic(
        &mut self,
        shared: &[u8],
        parts: [&[u8]; EE_DATA_GRAPHIC_STATES],
        fields: &ee_data::tables::EeDataGraphicObjectFields,
    ) -> GraphicGeometry {
        GraphicGeometry::assemble(shared, parts, fields, |name, frames| self.model(name, frames))
    }
}

/// A texture on the path: `<name>.png` and its further frames `<name>@1.png`, ... (up to the first that is
/// missing or empty: a mod's picture ends its frames with an empty file, so that those of a longer one behind it on
/// the path do not follow), decoded. A frame that does not decode is reported under the first file's name.
pub fn find_texture<H: OpenFormatHost>(host: &H, name: &[u8]) -> Result<PngTexture, FindError> {
    let mut first = name.to_vec();
    first.extend_from_slice(b".png");
    let frame = host.read(&first).ok_or(FindError::NotFound)?;
    let mut frames = vec![frame];
    for i in 1u32.. {
        let mut file = name.to_vec();
        file.extend_from_slice(format!("@{i}.png").as_bytes());
        let Some(frame) = host.read(&file).filter(|f| !f.is_empty()) else { break };
        frames.push(frame);
    }
    let slices: Vec<&[u8]> = frames.iter().map(|f| f.as_slice()).collect();
    png_to_texture(&slices).map_err(|f| FindError::Invalid { file: first, problem: f.0 })
}

/// The picture `name` read as data (the colour palette, the volcano: never the texture pack's): `side` x `side` pixels,
/// 0xAARRGGBB, top row first; a smaller picture in the top left corner over zeros, a larger one refused.
pub fn find_data_picture<H: OpenFormatHost>(host: &H, name: &[u8], side: usize) -> Result<Vec<u32>, FindError> {
    let data = host.read(name).ok_or(FindError::NotFound)?;
    let invalid = |problem: Failure| FindError::Invalid { file: name.to_vec(), problem: problem.0 };
    let picture = png_to_picture(&data).map_err(invalid)?;
    let (width, height) = (picture.width as usize, picture.height as usize);
    if width > side || height > side {
        return Err(invalid(Failure(format!("{width} x {height} pixels, more than {side} x {side}").into_bytes())));
    }
    let mut pixels = vec![0; side * side];
    let rows = picture.bgra.as_chunks::<4>().0.chunks_exact(width.max(1));
    for (to, from) in pixels.chunks_exact_mut(side).zip(rows) {
        for (to, &bgra) in to.iter_mut().zip(from) {
            *to = u32::from_le_bytes(bgra);
        }
    }
    Ok(pixels)
}

/// A file that does not decode stops the game with `<file>: <problem>` (`ESVerify`); the result is passed on.
fn verified<T>(result: Result<T, FindError>) -> Result<T, FindError> {
    if let Some(message) = result.as_ref().err().and_then(FindError::message) {
        ee_base::error::verify_bytes(b"openformats", 0, &message);
    }
    result
}

/// A model on the game's search path (`FSPath` handle); the renderer uploads its meshes at its first draw.
pub fn find_model_in_path(
    path: Option<&Mutex<FsPath>>,
    name: &[u8],
    shared: &[(u32, i32)],
) -> Result<CemModel, FindError> {
    verified(find_model(&FsPathHost(path), name, shared))
}

pub use ee_sim::geom::model_tree::cem_to_collision_model;

/// A texture on the game's search path (`FSPath`); no path finds nothing.
/// Every read is reported to the texture pack's log (`renderer::texture_pack_log`): a `textures\<name>` the pack holds,
/// read while the pack is on, is a load that bypassed the pack.
pub fn find_texture_in_path(path: Option<&Mutex<FsPath>>, name: &[u8]) -> Result<PngTexture, FindError> {
    let found = verified(find_texture(&FsPathHost(path), name));
    if found.is_ok() {
        report_texture_read(path, name);
    }
    found
}

/// A picture without frames on the game's search path, by its file: a texture layer's. None: there is none, or it is no
/// PNG.
pub fn find_picture_in_path(path: Option<&Mutex<FsPath>>, file: &str) -> Option<ee_base::png::PngFrame> {
    let bytes = FsPathHost(path).read(file.as_bytes())?;
    png_to_texture(&[&bytes]).ok()?.frames.pop()
}

/// [`find_texture_in_path`]'s report to the texture pack's log.
fn report_texture_read(path: Option<&Mutex<FsPath>>, name: &[u8]) {
    use crate::renderer::texture_pack_log as log;
    const PACK: &[u8] = b"textures-4x\\";
    if name.len() > PACK.len() && name[..PACK.len()].eq_ignore_ascii_case(PACK) {
        log::packed("the search path", name);
    } else {
        log::original("the search path", name, |packed| {
            let mut file = packed.to_vec();
            file.extend_from_slice(b".png");
            FsPathHost(path).read(&file).is_some()
        });
    }
}

#[cfg(test)]
#[path = "find_tests.rs"]
pub(crate) mod tests;
