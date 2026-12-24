//! `UpdateVisibleTerrain`'s plan, `GEViewport`'s math and `GEPhysicalModel::Intersects(viewport)` against golden
//! values from the real C++ (`terrain_visible_golden.txt`). It sits beside `terrain_visible.rs`, whose plan is most of
//! its cases; its viewport and model sections run ee_sim's `geom::viewport` and `geom::visibility` over the same
//! stream, which ee_sim cannot replay without the renderer. A scratch driver (`build/visible_golden`, PORT_LEARNINGS "R4.3,
//! fifth part") compiled the unmodified `GETerrainMesh.cpp` and `GEViewport.cpp` with the engine's math units over
//! fake textures (a pool of 48 reference-counted stand-ins, addresses in index order) and built 40 meshes from an LCG
//! seeded 17 (flat, hilly with water, space with shorelines, hilly with random texture sets; diamonds from 1 x 1 to
//! 96 x 96 tiles) with 24 cameras each (perspective and orthographic, near and far, aimed at a map tile), printing per
//! section its case count, an FNV-1a digest of every output and one line per case (every case for the visible
//! terrain; a case over the polygon arrays' capacity is `skip`). This test draws the same stream, builds the same
//! meshes and viewports through the Rust, and prints the same text; the driver relinked over the forwarders printed
//! the same file. The driver's `refs` section (the fake textures' reference counts after each call) is the C++
//! fill's and is not replayed here.

// `c_ulong` is `u32` here but `u64` on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast, clippy::needless_range_loop, clippy::approx_constant)]

use crate::renderer::terrain_visible::{
    update_visible_terrain, GeTextureSetView, GeVisibleInput, TerrainVertex, TextureOrder, VisiblePlan,
    TERRAIN_POLYGON_CAPACITY, WATER_POLYGON_CAPACITY,
};
use crate::renderer::terrain_water::water_texture_indices;
use crate::renderer::textures::AnimatedTextureId;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPlane, Ge3DPoint, GeBoundingBox, GeRectangle, GeTransformation, GeVector};
use ee_sim::geom::viewport::GeViewport;
use ee_sim::geom::visibility::model_visible;
use ee_sim::terrain::mesh::{flat_mesh, GeTmTile};
use ee_sim::terrain::view::{edge_planes, GeTerrainView, GeTmPoint, GeTmRow};

const GOLDEN: &str = include_str!("terrain_visible_golden.txt");
const POOL: u32 = 48;
const SIDE: usize = 257;
const MESHES: u32 = 40;
const CAMS: u32 = 24;
const SIZES: [i32; 13] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96];

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16777216.0)
    }

    fn r(&mut self, lo: f32, hi: f32) -> f32 {
        let u = self.unit();
        lo + u * (hi - lo)
    }
}

struct Section {
    name: &'static str,
    count: usize,
    hash: u64,
    inputs: Vec<u32>,
    outputs: Vec<u32>,
    lines: String,
    showing: usize,
    per_case: bool,
}

impl Section {
    fn new(name: &'static str, per_case: bool) -> Self {
        Section {
            name,
            count: 0,
            hash: 0xcbf2_9ce4_8422_2325,
            inputs: vec![],
            outputs: vec![],
            lines: String::new(),
            showing: 4,
            per_case,
        }
    }

    fn iu(&mut self, v: u32) {
        self.inputs.push(v);
    }

    fn ou(&mut self, v: u32) {
        self.outputs.push(v);
    }

    fn o(&mut self, v: f32) {
        self.outputs.push(v.to_bits());
    }

    fn op(&mut self, p: Ge3DPoint) {
        self.o(p.x);
        self.o(p.y);
        self.o(p.z);
    }

    fn ov(&mut self, v: GeVector) {
        self.o(v.x);
        self.o(v.y);
        self.o(v.z);
    }

