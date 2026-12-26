//! The unit utilities' plain reads (round 3): the bodies of EEFOFindNewTargetNearOldTarget.cpp that only read the
//! world, as pure functions of what they read. The game's entry points (uu_ffi.rs) read the members through
//! `ee_sim::world`'s views.

use super::uu_tiles::TileRect;
use crate::game_ids::ResourceType;
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::types::GeVector;

use crate::combat::regions::EeCombatUnitRegions;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use ee_data::unit_roles::Role;

/// UI target filters have no attacking unit. The selected unit's class
/// supplies the complete decision while the caller still holds it.
pub fn targetable_class(class: &crate::world::UnitClass) -> bool {
    let input = super::uh_body::target_class(crate::world::ClassView::from_class(class));
    crate::combat::leaves::targetable(&input)
}

/// `EEIsUnitMovable`: alive, and not a building, aircraft, shot or fixed object (a resource only when its class
/// moves).
pub fn is_unit_movable(hit_points: i64, class: &EeUnitsUnitClassFields) -> bool {
    hit_points > 0
        && !class.has_role(Role::NotPushedAside)
        && (class.category != EEUnitCategory::kUnitCategoryResource || class.max_velocity != 0.0)
}

/// `EEIsSameResearch`: the same technology, or the two citizens.
pub fn is_same_research(first: TechnologyId, second: TechnologyId) -> bool {
    use ee_data::known::tech::{CITIZEN, FEMALE_CITIZEN};
    first == second || matches!((first, second), (CITIZEN, FEMALE_CITIZEN) | (FEMALE_CITIZEN, CITIZEN))
}

/// `EEGetResourceIndex`: a resource's column (wood 0, stone 1, gold 2, iron 3; food 5 off the map, else 6 for a
/// land building's (a farm), 4 for the others); -1 for none.
pub fn resource_index(resource_type: ResourceType, on_map: bool, land_building: bool) -> i32 {
    match resource_type {
        ResourceType::IRON => 3,
        ResourceType::GOLD => 2,
        ResourceType::STONE => 1,
        ResourceType::WOOD => 0,
        ResourceType::FOOD if !on_map => 5,
        ResourceType::FOOD if land_building => 6,
        ResourceType::FOOD => 4,
        _ => -1,
    }
}

/// `EEIsCloakedEnemyOf`: on the map, cloaked (when it can be), and its owner at war with another player.
pub fn is_cloaked_enemy(on_map: bool, cloakable: bool, cloaked: bool, same_player: bool, owner_at_war: bool) -> bool {
    on_map && (if cloakable { cloaked } else { false }) && !same_player && owner_at_war
}

/// The cloak bits live on the complex part, while tile membership and the
/// allegiance belong to the original unit. Either player can still be staged.
pub fn cloaked_enemy_in(world: &crate::World, unit: &crate::world::Unit, viewer: Option<PlayerHandle>) -> bool {
    let Some(viewer) = world.player_by_handle(viewer) else {
        return false;
    };
    let Some(owner) = unit.rts.player.and_then(|id| crate::world::PlayerView::from_slot_in(world, id)) else {
        return false;
    };
    let same = Some(owner.key()) == viewer.key();
    let (cloakable, cloaked) = unit
        .unit
        .complex_unit
        .and_then(|id| world.units().get(id))
        .map_or((false, false), |cx| (cx.complex.is_cloakable, cx.complex.is_cloaked));
    is_cloaked_enemy(
        unit.rts.tile_node.is_some(),
        cloakable,
        cloaked,
        same,
        !same && owner.enemy(viewer.player_id().index()) != 0,
    )
}

#[cfg(not(test))]
pub(super) fn cloaked_from_viewer(world: &crate::World, unit: &crate::world::Unit) -> bool {
    crate::world::WorldView::from_world(world)
        .and_then(|w| w.current_player())
        .is_some_and(|viewer| cloaked_enemy_in(world, unit, Some(viewer.key())))
}

/// Return the published slot's lead unit, preserving the distinct
/// sentinels for an empty slot (-1) and an unresolved live handle (0).
pub fn current_lead_unit_id(world: &crate::World) -> i64 {
    let Some(view) = crate::world::WorldView::from_world(world) else { return -1 };
    let Some(player) = view.current_player_key() else { return -1 };
    let Some(p) = world.player_by_handle(player) else { return 0 };
    let unit_id = |handle: crate::ids::UnitHandle| world.units().get_by_handle(handle).map_or(0, |u| u.rts.unit_id);
    let first = world.groups().get(p.objects.selected_group).and_then(|g| g.units.first()).map(|&u| unit_id(u));
    let viewed = p.objects.selected_viewed_unit;
    lead_unit_id(first, viewed.map(unit_id)).map_or(-1, i64::from)
}

