//! The Create Units effect (`EESMEffect::CreateUnits`): how many units an object's effect makes and for whom. A
//! dynamic object, or one with no units that does not pick on the map, creates a random count (its minimum to its
//! maximum) of a picked class for one chosen owner each; otherwise each of its units is copied once for the first
//! existing unit's player. The input list and player buckets are borrowed only up to placement.

use crate::scenario::condition::choose_player_recorded;
use crate::scenario::fields::EeScenarioObjectFields;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
#[cfg(not(test))]
use crate::scenario::kinds::{ClassAttribute, UnitAttribute};
#[cfg(not(test))]
use crate::tech_tree_ids::EETechKind;

#[derive(Clone, Copy)]
pub(super) struct Source {
    pub player: i32,
    pub class: i32,
    pub alive: bool,
}

#[derive(Debug, PartialEq)]
pub(super) struct CopyUnit {
    pub index: u32,
    pub player: i32,
    pub class: i32,
}

/// A placement may change the object or its units. Keep the original
/// bound, but find the first existing owner again on each resume.
struct Copies {
    next: usize,
    count: usize,
}

impl Copies {
    fn next(&mut self, members: impl Iterator<Item = Option<Source>>) -> Option<CopyUnit> {
        let mut entries = members.take(self.count).enumerate();
        let (first, source) = entries.find_map(|(i, unit)| Some((i, unit?)))?;
        let (index, class) = if first >= self.next && source.alive {
            (first, source.class)
        } else {
            let skip = self.next.saturating_sub(first + 1);
            entries.skip(skip).find_map(|(index, member)| {
                let member = member?;
                member.alive.then_some((index, member.class))
            })?
        };
        self.next = index + 1;
        Some(CopyUnit { index: index as u32, player: source.player, class })
    }
}

pub(super) enum Step {
    Create { index: u32, fields: EeScenarioObjectFields },
    Copy(CopyUnit),
}

pub(super) struct Creation {
    effect: crate::ids::ScenarioElementId,
    source: Option<(crate::ids::ScenarioElementId, u32, Copies)>,
}

fn creates(f: &EeScenarioObjectFields, count: usize) -> bool {
    !f.mIsSelectOnMap && (count == 0 || f.mIsDynamic)
}

/// Both the cached tiles and a refresh after a draw must be safe for
/// ground projection. A partial restore can have a grid without its mesh.
#[cfg(not(test))]
pub(super) fn installed_rectangle(map: &crate::world::Map, area: &super::elements::EESMArea) -> bool {
    let a = &area.mFields;
    if a.is_unset() || a.is_off_map() || a.mSelectMode != 0 || map.terrain.tile_row_count() == 0 {
        return false;
    }
    let rect = &a.mRect;
    if ![rect.mLeft, rect.mTop, rect.mRight, rect.mBottom].into_iter().all(|v| (0.0..=map.size() as f32).contains(&v)) {
        return false;
    }
    rectangle_tiles(area, |x, y| {
        map.tile(i64::from(x), i64::from(y)).is_none() || map.terrain.is_valid_tile(x as u32, y as u32)
    })
}

#[cfg(not(test))]
fn rectangle_tiles(area: &super::elements::EESMArea, valid: impl Fn(i32, i32) -> bool) -> bool {
    use crate::world::unit_arrays::VecMember;
    let rect = &area.mFields.mRect;
    area.mTiles.as_slice().iter().all(|p| valid(p.mX, p.mY))
        && (super::ftol(rect.mLeft)..=super::ftol(rect.mRight))
            .all(|x| (super::ftol(rect.mTop)..=super::ftol(rect.mBottom)).all(|y| valid(x, y)))
}

/// Validate both the current cache and the source the placement loop
/// will use if that cache expires. Read the sparse set directly to leave
/// the recorded GetContinentTiles query at its original execution point.
#[cfg(not(test))]
fn installed_continent(
    world: &crate::World,
    map: &crate::world::Map,
    area: &super::elements::EESMArea,
    continents: Option<&crate::astar::cm::EeAStarCmRecord>,
) -> bool {
    use crate::astar::{area_ops::GeometryCapture, continent_grid::TilePoint, sparse::PointList};
    use crate::world::unit_arrays::VecMember;
    let f = &area.mFields;
    let Some(grid) = continents.or_else(|| crate::units::rec::order_terrain(world)) else { return false };
    if f.is_unset() || f.is_off_map() || i64::from(grid.width) != map.size() || i64::from(grid.height) != map.size() {
        return false;
    }
    let anchor = TilePoint { x: f.mAnchor.mX, y: f.mAnchor.mY };
    let id = grid.continent_id_with_capture(world, anchor, GeometryCapture::Suppressed);
    let Some(continent) = world.areas().continent(grid.continent_of_id(id)) else { return false };
    let tiles = &continent.base.tiles.set;
    if !tiles.contains(anchor) {
        return false;
    }
    let valid = |x: i32, y: i32| {
        map.tile(i64::from(x), i64::from(y)).is_some() && map.terrain.is_valid_tile(x as u32, y as u32)
    };
    if !area.mTiles.as_slice().iter().all(|p| valid(p.mX, p.mY)) {
        return false;
    }
    let mut points = Vec::new();
    tiles.points(PointList::All(1), &mut points);
    points.into_iter().all(|p| valid(p.x, p.y))
}

