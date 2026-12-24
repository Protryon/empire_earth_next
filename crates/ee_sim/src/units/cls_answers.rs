//! The unit class's answers that read only its records (the unit classes cluster, round 1; EEUnitClass.cpp until
//! this round): `CanEnter`, `GetNumGoalQueues`, `SharesRallyPoint`, `SharesResearch`, `CanMoveOnTerrain`,
//! `GetPassableFlags`. The C++ members are one-line calls of the entry points below, given the records' addresses.

use crate::game_ids::TerrainType;
use crate::unit_ids::{AiKind, EEUnitCategory};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_data::unit_roles::Role;

/// The C++ enums the answers test.
/// cbindgen:ignore
mod k {
    pub const T_CITIZEN: u64 = ee_data::known::unit::CITIZEN as u64;
    pub const T_BARRACKS: u64 = ee_data::known::unit::B_BARRACKS as u64;
    pub const T_TOWN_CENTER: u64 = ee_data::known::unit::B_TOWN_CENTER as u64;
    pub const T_DOCK: u64 = ee_data::known::unit::B_DOCK as u64;
    pub const T_CAPITOL: u64 = ee_data::known::unit::B_CAPITOL as u64;
    pub const T_ARCHERY_RANGE: u64 = ee_data::known::unit::B_ARCHERY_RANGE as u64;
    pub const T_SIEGE_FACTORY: u64 = ee_data::known::unit::B_SIEGE_FACTORY as u64;
    pub const T_STABLE: u64 = ee_data::known::unit::B_STABLE as u64;
    pub const T_NAVY_YARD: u64 = ee_data::known::unit::B_NAVY_YARD as u64;
    pub const T_AIRPORT: u64 = ee_data::known::unit::B_AIRPORT as u64;
    pub const T_TANK_FACTORY: u64 = ee_data::known::unit::B_TANK_FACTORY as u64;
    pub const T_CYBER_FACTORY: u64 = ee_data::known::unit::B_CYBER_FACTORY as u64;
    pub const T_FEMALE_CITIZEN: u64 = ee_data::known::unit::FEMALE_CITIZEN as u64;
    pub const T_CYBER_LABORATORY: u64 = ee_data::known::unit::B_CYBER_LABORATORY as u64;
    pub const T_SP15_SPACE_CARRIER: u64 = ee_data::known::unit::SP15_SPACE_CARRIER as u64;
    pub const T_SP15_SPACE_FIGHTER: u64 = ee_data::known::unit::SP15_SPACE_FIGHTER as u64;
}
use k::*;

/// `EEUnitClass::CanEnter(other)`: whether units of `c` may board a container of class `other`.
pub fn can_enter(c: &EeUnitsUnitClassFields, other: &EeUnitsUnitClassFields) -> bool {
    let (cat, ty) = (other.category, other.unit_type as u64);
    (c.can_enter_air_transports && cat == EEUnitCategory::kUnitCategoryHelicopterTransport)
        || (c.can_enter_land_transports && cat == EEUnitCategory::kUnitCategoryLandTransport)
        || (c.can_enter_sea_transports && cat == EEUnitCategory::kUnitCategoryNavalTransport)
        || (c.can_enter_space_transports && cat == EEUnitCategory::kUnitCategorySpaceTransport)
        || (c.can_enter_fortresses && cat == EEUnitCategory::kUnitCategoryFortress)
        || (c.can_enter_carriers && other.ai_kind == AiKind::AIRCRAFT_CARRIER)
        || (c.can_enter_airports && ty == T_AIRPORT)
        || (c.has_role(Role::EntersNavyYards) && ty == T_NAVY_YARD)
        || (c.unit_type as u64 == T_SP15_SPACE_FIGHTER && ty == T_SP15_SPACE_CARRIER)
}

/// `EEUnitClass::GetNumGoalQueues()`: airport 5, navy yard 3, carriers, buildings, airplanes and spaceships 2,
/// else 1.
pub fn num_goal_queues(c: &EeUnitsUnitClassFields) -> i32 {
    let (cat, ty) = (c.category, c.unit_type as u64);
    if ty == T_AIRPORT {
        return 5;
    }
    if ty == T_NAVY_YARD {
        return 3;
    }
    if ((cat == EEUnitCategory::kUnitCategoryNavalBuilding || cat == EEUnitCategory::kUnitCategorySpaceBuilding)
        && c.air_traffic_type != 0)
        || cat == EEUnitCategory::kUnitCategoryBuilding
        || c.has_role(Role::Airplane)
    {
        return 2;
    }
    1
}

const MILITARY: [u64; 7] =
    [T_BARRACKS, T_ARCHERY_RANGE, T_SIEGE_FACTORY, T_STABLE, T_TANK_FACTORY, T_CYBER_FACTORY, T_CYBER_LABORATORY];

/// `EEUnitClass::SharesRallyPoint(other_type)`: the military buildings among themselves, the town centre and the
/// capitol, the dock and the navy yard.
pub fn shares_rally_point(c: &EeUnitsUnitClassFields, other: u64) -> bool {
    let ty = c.unit_type as u64;
    if MILITARY.contains(&ty) {
        MILITARY.contains(&other)
    } else if ty == T_TOWN_CENTER || ty == T_CAPITOL {
        other == T_TOWN_CENTER || other == T_CAPITOL
    } else if ty == T_DOCK || ty == T_NAVY_YARD {
        other == T_DOCK || other == T_NAVY_YARD
    } else {
        false
    }
}

