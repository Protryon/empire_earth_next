//! The unit class's answers that read only its records (the unit classes cluster, round 1; EEUnitClass.cpp until this
//! round): `CanEnter`, `GetNumGoalQueues`, `SharesRallyPoint`, `SharesResearch`, `CanMoveOnTerrain`,
//! `GetPassableFlags`.

use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::unit_ids::{AiKind, EEUnitCategory};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_data::known;
use ee_data::unit_roles::Role;

/// `EEUnitClass::CanEnter(other)`: whether units of `c` may board a container of class `other`.
pub fn can_enter(c: &EeUnitsUnitClassFields, other: &EeUnitsUnitClassFields) -> bool {
    let (cat, ty) = (other.category, other.unit_type);
    (c.can_enter_air_transports && cat == EEUnitCategory::kUnitCategoryHelicopterTransport)
        || (c.can_enter_land_transports && cat == EEUnitCategory::kUnitCategoryLandTransport)
        || (c.can_enter_sea_transports && cat == EEUnitCategory::kUnitCategoryNavalTransport)
        || (c.can_enter_space_transports && cat == EEUnitCategory::kUnitCategorySpaceTransport)
        || (c.can_enter_fortresses && cat == EEUnitCategory::kUnitCategoryFortress)
        || (c.can_enter_carriers && other.ai_kind == AiKind::AIRCRAFT_CARRIER)
        || (c.can_enter_airports && ty == known::unit::B_AIRPORT)
        || (c.has_role(Role::EntersNavyYards) && ty == known::unit::B_NAVY_YARD)
        || (c.unit_type == known::unit::SP15_SPACE_FIGHTER && ty == known::unit::SP15_SPACE_CARRIER)
}