/// Rebuilding a dynamic selector can shuffle its results. Check the entire
/// candidate set without consuming the draw. Multiple spawns may only use
/// a fixed selection, so a newly created unit cannot extend the search.
#[cfg(not(test))]
fn installed_near(
    world: &crate::World,
    map: &crate::world::Map,
    records: &super::world_views::ScenarioRecords<'_>,
    f: &EeScenarioObjectFields,
    sim_world: &crate::World,
) -> bool {
    let lists = records.lists();
    let Some(source) = lists.object(f.mNearObject as usize) else { return false };
    let anchor = &source.mFields;
    if !matches!(f.mNearMode, 0 | 2)
        || anchor.mNearCheck != 0
        || anchor.mParent != 0
        || (!anchor.mIsSelectOnMap && f.mMaxCount > 1)
        || map.terrain.tile_row_count() == 0
    {
        return false;
    }
    let mut geometry = super::area::Geography::new(world, None);
    geometry.capture = crate::astar::area_ops::GeometryCapture::Suppressed;
    if !super::trigger_members::supported_object(&lists, &geometry, f.mNearObject) {
        return false;
    }
    let members = if anchor.mSelectedByCheck != 0 && !source.mUnits.items.is_empty() {
        source.mUnits.items.clone()
    } else {
        let Some(candidates) = records.rebuild_candidates(f.mNearObject, &mut geometry, sim_world) else {
            return false;
        };
        candidates.members
    };
    members.into_iter().all(|id| valid_source(map, super::world_views::placement_source(world, None, id, f.mNearMode)))
}

#[cfg(not(test))]
fn valid_source(map: &crate::world::Map, source: super::placement::PlacementSource) -> bool {
    use super::placement::PlacementSource;
    let valid = |x: i32, y: i32| {
        map.tile(i64::from(x), i64::from(y)).is_none() || map.terrain.is_valid_tile(x as u32, y as u32)
    };
    let inside = |v: i32| (0..map.size()).contains(&i64::from(v));
    match source {
        PlacementSource::Reuse => true,
        PlacementSource::Radius(x, y, radius)
            if inside(x) && inside(y) && (0.0..=map.size() as f32).contains(&radius) =>
        {
            let mut tiles = Vec::new();
            crate::units::uu_tiles::tiles_near_point(x as f32, y as f32, radius, &mut tiles);
            tiles.into_iter().all(|[x, y]| valid(x, y))
        }
        PlacementSource::Adjacent(x, y, size)
            if inside(x) && inside(y) && size > 0 && i64::from(size) <= map.size() =>
        {
            // Corners can be closed by walls. Include all four, since the
            // actual wall check happens later in the recorded placement pass.
            (x - 1..=x + size).all(|i| valid(i, y - 1) && valid(i, y + size))
                && (y..y + size).all(|j| valid(x - 1, j) && valid(x + size, j))
        }
        _ => false,
    }
}

/// Nature mines and bushes use the simple unit constructor, which copies
/// the class resource fields before ChangeUnit applies an optional amount.
/// Trees would additionally need forest membership maintenance.
#[cfg(not(test))]
fn installed_resource(world: &crate::World, class: &crate::world::UnitClass, f: &EeScenarioObjectFields) -> bool {
    use crate::game_ids::EEResourceType::{kResourceFood, kResourceGold, kResourceStone};
    const RESOURCE_FAMILY: u32 = 1;
    const STONE_MINE: u32 = ee_data::known::unit::RES_STONE_MINE as u32;
    const GOLD_MINE: u32 = ee_data::known::unit::RES_GOLD_MINE as u32;
    let c = &class.fields;
    let kind = match c.mUnitType {
        STONE_MINE => kResourceStone,
        GOLD_MINE => kResourceGold,
        id if id == crate::unit_ids::EEUnitTypeID::kUnitTypeResForageBush as u32 => kResourceFood,
        _ => return false,
    };
    if f.mOwner != 0
        || c.mIsComplex != 0
        || c.mDomains != 0
        || c.mTileSize != 1
        || c.mFamily != RESOURCE_FAMILY
        || c.mIsTree
        || c.mIsWall
        || !c.mBlocksTile
        || c.mResourceType != kind as i32
        || c.mResourceAmount <= 0
        || !crate::astar::cm_unit::supports_blocking_buildings(world)
    {
        return false;
    }
    if f.mHasAttributeCheck != 0
        && !(c.mUnitType == STONE_MINE
            && UnitAttribute::from_number(f.mAttribute) == Some(UnitAttribute::Resource(kResourceStone))
            && exact_amount(f))
    {
        return false;
    }
    let Some(id) = crate::ids::PlayerId::from_index(0) else { return false };
    world.player(id).is_some_and(|p| installed_roster(world, id, p, f.mMaxCount) && installed_class(world, p, class))
}