    fn fold(h: &mut u64, v: u32) {
        for k in 0..4 {
            *h ^= u64::from((v >> (8 * k)) & 0xff);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn end(&mut self, note: Option<&str>) {
        let mut case_hash = 0xcbf2_9ce4_8422_2325u64;
        for &v in &self.outputs {
            Self::fold(&mut self.hash, v);
            Self::fold(&mut case_hash, v);
        }
        if self.per_case || self.count < self.showing {
            self.lines.push_str(self.name);
            for v in &self.inputs {
                self.lines.push_str(&format!(" {v:08x}"));
            }
            self.lines.push_str(" ->");
            if let Some(n) = note {
                self.lines.push(' ');
                self.lines.push_str(n);
            }
            if note.is_some() && self.outputs.is_empty() {
            } else if self.outputs.len() <= 24 {
                for v in &self.outputs {
                    self.lines.push_str(&format!(" {v:08x}"));
                }
            } else {
                self.lines.push_str(&format!(" ({}) {case_hash:016x}", self.outputs.len()));
            }
            self.lines.push('\n');
        }
        self.count += 1;
        self.inputs.clear();
        self.outputs.clear();
    }

    fn text(&self) -> String {
        format!("# {} {} {:016x}\n{}", self.name, self.count, self.hash, self.lines)
    }
}

// ---- the driver's value noise
fn hash2(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_add(seed).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 13;
    h
}

fn unit_of(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16777216.0)
}

fn noise(x: i32, y: i32, cell: i32, seed: u32) -> f32 {
    let cx = x / cell;
    let cy = y / cell;
    let fx = (x - cx * cell) as f32 / cell as f32;
    let fy = (y - cy * cell) as f32 / cell as f32;
    let v00 = unit_of(hash2(cx as u32, cy as u32, seed));
    let v10 = unit_of(hash2((cx + 1) as u32, cy as u32, seed));
    let v01 = unit_of(hash2(cx as u32, (cy + 1) as u32, seed));
    let v11 = unit_of(hash2((cx + 1) as u32, (cy + 1) as u32, seed));
    let a = v00 + (v10 - v00) * fx;
    let b = v01 + (v11 - v01) * fx;
    a + (b - a) * fy
}

/// The fake texture of pool index `k`: their ids rise with the index.
fn handle(k: u32) -> Option<AnimatedTextureId> {
    AnimatedTextureId::from_raw(u64::from(k + 1) * 16)
}

fn id_of(texture: Option<AnimatedTextureId>) -> u32 {
    texture.map_or(0, |t| (t.to_raw() / 16) as u32)
}

struct TextureSet {
    textures: Vec<Option<AnimatedTextureId>>,
    width: u32,
    height: u32,
    coverage: u32,
}

/// The mesh the driver builds, with the members the plan reads.
struct Mesh {
    point_rows: Vec<GeTmRow<GeTmPoint>>,
    tile_rows: Vec<GeTmRow<GeTmTile>>,
    planes: [Ge3DPlane; 4],
    edges: [i32; 4],
    space_tile_count: u32,
    sets: Vec<TextureSet>,
    cliffs: Vec<Option<AnimatedTextureId>>,
    water_grid: Vec<u32>,
    water_material_count: usize,
    /// `mTerrainPolygons`' texture coordinates, which a skirt polygon leaves as they were.
    uv_slots: Vec<[[f32; 2]; 3]>,
}

impl Mesh {
    fn flat(width: i32, height: i32) -> Mesh {
        let layout = flat_mesh(width, height);
        let tile_rows: Vec<GeTmRow<GeTmTile>> = layout
            .tile_rows
            .iter()
            .map(|&(s, e)| GeTmRow::new(s, vec![GeTmTile::default(); (e - s + 1) as usize]))
            .collect();
        let point_rows: Vec<GeTmRow<GeTmPoint>> = layout
            .point_rows
            .iter()
            .map(|&(s, e)| {
                GeTmRow::new(s, vec![GeTmPoint { z: 0.0, normal: None, color_table_index: 0 }; (e - s + 1) as usize])
            })
            .collect();
        let planes = edge_planes(&tile_rows);
        Mesh {
            point_rows,
            tile_rows,
            planes,
            edges: [layout.left_edge, layout.top_edge, layout.right_edge, layout.bottom_edge],
            space_tile_count: 0,
            sets: vec![],
            cliffs: vec![],
            water_grid: vec![],
            water_material_count: 0,
            uv_slots: vec![[[0.0; 2]; 3]; TERRAIN_POLYGON_CAPACITY],
        }
    }

