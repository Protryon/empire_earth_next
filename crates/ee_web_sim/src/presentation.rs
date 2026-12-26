//! Read only after a complete step, and send no live simulation references.
use ee_sim::{
    ids::PlayerId,
    units::world_save::NativeSession,
    world::{PlayerView, UnitView},
    World,
};
use ee_web_api::{Actor, Frame, Response, Seat, Terrain};

fn terrain(world: &World) -> Terrain {
    let map = world.map().expect("skirmish terrain");
    let side = map.size();
    let mut data = Terrain { side: side as u32, ..Default::default() };
    for y in 0..side {
        for x in 0..side {
            let tile = map.tile(x, y);
            data.height.push(tile.map_or(0., |t| t.height()));
            data.ground.push(tile.map_or(-1, |t| t.terrain_type().raw() as i16));
        }
    }
    data
}

fn seats(world: &World) -> Vec<Seat> {
    (1..PlayerId::MAX_SLOTS)
        .filter_map(|i| {
            let p = world.player(PlayerId::from_index(i)?)?;
            let saved = &p.saved;
            Some(Seat {
                id: i as u8,
                slot: p.rts.slot,
                human: p.is_human(),
                color: PlayerView::from_player(p).color(),
                resources: std::array::from_fn(|r| saved.resource_caps[r + 2]),
                population: [saved.population_count, ee_sim::units::player_econ::base_population_limit(world, p)],
                result: saved.game_result,
                epoch: p
                    .objects
                    .technologies
                    .and_then(|id| world.tech().tree(id))
                    .map_or(0, |t| t.current_epoch as u32),
            })
        })
        .collect()
}

fn frame(world: &World, local: PlayerId) -> Frame {
    let map = world.map().expect("skirmish terrain");
    let side = map.size();
    let mut visibility = String::with_capacity((side * side) as usize);
    let reveal = world.player(local).is_some_and(|p| p.rts.sees_all);
    for y in 0..side {
        for x in 0..side {
            let visible = map.tile(x, y).map_or(0, |t| if reveal { 2 } else { t.visibility(local.index()).min(2) });
            visibility.push((b'0' + visible as u8) as char);
        }
    }
    let mut actors = Vec::new();
    for (id, unit) in world.units().iter() {
        if !unit.rts.is_valid || unit.rts.is_queued_for_delete {
            continue;
        }
        let Some(class) = unit.unit.unit_class else { continue };
        let Some([x, y]) = unit.rts.tile_xy else { continue };
        if x < 0 || y < 0 || x as i64 >= side || y as i64 >= side {
            continue;
        }
        let owner = unit.rts.player.map_or(0, |p| p.raw());
        let sight = visibility.as_bytes()[(i64::from(y) * side + i64::from(x)) as usize];
        if owner != local.raw() && (sight < b'2' || unit.complex.is_cloaked) {
            continue;
        }
        let Some(view) = UnitView::from_world_id(world, id) else { continue };
        let is_complex = view.is_complex();
        let model = &unit.physical_model;
        let pos = if is_complex {
            view.location()
        } else {
            [x as f32 + 0.5, y as f32 + 0.5, map.tile(x.into(), y.into()).map_or(0., |t| t.height())]
        };
        let max = view.stats().map_or(unit.unit.hit_points, |c| c.max_hit_points() as i32);
        let graphic = view.stats().and_then(|s| s.links().model).or_else(|| view.class().and_then(|c| c.links().model));
        let (mesh, texture) = world
            .graphics()
            .lookup(graphic)
            .map(|row| crate::models::names(&row.definition.names[..], unit.complex.animation as usize))
            .unwrap_or_default();
        actors.push(Actor {
            mesh,
            texture,
            id: unit.rts.unit_id,
            owner,
            class: class.raw(),
            pos,
            yaw: model.location.yaw(),
            scale: if is_complex { model.scale } else { view.stats().map_or(1., |s| s.scale()) },
            frame: model.frame,
            action: unit.complex.current_physics_action,
            hp: [unit.unit.hit_points, max],
            resource: unit.unit.resource_type.stock_index(),
            amount: unit.unit.resource_amount,
            built: !is_complex || unit.complex.is_built,
            commandable: is_complex && unit.complex.is_commandable,
            production: unit.complex.production_time,
            queue: if owner == local.raw() && is_complex {
                (0..view.build_queue_len())
                    .filter_map(|i| view.build_queue_technology(i).map(|t| t.raw() as u32))
                    .collect()
            } else {
                Vec::new()
            },
            current: unit.complex.current_research.map(|t| t.raw() as u32),
        });
    }
    let choices = crate::technology::menu(world, local, &actors);
    Frame { choices, local: local.raw(), actors, players: seats(world), visibility, ..Default::default() }
}

pub(super) fn snapshot(session: &NativeSession, full: bool) -> Response {
    let local = session.local_player().expect("local seat");
    let sample = session.sample();
    let mut reply = session.inspect(|world| Response {
        terrain: full.then(|| terrain(world)),
        frame: frame(world, local),
        models: Vec::new(),
    });
    reply.frame.pt = sample.completed;
    reply.frame.ms = sample.ms;
    reply.frame.checksum = sample.oos;
    reply.frame.inputs = session.processed_inputs();
    reply
}
