//! Resource, movement and role predicates on a unit's class record.

#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitCategory::*;
use crate::unit_ids::EEUnitTypeID::*;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use ee_data::unit_roles::Role;

impl EeUnitsUnitClassFields {
    pub fn is_drop_site(&self) -> bool {
        let t = self.mUnitType;
        t == kUnitTypeMechZeusPrototype as u32
            || crate::units::cls_dispatch::is_land_building(self.mCategory)
                && t != kUnitTypeFarm as u32
                && t != kUnitTypeDock as u32
                && t != kUnitTypeNavyYard as u32
                && (1..7).contains(&self.mResourceType)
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
        .contains(&self.mCategory)
    }

    pub fn is_air_base(&self) -> bool {
        self.mAirTrafficType != 0
            && [kUnitCategoryBuilding, kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding].contains(&self.mCategory)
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

    fn class(unit_type: u32, category: EEUnitCategory) -> EeUnitsUnitClassFields {
        EeUnitsUnitClassFields { mUnitType: unit_type as _, mCategory: category, ..Default::default() }
    }

    #[test]
    fn drop_sites_require_a_land_building_and_a_resource_except_for_zeus() {
        assert!(class(kUnitTypeMechZeusPrototype as u32, kUnitCategoryAmbient).is_drop_site());
        let mut c = class(5, kUnitCategoryBuilding);
        for resource in 0..=7 {
            c.mResourceType = resource;
            assert_eq!(c.is_drop_site(), (1..=6).contains(&resource));
        }
        c.mResourceType = 2;
        c.mCategory = kUnitCategoryNavalTransport;
        assert!(!c.is_drop_site());
        c.mCategory = kUnitCategoryBuilding;
        for excluded in [kUnitTypeFarm, kUnitTypeDock, kUnitTypeNavyYard] {
            c.mUnitType = excluded as u32;
            assert!(!c.is_drop_site());
        }
    }

    #[test]
    fn the_kind_tests() {
        assert!(class(kUnitTypeCav06KnightCrusader as u32, kUnitCategoryAmbient).is_crusader());
        assert!(!class(0x2ea, kUnitCategoryAmbient).is_crusader());
        assert!(class(0, kUnitCategoryFortress).is_transport());
        assert!(!class(0, kUnitCategoryBuilding).is_transport());
        assert!(class(0, kUnitCategoryBuildingPriest).is_priest());
        let mut base = class(0, kUnitCategoryNavalBuilding);
        assert!(!base.is_air_base());
        base.mAirTrafficType = 2;
        assert!(base.is_air_base());
    }
}