    fn view(&self) -> GeTerrainView<'_> {
        GeTerrainView { point_rows: &self.point_rows, tile_rows: &self.tile_rows, planes: &self.planes }
    }

    fn tile(&mut self, x: i32, y: i32) -> &mut GeTmTile {
        let row = &mut self.tile_rows[y as usize];
        &mut row.items[(x as u32 - row.start) as usize]
    }

    /// `SetIsWater(x, y, true)`.
    fn set_water(&mut self, x: i32, y: i32) {
        if self.space_tile_count == 0 {
            let t = self.tile(x, y);
            t.water_info &= 0x80;
            t.water_info |= 1;
        }
    }

    /// `SetIsSpace(x, y, true)`'s bit and count (the shorelines are recomputed by the driver's full pass).
    fn set_space(&mut self, x: i32, y: i32) {
        let t = self.tile(x, y);
        if t.water_info & 0x80 == 0 {
            t.water_info |= 0x80;
            self.space_tile_count += 1;
        }
    }

    /// `ComputeShorelines` over every tile, in row order.
    fn compute_shorelines(&mut self) {
        let space_map = self.space_tile_count > 0;
        let mut updates = Vec::new();
        {
            let view = self.view();
            for y in 0..self.tile_rows.len() {
                let row = &self.tile_rows[y];
                for i in 0..row.count as usize {
                    let x = row.start + i as u32;
                    if let Some(bits) = view.shoreline(space_map, x, y as u32) {
                        updates.push((y, i, bits));
                    }
                }
            }
        }
        for (y, i, bits) in updates {
            let t = &mut self.tile_rows[y].items[i];
            t.water_info = (t.water_info & 0x80) | bits;
        }
    }

    fn set_views(&self) -> Vec<GeTextureSetView<'_>> {
        self.sets
            .iter()
            .map(|s| GeTextureSetView { textures: &s.textures, width: s.width, height: s.height, coverage: s.coverage })
            .collect()
    }
}

