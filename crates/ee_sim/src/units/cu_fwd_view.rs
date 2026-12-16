//! Simple and complex units forward member calls directly to the Rust implementation.
//! The unit's object kind selects the implementation of virtual calls. This module also
//! manages arena holder counts and writes unit values to the out-of-sync dump.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::capture_units::game::{capture_read_for, ReadCapture};
use crate::units::cu_body::CuHost;
use crate::units::cu_records::RecordQuery;
use std::os::raw::c_void;

use crate::units::eu_body::*;
use crate::units::eu_more::{self, game::Game as Simple};
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use crate::units::rec;
use crate::units::step::UnitStep;

pub(crate) fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// `UReferenceCounter::Reference()` on a unit (increments arena holder count).
pub(crate) fn add_unit_ref_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    unit_reference_in(owner, unit);
}

/// Retain the unit and return the same arena generation the holder protects.
pub fn unit_reference_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> Option<crate::ids::UnitId> {
    UnitStep::for_owner(owner, unit, |mut step| step.retain())
}

/// Decrement the arena holder count. The final release dispatches to the unit's class.
pub fn release_unit_ref_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    let _ = release_and_read_in(owner, unit, |_, _| ());
}

impl dyn crate::world::game_hooks::GameWorld + '_ {
    /// A retained effect must release the same generation even if the arena
    /// recycled its backing allocation during a map change.
    pub fn retain_effect_unit(&self, unit: u64) -> Option<crate::ids::UnitId> {
        unit_reference_in(self, unit)
    }

    pub fn release_effect_unit(&self, unit: u64, generation: Option<crate::ids::UnitId>) {
        if let Some(key) = generation {
            self.release_generation(unit, key);
        }
    }

    pub(crate) fn release_generation(&self, unit: u64, key: crate::ids::UnitId) {
        release_checked(self, unit, Some(key), |_, _| ());
    }

    pub fn effect_unit_by_id(&self, id: u32) -> u64 {
        self.inspect(|world| crate::units::uu_cases::world_unit_in(world, id))
    }
}

/// Copy fields from a surviving unit while releasing the creator's holder.
/// The projection only reads the supplied records. A last dereference can
/// reenter unit teardown, so dispatch that after releasing the world.
pub(crate) fn release_and_read_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    inspect: impl FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
) -> Option<R> {
    release_checked(owner, unit, None, inspect)
}

fn release_checked<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    generation: Option<crate::ids::UnitId>,
    inspect: impl FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
) -> Option<R> {
    use super::cu_records::Release;
    match UnitStep::for_owner(owner, unit, |step| {
        if generation.is_some() && generation != step.key {
            return None;
        }
        step.release(inspect)
    })? {
        Release::Retained(snapshot) => return Some(snapshot),
        Release::Complex(pending) => {
            crate::units::cu_small::last_dereference(
                &mut crate::units::cu_body::game::Game::for_owner(owner),
                unit,
                pending,
            );
        }
        Release::Simple => eu_more::last_dereference(&mut Simple::for_owner(owner), unit),
    }
    None
}

pub(crate) fn is_complex_in(w: &crate::World, unit: u64) -> bool {
    rec::unit_in(w, unit).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
}

pub(crate) fn class_for(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    owner.inspect(|w| rec::unit_class_handle_in(w, unit))
}

/// Marks `unit` dying in the arena and returns whether it is a complex unit.
pub(super) fn mark_dying_for(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
    UnitStep::for_owner(owner, unit, |step| {
        let Some(id) = step.key else { return false };
        let units = step.world.units_mut();
        units.mark_dying(id);
        units.get(id).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
    })
}

/// The virtual `SightOn(x, y)` / `SightOff(x, y)` (an `EEUnit`'s are empty).
fn sight(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, at: Option<(u32, u32)>, on: bool) {
    let Some((x, y)) = owner.inspect(|w| {
        let u = rec::unit_in(w, unit)?;
        (u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
            .then_some(at.unwrap_or((u.rts.mTileX as u32, u.rts.mTileY as u32)))
    }) else {
        return;
    };
    crate::units::sight_host::ee_units_sight(owner, unit, x, y, on);
}

pub(crate) fn is_foundation_in(w: &crate::World, unit: u64) -> bool {
    rec::unit_in(w, unit).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation)
}

