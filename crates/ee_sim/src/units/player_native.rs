//! Player record and world operations. The body adapter handles game-owned
//! services separately so no simulation borrow crosses a game callback.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::ffi::c_void;

/// Town `t`'s three addresses as ee_cp's town bodies take them (EETown.h: the object, its `EEAIArea`, its record).
fn town_parts(t: u64) -> (*mut c_void, *mut c_void, *mut crate::cp::town::EeTownFields) {
    let area = ptr(t);
    (ptr(t), area, town(t))
}

/// `EEPlayer::RestartTowns` of player `p`: every town's `UpdateNearWater`, the last first.
///
/// # Safety
/// `p` is a live player.
pub fn restart_towns(p: u64) {
    use crate::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_TOWNS};
    let n = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::Len) as usize;
    for i in (0..n).rev() {
        let t = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::At(i));
        if t != 0 {
            let (town, area, f) = town_parts(t);
            crate::cp::town_game::update_near_water(town, area, f);
        }
    }
}

/// A handle as a typed pointer member's value.
pub(super) fn ptr<T>(v: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(v as usize)
}

use crate::units::player::{with_player, with_player_mut};

/// Town `t`'s record (an `EETown*`).
fn town(t: u64) -> *mut crate::cp::town::EeTownFields {
    crate::astar::objects::town_fields_ptr(t)
}

pub(super) fn refresh_town(town: u64) {
    let (t, area, f) = town_parts(town);
    crate::cp::town_game::ee_cp_town_refresh_patrol_group(t, area, f);
}

use crate::cp::town_world::game::ee_cp_town_is_town_unit as g_cp_town_is_town_unit;

/// Unit `u`'s `mComplexUnit` (an `EEUnit*`'s).
fn complex_of(u: u64) -> u64 {
    crate::units::rec::complex_handle(u)
}

/// Unit `u`'s owner (`mPlayer`).
fn owner_of(u: u64) -> u64 {
    crate::units::rec::unit_player_handle(u)
}

pub(super) fn edit_unit<R: Default>(unit: u64, f: impl FnOnce(&mut crate::world::unit::Unit) -> R) -> R {
    crate::units::rec::with_unit_mut(unit, f).unwrap_or_default()
}

/// Player operations which must resolve a linked record before writing it.
pub(super) enum PlayerEdit {
    TerrainVisibility { player: u64 },
    ShareBonus { remove: bool },
    Kill { player: u64, unit: u64, force: bool },
    Healed { player: u64, index: Option<usize> },
    Sight { unit: u64, value: Option<f32> },
}

impl PlayerEdit {
    pub(super) fn apply(self) -> Option<i64> {
        crate::world::game_hooks::with_world_mut(|world| self.apply_in(world))
    }

    fn apply_in(self, world: &mut crate::World) -> Option<i64> {
        match self {
            Self::TerrainVisibility { player } => {
                // Use the published RTS map, which can be behind an editor test map.
                let handle = crate::world::WorldView::from_world(world)?.map()?.handle();
                let index = world.player_by_handle(player)?.raw_id() as usize;
                let map = world.map_by_handle_mut(handle)?;
                crate::units::player_body::copy_visibility(map, index);
            }
            Self::ShareBonus { remove } => {
                let view = crate::world::WorldView::from_world(world)?;
                let players = view.num_players() as usize;
                if players == 0 {
                    return Some(0);
                }
                let limit = view.player_population_limit() as i32;
                let bonus = ee_data::tables::ee_data_world_entry(
                    ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32,
                );
                crate::units::player_units::apply_share_bonus(
                    world,
                    players,
                    remove,
                    bonus.mFloatValue,
                    bonus.mFloatValue2,
                    limit,
                );
            }
            Self::Kill { player, unit, force } => {
                return crate::units::player_units::queue_kill_in(world, player, unit, force)
            }
            Self::Healed { player, index } => {
                let set = index.map_or(0, |i| crate::app::unit_sets::set_handle_in(world, i));
                world.player_by_handle_mut(player)?.objects.mHealedUnitSet =
                    crate::units::player_objects::UnitSetHandle::from_raw(set as usize);
            }
            Self::Sight { unit, value } => {
                let units = world.units_mut();
                let Some(src) = units.get_by_handle(unit) else { return value.map(|_| 0) };
                let cx = src.unit.mComplexUnit;
                if let Some(u) = cx.and_then(|id| units.get_mut(id)) {
                    u.complex.mSight = value.unwrap_or(0.0);
                }
            }
        }
        Some(0)
    }
}

/// Arena-only player questions. No production call, payment, or tech-tree walk may run
/// while these player and unit references are live.
enum Reply {
    TechnologyCost(crate::tech::pricing::PreparedCost),
    Answer(i64),
}

enum PlayerRead {
    TechnologyCost,
    LogLost,
    Contains,
    TownPatrol,
    First,
    Next,
    TileX,
    TileY,
    Resource,
    LandBuilding,
    Holder,
    Complex,
}

