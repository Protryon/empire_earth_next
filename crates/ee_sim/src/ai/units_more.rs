//! The rest of the per-unit Lua interface's bindings (lane A, round 2; EECPNextUnits.cpp before): the class and
//! tech tree queries (ai.class, ai.can_hurt, ai.damage, ai.wonders, ai.techs, ai.epoch, ai.improve_cost), the seat's tuning,
//! the commands over the player's own state (ai.improve, ai.gate, ai.tribute, ai.trade, ai.diplomacy,
//! ai.garrison_fill, ai.test_spawn), the view's safety tests and searches (ai.can_place, ai.enemy_near,
//! ai.site_blocked, ai.build_unsafe, ai.place), and the continent manager's and the path manager's (ai.area,
//! ai.area_point, ai.forest_point, ai.hill_point, ai.choke_point, ai.water_sites, ai.unexplored, ai.wall_line,
//! ai.wall_stretches, ai.wall_path, ai.wall_route, ai.wall_route_result).
//!
//! A child of `units_bind` (its helpers, its host, its rules: the same Lua calls in the same order, no destructor
//! across a Lua call, scratch in the state). The tech tree is read through `ee_sim::world`'s tech views; the node
//! methods with bodies (`GetIsAvailable`, `GetIsObsolete`, `GetCost`: the walks and the capture), the classic's
//! data (the personality, the cheats, the behaviour table) are host ops. Area queries run on the borrowed world.
#![allow(clippy::missing_safety_doc)]

use crate::astar::kinds::MachineType;
use crate::game_ids::{EEImprovementKind, ResourceType};
use crate::ids::{ClassId, MapHandle, PlayerHandle, PlayerId, TechNodeId, TechTreeId, TechnologyId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::{AiKind, Domains, EEUnitCategory};
use ee_data::known;
use ee_data::unit_roles::Role;
use std::ffi::{c_int, CStr};

use super::*;
use crate::ai::next_state::LiveNext;
use crate::ai::switches::AiCheats;
use crate::cp::{placement::PlacementMode, Selection as _};

// ---------------------------------------------------------------------------------------------------------------
// Additional Lua command records

/// The next improvement's cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeAiUnitsImproveCost {
    pub cost: [i32; 5],
    pub level: i32,
    pub max: i32,
}

/// What `ai.tuning` reads beyond the computer player's record: the game's options,
/// the map, the continents, the manifest's switches, the cheats, the personality and the experiments, the
/// behaviour table's values.
#[derive(Clone, Copy, Debug)]
pub struct EeAiUnitsTuning {
    pub deathmatch: bool,
    pub all_managers: bool,
    pub epoch_start: i32,
    pub epoch_end: i32,
    pub era_start: i32,
    pub era_end: i32,
    pub epoch_count: i32,
    pub space: bool,
    pub water_tiles: i32,
    pub land_tiles: i32,
    pub space_tiles: i32,
    pub largest_sea: i32,
    pub fills_garrison: bool,
    pub sees_all: bool,
    pub population_limit: i32,
    pub cheats: AiCheats,
    /// the personality's id (NUL-terminated)
    pub id: [u8; 128],
    pub epoch_pressure_start: f32,
    pub epoch_pressure_full: f32,
    pub stone_span: f32,
    pub safe_bonus: f32,
    pub surplus: i32,
    pub surplus_cut: f32,
    pub low_stock: i32,
    pub floor: [f32; 5],
    pub max_citizen_share: f32,
    pub wood_slots: i32,
    pub moves_per_cycle: i32,
    pub demand_split: bool,
    pub coast_fishing: bool,
    pub forage_patches: bool,
    pub claim_range: bool,
    pub claim_needed: bool,
    pub early_town_centers: i32,
    pub early_trainers: i32,
    pub patch_expand: bool,
    pub standing_army: f32,
    pub army_floor: f32,
    pub militia: bool,
    pub militia_towers: bool,
    pub prehistoric_army: i32,
    pub prehistoric_peace: bool,
    pub stone_peace: bool,
    pub naval_flee: bool,
    pub epoch_advance_time_scale: f32,
    /// the carrier fighters to keep: easy, medium, hard; then in a deathmatch
    pub carrier_fighters: [i32; 6],
    pub population_cap_own_weight: f32,
    pub population_cap_other_weight: f32,
}

impl Default for EeAiUnitsTuning {
    fn default() -> Self {
        Self {
            deathmatch: false,
            all_managers: false,
            epoch_start: 0,
            epoch_end: 0,
            era_start: 0,
            era_end: 0,
            epoch_count: 0,
            space: false,
            water_tiles: 0,
            land_tiles: 0,
            space_tiles: 0,
            largest_sea: 0,
            fills_garrison: false,
            sees_all: false,
            population_limit: 0,
            cheats: AiCheats::NONE,
            id: [0; 128],
            epoch_pressure_start: 0.0,
            epoch_pressure_full: 0.0,
            stone_span: 0.0,
            safe_bonus: 0.0,
            surplus: 0,
            surplus_cut: 0.0,
            low_stock: 0,
            floor: [0.0; 5],
            max_citizen_share: 0.0,
            wood_slots: 0,
            moves_per_cycle: 0,
            demand_split: false,
            coast_fishing: false,
            forage_patches: false,
            claim_range: false,
            claim_needed: false,
            early_town_centers: 0,
            early_trainers: 0,
            patch_expand: false,
            standing_army: 0.0,
            army_floor: 0.0,
            militia: false,
            militia_towers: false,
            prehistoric_army: 0,
            prehistoric_peace: false,
            stone_peace: false,
            naval_flee: false,
            epoch_advance_time_scale: 0.0,
            carrier_fighters: [0; 6],
            population_cap_own_weight: 0.0,
            population_cap_other_weight: 0.0,
        }
    }
}

const RESOURCE_NAMES: [&CStr; 5] = [c"food", c"wood", c"stone", c"gold", c"iron"];
const BLOCKED: [&CStr; 6] = [c"", c"unexplored", c"enemy_near", c"danger", c"area", c"tower"];

fn exec(g: &CommandSeat<'_>, s: StateRef, mode: Execution, id: GameMessageKind, values: &[V]) {
    let m = message(id, mode, values);
    s.command().execute(|sim_world| case_ops::exec(g, s, &m, None, sim_world));
}

fn tree(g: &CommandSeat<'_>) -> Option<crate::ids::TechTreeId> {
    g.me.tech_tree_id()
}

/// The name of a tech into a buffer (the binding pushes it before the buffer goes)
fn tech_name<'a>(l: LuaCtx<'_>, id: i32, buf: &'a mut [u8; 1024]) -> &'a CStr {
    let name = crate::ai::names_db::tech_name(&crate::ai::lua_host::session(l), i64::from(id));
    let len = name.len().min(1023);
    buf[..len].copy_from_slice(&name[..len]);
    buf[len] = 0;
    CStr::from_bytes_until_nul(&buf[..=len]).unwrap_or(c"")
}

/// `EECPUnitsMilli`: a float as thousandths
fn milli(v: f32) -> i32 {
    um::lrintf(v * 1000.0) as i32
}

fn push_ints(l: LuaCtx<'_>, values: &[i32]) {
    for (k, v) in values.iter().enumerate() {
        l.push_integer(*v as i64);
        l.raw_seti(-2, k as i64 + 1);
    }
}

/// Both tables use the same price snapshot. Compute only after creating the
/// first table, as allocation can fail. Keep no recording handle across Lua calls.
fn push_cost(
    l: LuaCtx<'_>,
    g: &CommandSeat<'_>,
    node: Option<TechNodeId>,
    unit_type: Option<ClassId>,
    fields: c_int,
) -> [i32; 5] {
    l.create_table(0, fields);
    let (paid, listed) = amounts(l, g, node, unit_type);
    l.set_fields(&priced(paid));
    l.set_field(-2, c"cost");
    l.create_table(0, fields);
    l.set_fields(&priced(listed));
    l.set_field(-2, c"data_cost");
    paid
}

fn priced(amounts: [i32; 5]) -> [(&'static CStr, Scalar<'static>); 5] {
    std::array::from_fn(|i| (RESOURCE_NAMES[i], int(amounts[i])))
}

/// What the player pays, and the listed price.
fn amounts(
    l: LuaCtx<'_>,
    g: &CommandSeat<'_>,
    node: Option<TechNodeId>,
    unit_type: Option<ClassId>,
) -> ([i32; 5], [i32; 5]) {
    node.map(|node| {
        CommandState::new(l.token(), l.owner(), g.me_handle)
            .query(|sim_world| {
                g.me_handle.read_for(
                    g.world_owner(),
                    |world, (player, _)| tech_ops::Price::prepare(world, player, node, unit_type),
                    sim_world,
                )
            })
            .expect("registered computer player")
            .amounts()
    })
    .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------------
// The class and tech tree queries

/// The base family multiplier, before difficulty, armor and per-unit upgrades.
fn weapon_factor(l: LuaCtx<'_>, input: BindingWorld<'_>) -> f32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let attacker = class_arg(l, s, 1);
    let target = class_arg(l, s, 2);
    input
        .command_seat(l)
        .and_then(|_| {
            s.read(|world, _| {
                let a = class_at(world, attacker)?;
                let b = class_at(world, target)?;
                let ammo = a.unit_class().fields.ammo_type;
                let family = b.family();
                if ammo < 0 || b.unit_class().fields.is_flare {
                    return None;
                }
                Some(world.unit_classes().damage_factor(family, ammo))
            })
        })
        .unwrap_or(0.)
}

/// `ai.can_hurt(attacker_type, target_type)` -> whether the weapon affects that family.
pub(super) fn lua_can_hurt(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    l.push_boolean(weapon_factor(l, input) != 0.);
    1
}

/// `ai.damage(attacker_type, target_type)` -> the integer percentage in the family table.
pub(super) fn lua_damage(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    // The loader scales the integer table by 0.01 in f32. Round back to the nearest percent.
    l.push_integer(i64::from(um::lrintf(weapon_factor(l, input) * 100.)));
    1
}

/// `ai.wonders()` -> {victory, to_win, players = {{player, team, count}}, list = {{id, player, team, type, built,
/// x, y}}}: the wonders; a wonder's tile only where the player has explored it (or "sees_all")
pub(super) fn lua_wonders(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    // Resolve the roster and its victory target together. The fixed-size
    // snapshot is safe across Lua budget checks and leaves unit scans lazy.
    let Some((enabled, target, all, players)) = s.read(|world, _| {
        let (enabled, target) = match input.view(world) {
            Some(view) => (view.victory_enabled(), view.wonders_to_win() as u32),
            None => world.ai_schedule.round_victory.or_else(|| {
                let options = world.standalone_options.as_ref()?;
                Some((options.victory, options.wonders_for_victory))
            })?,
        };
        let all = g.me.capabilities(world).is_some_and(|e| e.sees_all);
        let players = input.players_in(world).map(|player| {
            let p = player.filter(|p| !p.observer())?;
            let tree = p.tech_tree_id()?;
            let team = crate::units::player_body::team_index(world, p.key()) as i32;
            let count = world
                .player_by_handle(p.key())
                .and_then(|pl| pl.lists.as_deref())
                .map_or(0, |lists| lists.wonders.len() as i32);
            Some((p.id(), p.key(), crate::ai::next_scan::Scan::new(&p), tree, team, count))
        });
        Some((enabled, target, all, players))
    }) else {
        return 0;
    };
    l.create_table(0, 4);
    set_bool(l, c"victory", enabled);
    set_int(l, c"to_win", target as i32);
    l.create_table(0, 0);
    l.create_table(0, 0);
    let mut listed: i64 = 0;
    for (index, (pid, handle, mut cursor, tree, team, wonders)) in players.into_iter().flatten().enumerate() {
        l.create_table(0, 3);
        set_int(l, c"player", pid as i32);
        set_int(l, c"team", team);
        set_int(l, c"count", wonders);
        l.raw_seti(-3, index as i64 + 1);
        while !cursor.exhausted() {
            let Some((id, built, tile, name, show_tile)) = s.read(|world, state| {
                (&mut cursor).select_in(world)?.find_map(|u| {
                    let c = u.complex_unit_in(world)?;
                    let class = c.class_in(world)?;
                    if c.hit_points() <= 0 || !host_ops::land_building(&class) {
                        return None;
                    }
                    let store = world.tech();
                    let node = store.tree_get(tree, class.technology()?)?;
                    if store.node_data(node)?.fields.kind() != Some(EETechKind::kTechKindWonder) {
                        return None;
                    }
                    let show_tile = handle == g.me.key()
                        || all
                        || (c.tile_xy().is_some() && c.tile_in(world).is_some_and(|tile| g.tile_explored(&tile)));
                    Some((
                        c.id() as i32,
                        c.is_built(),
                        c.tile_or_far(),
                        TypeName::read(state, class.unit_type().raw() as i32),
                        show_tile,
                    ))
                })
            }) else {
                break;
            };
            l.charge(COST_ID);
            l.create_table(0, 7);
            set_int(l, c"id", id);
            set_int(l, c"player", pid as i32);
            set_int(l, c"team", team);
            set_str(l, c"type", name.resolve(l, s).as_cstr());
            set_bool(l, c"built", built);
            if show_tile {
                let (x, y) = tile;
                set_int(l, c"x", x as i32);
                set_int(l, c"y", y as i32);
            }
            listed += 1;
            l.raw_seti(-2, listed);
        }
    }
    l.set_field(-3, c"list");
    l.set_field(-2, c"players");
    1
}

