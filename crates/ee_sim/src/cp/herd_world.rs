//! The herd host's bodies that call several C++ operations (AI Thread cluster round 7; were `ee_cp_herd_host`'s
//! multi-statement cases in EEHerd.cpp): the unit's record from the world views, the formations, `CanStandOn`,
//! `GiveGoal` and the goals, `GiveBirth`'s newborn, the attacker's and holder's release, the units in a rectangle
//! with the herd's filter, the area's hull bounds and test; and the one-call operations those bodies ask (player/tech
//! round 10: were `ee_cp_herd_host`'s cases, EEHerd.cpp, deleted), in the original's order. Absent from a test binary but [`herd_filter`].

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// cbindgen:ignore
#[cfg_attr(test, allow(dead_code))]
mod k {
    pub(super) const MOVEMENT_SEA: u8 = 4;
    pub(super) const TYPE_FISHING_BOAT_STONE: u32 = 0x6c;
    pub(super) const TYPE_FISHING_BOAT_BRONZE: u32 = 0x6d;
    pub(super) const TYPE_FISHING_BOAT_MODERN: u32 = 0xd3;
    pub(super) const CATEGORY_SUBMERGED_NAVAL: u32 = 0xa;
    pub(super) const CATEGORY_SEA_ANIMAL: u32 = 0x1b;
    pub(super) const ACTION_INITIAL_ATTACK_STATE: i64 = 2016;
    pub(super) const ACTION_PREPARE_TO_MOVE: i64 = 8000;
}
use k::*;

/// What the herd's unit filter reads of a unit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FilterUnit {
    pub on_map: bool,
    pub domains: u8,
    pub unit_type: u32,
    pub category: u32,
    pub player_id: u32,
    pub hit_points: i32,
}

/// The filter of Chase/GetPrey (`EEHerdUnitFilter`): a living sea-going unit on the map, on `continent` (0: any),
/// either a fishing boat (`huntable`) or a non-gaia unit that is no submarine or sea animal, moving when `moving`
/// (more than one waypoint). `unit_continent` and `waypoints` are asked only where the original's `&&` asked them.
pub(crate) fn herd_filter(
    huntable: bool,
    moving: bool,
    continent: u16,
    u: &FilterUnit,
    unit_continent: impl FnOnce() -> u16,
    waypoints: impl FnOnce() -> i64,
) -> bool {
    if u.domains & MOVEMENT_SEA == 0 || !u.on_map {
        return false;
    }
    let kind = if huntable {
        u.unit_type >= TYPE_FISHING_BOAT_STONE
            && (u.unit_type <= TYPE_FISHING_BOAT_BRONZE || u.unit_type == TYPE_FISHING_BOAT_MODERN)
    } else {
        u.category != CATEGORY_SUBMERGED_NAVAL && u.category != CATEGORY_SEA_ANIMAL && u.player_id != 0
    };
    kind && (continent == 0 || unit_continent() == continent) && (!moving || waypoints() > 1) && u.hit_points > 0
}

/// Capture tile occupants in traversal order. The caller runs IsPassableBy after
/// this borrow ends, before considering whether the corresponding owner blocks us.
fn stand_nodes(w: &crate::World, handle: u64, pos: crate::ids::TilePos, members: &[u64]) -> Option<Vec<(u64, bool)>> {
    let tile = w.map()?.tile_at_pos(pos)?;
    let units = w.units();
    let mover = units.get_by_handle(handle)?;
    let class = w.class(mover.unit.mUnitClass?)?;
    let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(mover.unit.mStats));
    if !crate::units::cls_answers::can_move_on_terrain(&class.fields, stats.map(|s| &s.fields), tile.terrain_type()) {
        return None;
    }
    let holder = units.handle_of_opt(mover.complex.mHolder);
    Some(
        tile.units()
            .iter()
            .map(|&node| {
                let Some(unit) = units.get_by_handle(node) else { return (0, false) };
                let owner = unit.unit.mComplexUnit.and_then(|id| units.get(id));
                let blocked = owner.is_some_and(|o| {
                    holder != o.as_handle()
                        && members.contains(&o.as_handle())
                        && units.handle_of_opt(o.complex.mHolder) != handle
                });
                (node, blocked)
            })
            .collect(),
    )
}

