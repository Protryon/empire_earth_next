//! Simple and complex units forward member calls directly to the Rust implementation.
//! The unit's object kind selects the implementation of virtual calls. This module also
//! manages arena holder counts and writes unit values to the out-of-sync dump.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::cu_body::CuHost;
use crate::units::cu_records::RecordQuery;
use crate::units::cu_small::game::release_checked;

use crate::units::eu_body::*;
use crate::units::eu_more::{self, game::Game as Simple};
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use crate::units::rec;
use crate::units::step::UnitStep;

/// `UReferenceCounter::Reference()` on a unit (increments arena holder count).
pub(crate) fn add_unit_ref_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    unit_reference_in(owner, unit, sim_world);
}

/// Retain the unit and return the same arena generation the holder protects.
pub fn unit_reference_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<crate::ids::UnitId> {
    owner.update_in(sim_world, |world| UnitStep::for_tick(world, unit).retain())
}

/// Decrement the arena holder count. The final release dispatches to the unit's class.
pub fn release_unit_ref_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let _ = release_and_read_in(owner, unit, |_, _| (), sim_world);
}

impl dyn crate::world::game_hooks::GameWorld + '_ {
    /// A retained effect must release the same generation even if the arena
    /// recycled its backing allocation during a map change.
    pub fn retain_effect_unit(
        &self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::UnitId> {
        unit_reference_in(self, unit, sim_world)
    }

    pub fn release_effect_unit(
        &self,
        unit: Option<UnitHandle>,
        generation: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) {
        if let Some(key) = generation {
            self.release_generation(unit, key, sim_world);
        }
    }

    pub(crate) fn release_generation(
        &self,
        unit: Option<UnitHandle>,
        key: crate::ids::UnitId,
        sim_world: &mut crate::World,
    ) {
        release_checked(self, unit, Some(key), |_, _| (), sim_world);
    }

    /// Hold the generation found in the saved player's bucket before releasing the world.
    pub fn restore_effect_unit(
        &self,
        id: u32,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Option<crate::ids::UnitId>) {
        {
            let world = &mut *sim_world;
            let mut step = UnitStep::resolve(world, super::step::StepUnit::Saved(id));
            (step.handle, step.retain())
        }
    }
}

/// Copy fields from a surviving unit while releasing the creator's holder.
/// The projection only reads the supplied records. A last dereference can
/// reenter unit teardown, so dispatch that after releasing the world.
pub(crate) fn release_and_read_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    inspect: impl FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    release_checked(owner, unit, None, inspect, sim_world)
}

pub(super) fn finish_release<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    release: super::cu_records::Release<R>,
    sim_world: &mut crate::World,
) -> Option<R> {
    use super::cu_records::Release;
    match release {
        Release::Retained(snapshot) => return Some(snapshot),
        Release::Complex(pending) => super::cu_small::game::release_complex(owner, pending, sim_world),
        Release::Simple => super::cu_small::game::release_simple(owner, unit, sim_world),
    }
    None
}

pub(crate) fn class_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<UnitClassHandle> {
    rec::with_unit_class_in(owner, unit, |_, class| class.as_handle(), sim_world)
}

use super::sight_host::{complex_sight as sight, PreparedSight};

pub(crate) fn is_foundation_in(w: &crate::World, unit: Option<UnitHandle>) -> bool {
    rec::unit_in(w, unit).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation)
}

/// `mPlayer` (an `EEPlayer*`)
pub(crate) fn owner_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<PlayerHandle> {
    super::cu_view::LocalOwnership.live_in(owner, unit, sim_world).owner
}

