//! `terrain_state.rs`'s rules, each pinned (they were `ge/tmobj_tests.rs`'s, over the GE object and a mock host):
//! the texture sets, the water state and animation, the frame's materials and the colours. The visible plan itself
//! is `terrain_visible.rs`'s, pinned by `renderer/terrain_visible_golden.rs`.

use super::*;
use ee_base::math::types::{GeRectangle, GeTransformation, GeVector};
use ee_sim::terrain::TerrainField;

/// The texture of raw id `raw` (the tests' textures are ids of no table).
fn tex(raw: u64) -> Option<AnimatedTextureId> {
    AnimatedTextureId::from_raw(raw)
}

/// A w x h set (coverage 1) holding texture `100 + 10 x + y` at column x, row y.
fn texture_set(w: u32, h: u32) -> TerrainTextureSet {
    let mut set = TerrainTextureSet::new([w, h], 1);
    for x in 0..w {
        for y in 0..h {
            set.set(x, y, tex(u64::from(100 + 10 * x + y)));
        }
    }
    set
}

/// A render state and a flat terrain of w x h tiles.
fn render(w: i32, h: i32) -> (TerrainRender, TerrainField) {
    let mut terrain = TerrainField::default();
    terrain.create_flat_mesh(w, h);
    (TerrainRender::new(), terrain)
}

fn valid_points(t: &TerrainField, side: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for y in 0..side {
        for x in 0..side {
            if t.is_valid_point(x, y) {
                out.push((x, y));
            }
        }
    }
    out
}

#[test]
fn a_texture_set_holds_its_textures_by_slot() {
    let mut set = TerrainTextureSet::new([2, 3], 4);
    assert_eq!((set.size(), set.texture_at(1, 2)), ((2, 3), None));
    set.set(1, 2, tex(7));
    set.set(1, 2, tex(8));
    set.set(0, 0, tex(7));
    assert_eq!(set.texture_at(1, 2), tex(8));
    // GetTexture is the tile's slot: (x / coverage) % width, (y / coverage) % height
    assert_eq!(set.texture([9, 8]), set.texture_at(0, 2));
    set.set(0, 0, None);
    assert_eq!(set.texture_at(0, 0), None);
}

#[test]
fn media_rows_fill_mirrored_columns_and_clear_missing_slots() {
    let mut set = TerrainTextureSet::new([3, 2], 1);
    set.attach_rows(&[tex(1), tex(2), tex(3), tex(4), None, tex(6)]);
    assert_eq!(set.columns(), [tex(3), tex(6), tex(2), None, tex(1), tex(4)]);
    set.attach_rows(&[tex(7), tex(8)]);
    assert_eq!(set.columns(), [None, None, tex(8), None, tex(7), None]);
    set.clear();
    assert_eq!(set.columns(), [None; 6]);
    let mut empty = TerrainTextureSet::new([1, 0], 1);
    empty.attach_rows(&[tex(9)]);
    assert_eq!(empty.texture([0, 0]), None);
}

#[test]
fn a_new_state_has_the_default_water_and_its_registered_sets() {
    let mut r = TerrainRender::new();
    assert_eq!(r.water_timing.period, 80);
    assert_eq!(r.water_color(), [1.0; 3]);
    assert_eq!(r.register_texture_set(Some(texture_set(1, 1))), TextureSetId(0));
    assert_eq!(r.register_texture_set(None), TextureSetId(1));
    assert_eq!(r.texture_set(TextureSetId(0)).map(|s| s.texture_at(0, 0)), Some(tex(100)));
    assert!(r.texture_set(TextureSetId(1)).is_none() && r.texture_set(TextureSetId(9)).is_none());
    assert_eq!(r.valid_texture_sets()[..3], [1, 0, 0]);
    assert_eq!((r.visible_bottom_left(), r.visible_tile_size(), r.visible_rows().len()), ((0, 0), (0, 0), 0));
}

