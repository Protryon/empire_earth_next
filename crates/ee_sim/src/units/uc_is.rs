//! Resource, movement and role predicates on a unit's class record.

use crate::game_ids::ResourceType;
use crate::ids::ClassId;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitCategory::*;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use ee_data::known;
use ee_data::unit_roles::Role;

impl EeUnitsUnitClassFields {
    pub fn is_drop_site(&self) -> bool {
        let t = self.unit_type;
        t == known::unit::X_MECH_ZEUS_PROTOTYPE
            || crate::units::cls_dispatch::is_land_building(self.category)
                && t != known::unit::B_FARM
                && t != known::unit::B_DOCK
                && t != known::unit::B_NAVY_YARD
                && (ResourceType::ANY..=ResourceType::IRON).contains(&self.resource_type)
    }

    pub fn is_crusader(&self) -> bool {
        self.has_role(Role::ConvertsByAttack)
    }

    pub fn is_transport(&self) -> bool {
        [
            kUnitCategoryLandTransport,
            kUnitCategoryHelicopterTransport,
            kUnitCategoryNavalTransport,
            kUnitCategorySpaceTransport,
            kUnitCategoryFortress,
        ]
        .contains(&self.category)
    }

    pub fn is_air_base(&self) -> bool {
        self.air_traffic_type != 0
            && [kUnitCategoryBuilding, kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding].contains(&self.category)
    }

    pub fn is_priest(&self) -> bool {
        self.has_role(Role::Priest)
    }
}

#[cfg(not(test))]
pub fn is_drop_site(class: impl Into<Option<crate::ids::UnitClassHandle>>, world: &crate::World) -> bool {
    world.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_drop_site())
}

#[cfg(not(test))]
pub fn is_crusader(class: impl Into<Option<crate::ids::UnitClassHandle>>, world: &crate::World) -> bool {
    world.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_crusader())
}

#[cfg(not(test))]
pub fn is_transport(class: impl Into<Option<crate::ids::UnitClassHandle>>, world: &crate::World) -> bool {
    world.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_transport())
}

#[cfg(not(test))]
pub fn is_air_base(class: impl Into<Option<crate::ids::UnitClassHandle>>, world: &crate::World) -> bool {
    world.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_air_base())
}

#[cfg(not(test))]
pub fn is_priest(class: impl Into<Option<crate::ids::UnitClassHandle>>, world: &crate::World) -> bool {
    world.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_priest())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(unit_type: ClassId, category: EEUnitCategory) -> EeUnitsUnitClassFields {
        EeUnitsUnitClassFields { unit_type: unit_type as _, category, ..Default::default() }
    }

    #[test]
    fn drop_sites_require_a_land_building_and_a_resource_except_for_zeus() {
        assert!(class(known::unit::X_MECH_ZEUS_PROTOTYPE, kUnitCategoryAmbient).is_drop_site());
        let mut c = class(ClassId::new(5), kUnitCategoryBuilding);
        for resource in 0..=7 {
            c.resource_type = ResourceType::new(resource);
            assert_eq!(c.is_drop_site(), (1..=6).contains(&resource));
        }
        c.resource_type = ResourceType::FOOD;
        c.category = kUnitCategoryNavalTransport;
        assert!(!c.is_drop_site());
        c.category = kUnitCategoryBuilding;
        for excluded in [known::unit::B_FARM, known::unit::B_DOCK, known::unit::B_NAVY_YARD] {
            c.unit_type = excluded.raw() as u32;
            assert!(!c.is_drop_site());
        }
    }

    #[test]
    fn the_kind_tests() {
        assert!(class(known::unit::CAV06_KNIGHT_CRUSADER, kUnitCategoryAmbient).is_crusader());
        assert!(!class(ClassId::new(0x2ea), kUnitCategoryAmbient).is_crusader());
        assert!(class(ClassId::new(0), kUnitCategoryFortress).is_transport());
        assert!(!class(ClassId::new(0), kUnitCategoryBuilding).is_transport());
        assert!(class(ClassId::new(0), kUnitCategoryBuildingPriest).is_priest());
        let mut base = class(ClassId::new(0), kUnitCategoryNavalBuilding);
        assert!(!base.is_air_base());
        base.air_traffic_type = 2;
        assert!(base.is_air_base());
    }
}