/// The complex unit's location's x, y, z (its transformation's last column)
fn location(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> [f32; 3] {
    owner.inspect(|w| {
        rec::unit_in(w, unit)
            .map(|u| {
                let m = &u.physical_model.location.m;
                [m[0][3], m[1][3], m[2][3]]
            })
            .unwrap_or([0.0; 3])
    })
}

// ---- units round 20 (fork C): the owner's and the class's members whose bodies are Rust (player_kind.rs,
// player_econ.rs, uck_dispatch.rs) and the plain reads of the player records, called here (the hosts' cases went)

/// `mPlayer` (an `EEPlayer*`)
pub(crate) fn owner_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    super::cu_view::LocalOwnership.live_in(owner, unit).owner
}

/// Resolve the owner and producing type together. Player callbacks must
/// run after the unit and class borrows end.
fn owner_and_type(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> (u64, i32) {
    owner.inspect(|w| {
        rec::unit_and_class_in(w, unit)
            .map(|(u, cls)| {
                let player = rec::player_handle_in(w, u.rts.mPlayer);
                (player, cls.map_or(0, |c| c.fields.mUnitType as i32))
            })
            .unwrap_or_default()
    })
}

pub(crate) fn is_aircraft_in(world: &crate::World, class: u64) -> bool {
    crate::units::rec::ClassRef::Handle(class).resolve(world).is_some_and(crate::units::cls_dispatch::is_aircraft)
}

/// Runs `f` on `player`'s owned [`EeUnitsPlayerObjects`] in `World`.
fn with_player_objects<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    f: impl FnOnce(&crate::units::player_objects::EeUnitsPlayerObjects) -> R,
) -> Option<R> {
    owner.inspect(|w| {
        crate::units::player::with_player_in(w, crate::units::player::PlayerLookup::SlotOf(player), |p| f(&p.objects))
    })
}

/// `EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(GetUnitClass())`: the unit's class when it is a transport, else 0
pub(crate) fn transport_class(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    owner.inspect(|w| {
        rec::unit_and_class_in(w, unit).and_then(|(_, cls)| cls).map_or(0, crate::units::cu_cargo::transport_handle)
    })
}

