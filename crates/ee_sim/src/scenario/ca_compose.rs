//! Resolve class attributes, upgrades and pending effects through the
//! scenario world. Attribute arithmetic lives in class_attribute.rs.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::world_route::WorldOp;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;

// ---- the statements (handles are the objects' addresses)
// the attributes (kSMUnitAttribute*)
const SHOCK_ARMOR_PLUS: i64 = 20;
const RELOAD_TIME_PLUS: i64 = 26;
const ATTACK_PLUS: i64 = 27;
const WORK_RATE_PLUS: i64 = 28;
const FLIGHT_TIME_PLUS: i64 = 29;
const LEADERSHIP_PLUS: i64 = 30;
const MAX_OBJECTS_CARRIED_PLUS: i64 = 31;
const REPAIR_PLUS: i64 = 32;
const HIT_POINTS_PLUS: i64 = 33;
const CARRY_AMOUNT_PLUS: i64 = 34;
const HEALING_PLUS: i64 = 35;
const RANGE_PLUS: i64 = 36;
const LINE_OF_SIGHT_PLUS: i64 = 37;
const MAX_VELOCITY_PLUS: i64 = 38;
const POWER_PLUS: i64 = 39;
const ANIMAL_AI_ACTIVE_PLUS: i64 = 40;
const CAMERA_FOCUS_PLUS: i64 = 41;
// kSMEffectObject, kSMObjectActionUnitAttribute
const EFFECT_OBJECT: u32 = 1;
const OBJECT_ACTION_UNIT_ATTRIBUTE: u32 = 8;

fn set_herd_activity(world: &mut crate::World, herds: &[usize], active: bool) {
    let areas = world.areas_mut();
    for &herd in herds.iter().rev() {
        if let Some(fields) = areas.herd_fields_mut(herd as u64) {
            fields.mIsActive = active;
        }
    }
}

/// One upgrade number by attribute (`kSMEClassFields`): a `long`, a `float`, an armor, or the animal AI flag.
enum Field {
    Long(fn(&mut EeUnitsUnitClassUpgradeFields) -> &mut i32),
    Float(fn(&mut EeUnitsUnitClassUpgradeFields) -> &mut f32),
    Armor(usize),
    Flag,
}

fn field(attribute: i64) -> Option<Field> {
    Some(match attribute {
        20..=25 => Field::Armor((attribute - SHOCK_ARMOR_PLUS) as usize),
        RELOAD_TIME_PLUS => Field::Long(|u| &mut u.mReloadTime),
        ATTACK_PLUS => Field::Float(|u| &mut u.mAttack),
        WORK_RATE_PLUS => Field::Long(|u| &mut u.mWorkRate),
        FLIGHT_TIME_PLUS => Field::Long(|u| &mut u.mFlightTime),
        LEADERSHIP_PLUS => Field::Float(|u| &mut u.mLeadership),
        MAX_OBJECTS_CARRIED_PLUS => Field::Long(|u| &mut u.mMaxObjectCarry),
        REPAIR_PLUS => Field::Long(|u| &mut u.mRepairRate),
        HIT_POINTS_PLUS => Field::Long(|u| &mut u.mMaxHitPoints),
        CARRY_AMOUNT_PLUS => Field::Long(|u| &mut u.mCarryAmount),
        HEALING_PLUS => Field::Long(|u| &mut u.mHealingPoints),
        RANGE_PLUS => Field::Float(|u| &mut u.mRange),
        LINE_OF_SIGHT_PLUS => Field::Float(|u| &mut u.mLineOfSight),
        MAX_VELOCITY_PLUS => Field::Float(|u| &mut u.mMaxVelocity),
        POWER_PLUS => Field::Long(|u| &mut u.mPower),
        ANIMAL_AI_ACTIVE_PLUS => Field::Flag,
        CAMERA_FOCUS_PLUS => Field::Float(|u| &mut u.mCameraFocus),
        _ => return None,
    })
}

