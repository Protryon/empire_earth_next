//! Simple and complex units forward member calls directly to the Rust implementation.
//! The unit's object kind selects the implementation of virtual calls. This module also
//! manages arena holder counts and writes unit values to the out-of-sync dump.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::capture_units::game::{capture_read_for, capture_read_with, ReadCapture};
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

    /// Hold the generation found in the saved player's bucket before releasing the world.
    pub fn restore_effect_unit(&self, id: u32) -> (u64, Option<crate::ids::UnitId>) {
        UnitStep::for_owner(self, super::step::StepUnit::Saved(id), |mut step| (step.handle, step.retain()))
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
    let release = UnitStep::for_owner(owner, unit, |step| {
        if generation.is_some_and(|key| step.key != Some(key)) {
            return None;
        }
        step.release(inspect)
    })?;
    finish_release(owner, unit, release)
}

pub(super) fn finish_release<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    release: super::cu_records::Release<R>,
) -> Option<R> {
    use super::cu_records::Release;
    match release {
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
    rec::with_unit_class_in(owner, unit, |_, class| class.as_handle()).unwrap_or(0)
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

use super::sight_host::{complex_sight as sight, PreparedSight};

pub(crate) fn is_foundation_in(w: &crate::World, unit: u64) -> bool {
    rec::unit_in(w, unit).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation)
}

/// `mPlayer` (an `EEPlayer*`)
pub(crate) fn owner_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    super::cu_view::LocalOwnership.live_in(owner, unit).owner
}

