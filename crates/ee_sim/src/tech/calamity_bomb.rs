//! Logic bomb gameplay. The target is a part, and its current complex unit
//! receives the disable flag, halt or gate action.

use crate::unit_ids::EEUnitCategory;
use crate::units::player_units::wonders;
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
pub(super) fn disable(owner: &dyn GameWorld, target: u64) {
    #[derive(Clone, Copy)]
    struct Head {
        key: crate::ids::UnitId,
        unit: u64,
    }
    enum Stage {
        Begin,
        Remove(Head),
        Resume(Head, wonders::Pending),
        Open(Head),
    }
    enum Pause {
        Disabled(Head, (u64, i64)),
        Wonder(Head, wonders::Pause),
        Action(Head, bool),
    }
    let mut stage = Stage::Begin;
    loop {
        let source = match &stage {
            Stage::Begin => StepUnit::ComplexOf(target),
            Stage::Remove(head) | Stage::Resume(head, _) | Stage::Open(head) => StepUnit::Retained(head.key),
        };
        let pause = UnitStep::for_owner(owner, source, |step| {
            let world = step.world;
            let (head, pending) = match stage {
                Stage::Begin => {
                    let key = step.key?;
                    if world.units().get(key)?.unit.mHitPoints <= 0 {
                        return None;
                    }
                    let head = Head { key, unit: step.handle };
                    if let Some(change) = UnitStep::retained(world, key).set_disabled(true, LOGIC_BOMB) {
                        return Some(Pause::Disabled(head, change));
                    }
                    (head, wonders::Pending::disabled(world, head.unit))
                }
                Stage::Remove(head) => (head, wonders::Pending::disabled(world, head.unit)),
                Stage::Resume(head, pending) => (head, Some(pending)),
                Stage::Open(head) => {
                    // The gate action can relink both moving sections.
                    world.units_mut().get_mut(head.key)?.complex.mOpenFraction = 1.;
                    let [carrier, _, _, _, last] = crate::units::uc_rest::gate_parts(world, head.unit);
                    for handle in [carrier, last] {
                        if let Some(part) = rec::unit_mut_in(world, handle) {
                            part.complex.mOpenFraction = 1.;
                        }
                    }
                    return None;
                }
            };
            if let Some(call) = pending.and_then(|p| p.advance(world)) {
                return Some(Pause::Wonder(head, call));
            }
            // Resolve the original target's class after the last power callback.
            let part = rec::unit_in(world, target)?;
            let gate = part
                .unit
                .mUnitClass
                .and_then(|id| world.class(id))
                .is_some_and(|class| class.fields.mCategory == EEUnitCategory::kUnitCategoryGate as u32);
            Some(Pause::Action(head, gate))
        });
        stage = match pause {
            None => return,
            Some(Pause::Disabled(head, change)) => {
                #[cfg(not(test))]
                cu_misc::finish_disabled(&mut Game::for_owner(owner), change, true, LOGIC_BOMB);
                #[cfg(test)]
                let _ = change;
                Stage::Remove(head)
            }
            Some(Pause::Wonder(head, call)) => Stage::Resume(head, call.resume(owner)),
            Some(Pause::Action(head, gate)) => {
                if !gate {
                    #[cfg(not(test))]
                    cu_misc::halt(&mut Game::for_owner(owner), head.unit);
                    return;
                }
                #[cfg(not(test))]
                {
                    cu_body::start_action(
                        &mut Game::for_owner(owner),
                        head.unit,
                        crate::unit_ids::EEUnitActionID::kActionOpen as i64,
                    );
                    uck_kinds::game::current_action(owner, head.unit, false);
                }
                Stage::Open(head)
            }
        };
    }
}

