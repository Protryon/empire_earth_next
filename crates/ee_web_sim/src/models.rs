//! The match already needs the collision models. Decode their visual tracks
//! on first sight, outside simulation ticks, without a second network request.
use ee_base::math::types::GeTransformation;
use ee_models::model_store::{CemModel, SharedFrames};
use ee_web_api::{Material, Model, Response};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub fn names(files: &[Box<[u8]>], anim: usize) -> (String, String) {
    fn stem(input: &[u8]) -> String {
        let file = std::str::from_utf8(input)
            .unwrap_or_default()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        file.strip_suffix(".sst").unwrap_or(&file).to_string()
    }
    let variant = |slot: usize, base: usize| {
        let value = files.get(slot).filter(|n| !n.is_empty()).unwrap_or(&files[base]);
        stem(value)
    };
    let first = anim.saturating_mul(2);
    (variant(first.saturating_add(3), 0), variant(first.saturating_add(2), 1))
}

pub struct Library {
    files: BTreeMap<String, PathBuf>,
    sent: BTreeSet<String>,
    pub bytes: Vec<u8>,
}

impl Library {
    pub fn new(dir: &Path) -> Result<Self, String> {
        let mut files = BTreeMap::new();
        for item in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let file = item.map_err(|e| e.to_string())?;
            files.insert(file.file_name().to_string_lossy().to_ascii_lowercase(), file.path());
        }
        Ok(Self { files, sent: BTreeSet::new(), bytes: Vec::new() })
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.files.get(&name.to_ascii_lowercase())?).ok()
    }

    fn decode(&self, name: &str) -> Option<CemModel> {
        let data = self.read(&format!("{name}.glb")).or_else(|| self.read(&format!("{name}.gltf")))?;
        let mut resolve = |uri: &[u8]| self.read(std::str::from_utf8(uri).ok()?);
        ee_models::gltf_to_model(&data, Some(&mut resolve), SharedFrames(&[])).ok()
    }

    pub fn visible(&mut self, response: &mut Response) {
        self.add(response.frame.actors.iter(), &mut response.models);
    }

    /// Models seen first as a placement preview use the same binary
    /// stream and cache as units that are already in the world.
    pub fn add<'a>(&mut self, actors: impl Iterator<Item = &'a ee_web_api::Actor>, models: &mut Vec<Model>) {
        self.bytes.clear();
        for actor in actors {
            if self.bytes.len() > 4 << 20 || models.len() >= 8 {
                break;
            }
            if actor.mesh.is_empty() || !self.sent.insert(actor.mesh.clone()) {
                continue;
            }
            let start = self.bytes.len();
            if let Some(model) = self.decode(&actor.mesh).and_then(|m| encode(&m, &actor.mesh, &mut self.bytes)) {
                models.push(model);
            } else {
                self.bytes.truncate(start);
            }
        }
    }
}

fn indices(model: &CemModel, base: &mut u32, materials: &mut Vec<Material>, bytes: &mut Vec<u8>) -> Option<()> {
    for material in &model.materials {
        let Some(&(start, len)) = material.lod_ranges.first() else { continue };
        if len == 0 {
            continue;
        }
        let first = start as usize * 3;
        let count = len * 3;
        for &index in model.lods.first()?.indices.get(first..first + count as usize)? {
            let slot = material.vertex_start.checked_add(index)?;
            if slot as usize >= model.counts?.vertex {
                return None;
            }
            bytes.extend((*base + slot).to_le_bytes());
        }
        materials.push(Material {
            texture: material.texture_index,
            count,
            player_color: ee_models::model_store::player_color_material(&material.name),
        });
    }
    *base += model.counts?.vertex as u32;
    for child in &model.sub_models {
        if child.counts.is_some() {
            indices(child, base, materials, bytes)?;
        }
    }
    Some(())
}

fn vertices(model: &CemModel, index: usize, parent: GeTransformation, bytes: &mut Vec<u8>) -> Option<()> {
    let frame = model.frames.get(index).or_else(|| model.frames.first())?;
    let transform = parent.compose(&frame.transform);
    let buffer = model.frames.get(frame.target)?;
    for i in 0..model.counts?.vertex {
        let p = transform.apply_point(*buffer.points.get(i)?);
        let n = transform.apply_vector(*buffer.normals.get(i)?);
        let [u, v] = *buffer.uvs.get(i)?;
        for word in [p.x, p.y, p.z, n.x, n.y, n.z, u, v] {
            bytes.extend(word.to_le_bytes());
        }
    }
    for child in &model.sub_models {
        if child.counts.is_some() {
            vertices(child, index, transform, bytes)?;
        }
    }
    Some(())
}

fn encode(model: &CemModel, name: &str, bytes: &mut Vec<u8>) -> Option<Model> {
    let mut materials = Vec::new();
    let mut count = 0;
    indices(model, &mut count, &mut materials, bytes)?;
    if count == 0 || materials.is_empty() || model.frames.is_empty() {
        return None;
    }
    for index in 0..model.frames.len() {
        vertices(model, index, GeTransformation::IDENTITY, bytes)?;
    }
    Some(Model { name: name.to_string(), vertices: count, frames: model.frames.len() as u32, materials })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_can_share_either_file() {
        let files = [&b"models\\Man"[..], b"textures\\MANt.sst", b"textures\\MineT.sst", b"", b"", b"models\\Run"]
            .map(Box::from);
        assert_eq!(names(&files, 0), ("man".into(), "minet".into()));
        assert_eq!(names(&files, 1), ("run".into(), "mant".into()));
        assert_eq!(names(&files, usize::MAX), ("man".into(), "mant".into()));
    }
}