/// Resolve all linked records through the same owner, including model and waypoints.
fn unit_record(w: &crate::World, u: crate::world::UnitView<'_>, r: &mut super::herd::EeHerdUnit) {
    let c = u.complex_fields();
    let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats));
    r.unit_id = u.id();
    r.handle = r.unit_id;
    r.tile_x = u.rts_fields().mTileX;
    r.tile_y = u.rts_fields().mTileY;
    r.hit_points = u.unit_fields().mHitPoints;
    r.growth = c.mGrowth;
    r.graze_time = c.mGrazeTime;
    r.grow_time = c.mGrowTime;
    r.command = u.command_type() as i32;
    r.waypoints = u.waypoint_count() as i64;
    r.held = c.mHeldUnits.len() as i64;
    r.holder = w.units().handle_of_opt(c.mHolder);
    r.herd = u.herd_handle();
    r.player = u.player_in(w).map_or(0, |p| p.handle());
    r.last_attacker = w.units().handle_of_opt(c.mLastAttacker);
    r.model = stats.map_or(0, |s| s.model_handle());
    if let Some(k) = u.class_in(w) {
        let f = &k.unit_class().fields;
        r.attack = f.mAttack;
        r.ammo_type = f.mAmmoType;
        r.family = f.mFamily;
        r.animal_id = f.mAnimalID;
        r.can_be_attacked = !f.mIsFlare;
    }
    r.disabled = c.mIsDisabled;
    r.initialized = stats.is_some_and(|s| s.fields.mIsInitialized);
    r.has_goal = c.mGoalState.is_some();
    r.regrowing = c.mIsRegrowing;
    r.b34f = c.mB34F;
}

#[cfg(not(test))]
pub(crate) use game::*;

#[cfg(not(test))]
pub mod game {

    use super::super::herd::{self, EeHerdIo};
    use super::*;
    use crate::world::{UnitView, WorldRead};

    /// `kUnitFamilyAnimal`, `kUnitFamilyFish`
    const FAMILY_ANIMAL: u32 = 0x11;
    const FAMILY_FISH: u32 = 0x12;

    /// Whether unit `unit` (an `EEUnit*`) is a placed animal or fish of a known animal type (was
    /// `EEHerd::IsAnimalOnMap`, EEPlayer.cpp; player/tech round 11).
    pub fn ee_cp_is_animal_on_map(unit: u64) -> bool {
        let Some((tile_x, tile_y, family, unit_type)) = with_unit(unit, |w, u| {
            let cls = w.class(u.unit.mUnitClass?)?;
            Some((u.rts.mTileX, u.rts.mTileY, cls.fields.mFamily, cls.fields.mUnitType as i32))
        })
        .flatten() else {
            return false;
        };
        (family == FAMILY_ANIMAL || family == FAMILY_FISH)
            && ee_data::db_tables::find_animal_id(unit_type).is_some()
            && tile_x != -10000
            && tile_y != -10000
    }

    /// `gPhysics->GetRandom(min, max)` (ee_game rts physics.rs `random_range`): one draw scaled to `min..=max`,
    /// rounded (`UMFloatToLong`), a result past `max` clamped.
    pub(crate) fn random_long(min: i32, max: i32) -> i32 {
        let limit = max.wrapping_add(1);
        let value = crate::units::uc_view::physics_generate() * limit.wrapping_sub(min) as f32 + min as f32;
        let result = ee_base::math::um::lrintf(value) as i32;
        if result == limit {
            max
        } else {
            result
        }
    }

    /// An area's draws (the town's and the herd's random point: `EE_CP_HERD_RANDOM_LONG`; 0 for any other).
    pub(crate) fn area_draw(op: i32, io: &EeHerdIo) -> i64 {
        if op == herd::EE_CP_HERD_RANDOM_LONG {
            random_long(io.v[0] as i32, io.v[1] as i32) as i64
        } else {
            0
        }
    }