impl crate::units::cu_body::UnitServices for crate::units::cu_body::game::Game<'_> {
    fn player_update_selection(&mut self, _part: Option<UnitHandle>, player: i64, sim_world: &mut crate::World) {
        let Some(player) = crate::ids::PlayerHandle::from_u64(player as u64) else { return };
        crate::units::selection::update_selection(
            &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
            player,
            None,
            true,
            sim_world,
        );
    }
    fn player_clear_selected_viewed(&mut self, _part: Option<UnitHandle>, player: i64, sim_world: &mut crate::World) {
        if let Some(player) = crate::ids::PlayerHandle::from_u64(player as u64) {
            crate::units::player_body::set_selected_viewed_unit(
                &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
                player,
                None,
                sim_world,
            );
        }
    }
    fn kill_part(&mut self, part: Option<UnitHandle>, killed: bool, sim_world: &mut crate::World) {
        OwnedLiveUnit { owner: self.world_owner(), unit: part }.dispatch_death(killed, sim_world);
    }
    fn kill_unit(&mut self, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        OwnedLiveUnit { owner: self.world_owner(), unit: other }.dispatch_death(false, sim_world);
    }
    fn unit_kill(&mut self, unit: Option<UnitHandle>, flags: i64, sim_world: &mut crate::World) {
        crate::units::eu_body::game::kill_in(
            self.world_owner(),
            UnitHandle::opt_u64(unit),
            flags & 1 != 0,
            flags & 2 != 0,
            flags & 4 != 0,
            sim_world,
        );
    }
    fn unit_remove(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if let Some(unit) = unit {
            eu_more::remove(&mut Simple::for_owner(self.world_owner()), unit, true, sim_world);
        }
    }
    fn random_point_ahead(
        &mut self,
        unit: Option<UnitHandle>,
        point: &mut [f32; 4],
        sim_world: &mut crate::World,
    ) -> bool {
        let mut out = [0.0f32; 2];
        let r = crate::units::landing::random_point_ahead_in(
            self.world_owner(),
            UnitHandle::opt_u64(unit),
            &mut out,
            sim_world,
        );
        point[0] = out[0];
        point[1] = out[1];
        r
    }
    fn in_reach_of(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        crate::units::u12a_small::is_in_reach(
            Default::default(),
            self,
            UnitHandle::opt_u64(other),
            UnitHandle::opt_u64(unit),
            sim_world,
        )
    }
    fn reference_other(&mut self, _unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        add_unit_ref_in(self.world_owner(), other, sim_world);
    }
    fn action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::uck_kinds::game::current_action(self.world_owner(), UnitHandle::opt_u64(unit), false, sim_world);
    }
    fn unit_action_changed(
        &mut self,
        _unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::uck_kinds::game::current_action(self.world_owner(), UnitHandle::opt_u64(other), false, sim_world);
    }
    fn unit_taken(&mut self, unit: Option<UnitHandle>, suppress: bool, sim_world: &mut crate::World) {
        OwnedLiveUnit { owner: self.world_owner(), unit }.taken(suppress, sim_world);
    }
    fn update_free_unit_power(
        &mut self,
        _unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        if let Some(player) = player {
            super::player_units::update_free_unit_power(self.world_owner(), player, sim_world);
        }
    }
    fn deselect(&mut self, unit: Option<UnitHandle>, part: Option<UnitHandle>, sim_world: &mut crate::World) {
        let Some(player) = owner_in(self.world_owner(), unit, sim_world) else { return };
        crate::units::selection::deselect_unit(
            &mut crate::units::group_host::GameGroups::for_owner(self.world_owner()),
            player,
            part,
            sim_world,
        );
    }
    fn is_land_building(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        rec::with_unit_and_class_in(
            self.world_owner(),
            unit,
            |_, _, class| {
                class.is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize))
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    fn sight_on_here(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        sight(self.world_owner(), UnitHandle::opt_u64(unit), None, true, sim_world);
    }
    fn dereference(&mut self, _unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        release_unit_ref_in(self.world_owner(), other, sim_world);
    }
    fn floor_coordinate(&mut self, _unit: Option<UnitHandle>, value: f32, _sim_world: &mut crate::World) -> i32 {
        ee_base::math::um::floor(value)
    }
    fn float_to_long(&mut self, _unit: Option<UnitHandle>, value: f32, _sim_world: &mut crate::World) -> i32 {
        ee_base::math::um::lrintf(value)
    }
}

/// Unit handle bound to an explicit [`GameWorld`](crate::world::game_hooks::GameWorld) across callbacks.
pub(super) struct OwnedLiveUnit<'a> {
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(super) unit: Option<UnitHandle>,
}

