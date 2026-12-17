//! A cloak owns a generated area on the caster. Sound starts after the
//! area is installed and stops between its release and clearing the flag.

use super::{area_effect::EE_AREA_EFFECT_CLOAKING, area_records::AreaVariant, calamity_class::ClassSnapshot};
use crate::ids::AreaEffectHandle;
use crate::units::{
    kinds::EE_OBJECT_COMPLEX_UNIT,
    rec,
    step::{StepUnit, UnitStep},
};
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    game_hooks::GameWorld,
};
use ee_base::math::types::Ge3DPoint;

const CLOAK_TEMPLATE: u32 = 0x2e;

pub(super) fn install(owner: &dyn GameWorld, caster: u64) -> Option<(Ge3DPoint, AreaEffectHandle)> {
    let (key, records, variant) = rec::with_world_unit_in(owner, caster, |world, key, unit| {
        if unit.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        let variant = AreaVariant::capture(world, crate::world::view::game_variant_id(world));
        Some((key, world.shared.areas.clone(), variant))
    })??;
    records.install_at(owner, CLOAK_TEMPLATE, StepUnit::Retained(key), variant)
}

pub(super) fn activate(owner: &dyn GameWorld, caster: u64, area: AreaEffectHandle, class: &ClassSnapshot) {
    let visual = EffectRequest {
        graphic_effect: class.effects[0],
        place: EffectPlace::Unit { unit: caster, keeps_unit: false, tag_point: 0, goal_index: 0 },
    };
    let group = UnitStep::for_owner(owner, caster, |step| {
        let unit = step.world.units_mut().get_mut(step.key?)?;
        unit.complex.mCloaked = 1;
        let player = unit.rts.mPlayer;
        let capitol = unit
            .unit
            .mUnitClass
            .and_then(|id| step.world.class(id))
            .is_some_and(|c| c.fields.mUnitType == crate::unit_ids::EEUnitTypeID::kUnitTypeCapitol as u32);
        if capitol {
            if let Some(player) = player.and_then(|id| step.world.player(id)) {
                return Some(super::cloak_group::Capitol { caster, player: player.raw_id(), area });
            }
        }
        step.world.emit_effect(visual);
        None
    });
    if let Some(group) = group {
        group.apply(owner, class, visual);
    }
}

pub(super) fn remove(owner: &dyn GameWorld, caster: u64) {
    let Some((key, records, effect)) = rec::with_world_unit_in(owner, caster, |world, key, unit| {
        let records = &world.shared.areas;
        let effect = unit
            .complex
            .mAreaEffects
            .items
            .iter()
            .copied()
            .find(|e| records.fields(e.raw()).mKind == EE_AREA_EFFECT_CLOAKING)?;
        Some((key, records.clone(), effect))
    })
    .flatten() else {
        return;
    };

    // The list remains visible during destruction. A callback may have
    // changed it, so erase only the effect whose reference was released.
    records.release(owner, effect);
    UnitStep::for_owner(owner, StepUnit::Retained(key), |step| {
        let Some(unit) = step.world.units_mut().get_mut(key) else { return };
        let items = &mut unit.complex.mAreaEffects.items;
        if let Some(index) = items.iter().position(|&item| item == effect) {
            items.remove(index);
        }
    });
}

pub(super) fn clear(owner: &dyn GameWorld, caster: u64) {
    UnitStep::for_owner(owner, caster, |step| {
        if let Some(unit) = step.key.and_then(|key| step.world.units_mut().get_mut(key)) {
            unit.complex.mCloaked = 0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ids::AreaTemplateHandle,
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectTemplateFields},
        world::{game_hooks::TestOwner, heads::AreaEffectTemplateHead, outputs::Output, Unit},
    };

    #[test]
    fn cloaks_hold_the_caster_and_stop_one_area_before_clearing_the_flag() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let at = Ge3DPoint::new(1.25, 3.5, -7.);
        let (key, caster, records) = owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            crate::units::pm::set_position(&mut unit.physical_model.location, at);
            let (key, caster) = world.units_mut().insert(unit, false);
            (key, caster, world.shared.areas.clone())
        });
        assert!(install(owner, caster).is_none());
        let template = records.templates.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectTemplateFields { mKind: EE_AREA_EFFECT_CLOAKING, ..Default::default() },
            links: Default::default(),
        });
        let mut slots = vec![None; CLOAK_TEMPLATE as usize + 1];
        slots[CLOAK_TEMPLATE as usize] = AreaTemplateHandle::from_raw(template);
        records.manager.lock().unwrap().mTemplates = slots;
        let (point, first) = install(owner, caster).unwrap();
        assert_eq!(point, at);
        let (_, second) = install(owner, caster).unwrap();
        let state = || {
            owner.inspect(|world| {
                let unit = &world.units().get(key).unwrap().complex;
                (world.units().holders(key).unwrap(), unit.mCloaked, unit.mAreaEffects.items.clone())
            })
        };
        assert_eq!(state(), (3, 0, vec![first, second]));
        let class = ClassSnapshot { effects: [39, 0, 0, 0], ..Default::default() };
        activate(owner, caster, first, &class);
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect {
                request: EffectRequest {
                    graphic_effect: 39,
                    place: EffectPlace::Unit { unit: caster, keeps_unit: false, tag_point: 0, goal_index: 0 },
                },
                reserved: None,
            }]
        );
        // A capitol with no other candidates still emits exactly once, after
        // checking the player's list, even if the roster is empty.
        owner.update(|world| {
            let id = crate::ids::ClassId::new(4);
            let mut capitol = crate::world::UnitClass::new();
            capitol.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeCapitol as u32;
            world.unit_classes_mut().insert(id, capitol);
            let slot = crate::ids::PlayerId::new(1).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.rts.mPlayerID = 1;
            world.set_player(slot, player);
            let unit = world.units_mut().get_mut(key).unwrap();
            unit.rts.mPlayer = Some(slot);
            unit.unit.mUnitClass = Some(id);
        });
        activate(owner, caster, first, &class);
        assert!(matches!(owner.update(crate::World::take_outputs).unwrap().as_slice(),
            [Output::Effect { request: EffectRequest { graphic_effect:39, place:EffectPlace::Unit{unit,..}}, reserved:None }] if *unit == caster
        ));
        remove(owner, caster);
        assert_eq!(state(), (2, 1, vec![second]));
        clear(owner, caster);
        remove(owner, caster);
        assert_eq!(state(), (1, 0, vec![]));
    }
}