    /// The herd's one-call operations (were `ee_cp_herd_host`'s cases, EEHerd.cpp): each the Rust body or record
    /// its C++ member reached. `a`, `b` units (`EEComplexUnit*`), goals, formations, animals or media.
    pub(crate) fn cpp(herd: u64, op: i32, a: u64, b: u64, io: &mut EeHerdIo) -> i64 {
        use herd::*;
        let _ = herd;
        let v = io.v;
        match op {
            EE_CP_HERD_REF => crate::units::unit_calls::shims::reference(a as usize),
            EE_CP_HERD_DEREF => crate::units::unit_calls::shims::dereference(a as usize),
            EE_CP_HERD_SET_HERD | EE_CP_HERD_SET_GRAZE | EE_CP_HERD_SET_GROW_TIME => crate::cp::cp_world_mut(|w| {
                if let Some(u) = w.units_mut().get_by_handle_mut(a) {
                    match op {
                        EE_CP_HERD_SET_HERD => u.complex.mHerd = crate::ids::HerdHandle::from_u64(b),
                        EE_CP_HERD_SET_GRAZE => u.complex.mGrazeTime = v[0] as u32,
                        EE_CP_HERD_SET_GROW_TIME => u.complex.mGrowTime = v[0] as u32,
                        _ => unreachable!(),
                    }
                }
            }),
            EE_CP_HERD_SET_GROWTH => {
                crate::units::cu_world::set_growth(&mut crate::units::cu_body::game::Game::default(), a, io.f[0]);
            }
            EE_CP_HERD_RANDOM_FLOAT => {
                io.f[0] = crate::units::uc_view::physics_generate() * (io.f[1] - io.f[0]) + io.f[0];
            }
            EE_CP_HERD_RANDOM | EE_CP_HERD_GENERATE => io.f[0] = crate::units::uc_view::physics_generate(),
            EE_CP_HERD_MAP_EDGE => {
                // GetRandomContinent(kContinentCategoryMapEdge, gPhysics->mRandom)
                let mut cm_io = crate::astar::cm_io::EeAStarCmIo::default();
                let random =
                    crate::astar::cm_io::call_host(crate::astar::cm_world::EE_ASTAR_CM_PHYSICS_RANDOM, &mut cm_io)
                        as u64;
                return crate::astar::world_view::registered().random_continent(5, random) as i64;
            }
            EE_CP_HERD_MEDIA_LOAD | EE_CP_HERD_MEDIA_UNLOAD => {
                crate::units::upgrade_media::object_media(a as usize, op == EE_CP_HERD_MEDIA_LOAD);
            }
            EE_CP_HERD_ANIMAL => return ee_data::db_tables::animals().handle(v[0] as i32) as i64,
            EE_CP_HERD_ANIMAL_MEDIA => return ee_data::db_tables::animals().media(a).unwrap_or(0) as i64,
            EE_CP_HERD_FLEE => {
                let class = crate::units::rec::unit_class_handle(a);
                crate::units::cls_move_host::ee_units_mv_flee(class, a)
            }
            EE_CP_HERD_DAMAGE_FACTOR => {
                io.f[0] = crate::combat::damage_table::ee_combat_damage_factor(v[0] as i32, v[1] as i32)
            }
            EE_CP_HERD_HELD => {
                return with_unit(a, |w, u| {
                    let held = u.complex.mHeldUnits.get(v[0] as usize).copied().flatten();
                    w.units().handle_of_opt(held) as i64
                })
                .unwrap_or(0);
            }
            EE_CP_HERD_WAYPOINT => {
                let w = with_unit(a, |_, u| {
                    u.waypoints.as_deref().and_then(|l| l.get(v[0] as usize)).map_or([0.0; 3], |w| w.location)
                })
                .unwrap_or([0.0; 3]);
                io.f[..3].copy_from_slice(&w);
            }
            EE_CP_HERD_POSITION => {
                // GetPosition: a complex unit's model's location
                let l = with_unit(a, |_, u| {
                    let m = u.physical_model.location.m;
                    [m[0][3], m[1][3], m[2][3]]
                })
                .unwrap_or([0.0; 3]);
                io.f[..3].copy_from_slice(&l);
            }
            EE_CP_HERD_DISTANCE => {
                let mats = with_unit(a, |w, u| {
                    let other = w.units().get_by_handle(b)?;
                    Some((u.physical_model.location.m, other.physical_model.location.m))
                })
                .flatten();
                if let Some((ma, mb)) = mats {
                    io.f[0] = crate::units::u12a_small::game::cu_distance_squared(&ma, &mb);
                }
            }
            EE_CP_HERD_FIELDS_OF => {
                return if a == 0 { 0 } else { crate::astar::objects::herd_fields_ptr(a) as usize as i64 };
            }
            EE_CP_HERD_GOALS => return crate::units::goals::queue_len(a, 0).unwrap_or(0) as i64,
            EE_CP_HERD_FLAGS => return crate::cp::transition_flags(),
            EE_CP_HERD_UNIT_BY_ID => return crate::world::game_hooks::world_complex(v[0] as u32) as i64,
            EE_CP_HERD_SAVE_FLAGS => {
                let (major, minor) = (v[0] as u32, v[1] as u32);
                return i64::from(crate::save_versions::EESaveHasLiveState(major, minor))
                    | (i64::from(crate::save_versions::EESaveHasContinentRegions(major, minor)) << 1);
            }
            EE_CP_HERD_ANIMAL_ON_MAP => return i64::from(ee_cp_is_animal_on_map(a)),
            _ => return area_draw(op, io),
        }
        0
    }