impl crate::units::cu_body::UnitServices for crate::units::cu_body::game::Game<'_> {
    fn set_land_planet(&mut self, unit: u64) {
        crate::units::uu_cloak::game::set_land_planet(self.world_owner(), unit);
    }
    fn refund_technology(&mut self, unit: u64, node: u64, fraction: f32) {
        let (player, kind) = owner_and_type(self.world_owner(), unit);
        if let Some(refs) = crate::units::player::refs_of(self.world_owner(), player) {
            refs.economy(|e| e.refund(self.world_owner(), node, kind as i32, fraction));
        }
    }
    fn part_unit_completed(&mut self, part: u64, player: u64) {
        crate::units::player_kind::unit_completed(self.world_owner(), player, part);
    }
    fn player_views(&mut self, part: u64, player: i64) -> bool {
        with_player_objects(self.world_owner(), player as u64, |o| o.mViewedUnit.raw() as u64 == part).unwrap_or(false)
    }
    fn player_selected_views(&mut self, part: u64, player: i64) -> bool {
        with_player_objects(self.world_owner(), player as u64, |o| o.mSelectedViewedUnit.raw() as u64 == part)
            .unwrap_or(false)
    }
    fn player_update_selection(&mut self, _part: u64, player: i64) {
        crate::units::selection::update_selection(
            &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
            player as u64,
            0,
            true,
        );
    }
    fn player_clear_selected_viewed(&mut self, _part: u64, player: i64) {
        crate::units::player_body::set_selected_viewed_unit(
            &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
            player as u64,
            0,
        );
    }
    fn set_off_map_reason(&mut self, other: u64, reason: i64) {
        self.world_owner().update(|world| crate::units::player_lists::set_reason_in(world, other, reason as i32));
    }
    fn flies_over(&mut self, unit: u64, selected: Option<std::num::NonZeroU64>) -> bool {
        self.world_owner().inspect(|world| {
            let class = selected.map_or_else(|| rec::unit_class_handle_in(world, unit), std::num::NonZeroU64::get);
            crate::world::ClassView::from_world_handle(world, class)
                .is_some_and(|c| crate::units::cls_dispatch::flies_over(c.category() as usize, c.domains()))
        })
    }
    fn class_is_aircraft(&mut self, unit: u64, selected: Option<std::num::NonZeroU64>) -> bool {
        (super::unit_queries::UnitQueries { unit, class: 0 }).inspect_target_for(self.world_owner(), |t| match selected
        {
            Some(cls) => is_aircraft_in(t.world, cls.get()),
            None => t
                .unit()
                .and_then(|u| u.unit.mUnitClass)
                .and_then(|id| crate::units::rec::ClassRef::Slot(id).resolve(t.world))
                .is_some_and(crate::units::cls_dispatch::is_aircraft),
        })
    }
    fn transport_domains(&mut self, unit: u64) -> u8 {
        self.world_owner()
            .inspect(|w| rec::unit_and_class_in(w, unit).and_then(|(_, c)| c).map_or(0, |c| c.fields.mDomains))
    }
    fn transport_unload_range(&mut self, unit: u64) -> f32 {
        self.world_owner()
            .inspect(|w| rec::unit_and_class_in(w, unit).and_then(|(_, c)| c).map_or(0.0, |c| c.fields.mUnloadRange))
    }
    fn capture_in_reach(&mut self, unit: u64, target: u64, result: (bool, i64)) {
        let (reach, before) = result;
        let tag = self
            .world_owner()
            .inspect(|w| rec::unit_in(w, unit).map_or(0, |u| u.complex.mWeaponTagPoint as u64 as u32));
        capture_read_for(
            self.world_owner(),
            ReadCapture {
                which: 0,
                func: crate::combat::cg_query::EE_COMBAT_HR_IN_REACH,
                unit,
                target,
                result: i32::from(reach),
                extra: [before as u32, tag, 0],
            },
        );
    }
    fn capture_can_reach(&mut self, unit: u64, target: u64, result: bool) {
        capture_read_for(
            self.world_owner(),
            ReadCapture {
                which: 1,
                func: crate::combat::cg_query::EE_COMBAT_XR_CAN_REACH_UNIT,
                unit,
                target,
                result: i32::from(result),
                extra: [0; 3],
            },
        );
    }
    fn capture_bordering(&mut self, unit: u64, target: u64, result: bool) {
        capture_read_for(
            self.world_owner(),
            ReadCapture {
                which: 1,
                func: crate::combat::cg_query::EE_COMBAT_XR_BORDERING,
                unit,
                target,
                result: i32::from(result),
                extra: [0; 3],
            },
        );
    }
    fn sight_on(&mut self, unit: u64, tile: (i64, i64)) {
        let (x, y) = tile;
        sight(self.world_owner(), unit, Some((x as u32, y as u32)), true);
    }
    fn sight_off(&mut self, unit: u64, tile: (i64, i64)) {
        let (x, y) = tile;
        sight(self.world_owner(), unit, Some((x as u32, y as u32)), false);
    }
    fn kill_part(&mut self, part: u64, killed: bool) {
        if mark_dying_for(self.world_owner(), part) {
            crate::units::cu_body::kill(self, part, killed, false, false);
        } else {
            crate::units::eu_body::game::kill_in(self.world_owner(), part, killed, false, false);
        }
    }
    fn kill_unit(&mut self, other: u64) {
        if mark_dying_for(self.world_owner(), other) {
            crate::units::cu_body::kill(self, other, false, false, false);
        } else {
            crate::units::eu_body::game::kill_in(self.world_owner(), other, false, false, false);
        }
    }
    fn unit_kill(&mut self, unit: u64, flags: i64) {
        crate::units::eu_body::game::kill_in(self.world_owner(), unit, flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
    }
    fn unit_remove(&mut self, unit: u64) {
        let foundation = self.world_owner().inspect(|w| rec::unit_in(w, unit).is_some_and(|u| u.complex.mIsFoundation));
        eu_more::remove(&mut Simple::for_owner(self.world_owner()), unit, foundation);
    }
    fn unit_load_media(&mut self, unit: u64, foundation: bool) {
        eu_more::load_media(&mut Simple::for_owner(self.world_owner()), unit, foundation);
    }
    fn remove_cloak_effect(&mut self, unit: u64) {
        crate::units::uu_cloak::remove_cloak_effect(&mut crate::units::uu_cloak::game::Cloak(self.world_owner()), unit);
    }
    fn random_point_ahead(&mut self, unit: u64, point: &mut [f32; 4]) -> bool {
        let mut out = [0.0f32; 2];
        let r = crate::units::landing::random_point_ahead_in(self.world_owner(), unit, &mut out);
        point[0] = out[0];
        point[1] = out[1];
        r
    }
    fn part_set_away(&mut self, part: u64) {
        let z = super::step::UnitStep::for_owner(self.world_owner(), part, |step| {
            super::uc_body::UnitEdit::KeepMapPosition.apply_in(step.world, part);
            step.key.and_then(|id| step.world.units().get(id)).map_or(0., |u| u.complex.mLastMapPosition.z)
        });
        crate::units::u12a_small::game::cu_set_location(self.world_owner(), part, -10000.0, -10000.0, z, true);
    }
    fn in_reach_of(&mut self, unit: u64, other: u64) -> bool {
        crate::units::u12a_small::is_in_reach(Default::default(), self, other, unit)
    }
    fn get_position(&mut self, unit: u64, position: &mut [f32; 4]) {
        let l = location(self.world_owner(), unit);
        position[..3].copy_from_slice(&l);
    }
    fn distance_squared_to_tile(&mut self, unit: u64, tile: (i64, i64)) -> f32 {
        let (x, y) = tile;
        let m = self
            .world_owner()
            .inspect(|w| rec::unit_in(w, unit).map_or([[0.0; 4]; 4], |u| u.physical_model.location.m));
        crate::units::u12a_small::game::cu_distance_squared_to_tile(&m, x as i32, y as i32)
    }
    fn unit_container_dereference(&mut self, other: u64) {
        let link = crate::units::cu_records::Query::Container.live_in(self.world_owner(), other) as u64;
        release_unit_ref_in(self.world_owner(), link);
    }
    fn holder_release(&mut self, unit: u64) {
        let holder = crate::units::cu_records::Query::Holder.live_in(self.world_owner(), unit) as u64;
        crate::units::cu_world::release_held(self, holder, unit);
    }
    fn unit_init(&mut self, unit: u64, identity: (u64, i64)) {
        let (kind, player) = identity;
        let class = if kind != 0 { kind } else { class_for(self.world_owner(), unit) };
        eu_more::init_complex(&mut Simple::for_owner(self.world_owner()), unit, class, player as u64);
    }
    // The base EEUnit contributes zero for all checksum flags.
    fn unit_checksum(&mut self, _flags: i64) -> i32 {
        0
    }
    fn sound_parameters(&mut self, unit: u64, sound: u64, parameters: &mut [f32; 4]) {
        let [v, pa, pi, ..] = parameters;
        crate::units::uck_dispatch::game::ee_units_uck_sound(
            self.world_owner(),
            p(class_for(self.world_owner(), unit)),
            p(unit),
            p(sound),
            v,
            pa,
            pi,
        );
    }
    fn swim_animation(&mut self, unit: u64) -> Option<(bool, i64)> {
        use crate::units::{cu_records::Query, pm_host};
        self.world_owner().inspect(|w| {
            pm_host::has_swim_animation_in(w, unit)
                .then(|| (pm_host::is_swimming_in(w, unit), Query::Animation.get(w, unit)))
        })
    }
    fn reference_other(&mut self, _unit: u64, other: u64) {
        add_unit_ref_in(self.world_owner(), other);
    }
    fn reset_complex(&mut self, unit: u64) {
        crate::units::cu_life::reset(self, unit, 1, false);
    }
    fn reset_rts(&mut self, unit: u64) {
        eu_more::Lifecycle::rts_reset(&mut Simple::for_owner(self.world_owner()), unit);
    }
    fn generated_count(&mut self, unit: u64) -> usize {
        self.world_owner().inspect(|w| rec::unit_in(w, unit).map_or(0, |u| u.complex.mAreaEffects.len()))
    }
    fn reset_unit(&mut self, unit: u64) {
        eu_more::reset(&mut Simple::for_owner(self.world_owner()), unit);
    }
    fn action_changed(&mut self, unit: u64) {
        crate::units::uck_kinds::game::action_changed_in(self.world_owner(), class_for(self.world_owner(), unit), unit);
    }
    fn unit_action_changed(&mut self, _unit: u64, other: u64) {
        crate::units::uck_kinds::game::action_changed_in(
            self.world_owner(),
            class_for(self.world_owner(), other),
            other,
        );
    }
    fn unit_copy_from(&mut self, unit: u64, other: u64) {
        eu_more::copy_from(&mut Simple::for_owner(self.world_owner()), unit, other);
    }

    fn unit_taken(&mut self, unit: u64, suppress: bool) {
        OwnedLiveUnit { owner: self.world_owner(), unit }.taken(suppress);
    }
    fn update_free_unit_power(&mut self, _unit: u64, player: u64) {
        // `UpdateFreeUnitPower()`: EEPlayerUnits(player, 12)
        if let Some(refs) = crate::units::player::refs_of(self.world_owner(), player) {
            crate::units::player::with_ref(&refs, |p| p.update_free_unit_power(self.world_owner()));
        }
    }
    fn can_produce(&mut self, unit: u64, technology: i64) -> bool {
        let (player, kind) = owner_and_type(self.world_owner(), unit);
        crate::units::player_kind::can_produce(self.world_owner(), player, (technology as i32, kind, 1), false, 2, None)
    }
    fn pay(&mut self, unit: u64, node: u64) {
        let (player, kind) = owner_and_type(self.world_owner(), unit);
        crate::units::player_kind::pay(self.world_owner(), player, node, kind, 1.0);
    }
    fn can_afford(&mut self, unit: u64, node: u64) -> bool {
        let (player, kind) = owner_and_type(self.world_owner(), unit);
        crate::units::player::refs_of(self.world_owner(), player)
            .is_some_and(|r| r.can_afford(self.world_owner(), node, kind, 1))
    }
    fn hero_count(&mut self, unit: u64) -> i32 {
        crate::units::player::refs_of(self.world_owner(), owner_in(self.world_owner(), unit))
            .map_or(0, |r| r.hero_count(self.world_owner(), true, true))
    }
    fn part_owner(&mut self, _unit: u64, part: u64) -> u64 {
        owner_in(self.world_owner(), part)
    }
    fn off_map_info(&mut self, _unit: u64, cargo: u64) -> u64 {
        let found = cargo != 0
            && self
                .world_owner()
                .inspect(|w| {
                    crate::units::player_lists::with_player_lists_in(
                        w,
                        super::cu_view::LocalOwnership.resolve(w, cargo).owner,
                        |l| l.off_map.iter().rev().any(|r| r.mUnit.raw() as u64 == cargo),
                    )
                })
                .unwrap_or(false);
        if found {
            cargo
        } else {
            0
        }
    }
    fn deselect(&mut self, unit: u64, part: u64) {
        crate::units::selection::deselect_unit(
            &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
            owner_in(self.world_owner(), unit),
            part,
        );
    }
    fn is_land_building(&mut self, unit: u64) -> bool {
        rec::with_unit_and_class_in(self.world_owner(), unit, |_, _, class| {
            class.is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize))
        })
        .unwrap_or_default()
    }
    fn part_is_land_building(&mut self, _unit: u64, part: u64) -> bool {
        self.is_land_building(part)
    }
    fn affecting_count(&mut self, unit: u64) -> usize {
        self.world_owner().inspect(|w| rec::unit_in(w, unit).map_or(0, |u| u.complex.mAffectingAreaEffects.len()))
    }

    fn transport_class(&mut self, unit: u64) -> u64 {
        transport_class(self.world_owner(), unit)
    }
    fn transport_has_room(&mut self, unit: u64, check: crate::units::cu_cargo::RoomCheck) -> bool {
        crate::units::ucn_noted::ee_units_ucn_has_room(self.world_owner(), check.class, unit, check.complex)
    }
    fn show_local_refund(&mut self, unit: u64) -> Option<u64> {
        let (owner, target) =
            super::player_units::UnitQuery::Unit(unit).read_for(self.world_owner(), |world, unit| {
                let owner = crate::units::rec::player_handle_in(
                    world,
                    world.units().get_by_handle(unit).and_then(|u| u.rts.mPlayer),
                );
                let current = crate::world::WorldView::from_world(world)
                    .and_then(|w| w.current_player())
                    .map_or(0, |p| p.handle());
                (owner == current).then(|| (owner, super::uu_cases::Attachment::capture(world, unit)))
            })??;
        target.emit(self.world_owner(), crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter, true);
        Some(owner)
    }

    fn show_teleport_arrival(&mut self, unit: u64, cargo: u64) {
        use super::cu_records::{ClassField, Query};
        let arrival = super::player_units::UnitQuery::Unit(unit).read_for(self.world_owner(), |world, carrier| {
            (Query::Class(ClassField::UnitType).get(world, carrier) == super::cu_cargo::UNIT_TYPE_TELEPORTER)
                .then(|| super::uu_cases::Attachment::capture(world, cargo))
        });
        if let Some(Some(target)) = arrival {
            target.emit(
                self.world_owner(),
                crate::game_ids::EEGraphicEffectID::kGraphicEffectCalamityTeleportIn,
                false,
            );
        }
    }
    fn reference_unit(&mut self, unit: u64) {
        add_unit_ref_in(self.world_owner(), unit);
    }
    fn sight_on_here(&mut self, unit: u64) {
        sight(self.world_owner(), unit, None, true);
    }
    fn part_sight_off(&mut self, _unit: u64, part: u64) {
        sight(self.world_owner(), part, None, false);
    }
    fn part_sight_on(&mut self, _unit: u64, part: u64) {
        sight(self.world_owner(), part, None, true);
    }
    fn other_is_foundation(&mut self, _unit: u64, other: u64) -> bool {
        self.world_owner().inspect(|w| is_foundation_in(w, other))
    }
    fn add_dead_statistic(&mut self, unit: u64) -> i32 {
        crate::units::player_rest::game::ee_units_dead_unit_statistic(self.world_owner(), unit)
    }
    fn unit_dead_statistic(&mut self, _unit: u64, cargo: u64) -> i32 {
        crate::units::player_rest::game::ee_units_dead_unit_statistic(self.world_owner(), cargo)
    }
    fn dereference(&mut self, _unit: u64, other: u64) {
        release_unit_ref_in(self.world_owner(), other);
    }
    fn floor_coordinate(&mut self, _unit: u64, value: f32) -> i32 {
        ee_base::math::um::floor(value)
    }
    fn float_to_long(&mut self, _unit: u64, value: f32) -> i32 {
        ee_base::math::um::lrintf(value)
    }
}