/// The driver's `BuildMesh`: the diamond, heights, texture sets, tiles, water or space, the cliff textures and the
/// water state. Returns the mesh and its kind.
fn build_mesh(r: &mut Rng) -> (Mesh, u32) {
    let w = SIZES[(r.next() % 13) as usize];
    let h = SIZES[(r.next() % 13) as usize];
    let kind = r.next() % 4;
    let mut m = Mesh::flat(w, h);
    if kind != 0 {
        let cell = (2 + r.next() % 6) as i32;
        let amp = r.r(2.0, 25.0);
        let base = r.r(-6.0, 4.0);
        let seed = r.next();
        for y in 0..m.point_rows.len() {
            let start = m.point_rows[y].start;
            for i in 0..m.point_rows[y].items.len() {
                let x = (start + i as u32) as i32;
                m.point_rows[y].items[i].z = base + amp * noise(x, y as i32, cell, seed);
            }
        }
    }
    let nsets = 1 + r.next() % 4;
    for _ in 0..nsets {
        let gw = 1 + r.next() % 4;
        let gh = 1 + r.next() % 4;
        let cov = 1 + r.next() % 6;
        let mut textures = vec![None; (gw * gh) as usize];
        for i in 0..gw {
            for j in 0..gh {
                textures[(i * gh + j) as usize] = handle(r.next() % POOL);
            }
        }
        m.sets.push(TextureSet { textures, width: gw as u32, height: gh as u32, coverage: cov as u32 });
    }
    {
        let gw = 1 + r.next() % 3;
        let gh = 1 + r.next() % 3;
        let cov = 1 + r.next() % 4;
        let mut textures = vec![None; (gw * gh) as usize];
        for i in 0..gw {
            for j in 0..gh {
                textures[(i * gh + j) as usize] = handle(r.next() % POOL);
            }
        }
        m.sets.push(TextureSet { textures, width: gw as u32, height: gh as u32, coverage: cov as u32 });
        m.water_material_count = (gw * gh) as usize;
        let _scale = r.r(0.5, 3.0);
        m.water_grid = water_texture_indices((gh * gw) as i32).into_iter().flatten().collect();
    }
    let mode = r.next() % 3;
    let cell2 = (2 + r.next() % 5) as i32;
    let seed2 = r.next();
    let ida = r.next() % nsets;
    let idb = r.next() % nsets;
    for y in 0..m.tile_rows.len() {
        let start = m.tile_rows[y].start;
        for i in 0..m.tile_rows[y].items.len() {
            let x = (start + i as u32) as i32;
            let id = if mode == 1 {
                r.next() % nsets
            } else if mode == 2 {
                if noise(x, y as i32, cell2, seed2) > 0.5 {
                    ida
                } else {
                    idb
                }
            } else {
                0
            };
            m.tile_rows[y].items[i].texture_set_id = id as u8;
        }
    }
    if kind == 1 || kind == 2 {
        let fraction = r.r(0.1, 0.6);
        let cell3 = (2 + r.next() % 5) as i32;
        let seed3 = r.next();
        for y in 0..m.tile_rows.len() {
            let (start, count) = (m.tile_rows[y].start, m.tile_rows[y].count);
            for i in 0..count as usize {
                let x = (start + i as u32) as i32;
                if noise(x, y as i32, cell3, seed3) < fraction {
                    if kind == 1 {
                        m.set_water(x, y as i32);
                    } else {
                        m.set_space(x, y as i32);
                    }
                }
            }
        }
        m.compute_shorelines();
    }
    for _ in 0..13 {
        let t = handle(r.next() % POOL);
        m.cliffs.push(t);
    }
    (m, kind)
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> GeRectangle {
    GeRectangle { bottom: b, left: l, right: r, top: t }
}

/// The driver's `BuildViewport`: a camera aimed at a point of the mesh and its viewport; whether it is orthographic.
fn build_viewport(r: &mut Rng, cam: u32, m: &Mesh) -> (GeTransformation, GeViewport, bool) {
    let ty = r.next() % m.tile_rows.len() as u32;
    let row = &m.tile_rows[ty as usize];
    let tx = row.start as u32 + r.next() % row.count as u32;
    let tz = r.r(-2.0, 12.0);
    let yaw = r.r(0.0, 6.2831853);
    let pitch = -r.r(0.06, 1.5);
    let is_far = cam % 7 == 6;
    let distance = if is_far { r.r(60.0, 260.0) } else { r.r(4.0, 90.0) };
    let ortho = cam % 5 == 4;
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.0);
    let dir = t.apply_vector(GeVector::new(0.0, 1.0, 0.0));
    let px = tx as f32 - dir.x * distance;
    let py = ty as f32 - dir.y * distance;
    let pz = tz - dir.z * distance;
    t.m[0][3] = px;
    t.m[1][3] = py;
    t.m[2][3] = pz;
    let front = r.r(0.1, 3.0);
    let rear = if ortho {
        85.0
    } else if is_far {
        r.r(100.0, 300.0)
    } else {
        r.r(15.0, 120.0)
    };
    let fov = r.r(0.35, 1.3);
    let which = r.next() % 3;
    let view = match which {
        0 => rect(0.0, 0.0, 1024.0, 768.0),
        1 => rect(0.0, 0.0, 640.0, 480.0),
        _ => rect(128.0, 64.0, 896.0, 704.0),
    };
    let ow = (50 + r.next() % 850) as i32;
    let oh = (50 + r.next() % 850) as i32;
    let ortho_rect = rect((-ow / 2) as f32, (-oh / 2) as f32, (ow / 2) as f32, (oh / 2) as f32);
    (t, GeViewport::new(view, ortho_rect, t, front, rear, fov), ortho)
}