/// `ai.class(type)` -> static data from the class and the player's improvements (what the unit's panel shows)
pub(super) fn lua_class(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_RECORD);
    let unit_type = class_arg(l, s, 1);
    let Some(g) = input.command_seat(l) else {
        l.push_nil();
        return 1;
    };
    let Some((f, name, category, building, transport, node)) = s.read(|world, state| {
        let c = class_at(world, unit_type)?;
        let technology = world.technology_of(world.player_by_handle(g.me_handle.0), c.unit_class());
        let node = tree(&g).and_then(|tr| world.tech().tree_get(tr, technology?));
        Some((
            crate::world::unit_class_fields::EeUnitsUnitClassFields { technology, ..c.unit_class().fields },
            TypeName::read(state, ClassId::to_record(unit_type)),
            category_class(&c, false),
            is_building(&c),
            is_transport(&c),
            node,
        ))
    }) else {
        l.push_nil();
        return 1;
    };
    l.create_table(0, 16);
    l.set_fields(&[
        (c"type", text(name.resolve(l, s).as_cstr())),
        (c"category", text(category)),
        (c"family", int(f.family.raw())),
        (c"tech", int(TechnologyId::to_record(f.technology))),
    ]);
    push_cost(l, &g, node, Some(known::unit::B_TOWN_CENTER), 0);
    l.set_fields(&[
        (c"building", Scalar::Bool(building)),
        (c"size", int(f.tile_size)),
        // Tower spacing uses the class range before bonuses and improvements.
        (c"base_range", int(centi(f.range))),
        (c"garrison", int(f.garrison_capacity)),
        (c"transport", int(f.transport_capacity)),
        // A passenger can occupy several places. Unit cargo counts
        // passengers and the tile footprint describes placement.
        (c"transport_size", int(f.weight)),
        (c"can_board_sea", Scalar::Bool(f.can_enter_sea_transports)),
        (c"can_board_air", Scalar::Bool(f.can_enter_air_transports)),
        (c"can_board_space", Scalar::Bool(f.can_enter_space_transports)),
        (c"can_board_land", Scalar::Bool(f.can_enter_land_transports)),
        (c"can_garrison", Scalar::Bool(f.can_garrison)),
        (c"ai_kind", int(f.ai_kind.number())),
    ]);
    // The movement domain alone cannot distinguish helicopters from
    // ground transports. Boarding checks the carrier's category.
    let mode = match f.category {
        EEUnitCategory::kUnitCategoryNavalTransport => Some(c"sea"),
        EEUnitCategory::kUnitCategoryHelicopterTransport => Some(c"air"),
        EEUnitCategory::kUnitCategorySpaceTransport => Some(c"space"),
        EEUnitCategory::kUnitCategoryLandTransport => Some(c"land"),
        _ => None,
    };
    if let Some(mode) = mode {
        l.set_fields(&[(c"transport_domain", text(mode))]);
    }
    l.create_table(3, 0);
    let counters: [i32; 3] = [f.counter_kind1, f.counter_kind2, f.counter_kind3].map(AiKind::number);
    push_ints(l, &counters);
    l.set_field(-2, c"counters");
    let rate: f32 = f.conversion_rate;
    l.create_table(0, 4);
    for role in Role::ALL.iter().filter(|role| f.has_role(**role)) {
        l.push_boolean(true);
        l.set_field(-2, role.c_name());
    }
    l.set_field(-2, c"roles");
    let domains: Domains = f.domains;
    let domain = if domains.has(Domains::AIR) && !crate::units::cls_dispatch::flies_over(f.category, domains) {
        c"air"
    } else if domains.has(Domains::SEA) {
        c"sea"
    } else if domains.has(Domains::SPACE) {
        c"space"
    } else {
        c"land"
    };
    l.set_fields(&[
        (c"attack_unit", Scalar::Bool(f.is_attack_unit)),
        (c"defense_unit", Scalar::Bool(f.is_defense_unit)),
        (c"medic", Scalar::Bool(f.is_medic)),
        (c"converts", Scalar::Bool(f.has_calamity_powers || rate != 0.0)),
        (c"is_transport", Scalar::Bool(transport)),
        (c"planet_spaceship", Scalar::Bool(f.has_role(Role::TravelsBetweenPlanets))),
        (c"mine", Scalar::Bool(f.family == known::family::MINES)),
        (c"influence", int(f.influence)),
        (c"epoch", int(f.epoch)),
        (c"pop", int(f.weight)),
        (c"domain", text(domain)),
    ]);
    if let Some([hp, attack, range, sight, speed, reload, flight]) = s.read(|world, _| {
        let upgrade = *g.me.view(world)?.player().objects.upgrades.get(unit_type?.index())?;
        let uf = &StatsView::from_world_handle(world, upgrade)?.upgrade().fields;
        Some([
            uf.max_hit_points,
            um::lrintf(uf.attack) as i32,
            centi(uf.range),
            centi(uf.line_of_sight),
            centi(uf.max_velocity),
            uf.reload_time,
            uf.flight_time,
        ])
    }) {
        l.set_fields(&[
            (c"hp", int(hp)),
            (c"attack", int(attack)),
            (c"range", int(range)),
            (c"sight", int(sight)),
            (c"speed", int(speed)),
            (c"reload", int(reload)),
            (c"flight_time", int(flight)),
        ]);
    }
    1
}

/// `ai.tech_allowed(id)` reads the same live permission as production queue admission.
/// A queued technology can still appear available in the player's cached tech list.
pub(super) fn lua_tech_allowed(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let state = StateRef::charged(l, input.player, COST_RECORD);
    let tech = is_int(l, 1).then(|| l.to_integer(1)).and_then(|v| i32::try_from(v).ok());
    let allowed = tech.filter(|&id| id >= 0).is_some_and(|id| {
        input.command_seat(l).and_then(|g| tree(&g)).is_some_and(|tr| {
            state.read(|world, _| {
                let store = world.tech();
                store.tree_get(tr, TechnologyId::new(id)).is_some_and(|node| store.fields(node).is_allowed)
            })
        })
    });
    l.push_boolean(allowed);
    1
}

/// `ai.techs{epoch = n, id = tech, name = data id}` -> the player's tech tree nodes of epochs n..0 (default: the
/// current epoch) in the tree's order, or the one node.
///
/// With `into = list` (a list of an earlier call) that list is returned: a record of the same technology is brought
/// up to date in place, any other is made anew. Two more results: the list packed as text ([`pack_tech`]), and
/// whether every record was kept.
pub(super) fn lua_techs(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let into = l.type_of(1) == LUA_TTABLE && l.get_field(1, c"into") == LUA_TTABLE;
    let g = input.command_seat(l);
    let Some((g, tr)) = g.and_then(|g| tree(&g).map(|tr| (g, tr))) else {
        l.create_table(0, 0);
        if into {
            l.push_bytes(b"");
        }
        return 1 + i32::from(into);
    };
    let mut epoch = s.read(|world, _| world.tech().tree_fields(tr).current_epoch);
    let mut only: i32 = -1;
    opt_int(l, 1, c"epoch", &mut epoch);
    opt_int(l, 1, c"id", &mut only);
    let name = units_lua::opt_string(l, 1, c"name");
    if let Some(name) = name {
        only = crate::ai::names_db::tech_by_name(&crate::ai::lua_host::session(l), name.to_bytes()) as i32;
    }
    if name.is_some() && only < 0 {
        l.create_table(0, 0);
        return 1;
    }
    // the ids in the state's scratch (a raising charge must not drop a Rust vector)
    let n_ids = s.scan(|world, st| {
        st.ids.clear();
        if only >= 0 {
            st.ids.push(only);
        } else {
            st.ids.extend(world.tech().node_keys_through(tr, epoch).map(TechnologyId::raw));
        }
        st.used = true;
        st.ids.len()
    });
    l.charge(COST_CALL + n_ids as i64 * COST_RECORD);
    if into {
        l.get_field(1, c"into");
    } else {
        l.create_table(n_ids as c_int, 0);
    }
    let listed = l.raw_len(-1) as i64;
    let packed = l.alloc_slice((0..if into { n_ids * PACKED_TECH } else { 0 }).map(|_| 0u8));
    let mut rest = &mut packed[..];
    let mut all_kept = true;
    let mut n: i64 = 0;
    let mut buf = [0u8; 1024];
    for k in 0..n_ids {
        // Classify the node's research event from the same database as its
        // fields. Neither table is reloaded during the query. Release the
        // borrow before constructing the Lua record or checking production.
        let Some((node, d, citizen_upgrade, (class, price_type), producers, first, status, available, obsolete)) = s
            .read(|world, st| {
                let store = world.tech();
                let id = store.tree_get(tr, TechnologyId::new(st.ids[k]))?;
                let data = store.node_data(id)?;
                let fields = data.fields;
                let citizen_upgrade = world_ops::citizen_upgrade(world, fields.researched_event);
                let made = fields.unit_class.filter(|&made| fields.makes_unit && world.class(made).is_some());
                let class = made.map(|made| TypeName::read(st, made.raw().into()));
                let producers = data.unit_classes().len();
                let first = if producers > 0 { data.unit_class(0) } else { Some(known::unit::CITIZEN) };
                Some((
                    id,
                    fields,
                    citizen_upgrade,
                    (class, made.unwrap_or(known::unit::CITIZEN)),
                    producers,
                    first,
                    *store.fields(id),
                    world.tech_available(id),
                    store.is_obsolete(id),
                ))
            })
        else {
            continue;
        };
        let did = d.id.raw();
        let class = class.map(|name| name.resolve(l, s));
        let kept = into && push_kept(l, n + 1, did, class.as_ref());
        all_kept &= kept;
        if kept {
            l.set_fields(&[(c"epoch", int(status.epoch))]);
        } else {
            l.create_table(0, 18);
            l.set_fields(&[
                (c"id", int(did)),
                (c"name", text(tech_name(l, did, &mut buf))),
                (c"epoch", int(status.epoch)),
                (c"kind", int(d.kind)),
            ]);
            if let Some(name) = class {
                set_str(l, c"makes", name.as_cstr());
            }
            set_bool(l, c"counts_toward_epoch", d.counts_toward_epoch);
            if d.kind() == Some(crate::tech_tree_ids::EETechKind::kTechKindUpgrade) {
                push_conversions(l, s, d.researched_event);
            }
        }
        l.set_fields(&[
            (c"researched", Scalar::Bool(status.is_researched)),
            (c"available", Scalar::Bool(available)),
            (c"obsolete", Scalar::Bool(obsolete)),
            (c"obsolete_epoch", int(status.obsolete_epoch)),
        ]);
        let paid = if kept {
            let (paid, listed) = amounts(l, &g, Some(node), Some(price_type));
            for (key, amounts) in [(c"cost", paid), (c"data_cost", listed)] {
                l.get_field(-1, key);
                l.set_fields(&priced(amounts));
                l.pop(1);
            }
            paid
        } else {
            push_producers(l, s, tr, node, producers);
            push_cost(l, &g, Some(node), Some(price_type), 5)
        };
        // Keep both decisions in order, including any cap initialized by
        // the first. Return plain booleans before writing the Lua table.
        let [producible, affordable] = s.command().execute(|sim_world| {
            crate::units::player::PlayerEdit::run(
                s.command().state().owner,
                me_handle.0,
                |edit| {
                    [false, true].map(|afford| {
                        crate::cp::player_game::can_produce_in(
                            edit.world,
                            me_handle.0,
                            (Some(TechnologyId::new(did)), first, 1),
                            afford,
                            3,
                            None,
                        )
                    })
                },
                sim_world,
            )
        });
        l.set_fields(&[(c"producible", Scalar::Bool(producible)), (c"affordable", Scalar::Bool(affordable))]);
        if !kept {
            set_bool(l, c"citizen_upgrade", citizen_upgrade);
        }
        if into {
            let flags = [status.is_researched, available, obsolete, producible, affordable];
            pack_tech(&mut rest, did, flags, status.obsolete_epoch, paid);
        }
        n += 1;
        l.raw_seti(-2, n);
    }
    if !into {
        return 1;
    }
    for k in n + 1..=listed {
        l.push_nil();
        l.raw_seti(-2, k);
    }
    let len = n_ids * PACKED_TECH - rest.len();
    l.push_bytes(&packed[..len.saturating_sub(1)]); // (no ";" after the last)
    l.push_boolean(all_kept && n == listed);
    3
}

