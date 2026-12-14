//! The scenario host's unit reads answered from the world views (calamities and scenario lane, round 4): what
//! `EESMUnitField` (EESMObject.cpp) read of a unit, its complex unit, its upgrade and a class for
//! `EESMObject::GetUnitAttribute` ([`ScenarioRead::UnitField`]). The field adapter leaves variables
//! and model scale to its host. The native attribute reader borrows both from the same complex unit.
//!
//! The answers are the C++'s `int64_t` conversions: a `long` sign-extended, an `unsigned long` zero-extended, a
//! `(long)` cast of an `unsigned long` sign-extended from 32 bits, a `bool` 0 or 1, a `float` its bits.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::attribute::*;
use crate::scenario::host::ScenarioRead;

/// The body of [`unit_field_in`] over the records of one source: `$get!(record, member)` reads a member, `$unit` is the
/// unit's record, `$complex`, `$stats` and `$class` (the unit's class, or the upgrade's for
/// `UnitField::UpgradeClass`) options of theirs, `$cargo` the cargo count.
macro_rules! unit_field_body {
    ($field:expr, $unit:expr, $complex:expr, $stats:expr, $class:expr, $cargo:expr, $get:ident) => {{
        let bits = |v: f32| v.to_bits() as i64;
        let c = $complex;
        let s = $stats;
        let k = $class;
        Some(match $field {
            UnitField::Variable(_) | UnitField::Scale => return None,
            UnitField::StatsArmor(index) => {
                let armor: [f32; 6] = $get!(s?, mArmor);
                bits(*armor.get(index as usize)?)
            }
            UnitField::HasComplex => c.is_some() as i64,
            UnitField::HasStats => s.is_some() as i64,
            UnitField::HasClass => k.is_some() as i64,
            UnitField::HitPoints => $get!($unit, mHitPoints) as i64,
            UnitField::ResourceType => $get!($unit, mResourceType) as i64,
            UnitField::ResourceAmount => $get!($unit, mResourceAmount) as i64,
            UnitField::FlightTime => $get!(c?, mFlightTime) as i64,
            UnitField::Cargo => $cargo as i32 as i64,
            UnitField::Garrison => $get!(c?, mGarrisonCount) as i64,
            UnitField::Ammunition => $get!(c?, mAmmunition) as i32 as i64,
            UnitField::Paused => $get!(c?, mIsAnimationPaused) as i64,
            UnitField::ReloadTimer => $get!(c?, mReloadTimer) as i64,
            UnitField::Power => $get!(c?, mPower) as i64,
            UnitField::Rotting => $get!(c?, mRottingAwayTime) as i64,
            UnitField::Built => $get!(c?, mIsBuilt) as i64,
            UnitField::StatsMaxHitPoints => $get!(s?, mMaxHitPoints) as i64,
            UnitField::StatsCarry => $get!(s?, mCarryAmount) as i64,
            UnitField::StatsFlightTime => $get!(s?, mFlightTime) as i64,
            UnitField::StatsMaxCarry => $get!(s?, mMaxObjectCarry) as i64,
            UnitField::StatsReload => $get!(s?, mReloadTime) as i64,
            UnitField::StatsScale => bits($get!(s?, mScale)),
            UnitField::StatsPower => $get!(s?, mPower) as i64,
            UnitField::StatsAttack => bits($get!(s?, mAttack)),
            UnitField::StatsWorkRate => $get!(s?, mWorkRate) as i64,
            UnitField::StatsLeadership => bits($get!(s?, mLeadership)),
            UnitField::StatsRepair => $get!(s?, mRepairRate) as i64,
            UnitField::StatsHealing => $get!(s?, mHealingPoints) as i64,
            UnitField::StatsRange => bits($get!(s?, mRange)),
            UnitField::StatsLineOfSight => bits($get!(s?, mLineOfSight)),
            UnitField::StatsVelocity => bits($get!(s?, mMaxVelocity)),
            UnitField::StatsInitialized => $get!(s?, mIsInitialized) as i64,
            UnitField::StatsCameraFocus => bits($get!(s?, mCameraFocus)),
            UnitField::Class(key) | UnitField::UpgradeClass(key) => match key {
                ClassField::Armor(index) => {
                    let armor: [i32; 6] = $get!(k?, mArmor);
                    *armor.get(index as usize)? as i64
                }
                ClassField::Garrison => $get!(k?, mGarrisonCapacity) as i64,
                ClassField::Ammunition => $get!(k?, mAmmunition) as i64,
                ClassField::Rotting => $get!(k?, mRottingTime) as i64,
                ClassField::Power => $get!(k?, mPower) as i64,
                ClassField::Reload => $get!(k?, mReloadTime) as i64,
                ClassField::Attack => $get!(k?, mAttack) as i64,
                ClassField::WorkRate => $get!(k?, mWorkRate) as i64,
                ClassField::FlightTime => $get!(k?, mFlightTime) as i64,
                ClassField::Leadership => $get!(k?, mLeadership) as i64,
                ClassField::MaxCarry => $get!(k?, mMaxObjectCarry) as i64,
                ClassField::Repair => $get!(k?, mRepairRate) as i64,
                ClassField::HitPoints => $get!(k?, mHitPoints) as i64,
                ClassField::Carry => $get!(k?, mCarryAmount) as i64,
                ClassField::Healing => $get!(k?, mHealingPoints) as i64,
                ClassField::Range => bits($get!(k?, mRange)),
                ClassField::LineOfSight => bits($get!(k?, mLineOfSight)),
                ClassField::Velocity => bits($get!(k?, mMaxVelocity)),
                ClassField::Transport => $get!(k?, mTransportCapacity) as i64,
                ClassField::Weight => $get!(k?, mWeight) as i64,
                ClassField::TileSize => $get!(k?, mTileSize) as i64,
                ClassField::Cruise => bits($get!(k?, mCruiseAltitude)),
                ClassField::MinRange => bits($get!(k?, mMinRange)),
                ClassField::Air => $get!(k?, mCanEnterAirTransports) as i64,
                ClassField::Land => $get!(k?, mCanEnterLandTransports) as i64,
                ClassField::Sea => $get!(k?, mCanEnterSeaTransports) as i64,
                ClassField::Fortress => $get!(k?, mCanEnterFortresses) as i64,
            },
        })
    }};
}

