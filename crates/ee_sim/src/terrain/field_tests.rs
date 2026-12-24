//! `field.rs`'s rules, each pinned (the renderer's former `tmobj_golden.rs` replayed the whole of the original
//! class over the field and the renderer's mesh together).

use super::*;
use ee_base::fs::field_io::BufferIo;
const END_OF_FILE: ee_base::fs::Result<()> = Err(ee_base::fs::Error::EndOfFile);

fn field(w: i32, h: i32) -> TerrainField {
    let mut f = TerrainField::new(5000);
    f.create_flat_mesh(w, h);
    f
}

fn valid_points(f: &TerrainField, side: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for y in 0..side {
        for x in 0..side {
            if f.is_valid_point(x, y) {
                out.push((x, y));
            }
        }
    }
    out
}

#[test]
fn a_new_field_is_empty_with_the_default_planes_and_range() {
    let f = TerrainField::default();
    assert_eq!(f.space_tile_count(), 0);
    assert_eq!(f.minimum_z(), f32::MAX);
    assert_eq!(f.maximum_z(), -f32::MAX);
    assert_eq!(f.planes()[2].normal.z, 1.0);
    assert_eq!(f.tile_row_count(), 0);
    assert!(!f.is_valid_point(0, 0));
}

#[test]
fn the_flat_mesh_is_a_diamond_of_up_normals_at_height_zero() {
    let mut f = field(3, 2);
    assert_eq!(f.tile_row_count(), 5);
    let points = valid_points(&f, 8);
    let expected: u32 = mesh::flat_mesh(3, 2).point_rows.iter().map(|&(s, e)| e - s + 1).sum();
    assert_eq!(points.len() as u32, expected);
    for &(x, y) in &points {
        let pt = f.point(x, y);
        assert_eq!(pt.z, 0.0);
        assert_eq!(pt.normal.unwrap().z, 1.0);
    }
    assert_eq!(f.minimum_z(), 0.0);
    // a point's height widens the range; the edges are the diamond's
    let (x, y) = points[3];
    f.set_z(x, y, -2.5);
    f.set_z(x, y, 4.0);
    assert_eq!(f.minimum_z(), -2.5);
    assert_eq!(f.maximum_z(), 4.0);
    assert_eq!(f.z(x, y), 4.0);
    assert!(f.is_edge_tile(1, 0, MapEdge::Left)); // x + y == height - 1
    assert!(!f.is_edge_tile(1, 1, MapEdge::Any));
}

#[test]
fn tile_edits_follow_the_header() {
    let mut f = field(4, 4);
    assert!(f.is_valid_tile(4, 3));
    f.reference_tile(4, 3);
    assert_eq!(f.tile(4, 3).reference_count, 2, "a first reference counts two");
    f.reference_tile(4, 3);
    assert_eq!(f.tile(4, 3).reference_count, 3);
    f.dereference_tile(4, 3);
    assert_eq!(f.tile(4, 3).reference_count, 2);
    f.set_tile_reference_count(4, 3, 0x10007u32 as u16);
    assert_eq!(f.tile(4, 3).reference_count, 7, "the count is truncated to 16 bits");
    f.set_texture_set(4, 3, 0x105u32 as u8);
    assert_eq!(f.tile(4, 3).texture_set_id, 5);
    f.set_is_water(4, 3, true);
    assert_eq!(f.tile(4, 3).water_info, 1);
    f.set_is_space(4, 3, true);
    assert_eq!(f.space_tile_count(), 1);
    assert!(f.is_space_tile(4, 3));
    assert!(!f.is_space_tile(400, 3), "off the map");
    // a space map ignores SetIsWater; SetWaterInfo keeps the space bit
    f.set_is_water(4, 3, false);
    assert_eq!(f.tile(4, 3).water_info & 0x80, 0x80);
    f.set_water_info(4, 3, 0x1e);
    assert_eq!(f.tile(4, 3).water_info, 0x9e);
    f.set_is_space(4, 3, false);
    assert_eq!(f.space_tile_count(), 0);
    assert_eq!(f.tile(4, 3).water_info & 0x80, 0);
}

#[test]
fn set_is_space_on_row_zero_recomputes_no_shoreline() {
    let mut f = field(3, 3);
    let x = f.tile_rows()[0].start;
    // a neighbour's water info that a shoreline pass would rewrite
    f.set_water_info(x, 1, 0x1e);
    f.set_is_space(x, 0, true);
    assert_eq!(f.tile(x, 1).water_info, 0x1e, "the unsigned loop from y - 1 runs no row");
}

