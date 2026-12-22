//! A model -> glTF (docs/MODEL_FORMATS.md 4, tools/eemodel/gltf.py `export`): one `.glb`, with everything the game's
//! importer (`import.rs`) reads back. What only a viewer wants is left out: the animation that plays the frames, and a
//! moving model's transforms outside EE_model.

use crate::model_store::{CemMaterial, CemModel};
use ee_base::math::types::GeTransformation;
use ee_base::png::{fail, Failure};
use serde_json::{json, Value};

/// Z up (the game's) to Y up (glTF's).
const AXES: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
const FLOAT: u32 = 5126;
const UINT: u32 = 5125;
const FRAMES_PER_SECOND: f64 = 10.0;

#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    nodes: Vec<Value>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
    images: Vec<Value>,
    channels: Vec<Value>,
    samplers: Vec<Value>,
}

/// Adds `value` and gives its place.
fn add(list: &mut Vec<Value>, value: Value) -> usize {
    list.push(value);
    list.len() - 1
}

fn text(name: &[u8]) -> Result<&str, Failure> {
    std::str::from_utf8(name).or_else(|_| fail("a name that is not UTF-8"))
}

/// The game's row-major matrix as glTF's columns.
fn columns(t: &GeTransformation) -> [f32; 16] {
    std::array::from_fn(|i| t.m[i % 4][i / 4])
}

/// A 32-bit difference that added to `base` gives `value` exactly, if there is one near.
fn difference(base: f32, value: f32) -> Option<f32> {
    let near = (f64::from(value) - f64::from(base)) as f32;
    [0, 1, -1, 2, -2, 3, -3]
        .map(|step| f32::from_bits(near.to_bits().wrapping_add_signed(step)))
        .into_iter()
        .find(|&d| d.is_finite() && (f64::from(base) + f64::from(d)) as f32 == value)
}

impl Builder {
    fn view(&mut self, bytes: impl Iterator<Item = [u8; 4]>) -> usize {
        let start = self.bin.len();
        self.bin.extend(bytes.flatten());
        let view = json!({"buffer": 0, "byteOffset": start, "byteLength": self.bin.len() - start});
        add(&mut self.views, view)
    }