#[cfg(not(test))]
fn exact_amount(f: &EeScenarioObjectFields) -> bool {
    f.mHasAttributeCheck == 1
        && !f.mIsAttributePercent
        && f.mAttributeMin == f.mAttributeMax
        && f.mAttributeMax <= i32::MAX as u32
}

/// Copying uses the first existing member's owner and each live member's
/// class. The two campaign selections use a single seat. A retired ID is
/// safe to skip, but an unissued ID could become a source during creation.
#[cfg(not(test))]
fn installed_copies(world: &crate::World, members: &[u32]) -> bool {
    use crate::ids::SavedUnitId;
    use crate::unit_ids::{EEUnitCategory::kUnitCategoryLand, EEUnitMovementFlag::kMovementLand};
    let Some(id) = members.first().and_then(|&raw| SavedUnitId::new(raw).player()) else { return false };
    let Some(player) = world.player(id) else { return false };
    let mut count = 0u32;
    for &raw in members {
        let saved = SavedUnitId::new(raw);
        if raw == 0 || saved.player() != Some(id) || saved.sequence() >= player.rts.mNextUniqueID {
            return false;
        }
        let Some(unit) = crate::units::player_units::player_unit_in(world, player.handle(), raw) else {
            continue;
        };
        if unit.rts.mPlayer != Some(id) || unit.rts.mUnitID != raw {
            return false;
        }
        if unit.unit.mHitPoints <= 0 {
            continue;
        }
        let Some(class) = unit.unit.mUnitClass.and_then(|key| world.class(key)) else { return false };
        let c = &class.fields;
        if c.mCategory != kUnitCategoryLand as u32
            || c.mDomains != kMovementLand as u8
            || c.mIsComplex != 1
            || c.mTileSize != 1
            || class.id().index() != c.mUnitType as usize
            || world.units().key_of_opt(unit.unit.mComplexUnit) != unit.key()
            || !installed_class(world, player, class)
        {
            return false;
        }
        count += 1;
    }
    count != 0 && installed_roster(world, id, player, count)
}