/// Pushes the list's record `k` when it is of this technology and of the class it makes now. A player's technology
/// can come to make another class; nothing else that only a new record gets changes in a game.
fn push_kept(l: LuaCtx<'_>, k: i64, tech: i32, makes: Option<&StackCStr>) -> bool {
    let record = l.get_top() + 1;
    let kept = l.raw_geti(-1, k) == LUA_TTABLE
        && l.get_field(record, c"cost") == LUA_TTABLE
        && l.get_field(record, c"data_cost") == LUA_TTABLE
        && {
            l.get_field(record, c"id");
            l.is_integer(-1) && l.to_integer(-1) == i64::from(tech)
        }
        && {
            l.get_field(record, c"makes");
            l.to_bytes(-1) == makes.map(|name| name.as_cstr().to_bytes())
        };
    l.set_top(if kept { record } else { record - 1 });
    kept
}

/// The most bytes a packed technology takes: seven numbers of 11 characters, the flags' two digits, a separator each.
const PACKED_TECH: usize = 7 * 11 + 2 + 8;

/// One technology of `memory.tree.techs` in classic_lua/units.lua, which `unpack_techs` there reads after a load:
/// "id,flags,obsolete epoch,food,wood,stone,gold,iron", with ";" after each.
fn pack_tech(rest: &mut &mut [u8], id: i32, flags: [bool; 5], obsolete_epoch: i32, cost: [i32; 5]) {
    use std::io::Write as _;
    let flags = flags.iter().enumerate().fold(0, |all, (bit, &set)| all | i32::from(set) << bit);
    let [food, wood, stone, gold, iron] = cost;
    write!(rest, "{id},{flags},{obsolete_epoch},{food},{wood},{stone},{gold},{iron};").expect("room for a technology");
}

/// Static effects of a line upgrade. A single research order can convert
/// several classes (walls and towers). Release the world read before Lua
/// allocates each entry, just as for the producer list.
fn push_conversions(l: LuaCtx<'_>, s: StateRef, event_id: i32) {
    use crate::tech_tree_ids::EETechEffectKind::kTechEffectConvertUnits;
    let mut next = 0;
    let mut count = 0;
    while let Some((index, from, to)) = s.read(|world, _| {
        let table = &world.tech().events;
        let event = table.event_by_id(event_id)?;
        event.effects.iter().take(event.num_effects as usize).enumerate().skip(next).find_map(|(i, &id)| {
            let effect = table.effect_by_index(id as u32)?;
            if effect.kind() != Some(kTechEffectConvertUnits) {
                return None;
            }
            Some((i, effect.unit_class?, effect.new_unit_class?))
        })
    }) {
        next = index + 1;
        if count == 0 {
            l.create_table(1, 0);
        }
        l.create_table(0, 2);
        set_type_str(l, s, c"from", from.raw().into());
        set_type_str(l, s, c"to", to.raw().into());
        count += 1;
        l.raw_seti(-2, count);
    }
    if count != 0 {
        l.set_field(-2, c"conversions");
    }
}

fn push_producers(l: LuaCtx<'_>, s: StateRef, tr: TechTreeId, node: TechNodeId, producers: usize) {
    l.create_table(producers as c_int, 0);
    let mut plain = false;
    let mut np: i64 = 0;
    for i in 0..producers {
        let Some((producer, ordinary)) = s.read(|world, state| {
            let store = world.tech();
            let producer = store.node_data(node)?.unit_class(i)?;
            let tech = world.class(producer)?.fields.technology;
            let ordinary = tech
                .and_then(|id| store.tree_get(tr, id))
                .and_then(|id| store.node_data(id))
                .is_some_and(|other| !store.is_epoch_id(other.fields.id))
                && !matches!(producer, known::unit::CITIZEN | known::unit::FEMALE_CITIZEN);
            Some((TypeName::read(state, producer.raw().into()), ordinary))
        }) else {
            continue;
        };
        let pname = producer.resolve(l, s);
        l.push_cstr(pname.as_cstr());
        np += 1;
        l.raw_seti(-2, np);
        plain |= ordinary;
    }
    l.set_field(-2, c"producers");
    set_bool(l, c"plain_producer", plain);
}

/// `ai.epoch(n)` -> epoch n's node: id, name, required_sol, current_sol, cost, available, researched; nil off the
/// tree
pub(super) fn lua_epoch(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let state = StateRef::charged(l, me_handle, COST_RECORD);
    let index: i64 = if is_int(l, 1) { l.to_integer(1) as i32 as i64 } else { -1 };
    let g = input.command_seat(l);
    let found = g.as_ref().and_then(|g| {
        let tr = tree(g)?;
        state.read(|world, _| {
            let store = world.tech();
            if !(0..i64::from(store.epoch_count())).contains(&index) {
                return None;
            }
            let epoch = store.tree(tr)?.epoch(index)?;
            let id = store.node_data(epoch)?.fields.id;
            let node = store.tree_get(tr, id)?;
            Some((
                *store.fields(epoch),
                node,
                store.node_data(node).map_or(-1, |d| d.fields.id.raw()),
                world.tech_available(node),
                store.fields(node).is_researched,
            ))
        })
    });
    let (Some(g), Some((e, node, id, available, researched))) = (g.as_ref(), found) else {
        l.push_nil();
        return 1;
    };
    let mut buf = [0u8; 1024];
    l.create_table(0, 8);
    set_int(l, c"id", id);
    set_str(l, c"name", tech_name(l, id, &mut buf));
    set_int(l, c"required_sol", e.required_sol);
    set_int(l, c"current_sol", e.current_sol);
    push_cost(l, g, Some(node), Some(known::unit::B_TOWN_CENTER), 5);
    set_bool(l, c"available", available);
    set_bool(l, c"researched", researched);
    1
}

/// `ai.improve_cost(class, what)` -> {food=, wood=, stone=, gold=, iron=, level=, max=}: the next level's cost of a
/// class's improvement (what: "attack", "hit_points", "range", "speed" or its number 0..15), or nil. Number 13 is no
/// improvement but has an answer too ([`case_ops::ImprovementPlace`])
pub(super) fn lua_improve_cost(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let unit_type = class_arg(l, s, 1);
    let place = if is_int(l, 2) {
        case_ops::ImprovementPlace::from_number(int_at(l, 2) as u32)
    } else if l.type_of(2) == LUA_TSTRING {
        match l.to_cstr(2).map_or(&b""[..], CStr::to_bytes) {
            b"range" => Some(EEImprovementKind::kImprovementRange),
            b"attack" => Some(EEImprovementKind::kImprovementAttack),
            b"hit_points" => Some(EEImprovementKind::kImprovementHitPoints),
            b"speed" => Some(EEImprovementKind::kImprovementSpeed),
            _ => None,
        }
        .map(case_ops::ImprovementPlace::Kind)
    } else {
        None
    };
    let Some((unit_type, place)) = unit_type.zip(place) else { return 0 };
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(c) = s.read(|world, _| case_ops::improve_cost(world, g.me_handle.0, unit_type, place)) else {
        return 0;
    };
    l.create_table(0, 7);
    for (i, name) in RESOURCE_NAMES.iter().enumerate() {
        set_int(l, name, c.cost[i]);
    }
    set_int(l, c"level", c.level);
    set_int(l, c"max", c.max);
    1
}

