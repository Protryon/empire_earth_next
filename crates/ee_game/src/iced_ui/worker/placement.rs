//! The match hosts have already picked the cursor tile. Build and release
//! the regular placement ghosts during the local form read. Only the poses
//! and footprint edges leave the simulation.
use super::Query;
use ee_play::placement::{Edge, Gate, Piece, Preview};
use ee_sim::{
    app::ghosts,
    ids::{ClassId, PlayerId, SavedUnitId, TechnologyId},
    units::{
        ghost_body::{self, GhostRecords},
        ghost_make, ucb_gate,
    },
    World,
};
use ee_web_api::Actor;

pub(super) fn read(
    owner: &'static crate::sim_world::WorldCell,
    world: &mut World,
    seat: PlayerId,
    query: &Query,
) -> Option<Preview> {
    let cursor = query.cursor?;
    if cursor.tech != query.command || !matches!(query.targeting.as_str(), "place" | "wall" | "gate") {
        return None;
    }
    let map = world.map()?;
    let [x, y] = cursor.tile;
    let side = map.size() as i32;
    if !(0..side).contains(&x) || !(0..side).contains(&y) || !map.terrain.is_valid_tile(x as u32, y as u32) {
        return None;
    }
    let side = side as f32;
    if cursor.start.is_some_and(|p| p.iter().any(|&n| !n.is_finite() || n < 0. || n >= side)) {
        return None;
    }
    let unit = world.units().get_by_saved(SavedUnitId::new(*query.selected.first()?))?;
    if unit.rts.player != Some(seat) {
        return None;
    }
    let producer = unit.unit.unit_class?;
    let choice = ee_web_sim::production_choice(world, seat, producer, query.command)?;
    if !choice.place
        || !choice.available
        || choice.gate != (query.targeting == "gate")
        || choice.wall != (query.targeting == "wall")
        || (cursor.start.is_some() && !choice.wall)
    {
        return None;
    }

    let shared = world.shared.clone();
    let ghosts = &shared.ghost_units;
    let player = Some(world.player(seat)?.handle());
    let kind = ClassId::new(choice.product);
    let mut result = Preview { cursor, gates: Vec::new(), pieces: Vec::new(), edges: Vec::new() };
    let host = &mut crate::gamecpp::ghost_preview::footprint(owner, ghosts);
    if choice.wall {
        let tiles = cursor.start.map_or_else(
            || vec![cursor.tile],
            |start| {
                let end = ee_base::math::types::Ge2DPoint::new(x as f32 + 0.5, y as f32 + 0.5);
                crate::hud::main_form::wall_tiles(start, end)
            },
        );
        let tech = TechnologyId::new(i32::try_from(query.command).ok()?);
        crate::ui_host::screen_actions::preview_wall_rust(owner, &shared, &tiles, tech, Some(seat), world);
    } else if choice.gate {
        let mut survey = ucb_gate::game::OwnedGate(owner);
        for (handle, direction) in ucb_gate::gate_highlights(&mut survey, player, producer, world) {
            if let Some(wall) = world.units().get_by_handle(Some(handle)) {
                if let Some(tile) = wall.rts.tile_xy {
                    result.gates.push(Gate { wall: wall.rts.unit_id, tile, direction });
                }
            }
        }
        let Some(site) = result.gates.iter().find(|g| g.tile == cursor.tile) else { return Some(result) };
        let class = GhostRecords::class(world, kind).handle?;
        ghost_make::create_gate(host, 0., Some(class), player, world);
        ghost_body::preview_marked_gate(world, cursor.tile, site.direction);
    } else {
        ghost_make::create(host, kind, player, 0., false, world);
        let [a, b] = [x as f32 + 0.5, y as f32 + 0.5];
        let height = world.mesh_height(a, b);
        ghost_body::preview_position(host, true, [a, b, height], world);
    }
    ghosts.set_visible(true);
    let mut parts = ghosts.draw_cursor(world);
    while let Some(obj) = parts.next_in(world) {
        let Some(class) = world.class(obj.class.kind) else { continue };
        let g = obj.fields;
        if class.fields.is_land_building_class {
            let heights = std::array::from_fn(|x| std::array::from_fn(|y| g.heights[x * 12 + y]));
            ee_render::scene::unit_marks::placement_edges(
                class.fields.tile_size as i32,
                [g.tile_x, g.tile_y],
                &heights,
                &g.footprint,
                |blocked, a, b| {
                    result.edges.push(Edge { blocked, from: [a.x, a.y, a.z], to: [b.x, b.y, b.z] });
                },
            );
        }
        let Some(stats) = world.upgrade(obj.upgrade) else { continue };
        let Some(row) = world.graphics().lookup(stats.links.model) else { continue };
        let (mesh, texture) = ee_web_sim::models::names(&row.definition.names[..], g.animation as usize);
        let t = obj.transformation;
        let model = Actor {
            class: obj.class.kind.raw(),
            owner: seat.raw(),
            mesh,
            texture,
            pos: [t.m[0][3], t.m[1][3], t.m[2][3] + 0.001],
            yaw: t.yaw(),
            scale: stats.fields.scale,
            frame: g.frame as u32,
            built: true,
            resource: -1,
            ..Actor::default()
        };
        result.pieces.push(Piece { model, allowed: g.can_place });
    }
    ghosts.set_visible(false);
    ghosts::clear_in(world);
    Some(result)
}
