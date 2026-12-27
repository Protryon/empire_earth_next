//! Terrain, unit poses and interaction overlays share the same projection as picking.
use crate::camera::{self, Camera, Point, World};
use crate::game::Game;
use ee_base::math::types::{Ge2DPoint, GeColor, GeRectangle};
use ee_hud::unit_marks::{bar_sizes, object_bars, selection_ring, unit_bars, SelectionRing};
use ee_match_api::Actor;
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

#[derive(Default)]
pub struct Batch {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub(crate) ignore_file_alpha: bool,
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
    fn rhombus(&mut self, camera: &Camera, r: GeRectangle, colors: [GeColor; 4]) {
        let first = self.vertices.len() as u32;
        let corners = [[r.left, r.top], [r.right, r.top], [r.left, r.bottom], [r.right, r.bottom]];
        for ([x, y], c) in corners.into_iter().zip(colors) {
            self.vertices.push(Vertex {
                clip: camera.clip([x, y, 0.04]),
                uv: [0.; 2],
                color: [c.red, c.green, c.blue, 1.],
            });
        }
        self.indices.extend([0, 1, 2, 2, 1, 3].map(|i| first + i));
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

// Terrain and water first. Shadows test depth without writing it, then the selection models and units.
pub(crate) const SHADOWS: i8 = 0;
pub type DrawList = BTreeMap<(i8, String), Batch>;

pub fn team(owner: u8, game: &Game) -> Color {
    let [r, g, b] = game.frame.players.iter().find(|p| p.id == owner).map_or([1.; 3], |p| p.color);
    [r, g, b, 1.]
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
            let Some(surface) = map.surfaces.get(map.ground[id] as usize) else { continue };
            let corners = [(1, 1), (0, 1), (0, 0), (1, 0)];
            let vertices = corners.map(|(dx, dy)| {
                let i = x + dx;
                let j = y + dy;
                let a = i as f32;
                let b = j as f32;
                let h = camera::height(map, [a, b]);
                let slope = camera::height(map, [a - 0.5, b]) - camera::height(map, [a + 0.5, b]);
                let mut l = 0.;
                let weights = [1., 3., 3., 1.];
                for oy in 0..4 {
                    for ox in 0..4 {
                        let weight = weights[ox as usize] * weights[oy as usize] / 64.;
                        l += light(i + ox - 2, j + oy - 2) * weight;
                    }
                }
                let tint = camera::index(map, i, j)
                    .and_then(|k| map.tint.get(k))
                    .and_then(|&index| map.colors.get(index as usize))
                    .copied()
                    .unwrap_or([1.; 3]);
                let lum = ((0.73 + 0.27 * l) * (1. + slope * 0.4)).clamp(0.2, 1.18);
                Vertex {
                    clip: cam.clip(cam.project([a, b, h])),
                    uv: [dx as f32, 1. - dy as f32],
                    color: [tint[0] * lum, tint[1] * lum, tint[2] * lum, l],
                }
            });
            let mut draw = |pass, texture: u16, mask: u8, opacity| {
                let Some(key) = map.textures.get(texture as usize) else { return };
                let batch = list.entry((pass, key.clone())).or_insert_with(|| Batch {
                    ignore_file_alpha: map.opaque.get(texture as usize).copied().unwrap_or(false),
                    ..Default::default()
                });
                let first = batch.vertices.len() as u32;
                for (i, mut vertex) in vertices.into_iter().enumerate() {
                    vertex.color[3] *= if mask & (1 << i) != 0 { opacity } else { 0. };
                    batch.vertices.push(vertex);
                }
                for triangle in surface.corners.as_chunks::<3>().0 {
                    if triangle[0] != triangle[1] {
                        batch.indices.extend(triangle.iter().map(|&i| first + u32::from(i)));
                    }
                }
            };
            for (i, &(texture, mask)) in surface.layers.iter().enumerate() {
                if mask != 0 {
                    draw(i as i8 - 5, texture, mask, 1.);
                }
            }
            if surface.water_mask != 0 && !map.water.is_empty() {
                let frame = (game.frame.ms as u32).checked_div(map.period).unwrap_or_default();
                let index = frame.wrapping_add(u32::from(surface.phase)) as usize % map.water.len();
                draw(-1, map.water[index], surface.water_mask, 0.5);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Appearance {
    Live,
    LastSeen,
    Placement { allowed: bool },
}

fn shadow(game: &Game, a: &Actor, opacity: f32, list: &mut DrawList) {
    use ee_base::texture::shadow::{unit_shadow_scale, CORNERS, SHADOW_HEIGHT, TRIANGLES};
    let Some(shadow) = &a.shadow else { return };
    let [x, y, z] = a.pos;
    let (scale, ground, yaw) = if let Some(base) = shadow.class_scale {
        let ground = camera::height(&game.terrain, [x, y]);
        let Some(scale) = unit_shadow_scale(a.scale, base, shadow.size, z, ground) else { return };
        (scale, ground, a.yaw)
    } else {
        (shadow.size, z, 0.)
    };
    if !scale.is_finite() || scale <= 0. {
        return;
    }
    let (s, c) = yaw.sin_cos();
    let batch = list.entry((SHADOWS, shadow.texture.clone())).or_default();
    let first = batch.vertices.len() as u32;
    for (dx, dy, u, v) in CORNERS {
        let world = [x + (dx * c - dy * s) * scale, y + (dx * s + dy * c) * scale, ground + SHADOW_HEIGHT];
        let clip = game.camera.clip(game.camera.project(world));
        batch.vertices.push(Vertex { clip, uv: [u, v], color: [1., 1., 1., opacity] });
    }
    for tri in TRIANGLES {
        batch.indices.extend(tri.map(|i| first + i));
    }
}

fn selection(game: &Game, a: &Actor, list: &mut DrawList) {
    let Some(marks) = a.marks.as_ref().filter(|m| m.size > 0.) else { return };
    let ring = if marks.air || marks.object {
        SelectionRing { model: 0, scale: marks.size }
    } else {
        selection_ring(marks.size)
    };
    let model = &game.graphics.selection[ring.model];
    let batch = list.entry((1, "unitselection".into())).or_default();
    let first = batch.vertices.len() as u32;
    let (s, c) = a.yaw.sin_cos();
    for (i, pt) in model.points.iter().enumerate() {
        let mut screen = game.camera.project([
            a.pos[0] + (pt.x * c - pt.y * s) * ring.scale,
            a.pos[1] + (pt.x * s + pt.y * c) * ring.scale,
            a.pos[2] + pt.z * ring.scale,
        ]);
        screen[2] -= 0.00025;
        let uv = model.coords[i];
        let col = model.shades[i].color();
        batch.vertices.push(Vertex {
            clip: game.camera.clip(screen),
            uv: [uv.u, uv.v],
            color: [col.red, col.green, col.blue, 1.],
        });
    }
    for tri in &model.triangles {
        batch.indices.extend(tri.map(|i| first + i));
    }
}

fn bars(cam: &Camera, a: &Actor, list: &mut DrawList, selected: bool) {
    let Some(marks) = &a.marks else { return };
    if a.hp[1] <= 0 || (marks.object && !selected) {
        return;
    }
    let [x, y, _] = cam.project(marks.bar);
    let screen = Ge2DPoint::new(x, y);
    let sizes = bar_sizes(cam.size[0] as u32, cam.size[1] as u32);
    let batch = list.entry((4, String::new())).or_default();
    let emit = |r, c| batch.rhombus(cam, r, c);
    let fraction = a.hp[0] as f32 / a.hp[1] as f32;
    if marks.object {
        object_bars(screen, &sizes, fraction, emit);
    } else {
        let health = std::iter::once(fraction).chain(marks.cargo_health.iter().copied());
        unit_bars(screen, &sizes, marks.power, health, emit);
    }
}

fn actor(game: &Game, a: &Actor, appearance: Appearance, list: &mut DrawList) {
    let preview = matches!(appearance, Appearance::Placement { .. });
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
    let selected = appearance == Appearance::Live && game.selected.contains(&a.id);
    let hovered = appearance == Appearance::Live && game.hover == Some(a.id);
    let gate = appearance == Appearance::Live && game.gate_sites().iter().any(|g| g.wall == a.id);
    let shade = if appearance == Appearance::LastSeen {
        0.35
    } else if hovered {
        1.3
    } else if !a.built {
        0.85
    } else {
        1.
    };
    let color = team(a.owner, game);
    let alpha = if preview { 1. } else { game.opacity.get(&a.id).copied().unwrap_or(1.) };
    if game.graphics.shadows && !preview {
        shadow(game, a, alpha, list);
    }
    if selected {
        selection(game, a, list);
    }
    if let Some(mesh) = game.meshes.get(&a.mesh) {
        // Draw occluders after opaque units so a unit behind a building
        // remains visible through it regardless of texture batch ordering.
        let layer = if preview {
            4
        } else if alpha < 1. {
            3
        } else {
            2
        };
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
            // Player-coloured and plain materials can share the same texture.
            let key = (key, material.player_color);
            let base = if let Some(start) = offsets.get(&key) {
                *start
            } else {
                let start = batch.vertices.len() as u32;
                for &[px, py, pz, nx, ny, nz, u, v] in pose {
                    let n = if game.graphics.unit_lighting {
                        (0.72 + 0.35 * nz + 0.18 * (s * nx + c * ny) - 0.21 * (c * nx - s * ny)).clamp(0.46, 1.14)
                            * shade
                    } else {
                        shade
                    };
                    let screen = cam.project([
                        a.pos[0] + (px * c - py * s) * scale,
                        a.pos[1] + (px * s + py * c) * scale,
                        a.pos[2] + pz * scale * build,
                    ]);
                    let mut clip = cam.clip(screen);
                    clip[2] -= 0.00032;
                    let [r, g, b, _] = if material.player_color { color } else { [1.; 4] };
                    let tint = match appearance {
                        // DrawPlacement's red fog band on an unusable site.
                        Appearance::Placement { allowed: false } => {
                            [0.4 * n * r + 0.6, 0.4 * n * g, 0.4 * n * b, alpha]
                        }
                        _ if gate => [0., n, 0., alpha],
                        _ => [n * r, n * g, n * b, alpha],
                    };
                    batch.vertices.push(Vertex { clip, uv: [u, v], color: tint });
                }
                offsets.insert(key, start);
                start
            };
            let next = offset + material.count as usize;
            batch.indices.extend(mesh.indices[offset..next].iter().map(|i| base + i));
            offset = next;
        }
    } else if a.commandable || a.resource >= 0 {
        let r = (size * radius).max(4.);
        let b = list.entry((2, String::new())).or_default();
        b.ellipse(cam, [x, y - r * 0.48, z - 0.001], r * 0.43, r * 0.54, r, color);
    }
    if appearance == Appearance::Live && (selected || hovered || game.show_health) {
        bars(cam, a, list, selected);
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
    if let Some(preview) = game.preview() {
        for edge in &preview.edges {
            let [x, y, _] = cam.project(edge.from);
            let [u, v, _] = cam.project(edge.to);
            let length = (u - x).hypot(v - y);
            if length < 0.01 {
                continue;
            }
            let dx = (v - y) * 0.8 / length;
            let dy = (x - u) * 0.8 / length;
            let pixels = [[x + dx, y + dy], [u + dx, v + dy], [u - dx, v - dy], [x - dx, y - dy]];
            let color = if edge.blocked { [1., 0., 0., 1.] } else { [0., 1., 0., 1.] };
            b.quad(pixels.map(|[x, y]| cam.clip([x, y, 0.03])), color);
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
        actor(game, a, Appearance::LastSeen, &mut list)
    }
    for a in &game.frame.actors {
        if !a.mesh.is_empty() || a.commandable || a.resource >= 0 {
            actor(game, a, Appearance::Live, &mut list)
        }
    }
    if let Some(preview) = game.preview() {
        for piece in &preview.pieces {
            if piece.model.scale != 0. {
                actor(game, &piece.model, Appearance::Placement { allowed: piece.allowed }, &mut list);
            }
        }
    }
    overlays(game, &mut list);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{Assets, Mesh};
    use ee_match_api::{Material, Seat, UnitMarks};

    #[test]
    fn opaque_terrain_keeps_fog_and_corner_masks_without_changing_other_materials() {
        let mut game = Game::new(Assets::default());
        game.terrain = ee_match_api::Terrain {
            side: 4,
            height: vec![0.; 16],
            ground: vec![0; 16],
            textures: vec!["sand".into(), "detail".into()],
            opaque: vec![true, false],
            surfaces: vec![ee_match_api::Surface {
                layers: [(0, 15), (1, 5), (0, 0), (0, 0)],
                corners: [0, 1, 2, 2, 3, 0],
                ..Default::default()
            }],
            ..Default::default()
        };
        game.frame.visibility = "1".repeat(16);
        let list = build(&game);
        let sand = &list[&(-5, "sand".into())];
        let detail = &list[&(-4, "detail".into())];
        assert!(sand.ignore_file_alpha);
        assert!(!detail.ignore_file_alpha);
        assert!(!sand.vertices.is_empty());
        for (i, (ground, layer)) in sand.vertices.iter().zip(&detail.vertices).enumerate() {
            assert!((0.0..0.4).contains(&ground.color[3]));
            assert_eq!(layer.color[3], if i % 2 == 0 { ground.color[3] } else { 0. });
        }
    }

    #[test]
    fn unit_shadows_fade_with_altitude_and_leave_the_ring_when_switched_off() {
        let mut game = Game::new(Assets::default());
        let unit = Actor {
            id: 3,
            built: true,
            commandable: true,
            scale: 1.,
            pos: [0., 0., 5.],
            shadow: Some(ee_match_api::Shadow { texture: "shadow".into(), size: 2., class_scale: Some(1.) }),
            marks: Some(UnitMarks { size: 1., ..UnitMarks::default() }),
            ..Actor::default()
        };
        game.frame.actors.push(unit);
        game.selected.push(3);
        let key = (SHADOWS, String::from("shadow"));
        let list = build(&game);
        assert_eq!(list[&key].indices, [0, 3, 1, 0, 2, 3]);
        let clip = game.camera.clip(game.camera.project([-0.5, 0.5, 0.01]));
        assert_eq!(list[&key].vertices[0].clip, clip);
        game.frame.actors[0].pos[2] = 10.;
        assert!(!build(&game).contains_key(&key));
        game.frame.actors[0].pos[2] = 0.;
        game.graphics.shadows = false;
        let list = build(&game);
        assert!(!list.contains_key(&key));
        assert!(list.contains_key(&(1, "unitselection".into())));
    }

    #[test]
    fn only_the_player_material_is_tinted_even_with_a_shared_texture() {
        let mut game = Game::new(Assets::default());
        game.graphics.unit_lighting = false;
        game.graphics.shadows = false;
        game.frame.players.push(Seat { id: 1, color: [0.25, 0.5, 0.75], ..Seat::default() });
        let actor = Actor {
            owner: 1,
            built: true,
            commandable: true,
            mesh: "unit".into(),
            texture: "skin".into(),
            ..Actor::default()
        };
        game.meshes.insert(
            actor.mesh.clone(),
            Mesh {
                vertices: 3,
                materials: [false, true, false]
                    .map(|player_color| Material { texture: 0, count: 3, player_color })
                    .into(),
                indices: [0, 1, 2].repeat(3),
                frames: vec![[0.; 8]; 3],
                height: 1.,
            },
        );
        game.frame.actors.push(actor);
        let list = build(&game);
        let mesh = &list[&(2, "skin".into())];
        assert_eq!(mesh.indices, [0, 1, 2, 3, 4, 5, 0, 1, 2]);
        assert_eq!(mesh.vertices[0].color, [1.; 4]);
        assert_eq!(mesh.vertices[3].color, [0.25, 0.5, 0.75, 1.]);
        assert!(list.iter().all(|((layer, _), batch)| *layer == 2 || batch.indices.is_empty()));
    }

    #[test]
    fn rings_only_on_selection_and_bars_at_the_model_tag_in_power_health_cargo_order() {
        let mut game = Game::new(Assets::default());
        game.graphics.shadows = false;
        let unit = Actor {
            id: 3,
            owner: 1,
            hp: [10, 20],
            built: true,
            commandable: true,
            marks: Some(UnitMarks {
                size: 1.,
                bar: [0., 0., 1.],
                power: Some(1.),
                cargo_health: vec![0.],
                ..UnitMarks::default()
            }),
            ..Actor::default()
        };
        game.frame.actors.push(unit);
        let ring = (1, String::from("unitselection"));
        let bars = (4, String::new());
        let idle = build(&game);
        assert!(!idle.contains_key(&ring) && !idle.contains_key(&bars));
        game.hover = Some(3);
        let hovered = build(&game);
        assert!(!hovered.contains_key(&ring));
        let rows = &hovered[&bars].vertices;
        assert_eq!(rows.len(), (2 + 4 + 2) * 4);
        assert_eq!(rows[0].color, [0., 0., 0.7, 1.]);
        assert_eq!(rows[10].color, [0., 1., 0., 1.]);
        assert_eq!(rows[24].color, [1., 0., 0., 1.]);
        let [x, y, _] = game.camera.project([0., 0., 1.]);
        assert_eq!(rows[0].clip, game.camera.clip([x - 12., y.floor(), 0.04]));
        assert!(rows[0].clip[1] < rows[8].clip[1] && rows[8].clip[1] < rows[24].clip[1]);
        game.hover = None;
        game.selected.push(3);
        let selected = build(&game);
        let vertices = &selected[&ring].vertices;
        assert_eq!(vertices.len(), 20);
        assert_eq!(vertices[0].color, [1., 0.75, 0.5, 1.]);
        assert_eq!(selected[&ring].indices.len(), 60);
        let [x, y, _] = game.camera.clip(game.camera.project([0., 0.65, 0.]));
        assert_eq!(vertices[0].clip[..2], [x, y]);
        let marks = game.frame.actors[0].marks.as_mut().unwrap();
        marks.air = true;
        let air = build(&game);
        let [x, y, _] = game.camera.clip(game.camera.project([0., 0.5, 0.]));
        assert_eq!(air[&ring].vertices[0].clip[..2], [x, y]);
    }
}