/// port: `ai.difficulty()` -> the seat's AI level now (0 easy .. 2 hard, `EEComputerPlayer::mDifficulty`): a change in
/// the game (crate::cp::difficulty) moves it; `ai.tuning()`'s `difficulty` and `cheats` are the ones at that call
pub(super) fn lua_difficulty(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let _state = StateRef::charged(l, input.player, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(difficulty) = _state.read(|w, _| Some(g.me.view(w)?.player().computer()?.fields.difficulty)) else {
        return 0;
    };
    l.push_integer(i64::from(difficulty));
    1
}

/// `ai.tuning()` -> what the classic computer player reads from data for this seat (floats as thousandths, keys
/// ending in _k)
pub(super) fn lua_tuning(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let state = StateRef::charged(l, me_handle, COST_CALL + 40 * COST_RECORD / 10);
    let Some(g) = input.command_seat(l) else { return 0 };
    let mut tu = EeAiUnitsTuning::default();
    let Some((map, difficulty, behavior)) = state.read(|w, _| {
        let me = g.me.view(w)?;
        let cp = &me.player().computer()?.fields;
        Some((host_ops::tuning(w, input.view(w), me, &mut tu)?, cp.difficulty, tuning_behavior(&g, cp)))
    }) else {
        return 0;
    };
    l.create_table(0, 16);
    set_int(l, c"difficulty", difficulty as i32);
    set_bool(l, c"deathmatch", tu.deathmatch);
    set_bool(l, c"all_managers", tu.all_managers);
    set_int(l, c"epoch_start", tu.epoch_start);
    set_int(l, c"epoch_end", tu.epoch_end);
    set_int(l, c"era_start", tu.era_start);
    set_int(l, c"era_end", tu.era_end);
    set_int(l, c"epoch_count", tu.epoch_count);
    set_bool(l, c"island", map.has_any(MapCharacteristics::ISLANDS));
    set_bool(l, c"planets", map.has_any(MapCharacteristics::PLANETS));
    set_bool(l, c"waterless", map.has_any(MapCharacteristics::WATERLESS));
    set_bool(l, c"space", tu.space);
    set_int(l, c"water_tiles", tu.water_tiles);
    set_int(l, c"land_tiles", tu.land_tiles);
    set_int(l, c"space_tiles", tu.space_tiles);
    set_int(l, c"largest_sea", tu.largest_sea);
    set_bool(l, c"fills_garrison", tu.fills_garrison);
    set_bool(l, c"sees_all", tu.sees_all);
    set_int(l, c"population_limit", tu.population_limit);
    l.create_table(0, 7);
    const CHEATS: [(&CStr, AiCheats); 7] = [
        (c"cost", AiCheats::COST),
        (c"reveal", AiCheats::REVEAL),
        (c"epochs", AiCheats::EPOCHS),
        (c"extra", AiCheats::EXTRA),
        (c"popband", AiCheats::POPULATION_BAND),
        (c"catchup", AiCheats::CATCH_UP),
        (c"retire", AiCheats::RETIRE),
    ];
    for (name, cheat) in CHEATS {
        set_bool(l, name, tu.cheats.has(cheat));
    }
    l.set_field(-2, c"cheats");
    l.create_table(0, 32);
    set_str(l, c"id", CStr::from_bytes_until_nul(&tu.id).unwrap_or(c""));
    set_int(l, c"epoch_pressure_start_k", milli(tu.epoch_pressure_start));
    set_int(l, c"epoch_pressure_full_k", milli(tu.epoch_pressure_full));
    set_int(l, c"stone_span_k", milli(tu.stone_span));
    set_int(l, c"safe_bonus_k", milli(tu.safe_bonus));
    set_int(l, c"surplus", tu.surplus);
    set_int(l, c"surplus_cut_k", milli(tu.surplus_cut));
    set_int(l, c"low_stock", tu.low_stock);
    l.create_table(0, 5);
    for (k, name) in RESOURCE_NAMES.iter().enumerate() {
        set_int(l, name, milli(tu.floor[k]));
    }
    l.set_field(-2, c"floor_k");
    set_int(l, c"max_citizen_share_k", milli(tu.max_citizen_share));
    set_int(l, c"wood_slots", tu.wood_slots);
    set_int(l, c"moves_per_cycle", tu.moves_per_cycle);
    set_bool(l, c"demand_split", tu.demand_split);
    set_bool(l, c"coast_fishing", tu.coast_fishing);
    set_bool(l, c"forage_patches", tu.forage_patches);
    set_bool(l, c"claim_range", tu.claim_range);
    set_bool(l, c"claim_needed", tu.claim_needed);
    set_int(l, c"early_town_centers", tu.early_town_centers);
    set_int(l, c"early_trainers", tu.early_trainers);
    set_bool(l, c"patch_expand", tu.patch_expand);
    set_int(l, c"standing_army_k", milli(tu.standing_army));
    set_int(l, c"army_floor_k", milli(tu.army_floor));
    set_bool(l, c"militia", tu.militia);
    set_bool(l, c"militia_towers", tu.militia_towers);
    set_int(l, c"prehistoric_army", tu.prehistoric_army);
    set_bool(l, c"prehistoric_attacks", !tu.prehistoric_peace);
    set_bool(l, c"stone_attacks", !tu.stone_peace);
    set_bool(l, c"naval_flee", tu.naval_flee);
    l.set_field(-2, c"personality");
    // the behaviour record values (EEComputerPlayer::Init; a scenario's SetAIVariable may have changed them)
    l.create_table(0, 180);
    for (name, value) in behavior {
        set_int(l, name, value);
    }
    set_int(l, c"epoch_advance_time_scale_k", milli(tu.epoch_advance_time_scale));
    const FIGHTERS: [&CStr; 6] = [
        c"carrier_fighters_easy",
        c"carrier_fighters_medium",
        c"carrier_fighters_hard",
        c"carrier_fighters_dm_easy",
        c"carrier_fighters_dm_medium",
        c"carrier_fighters_dm_hard",
    ];
    for (k, name) in FIGHTERS.iter().enumerate() {
        set_int(l, name, tu.carrier_fighters[k]);
    }
    set_int(l, c"population_cap_own_weight_k", milli(tu.population_cap_own_weight));
    set_int(l, c"population_cap_other_weight_k", milli(tu.population_cap_other_weight));
    l.set_field(-2, c"behavior");
    1
}

/// The behaviour record's values (EEComputerPlayer::Init's copies, `EeCpFields`), in the C++'s order
fn tuning_behavior(g: &CommandSeat<'_>, cp: &crate::cp::fields::EeCpFields) -> [(&'static CStr, i32); 182] {
    [
        (c"assist_allies_delay_easy", cp.assist_allies_delay_easy),
        (c"assist_allies_delay_medium", cp.assist_allies_delay_medium),
        (c"assist_allies_delay_hard", cp.assist_allies_delay_hard),
        (c"naval_unit_weight_k", milli(cp.naval_unit_weight)),
        (c"air_unit_weight_k", milli(cp.air_unit_weight)),
        (c"max_flame_throwers", cp.max_flame_throwers),
        (c"unit_cost_medium_k", milli(cp.unit_cost_medium)),
        (c"carrier_max_per_group", cp.carrier_max_per_group),
        (c"carrier_pop_percentage_k", milli(cp.carrier_pop_percentage)),
        (c"carrier_chance_k", milli(cp.carrier_chance)),
        (c"num_air_explorers", cp.num_air_explorers),
        (c"computer_aggression_k", milli(cp.computer_aggression)),
        (c"attack_enemy_chance", cp.attack_enemy_chance),
        (c"attack_to_claim_resource_chance", cp.attack_to_claim_resource_chance),
        (c"attack_for_revenge_chance", cp.attack_for_revenge_chance),
        (c"attack_group_size_min", cp.attack_group_size_min),
        (c"attack_group_size_max", cp.attack_group_size_max),
        (c"attack_frequency_per_epoch_k", milli(cp.attack_frequency_per_epoch)),
        (c"attack_frequency_modifier_easy", cp.attack_frequency_modifier_easy),
        (c"attack_frequency_modifier_hard", cp.attack_frequency_modifier_hard),
        (c"attack_frequency_floor", cp.attack_frequency_floor),
        (c"attack_frequency_ceiling", cp.attack_frequency_ceiling),
        (c"attack_frequency_min", cp.attack_frequency_min),
        (c"attack_frequency_max", cp.attack_frequency_max),
        (c"initial_attack_delay_per_epoch", cp.initial_attack_delay_per_epoch),
        (c"attack_delay_modifier_easy", cp.attack_delay_modifier_easy),
        (c"attack_delay_modifier_hard", cp.attack_delay_modifier_hard),
        (c"attack_delay_floor", cp.attack_delay_floor),
        (c"attack_delay_ceiling", cp.attack_delay_ceiling),
        (c"initial_attack_delay_min", cp.initial_attack_delay_min),
        (c"initial_attack_delay_max", cp.initial_attack_delay_max),
        (c"specialized_unit_percentage_k", milli(cp.specialized_unit_percentage)),
        (c"attack_group_modifier_easy", cp.attack_group_modifier_easy),
        (c"attack_group_modifier_medium", cp.attack_group_modifier_medium),
        (c"attack_group_modifier_hard", cp.attack_group_modifier_hard),
        (c"rps_selection_non_islands_k", milli(cp.rps_selection_non_islands)),
        (c"rps_selection_islands_k", milli(cp.rps_selection_islands)),
        (c"specialized_unit_chance_k", milli(cp.specialized_unit_chance)),
        (c"bonzai_attack_level", cp.bonzai_attack_level),
        (c"dm_early_attack_time", cp.dm_early_attack_time as i32),
        (c"dm_early_attack_scale_k", milli(cp.dm_early_attack_scale)),
        (c"town_guard_percentage_k", milli(cp.town_guard_percentage)),
        (c"citizen_percentage_k", milli(cp.citizen_percentage)),
        (c"unit_cost_reduction_easy", cp.unit_cost_reduction_easy),
        (c"unit_cost_reduction_hard", cp.unit_cost_reduction_hard),
        (c"defense_group_size_min", cp.defense_group_size_min),
        (c"defense_group_size_max", cp.defense_group_size_max),
        (c"epoch_frequency_min", cp.epoch_frequency_min),
        (c"epoch_frequency_max", cp.epoch_frequency_max),
        (c"epoch_catch_up_min", cp.epoch_catch_up_min),
        (c"epoch_catch_up_max", cp.epoch_catch_up_max),
        (c"epoch_catch_up_easy_k", milli(cp.epoch_catch_up_easy)),
        (c"epoch_catch_up_hard_k", milli(cp.epoch_catch_up_hard)),
        (c"epoch_catch_up_deathmatch_k", milli(cp.epoch_catch_up_deathmatch)),
        (c"epoch_frequency_modifier_easy", cp.epoch_frequency_modifier_easy),
        (c"epoch_frequency_modifier_hard", cp.epoch_frequency_modifier_hard),
        (c"expansion_timer_easy", cp.expansion_timer_easy),
        (c"expansion_timer_medium", cp.expansion_timer_medium),
        (c"expansion_timer_hard", cp.expansion_timer_hard),
        (c"guard_continent_percentage_k", milli(cp.guard_continent_percentage)),
        (c"guard_chokepoint_air_percentage_k", milli(cp.guard_chokepoint_air_percentage)),
        (c"guard_chokepoint_percentage_k", milli(cp.guard_chokepoint_percentage)),
        (c"guard_high_ground_percentage_k", milli(cp.guard_high_ground_percentage)),
        (c"guard_town_percentage_k", milli(cp.guard_town_percentage)),
        (c"guard_town_land_percentage_k", milli(cp.guard_town_land_percentage)),
        (c"guard_waterway_percentage_k", milli(cp.guard_waterway_percentage)),
        (c"hero_max_per_group", cp.hero_max_per_group),
        (c"hero_pop_percentage_k", milli(cp.hero_pop_percentage)),
        (c"hero_chance_k", milli(cp.hero_chance)),
        (c"num_improved_unit_types", cp.num_improved_unit_types),
        (c"num_improved_attributes", cp.num_improved_attributes),
        (c"replenish_delay_min", cp.replenish_delay_min),
        (c"replenish_delay_max", cp.replenish_delay_max),
        (c"num_land_explorers", cp.num_land_explorers),
        (c"num_sea_explorers", cp.num_sea_explorers),
        (c"num_choke_points_to_guard", cp.num_choke_points_to_guard),
        (c"anti_air_max", cp.anti_air_max),
        (c"airport_max", cp.airport_max),
        (c"archery_range_max", cp.archery_range_max),
        (c"barracks_max", cp.barracks_max),
        (c"dock_max", cp.dock_max),
        (c"granary_max", cp.granary_max),
        (c"hospital_max", cp.hospital_max),
        (c"cyber_factory_max", cp.cyber_factory_max),
        (c"cyber_lab_max", cp.cyber_lab_max),
        (c"naval_yard_max", cp.naval_yard_max),
        (c"university_max", cp.university_max),
        (c"siege_factory_max", cp.siege_factory_max),
        (c"space_dock_max", cp.space_dock_max),
        (c"stable_max", cp.stable_max),
        (c"tank_factory_max", cp.tank_factory_max),
        (c"temple_max", cp.temple_max),
        (c"tower_max", cp.tower_max),
        (c"defensive_unit_cap_k", milli(cp.defensive_unit_cap)),
        (c"siege_weapon_percentage_k", milli(cp.siege_weapon_percentage)),
        (c"max_attack_response_range_k", milli(cp.max_attack_response_range)),
        (c"min_military_buildings_easy", cp.min_military_buildings_easy),
        (c"min_military_buildings_easy_dm", cp.min_military_buildings_easy_dm),
        (c"min_military_buildings_medium", cp.min_military_buildings_medium),
        (c"min_military_buildings_medium_dm", cp.min_military_buildings_medium_dm),
        (c"min_military_buildings_hard", cp.min_military_buildings_hard),
        (c"min_military_buildings_hard_dm", cp.min_military_buildings_hard_dm),
        (c"military_pop_percentage_k", milli(cp.military_pop_percentage)),
        (c"aid_threat_threshold_k", milli(cp.aid_threat_threshold)),
        (c"pop_limit_adjustment_easy", cp.pop_limit_adjustment_easy),
        (c"pop_limit_adjustment_medium", cp.pop_limit_adjustment_medium),
        (c"pop_limit_adjustment_hard", cp.pop_limit_adjustment_hard),
        (c"priest_max_per_group", cp.priest_max_per_group),
        (c"priest_pop_percentage_k", milli(cp.priest_pop_percentage)),
        (c"priest_chance_k", milli(cp.priest_chance)),
        (c"prophet_max_per_group", cp.prophet_max_per_group),
        (c"prophet_pop_percentage_k", milli(cp.prophet_pop_percentage)),
        (c"prophet_chance_k", milli(cp.prophet_chance)),
        (c"research_frequency", cp.research_frequency),
        (c"research_frequency_modifier_easy", cp.research_frequency_modifier_easy),
        (c"research_frequency_modifier_hard", cp.research_frequency_modifier_hard),
        (c"drop_off_distance", cp.drop_off_distance),
        (c"extra_resources", cp.extra_resources),
        (c"town_center_upgrade_timer", cp.town_center_upgrade_timer),
        (c"capitol_upgrade_timer", cp.capitol_upgrade_timer),
        (c"max_enabled_managers", cp.max_enabled_managers),
        (c"manager_attack_wait", cp.manager_attack_wait),
        (c"manager_epoch_advance_wait", cp.manager_epoch_advance_wait),
        (c"enable_stock_production", cp.enable_stock_production),
        (c"enable_stock_resource", cp.enable_stock_resource),
        (c"enable_stock_civilization", cp.enable_stock_civilization),
        (c"enable_stock_exploration", cp.enable_stock_exploration),
        (c"enable_stock_defense", cp.enable_stock_defense),
        (c"enable_stock_build", cp.enable_stock_build),
        (c"enable_stock_5", cp.le80),
        (c"enable_stock_research", cp.enable_stock_research),
        (c"enable_stock_combat", cp.enable_stock_combat),
        (c"enable_interval_k", milli(cp.enable_interval)),
        (c"military_count_weight_k", milli(cp.military_count_weight)),
        (c"worker_count_weight_k", milli(cp.worker_count_weight)),
        (c"units_per_anti_air", cp.units_per_anti_air_building),
        (c"units_per_airport", cp.units_per_airport),
        (c"units_per_archery_range", cp.units_per_archery_range),
        (c"units_per_barracks", cp.units_per_barracks),
        (c"units_per_dock", cp.units_per_dock),
        (c"units_per_granary", cp.units_per_granary),
        (c"units_per_hospital", cp.units_per_hospital),
        (c"units_per_cyber_factory", cp.units_per_cyber_factory),
        (c"units_per_cyber_lab", cp.units_per_cyber_lab),
        (c"units_per_naval_yard", cp.units_per_naval_yard),
        (c"units_per_university", cp.units_per_university),
        (c"units_per_siege_factory", cp.units_per_siege_factory),
        (c"units_per_space_dock", cp.units_per_space_dock),
        (c"units_per_stable", cp.units_per_stable),
        (c"units_per_tank_factory", cp.units_per_tank_factory),
        (c"units_per_temple", cp.units_per_temple),
        (c"units_per_tower", cp.units_per_tower),
        (c"tower_spacing_k", milli(cp.tower_spacing)),
        (c"ships_to_maintain_dm_easy", cp.ships_to_maintain_dm_easy),
        (c"ships_to_maintain_dm_medium", cp.ships_to_maintain_dm_medium),
        (c"ships_to_maintain_dm_hard", cp.ships_to_maintain_dm_hard),
        (c"ships_to_maintain_easy", cp.ships_to_maintain_easy),
        (c"ships_to_maintain_medium", cp.ships_to_maintain_medium),
        (c"ships_to_maintain_hard", cp.ships_to_maintain_hard),
        (c"ship_maintenance_timer", cp.ship_maintenance_timer),
        (c"defensive_unit_update_easy", cp.defensive_unit_update_easy),
        (c"defensive_unit_update_medium", cp.defensive_unit_update_medium),
        (c"defensive_unit_update_hard", cp.defensive_unit_update_hard),
        (c"dm_defensive_unit_update_easy", cp.dm_defensive_unit_update_easy),
        (c"dm_defensive_unit_update_medium", cp.dm_defensive_unit_update_medium),
        (c"dm_defensive_unit_update_hard", cp.dm_defensive_unit_update_hard),
        (c"town_guard_update_easy", cp.town_guard_update_easy),
        (c"town_guard_update_medium", cp.town_guard_update_medium),
        (c"town_guard_update_hard", cp.town_guard_update_hard),
        (c"dm_town_guard_update_easy", cp.dm_town_guard_update_easy),
        (c"dm_town_guard_update_medium", cp.dm_town_guard_update_medium),
        (c"dm_town_guard_update_hard", cp.dm_town_guard_update_hard),
        (c"island_expansion_timer_easy", cp.island_expansion_timer_easy),
        (c"island_expansion_timer_medium", cp.island_expansion_timer_medium),
        (c"island_expansion_timer_hard", cp.island_expansion_timer_hard),
        (c"dm_attack_frequency_modifier_easy_k", milli(cp.dm_attack_frequency_modifier_easy)),
        (c"dm_attack_frequency_modifier_medium_k", milli(cp.dm_attack_frequency_modifier_medium)),
        (c"dm_attack_frequency_modifier_hard_k", milli(cp.dm_attack_frequency_modifier_hard)),
        (c"dm_initial_attack_modifier_easy_k", milli(cp.dm_initial_attack_modifier_easy)),
        (c"dm_initial_attack_modifier_medium_k", milli(cp.dm_initial_attack_modifier_medium)),
        (c"dm_initial_attack_modifier_hard_k", milli(cp.dm_initial_attack_modifier_hard)),
        (c"mining_limit", g.me.mining_limit),
    ]
}

