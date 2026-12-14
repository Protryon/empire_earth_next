//! `EEComplexUnit`'s small bodies (the units' lane, round 9; were EEComplexUnit.cpp): `Clear`, `LastDereference`,
//! `ReleaseSound`, `SetSound`, `ReleaseHealEffect`, `HoldUnit`, `ClearAllGoalQueues`, `PartFinished`, the combat
//! world's ignore and reach wrappers with their CBXR records (`IgnoreTarget`, `IsTargetIgnored`, `CanReachUnit`,
//! `IsOnTileBorderingTarget`) and PayInsurance's chat line. Every C++ statement of the originals is one operation of
//! the unit's host ([`CuHost::cu`], `ee_units_cu_host`: the `EE_UNITS_CU_S_*` below), asked in the original's
//! order; the CBXR records stay C++ statements, each right after the world call it records.

use crate::tech::area_effect::UnitEffectList;
use crate::units::cu_body::CuHost;
use crate::units::cu_records::{Change, Field, Link, Query};
use crate::units::rec;

// ---- the statements (`op`; the answer). `a` is another object, `b`, `c` values.

/// `mSound->Dereference()`
pub const EE_UNITS_CU_S_SOUND_DEREFERENCE: i32 = 4001;

/// `mSound->Reference()`
pub const EE_UNITS_CU_S_SOUND_REFERENCE: i32 = 4003;

/// `gEffectManager->DestroyEffect(mHealEffect)` (a copy of the handle)
pub const EE_UNITS_CU_S_DESTROY_HEAL_EFFECT: i32 = 4005;

/// complex unit `a`'s `Reference()`
pub const EE_UNITS_CU_S_REFERENCE_OTHER: i32 = 4007;
/// complex unit `a`'s `SetHolder(this)`
pub const EE_UNITS_CU_S_SET_HOLDER_OF: i32 = 4008;

/// `std::sort(mHeldUnits, EEComplexUnitGrowthLess())`
pub const EE_UNITS_CU_S_HELD_SORT: i32 = 4010;
/// `GetNumGoalQueues()`
pub const EE_UNITS_CU_S_NUM_GOAL_QUEUES: i32 = 4011;
/// `ClearGoalQueue(b)`
pub const EE_UNITS_CU_S_CLEAR_GOAL_QUEUE: i32 = 4012;
/// `SightOn(GetTileX(), GetTileY())`
pub const EE_UNITS_CU_S_SIGHT_ON_HERE: i32 = 4013;
/// `gWorld.GetCurrentPlayer() != mPlayer`
pub const EE_UNITS_CU_S_NOT_CURRENT_PLAYER: i32 = 4014;
/// `gMiniMap->MoveUnit(this, -10000, -10000, GetTileX(), GetTileY())`
pub const EE_UNITS_CU_S_MINIMAP_SHOW: i32 = 4015;
/// `EECombatWorld(EE_COMBAT_WORLD_IGNORE, this, a)`
pub const EE_UNITS_CU_S_WORLD_IGNORE: i32 = 4016;
/// `EECombatCaptureIgnored(EE_COMBAT_XR_IGNORE, this, a, 0, 0)` (TEST ONLY: CBXR)
pub const EE_UNITS_CU_S_CAPTURE_IGNORE: i32 = 4017;
/// `EECombatWorld(b ? EE_COMBAT_WORLD_IS_IGNORED : EE_COMBAT_WORLD_IS_IGNORED_ANYWHERE, this, a) != 0`
pub const EE_UNITS_CU_S_WORLD_IS_IGNORED: i32 = 4018;
/// `EECombatCaptureIgnored(EE_COMBAT_XR_IS_IGNORED, this, a, b, c)` (TEST ONLY: CBXR)
pub const EE_UNITS_CU_S_CAPTURE_IS_IGNORED: i32 = 4019;
/// `EECombatWorld(EE_COMBAT_WORLD_CAN_REACH_UNIT, this, a) != 0`
pub const EE_UNITS_CU_S_WORLD_CAN_REACH: i32 = 4020;
/// `EECombatCaptureXRead(EE_COMBAT_XR_CAN_REACH_UNIT, this, a, b)` (TEST ONLY: CBXR)
pub const EE_UNITS_CU_S_CAPTURE_CAN_REACH: i32 = 4021;
/// `EECombatWorld(EE_COMBAT_WORLD_BORDERING, this, a) != 0`
pub const EE_UNITS_CU_S_WORLD_BORDERING: i32 = 4022;
/// `EECombatCaptureXRead(EE_COMBAT_XR_BORDERING, this, a, b)` (TEST ONLY: CBXR)
pub const EE_UNITS_CU_S_CAPTURE_BORDERING: i32 = 4023;
/// `ResetEEComplexUnit(true, false)`
pub const EE_UNITS_CU_S_RESET_COMPLEX: i32 = 4024;
/// `ResetEEUnit()`
pub const EE_UNITS_CU_S_RESET_UNIT: i32 = 4025;
/// `Reset()`
pub const EE_UNITS_CU_S_RESET: i32 = 4026;

