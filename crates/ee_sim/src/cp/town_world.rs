//! The town host's bodies over the world (AI Thread cluster round 7; were EETown.cpp's, whole since player/tech round 7):
//! a building's facts (`EE_CP_TOWN_UNIT`), `IsTownUnit`, the patrol group's search, making, points and release, the
//! world's flags, the constructor. Absent from a test binary but [`town_unit_kind`].

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// What `IsTownUnit`'s first test reads of a unit and its class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TownUnit {
    pub has_tile: bool,
    pub family: u32,
    pub land_building: bool,
    pub category: u32,
    pub max_velocity: f32,
    pub wall: bool,
}

/// `IsTownUnit`'s first test: a placed, non-ambient, immobile land building (or category 0x13), no wall unless the
/// owner is human (`human` asked only for a wall, as the original's `||`).
pub(crate) fn town_unit_kind(u: &TownUnit, human: impl FnOnce() -> bool) -> bool {
    u.has_tile
        && u.family != 0x23
        && (u.land_building || u.category == 0x13)
        && u.max_velocity == 0.0
        && (!u.wall || human())
}

/// A packed tile (x in the high word, y in the low one) as two `long`s.
pub(crate) fn unpack(v: i64) -> (i32, i32) {
    ((v >> 32) as i32 as i32, v as i32 as i32)
}

#[cfg(not(test))]
pub(crate) use game::*;

#[cfg(not(test))]
pub(crate) mod game {
    use std::ffi::c_void;

    use super::super::town::{self, EeTownFields, TownIo};
    use super::*;
    use crate::units::patrol_group::{
        ee_units_pg_new, game_dereference, game_set_points, reference, set_town_patrol, EeUnitsPatrolGroup,
    };
    use crate::units::player_lists::{ee_units_lists_add, EE_UNITS_LISTS_PATROLS};
    use crate::world::{UnitView, WorldRead, WorldView};

