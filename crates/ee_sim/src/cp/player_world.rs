//! The computer player, placement and centre queries shared by their game operations.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use std::ffi::c_void;

use super::place_game::*;
use super::place_world::{EE_CP_CENTER_EFFECT_AT, EE_CP_CENTER_EFFECT_COUNT, EE_CP_CENTER_EFFECT_DIRTY};

fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

fn b(v: bool) -> i64 {
    i64::from(v)
}

/// Class dispatch uses row zero's category for an absent class.
pub(super) fn building(category: u32) -> bool {
    crate::units::cls_dispatch::is_building(category as usize)
}

/// `EEPlayerRefs(player)` (the player's records and host).
fn refs(player: u64) -> crate::units::player::EeUnitsPlayerRefs {
    crate::units::player::refs_of(player).expect("a player was made")
}

pub(crate) fn total_population(player: u64, a: bool, b: bool) -> i64 {
    i64::from(refs(player).economy(|e| e.total_population(a, b)))
}

pub(crate) fn base_population_limit(player: u64) -> i32 {
    refs(player).base_population_limit()
}
pub(crate) fn clear_goals(unit: u64) {
    crate::units::cu_misc::clear_goal_queue(&mut crate::units::cu_body::game::Game::default(), unit, 0);
}
/// StartAction can replace the unit's class. Resolve it after the action,
/// then release the read before notifying the class.
pub(crate) fn start_action(unit: u64, action: i64) {
    crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), unit, action as i32 as i64);
    let class = super::read_unit(unit, |w, u| u.class_in(w).map_or(0, |c| c.handle())).unwrap_or_default();
    crate::units::uck_kinds::game::action_changed(class, unit);
}

/// Resolve the owner and its dependent records in the same arena. Nobody
/// holds this borrow while issuing commands or changing ownership.
pub(super) fn with_owner<R>(player: u64, read: impl FnOnce(&crate::World, &crate::world::Player) -> R) -> Option<R> {
    super::cp_world(|w| w.player_by_handle(player).map(|p| read(w, p)))
}

pub(super) fn tech_kind(player: u64, tech: i32) -> Option<i32> {
    with_owner(player, |w, p| {
        let tree = p.objects.mTechnologies?;
        let node = w.tech().tree_get(tree, tech)?;
        Some(w.tech().node_data(node).map_or(0, |d| d.fields.mKind as i32))
    })
    .flatten()
}

pub(super) fn is_epoch(id: i32) -> bool {
    id >= 0 && id < crate::tech::tech_ids::ee_tech_epoch_count() as i32
}

pub(super) fn repairable(unit: u64) -> bool {
    super::read_unit(unit, |w, u| {
        let hp = u.unit_fields().mHitPoints;
        hp > 0
            && u.is_built()
            && w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats))
                .is_some_and(|s| i64::from(hp) < s.fields.mMaxHitPoints as i64)
    })
    .unwrap_or(false)
}

pub(super) fn can_move_on(unit: u64, terrain: i32) -> bool {
    super::read_unit(unit, |w, u| {
        let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats));
        u.class_in(w).is_some_and(|c| {
            crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats.map(|s| &s.fields), terrain)
        })
    })
    .unwrap_or(false)
}

pub(super) fn obsolete(unit: u64) -> bool {
    let node = super::read_unit(unit, |w, u| {
        let tree = u.player_in(w)?.player().objects.mTechnologies?;
        let class = u.class_in(w)?;
        w.tech().tree_get(tree, class.unit_class().fields.mTechnology)
    })
    .flatten();
    node.is_some_and(crate::tech::tree_objects::is_obsolete)
}

/// `gContinentManager`'s record (the continent manager's queries take it).
fn cm() -> &'static crate::astar::cm::EeAStarCmRecord {
    crate::astar::world_view::registered()
}