/// `FreeNode()`
pub const EE_UNITS_CU_S_FREE_NODE: i32 = 4028;
/// `mReferenceCount = 0`
pub const EE_UNITS_CU_S_ZERO_REFERENCES: i32 = 4029;
/// Marker for the insurance chat line sent to the player.
pub const EE_UNITS_CU_S_INSURANCE_CHAT_LINE: i32 = 4040;

/// `mPhysicalModel.SetModel(GetModel()->mModels[mAnimation])`
pub const EE_UNITS_CU_S_ANIMATION_MODEL: i32 = 4050;
/// `mPhysicalModel.SetFrame(b)`
pub const EE_UNITS_CU_S_SET_MODEL_FRAME: i32 = 4051;
fn q<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64) -> i64 {
    h.cu(op, unit, 0, 0, 0, &mut [0.0; 4])
}

fn qa<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64, a: u64) -> i64 {
    h.cu(op, unit, a, 0, 0, &mut [0.0; 4])
}

fn qab<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64, a: u64, b: i64) -> i64 {
    h.cu(op, unit, a, b, 0, &mut [0.0; 4])
}

/// `Clear()`: the complex unit's, the unit's and the base's resets, then invalid.
pub fn clear<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    q(h, EE_UNITS_CU_S_RESET_COMPLEX, unit);
    q(h, EE_UNITS_CU_S_RESET_UNIT, unit);
    q(h, EE_UNITS_CU_S_RESET, unit);
    h.write_record(unit, Change::Field(Field::Invalidate));
}

/// `LastDereference()`: the node freed and the unit back in the pool.
pub fn last_dereference<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let Some(id) = rec::unit_id(unit) else { return };
    for op in [EE_UNITS_CU_S_FREE_NODE, EE_UNITS_CU_S_ZERO_REFERENCES] {
        q(h, op, unit);
    }
    destroy_complex(h, id, unit);
}

fn destroy_complex<H: CuHost + ?Sized>(h: &mut H, id: crate::ids::UnitId, unit: u64) {
    // FreeNode runs again at the start of the complex destructor, before
    // releasing the affecting list and then the unit's own effects.
    #[cfg(not(test))]
    crate::units::unit_calls::game::call(crate::units::unit_calls::EE_UNITS_VC_FREE_NODE, unit, [0; 4]);
    for kind in [UnitEffectList::Affecting, UnitEffectList::Generated] {
        let Some(items) = take_effects(id, kind) else { return };
        #[cfg(not(test))]
        crate::tech::area_records::release_effects(items);
        #[cfg(test)]
        assert!(items.is_empty(), "a fixture with live effects needs an effect manager");
    }
    let Some(()) = rec::with_units_mut(|units| {
        let u = units.get_mut(id)?;
        crate::world::unit_arrays::free(&mut u.complex);
        u.waypoints = None;
        Some(())
    }) else {
        return;
    };
    q(h, crate::units::cu_life::EE_UNITS_CU_PM_CLEAR_MODEL, unit);
    // Goal destruction can dereference other units. Keep this unit registered
    // until every queue has finished, without retaining the arena borrow.
    let Some(queues) = rec::with_units_mut(|units| {
        let u = units.get_mut(id)?;
        u.clear_contacts();
        Some(u.drain_owned_goal_queues())
    }) else {
        return;
    };
    for mut queue in queues {
        queue.clear_owned(&mut crate::units::goals::Goals);
    }
    crate::units::eu_more::retire_unit(id);
}

