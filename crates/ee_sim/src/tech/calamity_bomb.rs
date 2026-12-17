//! Logic bomb gameplay. The target is a part, and its current complex unit
//! receives the disable flag, halt or gate action.

use crate::unit_ids::EEUnitCategory;
use crate::units::player_units::WonderEffect;
use crate::units::rec::{self, UnitKey};
use crate::units::step::{StepUnit, UnitStep};
#[cfg(not(test))]
use crate::units::{
    cu_body::{self, game::Game},
    cu_misc, uck_kinds,
};
use crate::world::game_hooks::GameWorld;

const LOGIC_BOMB: i32 = 0x1c;

pub(super) fn protected(world: &crate::World, target: u64) -> bool {
    UnitKey::ComplexOf(target)
        .resolve(world)
        .is_some_and(|(_, unit)| unit.complex.mIsDisabled && matches!(unit.complex.mDisabledReason, 0x1a | 0x1c))
}

pub(super) fn dead(owner: &dyn GameWorld, target: u64) -> bool {
    rec::with_world_unit_in(owner, UnitKey::ComplexOf(target), |_, _, unit| unit.unit.mHitPoints <= 0).unwrap_or(false)
}

/// Only the initial disable requires a living unit. Even if the flag was
/// already set, the caller must still perform the wonder and action work.
fn transition(owner: &dyn GameWorld, target: u64, away: bool) -> Option<(crate::ids::UnitId, u64)> {
    let reason = if away { LOGIC_BOMB } else { 0 };
    let (key, handle, change) = UnitStep::for_owner(owner, StepUnit::ComplexOf(target), |step| {
        let key = step.key?;
        if away && step.world.units().get(key)?.unit.mHitPoints <= 0 {
            return None;
        }
        Some((key, step.handle, step.set_disabled(away, reason)))
    })?;
    #[cfg(not(test))]
    if let Some(recipient) = change {
        cu_misc::finish_disabled(&mut Game::for_owner(owner), recipient, away, reason);
    }
    #[cfg(test)]
    let _ = change;
    Some((key, handle))
}

pub(super) fn disable(owner: &dyn GameWorld, target: u64) {
    let Some((key, unit)) = transition(owner, target, true) else { return };
    WonderEffect::Disable(unit).apply(owner);
    let gate = rec::with_world_unit_in(owner, target, |world, _, part| {
        part.unit
            .mUnitClass
            .and_then(|id| world.class(id))
            .is_some_and(|class| class.fields.mCategory == EEUnitCategory::kUnitCategoryGate as u32)
    });
    let Some(gate) = gate else { return };
    if !gate {
        #[cfg(not(test))]
        cu_misc::halt(&mut Game::for_owner(owner), unit);
        return;
    }
    #[cfg(not(test))]
    {
        cu_body::start_action(&mut Game::for_owner(owner), unit, crate::unit_ids::EEUnitActionID::kActionOpen as i64);
        uck_kinds::game::current_action(owner, unit, false);
    }
    // The action can relink the gate. Resolve both moving sections afterwards.
    UnitStep::for_owner(owner, StepUnit::Retained(key), |step| {
        let Some(head) = step.world.units_mut().get_mut(key) else { return };
        head.complex.mOpenFraction = 1.;
        let [carrier, _, _, _, last] = crate::units::uc_rest::gate_parts(step.world, step.handle);
        for handle in [carrier, last] {
            if let Some(part) = rec::unit_mut_in(step.world, handle) {
                part.complex.mOpenFraction = 1.;
            }
        }
    });
}

pub(super) fn restore(owner: &dyn GameWorld, target: u64) {
    if transition(owner, target, false).is_none() {
        return;
    }
    #[cfg(not(test))]
    {
        // Dispatch the original target's class on the current complex unit.
        let Some((class, unit)) = rec::with_world_unit_in(owner, target, |world, _, part| {
            (rec::unit_class_handle_in(world, target), world.units().handle_of_opt(part.unit.mComplexUnit))
        }) else {
            return;
        };
        uck_kinds::game::action_changed_in(owner, class, unit);
    }
    // The callback may have changed the target's class or player.
    let wonder = rec::with_world_unit_in(owner, target, |world, _, part| {
        let class = world.class(part.unit.mUnitClass?)?;
        let tree = world.player(part.rts.mPlayer?)?.objects.mTechnologies?;
        let node = world.tech().tree_get(tree, class.fields.mTechnology)?;
        Some(world.tech().node_data(node)?.fields.mKind)
    });
    if wonder == Some(Some(4)) {
        WonderEffect::Restore(target).apply(owner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{game_hooks::TestOwner, Unit, UnitClass};

    #[test]
    fn gate_uses_the_target_class_and_opens_only_the_head_carrier_and_tail() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut gate = UnitClass::new();
        gate.fields.mCategory = EEUnitCategory::kUnitCategoryGate as u32;
        world.unit_classes_mut().insert(id, gate);
        let pieces = [(); 5].map(|_| world.units_mut().insert(Box::new(Unit::new(true)), false).0);
        for (a, b) in pieces.into_iter().zip(pieces.into_iter().skip(1)) {
            world.units_mut().get_mut(a).unwrap().complex.mNextPart = Some(b);
            world.units_mut().get_mut(b).unwrap().complex.mPreviousPart = Some(a);
        }
        let head = pieces[0];
        world.units_mut().get_mut(head).unwrap().unit.mHitPoints = 1;
        let mut part = Box::new(Unit::new(false));
        part.unit.mUnitClass = Some(id);
        part.unit.mComplexUnit = Some(head);
        let (_, target) = world.units_mut().insert(part, false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        assert!(!dead(owner, target));
        disable(owner, target);
        assert!(owner.inspect(|world| protected(world, target)));
        let fractions = owner.inspect(|w| pieces.map(|id| w.units().get(id).unwrap().complex.mOpenFraction));
        assert_eq!(fractions, [1., 0., 0., 1., 1.]);
        owner.update(|w| w.units_mut().get_mut(head).unwrap().unit.mHitPoints = 0);
        assert!(dead(owner, target));
        restore(owner, target);
        assert!(!owner.inspect(|world| protected(world, target)));
        disable(owner, target);
        assert!(!owner.inspect(|world| protected(world, target)));
    }

    #[test]
    fn only_disabled_time_warp_and_bomb_targets_are_protected() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let (id, target) = owner.update(|w| w.units_mut().insert(Box::new(Unit::new(true)), false));
        for (disabled, reason, expected) in
            [(false, 0x1a, false), (true, 0x1a, true), (true, 0x1c, true), (true, 15, false)]
        {
            owner.update(|w| {
                let u = w.units_mut().get_mut(id).unwrap();
                u.unit.mComplexUnit = Some(id);
                u.complex.mIsDisabled = disabled;
                u.complex.mDisabledReason = reason;
            });
            assert_eq!(owner.inspect(|world| protected(world, target)), expected);
        }
        owner.update(|w| w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = None);
        assert!(!owner.inspect(|world| protected(world, target)));
        assert!(!dead(owner, target));
    }
}