/// The viewport's 162 floats in `GEViewport`'s member order (the driver dumped its 0x288 bytes as words).
fn dump_viewport(s: &mut Section, v: &GeViewport) {
    let mut words = Vec::with_capacity(0x288 / 4);
    for r in [v.orthographic_rectangle, v.view_rectangle] {
        words.extend([r.bottom, r.left, r.right, r.top]);
    }
    for p in [v.front_plane, v.rear_plane, v.left_plane, v.right_plane, v.top_plane, v.bottom_plane] {
        words.extend([p.point.x, p.point.y, p.point.z, p.normal.x, p.normal.y, p.normal.z]);
    }
    for t in [
        v.camera,
        v.camera_inverse,
        v.orthographic_denormalization,
        v.perspective_denormalization,
        v.orthographic_projection,
        v.perspective_projection,
    ] {
        words.extend(t.m.into_iter().flatten());
    }
    let look = v.camera_look_at_vector;
    words.extend([
        look.x,
        look.y,
        look.z,
        v.orthographic_scale,
        v.orthographic_depth_scale,
        v.orthographic_depth_offset,
        v.perspective_scale,
        v.perspective_depth_scale,
        v.perspective_depth_offset,
        v.aspect_ratio,
        v.aspect_ratio_multiplier,
        v.field_of_view,
        v.field_of_view_multiplier,
        v.front_clipping_distance,
        v.half_height,
        v.half_width,
        v.rear_clipping_distance,
        v.x_center,
        v.y_center,
        v.y_clipping_plane,
        v.near_depth,
        v.far_depth,
    ]);
    assert_eq!(words.len(), 0x288 / 4);
    for w in words {
        s.ou(w.to_bits());
    }
}

fn pack_bits(s: &mut Section, bits: &[bool]) {
    let mut word = 0u32;
    for (k, &b) in bits.iter().enumerate() {
        if b {
            word |= 1 << (k % 32);
        }
        if k % 32 == 31 || k + 1 == bits.len() {
            s.ou(word);
            word = 0;
        }
    }
}

/// The driver's `DumpVisible` over a plan (the C++ mesh after the call); `None` when a polygon array overflowed.
fn dump_visible(s: &mut Section, m: &mut Mesh, p: &VisiblePlan) -> Option<String> {
    // the C++ wrote the polygon slots it had, overflow or not
    for (k, poly) in p.terrain_polygons.iter().enumerate().take(TERRAIN_POLYGON_CAPACITY) {
        if let Some(uv) = poly.uv {
            m.uv_slots[k] = uv;
        }
    }
    let (tp, wp) = (p.terrain_polygons.len(), p.water_polygons.len());
    if tp > TERRAIN_POLYGON_CAPACITY || wp > WATER_POLYGON_CAPACITY {
        return None;
    }
    s.ou(p.rows.len() as u32);
    for row in &p.rows {
        for v in [row.y, row.first, row.last] {
            s.ou(v as u32);
        }
    }
    s.ou(p.bottom_left_x as u32);
    s.ou(p.bottom_left_y as u32);
    s.ou(p.tile_width as u32);
    s.ou(p.tile_height as u32);
    s.ou(p.num_visible_tiles as u32);
    s.ou(p.visible_poly_count as u32);
    pack_bits(s, &p.terrain_visible);
    pack_bits(s, &p.water_visible);
    s.ou(p.materials.len() as u32);
    for &h in &p.materials {
        s.ou(id_of(h));
    }
    s.ou(tp as u32);
    for (k, poly) in p.terrain_polygons.iter().enumerate() {
        for v in &poly.vertices {
            let words = match *v {
                TerrainVertex::Point([a, b]) => [0, a, b],
                TerrainVertex::Skirt(index) => [2, index, 0],
                TerrainVertex::Cliff(index) => [3, index, 0],
            };
            words.into_iter().for_each(|word| s.ou(word));
        }
        for a in poly.alpha {
            s.o(a);
        }
        for uv in m.uv_slots[k] {
            s.o(uv[0]);
            s.o(uv[1]);
        }
    }
    s.ou(wp as u32);
    for poly in &p.water_polygons {
        for v in &poly.vertices {
            [1, v[0], v[1]].into_iter().for_each(|word| s.ou(word));
        }
        for a in poly.alpha {
            s.o(a);
        }
        for uv in poly.uv.unwrap_or_default() {
            s.o(uv[0]);
            s.o(uv[1]);
        }
    }
    for material in 0..p.materials.len() as u32 {
        let list: Vec<u32> = p
            .terrain_polygons
            .iter()
            .enumerate()
            .filter(|(_, q)| q.material == material)
            .map(|(k, _)| k as u32)
            .collect();
        s.ou(list.len() as u32);
        for k in list {
            s.ou(k);
        }
    }
    s.ou(m.water_material_count as u32);
    for material in 0..m.water_material_count as u32 {
        let list: Vec<u32> = p
            .water_polygons
            .iter()
            .enumerate()
            .filter(|(_, q)| q.material == material)
            .map(|(k, _)| k as u32)
            .collect();
        s.ou(list.len() as u32);
        for k in list {
            s.ou(k);
        }
    }
    s.ou(p.edge_points.len() as u32);
    for &e in &p.edge_points {
        s.op(e);
    }
    s.ou(p.cliffs.len() as u32);
    for c in &p.cliffs {
        s.op(c.at);
        s.ou(c.follows[0]);
        s.ou(c.follows[1]);
    }
    Some(format!(
        "rows={} tiles={} mats={} tp={} wp={} edge={} cliff={}",
        p.rows.len(),
        p.num_visible_tiles,
        p.materials.len(),
        tp,
        wp,
        p.edge_points.len(),
        p.cliffs.len()
    ))
}