/// Detach one list at a time. Its destructors can inspect the other list.
fn take_effects(id: crate::ids::UnitId, kind: UnitEffectList) -> Option<Vec<crate::ids::AreaEffectHandle>> {
    rec::with_units_mut(|units| {
        let u = units.get_mut(id)?;
        Some(std::mem::take(&mut kind.get_mut(&mut u.complex).items))
    })
}

/// `ReleaseSound()`: the playing sound released.
pub fn release_sound<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    if h.read_record(unit, Query::HasSound) != 0 {
        q(h, EE_UNITS_CU_S_SOUND_DEREFERENCE, unit);
    }
    h.write_record(unit, Change::Field(Field::Sound(crate::ids::SoundInstanceHandle::from_u64(0))));
}

/// `SetSound(sound)`: the old sound released, the new one kept (referenced).
pub fn set_sound<H: CuHost + ?Sized>(h: &mut H, unit: u64, sound: u64) {
    release_sound(h, unit);
    h.write_record(unit, Change::Field(Field::Sound(crate::ids::SoundInstanceHandle::from_u64(sound))));
    if sound != 0 {
        q(h, EE_UNITS_CU_S_SOUND_REFERENCE, unit);
    }
}

/// `ReleaseHealEffect()`: the heal effect destroyed and its handle cleared.
pub fn release_heal_effect<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    if h.read_record(unit, Query::NoHealEffect) == 0 {
        q(h, EE_UNITS_CU_S_DESTROY_HEAL_EFFECT, unit);
        h.write_record(unit, Change::Field(Field::ClearHeal));
    }
}

/// `HoldUnit(other)`: the other unit referenced, held by this one and kept in the growth order.
pub fn hold_unit<H: CuHost + ?Sized>(h: &mut H, unit: u64, other: u64) {
    qa(h, EE_UNITS_CU_S_REFERENCE_OTHER, unit, other);
    qa(h, EE_UNITS_CU_S_SET_HOLDER_OF, unit, other);
    h.write_record(unit, Change::Link(Link::AppendHeld, other));
    q(h, EE_UNITS_CU_S_HELD_SORT, unit);
}

/// `ClearAllGoalQueues()`.
pub fn clear_all_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let mut i = 0;
    while i < q(h, EE_UNITS_CU_S_NUM_GOAL_QUEUES, unit) {
        qab(h, EE_UNITS_CU_S_CLEAR_GOAL_QUEUE, unit, 0, i);
        i += 1;
    }
}

/// `PartFinished()`: the finished part's sight, and the minimap for another player's.
pub fn part_finished<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    q(h, EE_UNITS_CU_S_SIGHT_ON_HERE, unit);
    if q(h, EE_UNITS_CU_S_NOT_CURRENT_PLAYER, unit) != 0 {
        q(h, EE_UNITS_CU_S_MINIMAP_SHOW, unit);
    }
}

/// `IgnoreTarget(target)`: the combat world's ignore, then its CBXR record.
pub fn ignore_target<H: CuHost + ?Sized>(h: &mut H, unit: u64, target: u64) {
    qa(h, EE_UNITS_CU_S_WORLD_IGNORE, unit, target);
    qa(h, EE_UNITS_CU_S_CAPTURE_IGNORE, unit, target);
}

/// `IsTargetIgnored(target, check location)`: the combat world's answer, recorded.
pub fn is_target_ignored<H: CuHost + ?Sized>(h: &mut H, unit: u64, target: u64, check_location: bool) -> bool {
    let check = i64::from(check_location);
    let result = qab(h, EE_UNITS_CU_S_WORLD_IS_IGNORED, unit, target, check) != 0;
    h.cu(EE_UNITS_CU_S_CAPTURE_IS_IGNORED, unit, target, i64::from(result), check, &mut [0.0; 4]);
    result
}