pub(super) fn restore(owner: &dyn GameWorld, target: u64) {
    enum Stage {
        Enable,
        Dispatch,
        Restore,
        Resume(wonders::Pending),
    }
    enum Pause {
        Enabled((u64, i64)),
        Action(u64, u64),
        Wonder(wonders::Pause),
    }
    let mut stage = Stage::Enable;
    loop {
        let pause = UnitStep::for_owner(owner, target, |step| {
            let world = step.world;
            if matches!(stage, Stage::Enable) {
                let key = rec::unit_in(world, target)?.unit.mComplexUnit?;
                world.units().get(key)?;
                if let Some(change) = UnitStep::retained(world, key).set_disabled(false, 0) {
                    return Some(Pause::Enabled(change));
                }
            }
            let pending = match stage {
                Stage::Enable | Stage::Dispatch => {
                    let part = rec::unit_in(world, target)?;
                    let class = rec::unit_class_handle_in(world, target);
                    let unit = world.units().handle_of_opt(part.unit.mComplexUnit);
                    return Some(Pause::Action(class, unit));
                }
                Stage::Restore => wonders::Pending::restored(world, target)?,
                Stage::Resume(pending) => pending,
            };
            pending.advance(world).map(Pause::Wonder)
        });
        stage = match pause {
            None => return,
            Some(Pause::Enabled(change)) => {
                #[cfg(not(test))]
                cu_misc::finish_disabled(&mut Game::for_owner(owner), change, false, 0);
                #[cfg(test)]
                let _ = change;
                Stage::Dispatch
            }
            Some(Pause::Action(class, unit)) => {
                #[cfg(not(test))]
                uck_kinds::game::action_changed_in(owner, class, unit);
                #[cfg(test)]
                let _ = (class, unit);
                Stage::Restore
            }
            Some(Pause::Wonder(call)) => Stage::Resume(call.resume(owner)),
        };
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
    fn restoration_registers_the_relinked_wonder_and_disable_releases_only_its_holder() {
        use crate::units::player_lists::PlayerList;
        use crate::world::Player;

        let mut world = crate::World::new();
        let tree = world.tech_mut().new_tree();
        let epoch = world.tech_mut().new_node(true);
        let data = world.tech_mut().new_data();
        let fields = &mut world.tech_mut().data_mut(data).unwrap().fields;
        fields.mID = 0;
        fields.mKind = 4;
        world.tech_mut().fields_mut(epoch).mData = Some(data);
        world.tech_mut().tree_fields_mut(tree).epochs_mut().push(epoch);
        let seat = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.objects.mTechnologies = Some(tree);
        player.lists = Some(Box::default());
        world.set_player(seat, player);
        let class = crate::ids::ClassId::new(7);
        let mut definition = UnitClass::new();
        definition.fields.mTechnology = 0;
        definition.fields.mUnitType = 77;
        definition.fields.mWonderBonus = 1;
        world.unit_classes_mut().insert(class, definition);
        let [(original, _), (replacement, handle)] = [(); 2].map(|_| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mPlayer = Some(seat);
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mUnitClass = Some(class);
            unit.unit.mHitPoints = 10;
            let (id, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            (id, handle)
        });
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(original);
        part.unit.mUnitClass = Some(class);
        part.rts.mPlayer = Some(seat);
        let (part, target) = world.units_mut().insert(part, false);

        // The fixture changes the target link at the action dispatch boundary.
        // The original is already enabled so no airport callback precedes it.
        struct Relink {
            world: std::sync::Mutex<crate::World>,
            part: crate::ids::UnitId,
            replacement: crate::ids::UnitId,
        }
        impl GameWorld for Relink {
            fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
                let mut world = self.world.try_lock().expect("no borrow through a callback");
                edit(&mut world);
                world.units_mut().get_mut(self.part).unwrap().unit.mComplexUnit = Some(self.replacement);
            }
        }
        let owner = Relink { world: std::sync::Mutex::new(world), part, replacement };
        restore(&owner, target);
        {
            let world = owner.world.lock().unwrap();
            assert_eq!(world.units().holders(original), Some(1));
            assert_eq!(world.units().holders(replacement), Some(2));
            let player = world.player(seat).unwrap();
            assert_eq!(player.lists.as_ref().unwrap()[PlayerList::Wonders], [handle]);
            assert!(player.fields.mAreaConversion);
            assert_eq!(player.fields.mWonderState.counts[&77], 1);
        }
        disable(&owner, target);
        let world = owner.world.lock().unwrap();
        assert_eq!(world.units().holders(original), Some(1));
        assert_eq!(world.units().holders(replacement), Some(1));
        let player = world.player(seat).unwrap();
        assert!(player.lists.as_ref().unwrap()[PlayerList::Wonders].is_empty());
        assert!(!player.fields.mAreaConversion);
        assert!(player.fields.mWonderState.counts.is_empty());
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