#[test]
fn the_colour_table_colours_the_terrain_points() {
    let (r, mut terrain) = render(2, 2);
    let (x, y) = valid_points(&terrain, 6)[2];
    // the colour table: up to 256 entries, the rest white
    terrain.set_color_table(&[[0.25f32, 0.5, 0.75]; 3]);
    terrain.set_color_index(x, y, 2);
    assert_eq!(r.vertex_color(&terrain, x, y), [0.25, 0.5, 0.75]);
    terrain.set_color_index(x, y, 3);
    assert_eq!(r.vertex_color(&terrain, x, y), [1.0; 3]);
}

#[test]
fn the_water_state_reads_the_set_and_recolours_underwater_points() {
    let (mut r, mut terrain) = render(3, 3);
    let colors: [u32; 3] = [7, 8, 9];
    terrain.register_color_set(&colors);
    let id = r.register_texture_set(Some(texture_set(2, 3)));
    let (x, y) = valid_points(&terrain, 8)[4];
    terrain.set_z(x, y, -0.5);
    r.set_global_water_state(&mut terrain, id, 0, 40, 2.0);
    assert_eq!(r.global_water_set(), id);
    assert_eq!(r.water_animation, [100, 101, 102, 110, 111, 112].map(tex));
    let index = terrain_mesh::water_color_index(0.5, -0.5, 3);
    assert_eq!(terrain.point(x, y).color_table_index as u32, colors[index as usize]);
    assert!(r.water_texture_indices.iter().copied().eq(terrain_water::water_texture_indices(6)));
}

fn viewport() -> GeViewport {
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, 0.6, -0.9, 0.0);
    let dir = t.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    t.m[0][3] = 4.0 - dir.x * 12.0;
    t.m[1][3] = 4.0 - dir.y * 12.0;
    t.m[2][3] = -dir.z * 12.0;
    let view = GeRectangle { bottom: 768.0, left: 0.0, right: 1024.0, top: 0.0 };
    let ortho = GeRectangle { bottom: 100.0, left: -100.0, right: 100.0, top: -100.0 };
    GeViewport::new(view, ortho, t, 0.5, 60.0, 0.9)
}

#[test]
fn a_frame_lists_its_materials_by_texture() {
    let (mut r, mut terrain) = render(6, 6);
    let v = viewport();
    r.register_texture_set(Some(texture_set(2, 2)));
    for &(x, y) in valid_points(&terrain, 14).iter().step_by(3) {
        if terrain.is_valid_tile(x, y) {
            terrain.reference_tile(x, y);
        }
    }
    r.update_visible_terrain(&terrain, &v, false);
    assert!(!r.plan().materials.is_empty() && r.plan().num_visible_tiles > 0);
    assert_eq!(r.visible_rows().len(), r.plan().rows.len());
    assert!(!r.visible_rows().is_empty());
    assert_eq!(r.visible_bottom_left(), (r.plan().bottom_left_x, r.plan().bottom_left_y));
    // the map: one entry per texture, in id order, at its first index
    let mut expected = HashMap::new();
    for (i, &texture) in r.plan().materials.iter().enumerate() {
        expected.entry(texture).or_insert(i as u32);
    }
    let entries = r.material_map_in_order().to_vec();
    assert_eq!(entries.iter().copied().collect::<HashMap<_, _>>(), expected);
    let keys: Vec<u64> = entries.iter().map(|&(t, _)| TextureOrder::Id.key(t)).collect();
    assert!(!entries.is_empty() && keys.windows(2).all(|w| w[0] < w[1]));
    for &(t, i) in &entries {
        assert_eq!(r.plan().materials.iter().position(|&m| m == t), Some(i as usize));
    }
    // the fog of war writes the visible points' visibility
    r.update_fog_of_war(&terrain, true);
    assert!(r.terrain_visibility.contains(&1.0));
    let TileRow { y, first, .. } = r.visible_rows()[0];
    let (x0, y0) = r.visible_bottom_left();
    assert_eq!(r.point_visibility(first as u32 - x0, y as u32 - y0), Some(1.0));
    // The next frame cannot inherit an old material, even if the previous
    // plan is still held by the renderer.
    let previous = r.plan().clone();
    r.material_index.insert(tex(12345), 345);
    r.terrain_map.push((tex(12345), 345));
    r.update_visible_terrain(&terrain, &v, false);
    assert_eq!(r.material_map_in_order(), entries);
    assert_eq!(previous.materials, r.plan().materials);
    assert!(r.material_index.is_empty());
}

