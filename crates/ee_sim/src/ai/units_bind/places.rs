//! Walls, drop sites, towns and the places for a building.

use super::*;

/// `ai.wall(ids, type, x1, y1, x2, y2)`: the citizens lay a straight wall of the class between the two tiles, as a
/// human's drag does (EEPlanWall); n = the citizens sent
pub(super) fn lua_wall(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "wall") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    // the class: "wall" (or nil) is the epoch's wall as the classic wall manager takes it (GetWallClass)
    let named = l.type_of(2) == LUA_TNIL || (l.type_of(2) == LUA_TSTRING && l.str_eq(2, c"wall"));
    // Read Lua before borrowing the seat. A named class still records PLCE
    // even when one of the supplied coordinates turns out to be invalid.
    let explicit = (!named || g.me.tech_tree_id().is_none()).then(|| class_arg(l, s, 2));
    let tiles = (3..=6).all(|i| is_int(l, i)).then(|| [(int_at(l, 3), int_at(l, 4)), (int_at(l, 5), int_at(l, 6))]);
    let plan = s.read(|world, _| {
        let unit_type =
            explicit.unwrap_or_else(|| Some(world_ops::epoch_class(world, &g, world_ops::Fortification::Wall)));
        let class = class_at(world, unit_type).filter(|c| c.wall())?;
        let tech = world.technology_of(world.player_by_handle(g.me_handle.0), class.unit_class());
        let tiles = tiles?;
        order_tiles(world, &g, &tiles)?;
        // EEPlanWall pays for individual pieces. A wall technology does
        // not need to be available through ordinary production.
        let affordable = tech
            .and_then(|id| tech_ops::player_node_in(world, &g.me.view(world).expect("registered player"), id))
            .map(|node| {
                let player = world.player_by_handle(g.me_handle.0).expect("wall builder");
                let query = crate::cp::player_game::AffordQuery {
                    node: Some(node),
                    unit_type: Some(known::unit::CITIZEN),
                    count: 1,
                };
                crate::cp::player_game::free_epoch(world, player, query.node)
                    || crate::units::player_econ::game::affordable(world, Some(g.me_handle.0), query)
            });
        Some((unit_type?.raw().into(), tech, tiles, affordable))
    });
    let Some((unit_type, tech, [(x1, y1), (x2, y2)], affordable)) = plan else {
        return refuse(l, Refusal::BadArgument);
    };
    let Some(affordable) = affordable else {
        trace_cmd(&g, s, CommandTrace::refused("wall", Refusal::NotInEpoch, [unit_type, 0]));
        return refuse(l, Refusal::NotInEpoch);
    };
    if !affordable {
        trace_cmd(&g, s, CommandTrace::refused("wall", Refusal::CannotAfford, [unit_type, x1]));
        return refuse(l, Refusal::CannotAfford);
    }
    let me_id = g.me.player_id().raw() as i64;
    let m = message(
        GameMessageKind::BuildWall,
        Execution::Selection,
        &[
            V::P(x1 as f32, y1 as f32),
            V::P(x2 as f32, y2 as f32),
            V::I(TechnologyId::to_record(tech).into()),
            V::I(me_id),
        ],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "wall", [unit_type, x1 * 10000 + y1])
}

// ---------------------------------------------------------------------------------------------------------------
// The searches over the player's units, the map and the classic's information cheat

pub(super) fn tile_size(c: &ClassView<'_>) -> i32 {
    c.tile_size() as i32
}