    fn world_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
        crate::cp::cp_world_read(f)
    }

    /// Read a unit and its links from the same arena. Only return owned facts:
    /// all calls that may change the world run after the borrow ends.
    fn with_unit<R>(handle: u64, read: impl FnOnce(&crate::World, &crate::world::Unit) -> R) -> Option<R> {
        crate::cp::cp_world(|w| w.units().get_by_handle(handle).map(|u| read(w, u)))
    }

    fn take_complex_ptr(handle: u64, last_attacker: bool) -> u64 {
        crate::cp::cp_world_mut(|w| {
            let Some(id) = crate::cp::unit_id_in(w, handle) else { return 0 };
            let taken = {
                let Some(u) = w.units_mut().get_mut(id) else { return 0 };
                if last_attacker {
                    u.complex.mLastAttacker.take()
                } else {
                    u.complex.mHolder.take()
                }
            };
            w.units().handle_of_opt(taken)
        })
    }

    /// The operations below in Rust (`None`: the C++ host's).
    pub(crate) fn herd_op(herd: u64, op: i32, a: u64, b: u64, io: &mut EeHerdIo) -> Option<i64> {
        use herd::*;
        Some(match op {
            EE_CP_HERD_UNIT => {
                crate::cp::read_unit(a, |w, u| unit_record(w, u, &mut io.unit));
                0
            }
            EE_CP_HERD_FORMATION => {
                formation(io);
                0
            }
            EE_CP_HERD_STAND => i64::from(stand(a, io)),
            EE_CP_HERD_CLEAR_ATTACKER => {
                let attacker = take_complex_ptr(a, true);
                if attacker != 0 {
                    crate::units::unit_calls::shims::dereference(attacker as usize);
                }
                0
            }
            EE_CP_HERD_RELEASE_HOLDER => {
                let holder = with_unit(a, |w, u| w.units().handle_of_opt(u.complex.mHolder)).unwrap_or(0);
                crate::units::cu_world::release_held(&mut crate::units::cu_body::game::Game::default(), holder, a);
                let holder = take_complex_ptr(a, false);
                if holder != 0 {
                    crate::units::unit_calls::shims::dereference(holder as usize);
                }
                0
            }
            EE_CP_HERD_GOAL_LOCATION => {
                let goal = crate::units::goals::with_queue(a, 0, |q| q.goals[io.v[0] as usize]).unwrap_or(0);
                if goal == 0
                    || crate::units::goal_obj::goal_kind_at(goal as usize) != crate::units::location::GOAL_LOCATION
                {
                    return Some(0);
                }
                let p = crate::units::goal_calls::ee_units_location_goal_point(goal);
                io.f[0] = p.x;
                io.f[1] = p.y;
                1
            }
            EE_CP_HERD_GOAL_ATTACK => {
                let goal = crate::units::goal_calls::attack(true, a, b, false) as usize as u64;
                i64::from(give_goal(a, goal, false, ACTION_INITIAL_ATTACK_STATE))
            }
            EE_CP_HERD_GOAL_MOVE => {
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    io.v[0] != 0,
                    io.f[0],
                    io.f[1],
                    io.f[2],
                    io.v[1] != 0,
                    io.v[2] != 0,
                    io.f[3],
                    false,
                    0,
                ) as usize as u64;
                i64::from(give_goal(a, goal, io.v[3] != 0, ACTION_PREPARE_TO_MOVE))
            }
            EE_CP_HERD_BIRTH => {
                birth(a, b);
                0
            }
            EE_CP_HERD_UNITS_IN_RECT => {
                units_in_rect(io);
                0
            }
            _ => return area_op(herd, op, io),
        })
    }

    /// An area's operations of the random point (`ee_cp_area_host`'s) over the area's Rust record: its hull's
    /// bounds and test, the map. `None` for the C++ host's (the draws, the base point, the map's tile).
    ///
    /// # Safety
    /// `area` a live `EEAIArea*`.
    pub(crate) fn area_op(area: u64, op: i32, io: &mut EeHerdIo) -> Option<i64> {
        use crate::astar::hull::EeHullPoint;
        use herd::*;
        Some(match op {
            EE_CP_HERD_HULL_BOUNDS => {
                let b = crate::astar::objects::with_area(area, |a, _| a.hull_bounds).unwrap_or_default();
                io.v[0] = b.bottom as i64;
                io.v[1] = b.left as i64;
                io.v[2] = b.right as i64;
                io.v[3] = b.top as i64;
                0
            }
            EE_CP_HERD_HULL_CONTAINS => {
                let p = EeHullPoint::new(io.v[0] as i32, io.v[1] as i32);
                i64::from(
                    crate::astar::objects::with_area(area, |a, _| crate::astar::area_ops::hull_contains(a, p))
                        .unwrap_or(false),
                )
            }
            EE_CP_HERD_HAS_MAP | EE_CP_HERD_MAP_TILE_AT | EE_CP_HERD_MAP_TILE | EE_CP_HERD_MAP_Z => {
                let [x, y, ..] = io.v;
                // Resolve the tile and map together, then release the World
                // before calling the game's terrain mesh.
                let map = crate::cp::cp_world(|w| {
                    let map = w.map()?;
                    if op != EE_CP_HERD_HAS_MAP {
                        map.tile(x, y)?;
                    }
                    Some(map.as_handle())
                });
                if op == EE_CP_HERD_MAP_Z {
                    io.f[0] =
                        map.map_or(0.0, |m| crate::units::uu_host::ee_units_uu_host_mesh_z(m, x as i32, y as i32));
                    0
                } else {
                    i64::from(map.is_some())
                }
            }
            EE_CP_HERD_BASE_POINT => {
                // the area's own random point (`EEAIArea::AreaRandomPoint`), x high, y low
                let p = crate::astar::cm_world::ee_astar_area_random_point(area);
                (i64::from(p.x as u32) << 32) | i64::from(p.y as u32)
            }
            _ => return None,
        })
    }

    fn formation(io: &mut EeHerdIo) {
        use crate::formations::units as formations;
        let [mode, move_slots, ..] = io.v;
        let place = mode != 1 || move_slots != 0;
        let center = [io.f[0], io.f[1], io.f[2]];
        let f = crate::cp::cp_world_mut(|w| {
            let f = formations::formation_new_in(w, 6);
            if place {
                formations::formation_fields_mut_in(w, f).mCenter = center;
            }
            f
        });
        // The RNG call happens after setting the centre, with no live formation borrow.
        if place {
            let radius =
                if mode == 1 { io.f[3] } else { crate::units::uc_view::physics_generate() * (2.75 - 1.25) + 1.25 };
            let slots = crate::cp::cp_world_mut(|w| {
                formations::formation_fields_mut_in(w, f).mMinRadius = radius;
                formations::formation_place_in(w, f, &io.input)
            });
            for s in slots {
                let bits = |v: f32| i64::from(v.to_bits());
                io.list.push([bits(s.position[0]), bits(s.position[1]), bits(s.position[2]), bits(s.heading)]);
            }
        }
        // Place leaves the members in input order, including MoveTo with no slots.
        io.list2.extend(io.input.iter().map(|&unit| [unit as i64, 0, 0, 0]));
        if mode != 0 {
            // Chase deliberately keeps its formation.
            formations::formation_dereference(f);
        }
    }

    /// `CanStandOn` (0xa1e75): walkable terrain, passable units and no other herd member (the `input` units) there.
    fn stand(handle: u64, io: &mut EeHerdIo) -> bool {
        let (Ok(x), Ok(y)) = (u16::try_from(io.v[0]), u16::try_from(io.v[1])) else { return false };
        let pos = crate::ids::TilePos::new(x, y);
        let Some(nodes) = crate::cp::cp_world(|w| stand_nodes(w, handle, pos, &io.input)) else {
            return false;
        };
        nodes
            .into_iter()
            .all(|(unit, blocked)| crate::units::unit_calls::game::is_passable_by(unit, handle) && !blocked)
    }

    /// `GiveGoal` (0xa31b4): a live, enabled, placed animal takes the goal and starts the action; else the goal is
    /// deleted.
    fn give_goal(handle: u64, goal: u64, keep: bool, action: i64) -> bool {
        let ok = with_unit(handle, |_, u| u.unit.mHitPoints > 0 && !u.complex.mIsDisabled && u.rts.mTileX != -10000)
            .unwrap_or(false);
        if ok {
            crate::units::goals::ee_units_unit_set_goal(handle, goal, keep, 0);
            crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), handle, action);
            let class = crate::units::rec::unit_class_handle(handle);
            crate::units::uck_kinds::game::action_changed(class, handle);
            return true;
        }
        if goal != 0 {
            crate::units::goal_obj::goal_delete(goal);
        }
        false
    }

    /// `GiveBirth`'s newborn (0xa3d9c): the animal's class made at the parent's tile for its player, its growth,
    /// grow time and search timer, held by the parent.
    fn birth(parent: u64, animal: u64) {
        let Some(fields) = ee_data::db_tables::animals().fields(animal) else { return };
        let Some((class, x, y, player)) = with_unit(parent, |w, u| {
            (
                w.unit_classes().handle_at(fields.mUnitType as usize).unwrap_or(0),
                u.rts.mTileX,
                u.rts.mTileY,
                u.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.raw_id() as i32),
            )
        }) else {
            return;
        };
        let new = crate::units::uck_dispatch::game::create_unit(class, 0, [x, y], player, false) as u64;
        let young = with_unit(new, |_, u| {
            crate::units::kinds::object_kinds_of(u.rts.mObjectKind.mValue)
                & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT
                != 0
        })
        .filter(|&complex| complex)
        .map_or(0, |_| new);
        crate::units::cu_world::set_growth(
            &mut crate::units::cu_body::game::Game::default(),
            young,
            fields.mNewbornGrowth,
        );
        let now = crate::units::goals::game_time_now();
        let search = world_read(|t| {
            crate::cp::cp_class_view(t, class).map_or(0, |c| c.unit_class().fields.mTargetSearchInterval)
        });
        crate::cp::cp_world_mut(|w| {
            if let Some(u) = w.units_mut().get_by_handle_mut(young) {
                u.complex.mGrowTime = now.wrapping_add(4000) as u32;
                u.complex.mTargetSearchTimer = search as i32;
            }
        });
        crate::units::cu_small::hold_unit(&mut crate::units::cu_body::game::Game::default(), parent, young);
    }

    /// `EE_CP_HERD_UNITS_IN_RECT`: `EEGetUnitsInRectangle(rect, units, filter, false)` (not made unique) over the
    /// map's unit regions, each region's units from its last.
    fn units_in_rect(io: &mut EeHerdIo) {
        let (bottom, left, right, top) = (io.v[0] as i32, io.v[1] as i32, io.v[2] as i32, io.v[3] as i32);
        let continent = io.v[4] as u16;
        let (huntable, moving) = (io.v[5] & 1 != 0, io.v[5] & 2 != 0);
        // The rectangle filter needs only continent bounds, not the map's side length.
        let (width, height) = crate::astar::world_view::cm().map_or((0, 0), |r| (r.width, r.height));
        let candidates = crate::cp::cp_world(|w| {
            let regions = w.map()?.unit_regions_ref()?;
            let (l, tp, r, b) = regions.rect(left, top, right, bottom);
            let mut out = Vec::new();
            for rx in l..=r {
                for ry in tp..=b {
                    let Some(region) = regions.region(rx as u32, ry as u32) else { continue };
                    for &u in region.iter().rev() {
                        let Some(v) = UnitView::from_world_handle(w, u) else { continue };
                        let (x, y) = v.tile_xy();
                        if x < i64::from(left) || x > i64::from(right) || y < i64::from(top) || y > i64::from(bottom) {
                            continue;
                        }
                        let c = v.class_in(w);
                        let f = FilterUnit {
                            on_map: (x as u32) < width && (y as u32) < height,
                            domains: c.map_or(0, |c| c.domains()),
                            unit_type: c.map_or(0, |c| c.unit_type()) as u32,
                            category: c.map_or(0, |c| c.category()) as u32,
                            player_id: v.player_in(w).map_or(0, |p| p.id()),
                            hit_points: v.hit_points() as i32,
                        };
                        // Keep continent queries outside this borrow (they may
                        // enter the area store), but retain the movement count.
                        let waypoints = if moving { v.waypoint_count() as i64 } else { 0 };
                        out.push((u, x, y, f, waypoints));
                    }
                }
            }
            Some(out)
        });
        for (u, x, y, f, waypoints) in candidates.unwrap_or_default() {
            let unit_continent = || {
                crate::astar::world_view::cm().map_or(0, |r| {
                    if (x as u32) < r.width && (y as u32) < r.height {
                        r.continent_id_at(x as i32, y as i32)
                    } else {
                        0
                    }
                })
            };
            if herd_filter(huntable, moving, continent, &f, unit_continent, || waypoints) {
                io.list.push([u as i64, 0, 0, 0]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_checks_keep_prepend_order_and_exempt_held_members() {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.mTerrainTypes[3] = true;
        class.fields.mAttack = 17;
        w.unit_classes_mut().insert(cid, class);
        let mut mover = Box::new(crate::world::Unit::new(true));
        mover.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        mover.rts.mUnitID = 41;
        mover.unit.mUnitClass = Some(cid);
        let (id, handle) = w.units_mut().insert(mover, false);
        let (other, member) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        w.units_mut().get_mut(other).unwrap().unit.mComplexUnit = Some(other);
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        let tile = map.tile_mut(0, 0).unwrap();
        tile.set_terrain_type(3);
        tile.add_unit_raw(0);
        tile.add_unit_raw(member);
        w.install_map(map);
        let pos = crate::ids::TilePos::new(0, 0);
        assert_eq!(stand_nodes(&w, handle, pos, &[member]), Some(vec![(member, true), (0, false)]));
        w.units_mut().get_mut(other).unwrap().complex.mHolder = Some(id);
        assert_eq!(stand_nodes(&w, handle, pos, &[member]), Some(vec![(member, false), (0, false)]));
        w.map_mut().unwrap().tile_mut(0, 0).unwrap().set_terrain_type(2);
        assert_eq!(stand_nodes(&w, handle, pos, &[member]), None);
        w.units_mut().get_mut(id).unwrap().complex.mLastAttacker = Some(other);
        let mut info = crate::cp::herd::EeHerdUnit::default();
        unit_record(&w, crate::world::UnitView::from_world_handle(&w, handle).unwrap(), &mut info);
        assert_eq!((info.unit_id, info.attack, info.last_attacker), (41, 17, member));
    }

    fn boat() -> FilterUnit {
        FilterUnit { on_map: true, domains: 4, unit_type: 0x6c, category: 1, player_id: 2, hit_points: 5 }
    }

    #[test]
    fn the_filter_takes_living_sea_units_of_its_kind() {
        let b = boat();
        assert!(herd_filter(true, false, 0, &b, || unreachable!(), || unreachable!()));
        assert!(herd_filter(true, false, 0, &FilterUnit { unit_type: 0xd3, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { unit_type: 0x6e, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { domains: 1, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { on_map: false, ..b }, || 0, || 0));
        assert!(!herd_filter(true, false, 0, &FilterUnit { hit_points: 0, ..b }, || 0, || 0));
        // not huntable: any non-gaia ship but submarines and sea animals
        assert!(herd_filter(false, false, 0, &FilterUnit { unit_type: 9, ..b }, || 0, || 0));
        assert!(!herd_filter(false, false, 0, &FilterUnit { player_id: 0, ..b }, || 0, || 0));
        assert!(!herd_filter(false, false, 0, &FilterUnit { category: 0x1b, ..b }, || 0, || 0));
    }

    #[test]
    fn the_filter_asks_the_continent_and_the_waypoints_only_when_needed() {
        let b = boat();
        assert!(herd_filter(true, true, 3, &b, || 3, || 2));
        assert!(!herd_filter(true, true, 3, &b, || 4, || unreachable!()));
        assert!(!herd_filter(true, true, 0, &b, || unreachable!(), || 1));
    }
}
