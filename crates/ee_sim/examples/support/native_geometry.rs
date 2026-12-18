//! Compile the gameplay portion of the model directory once per data set.
//! Worlds built from this snapshot need neither a renderer nor file access.
use ee_models::{geometry, model_store::SharedFrames, Geometry};
use ee_sim::{
    geom::model_library::ModelTree,
    units::world_save::{NativeGraphics, NativeModel},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub fn read(root: &Path, graphics: &[u8], sound_rows: &[u8]) -> NativeGraphics {
    let files = ModelFiles::new(&root.join("Models"));
    let result = NativeGraphics::read(graphics, sound_rows, |name, frames| files.decode(name, frames)).unwrap();
    assert!(result.model_count() > 0, "no model geometry installed");
    result
}

// The shipped database uses Windows paths and the fixture can run on a
// case-sensitive filesystem. Resolve names only within this model directory.
struct ModelFiles(BTreeMap<String, PathBuf>);

impl ModelFiles {
    fn new(dir: &Path) -> Self {
        let mut files = BTreeMap::new();
        for item in fs::read_dir(dir).unwrap() {
            let entry = item.unwrap();
            let key = entry.file_name().into_string().unwrap().to_ascii_lowercase();
            assert!(files.insert(key, entry.path()).is_none(), "ambiguous model filename");
        }
        Self(files)
    }

    fn read(&self, file: &str) -> Option<Vec<u8>> {
        let path = self.0.get(&file.to_ascii_lowercase())?;
        Some(fs::read(path).unwrap())
    }

    fn decode(&self, name: &[u8], frames: &[(u32, i32)]) -> Option<NativeModel> {
        let stem = std::str::from_utf8(name).ok()?.rsplit(['/', '\\']).next()?;
        if stem.is_empty() {
            return None;
        }
        let data = self.read(&format!("{stem}.glb")).or_else(|| self.read(&format!("{stem}.gltf")))?;
        let mut resolve = |uri: &[u8]| self.read(std::str::from_utf8(uri).ok()?);
        Some(match geometry(&data, Some(&mut resolve), SharedFrames(frames))? {
            Geometry::Model(model) => NativeModel::Mesh(ModelTree::from_cem(&model, frames)),
            Geometry::Radius(radius) => NativeModel::Radius(radius),
        })
    }
}
