//! Models from outside as the `.glb` files the game keeps of them (`ee_mods`): any glTF, and the original game's
//! `.cem`, version 2.0 (docs/MODEL_FORMATS.md 2, tools/eemodel/cem.py), which the game itself does not read.

use crate::export::glb;
use crate::import::{gltf_to_model, Resolver};
use crate::model_store::{CemFrame, CemMaterial, CemModel, CemPolygons, Counts, SharedFrames};
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::plat_core::utf8::from_cp1252;
use ee_base::png::{fail, Failure};

/// The deepest a model may nest in others (the game's are two deep at most).
const MAX_DEPTH: usize = 64;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Result<&'a [u8], Failure> {
        let Some((taken, rest)) = self.0.split_at_checked(size) else { return fail("the file ends early") };
        self.0 = rest;
        Ok(taken)
    }

    /// `count` 32-bit words.
    fn words(&mut self, count: usize) -> Result<impl Iterator<Item = [u8; 4]> + 'a, Failure> {
        let Some(size) = count.checked_mul(4) else { return fail("the file ends early") };
        Ok(self.take(size)?.as_chunks::<4>().0.iter().copied())
    }

    fn u32(&mut self) -> Result<u32, Failure> {
        Ok(self.words(1)?.map(u32::from_le_bytes).sum())
    }

    fn count(&mut self) -> Result<usize, Failure> {
        Ok(self.u32()? as usize)
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], Failure> {
        let mut words = self.words(N)?.map(f32::from_le_bytes);
        Ok(std::array::from_fn(|_| words.next().unwrap_or_default()))
    }

    fn point(&mut self) -> Result<Ge3DPoint, Failure> {
        let [x, y, z] = self.floats()?;
        Ok(Ge3DPoint { x, y, z })
    }

    /// A string up to its first NUL, as UTF-8 (the file's is Windows-1252).
    fn string(&mut self) -> Result<Vec<u8>, Failure> {
        let size = self.count()?;
        let text = self.take(size)?;
        Ok(from_cp1252(text.split(|&b| b == 0).next().unwrap_or_default()))
    }
}

/// A `.cem` file's model.
pub fn read(data: &[u8]) -> Result<CemModel, Failure> {
    read_model(&mut Reader(data), 1)
}

fn read_model(r: &mut Reader, depth: usize) -> Result<CemModel, Failure> {
    if depth > MAX_DEPTH {
        return fail("models nested too deep");
    }
    let (tag, version) = (r.take(4)?, r.take(4)?);
    if tag != b"SSMF" {
        return fail("not a .cem model");
    }
    if version[..2] != [2, 0] {
        return fail(&format!("version {}.{} of the .cem format: only 2.0 is read", version[0], version[2]));
    }
    let [polygon, vertex, tag_point, material, frame, sub_model, lod] = {
        let mut counts = [0; 7];
        for count in &mut counts {
            *count = r.count()?;
        }
        counts
    };
    if [polygon, vertex, material, frame].contains(&0) {
        return fail("a model without polygons, vertices, materials or frames");
    }
    let mut m = CemModel {
        counts: Some(Counts { polygon, vertex, tag_point, material, frame, sub_model, lod }),
        name: r.string()?,
        center: r.point()?,
        ..Default::default()
    };
    for i in 0..lod {
        let count = r.count()?;
        let Some(size) = count.checked_mul(3) else { return fail("the file ends early") };
        let indices = r.words(size)?.map(u32::from_le_bytes).collect();
        m.lods.push(CemPolygons { created: (i > 0).then_some(count), indices });
    }
    for _ in 0..material {
        let (name, texture_index) = (r.string()?, r.u32()?);
        let lod_ranges = (0..lod).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<_, Failure>>()?;
        m.materials.push(CemMaterial {
            name,
            texture_index,
            lod_ranges,
            vertex_start: r.u32()?,
            vertex_count: r.u32()?,
            texture_filename: r.string()?,
        });
    }
    for _ in 0..tag_point {
        m.tag_point_names.push(r.string()?);
    }
    for target in 0..frame {
        let mut f = CemFrame { radius: r.floats::<1>()?[0], target, ..Default::default() };
        for _ in 0..vertex {
            let [x, y, z, nx, ny, nz, u, v] = r.floats()?;
            f.points.push(Ge3DPoint { x, y, z });
            f.normals.push(GeVector { x: nx, y: ny, z: nz });
            f.uvs.push([u, v]);
        }
        for _ in 0..tag_point {
            f.tag_points.push(r.point()?);
        }
        let rows: [f32; 16] = r.floats()?;
        f.transform = GeTransformation { m: std::array::from_fn(|row| std::array::from_fn(|c| rows[row * 4 + c])) };
        f.bbox = [r.point()?, r.point()?];
        m.frames.push(f);
    }
    for _ in 0..sub_model {
        m.sub_models.push(read_model(r, depth + 1)?);
    }
    Ok(m)
}

