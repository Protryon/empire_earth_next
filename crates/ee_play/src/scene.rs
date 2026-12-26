//! Terrain, unit poses and interaction overlays share the same projection as picking.
use crate::camera::{self, Camera, Point, World};
use crate::game::Game;
use ee_web_api::Actor;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub clip: World,
    pub uv: Point,
    pub color: [f32; 4],
}

type Color = [f32; 4];
const WHITE: Color = [1.; 4];

#[derive(Default)]
pub struct Batch {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Batch {
    fn quad(&mut self, points: [World; 4], color: Color) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(points.map(|clip| Vertex { clip, uv: [0.; 2], color }));
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    fn bar(&mut self, camera: &Camera, [x, y, w, h]: [f32; 4], color: Color, z: f32) {
        self.quad([[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y + h, z]].map(|p| camera.clip(p)), color);
    }
    fn ellipse(&mut self, camera: &Camera, p: World, rx: f32, ry: f32, stroke: f32, color: Color) {
        let [x, y, z] = p;
        let point = |rad: f32, inset: f32| {
            let (s, c) = rad.sin_cos();
            camera.clip([x + c * (rx - inset).max(0.), y + s * (ry - inset).max(0.), z])
        };
        let count = if rx > 36. { 44 } else { 22 };
        let step = TAU / count as f32;
        for i in 0..count {
            let a = i as f32 * step;
            self.quad([point(a, 0.), point(a + step, 0.), point(a + step, stroke), point(a, stroke)], color);
        }
    }
}

pub type DrawList = BTreeMap<(u8, String), Batch>;

pub fn team(owner: u8, game: &Game) -> Color {
    let color = game.frame.players.iter().find(|p| p.id == owner).map(|p| p.color);
    match color {
        Some([r, g, b]) => [0.19 + 0.81 * r, 0.33 + 0.67 * g + 0.26 * b, 0.26 + 0.74 * b, 1.],
        None => [0.94, 0.78, 0.47, 1.],
    }
}

fn texture(kind: i16) -> (&'static str, Color) {
    match kind {
        1 => ("water_oceanb_1", [0.42, 0.65, 0.82, 1.]),
        10 => ("water_oceanb_1", [0.68, 0.98, 0.9, 1.]),
        2 | 9 => ("rockysand_1_1", [0.77, 0.72, 0.65, 1.]),
        3 | 11 => ("sandybeach_1_1", [0.96, 0.94, 0.84, 1.]),
        4 => ("rockysand_1_1", [0.65, 0.56, 0.48, 1.]),
        5 => ("cliffwinter_1_1", WHITE),
        _ => ("basegrass_1_1", [0.86, 1.0, 0.92, 1.]),
    }
}

fn terrain(game: &Game, list: &mut DrawList) {
    let map = &game.terrain;
    let cam = &game.camera;
    let side = map.side as i32;
    let visible = game.frame.visibility.as_bytes();
    let radius = ((cam.size[0] + cam.ground_height()) * 0.52 / cam.zoom + 8.).ceil() as i32;
    let [cx, cy, _] = cam.focus;
    let light = |x, y| match camera::index(map, x, y).and_then(|i| visible.get(i)) {
        Some(b'2') => 1.,
        Some(b'1') => 0.38,
        _ => 0.,
    };
    for y in (cy as i32 - radius).max(0)..(cy as i32 + radius).min(side) {
        for x in (cx as i32 - radius).max(0)..(cx as i32 + radius).min(side) {
            let Some(id) = camera::index(map, x, y) else { continue };
            if visible[id] == b'0' && (y - 2..=y + 2).all(|b| (x - 2..=x + 2).all(|a| light(a, b) < 0.1)) {
                continue;
            }
            let (x0, y0) = (x as f32, y as f32);
            let [sx, sy, _] = cam.project([x0 + 0.5, y0 + 0.5, map.height[id].max(-0.08)]);
            let edge = cam.zoom * 1.5;
            if sx < -edge || sx > cam.size[0] + edge || sy < -edge || sy > cam.size[1] + edge {
                continue;
            }
            let (tex, tint) = texture(map.ground[id]);
            let mut tufts = Vec::with_capacity(4);
            let batch = list.entry((0, tex.to_owned())).or_default();
            let start = batch.vertices.len() as u32;
            for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let i = x + dx;
                let j = y + dy;
                let a = i as f32;
                let b = j as f32;
                let h = camera::height(map, [a, b]);
                let slope = camera::height(map, [a - 0.5, b]) - camera::height(map, [a + 0.5, b]);
                let mut l = 0.;
                let mut rough = 0.;
                let weights = [1., 3., 3., 1.];
                for oy in 0..4 {
                    for ox in 0..4 {
                        let (col, row) = (i + ox - 2, j + oy - 2);
                        let weight = weights[ox as usize] * weights[oy as usize] / 64.;
                        l += light(col, row) * weight;
                        if camera::index(map, col, row).is_some_and(|k| map.ground[k] == 6) {
                            rough += weight;
                        }
                    }
                }
                let noise = 0.06 * (a * 1.38 + b * 0.64).sin() + 0.08 * (a * 0.5 - b * 0.86).cos();
                let lum = ((0.73 + 0.27 * l) * (1. + slope * 0.4) * (0.96 + noise)).clamp(0.2, 1.18);
                let scale = if matches!(map.ground[id], 1 | 10) { 0.19 } else { 0.36 };
                let clip = cam.clip(cam.project([a, b, h]));
                let v = Vertex {
                    clip,
                    uv: [a * scale, b * scale],
                    color: [tint[0] * lum, tint[1] * lum, tint[2] * lum, l],
                };
                batch.vertices.push(v);
                if matches!(map.ground[id], 0 | 6) {
                    tufts.push(Vertex {
                        color: [0.77 * lum, 0.88 * lum, 0.74 * lum, l * (rough * 0.66 + noise + 0.14).clamp(0., 0.75)],
                        uv: [a * 0.24, b * 0.24],
                        ..v
                    });
                }
            }
            batch.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
            if !tufts.is_empty() {
                let overlay = list.entry((0, "grasstufts_1_1".to_string())).or_default();
                let start = overlay.vertices.len() as u32;
                overlay.vertices.extend(tufts);
                overlay.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
            }
        }
    }
}