/// Unit handle bound to an explicit [`GameWorld`](crate::world::game_hooks::GameWorld) across callbacks.
pub(super) struct OwnedLiveUnit<'a> {
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(super) unit: u64,
}

impl Relocation for OwnedLiveUnit<'_> {
    fn prepare(&mut self, origin: &MoveOrigin, (x, y): (i64, i64)) {
        use crate::app::minimap::live::{move_unit, Movement};
        use crate::units::{cu_view, player_lists};
        let unit = self.unit;
        let (tx, ty) = origin.coords;
        if x == crate::units::eu_body::OFF_MAP {
            let time = origin.off_map_time;
            player_lists::player_off_map_in(
                self.owner,
                origin.owner,
                player_lists::OffMapOp::Add { unit, x: tx as i32, y: ty as i32, time },
            );
        } else if tx == crate::units::eu_body::OFF_MAP {
            player_lists::player_off_map_in(self.owner, origin.owner, player_lists::OffMapOp::Remove { unit });
        }
        // Updating the minimap only edits the display. Both decisions use the
        // old tile, after the off-map list and collision updates.
        let Some((draw, sight_origin)) = self.owner.update(|w| {
            if origin.complex && (tx == OFF_MAP || x == OFF_MAP) {
                cu_view::UnitEdit::FinishCollisionPass.apply_in(w, unit);
            }
            let u = rec::unit_in(w, unit)?;
            let local = cu_view::LocalOwnership.resolve(w, unit);
            let draw = u.unit.mHitPoints != 0
                && !local.viewer.is_some_and(|viewer| crate::units::uu_reads::cloaked_enemy_in(w, u, viewer))
                && (local.viewer == Some(local.owner) || !is_foundation_in(w, unit));
            let sight_origin =
                (u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT).then_some((u.rts.mTileX, u.rts.mTileY));
            Some((draw, sight_origin))
        }) else {
            return;
        };
        if draw {
            move_unit(self.owner, unit, Movement::MoveTo([x as i32, y as i32]));
        }
        if let Some((tx, ty)) = sight_origin {
            crate::units::cu_world::sight_moved(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                i64::from(tx),
                i64::from(ty),
                x,
                y,
            );
        }
    }
    fn leave(&mut self, origin: &MoveOrigin, to: (i64, i64)) -> bool {
        use crate::units::uck_dispatch::game;
        let unit = self.unit;
        let Some((same_region, class)) = self.owner.inspect(|w| {
            let (u, c) = rec::unit_and_class_in(w, unit)?;
            let map = w.map()?;
            map.tile_at_pos(u.rts.mTile?)?;
            let class = c.map_or(0, |c| c.as_handle());
            if c.is_some_and(|c| c.fields.mTileSize > 1) {
                return Some((false, class));
            }
            let size = map
                .unit_regions_ref()
                .filter(|_| map.unit_regions_handle() == origin.regions as usize)
                .map_or(0, |r| r.size() as i32);
            Some((
                within_region(origin.coords, to, size)
                    && crate::world::WorldView::from_world(w).is_some_and(|v| !v.rts().get().mMap.is_null())
                    && map.tile(i64::from(to.0 as u32), i64::from(to.1 as u32)).is_some(),
                class,
            ))
        }) else {
            return false;
        };
        if !same_region {
            game::region_membership(self.owner, class, unit, false);
            crate::units::host_fwd::update_influence_in(self.owner, unit, crate::cp::influence::InfluenceChange::Leave);
        }
        game::tile_membership(self.owner, class_for(self.owner, unit), unit, false);
        same_region
    }
    fn enter(&mut self, to: (i64, i64), same_region: bool) {
        use crate::units::uck_dispatch::game;
        let unit = self.unit;
        game::tile_membership(self.owner, class_for(self.owner, unit), unit, true);
        if !same_region {
            game::region_membership(self.owner, class_for(self.owner, unit), unit, true);
            crate::units::host_fwd::update_influence_in(
                self.owner,
                unit,
                crate::cp::influence::InfluenceChange::Enter(to.0 as i32, to.1 as i32),
            );
        }
    }
}