/// A `.cem` file as a `.glb` that the game reads as the same model.
pub fn cem_to_glb(data: &[u8]) -> Result<Vec<u8>, Failure> {
    checked_glb(read(data)?)
}

/// A `.gltf` or `.glb` file as one `.glb` without other files; `resolve` finds its buffers.
pub fn gltf_to_glb(data: &[u8], resolve: &mut Resolver) -> Result<Vec<u8>, Failure> {
    checked_glb(gltf_to_model(data, Some(resolve), SharedFrames::default())?)
}

/// The model as a `.glb`, read back and compared.
fn checked_glb(mut model: CemModel) -> Result<Vec<u8>, Failure> {
    let file = glb(&model)?;
    let back = gltf_to_model(&file, None, SharedFrames::default())?;
    take_boxes(&mut model, &back);
    if let Some(part) = difference(&model, &back) {
        return fail(&format!("glTF cannot hold the model's {part} as they are"));
    }
    Ok(file)
}

/// The same numbers in every frame; a number that is none (the game's market has some) is the same as another.
fn same_frames(a: &CemModel, b: &CemModel) -> bool {
    let numbers = |m: &CemModel| -> Vec<f32> {
        let point = |p: &Ge3DPoint| [p.x, p.y, p.z];
        let mut all = point(&m.center).to_vec();
        for f in &m.frames {
            all.push(f.radius);
            all.extend(f.points.iter().chain(&f.tag_points).chain(&f.bbox).flat_map(point));
            all.extend(f.normals.iter().flat_map(|n| [n.x, n.y, n.z]));
            all.extend(f.uvs.iter().flatten());
            all.extend(f.transform.m.iter().flatten());
        }
        all
    };
    let (a, b) = (numbers(a), numbers(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a == b || (a.is_nan() && b.is_nan()))
}

/// The first part in which two models differ.
fn difference(a: &CemModel, b: &CemModel) -> Option<&'static str> {
    let parts = [
        (a.counts == b.counts, "counts"),
        (a.name == b.name && a.tag_point_names == b.tag_point_names, "names"),
        (a.lods == b.lods, "polygons"),
        (a.materials == b.materials, "materials"),
        (same_frames(a, b), "frames"),
    ];
    let own = parts.iter().find(|(same, _)| !same).map(|(_, part)| *part);
    own.or_else(|| a.sub_models.iter().zip(&b.sub_models).find_map(|(a, b)| difference(a, b)))
        .or_else(|| (a.sub_models.len() != b.sub_models.len()).then_some("parts"))
}

