//! Resolve saved scenario units and attribute sources, including the original
//! class when it differs from the current class.

use crate::ids::UnitHandle;
use crate::scenario::attribute::UnitParts;
use crate::scenario::host::ScenarioRead;

use super::world_views as views;

/// A saved scenario unit is addressed by its player bucket. Retain the
/// resolved handle and arena together only until the next game callback.
pub(super) struct SavedUnit<'a> {
    world: &'a crate::World,
    pub(super) handle: Option<UnitHandle>,
}

impl<'a> SavedUnit<'a> {
    pub(super) fn resolve(world: &'a crate::World, id: u32) -> Self {
        let handle = crate::units::uu_cases::scenario_unit_in(world, id);
        Self { world, handle }
    }

    /// A retained header must never fall back to an installed roster when
    /// its current publication has gone away during a callback.
    pub(super) fn published(world: &'a crate::World, id: u32) -> Self {
        Self { world, handle: crate::units::uu_cases::world_unit_in(world, id) }
    }

    pub(super) fn effect(&self) -> Option<super::effect::EffectUnit> {
        let view = crate::world::WorldView::header_of(self.world);
        views::effect_unit_in(self.world, view.as_ref(), self.handle)
    }

    pub(super) fn identity(&self) -> super::unit_change::UnitIdentity {
        super::unit_change::UnitIdentity::read(self.world, self.handle)
    }

    pub(super) fn selected_by(&self, player: Option<crate::ids::PlayerHandle>) -> bool {
        super::object_reads::selected_by(self.world, player, self.handle)
    }

    pub(super) fn attribute(&self, attribute: u32, percent: bool) -> i32 {
        read_attribute(self.world, self.handle, attribute, percent)
    }

    pub(super) fn living_handle(&self) -> Option<UnitHandle> {
        self.handle.filter(|&handle| self.world.units().get_by_handle(handle).is_some_and(|u| u.unit.mHitPoints > 0))
    }

    pub(super) fn complex_handle(&self) -> Option<UnitHandle> {
        crate::units::rec::complex_of(self.world, self.handle)
    }

    pub(super) fn target_tile(&self) -> Option<(UnitHandle, [i32; 2])> {
        let u = self.world.units().get_by_handle(self.handle)?;
        Some((self.handle?, [u.rts.mTileX, u.rts.mTileY]))
    }

    /// A graphic needs only the current part and whether it can originate a pair.
    pub(super) fn graphic_source(&self) -> Option<(UnitHandle, bool)> {
        let unit = crate::world::UnitView::from_world_handle(self.world, self.handle)?;
        Some((unit.key(), unit.complex_unit_in(self.world).is_some()))
    }

    pub(super) fn can_gather(&self, worker: Option<UnitHandle>) -> bool {
        let Some((unit, [x, y])) = self.target_tile() else { return false };
        crate::units::eu_body::gather_class_in(
            self.world,
            (UnitHandle::opt_u64(worker), unit.raw_u64()),
            (i64::from(x), i64::from(y)),
            (true, false),
        )
        .is_some()
    }

    #[cfg(not(test))]
    pub(super) fn filter_transport(
        &self,
        group: crate::ids::GroupId,
        lists: &mut super::run_state::EeScenarioRunLists,
    ) -> crate::units::ucbd_note::Note {
        lists.load.clear();
        let (class, transport) = self.prepare_transport(group, &mut lists.load);
        crate::units::ucn_noted::filter_loadable_list(
            self.world,
            class,
            &mut lists.load,
            transport,
            &mut lists.rejected,
        )
    }