impl PlayerRead {
    fn read(self, world: &crate::World, p: u64, io: &mut crate::units::player::EeUnitsPlayerIo) -> Option<Reply> {
        let a = io.i[0] as u64;
        let unit = || crate::world::UnitView::from_world_handle(world, a);
        Some(Reply::Answer(match self {
            Self::TechnologyCost => {
                let node = crate::tech::tree_objects::from_handle(io.i[0]).expect("a live tech node");
                return Some(Reply::TechnologyCost(crate::tech::pricing::PreparedCost::in_world(
                    world,
                    node,
                    io.i[2] as i32,
                )));
            }
            Self::LogLost => {
                world.shared.log.unit_lost(world, p, a);
                0
            }
            Self::Contains => i64::from(crate::app::unit_sets::contains_in(world, a as u32 as usize, io.i[1] as u32)),
            Self::TownPatrol => {
                world.towns().get(a)?.town.mPatrolGroup.map_or(0, crate::ids::PatrolGroupId::to_raw) as i64
            }
            Self::First => crate::units::player_units::next_unit_in(world, if a != 0 { a } else { p }, 0)?,
            Self::Next => unit()?.next_in(world).map_or(0, |next| next.handle() as i64),
            Self::TileX => unit()?.tile_xy().0,
            Self::TileY => unit()?.tile_xy().1,
            Self::Resource => unit()?.resource_amount(),
            Self::LandBuilding => i64::from(unit()?.class_in(world)?.land_building()),
            Self::Holder => world.units().handle_of_opt(unit()?.holder_id()) as i64,
            Self::Complex => unit()?.complex_unit_handle_in(world) as i64,
        }))
    }
}

