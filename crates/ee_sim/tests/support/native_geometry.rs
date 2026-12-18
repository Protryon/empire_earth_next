//! Compile the gameplay portion of the model directory once per data set.
//! Worlds built from this snapshot need neither a renderer nor file access.
use ee_models::{geometry, model_store::SharedFrames, Geometry};
use ee_sim::{
    geom::{graphic::GraphicGeometry, model_info::ModelInfo},
    World,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub struct GeometryTable(BTreeMap<i32, GraphicGeometry>);

impl GeometryTable {
    pub fn read(root: &Path, graphics: &[u8], sound_rows: &[u8]) -> Self {
        let files = ModelFiles::new(&root.join("Models"));
        let mut models = BTreeMap::new();
        let mut rows = BTreeMap::new();
        World::new()
            .install_native_graphics(graphics, sound_rows, |names, fields| {
                let parts = std::array::from_fn(|i| names[3 + 2 * i].as_ref());
                let row = GraphicGeometry::assemble(&names[0], parts, fields, |name, frames| {
                    models
                        .entry((name.to_vec(), frames.to_vec()))
                        .or_insert_with(|| files.decode(name, frames).unwrap_or_default())
                        .clone()
                });
                assert!(rows.insert(fields.mMediaIndex, row).is_none(), "duplicate media index");
                GraphicGeometry::default()
            })
            .unwrap();
        assert!(models.values().any(|model| model.initial_radius.is_some()), "no model geometry installed");
        Self(rows)
    }

    pub fn get(&self, index: i32) -> GraphicGeometry {
        self.0[&index].clone()
    }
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

    fn decode(&self, name: &[u8], frames: &[(u32, i32)]) -> Option<GraphicGeometry> {
        let stem = std::str::from_utf8(name).ok()?.rsplit(['/', '\\']).next()?;
        if stem.is_empty() {
            return None;
        }
        let data = self.read(&format!("{stem}.glb")).or_else(|| self.read(&format!("{stem}.gltf")))?;
        let mut resolve = |uri: &[u8]| self.read(std::str::from_utf8(uri).ok()?);
        Some(match geometry(&data, Some(&mut resolve), SharedFrames(frames))? {
            Geometry::Model(model) => GraphicGeometry::from_model(&ModelInfo::from_cem(&model, frames)),
            Geometry::Radius(radius) => GraphicGeometry { initial_radius: Some(radius), ..Default::default() },
        })
    }
}