/// Resolve the owner and producing type together. Player callbacks must
/// run after the unit and class borrows end.
fn owner_and_type(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> (u64, i32) {
    rec::with_unit_and_class_in(owner, unit, |w, u, cls| {
        let player = rec::player_handle_in(w, u.rts.mPlayer);
        (player, cls.map_or(0, |c| c.fields.mUnitType as i32))
    })
    .unwrap_or_default()
}

pub(crate) fn is_aircraft_in(world: &crate::World, class: u64) -> bool {
    crate::units::rec::ClassRef::Handle(class).resolve(world).is_some_and(crate::units::cls_dispatch::is_aircraft)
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
    fn capture_in_reach(&mut self, unit: u64, target: u64, result: (bool, i64)) {
        let (reach, before) = result;
        capture_read_with(self.world_owner(), unit, |view| ReadCapture {
            which: 0,
            func: crate::combat::cg_query::EE_COMBAT_HR_IN_REACH,
            unit,
            target,
            result: i32::from(reach),
            extra: [before as u32, view.map_or(0, |u| u.complex.mWeaponTagPoint), 0],
        });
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
        eu_more::remove(&mut Simple::for_owner(self.world_owner()), unit, true);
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
    fn unit_container_dereference(&mut self, other: u64) {
        let owner = self.world_owner();
        let pending = super::step::UnitStep::for_owner(owner, other, |step| {
            let link = super::cu_records::Query::Container.get(step.world, other) as u64;
            super::cu_records::FinalRelease::take(step.world, link)
        });
        if let Some(pending) = pending {
            pending.finish(owner);
        }
    }
    fn holder_release(&mut self, unit: u64) {
        super::cu_world::detach_held(self.world_owner(), None, unit);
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
    fn reference_other(&mut self, _unit: u64, other: u64) {
        add_unit_ref_in(self.world_owner(), other);
    }
    fn reset_complex(&mut self, unit: u64) {
        crate::units::cu_life::reset(self, unit, 1, false);
    }
    fn reset_rts(&mut self, unit: u64) {
        eu_more::Lifecycle::rts_reset(&mut Simple::for_owner(self.world_owner()), unit);
    }
    fn reset_unit(&mut self, unit: u64) {
        eu_more::reset(&mut Simple::for_owner(self.world_owner()), unit);
    }
    fn action_changed(&mut self, unit: u64) {
        crate::units::uck_kinds::game::current_action(self.world_owner(), unit, false);
    }
    fn unit_action_changed(&mut self, _unit: u64, other: u64) {
        crate::units::uck_kinds::game::current_action(self.world_owner(), other, false);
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
    fn hero_count(&mut self, unit: u64) -> i32 {
        crate::units::player::refs_of(self.world_owner(), owner_in(self.world_owner(), unit))
            .map_or(0, |r| r.hero_count(self.world_owner(), true, true))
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
    fn transport_has_room(&mut self, unit: u64, check: crate::units::cu_cargo::RoomCheck) -> bool {
        crate::units::ucn_noted::ee_units_ucn_has_room(self.world_owner(), check.class, unit, check.complex)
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
    fn record_death(&mut self, unit: u64, count: super::cu_body::DeathCount) {
        use super::player_stats::series;
        use super::player_units::Roster;
        let dead = count.target(unit);
        super::step::UnitStep::for_owner(self.world_owner(), dead, |step| {
            if let Some(index) = count.loss(|q| q.get(step.world, dead)) {
                series(Roster::OwnerOf(dead), index).raise_in(step.world, 1);
            }
            let index = super::player_rest::death_series(step.world, dead);
            if index != 0 {
                // Garrison losses are attributed to the building even if the cargo had another owner.
                let credited = if matches!(count, super::cu_body::DeathCount::Cargo { .. }) { dead } else { unit };
                series(Roster::OwnerOf(credited), index).lower_in(step.world, 1);
            }
        })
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
    fn off_map(&mut self, origin: &MoveOrigin, leaving: bool) {
        use crate::units::player_lists::{player_off_map_in, OffMapOp};
        let unit = self.unit;
        let change = if leaving {
            let (x, y) = origin.coords;
            OffMapOp::Add { unit, x: x as i32, y: y as i32, time: origin.off_map_time }
        } else {
            OffMapOp::Remove { unit }
        };
        player_off_map_in(self.owner, origin.owner, change);
    }
    fn refresh_visibility(&mut self, MoveVisibility { draw, sight_origin }: MoveVisibility, (x, y): (i64, i64)) {
        use crate::app::minimap::live::{move_unit, Movement};
        let unit = self.unit;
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
        let Some((same_region, class)) = rec::with_unit_and_class_in(self.owner, unit, |w, u, c| {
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
        })
        .flatten() else {
            return false;
        };
        if !same_region {
            game::region_membership(self.owner, class, unit, crate::cp::influence::InfluenceChange::Leave);
        }
        game::remove_from_tiles(self.owner, unit);
        same_region
    }
    fn enter(&mut self, to: (i64, i64), same_region: bool) {
        use crate::units::uck_dispatch::game;
        let unit = self.unit;
        let class = UnitStep::for_owner(self.owner, unit, |step| {
            let class = rec::unit_class_handle_in(step.world, unit);
            crate::units::uck_dispatch::add_to_tiles(
                step.world,
                crate::units::unit_queries::UnitQueries { unit, class },
            );
            class
        });
        if !same_region {
            game::region_membership(
                self.owner,
                class,
                unit,
                crate::cp::influence::InfluenceChange::Enter(to.0 as i32, to.1 as i32),
            );
        }
    }
}

fn departing_dot(world: &crate::World, record: &crate::world::Unit) -> Option<crate::app::minimap::live::UnitDot> {
    if super::uu_reads::cloaked_from_viewer(world, record) {
        return None;
    }
    crate::app::minimap::live::UnitDot::read(world, record)
}

impl OwnedLiveUnit<'_> {
    fn death_sound(&mut self, link: u64, class: u64) {
        use crate::units::audio::{self, Playback};
        let unit = self.unit;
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
        audio::UnitCue::Death.live_in(self.owner, unit).play(self.owner, Playback::Spatial([volume, pan, pitch]));
    }
}

impl UnitLife for OwnedLiveUnit<'_> {
    fn begin_death(&mut self) -> bool {
        use crate::units::dm_body;
        let unit = self.unit;
        let query = super::unit_queries::UnitQueries { unit, class: 0 };
        let Some((tile, off_map_owner, origin)) = query.inspect_link_for(self.owner, |w, u| {
            let start = DeathStart::read(w, u?)?;
            let origin = match (start.off_map_owner, start.sight) {
                (None, Some((x, y))) => Some((PreparedSight::read(w, unit), [x, y])),
                _ => None,
            };
            Some((start.tile, start.off_map_owner, origin))
        }) else {
            return false;
        };
        if let Some(player) = off_map_owner {
            crate::units::player_lists::player_off_map_in(
                self.owner,
                player,
                crate::units::player_lists::OffMapOp::Remove { unit },
            );
            // Off-map removal can run a destructor before sight changes.
            sight(self.owner, unit, None, false);
        } else if let Some((prepared, at)) = origin {
            prepared.run(self.owner, at, false);
        }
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
        // Prepare sight in whichever phase actually completes the death.
        // A queued effect or sound must run before that phase reads the unit.
        let ready = |world: &crate::World, phase: DeathPhase| match phase {
            DeathPhase::Effect(effect) => DeathPhase::Effect(effect),
            DeathPhase::Sound { link, class } => DeathPhase::Sound { link, class },
            DeathPhase::Ready { complex, sight } => {
                DeathPhase::Ready { complex, sight: sight.map(|(x, y)| (PreparedSight::read(world, unit), [x, y])) }
            }
        };
        let mut phase = UnitStep::for_owner(self.owner, unit, |mut step| {
            let phase = step.mark_dead(killed);
            if let DeathPhase::Effect(effect) = &phase {
                step.world.emit_effect(crate::units::host_fwd::unit_request(unit, *effect, false));
            }
            ready(step.world, phase)
        });
        let (complex, sight) = loop {
            match phase {
                DeathPhase::Effect(_) => {
                    phase = UnitStep::for_owner(self.owner, unit, |mut step| {
                        let phase = step.death_sound();
                        ready(step.world, phase)
                    })
                }
                DeathPhase::Sound { link, class } => {
                    self.death_sound(link, class);
                    phase = UnitStep::for_owner(self.owner, unit, |mut step| {
                        let sight = step.finish_death();
                        ready(step.world, DeathPhase::Ready { complex: false, sight })
                    });
                }
                DeathPhase::Ready { complex, sight } => break (complex, sight),
            }
        };
        if let Some((prepared, at)) = sight {
            prepared.run(self.owner, at, true);
        }
        complex
    }
    fn take_and_hide(&mut self, amount: i32) -> bool {
        use crate::app::minimap::live::Movement;
        let Some(dot) = UnitStep::for_owner(self.owner, self.unit, |step| {
            if !take_resource(step.world, step.handle, amount) {
                return None;
            }
            let unit = rec::unit_in(step.world, step.handle)?;
            Some(departing_dot(step.world, unit))
        }) else {
            return false;
        };
        if let Some(dot) = dot {
            dot.apply(Movement::Hide);
        }
        true
    }
    fn leave_minimap(&mut self) {
        use crate::app::minimap::live::Movement;
        if let Some(Some(dot)) =
            rec::with_world_unit_in(self.owner, self.unit, |world, _, unit| departing_dot(world, unit))
        {
            dot.apply(Movement::Hide);
        }
    }
    fn release_camera(&mut self) {
        let mut slots = 0..2;
        while let Some(pending) = UnitStep::for_owner(self.owner, self.unit, |step| step.release_camera(&mut slots)) {
            finish_release(self.owner, pending.unit, pending.release);
            pending.session.camera.finish_release(pending.slot, pending.id);
        }
    }
    fn taken(&mut self, keep: bool) {
        crate::units::player_kind::unit_taken(self.owner, self.unit, keep);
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