    pub(super) fn prepare_transport(
        &self,
        group: crate::ids::GroupId,
        load: &mut Vec<u64>,
    ) -> (Option<crate::ids::UnitClassHandle>, u64) {
        let Self { world, handle } = *self;
        if let Some(group) = world.groups().get(group) {
            load.extend(group.units.iter().filter(|&&unit| Some(unit) != handle).map(|unit| unit.raw_u64()));
        }
        let Some(unit) = world.units().get_by_handle(handle) else { return (None, 0) };
        let class = unit.unit.mUnitClass.and_then(|id| world.class(id)).filter(|c| {
            crate::units::kinds::EE_UNIT_CLASS_KINDS
                .get(c.fields.mCategory as usize)
                .is_some_and(|bits| *bits & crate::units::kinds::EE_CLASS_KIND_TRANSPORT != 0)
        });
        (class.map(crate::world::UnitClass::as_handle), world.units().handle_of_opt(unit.unit.mComplexUnit))
    }
}

#[cfg(not(test))]
impl SavedUnit<'_> {
    pub(super) fn transform(&self) -> Option<ee_base::math::types::GeTransformation> {
        views::unit_transform(self.world, self.handle)
    }
    pub(super) fn unit_tile(&self) -> (i32, i32) {
        views::unit_tile(self.world, self.handle)
    }
    pub(super) fn line_of_sight(&self) -> f32 {
        views::line_of_sight(self.world, self.handle)
    }
    pub(super) fn object_unit(&self) -> Option<super::host::ObjectUnit> {
        views::object_unit(self.world, self.handle)
    }
    pub(super) fn footprint_distance(&self, tile: (i32, i32)) -> f32 {
        crate::units::uu_ffi::footprint_distance_in(self.world, self.handle, tile)
    }
    pub(super) fn nearest_tile(&self, other: u32) -> (i32, i32) {
        let other = Self::resolve(self.world, other);
        let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(
            self.world,
            (UnitHandle::opt_u64(self.handle), UnitHandle::opt_u64(other.handle)),
        );
        (x as i32, y as i32)
    }
    pub(super) fn town_patrol(&self) -> Option<(crate::ids::PatrolGroupId, UnitHandle)> {
        let (group, town) =
            crate::units::player_body::nearest_patrol(self.world, UnitHandle::opt_u64(self.complex_handle()))?;
        Some((group, UnitHandle::from_u64(town)?))
    }
}

impl<'w> UnitParts<'w> {
    fn resolve(world: &'w crate::World, id: crate::ids::UnitId) -> Option<Self> {
        let unit = world.units().get(id)?;
        let complex = unit.unit.mComplexUnit.and_then(|cid| world.units().get(cid));
        let stats = world.upgrade(crate::ids::StatsHandle::opt_raw(unit.unit.mStats) as u64);
        let class = unit.unit.mUnitClass.and_then(|cid| world.class(cid));
        let stats_class = stats.and_then(|s| s.class_id()).and_then(|cid| world.class(cid));
        Some(Self { unit, complex, stats, class, stats_class })
    }
}

/// Evaluate a native attribute without re-entering the host for each member.
pub(super) fn read_attribute(world: &crate::World, unit: Option<UnitHandle>, attribute: u32, percent: bool) -> i32 {
    crate::scenario::world_views::unit_id_in(world, unit)
        .and_then(|id| UnitParts::resolve(world, id))
        .map_or(0, |parts| parts.attribute(attribute, percent))
}