fn actor(game: &Game, a: &Actor, ghost: bool, list: &mut DrawList) {
    let cam = &game.camera;
    let origin = cam.project(a.pos);
    let [x, y, z] = origin;
    let size = cam.zoom;
    let obj = game.assets.object(a);
    let radius = if obj.building {
        obj.tiles as f32 * 0.57
    } else if a.owner == 0 {
        0.34
    } else {
        0.22
    };
    let margin = size * (1. + radius);
    if x < -margin || x > cam.size[0] + margin || y < -margin || y > cam.size[1] + margin * 2. {
        return;
    }
    let selected = !ghost && game.selected.contains(&a.id);
    let hovered = !ghost && game.hover == Some(a.id);
    let shade = if ghost {
        0.35
    } else if hovered {
        1.3
    } else if !a.built {
        0.85
    } else {
        1.
    };
    let color = team(a.owner, game);
    let ground = cam.project([a.pos[0], a.pos[1], camera::height(&game.terrain, [a.pos[0], a.pos[1]])]);
    let layer = list.entry((1, String::new())).or_default();
    let r = (size * radius).max(4.);
    layer.ellipse(
        cam,
        [ground[0] + 0.08 * r, ground[1] + r * 0.11, ground[2] - 0.00015],
        r * 0.94,
        r * 0.48,
        r,
        [0.02, 0.035, 0., 0.36],
    );
    if selected || hovered {
        let ring = if selected { [0.99, 0.92, 0.61, 1.] } else { [0.85, 0.98, 0.95, 0.85] };
        layer.ellipse(
            cam,
            [ground[0], ground[1], ground[2] - 0.00025],
            r * 1.16,
            r * 0.66,
            if selected { 2. } else { 1. },
            ring,
        );
    } else if a.owner != 0 && a.commandable {
        layer.ellipse(
            cam,
            [ground[0], ground[1], ground[2] - 0.00022],
            r * 1.02,
            r * 0.56,
            1.35,
            [color[0], color[1], color[2], 0.68],
        );
    }
    let mut top = y - r;
    if let Some(mesh) = game.meshes.get(&a.mesh) {
        // Draw occluders after opaque units so a unit behind a building
        // remains visible through it regardless of texture batch ordering.
        let alpha = game.opacity.get(&a.id).copied().unwrap_or(1.);
        let layer = if alpha < 1. { 3 } else { 2 };
        let pose = mesh.pose(a.frame);
        let (s, c) = a.yaw.sin_cos();
        let scale = if a.scale > 0. { a.scale } else { 1. };
        let build =
            if !a.built && a.hp[1] > 0 { 0.21 + 0.79 * (a.hp[0] as f32 / a.hp[1] as f32).clamp(0., 1.) } else { 1. };
        let mut offset = 0;
        let mut offsets = BTreeMap::new();
        for material in &mesh.materials {
            let t = material.texture;
            let key = if t > 0 {
                let name = format!("{}@{t}", a.texture);
                if game.assets.images.contains_key(&name) {
                    name
                } else {
                    a.texture.clone()
                }
            } else {
                a.texture.clone()
            };
            let batch = list.entry((layer, key.clone())).or_default();
            let base = if let Some(start) = offsets.get(&key) {
                *start
            } else {
                let start = batch.vertices.len() as u32;
                for &[px, py, pz, nx, ny, nz, u, v] in pose {
                    let n = (0.72 + 0.35 * nz + 0.18 * (s * nx + c * ny) - 0.21 * (c * nx - s * ny)).clamp(0.46, 1.14)
                        * shade;
                    let screen = cam.project([
                        a.pos[0] + (px * c - py * s) * scale,
                        a.pos[1] + (px * s + py * c) * scale,
                        a.pos[2] + pz * scale * build,
                    ]);
                    top = top.min(screen[1]);
                    let mut clip = cam.clip(screen);
                    clip[2] -= 0.00032;
                    batch.vertices.push(Vertex { clip, uv: [u, v], color: [n, n, n, alpha] });
                }
                offsets.insert(key, start);
                start
            };
            let next = offset + material.count as usize;
            batch.indices.extend(mesh.indices[offset..next].iter().map(|i| base + i));
            offset = next;
        }
    } else if a.commandable || a.resource >= 0 {
        let b = list.entry((2, String::new())).or_default();
        b.ellipse(cam, [x, y - r * 0.48, z - 0.001], r * 0.43, r * 0.54, r, color);
    }
    if !ghost
        && a.hp[1] > 0
        && (selected || hovered || game.show_health || !a.built || a.owner != 0 && a.hp[0] < a.hp[1])
    {
        let ratio = (a.hp[0] as f32 / a.hp[1] as f32).clamp(0., 1.);
        let w = (2. * r).clamp(22., 78.);
        let color = if !a.built {
            [1., 0.77, 0.31, 1.]
        } else if ratio < 0.25 {
            [0.96, 0.29, 0.2, 1.]
        } else {
            [0.44, 0.9, 0.39, 1.]
        };
        let bar = list.entry((4, String::new())).or_default();
        bar.bar(cam, [x - w * 0.5 - 1., top - 10., w + 2., 5.], [0.03, 0.04, 0.06, 0.93], 0.05);
        bar.bar(cam, [x - w * 0.5, top - 9., w * ratio, 3.], color, 0.04);
    }
}