impl OwnedLiveUnit<'_> {
    pub(super) fn selected_owner(
        &self,
        require_tile: bool,
    ) -> Option<std::sync::Arc<crate::world::game_hooks::SharedWorld>> {
        self.owner.inspect(|world| {
            let record = rec::unit_in(world, self.unit)?;
            if require_tile && record.rts.mTileNode.is_none() {
                return None;
            }
            let local = crate::world::WorldView::from_world(world)?.current_player()?.handle();
            if rec::player_handle_in(world, record.rts.mPlayer) != local {
                return None;
            }
            (crate::units::cu_records::Query::Selected.get(world, self.unit) != 0).then(|| world.shared.clone())
        })
    }
    fn cloaked_enemy(&self) -> bool {
        crate::units::uu_reads::cloaked_enemy(self.owner, self.unit)
    }
    pub(super) fn current(&self) -> bool {
        let local = self.owner.inspect(|w| super::cu_view::LocalOwnership.resolve(w, self.unit));
        local.viewer == Some(local.owner)
    }
    pub(super) fn unit_owner(&self) -> u64 {
        self.owner.inspect(|w| super::cu_view::LocalOwnership.resolve(w, self.unit).owner)
    }
}

impl UnitLife for OwnedLiveUnit<'_> {
    fn set_points(&mut self, points: i64) {
        let unit = self.unit;
        self.owner.update(|w| {
            if rec::unit_in(w, unit).is_some_and(|u| i64::from(u.unit.mHitPoints) != points) {
                crate::units::cu_view::UnitEdit::HitPoints(points as i32).apply_in(w, unit);
            }
            let Some((u, class)) = rec::unit_and_class_in(w, unit) else { return };
            if class.is_some_and(|c| c.fields.mIsInactive) && u.unit.mHitPoints <= 0 {
                let handle = w.units().handle_of_opt(u.unit.mComplexUnit);
                if handle != 0 {
                    crate::app::active_ffi::queue_unit_in(w, handle, true);
                }
            }
        });
        if let Some(owner) = self.selected_owner(true) {
            crate::units::host_fwd::post_424(&owner);
        }
    }
    fn begin_death(&mut self) -> bool {
        use crate::units::dm_body;
        let unit = self.unit;
        let Some((tile, off_map, player)) = self.owner.inspect(|w| {
            let u = rec::unit_in(w, unit)?;
            if u.unit.mHitPoints == 0 {
                return None;
            }
            Some((
                u.rts.mTile.and_then(|t| w.map()?.tile_at_pos(t)).map_or(0, |t| t.as_handle() as u64),
                i64::from(u.rts.mTileX) == crate::units::eu_body::OFF_MAP,
                rec::player_handle_in(w, u.rts.mPlayer),
            ))
        }) else {
            return false;
        };
        if off_map {
            crate::units::player_lists::player_off_map_in(
                self.owner,
                player,
                crate::units::player_lists::OffMapOp::Remove { unit },
            );
        }
        sight(self.owner, unit, None, false);
        // Sight updates can change the image list. Keep the original tile,
        // but resolve the dying unit and its owner again after the update.
        use dm_body::DmHost;
        let mut manager = dm_body::game::Game::for_owner(self.owner);
        let reveal = manager.read(|world| {
            let u = rec::unit_in(world, unit)?;
            if u.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT || !u.complex.mIsFoundation {
                return None;
            }
            let owner = crate::world::UnitView::from_world_handle(world, unit)?.player_in(world);
            let id = owner.as_ref().map_or(0, |p| i64::from(p.id() as i32));
            dm_body::get_doppelganger(world, tile, unit, id)?;
            Some((u.rts.mTileX, u.rts.mTileY, owner.map_or(0, |p| p.handle())))
        });
        if let Some((x, y, owner)) = reveal {
            dm_body::tile_shown(&mut manager, tile, i64::from(x), i64::from(y), owner);
        }
        true
    }
    fn mark_dead(&mut self, killed: bool) -> bool {
        let unit = self.unit;
        self.owner.update(|w| {
            crate::units::cu_view::UnitEdit::HitPoints(0).apply_in(w, unit);
            let complex = rec::complex_handle_in(w, unit) != 0;
            if killed && !complex {
                let effect = rec::unit_and_class_in(w, unit).and_then(|(_, c)| c).map(|c| c.links.mDeathEffect);
                if let Some(effect) = effect.filter(|e| !e.is_null()) {
                    w.emit_effect(crate::units::host_fwd::unit_request(unit, effect.raw() as u64, false));
                }
            }
            complex
        })
    }
    fn death_sound(&mut self) {
        use crate::units::audio::{self, Playback};
        let unit = self.unit;
        // Effect delivery can reenter gameplay. Resolve the sound afterwards.
        let (link, class) =
            self.owner.inspect(|w| (audio::UnitCue::Death.resolve(w, unit).handle, rec::unit_class_handle_in(w, unit)));
        if link != 0 {
            let (mut volume, mut pan, mut pitch) = (0.0, 0.0, 0.0);
            crate::units::uck_dispatch::game::ee_units_uck_sound(
                self.owner,
                p(class),
                p(unit),
                p(link),
                &mut volume,
                &mut pan,
                &mut pitch,
            );
            // Parameter lookup can invoke class behavior, so read the sound again.
            self.owner
                .inspect(|w| audio::UnitCue::Death.resolve(w, unit))
                .play(self.owner, Playback::Spatial([volume, pan, pitch]));
        }
    }
    fn clear_death_resource(&mut self) {
        self.owner.update(|w| {
            if rec::unit_and_class_in(w, self.unit)
                .and_then(|(_, c)| c)
                .is_some_and(|c| loses_resource(i64::from(c.fields.mCategory), c.fields.mUnitType))
            {
                crate::units::cu_view::UnitEdit::ResourceAmount(0).apply_in(w, self.unit);
            }
        });
    }
    fn take(&mut self, amount: i32) -> bool {
        self.owner.update(|w| take_resource(w, self.unit, amount))
    }
    fn restore_sight(&mut self) {
        sight(self.owner, self.unit, None, true);
    }
    fn leave_minimap(&mut self) {
        use crate::app::minimap::live::{move_unit, Movement};
        if !self.cloaked_enemy() {
            move_unit(self.owner, self.unit, Movement::MoveTo([crate::units::eu_body::OFF_MAP as i32; 2]));
        }
    }
    fn release_camera(&mut self) {
        for slot in 0..2 {
            // Recheck the next slot after release, which can retire the unit.
            let selected = self.owner.inspect(|world| {
                rec::unit_in(world, self.unit)?;
                let id = world.shared.camera.unit(slot);
                (super::ffi::UnitLookup::Live.resolve_in(world, id) as u64 == self.unit).then(|| world.shared.clone())
            });
            if let Some(owner) = selected {
                owner.camera.release(slot, |id| {
                    let held = self.owner.inspect(|world| {
                        rec::unit_in(world, self.unit).map_or(0, |_| super::ffi::UnitLookup::Live.resolve_in(world, id))
                    });
                    if held != 0 {
                        release_unit_ref_in(self.owner, held as u64);
                    }
                });
            }
        }
    }
    fn taken(&mut self, keep: bool) {
        crate::units::player_kind::unit_taken(self.owner, self.unit_owner(), self.unit, keep);
    }
    fn remove(&mut self) {
        crate::units::player_units::kill_unit(
            self.owner,
            crate::units::player_units::Roster::OwnerOf(self.unit),
            self.unit,
            false,
        );
    }
}