/// The count draw precedes placement. Validate the full construction path
/// before consuming it, including the owner's upgrade and roster tables.
/// Land units may also use a continent or an existing object as the search region.
#[cfg(not(test))]
pub(super) fn installed_creation(
    world: &crate::World,
    trigger: super::trigger_members::OfflineTrigger,
    object: &super::elements::EESMObject,
    continents: Option<&crate::astar::cm::EeAStarCmRecord>,
    sim_world: &crate::World,
) -> bool {
    use crate::unit_ids::{
        EEUnitCategory as Category,
        EEUnitFamily::kUnitFamilyAmbient,
        EEUnitMovementFlag::{kMovementAir, kMovementLand, kMovementSea, kMovementSpace},
    };

    let f = &object.mFields;
    if f.mParent != 0 || !crate::units::rec::standalone_orders(world) {
        return false;
    }
    let Some(map) = world.map() else { return false };
    let records = super::world_views::ScenarioRecords::installed(world, trigger);
    let lists = records.lists();
    let area = lists.area(f.mArea as usize);
    if !creates(f, object.mUnits.items.len()) {
        return f.mIsSelectOnMap
            && f.mInAreaCheck == 1
            && f.mNearCheck == 0
            && f.mHasAttributeCheck == 0
            && area.is_some_and(|a| installed_rectangle(map, a))
            && installed_copies(world, &object.mUnits.items);
    }
    if f.mClass == 0 || f.mMinCount > f.mMaxCount {
        return false;
    }
    let Some(class) = world.unit_classes().at(f.mClass as usize) else { return false };
    let c = &class.fields;
    if c.mUnitType != f.mClass {
        return false;
    }
    if c.mCategory == Category::kUnitCategoryResource as u32 {
        return f.mInAreaCheck == 1
            && f.mNearCheck == 0
            && area.is_some_and(|a| installed_rectangle(map, a))
            && installed_resource(world, class, f);
    }
    // A placed unit goes through ChangeUnit, even for Range+ (a class
    // attribute). Keep the amount draw and the live no-op on this unit.
    if f.mHasAttributeCheck != 0
        && !(UnitAttribute::from_number(f.mAttribute) == Some(UnitAttribute::Bonus(ClassAttribute::Range))
            && exact_amount(f))
    {
        return false;
    }
    // Flags and flares are stationary ambient buildings. They go through
    // the building initializer, while the land classes use base placement.
    let marker = c.mCategory == Category::kUnitCategoryBuilding as u32
        && c.mFamily == kUnitFamilyAmbient as u32
        && c.mDomains == 0;
    let land = c.mDomains == kMovementLand as u8
        && [
            Category::kUnitCategoryLand,
            Category::kUnitCategoryLandCitizen,
            Category::kUnitCategoryLandPriest,
            Category::kUnitCategoryLandTransport,
            Category::kUnitCategoryLandMilitaryHero,
        ]
        .iter()
        .any(|category| *category as u32 == c.mCategory);
    // Area zero is the built-in Off Map sentinel on loaded campaigns.
    // Require its actual coordinates, since an installed manager may have
    // an ordinary rectangle at index zero instead. Without an area filter
    // the live search still runs but has no placement candidates.
    let off_map = area.is_some_and(|a| {
        let anchor = &a.mFields.mAnchor;
        f.mArea == 0 && anchor.mX == super::area_fields::NO_TILE && anchor.mY == super::area_fields::NO_TILE
    });
    let supported = match (f.mInAreaCheck, f.mNearCheck, area) {
        (1, 0, _) if off_map => land,
        (0, 0, _) if off_map => marker,
        (1, 0, Some(a)) if a.mFields.mSelectMode == 1 => land && installed_continent(world, map, a, continents),
        (1, 0, Some(a)) => installed_rectangle(map, a),
        (0, 1, _) => land && installed_near(world, map, &records, f, sim_world),
        _ => false,
    };
    if !supported {
        return false;
    }
    // Surface ships use the existing water-plane constructor. Submarines
    // need a separate seabed search and naval buildings need a footprint.
    let ship = c.mDomains == kMovementSea as u8
        && (c.mCategory == Category::kUnitCategoryNaval as u32
            || c.mCategory == Category::kUnitCategoryNavalTransport as u32);
    // Earth maps assign planet 1. On space maps the aircraft initializer
    // also needs the continent grid for the destination.
    let plane = c.mCategory == Category::kUnitCategoryAirplane as u32;
    let air = c.mDomains == kMovementAir as u8
        && (plane
            || c.mCategory == Category::kUnitCategoryHelicopter as u32
            || c.mCategory == Category::kUnitCategoryHelicopterTransport as u32);
    if air
        && map.terrain.is_space_map()
        && !area.is_some_and(|a| {
            rectangle_tiles(a, |x, y| {
                map.tile(i64::from(x), i64::from(y)).is_none()
                    || crate::units::uu_cloak::planet_available(world, [x, y])
            })
        })
    {
        return false;
    }
    // Spacecraft use the base tile constructor even on a space map. Only
    // the planet fighter runs the landable initializer and charges ATC.
    let fighter = c.mCategory == Category::kUnitCategoryPlanetSpaceship as u32;
    let space = c.mDomains == kMovementSpace as u8
        && (fighter
            || c.mCategory == Category::kUnitCategorySpaceship as u32
            || c.mCategory == Category::kUnitCategorySpaceTransport as u32);
    if c.mIsComplex != 1 {
        return false;
    }
    use super::condition::{PlayerChoice, PlayerSelector};
    let owner = (f.mOwner as i32).into();
    let slot = match owner {
        PlayerSelector::Seat(slot) => slot,
        PlayerSelector::Nature if land && c.mFamily == crate::unit_ids::EEUnitFamily::kUnitFamilyAnimal as u32 => 0,
        PlayerSelector::ByController { human: true, random: true } if marker && c.mTileSize == 1 => {
            // A controller shuffle occurs once per spawn. Every eligible
            // player must be able to receive the entire possible count.
            let slots = PlayerChoice::installed_slots(world, owner);
            return !slots.is_empty()
                && slots.into_iter().all(|slot| {
                    let Some(id) = crate::ids::PlayerId::from_index(slot as usize) else { return false };
                    world.player(id).is_some_and(|p| {
                        installed_roster(world, id, p, f.mMaxCount) && installed_class(world, p, class)
                    })
                });
        }
        _ => return false,
    };
    let Some(id) = crate::ids::PlayerId::from_index(slot as usize) else { return false };
    let Some(player) = world.player(id) else { return false };
    if c.mCategory == Category::kUnitCategoryBuilding as u32 && !marker {
        if !area.is_some_and(|a| installed_building(world, player, class, a)) {
            return false;
        }
    } else if c.mTileSize != 1 || !(land || marker || ship || air || space) {
        return false;
    }
    // Landable aircraft debit their owner's matching air traffic controller
    // during initialization. Reject missing or stale controllers before RNG.
    if plane || fighter {
        let Some(index) = usize::try_from(c.mAirTrafficType).ok().and_then(|n| n.checked_sub(1)) else { return false };
        let Some(&Some(control)) = player.objects.mAirTraffic.get(index) else { return false };
        if world.atcs().get(control).is_none() {
            return false;
        }
    }
    installed_roster(world, id, player, f.mMaxCount) && installed_class(world, player, class)
}