/// `ai.drop_site(x, y[, kind])` -> the id of the player's nearest finished drop site for the resource kind ("food":
/// a granary too), its tile distance and its centre x, y; nil when it has none
pub(super) fn lua_drop_site(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, 500);
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let Some(me) = input.actor(l) else { return 0 };
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let food = l.type_of(3) == LUA_TSTRING && l.str_eq(3, c"food");
    let mut best = None;
    s.read(|world, _| {
        for u in me.units_in(world) {
            let Some(class) = u.class_in(world) else { continue };
            let k = class.unit_type();
            if k != known::unit::B_TOWN_CENTER
                && k != known::unit::B_CAPITOL
                && k != known::unit::B_SETTLEMENT
                && !(food && k == known::unit::B_GRANARY)
            {
                continue;
            }
            if !u.complex_unit_in(world).is_some_and(|c| c.is_built())
                || !(u.hit_points() > 0)
                || u.tile_in(world).is_none()
            {
                continue;
            }
            let half = tile_size(&class) / 2;
            let Some([ux, uy]) = u.rts_fields().tile_xy else { continue };
            let d = wrapping_distance_squared([ux + half, uy + half], [x, y]);
            let better = match &best {
                None => true,
                Some((id, bd, _, _, _)) => d < *bd || (d == *bd && u.id() < *id),
            };
            if better {
                best = Some((u.id(), d, half, ux, uy));
            }
        }
    });
    let Some((id, d, half, bx, by)) = best else { return 0 };
    l.push_integer(id as i64);
    l.push_integer(whole_tiles(d) as i64);
    l.push_integer((bx + half) as i64);
    l.push_integer((by + half) as i64);
    4
}

/// `ai.enemy_force(player, x, y, r)` -> n, hp, attack: the player's land soldiers within r tiles, seen or not;
/// only for an AI that "sees_all"
pub(super) fn lua_enemy_force(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !s.read(|world, _| g.me.capabilities(world).is_some_and(|e| e.sees_all)) || !(1..=4).all(|i| is_int(l, i)) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let (x, y, r) = (int_at(l, 2), int_at(l, 3), int_at(l, 4));
    let (mut n, mut hp, mut attack, mut scanned): (i32, i32, i32, i64) = (0, 0, 0, 0);
    let Some(()) = s.read(|world, _| {
        let other = input.slot_in(world, slot)?;
        for u in other.units_in(world) {
            scanned += 1;
            let Some(st) = u.stats() else { continue };
            let Some(class) = u.class_in(world) else { continue };
            if u.complex_key_in(world).is_none() || !(u.hit_points() > 0) || attack_of(&st) == 0.0 {
                continue;
            }
            if crate::units::player_views::land_building(&class) {
                continue;
            }
            let k = class.category();
            if k != EEUnitCategory::kUnitCategoryLand && k != EEUnitCategory::kUnitCategoryLandMilitaryHero {
                continue;
            }
            let (ux, uy) = u.tile_or_far();
            let (dx, dy) = (ux as i32 - x, uy as i32 - y);
            if dx * dx + dy * dy > r * r {
                continue;
            }
            n += 1;
            hp += u.hit_points() as i32;
            attack += um::lrintf(attack_of(&st)) as i32;
        }
        Some(())
    }) else {
        return 0;
    };
    l.charge(scanned * COST_SCAN);
    l.push_integer(n as i64);
    l.push_integer(hp as i64);
    l.push_integer(attack as i64);
    3
}