/// `CanReachUnit(target)` (`bordering` false) or `IsOnTileBorderingTarget(target)`: the combat world's answer,
/// recorded.
pub fn reach<H: CuHost + ?Sized>(h: &mut H, unit: u64, target: u64, bordering: bool) -> bool {
    let (world, capture) = if bordering {
        (EE_UNITS_CU_S_WORLD_BORDERING, EE_UNITS_CU_S_CAPTURE_BORDERING)
    } else {
        (EE_UNITS_CU_S_WORLD_CAN_REACH, EE_UNITS_CU_S_CAPTURE_CAN_REACH)
    };
    let result = qa(h, world, unit, target) != 0;
    qab(h, capture, unit, target, i64::from(result));
    result
}

/// `IDS_YOU_HAVE_RECEIVED`, `IDS_IN_INSURANCE`, `IDS_RESOURCE_NAME_BASE` (ee/EEStringIDs.h)
const IDS_YOU_HAVE_RECEIVED: i64 = 5860;
const IDS_IN_INSURANCE: i64 = 5861;
const IDS_RESOURCE_NAME_BASE: i64 = 30114;

/// PayInsurance's notice "You have received <amount> <resource> in insurance" (NUL-terminated), as the original built
/// it: `gResource->GetString` of each part (a missing string leaves the part as it was), the amount's `"%ld"`.
pub fn insurance_text(resource: i64, shown: i64) -> Vec<u8> {
    let get = |id: i64| {
        ee_base::util::strings::resource_string_for_get(id as u16).map(|mut text| {
            text.pop();
            text
        })
    };
    let mut text = get(IDS_YOU_HAVE_RECEIVED).unwrap_or_default();
    text.extend_from_slice(format!("{} ", shown as i32).as_bytes());
    let mut part = get(resource.wrapping_add(IDS_RESOURCE_NAME_BASE)).unwrap_or_default();
    text.extend_from_slice(&part);
    if let Some(in_insurance) = get(IDS_IN_INSURANCE) {
        part = in_insurance;
    }
    text.extend_from_slice(&part);
    text.push(0);
    text
}

/// PayInsurance's notice for `player`: [`insurance_text`] in the chat log.
pub fn insurance_chat<H: CuHost + ?Sized>(h: &mut H, unit: u64, player: u64, resource: i64, shown: i64) {
    let text = insurance_text(resource, shown);
    h.insurance_notice(unit, player, text.strip_suffix(&[0]).unwrap_or(&text));
}

/// `SetAnimationFrame(frame)`: the model of the unit's animation at `frame`.
pub fn set_animation_frame<H: CuHost + ?Sized>(h: &mut H, unit: u64, frame: i64) {
    q(h, EE_UNITS_CU_S_ANIMATION_MODEL, unit);
    qab(h, EE_UNITS_CU_S_SET_MODEL_FRAME, unit, 0, frame);
}

// ---- the bodies (`ee_units_cu_small`'s `what`)
pub const EE_UNITS_CU_S_DO_CLEAR: i32 = 1;
pub const EE_UNITS_CU_S_DO_LAST_DEREFERENCE: i32 = 2;
pub const EE_UNITS_CU_S_DO_RELEASE_SOUND: i32 = 3;
pub const EE_UNITS_CU_S_DO_SET_SOUND: i32 = 4;
pub const EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT: i32 = 5;
pub const EE_UNITS_CU_S_DO_HOLD_UNIT: i32 = 6;
pub const EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES: i32 = 7;
pub const EE_UNITS_CU_S_DO_PART_FINISHED: i32 = 8;
pub const EE_UNITS_CU_S_DO_IGNORE_TARGET: i32 = 9;
pub const EE_UNITS_CU_S_DO_IS_TARGET_IGNORED: i32 = 10;
pub const EE_UNITS_CU_S_DO_CAN_REACH_UNIT: i32 = 11;
pub const EE_UNITS_CU_S_DO_IS_ON_TILE_BORDERING: i32 = 12;
pub const EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME: i32 = 13;