fn overlays(game: &Game, list: &mut DrawList) {
    let cam = &game.camera;
    let b = list.entry((5, String::new())).or_default();
    if let Some(ping) = &game.ping {
        let [x, y, _] = cam.project([ping.at[0], ping.at[1], camera::height(&game.terrain, ping.at)]);
        let r = 9. + (0.8 - ping.remaining) * 30.;
        let mut c = if ping.attack { [1., 0.25, 0.1, 1.] } else { [0.66, 1., 0.34, 1.] };
        c[3] = ping.remaining * 1.25;
        b.ellipse(cam, [x, y, 0.03], r, r * 0.58, 2.4, c);
    }
    if matches!(game.intent.as_str(), "place" | "gate" | "wall") {
        if let Some(choice) = game.choice(game.tech) {
            let size = game.assets.class(choice.product).tiles.max(1) as i32;
            let p = cam.pick(&game.terrain, game.cursor);
            let center = p.map(|v| v.floor() as i32);
            let mut tiles = Vec::new();
            if choice.gate {
                let [dx, dy] = match game.gate_direction {
                    1 => [1, 0],
                    2 => [0, 1],
                    3 => [-1, 1],
                    _ => [1, 1],
                };
                tiles.extend((-2..=2).map(|i| [center[0] + dx * i, center[1] + dy * i]));
            } else if let Some(from) = game.wall_start {
                let [x, y] = from.map(|v| v.floor() as i32);
                let delta = [center[0] - x, center[1] - y];
                let steps = delta[0].abs().max(delta[1].abs()).max(1).min(game.terrain.side as i32);
                for i in 0..=steps {
                    let [dx, dy] = delta.map(|d| (d as f32 * i as f32 / steps as f32).round() as i32);
                    tiles.push([x + dx, y + dy]);
                }
            } else {
                let [x, y] = center.map(|v| v - size / 2);
                tiles.extend((x..x + size).flat_map(|i| (y..y + size).map(move |j| [i, j])));
            }
            for [i, j] in tiles {
                let clear = camera::index(&game.terrain, i, j)
                    .is_some_and(|k| game.frame.visibility.as_bytes()[k] == b'2')
                    && choice.gate
                        == game.frame.actors.iter().any(|a| {
                            let obj = game.assets.object(a);
                            let r = obj.tiles.max(1) as f32 * 0.5;
                            !obj.mobile
                                && (!choice.gate || a.owner == game.frame.local && obj.family == "walls" && a.built)
                                && (a.pos[0] - i as f32 - 0.5).abs() < r
                                && (a.pos[1] - j as f32 - 0.5).abs() < r
                        });
                let tint = if clear { [0.39, 1., 0.61, 0.52] } else { [1., 0.24, 0.12, 0.6] };
                let corners = [[0.025, 0.025], [0.975, 0.025], [0.975, 0.975], [0.025, 0.975]].map(|[dx, dy]| {
                    let at = [i as f32 + dx, j as f32 + dy];
                    let [px, py, _] = cam.project([at[0], at[1], camera::height(&game.terrain, at)]);
                    cam.clip([px, py, 0.03])
                });
                b.quad(corners, tint);
            }
        }
    }
    if let Some([ax, ay]) = game.drag {
        let [bx, by] = game.cursor;
        let (x, y, w, h) = (ax.min(bx), ay.min(by), (ax - bx).abs(), (ay - by).abs());
        let c = [0.84, 0.98, 1., 0.95];
        b.bar(cam, [x, y, w, h], [0.64, 0.91, 1., 0.14], 0.012);
        for x in [x, x + w] {
            b.bar(cam, [x, y, 1., h], c, 0.01)
        }
        for y in [y, y + h] {
            b.bar(cam, [x, y, w, 1.], c, 0.01)
        }
    }
}

pub fn build(game: &Game) -> DrawList {
    let mut list = DrawList::new();
    terrain(game, &mut list);
    for a in game.ghosts.values() {
        actor(game, a, true, &mut list)
    }
    for a in &game.frame.actors {
        if !a.mesh.is_empty() || a.commandable || a.resource >= 0 {
            actor(game, a, false, &mut list)
        }
    }
    overlays(game, &mut list);
    list
}