/// `ai.player_file(player)` -> {gatherers, types, military, strength}: the classic's intelligence file of a player
/// (every unit alive, seen or not); only for an AI that "sees_all"
pub(super) fn lua_player_file(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !s.read(|world, _| g.me.capabilities(world).is_some_and(|e| e.sees_all)) || !is_int(l, 1) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let (mut gatherers, mut scanned): (i32, i64) = (0, 0);
    let mut count = [0_i32; 4];
    let mut strength = [0_i32; 4]; // land, sea, air, space
    let Some(n_types) = s.scan(|world, st| {
        let other = input.slot_in(world, slot)?;
        let mut types = std::collections::BTreeMap::<i32, i32>::new();
        for u in other.units_in(world) {
            scanned += 1;
            let Some(c) = u.class_in(world) else { continue };
            if !(u.hit_points() > 0) {
                continue;
            }
            let k = c.category();
            if k == EEUnitCategory::kUnitCategoryLandCitizen || k == EEUnitCategory::kUnitCategoryNavalCitizen {
                gatherers += 1;
                continue;
            }
            if c.family() == known::family::BUILDING || c.family() == known::family::ANIMAL {
                continue;
            }
            *types.entry(c.unit_type().raw() as i32).or_insert(0) += 1;
            let f = &c.unit_class().fields;
            if !(f.attack > 0) && !f.has_calamity_powers && !f.is_medic && f.conversion_rate == 0.0 {
                continue;
            }
            let domains: Domains = f.domains;
            let d = if domains.has(Domains::AIR) {
                2
            } else if domains.has(Domains::SEA) {
                1
            } else if domains.has(Domains::SPACE) {
                3
            } else {
                0
            };
            count[d] += 1;
            strength[d] += f.influence;
        }
        st.sorted.clear();
        st.sorted.extend(types.into_iter().map(|(k, n)| EeAiUnitsSortEntry { key: n as i64, id: k }));
        Some(st.sorted.len())
    }) else {
        return 0;
    };
    l.charge(scanned * COST_SCAN + n_types as i64 * COST_FIELD);
    const DOMAINS: [&CStr; 4] = [c"land", c"sea", c"air", c"space"];
    l.create_table(0, 4);
    set_int(l, c"gatherers", gatherers);
    l.create_table(0, n_types as c_int);
    for k in 0..n_types {
        let (key, name) = s.with(|st| {
            let e = st.sorted[k];
            (e.key, TypeName::read(st, e.id))
        });
        let name = name.resolve(l, s);
        l.push_integer(key);
        l.set_field(-2, name.as_cstr());
    }
    l.set_field(-2, c"types");
    l.create_table(0, 4);
    for d in 0..4 {
        set_int(l, DOMAINS[d], count[d]);
    }
    l.set_field(-2, c"military");
    l.create_table(0, 4);
    for d in 0..4 {
        set_int(l, DOMAINS[d], strength[d]);
    }
    l.set_field(-2, c"strength");
    1
}

/// TEST ONLY (EE_AI_TEST_SPAWN=1): `ai.test_town(player)` -> x, y of the player's first town centre or capitol
/// (fog ignored); off: nil
pub(super) fn lua_test_town(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !g.me.test_spawn || !is_int(l, 1) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let point = s.read(|world, _| {
        let p = input.slot_in(world, slot)?;
        p.units_in(world).find_map(|u| {
            let c = u.class_in(world)?;
            if (c.unit_type() == known::unit::B_TOWN_CENTER || c.unit_type() == known::unit::B_CAPITOL)
                && u.hit_points() > 0
            {
                let half = tile_size(&c) / 2;
                let (x, y) = u.tile_or_far();
                return Some((x as i32 + half, y as i32 + half));
            }
            None
        })
    });
    if let Some((x, y)) = point {
        l.push_integer(i64::from(x));
        l.push_integer(i64::from(y));
        return 2;
    }
    0
}