/// Runs body `what` on `unit` (`a` another object, `b` a value).
pub fn run<H: CuHost + ?Sized>(h: &mut H, what: i32, unit: u64, a: u64, b: i64) -> i64 {
    match what {
        EE_UNITS_CU_S_DO_CLEAR => clear(h, unit),
        EE_UNITS_CU_S_DO_LAST_DEREFERENCE => last_dereference(h, unit),
        EE_UNITS_CU_S_DO_RELEASE_SOUND => release_sound(h, unit),
        EE_UNITS_CU_S_DO_SET_SOUND => set_sound(h, unit, a),
        EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT => release_heal_effect(h, unit),
        EE_UNITS_CU_S_DO_HOLD_UNIT => hold_unit(h, unit, a),
        EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES => clear_all_goal_queues(h, unit),
        EE_UNITS_CU_S_DO_PART_FINISHED => part_finished(h, unit),
        EE_UNITS_CU_S_DO_IGNORE_TARGET => ignore_target(h, unit, a),
        EE_UNITS_CU_S_DO_IS_TARGET_IGNORED => return i64::from(is_target_ignored(h, unit, a, b != 0)),
        EE_UNITS_CU_S_DO_CAN_REACH_UNIT => return i64::from(reach(h, unit, a, false)),
        EE_UNITS_CU_S_DO_IS_ON_TILE_BORDERING => return i64::from(reach(h, unit, a, true)),
        EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME => set_animation_frame(h, unit, b),
        _ => {}
    }
    0
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_body::game::Game;
    use std::os::raw::c_void;

    /// Destructors use the arena, and releasing one unit's references may
    /// retire another. Snapshot keys in slot order and recheck each generation
    /// before running its destructor, outside the arena borrow.
    pub fn release_pool() {
        let ids = rec::with_units(|units| units.iter().map(|(id, _)| id).collect::<Vec<_>>());
        for id in ids.into_iter().rev() {
            let Some((unit, complex)) = rec::with_units(|units| {
                let u = units.get(id)?;
                Some((u.as_handle(), u.is_complex_alloc()))
            }) else {
                continue;
            };
            if complex {
                destroy_complex(&mut Game::default(), id, unit);
            } else {
                crate::units::eu_more::retire_unit(id);
            }
        }
        // Reset pool storage and the unit chain only once all entries are gone.
        rec::with_units_mut(|units| {
            if units.is_empty() {
                units.drain_all();
            }
        });
    }

    /// Safe internal entry for `EE_UNITS_CU_S_DO_*` bodies on `unit`.
    pub(crate) fn run_small(action: i32, unit: u64, args: (u64, i64)) -> i64 {
        run(&mut Game::default(), action, unit, args.0, args.1)
    }

    /// `EEComplexUnit`'s body `what` (`EE_UNITS_CU_S_DO_*`) on `unit`.
    ///
    /// # Safety
    /// `unit` is a live `EEComplexUnit` (`LastDereference` returns it to its pool), `a` live as the body needs it.
    pub fn ee_units_cu_small(what: i32, unit: *mut c_void, a: *mut c_void, b: i64) -> i64 {
        run(&mut Game::default(), what, unit as usize as u64, a as usize as u64, b)
    }
}

#[cfg(test)]
mod tests {
    use crate::units::cu_records::{Link, Query, Trace};

    use super::*;

    #[derive(Default)]
    struct Rec {
        live: Option<u64>,
        log: Vec<(Trace, u64, i64, i64)>,
        answers: Vec<(Trace, i64)>,
        queues: i64,
    }

    impl CuHost for Rec {
        fn record(&mut self, op: Trace, unit: u64, a: u64, b: i64, c: i64, _f: &mut [f32; 4]) -> i64 {
            assert_eq!(unit, self.live.unwrap_or(1));
            if self.live.is_some() {
                rec::with_unit(unit, |u| {
                    let cleared = op == Trace::Other(crate::units::cu_life::EE_UNITS_CU_PM_CLEAR_MODEL);
                    assert_eq!(u.waypoints.is_none(), cleared);
                    assert_eq!(u.contacts(), &[2]);
                    assert_eq!(u.goal_queues().len(), 1);
                })
                .unwrap();
            }
            self.log.push((op, a, b, c));
            if op == Trace::Other(EE_UNITS_CU_S_NUM_GOAL_QUEUES) {
                return self.queues;
            }
            self.answers.iter().find(|e| e.0 == op).map_or(0, |e| e.1)
        }
    }