/// A volcano clears the footprint before installation. For an even size,
/// the positive side has one fewer tile. Preserve the original sort's tie order.
pub struct VolcanoSite {
    pub area: [f32; 4],
    pub(super) square: super::uu_tiles::TileFootprint,
}

impl VolcanoSite {
    pub fn new([x, y]: [i32; 2], size: i32) -> Self {
        let half = size / 2;
        let left = x.wrapping_sub(half);
        let top = y.wrapping_sub(half);
        let extent = half - i32::from(size % 2 == 0);
        Self {
            area: [left as f32, top as f32, x.wrapping_add(extent) as f32, y.wrapping_add(extent) as f32],
            square: super::uu_tiles::TileFootprint::square([left, top], size),
        }
    }
    pub(super) fn order_ring(&self, tiles: &mut [[i32; 2]]) {
        let ([left, top], [size, _]) = self.square.dimensions();
        let right = left.wrapping_add(size).wrapping_sub(1);
        let distance = |&[x, y]: &[i32; 2]| {
            let dx = right.wrapping_sub(x);
            let dy = top.wrapping_sub(y);
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        super::msvc_sort::sort_by(tiles, |a, b| distance(a) < distance(b));
    }
}

/// `EEGetLeadUnitID`: the viewed unit's id, else the selected group's first unit's (None: -1).
pub fn lead_unit_id(group_first: Option<u32>, viewed: Option<u32>) -> Option<u32> {
    viewed.or(group_first)
}

/// `EEGetAimPoint`: the point 90% of `range` from `target` towards `position`.
pub fn aim_point(position: [f32; 3], target: [f32; 3], range: f32) -> [f32; 3] {
    let mut direction = GeVector { x: position[0] - target[0], y: position[1] - target[1], z: position[2] - target[2] };
    direction.normalize();
    let scale = range * 0.9;
    let offset = [scale * direction.x, scale * direction.y, scale * direction.z];
    [target[0] + offset[0], target[1] + offset[1], target[2] + offset[2]]
}

/// The collector `EEGetUnitsInRectangle(rect, units, predicate, true)` (ee/EEUnitCollector.h) over the map's unit
/// regions: the regions under `rect` column by column, each from its last unit, the units whose tile is in `rect`
/// and that `keep` holds for; sorted by id and made unique when one was bigger than a tile. `unit` gives a unit's
/// tile, id and class tile size. Appended to `out`; its length.
pub fn units_in_rectangle(
    regions: &EeCombatUnitRegions,
    rect: TileRect,
    mut unit: impl FnMut(UnitHandle) -> ([i32; 2], u32, i32),
    mut keep: impl FnMut(UnitHandle) -> bool,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    let (left, top, right, bottom) = regions.rect(rect);
    let mut multiple = false;
    for x in left..=right {
        for y in top..=bottom {
            let Some(region) = regions.region(x as u32, y as u32) else { continue };
            for u in region.iter().rev().copied().flatten() {
                let (tile, _, size) = unit(u);
                if rect.contains(tile) && keep(u) {
                    if size > 1 {
                        multiple = true;
                    }
                    out.push(u);
                }
            }
        }
    }
    if multiple {
        let mut keyed: Vec<(u32, UnitHandle)> = out.iter().map(|&u| (unit(u).1, u)).collect();
        keyed.sort_by_key(|k| k.0);
        keyed.dedup_by_key(|k| k.0);
        *out = keyed.into_iter().map(|k| k.1).collect();
    }
    out.len() as i32
}

/// `UMCeil`: rounds to nearest, then steps up when that went down.
fn ceil(value: f32) -> i32 {
    let r = ee_base::math::um::lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

/// `EEGetUnitsNear`'s rectangle: the tiles under the square around `center` (floor of the low edges, ceiling of
/// the high ones).
pub fn near_rect(center: [f32; 3], radius: f32) -> TileRect {
    let floor = ee_base::math::um::floor;
    TileRect {
        left: floor(center[0] - radius),
        top: floor(center[1] - radius),
        right: ceil(center[0] + radius),
        bottom: ceil(center[1] + radius),
    }
}

/// `EEUUCircleScreen`: a unit at `location` within `radius` of `center` (squared ground distances).
pub fn in_circle(location: [f32; 3], center: [f32; 3], radius: f32) -> bool {
    Ge2DPoint { x: location[0], y: location[1] }.distance_to_squared(Ge2DPoint { x: center[0], y: center[1] })
        <= radius * radius
}

/// `EEGetUnitsInRadius`' rectangle around `center`: `radius` tiles before it, one less after it unless the point
/// sits in its tile's middle half; None for a negative radius.
pub fn radius_rect(center: [f32; 2], radius: f32) -> Option<TileRect> {
    let floor = ee_base::math::um::floor;
    let y = floor(center[1]);
    let x = floor(center[0]);
    let fx = center[0] - x as f32;
    let fy = center[1] - y as f32;
    let r = ee_base::math::um::lrintf(radius);
    let far = if fx <= 0.25 || fx >= 0.75 || fy <= 0.25 || fy >= 0.75 { r - 1 } else { r };
    (r >= 0).then_some(TileRect { left: x - r, top: y - r, right: x + far, bottom: y + far })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targetable_class_uses_the_supplied_record() {
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(43);
        class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        assert!(targetable_class(&class));
        class.fields.category = EEUnitCategory::kUnitCategoryProjectile;
        assert!(!targetable_class(&class));
    }

    #[test]
    fn movable_units_are_alive_and_not_fixed() {
        let movable = |hit_points, category: EEUnitCategory, velocity| {
            let class = EeUnitsUnitClassFields { category, max_velocity: velocity, ..Default::default() };
            is_unit_movable(hit_points, &class)
        };
        assert!(movable(5, EEUnitCategory::kUnitCategoryLand, 0.0));
        assert!(!movable(0, EEUnitCategory::kUnitCategoryLand, 1.0));
        assert!(!movable(5, EEUnitCategory::kUnitCategoryBuilding, 1.0));
        assert!(!movable(5, EEUnitCategory::kUnitCategoryPlanetSpaceship, 1.0));
        assert!(movable(5, EEUnitCategory::kUnitCategoryResource, 0.5));
        assert!(!movable(5, EEUnitCategory::kUnitCategoryResource, 0.0));
    }

    #[test]
    fn research_twins_and_resource_columns() {
        let same = |first, second| is_same_research(TechnologyId::new(first), TechnologyId::new(second));
        assert!(same(7, 7));
        assert!(same(0x432, 0x5ab) && same(0x5ab, 0x432));
        assert!(!same(0x432, 0x433));
        assert_eq!(resource_index(ResourceType::WOOD, true, false), 0);
        assert_eq!(resource_index(ResourceType::IRON, true, false), 3);
        assert_eq!(resource_index(ResourceType::FOOD, false, true), 5);
        assert_eq!(resource_index(ResourceType::FOOD, true, true), 6);
        assert_eq!(resource_index(ResourceType::FOOD, true, false), 4);
        assert_eq!(resource_index(ResourceType::NONE, true, false), -1);
    }

    #[test]
    fn cloak_checks_follow_the_complex_link_and_staged_owner() {
        let mut w = crate::World::new();
        let id = crate::ids::PlayerId::new(2).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        owner.saved.enemies[1] = 1;
        let owner = w.register_unplaced_player(owner);
        w.stage_player(id, owner);
        let mut other = Box::new(crate::world::Player::new());
        other.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let other = w.register_unplaced_player(other);
        let mut linked = Box::new(crate::world::Unit::new(true));
        linked.complex.is_cloakable = true;
        linked.complex.is_cloaked = true;
        let (key, _) = w.units_mut().insert(linked, true);
        let mut unit = crate::world::Unit::new(false);
        unit.unit.complex_unit = Some(key);
        unit.rts.player = Some(id);
        unit.rts.tile_node = Some(key);
        assert!(cloaked_enemy_in(&w, &unit, Some(other)));
        assert!(!cloaked_enemy_in(&w, &unit, Some(owner)));
        assert!(!cloaked_enemy_in(&w, &unit, None));
        w.units_mut().remove(key);
        assert!(!cloaked_enemy_in(&w, &unit, Some(other)));
    }

    #[test]
    fn volcano_footprints_sort_from_the_upper_right_tile() {
        let site = VolcanoSite::new([4, 5], 4);
        assert_eq!(site.area, [2., 3., 5., 6.]);
        assert_eq!(VolcanoSite::new([4, 5], 3).area, [3., 4., 5., 6.]);
        let mut tiles = [[1, 7], [6, 4], [5, 2], [2, 2]];
        site.order_ring(&mut tiles);
        assert_eq!(tiles, [[5, 2], [6, 4], [2, 2], [1, 7]]);
    }

    #[test]
    fn cloaked_enemies_and_the_lead_unit() {
        assert_eq!(current_lead_unit_id(&crate::World::new()), -1);
        assert!(is_cloaked_enemy(true, true, true, false, true));
        assert!(!is_cloaked_enemy(true, false, true, false, true));
        assert!(!is_cloaked_enemy(true, true, true, true, true));
        assert!(!is_cloaked_enemy(false, true, true, false, true));
        assert_eq!(lead_unit_id(Some(4), Some(9)), Some(9));
        assert_eq!(lead_unit_id(Some(4), None), Some(4));
        assert_eq!(lead_unit_id(None, None), None);
    }

    #[test]
    fn the_aim_point_is_nine_tenths_of_the_range_out() {
        let p = aim_point([10.0, 0.0, 0.0], [0.0, 0.0, 0.0], 5.0);
        assert_eq!(p, [4.5, 0.0, 0.0]);
        assert_eq!(aim_point([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], 5.0), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn high_edges_round_up_only_for_near_searches() {
        let center = [0.5, -2.25];
        let area = TileRect::around(center, 1.0);
        assert_eq!(area, TileRect::from([-1, -4, 1, -2]));
        let near = near_rect([center[0], center[1], 0.0], 1.0);
        assert_eq!(near, TileRect::from([-1, -4, 2, -1]));
        assert!(area.contains([1, -2]));
        assert!(!area.contains([2, -1]));
        assert!(near.contains([2, -1]));
        assert_eq!(radius_rect(center, 1.0), Some(TileRect::from([-1, -4, 0, -3])));
    }

    #[test]
    fn the_rectangles_round_as_the_cpp() {
        assert_eq!(near_rect([5.5, 5.5, 0.0], 1.2), TileRect::from([4, 4, 7, 7]));
        assert_eq!(near_rect([5.0, 5.0, 0.0], 1.0), TileRect::from([4, 4, 6, 6]));
        assert_eq!(radius_rect([5.5, 5.5], 2.0), Some(TileRect::from([3, 3, 7, 7])));
        assert_eq!(radius_rect([5.1, 5.5], 2.0), Some(TileRect::from([3, 3, 6, 6])));
        assert_eq!(radius_rect([5.5, 5.5], -1.0), None);
        assert!(in_circle([1.0, 1.0, 9.0], [0.0, 0.0, 0.0], 1.5));
        assert!(!in_circle([2.0, 0.0, 0.0], [0.0, 0.0, 0.0], 1.5));
    }

    #[test]
    fn the_collector_walks_regions_backwards_and_uniques_large_units() {
        // 2-tile regions on a 3 x 3 grid; units are their ids, tile (id, id), size 2 for id 7
        let mut r = EeCombatUnitRegions::new(3, 2);
        r.add(0, 0, Some(UnitHandle::fixture(1)));
        r.add(0, 0, Some(UnitHandle::fixture(2)));
        r.add(1, 1, Some(UnitHandle::fixture(3)));
        r.add(1, 1, Some(UnitHandle::fixture(7)));
        r.add(0, 0, Some(UnitHandle::fixture(7)));
        let units = |ids: &[usize]| ids.iter().copied().map(UnitHandle::fixture).collect::<Vec<_>>();
        let info = |unit: UnitHandle| {
            let u = unit.raw() as i32;
            ([u % 6, u % 6], u as u32, if u == 7 { 2 } else { 1 })
        };
        let mut out = Vec::new();
        assert_eq!(units_in_rectangle(&r, TileRect::from([0, 0, 3, 3]), info, |_| true, &mut out), 4);
        assert_eq!(out, units(&[1, 2, 3, 7]));
        let mut out = Vec::new();
        assert_eq!(
            units_in_rectangle(&r, TileRect::from([0, 0, 3, 3]), info, |u| u != UnitHandle::fixture(7), &mut out),
            3
        );
        assert_eq!(out, units(&[2, 1, 3]));
        let mut out = units(&[99]);
        units_in_rectangle(&r, TileRect::from([2, 2, 3, 3]), info, |_| true, &mut out);
        assert_eq!(out, units(&[99, 3]));
    }
}