/// `EEUnitClass::SharesResearch(other_type)`: the town centre and the capitol, the two citizens.
pub fn shares_research(c: &EeUnitsUnitClassFields, other: i64) -> bool {
    let ty = c.unit_type as u64;
    let other = other as u64;
    if ty == T_TOWN_CENTER || ty == T_CAPITOL {
        other == T_TOWN_CENTER || other == T_CAPITOL
    } else if ty == T_CITIZEN || ty == T_FEMALE_CITIZEN {
        other == T_CITIZEN || other == T_FEMALE_CITIZEN
    } else {
        false
    }
}

/// `EEUnitClass::CanMoveOnTerrain(unit, terrain)`: by the unit's stats' terrain mask, else the class's terrain
/// table (`stats` None: no unit).
pub fn can_move_on_terrain(
    c: &EeUnitsUnitClassFields,
    stats: Option<&EeUnitsUnitClassUpgradeFields>,
    terrain: TerrainType,
) -> bool {
    match stats {
        Some(s) => (s.terrain_mask as u64 & u64::from(terrain.bit())) != 0,
        None => c.terrain_types[terrain.index()],
    }
}

/// `EEUnitClass::GetPassableFlags(unit)`: land 4, cliff 1, water 2, space 8.
pub fn passable_flags(c: &EeUnitsUnitClassFields, stats: Option<&EeUnitsUnitClassUpgradeFields>) -> i32 {
    let mut r = 0;
    if can_move_on_terrain(c, stats, TerrainType::LAND) {
        r = 4;
    }
    if can_move_on_terrain(c, stats, TerrainType::CLIFF) {
        r |= 1;
    }
    if can_move_on_terrain(c, stats, TerrainType::DEEP_WATER) {
        r |= 2;
    }
    if can_move_on_terrain(c, stats, TerrainType::SPACE) {
        r |= 8;
    }
    r
}

// ---- the entry points (records by address; `stats` 0: no unit)

pub fn ee_units_cls_can_enter(c: &EeUnitsUnitClassFields, other: &EeUnitsUnitClassFields) -> u8 {
    u8::from(can_enter(c, other))
}

pub fn ee_units_cls_can_move_on_terrain(
    c: &EeUnitsUnitClassFields,
    stats: Option<&EeUnitsUnitClassUpgradeFields>,
    terrain: TerrainType,
) -> u8 {
    u8::from(can_move_on_terrain(c, stats, terrain))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(category: EEUnitCategory, unit_type: u64) -> EeUnitsUnitClassFields {
        EeUnitsUnitClassFields { category, unit_type: unit_type as _, ..Default::default() }
    }

    #[test]
    fn enter() {
        let mut c = class(EEUnitCategory::kUnitCategoryResource, 5);
        let heli = class(EEUnitCategory::kUnitCategoryHelicopterTransport, 9);
        assert!(!can_enter(&c, &heli));
        c.can_enter_air_transports = true;
        assert!(can_enter(&c, &heli));
        let fighter = class(EEUnitCategory::kUnitCategoryResource, T_SP15_SPACE_FIGHTER);
        assert!(can_enter(&fighter, &class(EEUnitCategory::kUnitCategoryResource, T_SP15_SPACE_CARRIER)));
        let mut carrier = class(EEUnitCategory::kUnitCategoryResource, 7);
        carrier.ai_kind = AiKind::AIRCRAFT_CARRIER;
        c.can_enter_carriers = true;
        assert!(can_enter(&c, &carrier));
    }

    #[test]
    fn queues() {
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, T_AIRPORT)), 5);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, T_NAVY_YARD)), 3);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, T_DOCK)), 2);
        let mut naval = class(EEUnitCategory::kUnitCategoryNavalBuilding, 1);
        assert_eq!(num_goal_queues(&naval), 1);
        naval.air_traffic_type = 2;
        assert_eq!(num_goal_queues(&naval), 2);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryPlanetSpaceship, 1)), 2);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryResource, 1)), 1);
    }

    #[test]
    fn sharing() {
        assert!(shares_rally_point(&class(EEUnitCategory::kUnitCategoryBuilding, T_STABLE), T_CYBER_LABORATORY));
        assert!(!shares_rally_point(&class(EEUnitCategory::kUnitCategoryBuilding, T_STABLE), T_DOCK));
        assert!(shares_rally_point(&class(EEUnitCategory::kUnitCategoryBuilding, T_NAVY_YARD), T_DOCK));
        assert!(shares_rally_point(&class(EEUnitCategory::kUnitCategoryBuilding, T_CAPITOL), T_TOWN_CENTER));
        assert!(!shares_rally_point(&class(EEUnitCategory::kUnitCategoryBuilding, T_AIRPORT), T_AIRPORT));
        assert!(shares_research(&class(EEUnitCategory::kUnitCategoryResource, T_FEMALE_CITIZEN), T_CITIZEN as i64));
        assert!(!shares_research(
            &class(EEUnitCategory::kUnitCategoryResource, T_FEMALE_CITIZEN),
            T_TOWN_CENTER as i64
        ));
        assert!(shares_research(&class(EEUnitCategory::kUnitCategoryBuilding, T_TOWN_CENTER), T_CAPITOL as i64));
    }

    #[test]
    fn terrain() {
        let mut c = class(EEUnitCategory::kUnitCategoryResource, 1);
        c.terrain_types[0] = true;
        c.terrain_types[12] = true;
        assert_eq!(passable_flags(&c, None), 12);
        let s = EeUnitsUnitClassUpgradeFields { terrain_mask: (1 << 9) | (1 << 1), ..Default::default() };
        assert_eq!(passable_flags(&c, Some(&s)), 3);
        assert!(can_move_on_terrain(&c, Some(&s), TerrainType::CLIFF));
        assert!(!can_move_on_terrain(&c, Some(&s), TerrainType::LAND));
    }
}