/// The answer of player host operation `op` (`EEPlayerHost`'s) of player `p` that is a call of another of the
/// player's Rust bodies, or a read of a unit or a unit class (None: the C++ does it).
#[cfg_attr(test, allow(unused_variables))]
pub fn player(
    op: i32,
    p: u64,
    io: &mut crate::units::player::EeUnitsPlayerIo,
    host: (&'static dyn crate::units::player::PlayerServices, usize),
) -> Option<i64> {
    use crate::units::player_diplomacy::EE_UNITS_PLAYER_RESET_WONDER_TIMERS;
    use crate::units::player_split::*;
    use crate::units::player_split_more::*;
    use crate::units::player_units::{EE_UNITS_PLAYER_CLEAR_FOOTPRINT, EE_UNITS_PLAYER_NEXT_COMPLEX};
    use crate::world::{WorldRead, WorldView};
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    let query = match op {
        crate::units::player::EE_UNITS_PLAYER_NODE_COST => Some(PlayerRead::TechnologyCost),
        crate::units::player_units::EE_UNITS_PLAYER_LOG_LOST => Some(PlayerRead::LogLost),
        crate::units::player_units::EE_UNITS_PLAYER_SET_CONTAINS => Some(PlayerRead::Contains),
        EE_UNITS_PLAYER_X_TOWN_PATROL_OF => Some(PlayerRead::TownPatrol),
        EE_UNITS_PLAYER_X_FIRST_UNIT => Some(PlayerRead::First),
        EE_UNITS_PLAYER_X_NEXT_UNIT => Some(PlayerRead::Next),
        EE_UNITS_PLAYER_X_TILE_X => Some(PlayerRead::TileX),
        EE_UNITS_PLAYER_X_TILE_Y => Some(PlayerRead::TileY),
        EE_UNITS_PLAYER_X_RESOURCE => Some(PlayerRead::Resource),
        EE_UNITS_PLAYER_X_LAND_BUILDING => Some(PlayerRead::LandBuilding),
        crate::units::player_areas::EE_UNITS_PLAYER_HOLDER => Some(PlayerRead::Holder),
        EE_UNITS_PLAYER_X_COMPLEX => Some(PlayerRead::Complex),
        _ => None,
    };
    if let Some(query) = query {
        let reply = crate::world::game_hooks::with_world(|world| query.read(world, p, io))?;
        return Some(match reply {
            Reply::TechnologyCost(cost) => i64::from(cost.resource(io.i[1] as i32, 1.0)),
            Reply::Answer(value) => value,
        });
    }
    let a0 = io.i[0];
    let pv = p as *mut c_void;
    // SAFETY (every block below): the caller's contract; the C++ host read `a[0]` as the same unit, class or player
    unsafe {
        {
            use crate::units::player::{EE_UNITS_PLAYER_ADD, EE_UNITS_PLAYER_METALLURGY};
            use crate::units::player_units as pu;
            use crate::units::unit_calls as vc;
            let a = io.i;
            let (u0, a1) = (a[0] as u64, a[1]);
            let uv = ptr(u0);
            let unit_call =
                |what: i32, unit: u64, x: i64, y: i64| vc::game::ee_units_unit_call(what, ptr(unit), x, y, 0, 0);
            match op {
                EE_UNITS_PLAYER_METALLURGY | pu::EE_UNITS_PLAYER_CIV_POWER => {
                    let id = if op == EE_UNITS_PLAYER_METALLURGY {
                        crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as i32
                    } else {
                        u0 as i32
                    };
                    return Some(i64::from(crate::units::player_civ::has_power(p as usize, id)));
                }
                EE_UNITS_PLAYER_ADD => {
                    crate::units::player_kind::ee_units_player_add_resource(pv, u0 as i32, a1 as i32);
                    return Some(0);
                }
                pu::EE_UNITS_PLAYER_RTS_ADD_UNIT => {
                    crate::units::player_roster::add_unit(p, u0, a1 != 0);
                    return Some(0);
                }
                pu::EE_UNITS_PLAYER_ACTIVATE => {
                    crate::app::active_ffi::queue_unit(u0, true);
                    return Some(0);
                }
                pu::EE_UNITS_PLAYER_UNIT_PLACED => {
                    crate::units::player_kind::unit_placed(p, u0);
                    return Some(0);
                }
                pu::EE_UNITS_PLAYER_OWNER_ADD_WONDER => {
                    let refs = crate::units::player::refs_of(owner_of(u0))?;
                    crate::units::player_units::ee_units_player_units(&refs, 7, uv, false, false);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SHARER_ADD | EE_UNITS_PLAYER_X_SHARER_REMOVE => {
                    let other = if u0 != 0 { u0 } else { p };
                    let refs = crate::units::player::refs_of(other)?;
                    let what = if op == EE_UNITS_PLAYER_X_SHARER_ADD { 1 } else { 2 };
                    crate::units::player_diplomacy::ee_units_player_diplomacy(&refs, what, pv, 0, false);
                    return Some(0);
                }
                pu::EE_UNITS_PLAYER_SWAP_KIND => return Some(crate::app::active::swap_kind(u0)),
                crate::units::player_areas::EE_UNITS_PLAYER_RANDOM => {
                    return Some(crate::units::uc_view::physics_random_range(u0 as i32, a1 as i32) as i64)
                }
                pu::EE_UNITS_PLAYER_GENERATE => {
                    io.f[0] = crate::units::uc_view::physics_generate();
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_EVENTS_SHOW | EE_UNITS_PLAYER_X_EVENTS_HIDE => {
                    use crate::units::player_events::{
                        player_call, EE_UNITS_EVENTS_HIDE_ALL, EE_UNITS_EVENTS_SHOW_ALL,
                    };
                    let other = if u0 != 0 { u0 } else { p };
                    let what = if op == EE_UNITS_PLAYER_X_EVENTS_SHOW {
                        EE_UNITS_EVENTS_SHOW_ALL
                    } else {
                        EE_UNITS_EVENTS_HIDE_ALL
                    };
                    player_call(other, other, what, 0.0)?;
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_COMPLEX_SIGHT_ON => {
                    unit_call(vc::EE_UNITS_VC_SIGHT_ON_HERE, complex_of(u0), 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_COMPLEX_SIGHT_OFF => {
                    unit_call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, complex_of(u0), 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SIGHT_ON => {
                    unit_call(vc::EE_UNITS_VC_SIGHT_ON_HERE, u0, 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SIGHT_OFF => {
                    unit_call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, u0, 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SET_FLIGHT_TIME => {
                    edit_unit(u0, |u| u.complex.mFlightTime = a1 as i32);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SET_POWER => {
                    edit_unit(u0, |u| u.complex.mPower = a1 as i32);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_SET_HIT_POINTS => {
                    crate::units::eu_body::game::set_hit_points(u0, a1 as i32 as i64);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_FOREST_REMOVE => {
                    crate::astar::cm_queries::remove_forest_tile(&mut *crate::astar::world_view::cm_ptr(), u0);
                    return Some(0);
                }
                crate::units::player_areas::EE_UNITS_PLAYER_TOWN_UNIT => {
                    return Some(i64::from(g_cp_town_is_town_unit(u0)))
                }
                EE_UNITS_PLAYER_X_PULSE_SIGHT => {
                    let id = crate::units::rec::with_unit(u0, |u| u.rts.mUnitID as i32 as i64 as u64).unwrap_or(0);
                    crate::units::player_body::pulse_sight(
                        &mut crate::units::group_host::GameGroups,
                        p,
                        true,
                        io.f[0],
                        id as i32,
                    );
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_POINT_UNPATROL => {
                    let what = crate::units::cu_world::EE_UNITS_CU_DO_SET_PATROL_GROUP;
                    crate::units::cu_body::game::ee_units_cu_body(what, uv, 0, 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_POINT_KILL => {
                    unit_call(vc::EE_UNITS_VC_KILL, u0, 1, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_POINT_KILL_UNIT => {
                    crate::units::player_units::kill_unit(owner_of(u0), u0, false);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_FIND_AREA_TILE => {
                    let t = unit_call(vc::EE_UNITS_VC_FIND_AREA_TILE, u0, 1, 1) as u64;
                    return Some(t.rotate_left(32) as i64);
                }
                #[cfg(not(test))]
                crate::units::player::EE_UNITS_PLAYER_STATS_LOWER
                | EE_UNITS_PLAYER_X_STATS_LOWER
                | pu::EE_UNITS_PLAYER_STATS_RESET => {
                    let what = if op == pu::EE_UNITS_PLAYER_STATS_RESET { 1 } else { 2 };
                    crate::units::player_stats::player_record(p, what, u0 as i64, a1);
                    return Some(0);
                }
                EE_UNITS_PLAYER_X_LAST_FLOOR_X | EE_UNITS_PLAYER_X_LAST_FLOOR_Y => {
                    let at = crate::units::rec::with_unit(u0, |u| u.complex.mLastMapPosition).unwrap_or_default();
                    let v = if op == EE_UNITS_PLAYER_X_LAST_FLOOR_X { at.x } else { at.y };
                    return Some(ee_base::math::um::floor(v) as i32 as i64);
                }
                _ => {}
            }
        }
        match op {
            EE_UNITS_PLAYER_NEXT_COMPLEX => {
                return Some(crate::units::player_body::next_complex_unit(
                    &mut crate::units::group_host::GameGroups,
                    p,
                    a0 as u64,
                ) as i64)
            }
            // `gResource->GetString(a[0], *(UWideString*)a[1])` (player/tech round 12: was EEPlayer.cpp's case)
            EE_UNITS_PLAYER_X_STRING => {
                if let Some(text) = ee_base::util::strings::resource_string_for_get(a0 as u16) {
                    let s = &mut *(io.i[1] as usize as *mut ee_base::ustring::EeUWideStringObj);
                    s.assign_bytes(&text[..text.len() - 1]);
                } else {
                    ee_base::error::ee_error_record_native(1814);
                }
                return Some(0);
            }
            EE_UNITS_PLAYER_X_CAMOUFLAGE_ON | EE_UNITS_PLAYER_X_CAMOUFLAGE_OFF => {
                let on = i64::from(op == EE_UNITS_PLAYER_X_CAMOUFLAGE_ON);
                crate::units::player_body::camouflage(&mut crate::units::group_host::GameGroups, p, on != 0);
                return Some(0);
            }
            EE_UNITS_PLAYER_RESET_WONDER_TIMERS => {
                let other = if a0 != 0 { a0 as u64 } else { p };
                crate::units::player_rest::reset_wonder_timers(&mut crate::units::player_rest::game::Game, p, other);
                return Some(0);
            }
            crate::units::player_diplomacy::EE_UNITS_PLAYER_UNVIEW => {
                crate::units::group_host::selection_call(p, 0, (0, 0), &[], (true, false));
                return Some(0);
            }
            crate::units::player_diplomacy::EE_UNITS_PLAYER_STORE_TABLE => {
                crate::units::us_fill::game::ee_units_store_player_table(p);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_CLOAKED_CLEAR => {
                edit_unit(a0 as u64, |u| u.complex.mCloaked = 0);
                return Some(0);
            }
            crate::units::player_units::EE_UNITS_PLAYER_NODE_IS_AVAILABLE => {
                return Some(i64::from(crate::units::rec::update_node(a0 as u64, |n| n.mIsAvailable)))
            }
            EE_UNITS_PLAYER_X_NODE_ALLOW => {
                crate::units::rec::update_node(a0 as u64, |n| n.mIsAllowed = io.i[1] != 0);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_RESOURCE_CLEAR => {
                edit_unit(a0 as u64, |u| u.unit.mResourceAmount = 0);
                return Some(0);
            }
            // was EEPlayer::SuggestRecomputeAllAreaEffects
            crate::units::player_units::EE_UNITS_PLAYER_RECOMPUTE_AREAS => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_RECOMPUTE_AREA_EFFECTS,
                    p,
                    0,
                    0,
                    0,
                    0,
                );
                return Some(0);
            }
            EE_UNITS_PLAYER_CLEAR_FOOTPRINT => {
                crate::units::player_rest::clear_footprint(&mut crate::units::player_rest::game::Game, a0 as u64);
                return Some(0);
            }
            // the virtuals EEComputerPlayer overrides, dispatched here on the player's `mComputerPlayer`
            // (ee/EEComputerPlayer.h): ScaleCost, TakeResource; GetExtraPopulation is 1 and WonderStarted empty for
            // every player
            // EEPlayer's virtuals that EEComputerPlayer overrides, dispatched on `mComputerPlayer` (player_econ.rs)
            #[cfg(not(test))]
            crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT
            | crate::units::player::EE_UNITS_PLAYER_HERO_COUNT
            | crate::units::player::EE_UNITS_PLAYER_CAN_AFFORD => {
                let refs = crate::units::player::EeUnitsPlayerRefs {
                    player: pv,
                    host: host.0,
                    stats: std::ptr::with_exposed_provenance(host.1),
                };
                let (object, a, b) = match op {
                    crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT => (0, 0, 0),
                    crate::units::player::EE_UNITS_PLAYER_HERO_COUNT => {
                        (0, i64::from(a0 != 0), i64::from(io.i[1] != 0))
                    }
                    _ => (a0, io.i[1] as i32 as i64, io.i[2] as i32 as i64),
                };
                return Some(crate::units::player_econ::ee_units_player_virtual(
                    &refs,
                    op,
                    object as usize as *mut c_void,
                    a,
                    b,
                    false,
                ));
            }
            crate::units::player::EE_UNITS_PLAYER_SCALE_COST => {
                return Some(
                    crate::units::host_fwd::with_player(p as u64, |pl| {
                        pl.computer.as_deref().map_or(a0, |cp| cp.fields.scale_cost(a0 as i32) as i64)
                    })
                    .unwrap_or(a0),
                );
            }
            crate::units::player::EE_UNITS_PLAYER_TAKE => {
                let computer =
                    with_player_mut(p, |pl| crate::units::player_objects::take_resource(pl, a0, io.i[1] as i32))?;
                if computer {
                    crate::cp::player_game::ee_cp_pl_take_resource(p, a0 as i32, io.i[1] as i32);
                }
                return Some(0);
            }
            crate::units::player::EE_UNITS_PLAYER_EXTRA_POPULATION => return Some(1),
            EE_UNITS_PLAYER_X_WONDER_STARTED => return Some(0),
            // the dead unit's statistic (player_rest.rs)
            #[cfg(not(test))]
            crate::units::player_units::EE_UNITS_PLAYER_DEAD_STATISTIC => {
                return Some(crate::units::player_rest::game::ee_units_dead_unit_statistic(a0 as u64) as i64)
            }
            // Set the healed unit types using the same world as the player.
            crate::units::player_units::EE_UNITS_PLAYER_HEALED_SET => {
                let index = (io.i[1] != 0).then_some(a0 as u32 as usize);
                return PlayerEdit::Healed { player: p, index }.apply();
            }
            // the unit added to or removed from its town or herd (player_areas.rs)
            #[cfg(not(test))]
            crate::units::player_units::EE_UNITS_PLAYER_ADD_TO_TOWN
            | crate::units::player_units::EE_UNITS_PLAYER_ADD_TO_HERD
            | crate::units::player_units::EE_UNITS_PLAYER_REMOVE_FROM_TOWN
            | crate::units::player_units::EE_UNITS_PLAYER_REMOVE_FROM_HERD => {
                use crate::units::player_units as pu;
                let refs = crate::units::player::EeUnitsPlayerRefs {
                    player: pv,
                    host: host.0,
                    stats: std::ptr::with_exposed_provenance(host.1),
                };
                let what = match op {
                    pu::EE_UNITS_PLAYER_ADD_TO_TOWN => 0,
                    pu::EE_UNITS_PLAYER_ADD_TO_HERD => 1,
                    pu::EE_UNITS_PLAYER_REMOVE_FROM_TOWN => 2,
                    _ => 3,
                };
                let r = crate::units::player_areas::run_areas(&refs, what, a0);
                return Some(if what < 2 { i64::from(r) } else { 0 });
            }
            // the towns' and herds' bodies (ee_cp town_game.rs, herd_game.rs; EETown.h, EEHerd.h): a[0] 0 a town, 1 a
            // herd (the list), the area, the unit
            crate::units::player_areas::EE_UNITS_PLAYER_AREA_CAN_TAKE
            | crate::units::player_areas::EE_UNITS_PLAYER_AREA_ADD => {
                let (area, unit) = (io.i[1] as u64, io.i[2] as u64);
                let add = op == crate::units::player_areas::EE_UNITS_PLAYER_AREA_ADD;
                return Some(i64::from(match (a0 == 0, add) {
                    (true, false) => {
                        let (t, ar, f) = town_parts(area);
                        crate::cp::town_game::can_take(t, ar, f, unit)
                    }
                    (true, true) => {
                        let (t, ar, f) = town_parts(area);
                        crate::cp::town_game::add_unit(t, ar, f, unit)
                    }
                    (false, false) => crate::cp::herd_game::can_take(area, unit, true),
                    (false, true) => crate::cp::herd_game::add_unit(area, unit),
                }));
            }
            crate::units::player_areas::EE_UNITS_PLAYER_HERD_HAS => {
                return Some(i64::from(crate::cp::herd_game::has_unit(a0 as u64, io.i[1] as u64)));
            }
            EE_UNITS_PLAYER_X_TOWN_SERIAL
            | EE_UNITS_PLAYER_X_TOWN_ADD_AREA
            | EE_UNITS_PLAYER_X_TOWN_REMOVE_AREA
            | EE_UNITS_PLAYER_X_HERD_SERIAL
            | EE_UNITS_PLAYER_X_HERD_ADD_AREA
            | EE_UNITS_PLAYER_X_HERD_REMOVE_AREA => {
                let r = crate::astar::world_view::cm_ptr();
                match op {
                    EE_UNITS_PLAYER_X_TOWN_SERIAL | EE_UNITS_PLAYER_X_HERD_SERIAL => {
                        (*r).last_serial += 1;
                        (*ptr::<crate::astar::area::EeAStarAreaRecord>(a0 as u64)).serial = (*r).last_serial;
                    }
                    EE_UNITS_PLAYER_X_TOWN_ADD_AREA | EE_UNITS_PLAYER_X_HERD_ADD_AREA => {
                        (*r).add_object_area(a0 as u64);
                    }
                    _ => {
                        (*r).remove_object_area(a0 as u64);
                    }
                }
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_REMOVE_UNIT => {
                let (t, ar, f) = town_parts(a0 as u64);
                crate::cp::town_game::remove_unit(t, ar, f, io.i[1] as u64);
                return Some(0);
            }
            // A new herd or town uses the next ID in its own sequence.
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_HERD_NEW
            | crate::units::player_split_more::EE_UNITS_PLAYER_X_TOWN_NEW => {
                let animal = if op == EE_UNITS_PLAYER_X_HERD_NEW {
                    Some(crate::units::rec::with_unit_class(a0 as u64, |_, class| class.fields.mAnimalID)?)
                } else {
                    None
                };
                // Constructors can re-enter the world. Reserve only the ID here.
                enum Area {
                    Herd { animal: i32, id: u16 },
                    Town(i32),
                }
                let area = crate::units::rec::with_world_fields_mut(|w| {
                    if let Some(animal) = animal {
                        w.mHerdIDCounter = w.mHerdIDCounter.wrapping_add(1);
                        Area::Herd { animal, id: w.mHerdIDCounter }
                    } else {
                        w.mTownIDCounter = w.mTownIDCounter.wrapping_add(1);
                        Area::Town(w.mTownIDCounter)
                    }
                })?;
                return Some(match area {
                    Area::Herd { animal, id } => crate::cp::herd_game::new_herd(p, animal, id) as i64,
                    Area::Town(id) => crate::cp::town_game::new_town(p, id) as i64,
                });
            }
            // unit a[0]'s goal if it is a patrol (EEPatrolGoalCast), goal a[0]'s patrol group, and its set to group a[1]
            // (the goals are Rust objects: goal_obj.rs)
            crate::units::player_split_more::EE_UNITS_PLAYER_X_PATROL_GOAL => {
                let goal = crate::units::rec::with_unit(a0 as u64, |u| {
                    u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw) as usize
                })
                .unwrap_or(0);
                let patrol = goal != 0 && crate::units::goal_obj::goal_kind_at(goal) == 9; // kGoalPatrol
                return Some(if patrol { goal as i64 } else { 0 });
            }
            crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_PATROL_GROUP
            | crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_SET_PATROL => {
                use crate::units::rust_goal::{EE_UNITS_GOAL_PATROL_GROUP, EE_UNITS_GOAL_PATROL_SET_GROUP};
                let set = op == crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_SET_PATROL;
                let what = if set { EE_UNITS_GOAL_PATROL_SET_GROUP } else { EE_UNITS_GOAL_PATROL_GROUP };
                let r = crate::units::goal_obj::invoke(a0 as u64, what, (io.i[1] as u64, 0));
                return Some(if set { 0 } else { r });
            }
            // Delete a town or test its area (the hull, then its tiles).
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_TOWN_DELETE => {
                crate::cp::town_game::delete_town(a0 as u64);
                return Some(0);
            }
            crate::units::player_areas::EE_UNITS_PLAYER_TOWN_CONTAINS => {
                let (x, y) = (io.i[1] as i32, io.i[2] as i32);
                return Some(i64::from(crate::astar::cm_host::contains(a0 as u64, x, y)));
            }
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_HERD_DELETE => {
                crate::cp::herd_game::delete_herd(a0 as u64);
                return Some(0);
            }
            #[cfg(not(test))]
            crate::units::player_areas::EE_UNITS_PLAYER_AREA_TILES => {
                return Some(i64::from(crate::astar::cm_io::area_tile_count(io.i[1] as u64)));
            }
            #[cfg(not(test))]
            crate::units::player_areas::EE_UNITS_PLAYER_HERD_ANIMAL => {
                return Some(i64::from(crate::cp::herd_world::ee_cp_is_animal_on_map(a0 as u64)));
            }
            EE_UNITS_PLAYER_X_HERD_REMOVE_UNIT => {
                crate::cp::herd_game::remove_unit(a0 as u64, io.i[1] as u64);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_MERGE => {
                let (t, ar, f) = town_parts(a0 as u64);
                let other = io.i[1] as u64;
                let fields = crate::astar::objects::town_fields_get(other)?;
                crate::cp::town_game::ee_cp_town_merge(t, ar, f, other, &fields);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_REFRESH_PATROL => {
                let (t, ar, f) = town_parts(a0 as u64);
                crate::cp::town_game::ee_cp_town_refresh_patrol_group(t, ar, f);
                return Some(0);
            }
            _ => {}
        }
        {
            use crate::tech::nodes::{EeTechNodeOp, EeTechTreeOp};
            use crate::tech::tree_objects as to;
            use crate::units::player::{
                EE_UNITS_PLAYER_NODE, EE_UNITS_PLAYER_NODE_AVAILABLE, EE_UNITS_PLAYER_NODE_UNIT_CLASS,
            };
            use crate::units::player_units::{
                EE_UNITS_PLAYER_CITIZEN_CONTAINS, EE_UNITS_PLAYER_RESEARCH, EE_UNITS_PLAYER_SET_NODE_AVAILABLE,
                EE_UNITS_PLAYER_TECH_OBSOLETE,
            };
            let a = io.i;
            // Most statements here only need their node, or fall through to unit operations.
            let tree = || with_player(p, |pl| to::tree_raw(pl.objects.mTechnologies));
            let get = |id: i64| to::tree_get(tree()?, id as i32);
            // a node statement's node (the callers pass a live one)
            let node = |h: i64| to::from_handle(h).expect("a live tech node");
            match op {
                EE_UNITS_PLAYER_NODE | EE_UNITS_PLAYER_X_NODE => return Some(to::handle(get(a[0]))),
                EE_UNITS_PLAYER_NODE_AVAILABLE => {
                    return Some(to::walk_node(node(a[0]), EeTechNodeOp::IsAvailable, 0, false, 0) as i64)
                }
                EE_UNITS_PLAYER_NODE_UNIT_CLASS => return Some(to::unit_class(node(a[0]), a[1] as usize) as i64),
                EE_UNITS_PLAYER_SET_NODE_AVAILABLE => {
                    to::walk_tree(tree()?, EeTechTreeOp::SetNodeAvailable, a[0] as i32, i32::from(a[1] != 0), 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_RESEARCH => {
                    to::walk_tree(tree()?, EeTechTreeOp::Research, a[0] as i32, 0, 0);
                    return Some(0);
                }
                EE_UNITS_PLAYER_CITIZEN_CONTAINS => {
                    let citizen =
                        get(crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i64).expect("the citizen");
                    let contains = to::with_node_data(citizen, |d| d.contains_class(a[0] as i32));
                    return Some(i64::from(contains.expect("the citizen's data")));
                }
                EE_UNITS_PLAYER_TECH_OBSOLETE => {
                    return Some(i64::from(get(a[0]).is_some_and(to::is_obsolete)));
                }
                _ => {}
            }
        }
        let t = WorldRead::begin();
        Some(match op {
            EE_UNITS_PLAYER_X_IS_SELF
            | EE_UNITS_PLAYER_X_CLOAKED_NOW
            | crate::units::player_diplomacy::EE_UNITS_PLAYER_REFRESH_TERRAIN => {
                let world = WorldView::global(&t)?;
                match op {
                    EE_UNITS_PLAYER_X_IS_SELF => i64::from(world.player(a0 as usize).is_some_and(|o| o.handle() == p)),
                    EE_UNITS_PLAYER_X_CLOAKED_NOW => {
                        let gt = world.game_time() as _;
                        drop(t);
                        edit_unit(a0 as u64, |u| u.complex.mCloaked = gt);
                        0
                    }
                    _ => {
                        let current = world.current_player().map_or(0, |c| c.handle());
                        drop(t);
                        crate::units::player_body::refresh_terrain_visibility(
                            &mut crate::units::group_host::GameGroups,
                            current,
                        );
                        0
                    }
                }
            }
            _ => return None,
        })
    }
}

/// The answer of save operation `op` (`EEPlayerSaveOperation`'s) of player `p` that is a call of another Rust export
/// or a read of the player or the unit classes (None: the C++ does it).
///
/// # Safety
/// As [`body`]; `io` the operation's operands.
pub fn save(
    op: i32,
    p: u64,
    index: u32,
    io: &mut crate::units::player_save::EeUnitsPlayerSaveIo,
    file: crate::units::player_save::SaveFile,
) -> Option<i32> {
    use crate::units::player_save::{EE_UNITS_PLAYER_SAVE_STORE_PLAYER_TABLE, EE_UNITS_PLAYER_SAVE_TECH_PRESENT};
    use crate::units::player_save_split::*;
    use crate::units::player_upgrades::class_slot;
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    // Unit saves have no player. Resolve a slot without borrowing a player or retaining a class view.
    if op == EE_UNITS_PLAYER_SAVE_X_UNIT_QUEUED_DELETE {
        return crate::units::rec::with_unit(io.i as u64, |u| i32::from(u.rts.mIsQueuedForDelete));
    }
    if matches!(
        op,
        EE_UNITS_PLAYER_SAVE_X_CLASS_THERE | EE_UNITS_PLAYER_SAVE_X_CLASS_TYPE | EE_UNITS_PLAYER_SAVE_X_CLASS_COMPLEX
    ) {
        let slot = class_slot(io.i as usize, 0);
        return Some(match op {
            EE_UNITS_PLAYER_SAVE_X_CLASS_THERE => i32::from(slot.handle != 0),
            EE_UNITS_PLAYER_SAVE_X_CLASS_TYPE => slot.details?.0 as i32,
            _ => slot.details?.1,
        });
    }
    if p == 0 {
        return None;
    }
    match op {
        EE_UNITS_PLAYER_SAVE_STORE_PLAYER_TABLE => crate::units::us_fill::game::ee_units_store_player_table(p),
        EE_UNITS_PLAYER_SAVE_X_TECH_NULL => {
            crate::units::player::with_player_mut(p, |pl| {
                pl.objects.mTechnologies = None;
            });
        }
        EE_UNITS_PLAYER_SAVE_X_TECH_INDEX | EE_UNITS_PLAYER_SAVE_X_TECH_PLAYER => {
            // SetPlayerIndex(mPlayerID), SetPlayer(this) (its index too)
            let (tree_h, id) = crate::units::player::with_player(p, |pl| {
                (crate::tech::tree_objects::tree_raw(pl.objects.mTechnologies), pl.rts.mPlayerID as i32)
            })?;
            crate::tech::tree_objects::with_tree_mut(tree_h, |t| {
                if op == EE_UNITS_PLAYER_SAVE_X_TECH_PLAYER {
                    t.mPlayer = crate::units::player_objects::HumanPlayerHandle::from_ptr(ptr(p));
                }
                t.mPlayerIndex = id;
            });
        }
        // the player's tree made, copied from gTechTree, loaded, saved and freed (ee_game's bodies)
        EE_UNITS_PLAYER_SAVE_X_TECH_NEW
        | EE_UNITS_PLAYER_SAVE_X_TECH_COPY
        | EE_UNITS_PLAYER_SAVE_X_TECH_DELETE
        | EE_UNITS_PLAYER_SAVE_X_TECH_LOAD
        | EE_UNITS_PLAYER_SAVE_X_TECH_SAVE => {
            let tb = crate::tech::tree_objects::tree_bodies()?;
            match op {
                EE_UNITS_PLAYER_SAVE_X_TECH_NEW => {
                    let new_tree = (tb.new)();
                    crate::units::player::with_player_mut(p, |pl| {
                        // the new tree's id crosses the bodies' integer answer (`to_raw`)
                        pl.objects.mTechnologies = crate::ids::TechTreeId::from_raw(new_tree as u64);
                    });
                }
                _ => {
                    let tree = crate::units::player::with_player(p, |pl| {
                        crate::tech::tree_objects::tree_raw(pl.objects.mTechnologies)
                    })?;
                    match op {
                        EE_UNITS_PLAYER_SAVE_X_TECH_COPY => (tb.copy_global)(tree),
                        EE_UNITS_PLAYER_SAVE_X_TECH_DELETE => (tb.delete)(tree),
                        _ => {
                            let load = op == EE_UNITS_PLAYER_SAVE_X_TECH_LOAD;
                            let (major, minor) = (file.major as u32, file.minor as u32);
                            return Some((tb.file)(tree, file.file, load, major, minor) as i32);
                        }
                    }
                }
            }
        }
        EE_UNITS_PLAYER_SAVE_TECH_PRESENT => {
            return Some(i32::from(
                crate::units::player::with_player(p, |pl| pl.objects.mTechnologies.is_some()).unwrap_or(false),
            ));
        }
        EE_UNITS_PLAYER_SAVE_X_PATROL_NEW => io.i = crate::units::patrol_group::ee_units_pg_new() as i64,
        EE_UNITS_PLAYER_SAVE_X_PATROL_RELEASE => crate::units::patrol_group::game_dereference(io.i as u64),
        EE_UNITS_PLAYER_SAVE_X_CLASS_COUNT | EE_UNITS_PLAYER_SAVE_X_CLASS_PRESENT => {
            let slot = class_slot(index as usize, 0);
            return Some(if op == EE_UNITS_PLAYER_SAVE_X_CLASS_COUNT {
                slot.count as i32
            } else {
                i32::from(slot.handle != 0)
            });
        }
        _ => return None,
    }
    Some(0)
}