    /// `values`, `N` to an element.
    fn floats<const N: usize>(&mut self, values: &[[f32; N]]) -> usize {
        let view = self.view(values.iter().flatten().map(|v| v.to_le_bytes()));
        let kind = ["SCALAR", "VEC2", "VEC3"][N - 1];
        let limit = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
            (0..N).map(|c| values.iter().map(|v| v[c]).reduce(pick).unwrap_or_default()).collect()
        };
        let (min, max) = (limit(f32::min), limit(f32::max));
        let accessor = json!({"bufferView": view, "componentType": FLOAT, "count": values.len(), "type": kind,
            "min": min, "max": max});
        add(&mut self.accessors, accessor)
    }

    fn indices(&mut self, values: &[u32]) -> usize {
        let view = self.view(values.iter().map(|v| v.to_le_bytes()));
        let accessor = json!({"bufferView": view, "componentType": UINT, "count": values.len(), "type": "SCALAR"});
        add(&mut self.accessors, accessor)
    }

    fn material(&mut self, m: &CemMaterial) -> Result<usize, Failure> {
        let mut material = json!({"name": text(&m.name)?,
            "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 1.0}});
        if !m.texture_filename.is_empty() {
            let name = text(&m.texture_filename)?;
            let uri: String = name
                .bytes()
                .map(|b| match b {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'.' => char::from(b).to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect();
            let image = add(&mut self.images, json!({"name": name, "uri": format!("../Textures/{uri}.png")}));
            material["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": image });
        }
        if m.texture_index != 0 {
            material["extras"] = json!({"ee_textureIndex": m.texture_index});
        }
        Ok(add(&mut self.materials, material))
    }

    /// Adds the model's node, its mesh, its sub-models and its tag points, and gives the node's place.
    fn model(&mut self, m: &CemModel) -> Result<usize, Failure> {
        let name = text(&m.name)?;
        let node = add(&mut self.nodes, Value::Null);
        let Some((first, later)) = m.frames.split_first() else { return fail("a model without frames") };
        let points: Vec<_> = first.points.iter().map(|p| [p.x, p.y, p.z]).collect();
        let normals: Vec<_> = first.normals.iter().map(|n| [n.x, n.y, n.z]).collect();
        // each later frame as the difference to the first, and the values no difference gives back
        let mut targets = Vec::with_capacity(later.len());
        let mut fixes = Vec::with_capacity(later.len());
        for frame in later {
            let mut fix = (Vec::new(), Vec::new());
            let mut differ = |base: &[[f32; 3]], values: Vec<[f32; 3]>, offset: usize| -> Vec<[f32; 3]> {
                let mut one = |vertex: usize, c: usize| {
                    let value = values[vertex][c];
                    difference(base[vertex][c], value).unwrap_or_else(|| {
                        fix.0.push((6 * vertex + offset + c) as u32);
                        fix.1.push(value);
                        0.0
                    })
                };
                (0..values.len()).map(|vertex| std::array::from_fn(|c| one(vertex, c))).collect()
            };
            let moved = differ(&points, frame.points.iter().map(|p| [p.x, p.y, p.z]).collect(), 0);
            let turned = differ(&normals, frame.normals.iter().map(|n| [n.x, n.y, n.z]).collect(), 3);
            targets.push((moved, turned));
            fixes.push(self.fix(fix, 6 * points.len()));
        }

        let mut extension = json!({
            "center": [m.center.x, m.center.y, m.center.z],
            "radii": m.frames.iter().map(|f| f.radius).collect::<Vec<_>>(),
            "vertexStarts": m.materials.iter().map(|m| m.vertex_start).collect::<Vec<_>>(),
        });
        if fixes.iter().any(|fix| !fix.is_null()) {
            extension["frameFixes"] = Value::Array(fixes);
        }
        let Some((lod0, lods)) = m.lods.split_first() else { return fail("a model without polygons") };
        let ranges = |lod: usize| m.materials.iter().map(|m| m.lod_ranges[lod]).collect::<Vec<_>>();
        let mut end = 0;
        let in_order = ranges(0).into_iter().all(|(start, count)| {
            let follows = start == end;
            end = start.saturating_add(count);
            follows
        });
        if !in_order {
            extension["lod0Ranges"] = json!(ranges(0));
        }
        let polygons = m.counts.map_or(0, |c| c.polygon);
        if polygons != end as usize {
            extension["polygonCount"] = json!(polygons);
        }
        if !lods.is_empty() {
            let mut list = Vec::with_capacity(lods.len());
            for (i, lod) in lods.iter().enumerate() {
                let mut value = json!({"ranges": ranges(i + 1)});
                if !lod.indices.is_empty() {
                    value["indices"] = json!(self.indices(&lod.indices));
                }
                list.push(value);
            }
            extension["lods"] = Value::Array(list);
        }

        let mut primitives = Vec::with_capacity(m.materials.len());
        for material in &m.materials {
            let (start, count) = (material.vertex_start as usize, material.vertex_count as usize);
            let vertices = start..start.saturating_add(count);
            let (from, triangles) = (3 * material.lod_ranges[0].0 as usize, 3 * material.lod_ranges[0].1 as usize);
            let (Some(points), Some(indices)) =
                (points.get(vertices.clone()), lod0.indices.get(from..from.saturating_add(triangles)))
            else {
                return fail("a material past the model's vertices or polygons");
            };
            let mut primitive = json!({
                "attributes": {
                    "POSITION": self.floats(points),
                    "NORMAL": self.floats(&normals[vertices.clone()]),
                    "TEXCOORD_0": self.floats(&first.uvs[vertices.clone()]),
                },
                "indices": self.indices(indices),
                "material": self.material(material)?,
                "mode": 4,
            });
            if !targets.is_empty() {
                let of = |(moved, turned): &(Vec<_>, Vec<_>)| {
                    json!({"POSITION": self.floats(&moved[vertices.clone()]),
                        "NORMAL": self.floats(&turned[vertices.clone()])})
                };
                primitive["targets"] = targets.iter().map(of).collect();
            }
            primitives.push(primitive);
        }
        let mesh = add(&mut self.meshes, json!({"name": name, "primitives": primitives}));

        let transforms: Vec<_> = m.frames.iter().map(|f| columns(&f.transform)).collect();
        let mut value = json!({"name": name, "mesh": mesh});
        if transforms.iter().any(|t| *t != transforms[0]) {
            extension["transforms"] = json!(transforms);
        } else {
            value["matrix"] = json!(transforms[0]);
        }
        value["extensions"] = json!({ "EE_model": extension });
        let mut children = Vec::with_capacity(m.sub_models.len() + m.tag_point_names.len());
        for sub_model in &m.sub_models {
            children.push(self.model(sub_model)?);
        }
        for (i, tag) in m.tag_point_names.iter().enumerate() {
            let places: Vec<_> = m.frames.iter().map(|f| f.tag_points[i]).map(|p| [p.x, p.y, p.z]).collect();
            let tag = add(&mut self.nodes, json!({"name": text(tag)?, "translation": places[0]}));
            if places.iter().any(|p| *p != places[0]) {
                self.moves(tag, &places);
            }
            children.push(tag);
        }
        if !children.is_empty() {
            value["children"] = json!(children);
        }
        self.nodes[node] = value;
        Ok(node)
    }

    /// One frame's values that no difference gives back, as a sparse accessor over all its values.
    fn fix(&mut self, (places, values): (Vec<u32>, Vec<f32>), count: usize) -> Value {
        if places.is_empty() {
            return Value::Null;
        }
        let indices = self.view(places.iter().map(|v| v.to_le_bytes()));
        let values = self.view(values.iter().map(|v| v.to_le_bytes()));
        let accessor = json!({"componentType": FLOAT, "count": count, "type": "SCALAR", "sparse": {
            "count": places.len(),
            "indices": {"bufferView": indices, "componentType": UINT},
            "values": {"bufferView": values},
        }});
        json!(add(&mut self.accessors, accessor))
    }

    /// A tag point's place in each frame.
    fn moves(&mut self, node: usize, places: &[[f32; 3]]) {
        let times: Vec<_> = (0..places.len()).map(|i| [(i as f64 / FRAMES_PER_SECOND) as f32]).collect();
        let sampler = json!({"input": self.floats(&times), "output": self.floats(places), "interpolation": "STEP"});
        let sampler = add(&mut self.samplers, sampler);
        self.channels.push(json!({"sampler": sampler, "target": {"node": node, "path": "translation"}}));
    }
}

/// The model as a `.glb` file.
pub(crate) fn glb(model: &CemModel) -> Result<Vec<u8>, Failure> {
    let mut b = Builder::default();
    b.nodes.push(json!({"name": "EE axes (Z up)", "matrix": AXES, "children": [1]}));
    b.model(model)?;
    let mut document = json!({
        "asset": {"version": "2.0", "generator": "empire_earth_next ee_models"},
        "extensionsUsed": ["EE_model"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": b.nodes,
        "meshes": b.meshes,
        "materials": b.materials,
        "accessors": b.accessors,
        "bufferViews": b.views,
        "buffers": [{"byteLength": b.bin.len()}],
    });
    if !b.images.is_empty() {
        document["textures"] = (0..b.images.len()).map(|i| json!({ "source": i })).collect();
        document["images"] = Value::Array(b.images);
    }
    if !b.channels.is_empty() {
        document["animations"] = json!([{"name": "frames", "channels": b.channels, "samplers": b.samplers}]);
    }
    let mut text = document.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let size = 12 + 8 + text.len() + 8 + b.bin.len();
    let Ok(size) = u32::try_from(size) else { return fail("a model of more than 4 GB") };
    let mut file = Vec::with_capacity(size as usize);
    file.extend_from_slice(b"glTF");
    file.extend([2, size, text.len() as u32].iter().flat_map(|w| w.to_le_bytes()));
    file.extend_from_slice(b"JSON");
    file.extend_from_slice(&text);
    file.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    file.extend_from_slice(b"BIN\0");
    file.extend_from_slice(&b.bin);
    Ok(file)
}