impl Relocation for OwnedLiveUnit<'_> {
    fn release_off_map(&mut self, release: super::cu_records::FinalRelease, sim_world: &mut crate::World) {
        release.finish(self.owner, sim_world);
    }
    fn refresh_visibility(
        &mut self,
        MoveVisibility { draw, sight_origin }: MoveVisibility,
        (x, y): (i64, i64),
        sim_world: &mut crate::World,
    ) {
        use crate::app::minimap::live::{move_unit, Movement};
        let unit = self.unit;
        if draw {
            if let Some(unit) = unit {
                move_unit(self.owner, unit, Movement::MoveTo([x as i32, y as i32]), sim_world);
            }
        }
        if let Some(from) = sight_origin {
            super::cu_world::SightChange::Move { from, to: (x, y) }.run(
                self.owner,
                UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    fn leave(&mut self, origin: &MoveOrigin, to: (i64, i64), sim_world: &mut crate::World) -> bool {
        use crate::units::uck_dispatch::game;
        let unit = self.unit;
        let Some((same_region, class)) = rec::with_unit_and_class_in(
            self.owner,
            unit,
            |w, u, c| {
                let map = w.map()?;
                map.tile_at_pos(u.rts.mTile?)?;
                let class = c.map(|c| c.as_handle());
                if c.is_some_and(|c| c.fields.mTileSize > 1) {
                    return Some((false, class));
                }
                let size = map
                    .unit_regions_ref()
                    .filter(|_| map.unit_regions_id() == origin.regions)
                    .map_or(0, |r| r.size() as i32);
                Some((
                    within_region(origin.coords, to, size)
                        && crate::units::eu_body::movement_map_ready(w)
                        && map.tile(i64::from(to.0 as u32), i64::from(to.1 as u32)).is_some(),
                    class,
                ))
            },
            sim_world,
        )
        .flatten() else {
            return false;
        };
        if !same_region {
            game::region_membership(
                self.owner,
                class,
                UnitHandle::opt_u64(unit),
                crate::cp::influence::InfluenceChange::Leave,
                sim_world,
            );
        }
        game::remove_from_tiles(self.owner, UnitHandle::opt_u64(unit), sim_world);
        same_region
    }
    fn enter_region(&mut self, class: Option<UnitClassHandle>, to: (i64, i64), sim_world: &mut crate::World) {
        crate::units::uck_dispatch::game::region_membership(
            self.owner,
            class,
            UnitHandle::opt_u64(self.unit),
            crate::cp::influence::InfluenceChange::Enter(to.0 as i32, to.1 as i32),
            sim_world,
        );
    }
}

fn departing_dot(world: &crate::World, record: &crate::world::Unit) -> Option<crate::app::minimap::live::UnitDot> {
    if super::uu_reads::cloaked_from_viewer(world, record) {
        return None;
    }
    crate::app::minimap::live::UnitDot::read(world, record)
}

impl OwnedLiveUnit<'_> {
    pub(super) fn dispatch_death(&mut self, killed: bool, sim_world: &mut crate::World) {
        if self.depart(Departure::Dying { killed }, sim_world) {
            self.taken(false, sim_world);
        }
    }
}

impl UnitLife for OwnedLiveUnit<'_> {
    fn depart(&mut self, cause: Departure, sim_world: &mut crate::World) -> bool {
        use crate::app::minimap::live::{Movement, UnitDot};
        let killed = matches!(cause, Departure::Dying { killed: true } | Departure::Death { killed: true });
        use crate::units::dm_body;
        let unit = self.unit;
        use super::player_lists::{move_off_map, OffMapOp};
        // Sight updates can change the image list. Keep the original tile,
        // but resolve the dying unit and its owner again after the update.
        let reveal = |world: &crate::World, tile| {
            let u = rec::unit_in(world, unit)?;
            if u.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT || !u.complex.mIsFoundation {
                return None;
            }
            let owner = crate::world::UnitView::from_world_handle(world, unit)?.player_in(world);
            let id = owner.as_ref().map_or(0, |p| i64::from(p.id() as i32));
            dm_body::get_doppelganger(world, tile, UnitHandle::opt_u64(unit), id)?;
            let origin = (i64::from(u.rts.mTileX), i64::from(u.rts.mTileY));
            dm_body::ShownTile::prepare(world, tile, owner.map_or(0, |p| p.handle()), origin)
        };

        // The next edit must observe any changes made by image, effect or sound delivery.
        enum Stage {
            Begin,
            Reveal(u64),
            Mark,
            Sound,
            Finish,
            Minimap(bool),
            Camera(bool),
        }
        enum Pause {
            Complex,
            Remove(u64, Option<super::cu_records::FinalRelease>),
            Hide(u64, PreparedSight, [u32; 2]),
            Image(dm_body::ShownTile),
            Media(Stage),
            Restore(bool, PreparedSight, [u32; 2]),
            Exhausted(Option<UnitDot>),
            HideDot(bool, UnitDot),
            Release(bool, CameraRelease),
            Done(bool),
        }
        let mut stage = Stage::Begin;
        let mut slots = 0..2;
        loop {
            let pause = self.owner.update_in(sim_world, |world| {
                let mut step = UnitStep::for_tick(world, unit);
                let camera =
                    |step: UnitStep<'_>, complex, slots: &mut std::ops::Range<u32>| match step.release_camera(slots) {
                        Some(last) => Pause::Release(complex, last),
                        None => Pause::Done(complex),
                    };
                let leave = |step: UnitStep<'_>, complex, slots: &mut std::ops::Range<u32>| {
                    if let Some(dot) =
                        rec::unit_in(step.world, unit).and_then(|record| departing_dot(step.world, record))
                    {
                        Pause::HideDot(complex, dot)
                    } else {
                        camera(step, complex, slots)
                    }
                };
                let phase = match stage {
                    Stage::Camera(complex) => return Some(camera(step, complex, &mut slots)),
                    Stage::Minimap(complex) => return Some(leave(step, complex, &mut slots)),
                    Stage::Begin => match cause.begin(&mut step)? {
                        DepartureStart::Complex => return Some(Pause::Complex),
                        DepartureStart::Exhausted => {
                            let record = rec::unit_in(step.world, unit)?;
                            return Some(Pause::Exhausted(departing_dot(step.world, record)));
                        }
                        DepartureStart::OffMap { tile, player } => {
                            let release = player
                                .zip(unit)
                                .and_then(|(player, unit)| move_off_map(step.world, player, OffMapOp::Remove { unit }));
                            return Some(Pause::Remove(tile, release));
                        }
                        DepartureStart::Sight { tile, at } => {
                            return Some(Pause::Hide(
                                tile,
                                PreparedSight::read(step.world, UnitHandle::opt_u64(unit)),
                                at,
                            ));
                        }
                        DepartureStart::Marked(phase) => phase,
                    },
                    Stage::Reveal(tile) => {
                        if let Some(image) = reveal(step.world, tile) {
                            return Some(Pause::Image(image));
                        }
                        step.mark_dead(killed)
                    }
                    Stage::Mark => step.mark_dead(killed),
                    Stage::Sound => step.death_sound(),
                    Stage::Finish => DeathPhase::Ready { complex: false, sight: step.finish_death() },
                };
                Some(match phase {
                    DeathPhase::Effect(effect) => {
                        step.world.emit_effect(crate::units::host_fwd::unit_request(
                            UnitHandle::opt_u64(unit),
                            effect,
                            false,
                        ));
                        Pause::Media(Stage::Sound)
                    }
                    DeathPhase::Sound { link, class } => {
                        let world = step.world;
                        let params = super::uck_dispatch::SoundClass(
                            crate::units::unit_queries::DispatchClass::Given(class),
                            link,
                        )
                        .resolve(world, unit);
                        super::audio::Cue::new(world, link).queue(world, super::audio::Playback::Spatial(params));
                        Pause::Media(Stage::Finish)
                    }
                    DeathPhase::Ready { complex, sight: Some((x, y)) } => {
                        Pause::Restore(complex, PreparedSight::read(step.world, UnitHandle::opt_u64(unit)), [x, y])
                    }
                    DeathPhase::Ready { complex, sight: None } => leave(step, complex, &mut slots),
                })
            });
            let Some(pause) = pause else { return false };
            stage = match pause {
                Pause::Complex => {
                    // Complex teardown calls the base death path after releasing
                    // links and goals. It also owns the UnitTaken notification.
                    super::cu_body::kill(
                        &mut super::cu_body::game::Game::for_owner(self.owner),
                        unit,
                        killed,
                        false,
                        false,
                        sim_world,
                    );
                    return false;
                }
                Pause::Remove(tile, release) => {
                    if let Some(release) = release {
                        release.finish(self.owner, sim_world);
                    }
                    // Off-map removal can run a destructor before sight changes.
                    sight(self.owner, UnitHandle::opt_u64(unit), None, false, sim_world);
                    Stage::Reveal(tile)
                }
                Pause::Hide(tile, prepared, at) => {
                    prepared.run(self.owner, at, false, sim_world);
                    Stage::Reveal(tile)
                }
                Pause::Image(shown) => {
                    shown.apply(&mut dm_body::game::Game::for_owner(self.owner), sim_world);
                    Stage::Mark
                }
                Pause::Media(next) => next,
                Pause::Restore(complex, prepared, at) => {
                    prepared.run(self.owner, at, true, sim_world);
                    Stage::Minimap(complex)
                }
                Pause::Exhausted(dot) => {
                    if let Some(dot) = dot {
                        dot.apply(Movement::Hide, sim_world);
                    }
                    return true;
                }
                Pause::HideDot(complex, dot) => {
                    dot.apply(Movement::Hide, sim_world);
                    Stage::Camera(complex)
                }
                Pause::Release(complex, pending) => {
                    finish_release(self.owner, UnitHandle::from_u64(pending.unit), pending.release, sim_world);
                    pending.camera.finish_release(pending.slot, pending.id);
                    if slots.is_empty() {
                        return !complex;
                    }
                    Stage::Camera(complex)
                }
                Pause::Done(complex) => return !complex,
            };
        }
    }
    fn taken(&mut self, keep: bool, sim_world: &mut crate::World) {
        if let Some(unit) = self.unit {
            crate::units::player_kind::unit_taken(self.owner, unit, keep, sim_world);
        }
    }
    fn remove(&mut self, sim_world: &mut crate::World) {
        if let Some(unit) = self.unit {
            let player = crate::units::player_units::Roster::OwnerOf(Some(unit));
            crate::units::player_units::kill_unit(self.owner, player, unit, false, sim_world);
        }
    }
}
