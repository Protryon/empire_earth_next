//! Read only after a complete step, and send no live simulation references.
use ee_data::known::unit as known;
use ee_match_api::{Abilities, Actor, Frame, Response, Seat, Terrain};
use ee_sim::unit_ids::EEUnitCategory as Category;
use ee_sim::{
    ids::PlayerId,
    units::world_save::NativeSession,
    world::{PlayerView, UnitView},
    World,
};
use std::collections::BTreeMap;

fn seats(world: &World, local: PlayerId) -> Vec<Seat> {
    let viewer = world.player(local);
    (1..PlayerId::MAX_SLOTS)
        .filter_map(|i| {
            let p = world.player(PlayerId::from_index(i)?)?;
            let saved = &p.saved;
            Some(Seat {
                id: i as u8,
                slot: p.rts.slot,
                human: p.is_human(),
                enemy: viewer.is_some_and(|s| s.saved.enemies.get(i).is_some_and(|&v| v != 0)),
                ally: viewer.is_some_and(|s| PlayerView::from_player(s).allies().contains(&p.handle())),
                chat_channels: viewer.map_or([false; 4], |sender| {
                    use ee_sim::netmsg::bodies::{Simulation, View};
                    std::array::from_fn(|kind| {
                        View(world).chat_observer(sender.handle(), p.handle(), kind as u32).is_some()
                    })
                }),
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

/// Send only local candidates, never the world's handles. The page uses
/// these lists to cycle synchronously even with the worker busy or paused.
fn shortcuts(world: &World, local: PlayerId) -> ee_match_api::Shortcuts {
    use ee_hud::shortcuts::{self, Aircraft, UnitSelection};
    let all = shortcuts::snapshot(world, local, &[], false, [0.; 2], &mut Vec::new());
    let ids = |unit_type, idle_workers, idle_military| {
        let rule = UnitSelection { unit_type, idle_workers, idle_military, select_all: true };
        shortcuts::candidates(rule, &all).into_iter().rev().map(|(_, id)| id).collect::<Vec<_>>()
    };
    ee_match_api::Shortcuts {
        idle_workers: ids(Some(known::CITIZEN), true, false),
        idle_military: ids(None, false, true),
        town_centers: ids(Some(known::B_TOWN_CENTER), false, false),
        buildings: shortcuts::buildings()
            .filter_map(|(key, class)| {
                let units = ids(Some(class), false, false);
                (!units.is_empty()).then_some((key as u32, units))
            })
            .collect(),
        aircraft: shortcuts::AIRCRAFT_KEYS
            .into_iter()
            .zip(Aircraft::ALL)
            .filter_map(|(key, kind)| {
                let units = all
                    .iter()
                    .filter(|u| shortcuts::selectable_aircraft(u, kind))
                    .map(|u| u.unit_id)
                    .collect::<Vec<_>>();
                (!units.is_empty()).then_some((key as u32, units))
            })
            .collect(),
    }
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
    let mut cargo = Vec::new();
    let mut abilities = BTreeMap::new();
    for (id, unit) in world.units().iter() {
        if !unit.rts.is_valid || unit.rts.is_queued_for_delete {
            continue;
        }
        let Some(class) = unit.unit.unit_class else { continue };
        if class == known::PATHPOINT || unit.complex.container.is_some() {
            continue;
        }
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
        if owner == local.raw() && is_complex {
            abilities.entry(class.raw()).or_insert_with(|| {
                let Some(c) = world.class(class) else { return Abilities::default() };
                let f = &c.fields;
                Abilities {
                    commands: f.commands,
                    market: class == known::B_MARKET_CP,
                    rally: f.can_set_rally_point,
                    gather: matches!(
                        f.category,
                        Category::kUnitCategoryLandCitizen | Category::kUnitCategoryNavalCitizen
                    ),
                    drop_site: f.is_drop_site() || matches!(class, known::B_DOCK | known::B_NAVY_YARD),
                    granary: matches!(class, known::B_GRANARY | known::B_GRANARY_IMPROVED),
                    farm: class == known::B_FARM,
                    garrison: f.can_garrison,
                    garrison_limit: f.garrison_capacity,
                    transport: f.is_transport(),
                    capacity: f.transport_capacity,
                    patrol: f.can_patrol,
                    heal: f.is_medic,
                    convert: f.is_priest(),
                    attack_ground: f.can_attack_ground,
                    behavior: f.can_change_behavior,
                    formation: f.commands.contains(&30),
                    disband: f.can_disband,
                    delete: f.is_deletable,
                    gate: f.category == Category::kUnitCategoryGate,
                    tower: f.is_tower,
                }
            });
        }
        let model = &unit.physical_model;
        let pos = if is_complex {
            view.location()
        } else {
            [x as f32 + 0.5, y as f32 + 0.5, map.tile(x.into(), y.into()).map_or(0., |t| t.height())]
        };
        let max = view.stats().map_or(unit.unit.hit_points, |c| c.max_hit_points() as i32);
        let graphic = view.stats().and_then(|s| s.links().model).or_else(|| view.class().and_then(|c| c.links().model));
        let row = world.graphics().lookup(graphic);
        let scale = if is_complex { model.scale } else { view.stats().map_or(1., |s| s.scale()) };
        let resource = unit.unit.resource_type.stock_index();
        let kind = world.class(class);
        let shadow = kind.and_then(|c| {
            let size = c.fields.shadow_scale;
            if size <= 0. || unit.unit.hit_points <= 0 || c.fields.category == Category::kUnitCategorySubmergedNaval {
                return None;
            }
            let file = &row?.definition.names[ee_sim::geom::graphic_store::SHADOW_TEXTURE];
            if file.is_empty()
                || !is_complex && !ee_sim::world::MapView::from_map(map).object_shadow(world, x.into(), y.into())
            {
                return None;
            }
            Some(ee_match_api::Shadow {
                texture: super::models::stem(file),
                size,
                class_scale: is_complex.then_some(c.fields.scale),
            })
        });
        let marks = if is_complex || resource >= 0 {
            use ee_base::math::types::Ge3DPoint;
            use ee_hud::unit_marks::{object_bar_point, unit_bar_point};
            let tag = row.and_then(|r| r.models()).map(|m| m.points.bar).unwrap_or_default();
            let anchor = if is_complex {
                unit_bar_point(&model.location, tag, scale)
            } else {
                object_bar_point(Ge3DPoint::new(pos[0], pos[1], pos[2]), tag, scale)
            };
            Some(ee_match_api::UnitMarks {
                bar: [anchor.x, anchor.y, anchor.z],
                size: kind.map_or(0., |c| c.fields.selection_size),
                air: kind.is_some_and(ee_sim::units::cls_dispatch::is_aircraft),
                object: !is_complex,
                power: if is_complex {
                    ee_hud::unit_marks::power_fraction(unit.complex.power, view.stats().map_or(0, |s| s.power() as i32))
                } else {
                    None
                },
                cargo_health: if is_complex && !unit.complex.cargo.is_empty() {
                    world
                        .player(local)
                        .map(|p| ee_hud::unit_marks::cargo_health(world, view, PlayerView::from_player(p)).collect())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                },
            })
        } else {
            None
        };
        let (mesh, texture) = row
            .map(|row| super::models::names(&row.definition.names[..], unit.complex.animation as usize))
            .unwrap_or_default();
        if is_complex && owner == local.raw() && !unit.complex.cargo.is_empty() {
            let parked = view.class().is_some_and(|c| c.unit_class().fields.is_air_base());
            for passenger in (0..view.cargo_len()).filter_map(|i| view.cargo(i)) {
                if !passenger.valid()
                    || passenger.queued_for_delete()
                    || passenger.player_id() != Some(local)
                    || passenger.container_id() != Some(id)
                    || !passenger.is_complex()
                {
                    continue;
                }
                let Some(kind) = passenger.class_id() else { continue };
                let hp = passenger.unit_fields().hit_points;
                let ready = ee_hud::cargo::release(world, &passenger).is_some();
                cargo.push(ee_match_api::Passenger {
                    carrier: view.id(),
                    parked,
                    ready,
                    actor: Actor {
                        id: passenger.id(),
                        class: kind.raw(),
                        owner,
                        pos,
                        built: true,
                        commandable: parked && passenger.commandable(),
                        hp: [hp, passenger.stats().map_or(hp, |s| s.max_hit_points() as i32)],
                        ..Default::default()
                    },
                });
            }
        }
        actors.push(Actor {
            mesh,
            texture,
            id: unit.rts.unit_id,
            owner,
            class: class.raw(),
            pos,
            yaw: model.location.yaw(),
            scale,
            shadow,
            marks,
            frame: model.frame,
            action: unit.complex.current_physics_action,
            hp: [unit.unit.hit_points, max],
            resource,
            amount: unit.unit.resource_amount,
            built: !is_complex || unit.complex.is_built,
            commandable: is_complex && unit.complex.is_commandable,
            behavior: unit.complex.behavior.map(|b| b.raw()),
            garrisoned: unit.complex.garrison_count,
            cargo: unit.complex.cargo.iter().flatten().count(),
            locked: unit.complex.is_locked,
            power: if owner == local.raw() && is_complex { unit.complex.power } else { 0 },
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
    // The live unit arena and portable checkpoints enumerate objects in
    // different orders. Keep draw order and selection cycling stable.
    actors.sort_unstable_by_key(|a| a.id);
    let choices = super::technology::menu(world, local, &actors);
    let upgrades = abilities
        .keys()
        .filter_map(|&id| {
            let items = super::technology::upgrades(world, local, ee_sim::ids::ClassId::new(id));
            (!items.is_empty()).then_some((id, items))
        })
        .collect();
    let trades =
        if abilities.values().any(|a| a.market) { super::technology::trades(world, local) } else { Vec::new() };
    Frame {
        upgrades,
        trades,
        shortcuts: shortcuts(world, local),
        choices,
        abilities,
        local: local.raw(),
        speed: ee_sim::netmsg::bodies::GameSpeed::current(world),
        speed_locked: super::rules(world).lock_speed,
        actors,
        cargo,
        players: seats(world, local),
        visibility,
        ..Default::default()
    }
}

pub(super) fn snapshot(session: &NativeSession, local: PlayerId, terrain: Option<fn(&World) -> Terrain>) -> Response {
    let sample = session.sample();
    let mut reply = session.inspect(|world| Response {
        terrain: terrain.map(|read| read(world)),
        frame: frame(world, local),
        models: Vec::new(),
    });
    reply.frame.pt = sample.completed;
    reply.frame.ms = sample.ms;
    reply.frame.checksum = sample.oos;
    reply.frame.inputs = session.processed_inputs();
    reply
}