/// Class filters only inspect the class table and unit sets. These reads can
/// run on the same borrowed world as the player's unit list.
pub(super) fn class_read(world: &crate::World, op: ScenarioRead) -> Option<i64> {
    use crate::app::unit_sets::{contains_in, count_in, set_handle_in};
    let class = |index: i32, field: fn(&crate::world::unit_class_fields::EeUnitsUnitClassFields) -> i64| {
        let slot = usize::try_from(index).ok()?;
        world.unit_classes().at(slot).map(|row| field(&row.fields))
    };
    match op {
        ScenarioRead::ClassCount => Some(world.unit_classes().len() as i64),
        ScenarioRead::ClassExists(a) => Some(class(a, |_| 1).unwrap_or_default()),
        ScenarioRead::ClassTileSize(a) => Some(class(a, |k| i64::from(k.mTileSize)).unwrap_or_default()),
        ScenarioRead::ClassSelectable(a) => Some(class(a, |k| i64::from(k.mIsScenarioSelectable)).unwrap_or_default()),
        ScenarioRead::ClassCategory(a) => class(a, |k| i64::from(k.mCategory)),
        ScenarioRead::ClassEpoch(a) => class(a, |k| i64::from(k.mEpoch)),
        ScenarioRead::ClassFamily(a) => class(a, |k| i64::from(k.mFamily)),
        ScenarioRead::ClassAiKind(a) => class(a, |k| i64::from(k.mAIKind)),
        ScenarioRead::ClassType(a) => class(a, |k| i64::from(k.mUnitType as i32)),
        ScenarioRead::CategoryInSet(category, set) => {
            Some(i64::from(contains_in(world, set as u32 as usize, category as u32)))
        }
        ScenarioRead::UnitSetCount => Some(count_in(world) as i64),
        ScenarioRead::UnitSetHas(set, category) => {
            let index = set as u32 as usize;
            Some(if set_handle_in(world, index).is_none() {
                -1
            } else {
                i64::from(contains_in(world, index, category as u32))
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn class_queries_preserve_holes_negative_indices_and_signed_type_ids() {
        let sim_world = &mut crate::World::new();
        let owner = crate::scenario::world_views::TestOwner::new();
        owner.update(|world| {
            let mut row = crate::world::UnitClass::new();
            row.fields.mUnitType = u32::MAX;
            row.fields.mEpoch = -2;
            row.fields.mTileSize = 4;
            row.fields.mIsScenarioSelectable = true;
            world.unit_classes_mut().insert(crate::ids::ClassId::new(1), row);
        });
        use ScenarioRead::*;
        let query = |op| owner.inspect(|world| class_read(world, op));
        assert_eq!(query(ClassCount), Some(2));
        assert_eq!(query(ClassExists(-1)), Some(0));
        assert_eq!(query(ClassSelectable(0)), Some(0));
        assert_eq!(query(ClassSelectable(1)), Some(1));
        assert_eq!(query(ClassType(1)), Some(-1));
        assert_eq!(query(ClassTileSize(1)), Some(4));
        assert_eq!(query(ClassTileSize(-1)), Some(0));
        assert_eq!(query(ClassEpoch(1)), Some(-2));
        assert_eq!(query(ClassFamily(0)), None);
        assert_eq!(query(ClassCategory(65537)), None);
        assert_eq!(query(ObjectUnitCount(0)), None);
        owner.inspect(|world| {
            let mut catalog = crate::scenario::world_views::Catalog(world);
            assert_eq!(crate::scenario::object::eligible_classes(&mut catalog, 0, sim_world), [-1]);
        });
    }

    #[test]
    fn saved_target_keeps_part_tile_and_checks_liveness_separately() {
        let sim_world = &mut crate::World::new();
        let owner = crate::scenario::world_views::TestOwner::new();
        owner.scene().records(
            |records| {
                let missing = records.saved(u32::MAX);
                assert_eq!(missing.target_tile(), None);
                assert!(!missing.can_gather(None));
                assert_eq!(
                    missing.prepare_transport(crate::ids::GroupId::from_parts(9, 1), &mut Vec::new()),
                    (None, 0)
                );
                assert_eq!(missing.attribute(33, true), 0);
            },
            sim_world,
        );
        let handle = owner.update(|world| {
            let (complex, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            let mut part = Box::new(crate::world::Unit::new(false));
            part.rts.mTileX = 15;
            part.rts.mTileY = 7;
            part.unit.mHitPoints = 0;
            part.unit.mComplexUnit = Some(complex);
            world.units_mut().insert(part, false).1
        });
        owner.inspect(|world| {
            let target = SavedUnit { world, handle: UnitHandle::from_u64(handle) };
            assert_eq!(target.target_tile(), Some((UnitHandle::from_u64(handle).unwrap(), [15, 7])));
            assert_eq!(target.living_handle(), None);
            assert!(target.complex_handle().is_some());
            let load = target.prepare_transport(crate::ids::GroupId::from_parts(9, 1), &mut Vec::new());
            assert_eq!(load, (None, UnitHandle::opt_u64(target.complex_handle())));
        });
    }

    #[test]
    fn trigger_attribute_reads_do_not_reenter_the_registered_world() {
        use crate::ids::{ClassId, StatsHandle};
        use crate::world::{Unit, UnitClass, UnitClassUpgrade};

        // Carrier Strike and The Meat Grinder evaluate a unit attribute on the first tick.
        // Resolve both classes through the locked owner so a nested world read panics.
        let owner = crate::scenario::world_views::TestOwner::new();
        let (id, handle, upgrade) = owner.update(|w| {
            let mut base = UnitClass::new();
            base.fields.mHitPoints = 90;
            w.unit_classes_mut().insert(ClassId::new(0), base);
            let mut current = UnitClass::new();
            current.fields.mHitPoints = 60;
            w.unit_classes_mut().insert(ClassId::new(1), current);

            let mut stats = UnitClassUpgrade::new(Some(ClassId::new(0)));
            stats.fields.mMaxHitPoints = 120;
            let upgrade = w.register_upgrade(stats);
            let mut unit = Box::new(Unit::new(false));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mUnitClass = Some(ClassId::new(1));
            unit.unit.mStats = StatsHandle::from_u64(upgrade);
            let (id, handle) = w.units_mut().insert(unit, false);
            (id, handle, upgrade)
        });

        owner.inspect(|w| {
            assert_eq!(read_attribute(w, None, 33, false), 0);
            assert_eq!(read_attribute(w, UnitHandle::from_u64(handle), 33, false), 30);
            // Attribute 33 is the upgrade bonus as a percentage of the current class.
            assert_eq!(read_attribute(w, UnitHandle::from_u64(handle), 33, true), 50);
        });

        owner.update(|w| {
            w.units_mut().remove(id);
            w.remove_upgrade(upgrade);
        });
    }

    #[test]
    fn attributes_borrow_the_current_and_upgrade_classes_and_complex_owner() {
        use crate::ids::{ClassId, StatsHandle};
        use crate::world::{Unit, UnitClass, UnitClassUpgrade};
        let mut world = crate::World::new();
        let base = ClassId::new(1);
        let current = ClassId::new(2);
        for (id, hp) in [(base, 90), (current, 60)] {
            let mut class = UnitClass::new();
            class.fields.mHitPoints = hp;
            world.unit_classes_mut().insert(id, class);
        }
        let mut upgrade = UnitClassUpgrade::new(Some(base));
        upgrade.fields.mMaxHitPoints = 120;
        let stats = world.register_upgrade(upgrade);
        let mut owner = Box::new(Unit::new(true));
        owner.complex.mUnitVariables = vec![6, -3];
        owner.physical_model.scale = 2.9;
        let (cid, _) = world.units_mut().insert(owner, false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(cid);
        part.unit.mUnitClass = Some(current);
        part.unit.mStats = StatsHandle::from_u64(stats);
        part.unit.mHitPoints = 30;
        let (id, _) = world.units_mut().insert(part, false);
        let parts = UnitParts::resolve(&world, id).unwrap();
        assert_eq!(parts.attribute(0, true), 25);
        assert_eq!(parts.attribute(13, false), 2);
        assert_eq!(parts.attribute(18, false), -3);
        assert_eq!(parts.attribute(19, false), 0);
        assert_eq!(parts.attribute(33, false), 30);
        assert_eq!(parts.attribute(33, true), 50);
        assert!(UnitParts::resolve(&crate::World::new(), id).is_none());
        world.remove_upgrade(stats);
        assert_eq!(UnitParts::resolve(&world, id).unwrap().attribute(0, true), 30);
    }
}