/// Building placement probes the entire footprint *before* checking that
/// its far corner is in the candidate list. Include the terrain fringe even
/// for origins which will ultimately fail that check. LevelGround also reads
/// the last row and column of mesh vertices.
#[cfg(not(test))]
fn installed_building(
    world: &crate::World,
    player: &crate::world::Player,
    class: &crate::world::UnitClass,
    area: &super::elements::EESMArea,
) -> bool {
    use crate::unit_ids::{
        EEUnitFamily::{kUnitFamilyBuilding, kUnitFamilyTowers},
        EEUnitMovementFlag::kMovementLand,
        EEUnitTypeID::*,
    };
    const TEMPLE_OF_ZEUS: u32 = ee_data::known::unit::W_TEMPLE_OF_ZEUS as u32;
    const IWO_JIMA_HILLTOP: u32 = ee_data::known::unit::IWO_JIMA_HILLTOP as u32;
    let c = &class.fields;
    if !crate::astar::cm_unit::supports_blocking_buildings(world) {
        return false;
    }
    let tower = c.mUnitType == kUnitTypeGuardTowerBronze as u32;
    let wonder = c.mUnitType == TEMPLE_OF_ZEUS;
    let hill = c.mUnitType == IWO_JIMA_HILLTOP;
    let ordinary = [
        kUnitTypeBarracks,
        kUnitTypeTownCenter,
        kUnitTypeDock,
        kUnitTypeArcheryRange,
        kUnitTypeHospital,
        kUnitTypeSiegeFactory,
        kUnitTypeStable,
        kUnitTypeCyberFactory,
    ]
    .iter()
    .any(|kind| *kind as u32 == c.mUnitType);
    let size = if ordinary {
        2
    } else if wonder {
        4
    } else if tower || hill {
        1
    } else {
        return false;
    };
    let family = if tower { kUnitFamilyTowers } else { kUnitFamilyBuilding };
    if c.mTileSize != size
        || c.mFamily != family as u32
        || c.mIsTower != tower
        || c.mDomains != if tower { kMovementLand as u8 } else { 0 }
        || !c.mIsLandBuildingClass
        || !c.mBlocksTile
        || c.mIsWall
        || c.mAirTrafficType != 0
    {
        return false;
    }
    if hill {
        if c.mTechnology != 100_000 {
            return false;
        }
    } else {
        let node = player
            .objects
            .mTechnologies
            .and_then(|tree| world.tech().tree_get(tree, c.mTechnology))
            .and_then(|node| world.tech().node_data(node));
        if node.is_none_or(|data| {
            data.fields.kind() != Some(if wonder { EETechKind::kTechKindWonder } else { EETechKind::kTechKindUnit })
        }) {
            return false;
        }
    }
    if wonder
        && (c.mWonderBonus != 6 || crate::app::unit_sets::set_handle_in(world, c.mWonderUnitSet as usize).is_none())
    {
        return false;
    }
    let Some(map) = world.map() else { return false };
    rectangle_tiles(area, |x, y| {
        if map.tile(i64::from(x), i64::from(y)).is_none() {
            return true;
        }
        (x..x + size).all(|tx| {
            (y..y + size).all(|ty| {
                if map.tile(i64::from(tx), i64::from(ty)).is_none() {
                    return true;
                }
                let (x, y) = (tx as u32, ty as u32);
                map.terrain.is_valid_tile(x, y)
                    && map.terrain.is_valid_point(x, y)
                    && map.terrain.is_valid_point(x + 1, y)
                    && map.terrain.is_valid_point(x, y + 1)
                    && map.terrain.is_valid_point(x + 1, y + 1)
            })
        })
    })
}

#[cfg(not(test))]
pub(crate) fn installed_class(
    world: &crate::World,
    player: &crate::world::Player,
    class: &crate::world::UnitClass,
) -> bool {
    if super::placement_effects::CreationView::new(world).is_wall(player.handle(), Some(class.as_handle())) {
        return false;
    }
    player
        .objects
        .upgrades
        .get(class.id().index())
        .and_then(|&key| world.upgrade(key))
        .is_some_and(|upgrade| upgrade.class_id() == Some(class.id()) && upgrade.fields.mMaxHitPoints > 0)
}

#[cfg(not(test))]
pub(crate) fn installed_roster(
    world: &crate::World,
    id: crate::ids::PlayerId,
    player: &crate::world::Player,
    count: u32,
) -> bool {
    let Some(pending) = player.lists.as_deref() else { return false };
    if player.rts.mPlayerID != id.index() as u32 || player.group_lists.is_none() || !pending.pending.is_empty() {
        return false;
    }
    // Registering a pending unit checks capitol permissions even when
    // the unit itself is not a citizen.
    let citizen = crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
    if player
        .objects
        .mTechnologies
        .and_then(|tree| world.tech().tree_get(tree, citizen))
        .and_then(|node| world.tech().node_data(node))
        .is_none()
    {
        return false;
    }
    // Registration consumes the low 24 bits of the saved unit ID. Reject
    // an incomplete restore rather than overwriting an existing bucket.
    let start = player.rts.mNextUniqueID;
    let Some(end) = start.checked_add(count).filter(|&end| end <= 0x100_0000) else { return false };
    (start..end).all(|next| {
        let saved = crate::ids::SavedUnitId::from_parts(id, next);
        crate::units::player_units::player_unit_in(world, player.handle(), saved.raw()).is_none()
    })
}

