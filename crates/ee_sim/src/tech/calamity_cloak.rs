//! A cloak owns a generated area on the caster. Sound starts after the
//! area is installed and stops between its release and clearing the flag.

use super::{
    area_effect::EE_AREA_EFFECT_CLOAKING,
    area_records::{AreaRecords, AreaVariant},
    calamity_class::ClassSnapshot,
    calamity_record::OrderMedia,
};
use crate::ids::{AreaEffectHandle, UnitId};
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
use std::sync::Arc;

const CLOAK_TEMPLATE: u32 = 0x2e;

pub(super) struct Cloak {
    caster: UnitId,
    records: Arc<AreaRecords>,
    variant: AreaVariant,
}

impl Cloak {
    pub(super) fn prepare(world: &crate::World, caster: u64) -> Option<Self> {
        let (caster, unit) = rec::UnitKey::Handle(caster).resolve(world)?;
        if unit.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        Some(Self { caster, records: world.shared.areas.clone(), variant: AreaVariant::capture(world, CLOAK_TEMPLATE) })
    }

    pub(super) fn install(self, owner: &dyn GameWorld) -> Option<(Ge3DPoint, AreaEffectHandle)> {
        self.records.install_at(owner, StepUnit::Retained(self.caster), self.variant)
    }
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
                return Some(super::cloak_group::Capitol::collect(step.world, caster, player.raw_id(), area));
            }
        }
        step.world.emit_effect(visual);
        None
    });
    if let Some(group) = group {
        group.apply(owner, class, visual);
    }
}

/// Keep the area linked during its destructor and the cloak active until
/// the sound observer returns. Only the unlink follows the retained generation.
pub(super) fn stop(owner: &dyn GameWorld, caster: u64, handle: usize) {
    enum Phase {
        Find,
        Unlink(UnitId, AreaEffectHandle),
        Clear,
    }
    let mut phase = Phase::Find;
    loop {
        let release = owner.update(|world| {
            let (key, effect) = match phase {
                Phase::Find => {
                    let (key, unit) = rec::UnitKey::Handle(caster).resolve(world)?;
                    let records = &world.shared.areas;
                    let effect = unit
                        .complex
                        .mAreaEffects
                        .items
                        .iter()
                        .copied()
                        .find(|e| records.fields(e.raw()).mKind == EE_AREA_EFFECT_CLOAKING)?;
                    if !records.release_if_shared(effect) {
                        return Some((key, records.clone(), effect));
                    }
                    (key, effect)
                }
                Phase::Unlink(key, effect) => (key, effect),
                Phase::Clear => {
                    let key = rec::unit_id_in(world, caster)?;
                    world.units_mut().get_mut(key)?.complex.mCloaked = 0;
                    return None;
                }
            };
            let items = &mut world.units_mut().get_mut(key)?.complex.mAreaEffects.items;
            if let Some(index) = items.iter().position(|&item| item == effect) {
                items.remove(index);
            }
            None
        });
        if let Some((key, records, effect)) = release {
            records.release(owner, effect);
            phase = Phase::Unlink(key, effect);
        } else if matches!(phase, Phase::Clear) {
            return;
        } else {
            OrderMedia::StopPrimary { handle }.emit(owner);
            phase = Phase::Clear;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ids::AreaTemplateHandle,
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectTemplateFields},
        world::{game_hooks::TestOwner, heads::AreaEffectTemplateHead, outputs::Output, Unit},
    };

    fn add_template(world: &mut crate::World) {
        let records = &world.shared.areas;
        let template = records.templates.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectTemplateFields { mKind: EE_AREA_EFFECT_CLOAKING, ..Default::default() },
            links: Default::default(),
        });
        let mut slots = vec![None; CLOAK_TEMPLATE as usize + 1];
        slots[CLOAK_TEMPLATE as usize] = AreaTemplateHandle::from_raw(template);
        world.area_templates = slots;
    }

    #[test]
    fn sound_observer_sees_an_unlinked_area_before_the_cloak_flag_clears() {
        use crate::world::game_hooks::{Access, OutputBatch, OutputSink, WorldStore};
        struct Session(WorldStore, UnitId, std::sync::atomic::AtomicBool);
        impl GameWorld for Session {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected { store: &self.0, sink: self }
            }
        }
        impl OutputSink for Session {
            fn deliver(&self, batch: OutputBatch<'_>) {
                for output in batch.into_records() {
                    if matches!(output, Output::OrderMedia(OrderMedia::StopPrimary { handle: 7 })) {
                        assert!(!self.2.swap(true, std::sync::atomic::Ordering::Relaxed));
                        self.0.update(|world| {
                            let unit = &world.units().get(self.1).unwrap().complex;
                            assert!(unit.mAreaEffects.items.is_empty());
                            assert_eq!(unit.mCloaked, 1);
                            assert_eq!(world.units().holders(self.1), Some(1));
                        });
                    }
                }
            }
        }
        let mut world = crate::World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mCloaked = 1;
        let (key, caster) = world.units_mut().insert(unit, false);
        add_template(&mut world);
        let launch = Cloak::prepare(&world, caster).unwrap();
        let owner = Session(WorldStore::new(world), key, Default::default());
        launch.install(&owner).unwrap();
        stop(&owner, caster, 7);
        assert!(owner.2.load(std::sync::atomic::Ordering::Relaxed));
        owner.0.update(|world| assert_eq!(world.units().get(key).unwrap().complex.mCloaked, 0));
    }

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
        let install = || owner.inspect(|world| Cloak::prepare(world, caster))?.install(owner);
        assert!(install().is_none());
        owner.update(add_template);
        let (point, first) = install().unwrap();
        assert_eq!(point, at);
        let (_, second) = install().unwrap();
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
        stop(owner, caster, 7);
        assert_eq!(state(), (2, 0, vec![second]));
        records.effects.retain(second.raw());
        stop(owner, caster, 8);
        assert_eq!(state(), (2, 0, vec![]));
        assert_eq!(records.effects.read(second.raw(), |e| e.count.mReferenceCount), 1);
        records.release(owner, second);
        assert_eq!(state(), (1, 0, vec![]));
    }
}