// ---------------------------------------------------------------------------------------------------------------
// The AI's voice and identity (the Age of AI port): its chat lines and inbox, the language model transport, and the
// player's name, colour and civilization name

/// The game does not implement the Lua voice and identity setters (say, name,
/// color or civ). Keep their binding, call budget and false result.
pub(super) fn unsupported_identity(l: LuaCtx<'_>) -> i32 {
    StateRef::charged(l, me_of(l), COST_CALL);
    l.push_boolean(false);
    1
}

/// `ai.chat()` -> the next in-game chat line since the last call: `text, player`, or nil
pub(super) fn lua_chat(l: LuaCtx<'_>) -> i32 {
    let me_handle = me_of(l);
    let line = StateRef::charged_query(l, me_handle, COST_CALL, || Some(crate::ai::chat::Poll)).flatten();
    match line {
        Some((player, text)) => {
            l.push_bytes(&text);
            l.push_integer(player as i64);
            2
        }
        None => {
            l.push_nil();
            1
        }
    }
}

/// A table field's text (`""` when absent or not a string), pushed and popped.
fn table_text(l: LuaCtx<'_>, table: i32, key: &CStr) -> String {
    l.get_field(table, key);
    let text = l.to_cstr(-1).map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    l.pop(1);
    text
}

/// Lua's type of a missing argument (`lua.h`'s `LUA_TNONE`).
const LUA_TNONE: i32 = -1;

/// `ai.llm()` / `ai.llm(seq)` -> this player's answer to that request or a later one (nil while none) and its
/// sequence; `ai.llm{url, api_key, model, timeout, enabled, think}` configures; `ai.llm(prompt[, system])` starts one
/// request and returns the sequence to poll with (nil when disabled or busy). For a mod's computer player it is always
/// disabled.
pub(super) fn lua_llm(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let state = StateRef::charged(l, me_handle, COST_CALL);
    let player = input.actor(l).map_or(0, |me| me.player_id().raw() as i32);
    let kind = l.type_of(1);
    let offline = state.read(|world, _| {
        let ai = LiveNext::existing_in(world, me_handle).map(|seat| seat.apply(|s| s.ai.clone()));
        ai.is_some_and(|ai| world.ai_session().is_offline(&ai))
    });
    if offline && matches!(kind, LUA_TTABLE | LUA_TSTRING) {
        if kind == LUA_TTABLE {
            l.push_boolean(false);
        } else {
            l.push_nil();
        }
        return 1;
    }
    if kind == LUA_TNONE || kind == LUA_TNIL || kind == LUA_TNUMBER {
        let since = if kind == LUA_TNUMBER { l.to_integer(1) as u64 } else { 0 };
        let (reply, seq) = state.read(|world, _| world.llm.poll(player, since));
        match reply {
            Some(answer) => l.push_bytes(&answer),
            None => l.push_nil(),
        }
        l.push_integer(seq as i64);
        return 2;
    }
    if kind == LUA_TTABLE {
        l.get_field(1, c"enabled");
        let enabled = l.to_boolean(-1);
        l.pop(1);
        let url = table_text(l, 1, c"url");
        let key = table_text(l, 1, c"api_key");
        let model = table_text(l, 1, c"model");
        l.get_field(1, c"timeout");
        let timeout = if matches!(l.type_of(-1), LUA_TNUMBER | LUA_TSTRING) { l.to_integer(-1) as i32 } else { 20 };
        l.pop(1);
        l.get_field(1, c"think");
        let think = l.to_boolean(-1);
        l.pop(1);
        l.get_field(1, c"max_tokens");
        let max_tokens = if matches!(l.type_of(-1), LUA_TNUMBER | LUA_TSTRING) { l.to_integer(-1) as i32 } else { 300 };
        l.pop(1);
        l.get_field(1, c"temperature");
        let temperature = if matches!(l.type_of(-1), LUA_TNUMBER | LUA_TSTRING) { l.to_integer(-1) as i32 } else { 80 };
        l.pop(1);
        let extra = table_text(l, 1, c"extra");
        state.command().submit(crate::ai::llm::ClientConfig {
            url,
            key,
            model,
            enabled,
            timeout_s: timeout,
            think,
            max_tokens,
            temperature,
            extra,
        });
        l.push_boolean(true);
        return 1;
    }
    if kind == LUA_TSTRING {
        let prompt = l.to_cstr(1).map_or(&[][..], |s| s.to_bytes());
        let system = l.to_cstr(2).map(|s| s.to_bytes());
        let seq = state.command().submit(crate::ai::llm::Submit { player, system, prompt });
        if seq == 0 {
            l.push_nil();
        } else {
            l.push_integer(seq as i64);
        }
        return 1;
    }
    l.push_nil();
    1
}

// ---------------------------------------------------------------------------------------------------------------
// The commands over the player's own state

/// `ai.improve(unit, n)`: one level of improvement n for the unit's class
pub(super) fn lua_improve(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let id = if is_int(l, 1) { int_at(l, 1) } else { 0 };
    let place = if is_int(l, 2) {
        u32::try_from(l.to_integer(2)).ok().and_then(case_ops::ImprovementPlace::from_number)
    } else {
        None
    };
    let Some(place) = place else { return refuse(l, Refusal::BadArgument) };
    let unit = s.read(|world, state| {
        let unit = g.own_in(world, state, id)?;
        let unit_type = unit.class_in(world)?.unit_type();
        let case_ops::ImprovementPlace::Kind(kind) = place else { return Some((unit.id(), unit_type, None)) };
        let economy = crate::units::player_econ::game::EconomyView { world, player: Some(me_handle.0) };
        let order = crate::units::player::ImprovementOrder { unit_type, kind };
        Some((unit.id(), unit_type, economy.can_buy(order, None, world).then_some(kind)))
    });
    let Some((unit_id, unit_type, affordable)) = unit else { return refuse(l, Refusal::BadArgument) };
    let args = [unit_type.raw().into(), int_at(l, 2)];
    let Some(kind) = affordable else {
        let trace = CommandTrace::refused("improve", Refusal::CannotAfford, args);
        admission::trace_selection(&g, s, trace, Some(&[id]));
        return refuse(l, Refusal::CannotAfford);
    };
    exec(&g, s, Execution::Borrowed, GameMessageKind::ImproveUnit, &[V::I(i64::from(unit_id)), V::I(kind as i64)]);
    admission::trace_selection(&g, s, CommandTrace::accepted("improve", 1, args), Some(&[id]));
    accept(l, 1)
}

/// `ai.gate(type, x, y)`: a gate of the class over the finished wall pieces at the tile, at once (EEBuildGate);
/// cannot_place where no wall of five finished pieces lies
pub(super) fn lua_gate(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let named = l.type_of(1) == LUA_TNIL || (l.type_of(1) == LUA_TSTRING && l.str_eq(1, c"gate"));
    let explicit = (!named || tree(&g).is_none()).then(|| class_arg(l, s, 1));
    let tile = (is_int(l, 2) && is_int(l, 3)).then(|| (int_at(l, 2), int_at(l, 3)));
    let plan = s.scan(|world, st| {
        use crate::units::kinds::{class_kinds_of, ClassKinds};
        let unit_type =
            explicit.unwrap_or_else(|| Some(world_ops::epoch_class(world, &g, world_ops::Fortification::Gate)));
        let class = class_at(world, unit_type).filter(|c| class_kinds_of(c.category()).is(ClassKinds::GATE))?;
        let tech = world.technology_of(world.player_by_handle(g.me_handle.0), class.unit_class());
        let known = tree(&g).and_then(|tr| world.tech().tree_get(tr, tech?)).is_some();
        let (x, y) = tile?;
        let map = order_tiles(world, &g, &[(x, y)])?;
        st.ids2.clear();
        let side = known.then(|| host_ops::gate_side(world, me_handle, map, [x, y]));
        Some((unit_type?.raw().into(), tech, (x, y), side))
    });
    let Some((unit_type, tech, (x, y), side)) = plan else {
        return refuse(l, Refusal::BadArgument);
    };
    let Some(side) = side else {
        trace_cmd(&g, s, CommandTrace::refused("gate", Refusal::NotInEpoch, [unit_type, 0]));
        return refuse(l, Refusal::NotInEpoch);
    };
    if side == 0 {
        trace_cmd(&g, s, CommandTrace::refused("gate", Refusal::CannotPlace, [unit_type, x * 10000 + y]));
        return refuse(l, Refusal::CannotPlace);
    }
    let me_id = g.me.player_id().raw() as i64;
    exec(
        &g,
        s,
        Execution::AsIs,
        GameMessageKind::BuildGate,
        &[V::P(x as f32, y as f32), V::I(TechnologyId::to_record(tech).into()), V::I(side), V::I(me_id)],
    );
    trace_cmd(&g, s, CommandTrace::accepted("gate", 1, [unit_type, x * 10000 + y]));
    accept(l, 1)
}

fn resource_of(g: &CommandSeat<'_>, resource: ResourceType) -> i32 {
    g.me.caps[resource.index()]
}

/// `ai.stock()` returns the calling player's five balances after any earlier
/// commands in this turn. The strategy's view still describes turn start.
pub(super) fn lua_stock(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let _state = StateRef::charged(l, input.player, COST_RECORD);
    let Some(g) = input.command_seat(l) else { return 0 };
    l.create_table(0, RESOURCE_NAMES.len() as i32);
    for (resource, name) in ResourceType::STOCKED.into_iter().zip(RESOURCE_NAMES) {
        set_int(l, name, resource_of(&g, resource));
    }
    1
}

/// A live seat uses the published computer link. An admitted replay
/// resolves the same slot in its own arena without a game header.
fn recipient(input: BindingWorld<'_>, s: StateRef<'_>, slot: i32) -> Option<(PlayerHandle, Option<CpHandle>)> {
    if slot <= 0 {
        return None;
    }
    s.read(|world, _| {
        let p = input.slot_in(world, slot as usize)?;
        let cp = if input.header.is_some() {
            CpHandle::published(p)
        } else {
            if p.id() != slot as u32 {
                return None;
            }
            CpHandle::for_player(p.player())
        };
        Some((p.key(), cp))
    })
}