/// Area patrols create at most two path-point units per moving seat.
/// The leader's owner registers the route. Reject split ownership before
/// the group is detached or the area destination is drawn.
#[cfg(not(test))]
pub(super) fn installed_patrol(world: &crate::World, seat: crate::ids::PlayerId, leader: &crate::world::Unit) -> bool {
    let Some(map) = world.map() else { return false };
    let (x, y) = (leader.rts.mTileX, leader.rts.mTileY);
    leader.rts.mPlayer == Some(seat)
        && map.tile(i64::from(x), i64::from(y)).is_some()
        && map.terrain.is_valid_tile(x as u32, y as u32)
        && installed_path_points(world, seat, 2)
}

/// Route edits create actual path-point units. Check the entire order's
/// class, player and ID capacity before dispatching its first point.
#[cfg(not(test))]
pub(crate) fn installed_path_points(world: &crate::World, seat: crate::ids::PlayerId, count: u32) -> bool {
    use crate::unit_ids::{EEUnitCategory::kUnitCategoryAmbient, EEUnitTypeID::kUnitTypePathPoint};
    if !crate::units::rec::standalone_orders(world) {
        return false;
    }
    let Some(owner) = world.player(seat) else { return false };
    let Some(class) = world.unit_classes().at(kUnitTypePathPoint as usize) else { return false };
    class.fields.mUnitType == kUnitTypePathPoint as u32
        && class.fields.mCategory == kUnitCategoryAmbient as u32
        && class.fields.mTileSize == 1
        && installed_class(world, owner, class)
        && installed_roster(world, seat, owner, count)
}

/// A conversion builds a replacement, then swaps its references during
/// physics flush. Check every selected unit before detaching any groups.
#[cfg(not(test))]
pub(super) fn installed_conversion(world: &crate::World, candidates: &[u32], selector: u32) -> bool {
    use crate::unit_ids::{
        EEUnitCategory as Category,
        EEUnitFamily::{kUnitFamilyAmbient, kUnitFamilyBuilding},
        EEUnitMovementFlag::{kMovementLand, kMovementSea},
    };
    if !crate::units::rec::standalone_orders(world) {
        return false;
    }
    let super::condition::PlayerSelector::Seat(slot) = (selector as i32).into() else { return false };
    let Some(id) = crate::ids::PlayerId::from_index(slot as usize) else { return false };
    let Some(player) = world.player(id) else { return false };
    let Some(map) = world.map() else { return false };
    // The swap notice reaches every computer, including nonparticipants.
    if world.players().any(|(seat, p)| seat.index() != 0 && p.is_computer() && p.computer().is_none()) {
        return false;
    }
    let mut seen = std::collections::BTreeSet::new();
    for &saved in candidates {
        let source = super::unit_views::SavedUnit::resolve(world, saved);
        let Some(unit) = world.units().get_by_handle(source.handle) else { continue };
        if unit.unit.mHitPoints <= 0 {
            continue;
        }
        let Some(slot) = unit.rts.mPlayer else { return false };
        let Some(from) = world.player(slot) else { return false };
        let Some(tile) = unit.rts.mTile else { return false };
        let Some(class) = unit.unit.mUnitClass.and_then(|key| world.class(key)) else { return false };
        let c = &class.fields;
        if slot == id
            || !seen.insert(saved)
            || unit.rts.mUnitID != saved
            || crate::ids::SavedUnitId::new(saved).player() != Some(slot)
            || unit.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
            || unit.unit.mComplexUnit.and_then(|id| world.units().key_of(id)) != source.handle
            || !unit.rts.mIsValid
            || unit.rts.mIsQueuedForDelete
            || unit.complex.mPreviousPart.is_some()
            || unit.complex.mNextPart.is_some()
            || unit.complex.mIsFoundation
            || unit.complex.mContainer.is_some()
            || !unit.complex.mCargo.is_empty()
            || !unit.complex.mHeldUnits.is_empty()
        {
            return false;
        }
        // Campaign flares are stationary decorations with the building
        // initializer. They can share a tile while the old ID awaits flush.
        let flare = c.mCategory == Category::kUnitCategoryBuilding as u32
            && c.mFamily == kUnitFamilyAmbient as u32
            && c.mDomains == 0
            && c.mIsDecoration
            && !c.mBlocksTile;
        // Citizens, priests and military heroes use the same single-tile
        // land copy. The recipient must still keep the source class below.
        let land = c.mDomains == kMovementLand as u8
            && [
                Category::kUnitCategoryLand,
                Category::kUnitCategoryLandCitizen,
                Category::kUnitCategoryLandPriest,
                Category::kUnitCategoryLandMilitaryHero,
            ]
            .iter()
            .any(|category| *category as u32 == c.mCategory);
        // Surface ships occupy their own tile and copy their water-plane
        // pose. Submerged vessels need a separate seabed search.
        let ship = c.mDomains == kMovementSea as u8
            && (c.mCategory == Category::kUnitCategoryNaval as u32
                || c.mCategory == Category::kUnitCategoryNavalTransport as u32);
        // A completed building is rebuilt on the same footprint before the
        // source is removed. Air bases and production in flight need more
        // than an empty replacement queue and a matching class.
        let building = c.mCategory == Category::kUnitCategoryBuilding as u32
            && c.mFamily == kUnitFamilyBuilding as u32
            && c.mDomains == 0
            && c.mTileSize == 2
            && c.mIsLandBuildingClass
            && c.mBlocksTile
            && !c.mIsDecoration
            && c.mAirTrafficType == 0
            && c.mTransportCapacity == 0
            && unit.complex.mIsBuilt
            && unit.complex.mBuildQueue.is_empty()
            && unit.complex.mCitizenBuildQueue.is_empty()
            // Removing the original locates its town via the continent grid.
            && crate::astar::world_view::search_terrain(world).is_some()
            && crate::astar::cm_unit::supports_blocking_buildings(world)
            // The completion and removal callbacks must see ordinary
            // building nodes on both sides, never a wall or a wonder.
            && [from, player].iter().all(|owner| {
                owner.objects.mTechnologies
                    .and_then(|tree| world.tech().tree_get(tree, c.mTechnology))
                    .and_then(|node| world.tech().node_data(node))
                    .is_some_and(|node| node.fields.kind() == Some(EETechKind::kTechKindUnit))
            });
        let [x, y] = [i32::from(tile.x), i32::from(tile.y)];
        // Copy scales health by the two player upgrades. The conversion
        // damage calculation also needs the current unit's linked stats.
        if !(building || ((land || flare || ship) && c.mTileSize == 1))
            || c.mIsComplex != 1
            || class.id().index() != c.mUnitType as usize
            || unit.rts.mTileX != x
            || unit.rts.mTileY != y
            || !crate::units::uu_world::footprint_order([x, y], c.mTileSize).all(|[tx, ty]| {
                map.terrain.is_valid_tile(tx as u32, ty as u32)
                    && map.tile(tx.into(), ty.into()).zip(unit.key()).is_some_and(|(tile, key)| {
                        // A second occupant could trigger displacement during completion.
                        if building {
                            tile.units() == [key]
                        } else {
                            tile.has_unit(key)
                        }
                    })
            })
            || (ship && !map.terrain.is_water_tile(tile.x.into(), tile.y.into()))
            || !installed_roster(world, slot, from, 0)
            || !installed_class(world, from, class)
            || unit.unit.mStats.map(|key| key.raw_u64()) != from.objects.upgrades.get(class.id().index()).copied()
            || !installed_class(world, player, class)
            || !crate::units::uu_body::keeps_conversion_class(world, player, class)
        {
            return false;
        }
    }
    installed_roster(world, id, player, seen.len() as u32)
}