/// The boxes are not in a glTF: the game computes them from the vertices.
fn take_boxes(model: &mut CemModel, from: &CemModel) {
    for (frame, from) in model.frames.iter_mut().zip(&from.frames) {
        frame.bbox = from.bbox;
    }
    for (model, from) in model.sub_models.iter_mut().zip(&from.sub_models) {
        take_boxes(model, from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(out: &mut Vec<u8>, text: &[u8]) {
        out.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        out.extend_from_slice(text);
        out.push(0);
    }

    fn words(out: &mut Vec<u8>, words: &[u32]) {
        out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    }

    fn floats(out: &mut Vec<u8>, floats: &[f32]) {
        out.extend(floats.iter().flat_map(|f| f.to_le_bytes()));
    }

    /// Two materials that share a vertex, two frames that move in every way, two levels of detail, one tag point.
    fn model(sub_models: u32, moves: f32) -> Vec<u8> {
        let mut out = b"SSMF\x02\0\0\0".to_vec();
        words(&mut out, &[2, 4, 1, 2, 2, sub_models, 2]);
        string(&mut out, b"caf\xe9");
        floats(&mut out, &[0.1, -0.2, 0.3]);
        words(&mut out, &[2, 0, 1, 2, 0, 1, 0, 1, 0, 1, 2]);
        for (name, index, ranges, vertices) in [("a", 0, [0, 1, 0, 1], [0, 3]), ("b", 7, [1, 1, 1, 0], [2, 2])] {
            string(&mut out, name.as_bytes());
            words(&mut out, &[index]);
            words(&mut out, &ranges);
            words(&mut out, &vertices);
            string(&mut out, b"tex a");
        }
        string(&mut out, b"attack");
        for frame in [0.0, moves] {
            floats(&mut out, &[1.5 + frame]);
            for v in 0..4 {
                let v = v as f32;
                // (1e-9 to 1e9 has no difference in 32 bits that gives it back)
                let x = if frame != 0.0 && v == 1.0 { 1e-9 } else { v * 1e9 };
                floats(&mut out, &[x, v * 0.3 + frame, frame, 0.0, 0.6, -0.8 + frame / 7.0, 0.25 * v, 0.75]);
            }
            floats(&mut out, &[frame, 1.0, 2.0]);
            let mut transform = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            transform[3] = frame;
            floats(&mut out, &transform);
            floats(&mut out, &[0.0; 6]);
        }
        out
    }

    #[test]
    fn a_model_comes_back_from_its_gltf_as_it_was() {
        for moves in [0.0, 0.7] {
            let mut file = model(1, moves);
            file.extend(model(0, moves));
            let read = read(&file).unwrap();
            assert_eq!((read.name.as_slice(), read.materials[1].texture_index), ("café".as_bytes(), 7));
            assert_eq!((read.sub_models.len(), read.frames[1].tag_points[0].x), (1, moves));
            assert!(cem_to_glb(&file).is_ok(), "{:?}", cem_to_glb(&file).err());
        }
        // a texture coordinate that is no number stays one, but glTF has the same for every frame
        let mut file = model(0, 0.7);
        let last = file.len() - (24 + 64 + 12 + 4);
        for (at, holds) in [(last, false), (last - 232, true)] {
            file[at..][..4].copy_from_slice(&f32::NAN.to_le_bytes());
            assert_eq!(cem_to_glb(&file).is_ok(), holds);
        }
    }

    #[test]
    fn a_plain_gltf_becomes_one_file() {
        // as an editor writes it: Y up, no EE_model, its buffer in a file
        let text = br#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],
            "nodes":[{"name":"bear","mesh":0,"children":[1]},{"name":"attack","translation":[1,2,3]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
                {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],
            "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}],
            "buffers":[{"byteLength":42,"uri":"my%20bear.bin"}]}"#;
        let mut buffer = Vec::new();
        floats(&mut buffer, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        buffer.extend([0, 0, 1, 0, 2, 0]);
        let mut resolve = |name: &[u8]| (name == b"my bear.bin").then(|| buffer.clone());
        let want = gltf_to_model(text, Some(&mut resolve), SharedFrames::default()).unwrap();
        let file = gltf_to_glb(text, &mut resolve).unwrap();
        let back = gltf_to_model(&file, None, SharedFrames::default()).unwrap();
        assert_eq!((&back, back.tag_point_names[0].as_slice()), (&want, &b"attack"[..]));
        let missing = gltf_to_glb(text, &mut |_: &[u8]| None).unwrap_err();
        assert_eq!(missing.0, b"buffer \"my bear.bin\" not found");
    }

    #[test]
    fn what_is_no_model_is_refused() {
        let file = model(0, 0.0);
        for end in 0..file.len() {
            assert!(read(&file[..end]).is_err(), "cut at {end}");
        }
        let edited = |at: usize, byte: u8| {
            let mut file = file.clone();
            file[at] = byte;
            String::from_utf8(read(&file).unwrap_err().0).unwrap()
        };
        assert_eq!(edited(0, b'X'), "not a .cem model");
        assert_eq!(edited(4, 1), "version 1.0 of the .cem format: only 2.0 is read");
        assert_eq!(edited(8, 0), "a model without polygons, vertices, materials or frames");
        assert_eq!(edited(15, 0xff), "the file ends early");
    }

    #[test]
    fn a_model_gltf_cannot_hold_is_refused() {
        let mut file = model(0, 0.0);
        let radius = file.len() - 2 * (4 + 4 * 32 + 12 + 64 + 24);
        file[radius..radius + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(cem_to_glb(&file).unwrap_err().0, b"glTF cannot hold the model's frames as they are");
    }
}