/// The class's base of attribute `attribute` as the percent reads it (`SMEBits((float)...)`).
fn base(c: &EeUnitsUnitClassFields, attribute: i64) -> f32 {
    match attribute {
        RELOAD_TIME_PLUS => c.mReloadTime as f32,
        ATTACK_PLUS => c.mAttack as f32,
        WORK_RATE_PLUS => c.mWorkRate as f32,
        FLIGHT_TIME_PLUS => c.mFlightTime as f32,
        LEADERSHIP_PLUS => c.mLeadership as f32,
        MAX_OBJECTS_CARRIED_PLUS => c.mMaxObjectCarry as f32,
        REPAIR_PLUS => c.mRepairRate as f32,
        HIT_POINTS_PLUS => c.mHitPoints as f32,
        CARRY_AMOUNT_PLUS => c.mCarryAmount as f32,
        HEALING_PLUS => c.mHealingPoints as f32,
        RANGE_PLUS => c.mRange,
        LINE_OF_SIGHT_PLUS => c.mLineOfSight,
        MAX_VELOCITY_PLUS => c.mMaxVelocity,
        POWER_PLUS => c.mPower as f32,
        // an armor (the only other attribute the percent reads a base for)
        _ => c.mArmor[((attribute - SHOCK_ARMOR_PLUS) as usize).min(5)] as f32,
    }
}