/// All the sources for one attribute, resolved in one World. The stats can still
/// refer to a different class after an upgrade, so keep both class records.
struct UnitParts<'w> {
    unit: &'w crate::world::Unit,
    complex: Option<&'w crate::world::Unit>,
    stats: Option<&'w crate::world::UnitClassUpgrade>,
    class: Option<&'w crate::world::UnitClass>,
    stats_class: Option<&'w crate::world::UnitClass>,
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

    fn field(&self, field: UnitField) -> Option<i64> {
        macro_rules! get {
            ($record:expr, $member:ident) => {
                $record.$member
            };
        }
        let class = if matches!(field, UnitField::UpgradeClass(_)) { self.stats_class } else { self.class };
        unit_field_body!(
            field,
            &self.unit.unit,
            self.complex.map(|c| &c.complex),
            self.stats.map(|s| &s.fields),
            class.map(|k| &k.fields),
            self.complex.map_or(0, |c| c.complex.mCargo.len()),
            get
        )
    }

    fn attribute(&self, attribute: u32, percent: bool) -> i32 {
        let mut read = |field| {
            self.field(field).unwrap_or_else(|| {
                // Match the fallback in object_reads::compose, including a short variable vector.
                let Some(c) = self.complex else { return 0 };
                if let UnitField::Variable(index) = field {
                    c.complex.mUnitVariables.get(index as usize).copied().map_or(0, i64::from)
                } else {
                    i64::from(c.physical_model.scale.to_bits())
                }
            })
        };
        attribute_from(&mut read, attribute, percent)
    }
}

/// `EESMUnitField(unit, field)` from a borrowed world (None for the host's fallback).
pub fn unit_field_id_in(world: &crate::World, id: crate::ids::UnitId, field: UnitField) -> Option<i64> {
    UnitParts::resolve(world, id)?.field(field)
}