/// `ai.find_site(type, x, y, {min, max, safe, margin, far, farms})` searches explored rings.
/// Granaries can prefer the site with the most usable plots, breaking ties in search order.
pub(super) fn lua_find_site(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let (s, map) = StateRef::on_order_map(l, input);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(class) = class_arg(l, s, 1) else { return 0 };
    let Some(size) = s.read(|world, _| class_at(world, Some(class)).map(|c| tile_size(&c))) else { return 0 };
    let Some(handle) = map else { return 0 };
    if !is_int(l, 2) || !is_int(l, 3) {
        return 0;
    }
    let (x, y) = (int_at(l, 2), int_at(l, 3));
    let (mut min, mut max): (i32, i32) = (0, 12);
    opt_int(l, 4, c"min", &mut min);
    opt_int(l, 4, c"max", &mut max);
    let min = min.max(0);
    let max = max.min(30);
    if min > max {
        charge(l, s, COST_CALL);
        return 0;
    }
    let safe = opt_bool(l, 4, c"safe", false);
    // margin: the footprint grown by a tile on every side is free as well; far: the rings from max inward
    let margin = opt_bool(l, 4, c"margin", false);
    let far = opt_bool(l, 4, c"far", false);
    let farms =
        matches!(class, known::unit::B_GRANARY | known::unit::B_GRANARY_IMPROVED) && opt_bool(l, 4, c"farms", false);
    let cost = if farms {
        48
    } else if margin {
        6
    } else {
        4
    };
    charge(l, s, COST_CALL + ((2 * max + 1) * (2 * max + 1)) as i64 * cost);
    let found = s.read(|world, state| {
        use crate::units::uu_ffi::{airport_open, block_takes_at, can_place_unit_on_tile_in};
        use crate::units::uu_place::PlacementRules;
        let map = crate::world::MapView::from_world_handle(world, handle)?;
        let explored = |x, y| map.tile(i64::from(x), i64::from(y)).is_some_and(|t| g.tile_explored(&t));
        // Reject disconnected islands during ranking. Otherwise a single
        // perfect site across water can hide every reachable alternative.
        let land = if farms {
            if !explored(x, y) {
                return None;
            }
            let areas = Areas::in_world(world)?;
            let start = areas.area_near([x, y], false);
            if start == 0 {
                return None;
            }
            Some((areas, start))
        } else {
            None
        };
        let mut best = None;
        let mut most = 0;
        for k in min..=max {
            let r = if far { max - (k - min) } else { k };
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let (tx, ty) = (x.wrapping_add(dx), y.wrapping_add(dy));
                    if tx < 0 || ty < 0 || !explored(tx, ty) || (safe && state.layer_at(Layer::Threat, [tx, ty]) > 0) {
                        continue;
                    }
                    if let Some((areas, start)) = &land {
                        let pad = i32::from(margin);
                        let extent = -pad..size + pad;
                        if areas.area_near([tx, ty], false) != *start
                            || !extent.clone().all(|dy| extent.clone().all(|dx| explored(tx + dx, ty + dy)))
                        {
                            continue;
                        }
                    }
                    if class == known::unit::B_AIRPORT {
                        if airport_open(world, Some(me_handle.0), [tx, ty], size, margin, explored) {
                            return Some((tx, ty, 0));
                        }
                        continue;
                    }
                    let rules = PlacementRules { player: Some(me_handle.0), ignore_owner: true, ..Default::default() };
                    // Generic placement permits inland docks whose production
                    // can never launch. The dock check takes the center of the
                    // 2x2 footprint, while Lua build orders take its origin.
                    if class == known::unit::B_SPACE_DOCK
                        && !crate::units::uu_cloak::space_dock_site_open(
                            &mut &*world,
                            tx + 1,
                            ty + 1,
                            Some(me_handle.0),
                        )
                    {
                        continue;
                    }
                    if !can_place_unit_on_tile_in(world, class, [tx, ty], rules).allowed() {
                        continue;
                    }
                    if margin || farms {
                        let pad = i32::from(margin);
                        let at = [tx - pad, ty - pad];
                        if !block_takes_at(world, Some(me_handle.0), class, at, [size + 2 * pad; 2]) {
                            continue;
                        }
                    }
                    if !farms {
                        return Some((tx, ty, 0));
                    }
                    let count =
                        crate::units::uc_create::FarmPlot::available(world, Some(me_handle.0), [tx, ty], explored);
                    if count > most {
                        most = count;
                        best = Some((tx, ty, count));
                        if count == 8 {
                            return best;
                        }
                    }
                }
            }
        }
        best
    });
    let Some((fx, fy, plots)) = found else { return 0 };
    l.push_integer(fx as i64);
    l.push_integer(fy as i64);
    if farms {
        l.push_integer(plots as i64);
        return 3;
    }
    2
}

/// `ai.shore(x, y, {sea, land, max})` -> x, y, sea, land: the nearest explored land tile, ring by ring, that
/// touches water (of the water body `sea` when given) and lies on the land mass `land` when given
pub(super) fn lua_shore(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (s, map) = StateRef::on_order_map(l, input);
    let Some(me) = input.actor(l) else { return 0 };
    let Some(map) = map else { return 0 };
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let (mut sea, mut land, mut max): (i32, i32, i32) = (0, 0, 20);
    opt_int(l, 3, c"sea", &mut sea);
    opt_int(l, 3, c"land", &mut land);
    opt_int(l, 3, c"max", &mut max);
    let max = max.clamp(0, 40);
    charge(l, s, COST_CALL + ((2 * max + 1) * (2 * max + 1)) as i64 * 6);
    let visibility = (me.player_id().index(), me.sees_all());
    let Some(found) = s.read(|world, _| Areas::in_world(world)?.shore(map, visibility, [x, y], [sea, land], max))
    else {
        return 0;
    };
    for value in found {
        l.push_integer(i64::from(value));
    }
    4
}