/// The class operation `op` composed from lower-level requests, or `None` for the
/// other operations.
pub fn compose(
    cpp: &mut dyn FnMut(WorldOp) -> i64,
    mut with_class_fields: impl FnMut(i64, &mut dyn FnMut(&EeUnitsUnitClassFields)),
    mut with_upgrade_fields: impl FnMut(i64, &mut dyn FnMut(&mut EeUnitsUnitClassUpgradeFields)),
    op: WorldOp,
) -> Option<i64> {
    let (player_slot, unit_type) = match op {
        WorldOp::CaModify(slot, ty, ..) | WorldOp::CaPending(slot, ty, ..) | WorldOp::CaCapture(slot, ty, ..) => {
            (slot, ty)
        }
        _ => return None,
    };
    let w = cpp;
    let player = if player_slot >= 0 { w(WorldOp::Player(player_slot)) } else { 0 };
    let upgrade = if player != 0 && unit_type >= 0 { w(WorldOp::Upgrade(player, unit_type)) } else { 0 };
    if let WorldOp::CaCapture(_, _, attribute, arg3, arg4, arg5) = op {
        // TEST ONLY: SMCU (ee/EEScenarioCapture.h)
        let id = if player != 0 { w(WorldOp::PlayerId(player)) as i32 } else { -1 };
        let mut unit_type = -1;
        if upgrade != 0 {
            let class = w(WorldOp::AttributeClass(upgrade));
            with_class_fields(class, &mut |c| unit_type = c.mUnitType as i32);
        }
        let p_id_type = (id as u32 as i64) | ((unit_type as u32 as i64) << 32);
        let p_a3_a4 = (arg3 as u32 as i64) | ((arg4 as u32 as i64) << 32);
        w(WorldOp::Capture(attribute, p_id_type, p_a3_a4, player, upgrade, arg5 as u32 as i64));
        return Some(0);
    }
    if let WorldOp::CaPending(_, _, attribute, arg3, arg4, arg5) = op {
        let class = w(WorldOp::AttributeClass(upgrade));
        let mut unit_type = 0;
        with_class_fields(class, &mut |c| unit_type = c.mUnitType);
        let id = w(WorldOp::PlayerId(player)) as i32;
        let effect = w(WorldOp::EffectNew) as u64;
        let eid = crate::ids::ScenarioElementId::from_raw(w(WorldOp::AttributeEffectFields(effect)) as u64)
            .expect("live effect id");
        crate::scenario::store::with_effect_mut(eid, |ef| {
            let e = &mut ef.mFields;
            e.mAttributeUnit = u32::MAX;
            e.mType = EFFECT_OBJECT;
            e.mObjectAction = OBJECT_ACTION_UNIT_ATTRIBUTE;
            e.mAttributeUnitType = unit_type;
            e.mAttributePlayer = id;
            e.mObject = 0;
            e.mAttribute = attribute;
            e.mUsesPercent = arg3;
            e.mAttributeAmount = arg4 as u32;
            e.mAttributeMode = arg5 as u32;
        });
        w(WorldOp::EffectAdd(effect));
        w(WorldOp::EffectFree(effect));
        return Some(0);
    }
    let WorldOp::CaModify(_, _, attribute, percent, amount, mode) = op else { return None };
    if upgrade == 0 {
        return Some(0);
    }
    let attribute = i64::from(attribute);
    let Some(field) = field(attribute) else { return Some(1) };
    let class = w(WorldOp::AttributeClass(upgrade));
    let mut base_value = 0.;
    if !matches!(attribute, ANIMAL_AI_ACTIVE_PLUS | CAMERA_FOCUS_PLUS) {
        with_class_fields(class, &mut |c| base_value = base(c, attribute));
    }
    let adjustment = crate::scenario::class_attribute::Adjustment { percent, amount, add: mode == 0 };
    match field {
        Field::Long(get) => with_upgrade_fields(upgrade, &mut |u| {
            let current = get(u);
            *current = match attribute {
                HIT_POINTS_PLUS => adjustment.hit_points(base_value, *current),
                FLIGHT_TIME_PLUS => adjustment.flight_time(base_value, *current),
                _ => adjustment.integer(base_value, *current),
            };
        }),
        Field::Armor(i) => {
            with_upgrade_fields(upgrade, &mut |u| u.mArmor[i] = adjustment.armor(base_value, u.mArmor[i]))
        }
        Field::Float(get) => {
            let mut current = 0.;
            with_upgrade_fields(upgrade, &mut |u| current = *get(u));
            let result = match attribute {
                MAX_VELOCITY_PLUS => adjustment.velocity(base_value, current),
                CAMERA_FOCUS_PLUS => adjustment.camera(current),
                _ => adjustment.scalar(base_value, current),
            };
            match attribute {
                RANGE_PLUS => {
                    w(WorldOp::SetRange(upgrade, result));
                }
                MAX_VELOCITY_PLUS => {
                    w(WorldOp::SetVelocity(upgrade, result));
                }
                LINE_OF_SIGHT_PLUS => {
                    // the sight leaves the map before the change and comes back after it
                    let mut units = Vec::new();
                    let mut node = w(WorldOp::AttributeFirstUnit(player));
                    while node != 0 {
                        if w(WorldOp::AttributeUnitComplex(node)) != 0 && w(WorldOp::UnitClass(node)) == class {
                            w(WorldOp::SightOff(node));
                            units.push(node);
                        }
                        node = w(WorldOp::AttributeNextUnit(node));
                    }
                    with_upgrade_fields(upgrade, &mut |u| u.mLineOfSight = result);
                    for unit in units {
                        w(WorldOp::SightOn(unit));
                    }
                }
                _ => with_upgrade_fields(upgrade, &mut |u| *get(u) = result),
            }
        }
        Field::Flag => {
            with_upgrade_fields(upgrade, &mut |u| u.mIsInitialized = adjustment.flag(u.mIsInitialized));
            let mut unit_type = 0;
            with_class_fields(class, &mut |c| unit_type = c.mUnitType as i32);
            let herds = crate::units::player_lists::herds_of_type(player as u64, unit_type);
            // The snapshot outlives the player borrow. Read the flag after resolving the class.
            let mut active = false;
            with_upgrade_fields(upgrade, &mut |u| active = u.mIsInitialized);
            if !herds.is_empty() {
                crate::scenario::world_views::write_world(|world| set_herd_activity(world, &herds, active));
            }
        }
    }
    Some(1)
}

#[cfg(test)]
#[path = "ca_compose_tests.rs"]
mod tests;
