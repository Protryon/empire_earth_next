//! Publish the static terrain once per map. The desktop mesh and the streamed
//! renderer both use the registered database rows, including empty slots.
//! Only names and compact indices cross the process boundary.
use crate::gamecpp::db_media;
use ee_match_api::{Surface, Terrain};
use ee_render::renderer::{
    terrain_state::TextureGrid,
    terrain_visible::{texture_ranks, tile_layers, tile_triangles, water_alpha, water_phase},
    terrain_water::water_texture_indices,
    texture_files::no_alpha,
};
use ee_sim::terrain::{MapEdge, TerrainField};
use std::collections::BTreeMap;

fn textures(data: &mut Terrain) -> Vec<Option<TextureGrid<u16>>> {
    // Index zero is the blank material for a missing database row.
    data.textures.push(String::new());
    data.opaque.push(false);
    let mut names = BTreeMap::new();
    (0..db_media::terrains_len())
        .map(|row| {
            let t = db_media::terrain_get(row as i32)?;
            let fields = db_media::terrain_record(t);
            let request = db_media::terrain_texture_request(t);
            let opaque = no_alpha(request.pixel_depth, request.has_alpha);
            let mut grid = TextureGrid::new(fields.texture_size(), fields.texture_tile_coverage.max(0) as u32);
            let rows = db_media::terrain_images(t)
                .into_iter()
                .map(|name| {
                    let name = name?;
                    let next = u16::try_from(data.textures.len()).ok()?;
                    Some(*names.entry((name.clone(), opaque)).or_insert_with(|| {
                        data.textures.push(name);
                        data.opaque.push(opaque);
                        next
                    }))
                })
                .collect::<Vec<_>>();
            grid.attach_rows(&rows);
            if fields.is_water {
                data.water = grid.columns().iter().map(|slot| slot.unwrap_or_default()).collect();
                data.period = fields.water_animation_period.max(0) as u32;
            }
            Some(grid)
        })
        .collect()
}

fn corners(field: &TerrainField, x: i32, y: i32) -> [u8; 6] {
    let edge = |e| field.is_edge_tile(x, y, e);
    let triangles =
        tile_triangles(edge(MapEdge::Left), edge(MapEdge::Top), edge(MapEdge::Right), edge(MapEdge::Bottom));
    let mut result = [0; 6];
    for (dst, &src) in result.iter_mut().zip(triangles.iter().flatten()) {
        *dst = src as u8;
    }
    result
}

fn mask(alpha: [f32; 4]) -> u8 {
    alpha.into_iter().enumerate().fold(0, |bits, (i, a)| bits | (u8::from(a > 0.) << i))
}

pub(super) fn snapshot(world: &ee_sim::World) -> Terrain {
    let map = world.map().expect("skirmish terrain");
    let side = map.size();
    let mut data = Terrain { side: side as u32, colors: db_media::terrain_colors(), ..Default::default() };
    let grids = textures(&mut data);
    let ranks = texture_ranks(&grids, &[]);
    let rank = |id: u16| ranks.get(&id).map_or(0, |r| u64::from(*r) + 1);
    let phases: Vec<_> = water_texture_indices(data.water.len() as i32).collect();
    let field = &map.terrain;
    let mut surfaces = BTreeMap::new();
    for y in 0..side {
        for x in 0..side {
            let tile = map.tile(x, y);
            let xy = [x as u32, y as u32];
            let [col, row] = xy;
            data.height.push(tile.map_or(0., |t| t.height()));
            data.tint.push(if field.is_valid_point(col, row) { field.point(col, row).color_table_index } else { 0 });
            if tile.is_none() || !field.is_valid_tile(col, row) {
                data.ground.push(-1);
                continue;
            }
            let pos = [x as i32, y as i32];
            let layers = tile_layers(
                field.view(),
                pos,
                false,
                0,
                |id| grids.get(id.0 as usize).and_then(Option::as_ref).and_then(|g| g.texture(xy)).unwrap_or_default(),
                rank,
            );
            let mut surface = Surface { corners: corners(field, pos[0], pos[1]), ..Default::default() };
            for (dst, (id, alpha)) in surface.layers.iter_mut().zip(layers.into_iter().flatten()) {
                *dst = (id, mask(alpha));
            }
            surface.layers.sort_by_key(|&(id, bits)| if bits == 0 { u64::MAX } else { rank(id) });
            if !data.water.is_empty() && field.is_water_tile(col, row) {
                surface.water_mask = mask(water_alpha(field.tile(col, row).water_info));
                surface.phase = water_phase(&phases, pos) as u16;
            }
            let id = surfaces.entry(surface).or_insert_with(|| {
                data.surfaces.push(surface);
                (data.surfaces.len() - 1) as i32
            });
            data.ground.push(*id);
        }
    }
    data
}