#[test]
fn the_water_animation_steps_by_whole_periods() {
    let (mut r, mut terrain) = render(2, 2);
    let id = r.register_texture_set(Some(texture_set(2, 1)));
    terrain.register_color_set(&[1]);
    r.set_global_water_state(&mut terrain, id, 0, 100, 1.0);
    r.water_materials = vec![None; 2];
    let mut clock = WaterClock::At(1000);
    r.update_water_animation(&mut clock, 1099);
    assert_eq!(r.water_timing.frame, 0, "not a whole period yet");
    r.update_water_animation(&mut clock, 1350);
    assert_eq!(r.water_timing.frame, 1, "three periods over two frames");
    assert_eq!(clock, WaterClock::At(1300));
    // each material shows frame (frame + i) % 2 of the set's row 1 (its slot: row 1 % height 1)
    assert_eq!(r.water_textures(), [tex(110), tex(100)]);
    assert_eq!(r.water_animation, [tex(110), tex(100)]);
}

#[test]
fn empty_or_paused_water_preserves_the_frame_and_the_shared_clock() {
    let (mut r, mut terrain) = render(2, 2);
    terrain.register_color_set(&[1]);
    let mut clock = WaterClock::At(1000);
    let missing = r.register_texture_set(None);
    r.set_global_water_state(&mut terrain, missing, 0, 80, 1.0);
    r.water_timing.frame = 1;
    r.update_water_animation(&mut clock, 1500);
    assert_eq!(clock, WaterClock::At(1000));
    assert_eq!(r.water_timing.frame, 1);
    assert!(r.water_animation.is_empty());

    let set = r.register_texture_set(Some(texture_set(2, 1)));
    r.set_global_water_state(&mut terrain, set, 0, 0, 1.0);
    clock = WaterClock::Restarted;
    let before = r.water_animation.clone();
    r.update_water_animation(&mut clock, 1500);
    assert_eq!(clock, WaterClock::Restarted);
    assert_eq!(r.water_timing.frame, 1);
    assert_eq!(r.water_animation, before);
    r.set_global_water_state(&mut terrain, set, 0, 100, 1.0);
    r.update_water_animation(&mut clock, 1550);
    assert_eq!(clock, WaterClock::At(1500));
    assert_eq!(r.water_timing.frame, 1);
}

#[test]
fn a_restarted_water_animation_runs_from_time_and_frame_zero() {
    let (mut r, mut terrain) = render(2, 2);
    let id = r.register_texture_set(Some(texture_set(2, 1)));
    terrain.register_color_set(&[1]);
    r.set_global_water_state(&mut terrain, id, 0, 100, 1.0);
    r.water_materials = vec![None; 2];
    // a history: the shared clock at 1050 and this map's frame at 1
    let mut scene = crate::renderer::scene_state::SceneView::default();
    scene.terrain_water = WaterClock::At(1050);
    r.water_timing.frame = 1;
    scene.restart_terrain_water();
    r.update_water_animation(&mut scene.terrain_water, 1350);
    // 13 periods from 0 over two frames, whatever came before
    assert_eq!(r.water_timing.frame, 1);
    assert_eq!(scene.terrain_water, WaterClock::At(1300));
}