    /// The town `town`'s record via `AreaTable`.
    fn with_world<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
        // SAFETY: simulation thread read
        let t = unsafe { WorldRead::begin() };
        f(&t)
    }

    fn fields(town: u64) -> *mut EeTownFields {
        crate::astar::objects::town_fields_ptr(town)
    }

    fn town_player(town: u64) -> u64 {
        // SAFETY: the bodies' live town
        unsafe { (*fields(town)).mPlayer as usize as u64 }
    }

    /// The town's patrol group (`mPatrolGroup`).
    fn patrol(town: u64) -> *mut EeUnitsPatrolGroup {
        // SAFETY: the bodies' live town
        unsafe { (*fields(town)).mPatrolGroup }
    }

    /// `mPatrolGroup = group`.
    fn set_patrol(town: u64, group: *mut EeUnitsPatrolGroup) {
        // SAFETY: the bodies' live town
        unsafe { (*fields(town)).mPatrolGroup = group };
    }

    /// Unit `unit`'s `GetTechTreeNode()`'s `mData->mKind` (its owner's tree's node of its class's technology; -1: no
    /// node).
    fn node_kind(unit: u64) -> i64 {
        let Some(id) = crate::world::game_hooks::with_world(|w| w.units().id_of_handle(unit)) else { return -1 };
        let Some((player, technology)) = with_world(|t| {
            let u = UnitView::of_id(t, id)?;
            Some((u.player().map_or(0, |p| p.handle()), u.class().map_or(0, |c| c.technology())))
        }) else {
            return -1;
        };
        use crate::tech::tree_objects as to;
        // SAFETY: the unit's live player and its tree
        let node = unsafe {
            to::tree_get(std::ptr::with_exposed_provenance_mut(to::player_tree(player as usize)), technology as i32)
        };
        // SAFETY: a live node of the tree, its data loaded
        if node.is_null() || unsafe { (*node).mData }.is_null() {
            return -1;
        }
        // SAFETY: as above
        unsafe { (*(*node).mData).mKind as i64 }
    }

    /// Unit `unit`'s `FindAreaTile(true, 1)` (the virtual: EEComplexUnit's for a complex unit, else EEUnit's).
    fn area_tile(unit: u64) -> (i32, i32) {
        let complex = crate::world::game_hooks::with_world(|w| {
            w.units()
                .get_by_handle(unit)
                .is_some_and(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
        });
        let what = if complex {
            crate::units::cu_world::EE_UNITS_CU_DO_FIND_AREA_TILE
        } else {
            crate::units::eu_body::EE_UNITS_EU_DO_FIND_AREA_TILE
        };
        let p = std::ptr::with_exposed_provenance_mut::<c_void>(unit as usize);
        // SAFETY: a live unit of the body's kind; x in the low word, y in the high one
        let v = unsafe {
            if complex {
                crate::units::cu_body::game::ee_units_cu_body(what, p, 1, 1, 0)
            } else {
                crate::units::eu_body::game::ee_units_eu_body(what, p, 1, 1, 0)
            }
        };
        (v as i32 as i32, (v >> 32) as i32 as i32)
    }

    /// Unit `unit`'s owner has a human player (`mPlayer->mHumanPlayer != NULL`).
    fn human_owner(unit: u64) -> bool {
        let Some(id) = crate::world::game_hooks::with_world(|w| w.units().id_of_handle(unit)) else { return false };
        with_world(|t| {
            UnitView::of_id(t, id).and_then(|u| u.player()).is_some_and(|p| !p.player().objects.mHumanPlayer.is_null())
        })
    }

    /// The operations below in Rust (`None`: the C++ host's).
    ///
    /// # Safety
    /// `town` the live `EETown*` (its `EEAIArea*`); `a` a live unit as the operation takes it.
    pub(crate) unsafe fn town_op(town: u64, op: i32, a: u64, io: &mut TownIo) -> Option<i64> {
        Some(match op {
            town::EE_CP_TOWN_UNIT => {
                let kind = node_kind(a);
                let (x, y) = area_tile(a);
                let id = crate::world::game_hooks::with_world(|w| w.units().id_of_handle(a))?;
                let (influence, is_wall, unit_type, player) = with_world(|t| {
                    let u = UnitView::of_id(t, id)?;
                    let c = u.class()?;
                    Some((
                        c.unit_class().fields.mInfluence,
                        c.wall(),
                        c.unit_type(),
                        u.player().map_or(0, |p| p.handle()),
                    ))
                })?;
                io.v[0] = influence as i64;
                io.v[1] = i64::from(kind == 4);
                io.v[2] = i64::from(is_wall);
                io.v[3] = unit_type as i64;
                io.v[4] = x as i64;
                io.v[5] = y as i64;
                io.v[6] = player as i64;
                0
            }
            town::EE_CP_TOWN_IS_TOWN_UNIT => i64::from(is_town_unit(a)),
            // the town's record (the town bodies' mock host answers these in the tests)
            town::EE_CP_TOWN_PLAYER => town_player(town) as i64,
            town::EE_CP_TOWN_HAS_PATROL => i64::from(!patrol(town).is_null()),
            town::EE_CP_TOWN_FIND_PATROL => {
                find_patrol(town);
                0
            }
            town::EE_CP_TOWN_NEW_PATROL => {
                let g = ee_units_pg_new();
                set_patrol(town, g);
                set_town_patrol(g as usize as u64, true);
                // mPlayer->AddPatrolGroup(mPatrolGroup)
                // SAFETY: the town's live owner and its lists
                unsafe {
                    let lists = (*crate::world::player_fields::objects_of(town_player(town))).mLists;
                    ee_units_lists_add(lists, EE_UNITS_LISTS_PATROLS, g as usize as u64);
                }
                0
            }
            town::EE_CP_TOWN_SET_PATROL => {
                // the patrol group's points (`io.v[0]`, `io.v[1]`: `U2DPoint<long>`s) for the owner
                let player = town_player(town);
                let id = with_world(|t| {
                    // SAFETY: the town's live owner
                    unsafe { crate::world::PlayerView::of(t, player) }.map_or(0, |p| p.id())
                });
                let n = io.v[1] as usize;
                let pairs: Vec<(i64, i64)> = if n == 0 {
                    Vec::new()
                } else {
                    // SAFETY: the caller's n (x, y) pairs of c_long
                    let raw = unsafe {
                        std::slice::from_raw_parts(std::ptr::with_exposed_provenance::<i32>(io.v[0] as usize), n * 2)
                    };
                    raw.chunks(2).map(|c| (c[0] as i64, c[1] as i64)).collect()
                };
                game_set_points(patrol(town) as usize as u64, &pairs, id);
                0
            }
            town::EE_CP_TOWN_FLAGS => with_world(|t| {
                WorldView::global(t).map_or(0, |w| i64::from(w.loading_saved_game()) | i64::from(w.clearing()) << 1)
            }),
            town::EE_CP_TOWN_DROP_PATROL => {
                let g = patrol(town);
                if !g.is_null() {
                    game_dereference(g as usize as u64);
                    set_patrol(town, std::ptr::null_mut());
                }
                0
            }
            _ => return None,
        })
    }

    /// `IsTownUnit`: a town's building (`town_unit_kind`) whose area tile is on the map and on a land continent.
    fn is_town_unit(unit: u64) -> bool {
        let Some(id) = crate::world::game_hooks::with_world(|w| w.units().id_of_handle(unit)) else { return false };
        let facts = with_world(|t| {
            UnitView::of_id(t, id).and_then(|u| {
                let c = u.class()?;
                let f = &c.unit_class().fields;
                Some(TownUnit {
                    has_tile: u.tile().is_some(),
                    family: c.family() as u32,
                    land_building: c.land_building(),
                    category: c.category() as u32,
                    max_velocity: f.mMaxVelocity,
                    wall: c.wall(),
                })
            })
        });
        let Some(facts) = facts else { return false };
        if !town_unit_kind(&facts, || human_owner(unit)) {
            return false;
        }
        let (x, y) = area_tile(unit);
        let Some(r) = crate::astar::world_view::cm() else { return false };
        // gMapWidth, gMapHeight: the continent manager's record's
        if !((x as u32) < r.width && (y as u32) < r.height) {
            return false;
        }
        let id = r.continent_id_at(x, y);
        if id == 0 {
            return false;
        }
        let c = r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize].get(id as usize).copied();
        match c {
            // SAFETY: the manager's live continent
            Some(c) if c != 0 => unsafe { crate::astar::cm_io::continent(c) }.category == 1,
            _ => false,
        }
    }

    /// `FindPatrolGroup` (0xac116): an own path point's group on a hull vertex, referenced.
    ///
    /// # Safety
    /// As [`town_op`].
    fn find_patrol(town: u64) {
        let player = town_player(town);
        let hull: Vec<(i64, i64)> = {
            let mut n = 0;
            // SAFETY: the town's area record and its n hull points
            unsafe {
                let points = crate::astar::area::ee_astar_area_hull_points(crate::astar::cm_io::area(town), &mut n);
                (0..n).map(|k| *points.add(k)).map(|p| (p.x as i64, p.y as i64)).collect()
            }
        };
        for (x, y) in hull {
            if !patrol(town).is_null() {
                break;
            }
            let Some(found): Option<Vec<u64>> = with_world(|t| {
                let tile = WorldView::global(t).and_then(|w| w.map()).and_then(|m| m.tile(x, y))?;
                Some(
                    tile.units()
                        .flatten()
                        .filter(|u| {
                            u.class().is_some_and(|c| c.unit_type() == 0xdf)
                                && u.player().map_or(0, |p| p.handle()) == player
                        })
                        .map(|u| u.complex_unit().map_or(0, |c| c.patrol_group_handle()))
                        .collect(),
                )
            }) else {
                continue;
            };
            for g in found {
                if !patrol(town).is_null() {
                    break;
                }
                if g != 0 {
                    let g = std::ptr::with_exposed_provenance_mut::<EeUnitsPatrolGroup>(g as usize);
                    set_patrol(town, g);
                    reference(g as usize as u64);
                }
            }
        }
    }

    /// `EETown(player, id)`'s body after its members (`mPlayer`, `mPatrolGroup` NULL): the id, the area's kind, `Reset`.
    ///
    /// # Safety
    /// `town` the `EETown*` being made, `area` its `EEAIArea*`, `f` its record.
    pub unsafe fn ee_cp_town_construct(town: *mut c_void, area: *mut c_void, f: *mut EeTownFields, id: i32) {
        // SAFETY: the caller's contract
        unsafe {
            (*f).mTownID = id;
            crate::astar::cm_io::area(area as u64).area_type = 5; // kAIAreaTown
            super::super::town_game::reset(town, area, f);
        }
    }

    /// `EETown::IsTownUnit`.
    ///
    /// # Safety
    /// `unit` a live `EEUnit*`.
    pub unsafe fn ee_cp_town_is_town_unit(unit: u64) -> bool {
        is_town_unit(unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_town_unit_is_an_immobile_building_and_a_wall_only_for_humans() {
        let b =
            TownUnit { has_tile: true, family: 1, land_building: true, category: 1, max_velocity: 0.0, wall: false };
        assert!(town_unit_kind(&b, || unreachable!()));
        assert!(town_unit_kind(&TownUnit { land_building: false, category: 0x13, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { land_building: false, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { family: 0x23, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { max_velocity: 1.0, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { has_tile: false, ..b }, || unreachable!()));
        assert!(town_unit_kind(&TownUnit { wall: true, ..b }, || true));
        assert!(!town_unit_kind(&TownUnit { wall: true, ..b }, || false));
    }

    #[test]
    fn a_packed_tile_unpacks_signed() {
        let v = ((-3i64 as u32 as i64) << 32) | (7u32 as i64);
        assert_eq!(unpack(v), (-3, 7));
    }
}