/// `ai.tribute(player, {food=, wood=, stone=, gold=, iron=})`: the resources given as a human's tribute
pub(super) fn lua_tribute(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::direct_command(l, me_handle);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let other = if is_int(l, 1) { int_at(l, 1) } else { -1 };
    if recipient(input, s, other).is_none_or(|(p, _)| p == g.me.key()) || l.type_of(2) != LUA_TTABLE {
        return refuse(l, Refusal::BadArgument);
    }
    let mut amount = [0i32; 5];
    let mut total: i32 = 0;
    for k in 0..5 {
        amount[k] = units_lua::opt_amount(l, 2, RESOURCE_NAMES[k]);
        if amount[k] > resource_of(&g, ResourceType::STOCKED[k]) {
            trace_cmd(&g, s, CommandTrace::refused("tribute", Refusal::CannotAfford, [other, amount[k]]));
            return refuse(l, Refusal::CannotAfford);
        }
        total = total.wrapping_add(amount[k]);
    }
    if total <= 0 {
        return refuse(l, Refusal::BadArgument);
    }
    // opt_amount can run Lua table accessors. Resolve the slot again.
    let Some((target, receiver)) = recipient(input, s, other).filter(|(p, _)| *p != g.me.key()) else {
        return refuse(l, Refusal::BadArgument);
    };
    s.command().submit(world_ops::GiveTribute {
        from: me_handle,
        sender: g.me.player_id(),
        to: target,
        receiver,
        amounts: amount,
    });
    trace_cmd(&g, s, CommandTrace::accepted("tribute", 1, [other, total]));
    accept(l, 1)
}

/// `ai.request_help(player, n)`: ask another AI for up to `n` soldiers (the event `help_request`)
pub(super) fn lua_request_help(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let other = if is_int(l, 1) { int_at(l, 1) } else { -1 };
    let n = if is_int(l, 2) { int_at(l, 2).clamp(1, 20) } else { 3 };
    let sender = g.me.player_id();
    let Some((_, Some(cp))) = recipient(input, s, other) else { return refuse(l, Refusal::BadArgument) };
    if !s.read(|world, _| {
        let Some((receiver, objects)) = cp.select_in(world) else { return false };
        if !objects.has_strategy() {
            return false;
        }
        crate::ai::next_game::next_event_add_in(receiver, crate::ai::next_save::StrategyEvent::help_request(sender, n));
        true
    }) {
        return refuse(l, Refusal::BadArgument);
    }
    accept(l, 1)
}

/// `ai.trade(resource, "buy" or "sell", n)`: n lots of 100 bought with gold or sold for it (1 or 5 a call)
pub(super) fn lua_trade(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::direct_command(l, me_handle);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let resource = match l.type_of(1) == LUA_TSTRING {
        true => match l.to_cstr(1).map_or(&b""[..], CStr::to_bytes) {
            b"food" => Some(ResourceType::FOOD),
            b"wood" => Some(ResourceType::WOOD),
            b"stone" => Some(ResourceType::STONE),
            b"iron" => Some(ResourceType::IRON),
            _ => None,
        },
        false => None,
    };
    let way: &[u8] = if l.type_of(2) == LUA_TSTRING { l.to_cstr(2).map_or(&b""[..], CStr::to_bytes) } else { b"" };
    let sell = way == b"sell";
    let n = if is_int(l, 3) { int_at(l, 3) } else { 1 };
    let Some(resource) = resource.filter(|_| (sell || way == b"buy") && (n == 1 || n == 5)) else {
        return refuse(l, Refusal::BadArgument);
    };
    let stock = if sell { resource_of(&g, resource) } else { resource_of(&g, ResourceType::GOLD) };
    if stock <= 0 {
        trace_cmd(&g, s, CommandTrace::refused("trade", Refusal::CannotAfford, [resource.raw(), n]));
        return refuse(l, Refusal::CannotAfford);
    }
    exec(
        &g,
        s,
        Execution::BorrowedChecked,
        GameMessageKind::ExchangeResources,
        &[V::I(sell as i64), V::I(resource.raw() as i64), V::I((n == 5) as i64)],
    );
    trace_cmd(&g, s, CommandTrace::accepted("trade", n, [resource.raw(), sell as i32]));
    accept(l, n)
}

/// Resolve both participants and begin the stance while the roster is
/// borrowed. Sight and team callbacks must run only after the edit.
struct DiplomacyOrder<'t> {
    input: BindingWorld<'t>,
    sender: PlayerId,
    other: PlayerId,
    ally: bool,
}

impl crate::units::player::PlayerMutation for DiplomacyOrder<'_> {
    type Output = Option<crate::units::player_diplomacy::PendingStance>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let me = self.input.player.0;
        let target = self.input.slot_in(world, self.other.index())?;
        if target.key() == me {
            return None;
        }
        let map = if let Some(view) = self.input.view(world) {
            view.map_handle().is_some()
        } else {
            // Installed players need both sight lists and, for a power 4
            // holder, the same population rules as a published match.
            let a = world.player_by_handle(me)?;
            let b = target.player();
            if target.id() != u32::from(self.other.raw())
                || (a.rts.save_vis_map && b.rts.save_vis_map && (a.lists.is_none() || b.lists.is_none()))
            {
                return None;
            }
            if world.population_rules.is_none()
                && world
                    .players()
                    .any(|(_, p)| p.fields.wonder_state.powers.contains(&crate::unit_ids::WonderPower::Population))
            {
                return None;
            }
            world.map().is_some()
        };
        let order = crate::units::player_diplomacy::WorldStance {
            ids: [self.sender, self.other],
            players: [me, target.key()],
            stance: u32::from(!self.ally),
            map,
        };
        Some(order.begin(world))
    }
}

/// `ai.resign()`: surrender only the computer running this script.
pub(super) fn lua_resign(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::direct_command(l, input.player);
    let command = s.command();
    let pending = command.execute(|world| {
        let pending = crate::units::game_over::Resignation::computer(world, input.player.0)?;
        if let Some((id, player)) = pending.departed {
            world.announce_departure(id, player);
        }
        command.state().owner.flush_outputs_in(world);
        Some(pending)
    });
    let Some(pending) = pending else { return refuse(l, Refusal::BadArgument) };
    let (_, mut change) = pending.result();
    loop {
        let next = command.execute(|world| {
            let next = change.advance(world);
            command.state().owner.flush_outputs_in(world);
            next
        });
        let Some(next) = next else { break };
        change = next;
    }
    accept(l, 1)
}

/// `ai.diplomacy(player, "ally" or "enemy")`: the stance towards another player
pub(super) fn lua_diplomacy(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::direct_command(l, input.player);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let other = if is_int(l, 1) { int_at(l, 1) } else { -1 };
    if other <= 0 {
        return refuse(l, Refusal::BadArgument);
    }
    let stance: &[u8] = if l.type_of(2) == LUA_TSTRING { l.to_cstr(2).map_or(&b""[..], CStr::to_bytes) } else { b"" };
    let ally = stance == b"ally";
    if !ally && stance != b"enemy" {
        return refuse(l, Refusal::BadArgument);
    }
    let sender = g.me.player_id();
    let Some(target) = PlayerId::from_index(other as usize) else {
        return refuse(l, Refusal::BadArgument);
    };
    let order = DiplomacyOrder { input, sender, other: target, ally };
    let changed = {
        let command = s.command();
        let state = command.state();
        if let Some(pending) = command.execute(|sim_world| state.notify(order, sim_world)) {
            command.execute(|sim_world| pending.finish(state.owner, |world| world.minimap.redraw(), sim_world));
            true
        } else {
            false
        }
    };
    if !changed {
        return refuse(l, Refusal::BadArgument);
    }
    trace_cmd(&g, s, CommandTrace::accepted("diplomacy", 1, [other, i32::from(!ally)]));
    accept(l, 1)
}

/// `ai.garrison_fill(id, n)` -> ok: an own finished building's garrison raised by n with no citizen going in (only
/// for an AI whose manifest entry declares "fills_garrison")
pub(super) fn lua_garrison_fill(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else {
        l.push_boolean(false);
        return 1;
    };
    if !s.read(|world, _| g.me.capabilities(world).is_some_and(|e| e.fills_garrison)) || !is_int(l, 1) || !is_int(l, 2)
    {
        l.push_boolean(false);
        return 1;
    }
    let raw_id = int_at(l, 1);
    let n = int_at(l, 2);
    let grant = s.read(|world, state| {
        let c = g.own_in(world, state, raw_id)?;
        let capacity = c.class_in(world)?.unit_class().fields.garrison_capacity;
        if n <= 0 || !c.is_built() || c.hit_points() <= 0 || capacity <= 0 {
            return None;
        }
        let fields = c.complex_fields();
        let count = fields.garrison_count.wrapping_add(n);
        Some((c.key(), count, fields.garrison_population))
    });
    let done = grant.is_some_and(|(unit, count, population)| {
        let command = s.command();
        command.execute(|sim_world| {
            crate::units::cu_cargo::add_garrison(
                &mut crate::units::cu_body::game::Game::for_owner(command.state().owner),
                Some(unit),
                i64::from(count),
                i64::from(population),
                sim_world,
            )
        })
    });
    trace(
        s.read(|w, _| crate::ai::trace_line::TraceSample::capture(w, me_handle)),
        c"next.garrison_fill",
        &format!("id={} n={} done={}", int_at(l, 1), n, done as i32),
    );
    l.push_boolean(done);
    1
}

/// TEST ONLY (EE_AI_TEST_SPAWN=1): `ai.test_spawn(type, x, y, player)` -> true: the cheat's unit (EEMHackANewUnit)
/// is made. Off: false
pub(super) fn lua_test_spawn(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let unit_type = class_arg(l, s, 1);
    let Some(g) = input.command_seat(l) else {
        l.push_boolean(false);
        return 1;
    };
    let Some(unit_type) = unit_type.filter(|_| g.me.test_spawn) else {
        l.push_boolean(false);
        return 1;
    };
    let Some((x, y)) = point_arg(l) else {
        l.push_boolean(false);
        return 1;
    };
    let player = if is_int(l, 4) { int_at(l, 4) } else { g.me.player_id().raw() as i32 };
    if player < 0
        || !s.read(|world, _| {
            if !valid_order_point(world, &g, (x, y)) {
                return false;
            }
            if let Some(view) = input.view(world) {
                return (player as u64) < view.num_players() && unit_type.index() < world.unit_classes().len();
            }
            let Some(seat) = crate::ids::PlayerId::from_index(player as usize) else { return false };
            let Some(owner) = world.player(seat) else { return false };
            let Some(class) = world.class(unit_type) else { return false };
            installed_land_class(world, owner, class)
                && crate::scenario::create::installed_roster(world, seat, owner, 1)
        })
    {
        l.push_boolean(false);
        return 1;
    }
    exec(
        &g,
        s,
        Execution::Borrowed,
        GameMessageKind::HackANewUnit,
        &[V::I(unit_type.raw().into()), V::P(x as f32, y as f32), V::I(player as u8 as i64)],
    );
    l.push_boolean(true);
    1
}

// ---------------------------------------------------------------------------------------------------------------
// The view's safety tests and the searches

/// `ai.can_place(type, x, y)` -> whether the class can be placed there now
pub(super) fn lua_can_place(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let unit_type = class_arg(l, s, 1);
    let Some(unit_type) = unit_type.filter(|_| is_int(l, 2) && is_int(l, 3)) else {
        l.push_boolean(false);
        return 1;
    };
    let (x, y) = (int_at(l, 2), int_at(l, 3));
    let ok = s.command().query(|sim_world| host_ops::can_place(input.owner, me_handle, unit_type, x, y, sim_world));
    l.push_boolean(ok);
    1
}

/// `ai.enemy_near(x, y)` -> whether armed enemy units stand near the tile: the seat's threat memory, or with
/// "sees_all" the classic's influence regions through the fog
pub(super) fn lua_enemy_near(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let near = StateRef::charged_query(l, input.player, COST_CALL + 20 * COST_SCAN, || {
        let g = input.command_seat(l)?;
        (is_int(l, 1) && is_int(l, 2)).then(|| crate::ai::next_game::NearbyEnemy(g, [int_at(l, 1), int_at(l, 2)]))
    })
    .unwrap_or(false);
    l.push_boolean(near);
    1
}