#[test]
fn colour_sets_pick_by_the_fractal_and_the_water_by_depth() {
    let mut f = field(2, 2);
    let colors: [u32; 5] = [10, 11, 12, 13, 14];
    assert_eq!(f.register_color_set(&colors), ColorSetId(0));
    let (x, y) = (3, 0);
    f.set_color_set(x, y, ColorSetId(0));
    // Seed 5000 gives 0.47056… at (3, 0), rounding to index 2 of 5.
    assert_eq!(f.point(x, y).color_table_index, 12);
    f.set_color_index(x, y, 200);
    assert_eq!(f.point(x, y).color_table_index, 200);
    // the water colour at the default scale, -1/1.4
    f.set_z(x, y, -1.4);
    f.set_water_color_set(x, y);
    let index = mesh::water_color_index(-0.71428573, -1.4, 5);
    assert_eq!(f.point(x, y).color_table_index as u32, colors[index as usize]);
}

#[test]
fn the_water_colours_recolour_underwater_points() {
    let mut f = field(3, 3);
    let colors: [u32; 3] = [7, 8, 9];
    f.register_color_set(&colors);
    let (x, y) = valid_points(&f, 8)[4];
    f.set_z(x, y, -0.5);
    let (dx, dy) = valid_points(&f, 8)[5];
    f.set_color_index(dx, dy, 77);
    f.set_water_colors(ColorSetId(0), 2.0);
    let index = mesh::water_color_index(0.5, -0.5, 3);
    assert_eq!(f.point(x, y).color_table_index as u32, colors[index as usize]);
    assert_eq!(f.point(dx, dy).color_table_index, 77, "a dry point keeps its colour");
}

#[test]
fn a_saved_field_loads_back_with_its_heights_tiles_and_normals() {
    let mut p = field(4, 3);
    let points = valid_points(&p, 10);
    for (k, &(x, y)) in points.iter().enumerate() {
        p.set_z(x, y, k as f32 * 0.25 - 1.0);
        p.set_color_index(x, y, k as u8);
    }
    let (tx, ty) = *points.iter().find(|&&(x, y)| p.is_valid_tile(x, y)).unwrap();
    p.set_water_info(tx, ty, 0x1e);
    let mut out = BufferIo::writer();
    assert_eq!(p.save(&mut out), Ok(()));
    let mut q = TerrainField::new(42);
    assert_ne!(q.fractal, p.fractal);
    let mut valid = [0u8; 256];
    valid[0] = 1;
    let mut input = BufferIo::reader(out.bytes.clone());
    assert_eq!(q.load(&mut input, &valid), Ok(()));
    assert_eq!(q.fractal_seed(), p.fractal_seed());
    assert_eq!(q.fractal, p.fractal);
    assert_eq!(valid_points(&q, 10), points);
    for &(x, y) in &points {
        assert_eq!(q.z(x, y), p.z(x, y));
        assert_eq!(q.point(x, y).color_table_index, p.point(x, y).color_table_index);
        assert!(q.point(x, y).normal.is_some(), "every normal recomputed");
    }
    assert_eq!(q.tile(tx, ty).water_info, 0x1e);
    assert_eq!(q.minimum_z(), -1.0);
    // a truncated file fails and keeps what it read
    let mut short = BufferIo::reader(out.bytes[..20].to_vec());
    assert_eq!(q.load(&mut short, &valid), END_OF_FILE);
}

/// Found by fuzzing (docs/progress/fuzzing.md): such a height ended the process in `GetQuantizedVersion`'s verify.
#[test]
fn a_loaded_height_without_a_normal_fails_the_load() {
    let p = field(1, 1);
    let mut out = BufferIo::writer();
    assert_eq!(p.save(&mut out), Ok(()));
    // the points follow the size and the tiles; each is a height and a colour byte, and the seed comes last
    let points = valid_points(&p, 8).len();
    let first = out.bytes.len() - 4 - 5 * points;
    for z in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
        let mut bytes = out.bytes.clone();
        bytes[first..first + 4].copy_from_slice(&z.to_le_bytes());
        let mut q = TerrainField::new(42);
        assert_eq!(q.load(&mut BufferIo::reader(bytes), &[1; 256]), Err(ee_base::fs::Error::Failed), "{z}");
        assert!(valid_points(&q, 8).iter().all(|&(x, y)| q.point(x, y).normal.is_some()));
    }
}

