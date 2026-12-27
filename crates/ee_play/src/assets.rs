//! Owned display data. No renderer or controller borrows the simulation.
use crate::stream::Entry;
use ee_match_api::{Actor, Material, Model};
use serde::Deserialize;
use std::collections::HashMap;

/// New media catalogs carry game string IDs. Older ones and data rows
/// without a string resource supply their own display text.
fn display_name<'de, D: serde::Deserializer<'de>>(source: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Label {
        Id(u16),
        Text(String),
    }
    Ok(match Label::deserialize(source)? {
        Label::Id(id) => ee_base::util::strings::resource_string(id).unwrap_or_default().to_owned(),
        Label::Text(text) => text,
    })
}

#[derive(Deserialize, Default)]
pub struct Object {
    #[serde(deserialize_with = "display_name")]
    pub name: String,
    pub icon: Option<i32>,
    pub family: String,
    pub tiles: u32,
    pub building: bool,
    pub mobile: bool,
    pub select: String,
    pub confirm: String,
    pub create: String,
}

#[derive(Deserialize)]
pub struct Technology {
    #[serde(deserialize_with = "display_name")]
    pub name: String,
    pub icon: Option<i32>,
    pub button: bool,
    #[serde(default)]
    pub hotkey: u32,
}

/// One non-looping sound from dbsounds. The file key is a digest, while
/// the desktop sound manager looks up the corresponding local row.
#[derive(Clone, Copy, serde::Serialize, Deserialize)]
pub struct Sample {
    pub row: u32,
    pub limit: u32,
    pub volume: u32,
}

impl Default for Sample {
    fn default() -> Self {
        // Catalogs issued before sound rows had a single fixed gain.
        Self { row: 0, limit: 1, volume: 38 }
    }
}

#[derive(Deserialize, Default)]
pub struct Assets {
    #[serde(default)]
    pub sounds: HashMap<String, Sample>,
    pub objects: HashMap<u16, Object>,
    pub tech: HashMap<u32, Technology>,
    #[serde(default)]
    pub buttons: HashMap<u32, u32>,
    pub images: HashMap<String, Entry>,
    #[serde(skip)]
    fallback: Object,
}

impl Assets {
    pub fn class(&self, class: u16) -> &Object {
        self.objects.get(&class).unwrap_or(&self.fallback)
    }
    pub fn object(&self, actor: &Actor) -> &Object {
        self.class(actor.class)
    }
}

pub struct Mesh {
    pub vertices: usize,
    pub materials: Vec<Material>,
    pub indices: Vec<u32>,
    pub frames: Vec<[f32; 8]>,
    pub height: f32,
}

impl Mesh {
    pub fn pose(&self, frame: u32) -> &[[f32; 8]] {
        let offset = frame as usize % (self.frames.len() / self.vertices) * self.vertices;
        &self.frames[offset..offset + self.vertices]
    }
}

fn take<'a>(bytes: &mut &'a [u8], count: usize, stride: usize) -> Result<&'a [u8], &'static str> {
    let size = count.checked_mul(stride).ok_or("Model size overflow")?;
    let (data, rest) = bytes.split_at_checked(size).ok_or("Truncated model")?;
    *bytes = rest;
    Ok(data)
}

pub fn unpack(models: Vec<Model>, mut bytes: &[u8], out: &mut HashMap<String, Mesh>) -> Result<(), &'static str> {
    for Model { name, vertices, frames, materials } in models {
        if vertices == 0 || frames == 0 {
            return Err("Empty model");
        }
        let count =
            materials.iter().try_fold(0usize, |n, m| n.checked_add(m.count as usize)).ok_or("Bad mesh length")?;
        let indices =
            take(&mut bytes, count, 4)?.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect::<Vec<_>>();
        if indices.iter().any(|&i| i >= vertices) || materials.iter().any(|m| !m.count.is_multiple_of(3)) {
            return Err("Invalid model triangles");
        }
        let vertex_count = (vertices as usize).checked_mul(frames as usize).ok_or("Bad frame count")?;
        let frames = take(&mut bytes, vertex_count, 32)?
            .as_chunks::<32>()
            .0
            .iter()
            .map(|v| std::array::from_fn(|i| f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap())))
            .collect::<Vec<_>>();
        let height = frames[..vertices as usize].iter().map(|v| v[2]).fold(0.0, f32::max);
        out.insert(name, Mesh { vertices: vertices as usize, materials, indices, frames, height });
    }
    if !bytes.is_empty() {
        return Err("Trailing model data");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mesh_frames_are_distinct_and_bounded() {
        let model = || Model {
            name: "test".to_string(),
            vertices: 1,
            frames: 2,
            materials: vec![Material { texture: 0, count: 3, player_color: false }],
        };
        let mut models = HashMap::new();
        let mut bytes = vec![0; 12 + 64];
        bytes[44..48].copy_from_slice(&2.5f32.to_le_bytes());
        unpack(vec![model()], &bytes, &mut models).unwrap();
        assert_eq!(models["test"].pose(3)[0][0], 2.5);
        assert!(unpack(vec![model()], &bytes[..75], &mut models).is_err());
        bytes[0] = 2;
        assert!(unpack(vec![model()], &bytes, &mut models).is_err());
    }
}
