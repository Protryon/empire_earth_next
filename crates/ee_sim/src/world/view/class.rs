//! The views of a class and of its statistics.

use super::*;

/// A unit class (`EEUnitClass`).
#[derive(Clone, Copy)]
pub struct ClassView<'t> {
    pub(super) cls: &'t crate::world::unit_class::UnitClass,
}

impl<'t> ClassView<'t> {
    /// Safe view of a borrowed [`UnitClass`](crate::world::unit_class::UnitClass).
    pub fn from_class(cls: &'t crate::world::unit_class::UnitClass) -> Self {
        ClassView { cls }
    }
    /// Safe view of a unit class in `world` by its typed [`crate::ids::ClassId`].
    pub fn from_world(world: &'t crate::World, id: crate::ids::ClassId) -> Option<Self> {
        world.class(id).map(Self::from_class)
    }
    /// Safe view of a unit class in `world` by its handle (`None` for an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl Into<Option<UnitClassHandle>>) -> Option<Self> {
        world.unit_classes().by_handle(handle).map(Self::from_class)
    }
    pub fn handle(&self) -> UnitClassHandle {
        self.cls.as_handle()
    }
    /// The underlying [`UnitClass`](crate::world::unit_class::UnitClass).
    pub fn unit_class(&self) -> &'t crate::world::unit_class::UnitClass {
        self.cls
    }
    /// The class's record (`EeUnitsUnitClassFields`).
    pub fn fields(&self) -> Record<'t, EeUnitsUnitClassFields> {
        Record::from_ref(&self.unit_class().fields)
    }
    /// The class's links record (`EeUnitsUnitClassLinks`).
    pub fn links(&self) -> &'t crate::world::unit_class_fields::EeUnitsUnitClassLinks {
        &self.unit_class().links
    }
    pub fn category(&self) -> EEUnitCategory {
        self.unit_class().fields.category
    }
    pub fn unit_type(&self) -> crate::ids::ClassId {
        self.unit_class().fields.unit_type
    }
    pub fn family(&self) -> FamilyId {
        self.unit_class().fields.family
    }
    pub fn range(&self) -> f32 {
        self.unit_class().fields.range
    }
    pub fn technology(&self) -> Option<TechnologyId> {
        self.unit_class().fields.technology
    }
    pub fn ai_kind(&self) -> crate::unit_ids::AiKind {
        self.unit_class().fields.ai_kind
    }
    /// `IsLandBuilding()` (`is_land_building_class`)
    pub fn land_building(&self) -> bool {
        self.unit_class().fields.is_land_building_class
    }
    pub fn vital(&self) -> bool {
        self.unit_class().fields.is_vital
    }
    pub fn inactive(&self) -> bool {
        self.unit_class().fields.is_inactive
    }
    pub fn blocks_tile(&self) -> bool {
        self.unit_class().fields.blocks_tile
    }
    pub fn wall(&self) -> bool {
        self.unit_class().fields.is_wall
    }
    pub fn tree(&self) -> bool {
        self.unit_class().fields.is_tree
    }
    /// `tile_size` (tiles per side)
    pub fn tile_size(&self) -> i64 {
        self.unit_class().fields.tile_size as i64
    }
    pub fn unload_range(&self) -> f32 {
        self.unit_class().fields.unload_range
    }
    pub fn inner_collision_sphere(&self) -> f32 {
        self.unit_class().fields.inner_collision_sphere
    }
    pub fn domains(&self) -> Domains {
        self.unit_class().fields.domains
    }
}

/// A unit's stats (`EEUnitClassUpgrade`: its player's upgrade of its class).
#[derive(Clone, Copy)]
pub struct StatsView<'t> {
    pub(super) upgrade: &'t crate::world::unit_class_upgrade::UnitClassUpgrade,
}

impl<'t> StatsView<'t> {
    /// Safe view of a borrowed [`UnitClassUpgrade`](crate::world::unit_class_upgrade::UnitClassUpgrade).
    pub fn from_upgrade(upgrade: &'t crate::world::unit_class_upgrade::UnitClassUpgrade) -> Self {
        StatsView { upgrade }
    }
    /// Safe view of a unit-class upgrade in `world` by its handle (`None` for 0 or an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<StatsHandle>) -> Option<Self> {
        world.upgrade(handle).map(Self::from_upgrade)
    }
    /// The underlying [`UnitClassUpgrade`](crate::world::unit_class_upgrade::UnitClassUpgrade).
    pub fn upgrade(&self) -> &'t crate::world::unit_class_upgrade::UnitClassUpgrade {
        self.upgrade
    }
    /// The stats' record (`EeUnitsUnitClassUpgradeFields`).
    pub fn fields(&self) -> Record<'t, EeUnitsUnitClassUpgradeFields> {
        Record::from_ref(&self.upgrade().fields)
    }
    /// The stats' links record (`EeUnitsUnitClassUpgradeLinks`).
    pub fn links(&self) -> &'t crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks {
        &self.upgrade().links
    }
    pub fn range(&self) -> f32 {
        self.upgrade().fields.range
    }
    pub fn scale(&self) -> f32 {
        self.upgrade().fields.scale
    }
    pub fn max_hit_points(&self) -> i64 {
        self.upgrade().fields.max_hit_points as i64
    }
    pub fn power(&self) -> i64 {
        self.upgrade().fields.power as i64
    }
}
