//! A cloak owns a generated area on the caster. Sound starts after the
//! area is installed and stops between its release and clearing the flag.

use super::{
    area_records::{AreaRecords, AreaVariant},
    calamity_class::ClassSnapshot,
    calamity_record::OrderMedia,
};
use crate::ids::{AreaEffectHandle, AreaEffectId, CastHandle, UnitHandle, UnitId};
use crate::tech_consts::EEAreaEffectKind;
use crate::units::{
    rec,
    step::{StepUnit, UnitStep},
};
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    game_hooks::GameWorld,
};
use ee_base::math::types::Ge3DPoint;
#[cfg(test)]
use ee_data::known;
use std::sync::Arc;

/// The area effect of a cloaked capitol.
const CLOAK_TEMPLATE: AreaEffectId = ee_data::known::area_effect::CLOAKING_FROM_CAPITOL;

/// A restored order may already have its area from the unit archive.
/// Match the same list and kind that expiration will release.
pub(super) fn generated<'a>(
    world: &'a crate::World,
    unit: &'a crate::world::Unit,
) -> impl Iterator<Item = AreaEffectHandle> + 'a {
    unit.complex
        .area_effects
        .items
        .iter()
        .copied()
        .filter(|&e| world.area_effects.fields(e).kind == Some(EEAreaEffectKind::kAreaEffectCloaking))
}

pub(super) struct Cloak {
    caster: UnitId,
    records: Arc<AreaRecords>,
    variant: AreaVariant,
}

impl Cloak {
    pub(super) fn prepare(world: &crate::World, caster: Option<UnitHandle>) -> Option<Self> {
        let (caster, unit) = rec::UnitKey::from(caster).resolve(world)?;
        if !unit.rts.object_kind.is_complex() {
            return None;
        }
        Some(Self { caster, records: world.shared.areas.clone(), variant: AreaVariant::capture(world, CLOAK_TEMPLATE) })
    }

    /// A cloak cast keeps its area even when an action has cleared the unit's
    /// cloak timer. Never restart that timer or spread the cast again.
    pub(super) fn saved(world: &crate::World, caster: Option<UnitHandle>) -> Option<Self> {
        let cloak = Self::prepare(world, caster)?;
        world.units().get_live(cloak.caster)?;
        Some(cloak)
    }

    pub(super) fn stage(self, world: &mut crate::World) -> Result<(), &'static str> {
        let unit = world.units().key_of(self.caster).ok_or("missing native cloak caster")?;
        AreaRecords::stage_generated(world, unit, self.variant)
    }

    pub(super) fn install(
        self,
        owner: &dyn GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<(Ge3DPoint, AreaEffectHandle)> {
        self.records.install_at(owner, StepUnit::Retained(self.caster), self.variant, sim_world)
    }
}

pub(super) fn activate(
    world: &mut crate::World,
    wave: &mut super::cloak_group::Propagation,
    caster: Option<UnitHandle>,
    area: AreaEffectHandle,
    class: &ClassSnapshot,
) -> Option<super::cloak_group::Event> {
    let visual = EffectRequest {
        graphic_effect: class.effects[0],
        place: EffectPlace::Unit { unit: caster, keeps_unit: false, tag_point: 0, goal_index: 0 },
    };
    wave.advance(UnitStep::for_tick(world, caster), area, class.cost, visual)
}

/// Keep the area linked during its destructor and the cloak active until
/// the sound observer returns. Only the unlink follows the retained generation.
pub(super) struct Stop {
    caster: Option<UnitHandle>,
    handle: CastHandle,
    phase: Phase,
}

#[derive(Clone, Copy)]
enum Phase {
    Find,
    Unlink(UnitId, AreaEffectHandle),
    Clear,
}

pub(super) enum Callback {
    Release(Arc<AreaRecords>, AreaEffectHandle),
    Sound(CastHandle),
}

impl Callback {
    pub(super) fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Release(records, effect) => records.release(owner, effect, sim_world),
            Self::Sound(handle) => OrderMedia::StopPrimary { handle }.emit(owner, sim_world),
        }
    }
}