/// `EEUnitClass::GetNumGoalQueues()`: airport 5, navy yard 3, carriers, buildings, airplanes and spaceships 2,
/// else 1.
pub fn num_goal_queues(c: &EeUnitsUnitClassFields) -> i32 {
    let (cat, ty) = (c.category, c.unit_type);
    if ty == known::unit::B_AIRPORT {
        return 5;
    }
    if ty == known::unit::B_NAVY_YARD {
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

const MILITARY: [ClassId; 7] = [
    known::unit::B_BARRACKS,
    known::unit::B_ARCHERY_RANGE,
    known::unit::B_SIEGE_FACTORY,
    known::unit::B_STABLE,
    known::unit::B_TANK_FACTORY,
    known::unit::B_CYBER_FACTORY,
    known::unit::B_CYBER_LABORATORY,
];

/// `EEUnitClass::SharesRallyPoint(other_type)`: the military buildings among themselves, the town centre and the
/// capitol, the dock and the navy yard.
pub fn shares_rally_point(c: &EeUnitsUnitClassFields, other: ClassId) -> bool {
    let ty = c.unit_type;
    if MILITARY.contains(&ty) {
        MILITARY.contains(&other)
    } else if ty == known::unit::B_TOWN_CENTER || ty == known::unit::B_CAPITOL {
        other == known::unit::B_TOWN_CENTER || other == known::unit::B_CAPITOL
    } else if ty == known::unit::B_DOCK || ty == known::unit::B_NAVY_YARD {
        other == known::unit::B_DOCK || other == known::unit::B_NAVY_YARD
    } else {
        false
    }
}

/// `EEUnitClass::SharesResearch(other_type)`: the town centre and the capitol, the two citizens.
pub fn shares_research(c: &EeUnitsUnitClassFields, other: ClassId) -> bool {
    let ty = c.unit_type;
    if ty == known::unit::B_TOWN_CENTER || ty == known::unit::B_CAPITOL {
        other == known::unit::B_TOWN_CENTER || other == known::unit::B_CAPITOL
    } else if ty == known::unit::CITIZEN || ty == known::unit::FEMALE_CITIZEN {
        other == known::unit::CITIZEN || other == known::unit::FEMALE_CITIZEN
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

pub fn class_can_enter(c: &EeUnitsUnitClassFields, other: &EeUnitsUnitClassFields) -> u8 {
    u8::from(can_enter(c, other))
}

pub fn class_can_move_on_terrain(
    c: &EeUnitsUnitClassFields,
    stats: Option<&EeUnitsUnitClassUpgradeFields>,
    terrain: TerrainType,
) -> u8 {
    u8::from(can_move_on_terrain(c, stats, terrain))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(category: EEUnitCategory, unit_type: ClassId) -> EeUnitsUnitClassFields {
        EeUnitsUnitClassFields { category, unit_type, ..Default::default() }
    }

    #[test]
    fn enter() {
        let mut c = class(EEUnitCategory::kUnitCategoryResource, ClassId::new(5));
        let heli = class(EEUnitCategory::kUnitCategoryHelicopterTransport, ClassId::new(9));
        assert!(!can_enter(&c, &heli));
        c.can_enter_air_transports = true;
        assert!(can_enter(&c, &heli));
        let fighter = class(EEUnitCategory::kUnitCategoryResource, known::unit::SP15_SPACE_FIGHTER);
        assert!(can_enter(&fighter, &class(EEUnitCategory::kUnitCategoryResource, known::unit::SP15_SPACE_CARRIER)));
        let mut carrier = class(EEUnitCategory::kUnitCategoryResource, ClassId::new(7));
        carrier.ai_kind = AiKind::AIRCRAFT_CARRIER;
        c.can_enter_carriers = true;
        assert!(can_enter(&c, &carrier));
    }

    #[test]
    fn queues() {
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_AIRPORT)), 5);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_NAVY_YARD)), 3);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_DOCK)), 2);
        let mut naval = class(EEUnitCategory::kUnitCategoryNavalBuilding, ClassId::new(1));
        assert_eq!(num_goal_queues(&naval), 1);
        naval.air_traffic_type = 2;
        assert_eq!(num_goal_queues(&naval), 2);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryPlanetSpaceship, ClassId::new(1))), 2);
        assert_eq!(num_goal_queues(&class(EEUnitCategory::kUnitCategoryResource, ClassId::new(1))), 1);
    }

    #[test]
    fn sharing() {
        assert!(shares_rally_point(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_STABLE),
            known::unit::B_CYBER_LABORATORY
        ));
        assert!(!shares_rally_point(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_STABLE),
            known::unit::B_DOCK
        ));
        assert!(shares_rally_point(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_NAVY_YARD),
            known::unit::B_DOCK
        ));
        assert!(shares_rally_point(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_CAPITOL),
            known::unit::B_TOWN_CENTER
        ));
        assert!(!shares_rally_point(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_AIRPORT),
            known::unit::B_AIRPORT
        ));
        assert!(shares_research(
            &class(EEUnitCategory::kUnitCategoryResource, known::unit::FEMALE_CITIZEN),
            known::unit::CITIZEN
        ));
        assert!(!shares_research(
            &class(EEUnitCategory::kUnitCategoryResource, known::unit::FEMALE_CITIZEN),
            known::unit::B_TOWN_CENTER
        ));
        assert!(shares_research(
            &class(EEUnitCategory::kUnitCategoryBuilding, known::unit::B_TOWN_CENTER),
            known::unit::B_CAPITOL
        ));
    }

    #[test]
    fn terrain() {
        let mut c = class(EEUnitCategory::kUnitCategoryResource, ClassId::new(1));
        c.terrain_types[0] = true;
        c.terrain_types[12] = true;
        assert_eq!(passable_flags(&c, None), 12);
        let s = EeUnitsUnitClassUpgradeFields { terrain_mask: (1 << 9) | (1 << 1), ..Default::default() };
        assert_eq!(passable_flags(&c, Some(&s)), 3);
        assert!(can_move_on_terrain(&c, Some(&s), TerrainType::CLIFF));
        assert!(!can_move_on_terrain(&c, Some(&s), TerrainType::LAND));
    }
}