#[test]
fn space_cliff_textures_are_kept_until_replaced() {
    let mut r = TerrainRender::new();
    r.set_space_cliff_textures(&[tex(5), tex(6)]);
    assert_eq!(r.space_cliff_texture_count(), 2);
    assert_eq!(r.space_cliff_textures, [tex(5), tex(6)]);
    r.set_space_cliff_textures(&[tex(7)]);
    assert_eq!(r.space_cliff_textures, [tex(7)]);
}

/// A tile's texture slot tiles the set's grid by its coverage.
#[test]
fn texture_set_slots_tile_the_grid() {
    let set = TerrainTextureSet::new([2, 3], 4);
    assert_eq!(set.slot([0, 0]), Some([0, 0]));
    assert_eq!(set.slot([5, 13]), Some([1, 0]));
    assert_eq!(set.slot([9, 9]), Some([0, 2]));
}

#[test]
fn empty_sets_and_missing_slots_cannot_alias_a_texture() {
    for (size, coverage) in [([0, 3], 1), ([2, 0], 1), ([2, 3], 0)] {
        let mut set = TerrainTextureSet::new(size, coverage);
        set.set(0, 0, tex(7));
        assert_eq!(set.texture([0, 0]), None);
    }
    let mut set = TerrainTextureSet::new([2, 3], 1);
    set.set(1, 0, tex(7));
    set.set(0, 3, tex(8));
    assert_eq!(set.texture_at(0, 3), None);
    assert_eq!(set.texture_at(1, 0), tex(7));
    assert_eq!(set.texture_at(2, 0), None);
}

/// The points of a map, counting how often one is read.
struct Counted<'a>(RenderPoints<'a>, std::cell::Cell<usize>);

impl TerrainPoints for Counted<'_> {
    fn size(&self) -> (u32, u32) {
        self.0.size()
    }
    fn point(&self, x: u32, y: u32) -> Option<PointFacts> {
        self.1.set(self.1.get() + 1);
        self.0.point(x, y)
    }
    fn revision(&self) -> Option<&PointsRevision> {
        self.0.revision()
    }
}

#[test]
fn the_map_s_points_are_lit_again_only_after_an_edit_or_with_other_lights() {
    use crate::renderer::terrain::{PointCache, TerrainLights};
    let (r, mut terrain) = render(6, 6);
    let (mut cache, view) = (PointCache::default(), PointRect { x: 0, y: 0, w: 13, h: 13 });
    // the points read, and the chunks that went up
    let mut refresh = |terrain: &TerrainField, lights: &TerrainLights| {
        let points = Counted(r.points(terrain), Default::default());
        let uploads = cache.refresh(&points, lights, view);
        if let [upload] = &uploads[..] {
            assert_eq!(upload.texels, crate::renderer::terrain::chunk_texels(&r.points(terrain), lights, upload.rect));
        }
        (points.1.get() > 0, uploads.len())
    };
    let day = TerrainLights { ambient: [0.5; 3], lights: Vec::new() };
    assert_eq!(refresh(&terrain, &day), (true, 1));
    assert_eq!(refresh(&terrain, &day), (false, 0), "nothing changed");
    let (x, y) = valid_points(&terrain, 13)[20];
    terrain.set_z(x, y, 1.5);
    assert_eq!(refresh(&terrain, &day), (true, 1), "a height");
    terrain.set_color_table(&[[0.25; 3]]);
    assert_eq!(refresh(&terrain, &day), (true, 1), "the colours");
    terrain.set_z(x, y, 1.5);
    assert_eq!(refresh(&terrain, &day), (true, 0), "an edit to the same height");
    assert_eq!(refresh(&terrain, &day), (false, 0));
    let dusk = TerrainLights { ambient: [0.25; 3], lights: Vec::new() };
    assert_eq!(refresh(&terrain, &dusk), (true, 1), "the lights");
    assert_eq!(refresh(&terrain, &dusk), (false, 0));
    // another map of the same size
    let (_, mut other) = render(6, 6);
    other.set_z(x, y, 0.5);
    assert_eq!(refresh(&other, &dusk), (true, 1), "another map");
}