impl Stop {
    pub(super) fn new(caster: Option<UnitHandle>, handle: CastHandle) -> Self {
        Self { caster, handle, phase: Phase::Find }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<Callback> {
        let link = match self.phase {
            Phase::Find => {
                let link = rec::UnitKey::from(self.caster).resolve(world).and_then(|(key, unit)| {
                    let effect = generated(world, unit).next()?;
                    Some((key, effect))
                });
                if let Some((key, effect)) = link {
                    if !world.area_effects.release_if_shared(effect) {
                        self.phase = Phase::Unlink(key, effect);
                        return Some(Callback::Release(world.shared.areas.clone(), effect));
                    }
                }
                link
            }
            Phase::Unlink(key, effect) => Some((key, effect)),
            Phase::Clear => {
                if let Some(unit) = rec::unit_mut_in(world, self.caster) {
                    unit.complex.cloaked = 0;
                }
                return None;
            }
        };
        if let Some((unit, effect)) = link.and_then(|(key, effect)| world.units_mut().get_mut(key).map(|u| (u, effect)))
        {
            let items = &mut unit.complex.area_effects.items;
            if let Some(index) = items.iter().position(|&item| item == effect) {
                items.remove(index);
            }
        }
        self.phase = Phase::Clear;
        Some(Callback::Sound(self.handle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::kinds::ObjectKind;
    use crate::world::graphic_effects::GraphicEffectId;
    use crate::{
        tech::area_effect::EeAreaEffectTemplateFields,
        world::{game_hooks::TestOwner, outputs::Output, Unit},
    };

    fn stop(owner: &dyn GameWorld, caster: UnitHandle, handle: CastHandle, sim_world: &mut crate::World) {
        let mut stop = Stop::new(Some(caster), handle);
        while let Some(callback) = stop.advance(sim_world) {
            callback.deliver(owner, sim_world);
        }
    }

    fn add_template(world: &mut crate::World) {
        let records = &world.shared.areas;
        let template = records.template_from_parts(
            EeAreaEffectTemplateFields { kind: Some(EEAreaEffectKind::kAreaEffectCloaking), ..Default::default() },
            Default::default(),
        );
        let mut slots = vec![None; CLOAK_TEMPLATE.raw() as usize + 1];
        slots[CLOAK_TEMPLATE.raw() as usize] = Some(template);
        world.area_templates = slots;
    }

    #[test]
    fn saved_cloak_adds_only_the_area_and_expires_normally() {
        let owner: &dyn GameWorld = &TestOwner::default();
        owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            let (key, caster) = world.units_mut().insert(unit, false);
            add_template(world);
            assert!(Cloak::saved(world, None).is_none());
            for (native, timer) in [(true, 1), (false, 0)] {
                world.units_mut().get_mut(key).unwrap().complex.cloaked = timer;
                let cloak = Cloak::saved(world, Some(caster)).unwrap();
                if native {
                    cloak.stage(world).unwrap();
                } else {
                    cloak.install(owner, world).unwrap();
                }
                let unit = &world.units().get(key).unwrap().complex;
                assert_eq!(unit.cloaked, timer);
                assert_eq!(unit.area_effects.items.len(), 1);
                assert_eq!(world.units().holders(key), Some(2));
                assert!(world.take_outputs().unwrap_or_default().is_empty());
                stop(owner, caster, CastHandle::fixture(7), world);
                let unit = &world.units().get(key).unwrap().complex;
                assert_eq!(unit.cloaked, 0);
                assert!(unit.area_effects.items.is_empty());
                assert_eq!(world.units().holders(key), Some(1));
                let _ = world.take_outputs();
            }
        });
    }

    #[test]
    fn sound_observer_sees_an_unlinked_area_before_the_cloak_flag_clears() {
        use crate::world::game_hooks::{Access, LocalHost, WorldStore};
        struct Session(WorldStore, UnitId, std::sync::atomic::AtomicBool);
        impl GameWorld for Session {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected(self)
            }
        }
        impl LocalHost for Session {
            fn store(&self) -> &WorldStore {
                &self.0
            }
            fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
                for output in batch {
                    if matches!(output, Output::OrderMedia(OrderMedia::StopPrimary { handle }) if handle == CastHandle::fixture(7))
                    {
                        assert!(!self.2.swap(true, std::sync::atomic::Ordering::Relaxed));
                        {
                            let world = &mut *sim_world;
                            {
                                let unit = &world.units().get(self.1).unwrap().complex;
                                assert!(unit.area_effects.items.is_empty());
                                assert_eq!(unit.cloaked, 1);
                                assert_eq!(world.units().holders(self.1), Some(1));
                            }
                        };
                    }
                }
            }
        }
        let mut world = crate::World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.complex.cloaked = 1;
        let (key, caster) = world.units_mut().insert(unit, false);
        add_template(&mut world);
        let launch = Cloak::prepare(&world, Some(caster)).unwrap();
        let owner = Session(WorldStore::new(world), key, Default::default());
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| launch.install(&owner, sim_world))
            .unwrap();
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| stop(&owner, caster, CastHandle::fixture(7), sim_world));
        assert!(owner.2.load(std::sync::atomic::Ordering::Relaxed));
        owner.0.update(|world| assert_eq!(world.units().get(key).unwrap().complex.cloaked, 0));
    }

    #[test]
    fn cloaks_hold_the_caster_and_stop_one_area_before_clearing_the_flag() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let at = Ge3DPoint::new(1.25, 3.5, -7.);
        let (key, caster, records) = owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            crate::units::pm::set_position(&mut unit.physical_model.location, at);
            let (key, caster) = world.units_mut().insert(unit, false);
            (key, caster, world.shared.areas.clone())
        });
        let install = || owner.update(|world| Cloak::prepare(world, Some(caster))?.install(owner, world));
        assert!(install().is_none());
        owner.update(add_template);
        let (point, first) = install().unwrap();
        assert_eq!(point, at);
        let (_, second) = install().unwrap();
        let state = || {
            owner.inspect(|world| {
                let unit = &world.units().get(key).unwrap().complex;
                (world.units().holders(key).unwrap(), unit.cloaked, unit.area_effects.items.clone())
            })
        };
        assert_eq!(state(), (3, 0, vec![first, second]));
        let class = ClassSnapshot { effects: [39, 0, 0, 0].map(GraphicEffectId::from_handle), ..Default::default() };
        assert!(owner
            .update(|world| activate(
                world,
                &mut super::super::cloak_group::Propagation::Start,
                Some(caster),
                first,
                &class
            ))
            .is_none());
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect {
                request: EffectRequest {
                    graphic_effect: class.effects[0],
                    place: EffectPlace::Unit { unit: Some(caster), keeps_unit: false, tag_point: 0, goal_index: 0 },
                },
                reserved: None,
            }]
        );
        // A capitol with no other candidates still emits exactly once, after
        // checking the player's list, even if the roster is empty.
        owner.update(|world| {
            let id = crate::ids::ClassId::new(4);
            let mut capitol = crate::world::UnitClass::new();
            capitol.fields.unit_type = known::unit::B_CAPITOL;
            world.unit_classes_mut().insert(id, capitol);
            let slot = crate::ids::PlayerId::new(1).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            world.set_player(slot, player);
            let unit = world.units_mut().get_mut(key).unwrap();
            unit.rts.player = Some(slot);
            unit.unit.unit_class = Some(id);
        });
        assert!(owner
            .update(|world| activate(
                world,
                &mut super::super::cloak_group::Propagation::Start,
                Some(caster),
                first,
                &class
            ))
            .is_none());
        assert!(matches!(owner.update(crate::World::take_outputs).unwrap().as_slice(),
            [Output::Effect { request: EffectRequest { graphic_effect, place:EffectPlace::Unit{unit,..}}, reserved:None }]
                if *graphic_effect == class.effects[0] && *unit == Some(caster)
        ));
        owner.update(|sim_world| stop(owner, caster, CastHandle::fixture(7), sim_world));
        assert_eq!(state(), (2, 0, vec![second]));
        owner.update(|world| world.area_effects.effects.retain(second));
        owner.update(|sim_world| stop(owner, caster, CastHandle::fixture(8), sim_world));
        assert_eq!(state(), (2, 0, vec![]));
        assert_eq!(owner.inspect(|world| world.area_effects.effects.read(second, |e| e.count.reference_count)), 1);
        owner.update(|sim_world| records.release(owner, second, sim_world));
        assert_eq!(state(), (1, 0, vec![]));
    }
}