/// The golden file's sections by name.
fn golden_sections() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in GOLDEN.lines() {
        if let Some(rest) = line.strip_prefix("# ") {
            let name = rest.split(' ').next().unwrap().to_string();
            out.push((name, format!("{line}\n")));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out
}

fn check(section: &Section, golden: &[(String, String)]) {
    let text = section.text();
    let want =
        &golden.iter().find(|(n, _)| n == section.name).unwrap_or_else(|| panic!("no section {}", section.name)).1;
    if &text != want {
        let first = text.lines().zip(want.lines()).enumerate().find(|(_, (a, b))| a != b);
        panic!("section {} differs; first different line: {first:?}", section.name);
    }
}

#[test]
fn the_visible_terrain_the_viewport_and_the_model_test_match_the_cpp() {
    let golden = golden_sections();
    let mut r = Rng(17);
    let mut vp = Section::new("vp", false);
    let mut vp_points = Section::new("vp_points", false);
    let mut vp_set = Section::new("vp_set", false);
    let mut vis = Section::new("vis", true);
    let mut pm = Section::new("pm_vis", false);
    {
        let mut def = Section::new("vp_default", false);
        dump_viewport(&mut def, &GeViewport::default());
        def.end(None);
        check(&def, &golden);
    }
    let mut seen_cliffs = 0;
    for m in 0..MESHES {
        let (mut mesh, kind) = build_mesh(&mut r);
        for c in 0..CAMS {
            let (_camera, viewport, ortho) = build_viewport(&mut r, c, &mesh);
            vp.iu(m);
            vp.iu(c);
            dump_viewport(&mut vp, &viewport);
            vp.end(None);
            {
                vp_points.iu(m);
                vp_points.iu(c);
                vp_points.iu(ortho as u32);
                for p in viewport.frustum_world_points(&viewport.view_rectangle, ortho) {
                    vp_points.op(p);
                }
                for p in viewport.frustum_world_points(&viewport.view_rectangle, !ortho) {
                    vp_points.op(p);
                }
                for plane in viewport.frustum_world_planes(&viewport.view_rectangle, ortho) {
                    vp_points.op(plane.point);
                    vp_points.ov(plane.normal);
                }
                vp_points.end(None);
            }
            {
                let mut copy = viewport;
                let which = r.next() % 6;
                let a = r.r(0.05, 2.0);
                let b = r.r(0.5, 200.0);
                let rw = (100 + r.next() % 900) as i32;
                let rh = (100 + r.next() % 700) as i32;
                let rectangle = rect(0.0, 0.0, rw as f32, rh as f32);
                match which {
                    0 => copy.set_view_rectangle(&rectangle),
                    1 => copy.set_field_of_view(a),
                    2 => copy.set_front_clipping_distance(b),
                    3 => copy.set_rear_clipping_distance(b),
                    4 => copy.set_orthographic_rectangle(&rectangle),
                    _ => {
                        let mut t2 = GeTransformation::IDENTITY;
                        t2.set_orientation(RotationOrder::Ypr, a, -b * 0.01, 0.0);
                        t2.m[0][3] = b;
                        t2.m[1][3] = a;
                        t2.m[2][3] = b;
                        copy.set_camera(&t2);
                    }
                }
                vp_set.iu(m);
                vp_set.iu(c);
                vp_set.iu(which);
                dump_viewport(&mut vp_set, &copy);
                vp_set.end(None);
            }
            let times = if c % 3 == 2 { 2 } else { 1 };
            for t in 0..times {
                let sets = mesh.set_views();
                let input = GeVisibleInput {
                    view: mesh.view(),
                    left_edge: mesh.edges[0],
                    top_edge: mesh.edges[1],
                    right_edge: mesh.edges[2],
                    bottom_edge: mesh.edges[3],
                    space_tile_count: mesh.space_tile_count,
                    texture_sets: &sets,
                    space_cliff_textures: &mesh.cliffs,
                    water_texture_indices: &mesh.water_grid,
                    side: SIDE as u32,
                    order: TextureOrder::Id,
                };
                let plan = update_visible_terrain(&input, &viewport, ortho);
                seen_cliffs += plan.cliffs.len();
                vis.iu(m);
                vis.iu(c);
                vis.iu(t);
                vis.iu(kind);
                match dump_visible(&mut vis, &mut mesh, &plan) {
                    Some(note) => vis.end(Some(&note)),
                    None => vis.end(Some("skip")),
                }
            }
            for q in 0..2u32 {
                let mut loc = GeTransformation::IDENTITY;
                let ly = r.r(0.0, 6.3);
                let lp = r.r(-1.5, 1.5);
                let lr = r.r(-1.5, 1.5);
                loc.set_orientation(RotationOrder::Ypr, ly, lp, lr);
                let hx = viewport.camera.x() + r.r(-30.0, 30.0);
                let hy = viewport.camera.y() + r.r(-30.0, 30.0);
                let hz = r.r(-5.0, 15.0);
                loc.m[0][3] = hx;
                loc.m[1][3] = hy;
                loc.m[2][3] = hz;
                let scale = if r.next() & 1 != 0 { 1.0 } else { r.r(0.3, 3.0) };
                let mut internal = GeTransformation::IDENTITY;
                if r.next() & 1 != 0 {
                    let iy = r.r(0.0, 6.3);
                    let ip = r.r(-1.0, 1.0);
                    internal.set_orientation(RotationOrder::Ypr, iy, ip, 0.0);
                    let ix = r.r(-2.0, 2.0);
                    let iyy = r.r(-2.0, 2.0);
                    let iz = r.r(-2.0, 2.0);
                    internal.m[0][3] = ix;
                    internal.m[1][3] = iyy;
                    internal.m[2][3] = iz;
                }
                let cx = r.r(-2.0, 2.0);
                let cy = r.r(-2.0, 2.0);
                let cz = r.r(-2.0, 2.0);
                let center = Ge3DPoint::new(cx, cy, cz);
                let radius = r.r(0.2, 8.0);
                let bx = r.r(-3.0, 0.0);
                let by = r.r(-3.0, 0.0);
                let bz = r.r(-3.0, 0.0);
                let tx2 = r.r(0.0, 3.0);
                let ty2 = r.r(0.0, 3.0);
                let tz2 = r.r(0.0, 3.0);
                let bbox = GeBoundingBox::new(Ge3DPoint::new(bx, by, bz), Ge3DPoint::new(tx2, ty2, tz2));
                let o = if q == 1 { !ortho } else { ortho };
                let hit = model_visible(&loc, scale, &internal, center, radius, &bbox, &viewport, o);
                pm.iu(m);
                pm.iu(c);
                pm.iu(q);
                pm.iu(o as u32);
                pm.ou(hit as u32);
                pm.end(None);
            }
        }
    }
    assert!(seen_cliffs > 0, "no space map grew cliffs");
    check(&vp, &golden);
    check(&vp_points, &golden);
    check(&vp_set, &golden);
    check(&vis, &golden);
    check(&pm, &golden);
}