#[test]
fn a_loaded_tile_naming_an_unregistered_set_reads_zero() {
    let mut p = field(3, 3);
    let tiles: Vec<(u32, u32)> = valid_points(&p, 8).into_iter().filter(|&(x, y)| p.is_valid_tile(x, y)).collect();
    p.set_texture_set(tiles[0].0, tiles[0].1, 1);
    p.set_texture_set(tiles[1].0, tiles[1].1, 2);
    let mut out = BufferIo::writer();
    assert_eq!(p.save(&mut out), Ok(()));
    let mut q = field(1, 1);
    // sets 0 and 2 registered, 1 a NULL slot
    let mut valid = [0u8; 256];
    valid[0] = 1;
    valid[2] = 1;
    let mut input = BufferIo::reader(out.bytes);
    assert_eq!(q.load(&mut input, &valid), Ok(()));
    assert_eq!(q.tile(tiles[0].0, tiles[0].1).texture_set_id, 0, "the NULL slot is not registered");
    assert_eq!(q.tile(tiles[1].0, tiles[1].1).texture_set_id, 2);
}

#[test]
fn colour_samples_wrap_every_64_points_in_both_directions() {
    let mut f = field(72, 72);
    let palette: Vec<u32> = (0..256).collect();
    let set = f.register_color_set(&palette);
    for (x, y, expected) in [(32, 39, 110), (39, 32, 137)] {
        for (dx, dy) in [(0, 0), (64, 0), (0, 64), (64, 64)] {
            f.set_color_set(x + dx, y + dy, set);
            assert_eq!(f.point(x + dx, y + dy).color_table_index, expected);
        }
    }
}

#[test]
fn zero_is_a_real_seed_and_an_uninitialized_map_has_no_noise() {
    let mut zero = TerrainField::new(0);
    let mut one = TerrainField::new(1);
    let mut empty = TerrainField::default();
    let palette: Vec<u32> = (0..256).collect();
    for (f, expected) in [(&mut zero, 15), (&mut one, 198), (&mut empty, 0)] {
        f.create_flat_mesh(2, 2);
        let set = f.register_color_set(&palette);
        f.set_color_set(3, 0, set);
        assert_eq!(f.point(3, 0).color_table_index, expected);
    }
}

#[test]
fn terrain_keeps_its_callers_colour_seed() {
    let capture = TerrainField::new(1);
    let live = TerrainField::new(1234);
    assert_eq!(capture.fractal_seed(), 1);
    assert_eq!(live.fractal_seed(), 1234);
}

#[test]
fn visible_window_belongs_to_the_rendered_map() {
    let first = TerrainField::new(5000);
    let other = TerrainField::new(5000);
    let window = VisibleWindow { origin: (4, 7), size: (24, 19), rows: 17 };
    first.set_visible_window(window);
    assert_eq!(first.visible_window(), window);
    assert_eq!(other.visible_window(), VisibleWindow::default());
}

#[test]
fn every_edit_of_the_points_makes_another_revision() {
    let mut f = field(3, 3);
    let mut seen = vec![f.points_revision().clone()];
    let (x, y) = valid_points(&f, 8)[4];
    let mut edited = |f: &TerrainField, what: &str| {
        assert!(!seen.contains(f.points_revision()), "{what}");
        seen.push(f.points_revision().clone());
    };
    f.set_z(x, y, -2.0);
    edited(&f, "a height");
    f.compute_vertex_normal(x, y);
    edited(&f, "a normal");
    f.set_color_index(x, y, 3);
    edited(&f, "a colour index");
    let set = f.register_color_set(&[1, 2, 3]);
    f.set_color_set(x, y, set);
    edited(&f, "a colour set");
    f.set_water_colors(set, 2.0);
    edited(&f, "the water's colours");
    f.set_color_table(&[[0.5; 3]; 4]);
    edited(&f, "the colour table");
    let mut file = BufferIo::writer();
    f.save(&mut file).unwrap();
    assert_eq!(seen.last(), Some(f.points_revision()), "a save changes nothing");
    f.load(&mut BufferIo::reader(file.bytes), &[1; 256]).unwrap();
    assert!(!seen.contains(f.points_revision()), "a load");
    // two terrains made by the same edits are still two
    assert_ne!(field(3, 3).points_revision(), field(3, 3).points_revision());
}