/// `ai.site_blocked(resource)` -> nil when gatherers may go to the resource, else why not
pub(super) fn lua_site_blocked(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    use crate::ai::next_game::{SiteCheck, SiteTarget};
    let Some(kind) = StateRef::charged_query(l, input.player, COST_CALL + 400, || {
        let g = input.command_seat(l)?;
        let id = if is_int(l, 1) { l.to_integer(1) as i32 } else { 0 };
        Some(SiteCheck(g, SiteTarget::Resource(id)))
    }) else {
        return 0;
    };
    if kind <= 0 || kind >= 6 {
        return 0;
    }
    l.push_cstr(BLOCKED[kind as usize]);
    1
}

/// `ai.build_unsafe(x, y)` -> nil when builders may go to the tile, else why not
pub(super) fn lua_build_unsafe(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    use crate::ai::next_game::{SiteCheck, SiteTarget};
    let Some(kind) = StateRef::charged_query(l, input.player, COST_CALL + 400, || {
        let g = input.command_seat(l)?;
        (is_int(l, 1) && is_int(l, 2)).then(|| SiteCheck(g, SiteTarget::Building([int_at(l, 1), int_at(l, 2)])))
    }) else {
        return 0;
    };
    if kind <= 0 || kind >= 6 {
        return 0;
    }
    l.push_cstr(BLOCKED[kind as usize]);
    1
}

/// `ai.place(type, mode, {x =, y =, first =, last =, units = {ids}, site = index})` -> x, y, gap: a building site
/// by one of build()'s rules; nil: none
pub(super) fn lua_place(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let class = class_arg(l, s, 1);
    let mode: &[u8] = if l.type_of(2) == LUA_TSTRING { l.to_cstr(2).map_or(&b""[..], CStr::to_bytes) } else { b"" };
    let mode = PlacementMode::from_name(mode);
    let (mut x, mut y, mut first, mut last, mut site): (i32, i32, i32, i32, i32) = (-1, -1, 0, 6, 0);
    opt_int(l, 3, c"x", &mut x);
    opt_int(l, 3, c"y", &mut y);
    opt_int(l, 3, c"first", &mut first);
    opt_int(l, 3, c"last", &mut last);
    opt_int(l, 3, c"site", &mut site);
    // Keep only plain stack storage across Lua calls, including the budget check.
    let mut ids = [0; MAX_IDS];
    let mut count = 0;
    if l.type_of(3) == LUA_TTABLE {
        l.get_field(3, c"units");
        if l.type_of(-1) == LUA_TTABLE {
            count = units_lua::read_ids(l, l.get_top(), &mut ids).0;
        }
        l.pop(1);
    }
    let units = &ids[..count];
    let first = first.max(0);
    let last = last.min(30);
    let mode = mode.filter(|_| class.is_some());
    let cost = mode.map_or(COST_CALL, |mode| {
        let rings = mode.charged_rings(last);
        COST_CALL + (2 * rings + 1) * (2 * rings + 1) * 6 + count as i64 * 50
    });
    let admitted = crate::ai::lua_host::debit(l, cost);
    let found = {
        let command = s.command();
        command.execute(|world: &mut crate::World| {
            // The script keeps the submitted IDs even if its budget runs out.
            let st = world.ai_units_states_mut().get_mut(s.ctx).expect("live UnitsState");
            st.ids.clear();
            st.ids.extend_from_slice(units);
            st.used = true;
            let (mode, class) = (mode.filter(|_| admitted)?, class?);
            let request =
                crate::cp::placement::SiteRequest { class, mode, at: [x, y], first, last, site: site - 1, units };
            Some(crate::cp::place_game::search_site(world, me_handle.0, request))
        })
    };
    if !admitted {
        crate::ai::lua_host::over_budget(l);
    }
    let Some(found) = found else { return 0 };
    if found.found == 0 {
        return 0;
    }
    l.push_integer(found.x as i64);
    l.push_integer(found.y as i64);
    l.push_integer(found.gap as i64);
    3
}

/// `ai.used()` -> the instructions and charges this call has used so far (ee_ai lua_host.rs)
pub(super) fn lua_used(l: LuaCtx<'_>) -> i32 {
    l.used_binding()
}

// ---------------------------------------------------------------------------------------------------------------
// The continent manager's areas and the walls (the classic's continents, forests, hills, choke points; the wall
// planner's utilities and the path manager's requests).
use crate::ai::units_area::{Feature, Selection};

/// Wall geometry only records the line and its tiles. Publish the result
/// and used flag together before Lua checks the work budget.
fn wall_line(s: StateRef, ends: [[i32; 2]; 2]) -> i64 {
    let tiles = s.command().query(|world| host_ops::wall_line(s.owner, ends, world));
    s.with_mut(|st| {
        st.used = true;
        st.tiles = tiles;
        st.tiles.len() as i64
    })
}

/// Only stack values cross Lua allocations, even for a long wall.
fn push_tiles(l: LuaCtx<'_>, s: StateRef) {
    let mut start = 0;
    let mut batch = [(0, 0); 64];
    loop {
        let (n, more) = s.with(|st| st.copy_tiles(start, &mut batch));
        for &(x, y) in &batch[..n] {
            l.create_table(2, 0);
            l.push_integer(x as i64);
            l.raw_seti(-2, 1);
            l.push_integer(y as i64);
            l.raw_seti(-2, 2);
            start += 1;
            l.raw_seti(-2, start as i64);
        }
        if !more {
            return;
        }
    }
}

/// A published null map during loading is authoritative. Lua options can
/// reenter before a scan, so validate the current map at the point of use.
fn order_map_in(world: &crate::World, input: BindingWorld<'_>, standalone: bool) -> Option<MapHandle> {
    match input.view(world) {
        Some(view) => view.map_handle(),
        None if standalone => crate::units::rec::MapSource::Order.select(world)?.key(),
        None => None,
    }
}

/// `ai.water_sites(x, y, {max = 64})` -> {{x, y}, ...}: the water tiles by the shore for docks, nearest first: the
/// largest water body's shore next to the land mass at (x, y) and the tiles round it, explored ones only
pub(super) fn lua_water_sites(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    l.create_table(0, 0);
    if !is_int(l, 1) || !is_int(l, 2) {
        return 1;
    }
    let standalone = l.standalone();
    if (input.header.is_some() || !standalone) && s.read(|world, _| input.map_in(world)).is_none() {
        return 1;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let mut max: i32 = 64;
    opt_int(l, 3, c"max", &mut max);
    let max = max.clamp(1, 512);
    charge(l, s, COST_CALL);
    let shore = s.scan(|world, st| {
        st.tiles.clear();
        Areas::in_world(world)?.water_shore(x, y, &mut st.tiles)
    });
    let Some(shore) = shore else { return 1 };
    l.charge(shore as i64 * 9 * COST_SCAN);
    let Some(g) = input.command_seat(l) else { return 1 };
    let (player, sees_all) = (g.me.player_id().index(), g.me.sees_all());
    // A bounded copy survives Lua allocation errors without owning heap
    // storage or retaining the world's scratch buffer across Lua calls.
    let mut sites = [(0, 0); 512];
    let count = s.scan(|world, st| {
        let Some(handle) = order_map_in(world, input, standalone) else { return 0 };
        let Some(map) = crate::world::MapView::from_world_handle(world, handle) else { return 0 };
        let Some(areas) = Areas::in_world(world) else { return 0 };
        areas.water_sites(map, [x, y], player, sees_all, st, &mut sites[..max as usize])
    });
    for (i, &(tx, ty)) in sites[..count].iter().enumerate() {
        l.create_table(2, 0);
        l.push_integer(tx as i64);
        l.raw_seti(-2, 1);
        l.push_integer(ty as i64);
        l.raw_seti(-2, 2);
        l.raw_seti(-2, (i + 1) as i64);
    }
    l.charge(count as i64 * COST_FIELD * 3);
    1
}

/// `ai.area(id)` or `ai.area(x, y)` -> {id, category = 1 land / 2 water / 3 cliff / 4 space / 5 map edge, tiles}; nil
/// for none
pub(super) fn lua_area(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let info = if is_int(l, 1) && is_int(l, 2) {
        let (x, y) = (int_at(l, 1), int_at(l, 2));
        let standalone = l.standalone();
        s.read(|world, _| {
            order_map_in(world, input, standalone)?;
            Areas::in_world(world)?.info_at(x, y)
        })
    } else if is_int(l, 1) {
        let id = l.to_integer(1);
        s.read(|world, _| Areas::in_world(world)?.info(id))
    } else {
        None
    };
    let Some(a) = info else { return 0 };
    l.create_table(0, 3);
    set_int(l, c"id", a.id);
    set_int(l, c"category", a.category.map_or(0, |c| c as i32));
    set_int(l, c"tiles", a.tiles);
    1
}

/// The forest, hill and choke point bindings: (x, y, r or nearest, pick, seed) -> x, y, n
fn area_pick(l: LuaCtx<'_>, input: BindingWorld<'_>, kind: Feature) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    if !(1..=5).all(|i| is_int(l, i)) {
        return 0;
    }
    let (x, y, r) = (int_at(l, 1), int_at(l, 2), int_at(l, 3));
    let standalone = l.standalone();
    let (index, seed) = (l.to_integer(4), l.to_integer(5));
    let Some(p) = s.read(|world, _| {
        order_map_in(world, input, standalone)?;
        Areas::in_world(world)?.pick(kind, [x, y], r, Selection { index, seed })
    }) else {
        return 0;
    };
    l.charge(p.total as i64 * COST_SCAN * 4);
    let Some((px, py)) = p.point else { return 0 };
    l.push_integer(i64::from(px));
    l.push_integer(i64::from(py));
    l.push_integer(i64::from(if matches!(kind, Feature::Choke) { p.total } else { p.found }));
    3
}

/// `ai.forest_point(x, y, r, pick, seed)` -> x, y, n: a random point of one of the land's forests near the tile
pub(super) fn lua_forest_point(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    area_pick(l, input, Feature::Forest)
}

/// `ai.hill_point(x, y, r, pick, seed)` -> x, y, n: as ai.forest_point over the land's hills
pub(super) fn lua_hill_point(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    area_pick(l, input, Feature::Hill)
}

/// `ai.choke_point(x, y, nearest, pick, seed)` -> x, y, n: a random point of one of the land's choke points (of the
/// `nearest` nearest when above 0); n all of them
pub(super) fn lua_choke_point(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    area_pick(l, input, Feature::Choke)
}

/// `ai.area_point(id, seed)` -> x, y: a random tile of the area; nil for none or an empty one
pub(super) fn lua_area_point(l: LuaCtx<'_>) -> i32 {
    let me_handle = me_of(l);
    let s = StateRef::charged(l, me_handle, COST_CALL);
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let id = l.to_integer(1);
    if id <= 0 {
        return 0;
    }
    let seed = l.to_integer(2);
    let Some((x, y)) = s.read(|world, _| Areas::in_world(world)?.point(id, seed)) else { return 0 };
    l.push_integer(i64::from(x));
    l.push_integer(i64::from(y));
    2
}

/// `ai.unexplored(x, y, {land = id, sea = false, grid = 8, away = {ax, ay}, skip = {{x, y}, ...}})` -> x, y: the
/// unexplored grid point on the land mass nearest (x, y), scored by its distance less half its distance from away;
/// points within grid of a skip entry left out
pub(super) fn lua_unexplored(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let standalone = l.standalone();
    if (input.header.is_some() || !standalone) && s.read(|world, _| input.map_in(world)).is_none() {
        return 0;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let (mut land, mut grid, mut ax, mut ay): (i32, i32, i32, i32) = (0, 8, x, y);
    opt_int(l, 3, c"land", &mut land);
    opt_int(l, 3, c"grid", &mut grid);
    let sea = opt_bool(l, 3, c"sea", false); // over a water body
    let grid = grid.clamp(4, 32);
    // Read all skip points before borrowing terrain. Lua may longjmp on
    // a malformed option, so this buffer has no destructor.
    let mut skip_points = [[0i32; 2]; 128];
    let mut nskip = 0;
    if l.type_of(3) == LUA_TTABLE {
        l.get_field(3, c"away");
        if l.type_of(-1) == LUA_TTABLE {
            l.raw_geti(-1, 1);
            l.raw_geti(-2, 2);
            if is_int(l, -2) && is_int(l, -1) {
                ax = int_at(l, -2);
                ay = int_at(l, -1);
            }
            l.pop(2);
        }
        l.pop(1);
        l.get_field(3, c"skip");
        if l.type_of(-1) == LUA_TTABLE {
            let n = l.raw_len(-1) as i64;
            let mut i: i64 = 1;
            while i <= n && i <= 128 {
                l.raw_geti(-1, i);
                if l.type_of(-1) == LUA_TTABLE {
                    l.raw_geti(-1, 1);
                    l.raw_geti(-2, 2);
                    if is_int(l, -2) && is_int(l, -1) {
                        let (sx, sy) = (int_at(l, -2), int_at(l, -1));
                        skip_points[nskip] = [sx, sy];
                        nskip += 1;
                    }
                    l.pop(2);
                }
                l.pop(1);
                i += 1;
            }
        }
        l.pop(1);
    }
    let (w, h) = s.scan(|world, st| {
        st.used = true;
        if land == 0 {
            land = Areas::in_world(world).map_or(0, |a| i32::from(a.area_near([x, y], sea)));
        }
        host_ops::map_size(world, true)
    });
    l.charge(COST_CALL + ((w / grid + 1) * (h / grid + 1) * 3) as i64);
    let Some(g) = input.command_seat(l) else { return 0 };
    let me_id = g.me.player_id().index();
    let best = s.read(|world, _| {
        let handle = order_map_in(world, input, standalone)?;
        let map = crate::world::MapView::from_world_handle(world, handle)?;
        let areas = Areas::in_world(world)?;
        let mut best: Option<(i32, i32, i32)> = None;
        let mut gy = grid / 2;
        while gy < h {
            let mut gx = grid / 2;
            while gx < w {
                let fresh = map.tile(gx as i64, gy as i64).is_some_and(|tile| tile.visibility(me_id) == 0);
                let skip = !fresh
                    || i32::from(areas.region([gx, gy], sea)) != land
                    || skip_points[..nskip].iter().any(|p| wrapping_distance_squared([gx, gy], *p) <= grid * grid);
                if !skip {
                    let score = whole_tiles(wrapping_distance_squared([gx, gy], [x, y]))
                        - whole_tiles(wrapping_distance_squared([gx, gy], [ax, ay])) / 2;
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, gx, gy));
                    }
                }
                gx += grid;
            }
            gy += grid;
        }
        best
    });
    let Some((_, bx, by)) = best else { return 0 };
    l.push_integer(bx as i64);
    l.push_integer(by as i64);
    2
}