    fn ops(r: &Rec) -> Vec<Trace> {
        r.log.iter().map(|e| e.0).collect()
    }

    #[test]
    fn clear_and_last_dereference_in_order() {
        let mut r = Rec::default();
        clear(&mut r, 1);
        assert_eq!(
            ops(&r),
            [
                Trace::Other(EE_UNITS_CU_S_RESET_COMPLEX),
                Trace::Other(EE_UNITS_CU_S_RESET_UNIT),
                Trace::Other(EE_UNITS_CU_S_RESET),
                Trace::SetInvalidate
            ]
        );
        let unit = crate::units::eu_more::allocate_unit(true, true);
        let id = rec::unit_id(unit).unwrap();
        rec::with_unit_mut(unit, |u| {
            u.add_contact_head(2);
            u.push_owned_goal_queue(Box::default());
        })
        .unwrap();
        let mut r = Rec { live: Some(unit), ..Rec::default() };
        last_dereference(&mut r, unit);
        assert_eq!(
            ops(&r),
            [
                Trace::Other(EE_UNITS_CU_S_FREE_NODE),
                Trace::Other(EE_UNITS_CU_S_ZERO_REFERENCES),
                Trace::Other(crate::units::cu_life::EE_UNITS_CU_PM_CLEAR_MODEL)
            ]
        );
        assert!(rec::unit_id(unit).is_none());
        assert!(!rec::with_units(|units| units.contains(id)));
    }

    #[test]
    fn effects_are_detached_in_order_and_only_from_the_original_generation() {
        use crate::ids::AreaEffectHandle;
        let unit = crate::units::eu_more::allocate_unit(true, false);
        let id = rec::unit_id(unit).unwrap();
        let a = AreaEffectHandle::from_raw(1).unwrap();
        let b = AreaEffectHandle::from_raw(2).unwrap();
        rec::with_unit_mut(unit, |u| {
            u.complex.mAffectingAreaEffects.items = vec![a, b, a];
            u.complex.mAreaEffects.items = vec![b];
        })
        .unwrap();
        assert_eq!(take_effects(id, UnitEffectList::Affecting).unwrap(), [a, b, a]);
        assert_eq!(take_effects(id, UnitEffectList::Generated).unwrap(), [b]);
        rec::with_units_mut(|units| units.remove(id)).unwrap();
        let next = crate::units::eu_more::allocate_unit(true, false);
        assert!(take_effects(id, UnitEffectList::Generated).is_none());
        rec::with_units_mut(|units| units.remove_by_handle(next)).unwrap();
    }

    #[test]
    fn sounds_are_released_before_the_new_one_is_kept() {
        let mut r = Rec { answers: vec![(Trace::Read(Query::HasSound), 1)], ..Default::default() };
        set_sound(&mut r, 1, 0x50);
        assert_eq!(
            r.log,
            [
                (Trace::Read(Query::HasSound), 0, 0, 0),
                (Trace::Other(EE_UNITS_CU_S_SOUND_DEREFERENCE), 0, 0, 0),
                (Trace::SetSound, 0, 0, 0),
                (Trace::SetSound, 0x50, 0, 0),
                (Trace::Other(EE_UNITS_CU_S_SOUND_REFERENCE), 0, 0, 0)
            ]
        );
        let mut r = Rec::default();
        set_sound(&mut r, 1, 0);
        assert_eq!(ops(&r), [Trace::Read(Query::HasSound), Trace::SetSound, Trace::SetSound]);
    }

    #[test]
    fn the_heal_effect_is_destroyed_only_when_there_is_one() {
        let mut r = Rec::default();
        release_heal_effect(&mut r, 1);
        assert_eq!(
            ops(&r),
            [Trace::Read(Query::NoHealEffect), Trace::Other(EE_UNITS_CU_S_DESTROY_HEAL_EFFECT), Trace::SetClearHeal]
        );
        let mut r = Rec { answers: vec![(Trace::Read(Query::NoHealEffect), 1)], ..Default::default() };
        release_heal_effect(&mut r, 1);
        assert_eq!(ops(&r), [Trace::Read(Query::NoHealEffect)]);
    }