pub fn unit_field_in(world: &crate::World, unit: u64, field: UnitField) -> Option<i64> {
    let id = crate::scenario::world_views::unit_id_in(world, unit)?;
    unit_field_id_in(world, id, field)
}

/// Evaluate a native attribute without re-entering the host for each member.
pub(super) fn read_attribute(unit: u64, attribute: u32, percent: bool) -> i32 {
    crate::scenario::world_views::read_world(|world| {
        crate::scenario::world_views::unit_id_in(world, unit)
            .and_then(|id| UnitParts::resolve(world, id))
            .map_or(0, |parts| parts.attribute(attribute, percent))
    })
}

/// The read ops the world views answer (the rest are the host's): `cpp(op)` asks the host for the context's unit
/// (`ScenarioRead::ContextUnit`); None when the host must answer (a member no record holds, an index the arrays
/// do not have).
pub(super) fn read(cpp: &mut dyn FnMut(ScenarioRead) -> i64, op: ScenarioRead) -> Option<i64> {
    use crate::scenario::host::*;
    use crate::world::ClassView;
    let pack = |x: i64, y: i64| (x as u32 as i64) | (((y as u32) as u64) << 32) as i64;
    match op {
        ScenarioRead::UnitField(_) | ScenarioRead::UnitTile | ScenarioRead::UnitHasComplex => {
            let h = cpp(ScenarioRead::ContextUnit) as u64;
            return crate::scenario::world_views::read_world(|w| {
                let id = crate::scenario::world_views::unit_id_in(w, h)?;
                match op {
                    ScenarioRead::UnitField(a) => unit_field_id_in(w, id, a),
                    _ => {
                        let u = w.units().get(id)?;
                        Some(if op == ScenarioRead::UnitTile {
                            pack(u.rts.mTileX as i64, u.rts.mTileY as i64)
                        } else {
                            u.unit.mComplexUnit.is_some() as i64
                        })
                    }
                }
            });
        }
        _ => {}
    }
    crate::scenario::world_views::with_read(|t| {
        let class = |a: i32| if a < 0 { None } else { ClassView::by_index(t, a as usize) };
        match op {
            ScenarioRead::ClassCount => Some(ClassView::count(t) as i64),
            ScenarioRead::ClassExists(a) => Some(class(a).is_some() as i64),
            ScenarioRead::ClassSelectable(a) => {
                Some(class(a).is_some_and(|k| k.unit_class().fields.mIsScenarioSelectable) as i64)
            }
            ScenarioRead::ClassCategory(a) => Some(class(a)?.category() as i64),
            ScenarioRead::ClassEpoch(a) => Some(class(a)?.unit_class().fields.mEpoch as i64),
            ScenarioRead::ClassFamily(a) => Some(class(a)?.family() as i64),
            ScenarioRead::ClassAiKind(a) => Some(class(a)?.ai_kind() as i64),
            ScenarioRead::ClassType(a) => Some(class(a)?.unit_type() as i32 as i64),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
    use crate::world::unit_class_fields::EeUnitsUnitClassFields;
    use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsUnitFields};

    macro_rules! get {
        ($record:expr, $member:ident) => {
            $record.$member
        };
    }

    fn field(
        f: UnitField,
        u: &EeUnitsUnitFields,
        c: Option<&EeUnitsComplexUnitFields>,
        s: Option<&EeUnitsUnitClassUpgradeFields>,
        k: Option<&EeUnitsUnitClassFields>,
    ) -> Option<i64> {
        unit_field_body!(f, u, c, s, k, 3usize, get)
    }

    #[test]
    fn the_fields_convert_as_the_cpp_returned_them() {
        let u = EeUnitsUnitFields { mHitPoints: -5, mResourceType: 0xffff_fff0, ..Default::default() };
        let c = EeUnitsComplexUnitFields { mAmmunition: 0xffff_ffff, mIsBuilt: true, ..Default::default() };
        let mut s = EeUnitsUnitClassUpgradeFields { mRange: 2.5, ..Default::default() };
        s.mArmor[2] = 1.5;
        let mut k = EeUnitsUnitClassFields { mCanEnterFortresses: true, ..Default::default() };
        k.mArmor[5] = -7;
        let all = |f| field(f, &u, Some(&c), Some(&s), Some(&k));
        assert_eq!(all(UnitField::HitPoints), Some(-5));
        assert_eq!(all(UnitField::ResourceType), Some(0xffff_fff0));
        assert_eq!(all(UnitField::Ammunition), Some(0xffff_ffffu32 as i32 as i64));
        assert_eq!(all(UnitField::Built), Some(1));
        assert_eq!(all(UnitField::Cargo), Some(3));
        assert_eq!(all(UnitField::StatsRange), Some(2.5f32.to_bits() as i64));
        assert_eq!(all(UnitField::StatsArmor(2)), Some(1.5f32.to_bits() as i64));
        assert_eq!(all(UnitField::Class(ClassField::Armor(5))), Some(-7));
        assert_eq!(all(UnitField::UpgradeClass(ClassField::Fortress)), Some(1));
        assert_eq!(all(UnitField::HasComplex), Some(1));
        assert_eq!(all(UnitField::StatsArmor(6)), None);
    }

    #[test]
    fn the_cpp_keeps_the_variables_and_the_scale_and_a_missing_part_has_no_answer() {
        let u = EeUnitsUnitFields::default();
        let c = EeUnitsComplexUnitFields::default();
        assert_eq!(field(UnitField::Variable(1), &u, Some(&c), None, None), None);
        assert_eq!(field(UnitField::Scale, &u, Some(&c), None, None), None);
        assert_eq!(field(UnitField::HasStats, &u, None, None, None), Some(0));
        assert_eq!(field(UnitField::StatsPower, &u, None, None, None), None);
    }

    #[test]
    fn trigger_attribute_reads_do_not_reenter_the_registered_world() {
        use crate::ids::{ClassId, StatsHandle};

        use crate::scenario::world_views::{read_world, write_world};
        use crate::world::{Unit, UnitClass, UnitClassUpgrade};

        // Carrier Strike and The Meat Grinder evaluate a unit attribute on the first tick.
        // Resolve both classes through the registered World so a second global read panics.
        let mut base = UnitClass::new();
        base.fields.mHitPoints = 90;
        let mut current = UnitClass::new();
        current.fields.mHitPoints = 60;
        let (_classes, _) = crate::world::unit_class::install_test_classes(vec![Some(base), Some(current)]);
        let (id, handle, upgrade) = write_world(|w| {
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

        let mut context = |op| {
            assert_eq!(op, ScenarioRead::ContextUnit);
            read_world(|w| w.units().handle_of(id).unwrap() as i64)
        };
        let mut field = |key| read(&mut context, ScenarioRead::UnitField(key));
        assert_eq!(field(UnitField::HasClass), Some(1));
        assert_eq!(field(UnitField::Class(ClassField::HitPoints)), Some(60));
        assert_eq!(field(UnitField::UpgradeClass(ClassField::HitPoints)), Some(90));
        // Attribute 33 is the upgrade bonus as a percentage of the current class.
        assert_eq!(read_attribute(handle, 33, true), 50);

        write_world(|w| {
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
        let (id, h) = world.units_mut().insert(part, false);
        let parts = UnitParts::resolve(&world, id).unwrap();
        assert_eq!(parts.attribute(0, true), 25);
        assert_eq!(parts.attribute(13, false), 2);
        assert_eq!(parts.attribute(18, false), -3);
        assert_eq!(parts.attribute(19, false), 0);
        assert_eq!(parts.attribute(33, false), 30);
        assert_eq!(parts.attribute(33, true), 50);
        assert_eq!(unit_field_in(&world, h, UnitField::Class(ClassField::HitPoints)), Some(60));
        assert_eq!(unit_field_in(&crate::World::new(), h, UnitField::Class(ClassField::HitPoints)), None);
        world.remove_upgrade(stats);
        assert_eq!(UnitParts::resolve(&world, id).unwrap().attribute(0, true), 30);
    }
}