/// `ai.wall_line(x1, y1, x2, y2)` -> {{x, y}, ...}: the tiles a wall between the two lays (EEGetWallLine), in order
pub(super) fn lua_wall_line(l: LuaCtx<'_>) -> i32 {
    let me_handle = me_of(l);
    let s = StateRef::of(l, me_handle);
    l.create_table(0, 0);
    if !(1..=4).all(|i| is_int(l, i)) {
        return 1;
    }
    let ends = [[int_at(l, 1), int_at(l, 2)], [int_at(l, 3), int_at(l, 4)]];
    let n = wall_line(s, ends);
    l.charge(COST_CALL + n * COST_FIELD * 2);
    push_tiles(l, s);
    1
}

/// `ai.wall_stretches(x1, y1, x2, y2)` -> blocked, {{ax, ay, bx, by, len, level}, ...}: the classic wall planner's
/// look at one wall line (a land building on it or within 2 tiles; the open runs that follow a blocked tile, and
/// whether five level tiles in a row lie on each)
pub(super) fn lua_wall_stretches(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let (s, map) = StateRef::on_order_map(l, input);
    let Some(published) = map.filter(|_| (1..=4).all(|i| is_int(l, i))) else {
        l.push_boolean(true);
        l.create_table(0, 0);
        return 2;
    };
    let ends = [[int_at(l, 1), int_at(l, 2)], [int_at(l, 3), int_at(l, 4)]];
    let n = wall_line(s, ends);
    l.charge(COST_CALL + n * 25 * COST_SCAN);
    let blocked = s.command().query(|sim_world| host_ops::wall_blocked(me_handle, s, published, sim_world));
    l.push_boolean(blocked);
    l.create_table(0, 0);
    if blocked {
        return 2;
    }
    // the stretches between the blocks: (first, last) indexes into the line, in `sites`
    let sites_len = s.scan(|world, st| {
        st.sites.clear();
        let map = crate::world::MapView::from_world_handle(world, published);
        let areas = Areas::in_world(world);
        let mut seen_block = false;
        let mut run_start = None;
        for (j, &(x, y)) in st.tiles.iter().enumerate() {
            let blocked = map.as_ref().and_then(|m| m.tile(i64::from(x), i64::from(y))).is_none()
                || areas.as_ref().is_none_or(|a| a.blocks_wall(x, y));
            if blocked {
                if let Some(start) = run_start.take() {
                    st.sites.push((start, j as i32 - 1, 0));
                }
                seen_block = true;
            } else if seen_block && run_start.is_none() {
                run_start = Some(j as i32);
            }
        }
        st.sites.len()
    });
    for k in 0..sites_len {
        let (pa, pb, len, level) = s.scan(|world, st| {
            let (a, b, _) = st.sites[k];
            let run = &st.tiles[a as usize..=b as usize];
            let level = run.windows(5).any(|five| {
                let tiles: [[_; 2]; 5] = std::array::from_fn(|i| [five[i].0, five[i].1]);
                crate::units::ucn_noted::tiles_level_in(world, &tiles)
            });
            (run[0], run[run.len() - 1], b - a + 1, level)
        });
        l.create_table(0, 6);
        set_int(l, c"ax", pa.0);
        set_int(l, c"ay", pa.1);
        set_int(l, c"bx", pb.0);
        set_int(l, c"by", pb.1);
        set_int(l, c"len", len);
        set_bool(l, c"level", level);
        l.raw_seti(-2, k as i64 + 1);
    }
    2
}

/// `ai.wall_path(unit, x1, y1, x2, y2)` -> {{x, y}, ...}: the tile path an own unit would take inside the box of
/// the two tiles (the classic wall planner's FindPath with the wall pather)
pub(super) fn lua_wall_path(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    l.create_table(0, 0);
    if !(2..=5).all(|i| is_int(l, i)) {
        return 1;
    }
    let Some(g) = input.command_seat(l) else { return 1 };
    if !is_int(l, 1) {
        return 1;
    }
    let id = int_at(l, 1);
    let standalone = l.standalone();
    let Some((unit, map)) = s.read(|world, state| {
        let map = order_map_in(world, input, standalone)?;
        let unit = g.own_in(world, state, id)?;
        if input.header.is_none()
            && (world.path_manager.is_none() || world.unit_store.object_of(unit.id()) != Some(unit.key()))
        {
            return None;
        }
        Some((unit.key(), map))
    }) else {
        return 1;
    };
    let ends = [[int_at(l, 2), int_at(l, 3)], [int_at(l, 4), int_at(l, 5)]];
    let n = wall_path_tiles(s, unit, map, ends);
    let area = ((ends[1][0] - ends[0][0]).abs() + 1) * ((ends[1][1] - ends[0][1]).abs() + 1);
    l.charge(COST_CALL + area as i64 * COST_SCAN + n * COST_FIELD * 2);
    push_tiles(l, s);
    1
}

/// `ai.wall_route(enemy, x1, y1, x2, y2)` -> handle: the classic wall planner's way from the enemy's centre to the
/// own town (the path manager's request on its coarse graph); one request a player at a time
pub(super) fn lua_wall_route(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let prepared = StateRef::charged_query(l, input.player, COST_COMMAND, || {
        if !(1..=5).all(|i| is_int(l, i)) {
            return None;
        }
        let enemy = int_at(l, 1);
        input.command_seat(l)?;
        let enemy = PlayerId::from_index(usize::try_from(enemy).ok()?)?;
        (enemy != PlayerId::GAIA).then_some(PrepareRoute { input, enemy })
    });
    let Some((ctx, enemy, flags)) = prepared.flatten() else {
        l.push_nil();
        return 1;
    };
    // Coordinates follow admission, after the old routes have been released.
    let s = StateRef { ctx, owner: l.owner(), token: l.token() };
    let (from, to) = ([int_at(l, 2), int_at(l, 3)], [int_at(l, 4), int_at(l, 5)]);
    let handle = route_request(s, enemy, flags, from, to);
    if handle == 0 {
        l.push_nil();
        return 1;
    }
    l.push_integer(handle);
    1
}

/// `ai.wall_route_result(handle)` -> nil while it runs, the tiles {{x, y}, ...} when done (empty: no way), false for
/// a handle it does not hold (already read, superseded, or from an older save)
pub(super) fn lua_wall_route_result(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let state = if is_int(l, 1) {
        let h = int_at(l, 1) as i64;
        route_state(s, h)
    } else {
        -2
    };
    if state == -2 {
        l.push_boolean(false);
        return 1;
    }
    if state == -1 {
        l.push_nil();
        return 1;
    }
    l.charge(state * COST_FIELD * 2);
    l.create_table(state as c_int, 0);
    let h = int_at(l, 1) as i64;
    route_take(s, h);
    push_tiles(l, s);
    1
}

/// `ai.wall_path`'s search: the own unit's FindPath inside the box of the two tiles (kind 1, 0x32 revs, the wall
/// pather; its PMRQ record) into `s.tiles` -> its length.
#[cfg(not(test))]
fn wall_path_tiles(s: StateRef, unit: UnitHandle, map: MapHandle, ends: [[i32; 2]; 2]) -> i64 {
    use crate::astar::modifier_obj::TilePlan;
    let (from, to) = ((ends[0][0], ends[0][1]), (ends[1][0], ends[1][1]));
    // `EEAIAStarBounds::Set(from)` then `Extend(to)`
    let window = crate::astar::pm_entry::EePathWindow {
        top: from.1.min(to.1),
        left: from.0.min(to.0),
        bottom: from.1.max(to.1),
        right: from.0.max(to.0),
    };
    let path = s.command().execute(|sim_world| {
        crate::astar::pm_entry::find_path(
            s.command().state().owner,
            Some(unit),
            Some(map),
            from,
            to,
            window,
            MachineType::LAND,
            0x32,
            Some(TilePlan::wall_pather()),
            sim_world,
        )
    });
    s.with_mut(|st| {
        st.used = true;
        let v = &mut st.tiles;
        v.clear();
        v.extend(path.iter().map(|p| (p.x, p.y)));
        v.len() as i64
    })
}

#[cfg(test)]
fn wall_path_tiles(s: StateRef, _unit: UnitHandle, _map: MapHandle, _ends: [[i32; 2]; 2]) -> i64 {
    s.with_mut(|st| {
        st.used = true;
        st.tiles.clear();
    });
    0
}

/// Only an admitted route may discard the previous request. Derive the
/// citizen's terrain mask after releasing it, before pathfinding reenters.
struct PrepareRoute<'t> {
    input: BindingWorld<'t>,
    enemy: PlayerId,
}
impl PlayerMutation for PrepareRoute<'_> {
    type Output = Option<(UnitsStateId, PlayerId, crate::astar::request::EePathAsgFlags)>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        if let Some(view) = self.input.view(world) {
            view.map_handle()?;
        } else {
            world.path_manager.as_ref()?;
            crate::units::rec::MapSource::Order.select(world)?;
        }
        self.input.slot_in(world, self.enemy.index())?;
        let citizen = world.unit_classes().handle_at(known::unit::CITIZEN.index())?;
        let key = self.input.player.units_key(world).expect("admitted route binding");
        key.clear_routes(world);
        Some((
            key,
            self.enemy,
            crate::astar::request::EePathAsgFlags {
                player: 0,
                flags: crate::units::gather_spot::class_terrain_flags_in(world, Some(citizen), None),
            },
        ))
    }
}

/// Submit the wall planner request, returning zero when rejected.
fn route_request(
    s: StateRef,
    enemy: PlayerId,
    flags: crate::astar::request::EePathAsgFlags,
    from: [i32; 2],
    to: [i32; 2],
) -> i64 {
    use crate::astar::kinds::MachineType;
    use crate::astar::modifier_obj::GraphPlanner;
    use crate::astar::pm;
    let route = pm::PathCall::RequestPath {
        player: enemy.into(),
        from: from.into(),
        to: to.into(),
        flags,
        kind: MachineType::WATER,
        revs: -1,
        modifier: Some(GraphPlanner::wall(enemy, PlayerId::GAIA)),
        unlimited: true,
    };
    let r = s.command().execute(|sim_world| pm::call(s.command().state().owner, route, sim_world).request());
    let Some(r) = r else { return 0 };
    s.with_mut(|st| {
        st.next_route = st.next_route.checked_add(1).unwrap_or(1);
        let handle = i64::from(st.next_route);
        st.routes.insert(handle, r);
        handle
    })
}

/// The route `handle`: -2 not held, -1 running, else its path's length.
fn route_state(s: StateRef, handle: i64) -> i64 {
    s.read(|world, st| st.route_length(world, handle))
}

/// The route `handle`'s path into `s.tiles`; then the route is dropped.
fn route_take(s: StateRef, handle: i64) {
    s.command().submit(TakeRoute(s.ctx, handle));
}