    #[test]
    fn holding_queues_and_parts() {
        let mut r = Rec::default();
        hold_unit(&mut r, 1, 7);
        assert_eq!(
            ops(&r),
            [
                Trace::Other(EE_UNITS_CU_S_REFERENCE_OTHER),
                Trace::Other(EE_UNITS_CU_S_SET_HOLDER_OF),
                Trace::Link(Link::AppendHeld),
                Trace::Other(EE_UNITS_CU_S_HELD_SORT)
            ]
        );
        assert!(r.log[..3].iter().all(|e| e.1 == 7));
        let mut r = Rec { queues: 2, ..Default::default() };
        clear_all_goal_queues(&mut r, 1);
        let cleared: Vec<i64> =
            r.log.iter().filter(|e| e.0 == Trace::Other(EE_UNITS_CU_S_CLEAR_GOAL_QUEUE)).map(|e| e.2).collect();
        assert_eq!(cleared, [0, 1]);
        let mut r = Rec { answers: vec![(Trace::Other(EE_UNITS_CU_S_NOT_CURRENT_PLAYER), 1)], ..Default::default() };
        part_finished(&mut r, 1);
        assert_eq!(
            ops(&r),
            [
                Trace::Other(EE_UNITS_CU_S_SIGHT_ON_HERE),
                Trace::Other(EE_UNITS_CU_S_NOT_CURRENT_PLAYER),
                Trace::Other(EE_UNITS_CU_S_MINIMAP_SHOW)
            ]
        );
    }

    #[test]
    fn the_combat_world_wrappers_record_each_answer_after_it() {
        let mut r = Rec { answers: vec![(Trace::Other(EE_UNITS_CU_S_WORLD_IS_IGNORED), 1)], ..Default::default() };
        assert!(is_target_ignored(&mut r, 1, 9, true));
        assert_eq!(
            r.log,
            [
                (Trace::Other(EE_UNITS_CU_S_WORLD_IS_IGNORED), 9, 1, 0),
                (Trace::Other(EE_UNITS_CU_S_CAPTURE_IS_IGNORED), 9, 1, 1)
            ]
        );
        let mut r = Rec::default();
        assert!(!reach(&mut r, 1, 9, false));
        assert_eq!(
            r.log,
            [
                (Trace::Other(EE_UNITS_CU_S_WORLD_CAN_REACH), 9, 0, 0),
                (Trace::Other(EE_UNITS_CU_S_CAPTURE_CAN_REACH), 9, 0, 0)
            ]
        );
        let mut r = Rec { answers: vec![(Trace::Other(EE_UNITS_CU_S_WORLD_BORDERING), 1)], ..Default::default() };
        assert!(reach(&mut r, 1, 9, true));
        assert_eq!(r.log[1], (Trace::Other(EE_UNITS_CU_S_CAPTURE_BORDERING), 9, 1, 0));
        let mut r = Rec::default();
        ignore_target(&mut r, 1, 9);
        assert_eq!(ops(&r), [Trace::Other(EE_UNITS_CU_S_WORLD_IGNORE), Trace::Other(EE_UNITS_CU_S_CAPTURE_IGNORE)]);
    }

    #[test]
    fn the_animation_frame() {
        let mut r = Rec::default();
        set_animation_frame(&mut r, 1, 7);
        assert_eq!(
            r.log,
            [
                (Trace::Other(EE_UNITS_CU_S_ANIMATION_MODEL), 0, 0, 0),
                (Trace::Other(EE_UNITS_CU_S_SET_MODEL_FRAME), 0, 7, 0)
            ]
        );
    }

    #[test]
    fn the_insurance_line_is_built_in_the_originals_order() {
        let mut r = Rec::default();
        insurance_chat(&mut r, 1, 0x60, 3, 100);
        assert_eq!(ops(&r), [Trace::Other(EE_UNITS_CU_S_INSURANCE_CHAT_LINE)]);
        assert_eq!(r.log[0].1, 0x60);
        let text = insurance_text(3, 100);
        assert_eq!(text.last(), Some(&0));
        let amount = text.windows(4).position(|w| w == b"100 ");
        assert!(amount.is_some(), "{:?}", String::from_utf8_lossy(&text));
    }
}