/// Missing units and unsupported queries have the original zero result.
pub(super) fn query(ctx: &EeCpPlaceCtx, op: i32, a: u64, b_: u64, io: &mut EeCpPlaceIo) -> i64 {
    let me = ctx.player;
    let v = io.v;
    let (v0, v1) = (v[0] as i32, v[1] as i32);
    match op {
        EE_CP_PLACE_HAS_PATHFINDING => b(crate::units::player_civ::has_power(
            me as usize,
            crate::tech_consts::EECivPowerID::kCivPowerPathfinding as i32,
        )),
        super::place_world::EE_CP_CENTER_EFFECT_RADIUS => {
            io.f[0] = crate::world::game_hooks::area_records().radius(b_ as usize);
            0
        }
        super::place_world::EE_CP_CENTER_EFFECT_RECOUNT => {
            crate::world::game_hooks::area_records()
                .recount(crate::ids::AreaEffectHandle::from_raw(b_ as usize).expect("generated effect"));
            0
        }
        super::place_world::EE_CP_CENTER_EFFECT_LEVEL => {
            crate::world::game_hooks::area_records().level(b_ as usize) as i64
        }
        EE_CP_CENTER_EFFECT_COUNT | EE_CP_CENTER_EFFECT_AT => super::read_unit(a, |_, u| {
            let effects = &u.complex_fields().mAreaEffects;
            if op == EE_CP_CENTER_EFFECT_COUNT {
                effects.len() as i64
            } else {
                effects.items()[v[0] as usize].raw() as i64
            }
        })
        .unwrap_or_default(),
        // ---- the placement's (EE_CP_PLACE_*)
        EE_CP_PLACE_PASSABILITY => {
            crate::units::player_body::citizen_passability(&mut crate::units::group_host::GameGroups, me) as i64
        }
        EE_CP_PLACE_WORLD_UNIT => crate::world::game_hooks::world_unit(v[0] as u32) as i64,
        EE_CP_PLACE_CLASS_COUNT
        | EE_CP_PLACE_CLASS_EXISTS
        | EE_CP_PLACE_CLASS_TILE_SIZE
        | EE_CP_PLACE_CLASS_TERRAIN
        | EE_CP_PLACE_CLASS_TECHNOLOGY => crate::cp::cp_world(|w| {
            if op == EE_CP_PLACE_CLASS_COUNT {
                return w.class_count() as i64;
            }
            let Some(c) = u16::try_from(v0).ok().and_then(|index| w.class(crate::ids::ClassId::new(index))) else {
                return 0;
            };
            match op {
                EE_CP_PLACE_CLASS_EXISTS => 1,
                EE_CP_PLACE_CLASS_TILE_SIZE => i64::from(c.fields.mTileSize),
                EE_CP_PLACE_CLASS_TERRAIN => b(c.fields.mTerrainTypes[v1 as usize]),
                EE_CP_PLACE_CLASS_TECHNOLOGY => i64::from(c.fields.mTechnology),
                _ => unreachable!(),
            }
        }),
        EE_CP_PLACE_IS_EDGE => {
            b(crate::units::uu::UuHost::is_edge_tile(&mut crate::units::uu_host::Game, v0 as i32, v1 as i32))
        }
        EE_CP_PLACE_LARGEST_CONTINENT => cm().largest_continent(v0) as i64,
        EE_CP_PLACE_CONTINENT_FROM_ID | EE_CP_PLACE_CONTINENT_BY_ID => crate::astar::world_view::cm().map_or(0, |r| {
            r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize]
                .get(v[0] as u16 as usize)
                .copied()
                .unwrap_or(0) as i64
        }),
        EE_CP_PLACE_CONTINENT_AT => cm().continent_at(v0, v1) as i64,
        EE_CP_PLACE_CONTINENT_ID => i64::from(crate::astar::objects::with_continent(a, |c| c.id).unwrap_or(0)),
        EE_CP_PLACE_CONTINENT_FLAG => {
            let r = cm();
            b(r.adjacent(v0 as usize, v1 as usize))
        }
        EE_CP_PLACE_ARE_CONNECTED => b(crate::astar::cm_queries::are_connected(a, b_, v0)),
        EE_CP_PLACE_TILE_CONTINENT => i64::from(cm().region_id(v0, v1, 2)),
        EE_CP_PLACE_UNIT_CONTINENT => i64::from(cm().unit_region_id(a, 2)),
        EE_CP_PLACE_CONTINENT_ID_AT => i64::from(cm().continent_id_at(v0, v1)),
        EE_CP_PLACE_CHOKE_AT => b(cm().area_at(crate::astar::cm_queries::CmArea::ChokePoint, v0, v1) != 0),
        EE_CP_PLACE_HILL_AT => b(cm().area_at(crate::astar::cm_queries::CmArea::Hill, v0, v1) != 0),
        EE_CP_PLACE_PATH_AREA_AT => cm().area_at(crate::astar::cm_queries::CmArea::PathArea, v0, v1) as i64,
        EE_CP_PLACE_UNIT_PATH_AREA => cm().unit_area_at(crate::astar::cm_queries::CmArea::PathArea, a) as i64,
        EE_CP_PLACE_FACING_QUARTER => {
            crate::units::ucn_noted::ee_units_ucn_facing(2, v0 as i32, v1 as i32) as i32 as i64
        }
        EE_CP_PLACE_SITE_THREAT => b(crate::ai::next_game::next_site_threat(p(me), v0, v1, false).0 != 0),
        EE_CP_PLACE_RANDOM => super::herd_world::random_long(0, v0) as i64,
        EE_CP_PLACE_SPACE_DOCK_OPEN => {
            b(crate::units::uu_cloak::space_dock_site_open(&mut crate::units::uu_cloak::game::Game, v0, v1, me))
        }

        // ---- the centres' (EE_CP_CENTER_*)
        EE_CP_CENTER_UNIT_REFERENCE => {
            crate::units::unit_calls::shims::reference(a as usize);
            0
        }
        EE_CP_CENTER_UNIT_DEREFERENCE => {
            crate::units::unit_calls::shims::dereference(a as usize);
            0
        }
        EE_CP_CENTER_WORLD_COMPLEX => crate::world::game_hooks::world_complex(v[0] as u32) as i64,
        EE_CP_CENTER_EFFECT_DIRTY => {
            crate::world::game_hooks::area_records().mark_dirty(b_ as usize);
            0
        }
        EE_CP_CENTER_HAS_AREA_EFFECT => b(crate::world::game_hooks::area_records()
            .find(
                crate::tech::area_records::Search::Effect(v0),
                ee_base::math::types::Ge2DPoint { x: v1 as f32, y: v[2] as i32 as f32 },
                v[3] as u32,
                None,
            )
            .is_some()),
        EE_CP_CENTER_TEMPLATE_RADIUS => {
            io.f[0] = crate::world::game_hooks::area_records().template_radius(v0 as u32);
            0
        }
        _ => 0,
    }
}