impl Creation {
    pub(super) fn new(effect: crate::ids::ScenarioElementId) -> Self {
        Self { effect, source: None }
    }

    pub(super) fn advance(
        &mut self,
        records: &super::world_views::ScenarioRecords<'_>,
    ) -> Option<(crate::ids::ScenarioElementId, Step)> {
        let lists = records.current_lists();
        if self.source.is_none() {
            let index = lists.by_id(self.effect)?.as_effect()?.mFields.mObject;
            let object = *lists.list(super::lists::ScenarioElementKind::Objects).get(index as usize)?;
            let obj = lists.object_by_id(object).expect("live object");
            let count = obj.mUnits.items.len();
            if creates(&obj.mFields, count) {
                return Some((object, Step::Create { index, fields: obj.mFields }));
            }
            self.source = Some((object, index, Copies { next: 0, count }));
        }
        let (object, index, scan) = self.source.as_mut()?;
        if scan.next >= scan.count {
            return None;
        }
        let members = &lists.object(*index as usize).expect("live object").mUnits.items;
        let copy = scan.next(members.iter().map(|&id| records.copy_source(id)))?;
        records.copy_player(copy.player).then_some((*object, Step::Copy(copy)))
    }
}

pub(super) fn create_new<H: Host + super::object_effects::ObjectEffects>(
    h: &mut H,
    object: u32,
    f: &EeScenarioObjectFields,
    sim_world: &mut crate::World,
) {
    let count = h.read(ScenarioRead::Random(f.mMinCount as i32, f.mMaxCount as i32), sim_world) as u32;
    for _ in 0..count {
        for player in choose_player_recorded(h, f.mOwner as i32, true, true, sim_world).1 {
            if h.read(ScenarioRead::PlayerExists(player), sim_world) == 0 {
                continue;
            }
            let Some(unit_type) = h.pick_object_class(object, sim_world) else { continue };
            if h.read(ScenarioRead::ClassExists(unit_type as i32), sim_world) != 0 {
                h.create_unit(player, unit_type as i32, sim_world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Units by id: (flags, class type, player); the object's list; players 1..=3 exist; the log of the draws, picks
    /// and writes.
    struct World {
        units: Vec<(Option<bool>, i64, i64)>,
        list: Vec<i32>,
        picks: Vec<i64>,
        log: Vec<String>,
    }

    impl Host for World {
        fn record(&mut self, op: super::super::effect_trace::Trace, _: &[i64]) -> i64 {
            assert_eq!(op, super::super::effect_trace::Trace::ObjectPick);
            self.picks.remove(0)
        }
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            match op {
                ScenarioRead::Random(a, b) => {
                    self.log.push(format!("random {a} {b}"));
                    b as i64
                }
                ScenarioRead::NumPlayers => 4,
                ScenarioRead::PlayerExists(a) => (1..=3).contains(&a) as i64,
                ScenarioRead::PlayerHuman(a) => (a == 1) as i64,
                ScenarioRead::PlayerComputer(a) => (a >= 2) as i64,
                ScenarioRead::CaptureSeed => -1,
                ScenarioRead::ClassExists(a) => (a != 9) as i64,
                _ => panic!("read {op:?}"),
            }
        }
        fn create_unit(&mut self, player: i32, unit_type: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("unit {player} {unit_type}"));
        }
    }

    fn create_units(h: &mut World, object: u32, f: &EeScenarioObjectFields, sim_world: &mut crate::World) -> bool {
        if creates(f, h.list.len()) {
            create_new(h, object, f, sim_world);
            return true;
        }
        let mut copies = Copies { next: 0, count: h.list.len() };
        while let Some(unit) = copies.next(h.list.iter().map(|&id| {
            let (alive, class, player) = h.units[id as usize];
            Some(Source { player: player as i32, class: class as i32, alive: alive? })
        })) {
            h.log.push(format!("unit {} {} 0 {}", unit.player, unit.class, unit.index));
        }
        false
    }

    #[test]
    fn copies_refresh_the_owner_and_ignore_new_members() {
        let mut scan = Copies { next: 0, count: 3 };
        let dead = Some(Source { player: 2, class: 11, alive: false });
        let live = Some(Source { player: 3, class: 12, alive: true });
        assert_eq!(scan.next([dead, live, live].into_iter()), Some(CopyUnit { index: 1, player: 2, class: 12 }));
        assert_eq!(scan.next([None, live, live].into_iter()), Some(CopyUnit { index: 2, player: 3, class: 12 }));
        assert_eq!(scan.next([None, live, live, live].into_iter()), None);
    }

    fn world() -> World {
        World {
            units: vec![(None, 0, 0), (Some(true), 20, 2), (Some(false), 21, 3), (Some(true), 22, 3)],
            list: vec![],
            picks: vec![],
            log: vec![],
        }
    }

    #[test]
    fn an_empty_object_creates_a_random_count_for_the_chosen_owner() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.picks = vec![5, -1, 9];
        // owner 9: player 3; the draw answers the maximum
        let f = EeScenarioObjectFields { mOwner: 9, mMinCount: 1, mMaxCount: 3, ..Default::default() };
        assert!(create_units(&mut w, 4, &f, sim_world));
        // no class (-1) and a class missing from the table (9) make nothing
        assert_eq!(w.log, ["random 1 3", "unit 3 5"]);
        // a missing owner makes nothing either
        let mut w = world();
        let f = EeScenarioObjectFields { mOwner: 11, mMinCount: 2, mMaxCount: 2, ..Default::default() };
        assert!(create_units(&mut w, 4, &f, sim_world));
        assert_eq!(w.log, ["random 2 2"]);
    }

    #[test]
    fn an_object_containing_units_copies_the_living_ones_for_the_first_units_player() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        // unit 0 is gone, unit 2 dead: the player is unit 1's (2); units 1 and 3 copied
        w.list = vec![0, 1, 2, 3];
        let f = EeScenarioObjectFields { mIsSelectOnMap: true, mIsDynamic: true, ..Default::default() };
        assert!(!create_units(&mut w, 4, &f, sim_world));
        assert_eq!(w.log, ["unit 2 20 0 1", "unit 2 22 0 3"]);
        // a static object with units that does not pick on the map copies too; a dynamic one creates
        let mut w = world();
        w.list = vec![3];
        assert!(!create_units(&mut w, 4, &EeScenarioObjectFields::default(), sim_world));
        assert_eq!(w.log, ["unit 3 22 0 0"]);
        let mut w = world();
        w.list = vec![3];
        w.picks = vec![7];
        let f =
            EeScenarioObjectFields { mIsDynamic: true, mOwner: 8, mMinCount: 1, mMaxCount: 1, ..Default::default() };
        assert!(create_units(&mut w, 4, &f, sim_world));
        assert_eq!(w.log, ["random 1 1", "unit 2 7"]);
    }
}
