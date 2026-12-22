//! More of `EEComplexUnit`'s bodies over its C++ members (the units' lane, round 6; were EEComplexUnit.cpp):
//! `TakeOffMap`, `UpdateWaterState`, `LoadMedia`, `SetDisabled`, `UpdateCamouflage`, `SetGatheredResource`,
//! `PlayEffect`, `ReleaseFireEffect`, `Halt`, `FleeAfterCalamity`, `LinkPart`, `ClearGoalQueue`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use super::cu_transition::{Pause, UnitTransition};
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::cu_body::*;
use crate::units::cu_world::AttachedEffect;
use std::ops::ControlFlow::{self, Break, Continue};

use crate::units::cu_records::{Change, ClassField, Field, Link, LinkedUnit, Query};

const ACTION_IDLE: i64 = 5000;
const ACTION_CIRCLE: i64 = 1008;
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
pub(super) const ACTION_WAIT_FOR_OPEN_POSITION: u32 = 4026;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const TERRAIN_DEEP_WATER: i32 = 1;
const TERRAIN_SHALLOW_WATER: i32 = 10;
const TERRAIN_SPACE: i32 = 12;

pub(super) fn water_or_space(terrain: i32) -> bool {
    matches!(terrain, TERRAIN_DEEP_WATER | TERRAIN_SHALLOW_WATER | TERRAIN_SPACE)
}

/// `kMovementSeaOrSpace`
const MOVEMENT_SEA_OR_SPACE: i64 = 4 | 8;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_GATE: i64 = 0x19;
const UNIT_TYPE_MARKET_CP: i64 = ee_data::known::unit::B_MARKET_CP as i64;

/// A refresh can change the selected view or the rest of the roster. Keep
/// only the player's handle and the next slot across that callback.
#[derive(Clone, Copy)]
struct ViewerScan {
    part: Option<UnitHandle>,
    index: i64,
    recheck: Option<i64>,
}

enum ViewChange {
    Refresh(i64),
    Clear(i64),
}

impl ViewerScan {
    fn next<R>(
        mut self,
        mut records: R,
        mut player_at: impl FnMut(&mut R, i64) -> Option<i64>,
        mut viewed: impl FnMut(&mut R, i64) -> bool,
        mut selected: impl FnMut(&mut R, i64) -> bool,
    ) -> Option<(Self, ViewChange)> {
        if let Some(player) = self.recheck.take() {
            if selected(&mut records, player) {
                return Some((self, ViewChange::Clear(player)));
            }
        }
        while let Some(player) = player_at(&mut records, self.index) {
            self.index += 1;
            if viewed(&mut records, player) {
                self.recheck = Some(player);
                return Some((self, ViewChange::Refresh(player)));
            }
            if selected(&mut records, player) {
                return Some((self, ViewChange::Clear(player)));
            }
        }
        None
    }
}

impl super::cu_records::RecordQuery for ViewerScan {
    type Value = Option<(Self, ViewChange)>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        use super::player::{with_player_in, PlayerLookup};
        let count = Query::NumPlayers.get(world, unit);
        self.next(
            world,
            |w, index| (index < count).then(|| Query::PlayerAt(index as u16).get(w, unit)),
            |w, player| {
                with_player_in(w, PlayerLookup::SlotOf(PlayerHandle::from_u64(player as u64)), |p| {
                    p.objects.mViewedUnit.raw() as u64 == UnitHandle::opt_u64(self.part)
                })
                .unwrap_or(false)
            },
            |w, player| {
                with_player_in(w, PlayerLookup::SlotOf(PlayerHandle::from_u64(player as u64)), |p| {
                    p.objects.mSelectedViewedUnit.raw() as u64 == UnitHandle::opt_u64(self.part)
                })
                .unwrap_or(false)
            },
        )
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        use super::cu_records::Trace;
        self.next(
            read,
            |r, index| {
                (index < Query::NumPlayers.recorded(peer, &mut *r))
                    .then(|| Query::PlayerAt(index as u16).recorded(peer, r))
            },
            |r, player| r(Trace::PlayerViews, UnitHandle::opt_u64(self.part), player) != 0,
            |r, player| r(Trace::PlayerSelectedViews, UnitHandle::opt_u64(self.part), player) != 0,
        )
    }
}

/// Capacity, retention and this initial map edit have no intervening callbacks.
pub(super) fn prepare_departure(mut step: super::step::UnitStep<'_>) {
    super::uc_body::UnitEdit::KeepMapPosition.apply_in(step.world, step.handle);
    step.drop_path();
    step.change(Change::Field(Field::ClearCollision));
}

#[cfg(test)]
fn dismiss_viewers(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    part: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.deselect(unit, part, sim_world);
    let mut scan = ViewerScan { part, index: 1, recheck: None };
    while let Some((next, change)) = h.read_record(unit, scan, sim_world) {
        match change {
            ViewChange::Refresh(player) => h.player_update_selection(part, player, sim_world),
            ViewChange::Clear(player) => h.player_clear_selected_viewed(part, player, sim_world),
        }
        scan = next;
    }
}

#[derive(Clone, Copy)]
enum CleanupEnd {
    Single,
    Killed,
    Detached,
    Spell(i32),
    Cargo { carrier: Option<UnitHandle>, method: super::cu_cargo::Stow },
}

impl CleanupEnd {
    fn finish(self, mut step: super::step::UnitStep<'_>) -> Option<crate::world::ui_posts::IconRefresh> {
        let unit = step.handle;
        match self {
            Self::Killed => {
                step.change(Change::Field(Field::ClearGoal));
                step.change(Change::Field(Field::ClearActiveGoal));
            }
            Self::Single | Self::Detached => {}
            Self::Spell(reason) => {
                super::player_lists::set_reason_in(step.world, UnitHandle::opt_u64(unit), reason);
            }
            Self::Cargo { carrier, method } => {
                method.apply(step.world, carrier, unit);
                if matches!(method, super::cu_cargo::Stow::Load { .. }) {
                    return super::player_units::selected_panel_in(
                        step.world,
                        UnitHandle::opt_u64(carrier),
                        UnitHandle::opt_u64(unit),
                    );
                }
            }
        }
        None
    }
}

/// After moving a part we must re-read its link. After requesting effect
/// destruction we clear the slot only when the observer has returned.
enum Cleanup {
    Areas(super::cu_world::UnitEffects),
    Begin,
    Move(Option<UnitHandle>),
    Deactivate(Option<UnitHandle>),
    Idle,
    Stop,
    #[cfg(not(test))]
    Tools,
    ClassEffect,
    ReleaseCloak,
    ClearCloak(crate::ids::UnitId),
    Release(AttachedEffect),
    Clear(AttachedEffect),
    Finish,
}

enum CleanupCall {
    Area(super::cu_world::EffectWork),
    #[cfg(not(test))]
    NoTools,
    Deselect(Option<UnitHandle>),
    #[cfg(not(test))]
    Viewer(Option<UnitHandle>, ViewChange),
    Move(Option<UnitHandle>, f32),
    Idle,
    Commit,
    Done(Option<crate::world::ui_posts::IconRefresh>),
}

impl Cleanup {
    fn advance(&mut self, mut step: super::step::UnitStep<'_>, destination: CleanupEnd) -> CleanupCall {
        use super::cu_records::RecordQuery;
        let unit = step.handle;
        loop {
            match *self {
                Self::Areas(ref mut effects) => {
                    if let Some(work) = effects.advance(step.world) {
                        return CleanupCall::Area(work);
                    }
                    // A dying unit releases attached graphics as soon as the
                    // last area list is clear. No callback separates the two.
                    *self = if matches!(destination, CleanupEnd::Killed) {
                        Self::Release(AttachedEffect::Conversion)
                    } else {
                        Self::Finish
                    };
                }
                Self::Begin => {
                    prepare_departure(super::step::UnitStep::for_tick(step.world, unit));
                    if unit.is_some() {
                        *self = Self::Move(unit);
                        return CleanupCall::Deselect(unit);
                    }
                    *self = Self::Idle;
                }
                Self::Move(part) => {
                    super::uc_body::UnitEdit::KeepMapPosition.apply_in(step.world, part);
                    let z = super::rec::unit_in(step.world, part).map_or(0., |u| u.complex.mLastMapPosition.z);
                    *self = Self::Deactivate(part);
                    return CleanupCall::Move(part, z);
                }
                Self::Deactivate(part) => {
                    crate::app::active_ffi::queue_unit_in(step.world, UnitHandle::opt_u64(part), false);
                    let next = LinkedUnit::NextPart.get(step.world, part);
                    if next.is_some() {
                        *self = Self::Move(next);
                        return CleanupCall::Deselect(next);
                    }
                    *self = Self::Idle;
                }
                Self::Idle => {
                    *self = Self::Stop;
                    if Query::IdleOffMap.get(step.world, unit) != 0 {
                        return CleanupCall::Idle;
                    }
                }
                Self::Stop => {
                    step.change(Change::Stop);
                    *self = Self::Release(AttachedEffect::Conversion);
                }
                #[cfg(not(test))]
                Self::Tools => {
                    if !super::host_fwd::high_tech_tools(step.world, UnitHandle::opt_u64(unit)) {
                        return CleanupCall::NoTools;
                    }
                    *self = Self::ClassEffect;
                }
                Self::ClassEffect => {
                    *self = Self::Finish;
                    match ReleaseForClass.resolve(step.world, unit) {
                        FireRelease::Fire => *self = Self::Release(AttachedEffect::Fire),
                        FireRelease::Cloak => *self = Self::ReleaseCloak,
                        FireRelease::None => {}
                    }
                }
                Self::ReleaseCloak => {
                    *self = Self::Finish;
                    if let Some((key, handle)) = step.key.and_then(|key| {
                        let handle = step.world.units().get(key)?.complex.mCloaked;
                        (handle as i32 > 0).then_some((key, handle))
                    }) {
                        step.world.destroy_effect(crate::world::effects::EffectHandle(handle));
                        *self = Self::ClearCloak(key);
                        return CleanupCall::Commit;
                    }
                }
                Self::ClearCloak(key) => {
                    // The callback can replace the unit at the same address.
                    if let Some(handle) = step.world.units().handle_of(key) {
                        super::uc_body::UnitEdit::Cloaked(0).apply_in(step.world, handle);
                    }
                    *self = Self::Finish;
                }
                Self::Release(effect) => {
                    *self = Self::Clear(effect);
                    if effect.enqueue_release(step.world, unit) {
                        return CleanupCall::Commit;
                    }
                    if matches!(destination, CleanupEnd::Single) || matches!(effect, AttachedEffect::Fire) {
                        *self = Self::Finish;
                    }
                }
                Self::Clear(effect) => {
                    step.change(Change::Field(effect.clear_field()));
                    *self = match (destination, effect) {
                        (CleanupEnd::Single, _) | (_, AttachedEffect::Fire) => Self::Finish,
                        (_, AttachedEffect::Conversion) => Self::Release(AttachedEffect::Heal),
                        (_, AttachedEffect::Heal) => {
                            step.change(Change::Field(Field::Tinted(false)));
                            Self::ClassEffect
                        }
                    };
                }
                Self::Finish => return CleanupCall::Done(destination.finish(step)),
            }
        }
    }

    #[cfg(not(test))]
    // Only the tools transition is conditional on the player's epoch.
    fn run(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        destination: CleanupEnd,
        sim_world: &mut crate::World,
    ) -> bool {
        CleanupOperation { state: self, unit, destination, viewers: None }.run(h.world_owner(), sim_world)
    }
}

#[cfg(not(test))]
struct CleanupOperation {
    state: Cleanup,
    unit: Option<UnitHandle>,
    destination: CleanupEnd,
    viewers: Option<ViewerScan>,
}

#[cfg(not(test))]
impl UnitTransition for CleanupOperation {
    type Output = bool;
    type Call = CleanupCall;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::cu_records::RecordQuery;
        // The final viewer check and the move have no intervening callback.
        if let Some(scan) = self.viewers.take() {
            if let Some((next, change)) = scan.resolve(world, self.unit) {
                self.viewers = Some(next);
                return Continue(Pause::Call(CleanupCall::Viewer(scan.part, change)));
            }
        }
        match self.state.advance(super::step::UnitStep::for_tick(world, self.unit), self.destination) {
            CleanupCall::Done(None) => Break(true),
            CleanupCall::NoTools => Break(false),
            call => Continue(Pause::Call(call)),
        }
    }

    fn deliver(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        call: Self::Call,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        let unit = self.unit;
        let h = &mut super::cu_body::game::Game::for_owner(owner);
        match call {
            CleanupCall::Area(work) => {
                work.deliver(owner, sim_world);
                if matches!(&self.state, Cleanup::Areas(effects) if effects.final_placement()) {
                    return Some(true);
                }
            }
            CleanupCall::NoTools => return Some(false),
            CleanupCall::Deselect(part) => {
                h.deselect(unit, part, sim_world);
                self.viewers = Some(ViewerScan { part, index: 1, recheck: None });
            }
            CleanupCall::Viewer(part, ViewChange::Refresh(player)) => {
                h.player_update_selection(part, player, sim_world)
            }
            CleanupCall::Viewer(part, ViewChange::Clear(player)) => {
                h.player_clear_selected_viewed(part, player, sim_world)
            }
            CleanupCall::Move(part, z) => super::u12a_small::game::cu_set_location(
                owner,
                UnitHandle::opt_u64(part),
                -10000.,
                -10000.,
                z,
                true,
                sim_world,
            ),
            CleanupCall::Idle => {
                h.start_action(unit, ACTION_IDLE, sim_world);
                h.action_changed(unit, sim_world);
            }
            CleanupCall::Commit => {}
            CleanupCall::Done(panel) => {
                if let Some(panel) = panel {
                    panel.deliver(sim_world);
                }
                return Some(true);
            }
        }
        None
    }
}

#[cfg(not(test))]
impl super::cu_world::UnitEffects {
    pub(super) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let unit = self.unit;
        Cleanup::Areas(self).run(
            &mut super::cu_body::game::Game::for_owner(owner),
            unit,
            CleanupEnd::Single,
            sim_world,
        );
    }
}

#[cfg(not(test))]
impl AttachedEffect {
    pub(super) fn release(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Cleanup::Release(self).run(h, unit, CleanupEnd::Single, sim_world);
    }
}

#[cfg(not(test))]
pub fn remove_cloak_effect(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    Cleanup::ReleaseCloak.run(&mut super::cu_body::game::Game::for_owner(owner), unit, CleanupEnd::Single, sim_world);
}

#[test]
fn death_reads_attached_graphics_after_the_last_area_release() {
    use crate::units::{
        cu_world::{EffectWork, UnitEffects},
        step::UnitStep,
    };
    use crate::world::{effects::EffectHandle, outputs::Output, Unit};
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let generated = world.area_effects.fixture_healing(1);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    cx.mAreaEffects.items.push(generated);
    cx.mConversionEffect.mValue = 11;
    let mut death = Cleanup::Areas(UnitEffects::death(UnitHandle::from_u64(unit)));
    let mut advance = |world: &mut crate::World| death.advance(UnitStep::for_tick(world, unit), CleanupEnd::Killed);
    let CleanupCall::Area(EffectWork::Release(links)) = advance(&mut world) else { panic!("expected area release") };
    assert_eq!(links.items, [generated]);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(cx.mAreaEffects.items, [generated]);
    cx.mConversionEffect.mValue = 22;
    assert!(matches!(advance(&mut world), CleanupCall::Commit));
    assert!(world.units().get(id).unwrap().complex.mAreaEffects.items.is_empty());
    assert!(matches!(world.take_outputs().unwrap().as_slice(), [Output::DestroyEffect(EffectHandle(22))]));
    assert_eq!(world.units().get(id).unwrap().complex.mConversionEffect.mValue, 22);
}

/// Kill leaves the unit in place. Destructors still see the old goals
/// until all three effect slots and the tint have been cleared.
#[cfg(not(test))]
pub(super) fn finish_kill_effects(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    Cleanup::Areas(super::cu_world::UnitEffects::death(unit)).run(h, unit, CleanupEnd::Killed, sim_world);
}

#[cfg(not(test))]
pub(super) fn board_passenger(
    h: &mut (impl CuHost + ?Sized),
    carrier: Option<UnitHandle>,
    unit: Option<UnitHandle>,
    method: super::cu_cargo::Stow,
    sim_world: &mut crate::World,
) {
    let (state, viewers) = if unit.is_none() {
        (Cleanup::Idle, None)
    } else {
        h.deselect(unit, unit, sim_world);
        (Cleanup::Move(unit), Some(ViewerScan { part: unit, index: 1, recheck: None }))
    };
    CleanupOperation { state, unit, destination: CleanupEnd::Cargo { carrier, method }, viewers }
        .run(h.world_owner(), sim_world);
}

#[cfg(not(test))]
pub(crate) fn suspend_for_spell(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    reason: i32,
    sim_world: &mut crate::World,
) {
    Cleanup::Begin.run(&mut super::cu_body::game::Game::for_owner(owner), unit, CleanupEnd::Spell(reason), sim_world);
}

/// `TakeOffMap()`: the unit and its parts deselected, moved away and
/// deactivated. Idle unless casting the 0x77c calamity, then release effects.
#[cfg(not(test))]
pub fn take_off_map<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    Cleanup::Begin.run(h, unit, CleanupEnd::Detached, sim_world);
}

#[cfg(test)]
pub fn take_off_map<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.edit_unit(unit, crate::units::uc_body::UnitEdit::KeepMapPosition, sim_world);
    h.drop_path(unit, sim_world);
    h.write_record(unit, Change::Field(Field::ClearCollision), sim_world);
    let mut part = unit;
    while part.is_some() {
        dismiss_viewers(h, unit, part, sim_world);
        h.edit_unit(part, crate::units::uc_body::UnitEdit::KeepMapPosition, sim_world);
        h.part_set_away(part, sim_world);
        h.record(
            crate::units::cu_records::Trace::DeactivateUnit,
            unit,
            UnitHandle::opt_u64(part),
            0,
            0,
            &mut [0.; 4],
            sim_world,
        );
        part = h.read_peer(unit, part, LinkedUnit::NextPart, sim_world);
    }
    if h.read_record(unit, Query::IdleOffMap, sim_world) != 0 {
        h.start_action(unit, ACTION_IDLE, sim_world);
        h.action_changed(unit, sim_world);
    }
    h.write_record(unit, Change::Stop, sim_world);
    h.release_conversion_effect(unit, sim_world);
    h.release_heal_effect(unit, sim_world);
    h.write_record(unit, Change::Field(Field::Tinted(false)), sim_world);
    h.release_fire_effect(unit, sim_world);
}

impl super::step::UnitStep<'_> {
    /// Tile transitions leave land units and dry tiles alone. Creation and
    /// action transitions reset the state from the current class instead.
    pub(super) fn update_water_state(&mut self, on_tile: bool) {
        let class = super::rec::unit_and_class_in(self.world, self.handle)
            .and_then(|(_, c)| c)
            .filter(|c| i64::from(c.fields.mDomains) & MOVEMENT_SEA_OR_SPACE != 0);
        let level = if on_tile {
            if class.is_none() {
                return;
            }
            let Some(tile) = super::rec::TileSource::Unit(UnitHandle::opt_u64(self.handle)).in_world(self.world) else {
                return;
            };
            if !water_or_space(tile.terrain_type()) {
                return;
            }
            tile.ai_value()
        } else {
            0
        };
        let state = match class.map(|c| c.fields.mWaterKind) {
            Some(1) if level >= 0 => 2,
            Some(2) if level > 0 => 2,
            Some(2) if level == 0 => 3,
            _ => 0,
        };
        self.change(Change::Field(Field::WaterState(state)));
    }
}

/// After loading unit media, populate buttons, the model and its moving parts.
pub(super) fn finish_media<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    foundation: bool,
    sim_world: &mut crate::World,
) {
    if !h.is_land_building(unit, sim_world) {
        h.load_buttons(unit, sim_world);
    }
    h.write_record(unit, Change::Field(Field::Foundation(foundation)), sim_world);
    #[cfg(not(test))]
    super::host_fwd::ModelSource::load_media(h.world_owner(), UnitHandle::opt_u64(unit), foundation, sim_world);
    #[cfg(test)]
    {
        if foundation {
            h.set_foundation_model(unit, sim_world);
            return;
        }
        let Some(model) = h.set_graphic_model(unit, sim_world) else { return };
        let parts = h.graphic_components(&model);
        h.update_life(unit, crate::units::cu_life::LifeUpdate::LoadParts(parts));
    }
}

impl super::step::UnitStep<'_> {
    pub(crate) fn disable(mut self, reason: i32) -> Option<(Option<UnitHandle>, i64)> {
        if Query::Disabled.get(self.world, self.handle) != 0 {
            return None;
        }
        let airport = Query::Class(ClassField::AirTrafficType).get(self.world, self.handle);
        self.change(Change::Field(Field::Disabled(true)));
        self.change(Change::Field(Field::DisabledReason(reason as u32)));
        Some((self.handle, airport))
    }

    /// Adding an airport only retains it and updates capacity. Unlike removal,
    /// it never dispatches aircraft actions, so the caller can keep its borrow.
    pub(crate) fn enable(mut self, reason: i32) {
        let unit = self.handle;
        if Query::Disabled.get(self.world, unit) == 0 {
            return;
        }
        self.change(Change::Field(Field::Disabled(false)));
        self.change(Change::Field(Field::DisabledReason(reason as u32)));
        if let Some((record, Some(class))) = super::rec::unit_and_class_in(self.world, unit) {
            if class.fields.is_air_base() {
                let traffic = i64::from(class.fields.mAirTrafficType);
                let control = super::atc::controller(self.world, record, traffic);
                if let Some((control, airport)) = control.zip(self.key) {
                    super::atc::add_airport_in(self.world, control, airport);
                }
            }
        }
        if Query::HasCloakTime.get(self.world, unit) == 0 {
            self.change(Change::Field(Field::Tinted(false)));
        }
    }
}

#[cfg(test)]
pub fn set_disabled<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    away: bool,
    reason: i64,
    sim_world: &mut crate::World,
) {
    if (h.read_record(unit, Query::Disabled, sim_world) != 0) == away {
        return;
    }
    let airport = h.read_record(unit, Query::Class(ClassField::AirTrafficType), sim_world);
    h.write_record(unit, Change::Field(Field::Disabled(away)), sim_world);
    h.write_record(unit, Change::Field(Field::DisabledReason(reason as u32)), sim_world);
    let reason = reason as i32;
    if airport != 0 && h.is_air_base(unit, sim_world) {
        if h.read_record(unit, Query::Disabled, sim_world) != 0 {
            h.atc_remove_airport(unit, airport, sim_world);
        } else {
            h.atc_add_airport(unit, airport, sim_world);
        }
    }
    if away {
        if reason == 0x1a || reason == 0x1c {
            h.write_records(unit, [Change::Field(Field::Tinted(true)), Change::Field(Field::TimeWarp)], sim_world);
        }
    } else if h.read_record(unit, Query::HasCloakTime, sim_world) == 0 {
        h.write_record(unit, Change::Field(Field::Tinted(false)), sim_world);
    }
}

#[cfg(not(test))]
pub(crate) fn finish_disabled<H: CuHost + ?Sized>(
    h: &mut H,
    (unit, airport): (Option<UnitHandle>, i64),
    reason: i32,
    sim_world: &mut crate::World,
) {
    if airport != 0 && h.is_air_base(unit, sim_world) {
        h.atc_remove_airport(unit, airport, sim_world);
    }
    if reason == 0x1a || reason == 0x1c {
        h.write_records(unit, [Change::Field(Field::Tinted(true)), Change::Field(Field::TimeWarp)], sim_world);
    }
}

/// A script transition resolves both action kinds after trigger callbacks
/// and before installing the new command. Reapplying the current command
/// after a copy cannot cross the idle boundary.
#[derive(Clone, Copy)]
pub(super) enum CamouflageCommand {
    Requested(u32),
    Script(u64),
    Current,
}

#[derive(PartialEq, Eq, Debug)]
pub(super) enum CamouflageClock {
    Keep,
    EnterIdle,
    LeaveIdle,
}

impl CamouflageCommand {
    fn transition(self, current: u32, kind: impl FnOnce(u64) -> u32) -> CamouflageClock {
        let next = match self {
            Self::Requested(id) => id,
            Self::Script(handle) => kind(handle),
            Self::Current => current,
        };
        match (current == ACTION_IDLE as u32, next == ACTION_IDLE as u32) {
            (false, true) => CamouflageClock::EnterIdle,
            (true, false) => CamouflageClock::LeaveIdle,
            _ => CamouflageClock::Keep,
        }
    }
}

impl crate::units::cu_records::RecordQuery for CamouflageCommand {
    type Value = (CamouflageClock, u32);
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let current = crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.command_type());
        let transition = self
            .transition(current, |action| crate::units::script::action_kind_in(&world.scripts, action).unwrap_or(0));
        use ee_data::world_constants::EEWorldConstant::kWorldCamouflageTiming;
        let timing = || world.data.entry(kWorldCamouflageTiming as u32);
        let duration = match transition {
            CamouflageClock::Keep => 0,
            CamouflageClock::EnterIdle => timing().mLongValue as u32,
            CamouflageClock::LeaveIdle => timing().mLongValue2,
        };
        (transition, duration)
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        assert!(peer.is_none());
        let transition = self
            .transition(read(Trace::CommandType, 0, 0) as u32, |action| read(Trace::ScriptAction, action, 0) as u32);
        let duration = match transition {
            CamouflageClock::Keep => 0,
            CamouflageClock::EnterIdle => read(Trace::CamouflageTiming, 0, 0) as u32,
            CamouflageClock::LeaveIdle => read(Trace::CamouflageTiming2, 0, 0) as u32,
        };
        (transition, duration)
    }
}

/// `UpdateCamouflage(action)`: the camouflage power's units (without vital buildings, no camouflage: uncloaked,
/// off an enemy's minimap) start or stop their camouflage clock as they go idle or move.
#[cfg(not(test))]
pub(super) fn update_camouflage<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    command: CamouflageCommand,
    sim_world: &mut crate::World,
) {
    CommandChange::Camouflage { unit, command }.run(h.world_owner(), sim_world);
}

impl super::step::UnitStep<'_> {
    fn camouflage_clock(&mut self, timer: u32, delay: u32) {
        self.change(Change::Field(Field::CamouflageTimer(timer)));
        self.change(Change::Field(Field::U32C(delay)));
    }
    pub(super) fn clear_camouflage(&mut self) {
        self.change(Change::Field(Field::ClearCloakable));
        self.change(Change::Field(Field::ClearCloaked));
        self.camouflage_clock(0, 0);
    }
    #[cfg(not(test))]
    pub(super) fn adjust_camouflage(
        &mut self,
        command: CamouflageCommand,
    ) -> Option<crate::app::minimap::live::UnitDot> {
        use super::cu_records::RecordQuery;
        let unit = self.handle;
        let set = CamouflageSet.resolve(self.world, unit);
        if set == 0 || Query::SetHasType(set).get(self.world, unit) == 0 {
            self.camouflage_clock(0, 0);
        } else if (Query::VitalBuildings.get(self.world, unit) as i32) < 1 {
            if Query::Cloakable.get(self.world, unit) != 0 && Query::Cloaked.get(self.world, unit) != 0 {
                if let Some(dot) = self
                    .world
                    .units()
                    .get_by_handle(unit)
                    .filter(|u| super::uu_reads::cloaked_from_viewer(self.world, u))
                    .and_then(|u| crate::app::minimap::live::UnitDot::read(self.world, u))
                {
                    return Some(dot);
                }
            }
            self.clear_camouflage();
        } else {
            let (transition, duration) = command.resolve(self.world, unit);
            match transition {
                CamouflageClock::Keep => {}
                CamouflageClock::EnterIdle => self.camouflage_clock(duration, 0),
                CamouflageClock::LeaveIdle => self.camouflage_clock(0, duration),
            }
        }
        None
    }
}

#[cfg(test)]
pub(super) fn update_camouflage<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    action: CamouflageCommand,
    sim_world: &mut crate::World,
) {
    let set = h.read_record(unit, CamouflageSet, sim_world);
    if set == 0 || h.read_record(unit, Query::SetHasType(set), sim_world) == 0 {
        h.write_records(unit, [Change::Field(Field::CamouflageTimer(0)), Change::Field(Field::U32C(0))], sim_world);
        return;
    }
    if (h.read_record(unit, Query::VitalBuildings, sim_world) as i32) < 1 {
        let cloaked = h.read_record(unit, Query::Cloakable, sim_world) != 0
            && h.read_record(unit, Query::Cloaked, sim_world) != 0;
        if cloaked && h.cloaked_enemy(unit, sim_world) {
            h.show_on_minimap(unit, sim_world);
        }
        h.write_records(
            unit,
            [
                Change::Field(Field::ClearCloakable),
                Change::Field(Field::ClearCloaked),
                Change::Field(Field::CamouflageTimer(0)),
                Change::Field(Field::U32C(0)),
            ],
            sim_world,
        );
        return;
    }
    let (transition, duration) = h.read_record(unit, action, sim_world);
    let (timer, delay) = match transition {
        CamouflageClock::Keep => return,
        CamouflageClock::LeaveIdle => (0, duration),
        CamouflageClock::EnterIdle => (duration, 0),
    };
    h.write_records(unit, [Change::Field(Field::CamouflageTimer(timer)), Change::Field(Field::U32C(delay))], sim_world);
}

impl super::step::UnitStep<'_> {
    /// Install the new link only after any actions and releases finish.
    /// The holder and user count both refer to this arena generation.
    pub(super) fn acquire_resource(&mut self, resource: Option<UnitHandle>) {
        let units = self.world.units_mut();
        let id = units.id_of_handle(resource);
        if let Some(worker) = self.key.and_then(|key| units.get_mut(key)) {
            worker.complex.mGatheredResource = id;
        }
        if let Some(id) = id {
            units.add_holder(id);
            units.set_gathering(UnitHandle::opt_u64(self.handle), true);
        }
    }

    /// Decrement the previous resource first. A missing or recycled link has
    /// nothing to release. Zero skips the search but still releases the link.
    pub(super) fn release_resource(&mut self) -> Option<Option<UnitHandle>> {
        let id = self.key?;
        let resource_id = self.world.units().get(id)?.complex.mGatheredResource?;
        let resource = self.world.units().get(resource_id)?.as_handle();
        self.world.units_mut().set_gathering(UnitHandle::opt_u64(self.handle), false);
        let valid = self.world.units().get(resource_id)?.rts.mIsValid;
        if valid {
            let worker = crate::world::view::UnitView::from_world_id(self.world, id)?;
            if worker.command_handle() != 0 && worker.command_type() != ACTION_WAIT_FOR_OPEN_POSITION {
                return Some(UnitHandle::from_u64(resource));
            }
        }
        Some(None)
    }
}

/// `SetGatheredResource(resource)`: the old resource released (a gatherer waiting for it sent there, unless this
/// one waits), the new one referenced and used.
pub fn set_gathered_resource<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    resource: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        if let Some(waiting) = h.release_gatherer(unit, sim_world) {
            wake_worker(h, unit, waiting, sim_world);
            let old = h.read_record(unit, LinkedUnit::Gathered, sim_world);
            h.dereference(unit, old, sim_world);
            h.write_record(unit, Change::Link(Link::GatheredResource, None), sim_world);
        }
        if resource.is_some() {
            h.start_gathering(unit, resource, sim_world);
        }
    }
    #[cfg(not(test))]
    replace_resource(h, super::step::StepUnit::Handle(unit), resource, sim_world);
}

struct WaitingSearch {
    old: Option<UnitHandle>,
    units: Vec<u64>,
    sample: f32,
}

enum ResourcePause {
    Wake(Option<UnitHandle>),
    Release(super::cu_records::FinalRelease),
}

impl super::step::UnitStep<'_> {
    /// Trace callbacks may have changed waiting goals. With no worker to wake,
    /// detach the current resource in this same edit.
    fn detach_after_search(
        &mut self,
        resource: Option<UnitHandle>,
        search: Option<WaitingSearch>,
    ) -> Option<ResourcePause> {
        if let Some(WaitingSearch { old, units, sample }) = search {
            let waiting = super::uu_body::waiting_gatherer(
                &mut super::uu_cases::View(self.world),
                UnitHandle::opt_u64(old),
                units,
                sample,
            );
            if waiting != 0 {
                return Some(ResourcePause::Wake(UnitHandle::from_u64(waiting)));
            }
        }
        self.detach_resource(resource).map(ResourcePause::Release)
    }

    /// Waking a worker can change the resource. Release the current link
    /// and keep it visible through the previous resource's destructor.
    pub(super) fn detach_resource(&mut self, resource: Option<UnitHandle>) -> Option<super::cu_records::FinalRelease> {
        let old = LinkedUnit::Gathered.get(self.world, self.handle);
        if let Some(last) = super::cu_records::FinalRelease::take(self.world, old) {
            return Some(last);
        }
        self.install_resource(resource);
        None
    }

    pub(super) fn install_resource(&mut self, resource: Option<UnitHandle>) {
        self.change(Change::Link(Link::GatheredResource, None));
        if resource.is_some() {
            self.acquire_resource(resource);
        }
    }
}

#[cfg(not(test))]
pub(super) fn replace_resource<H: CuHost + ?Sized>(
    h: &mut H,
    source: super::step::StepUnit,
    resource: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    replace_resource_if(h, source, resource, |_| Ok::<_, std::convert::Infallible>(()), sim_world).unwrap()
}

/// Decide whether to replace the current claim before releasing it. Admission
/// runs once, even when waking a worker or releasing a holder needs reentry.
#[cfg(not(test))]
pub(super) fn replace_resource_if<H: CuHost + ?Sized, E>(
    h: &mut H,
    source: super::step::StepUnit,
    resource: Option<UnitHandle>,
    admit: impl FnOnce(&mut super::step::UnitStep<'_>) -> Result<(), E>,
    sim_world: &mut crate::World,
) -> Result<Option<UnitHandle>, E> {
    edit_claim(h.world_owner(), source, Some(resource), admit, |step| step.handle, sim_world)
        .map(Option::unwrap_or_default)
}

/// Keep the gathered-resource release and the first cancellation in one
/// edit. Resource searches and last holders can still replace the actor.
#[cfg(not(test))]
pub(crate) fn cancel_goals(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: super::step::StepUnit,
    index: usize,
    enable: bool,
    sim_world: &mut crate::World,
) {
    if let Some((unit, pass, callback)) = edit_claim(
        owner,
        source,
        Some(None),
        |_| Ok::<_, std::convert::Infallible>(()),
        |step| super::goals::QueuePass::begin_cancel(step, index, enable),
        sim_world,
    )
    .unwrap()
    {
        pass.resume(owner, unit, callback, sim_world);
    }
}

/// A trigger only checks capacity. An arriving worker must first stop counting
/// against the resource's limit and finish any wake or destructor callbacks.
pub(super) fn gather_room(
    owner: &dyn crate::world::game_hooks::GameWorld,
    worker: Option<UnitHandle>,
    resource: Option<UnitHandle>,
    arrival: Option<super::gather::Arrival>,
    sim_world: &mut crate::World,
) -> bool {
    edit_claim(
        owner,
        worker.into(),
        arrival.map(|_| None),
        |_| Ok::<_, std::convert::Infallible>(()),
        |step| match arrival {
            Some(arrival) => arrival.approach(step.world, UnitHandle::opt_u64(worker), UnitHandle::opt_u64(resource)),
            None => super::step::UnitStep::for_tick(step.world, resource).has_gather_room(UnitHandle::opt_u64(worker)),
        },
        sim_world,
    )
    .unwrap()
    .unwrap_or_default()
}

/// None leaves the claim alone. Some(0) releases it. The completion runs
/// in the edit that publishes the new claim, unless the world was replaced.
fn edit_claim<R, E>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: super::step::StepUnit,
    replacement: Option<Option<UnitHandle>>,
    admit: impl FnOnce(&mut super::step::UnitStep<'_>) -> Result<(), E>,
    finish: impl Fn(super::step::UnitStep<'_>) -> R,
    sim_world: &mut crate::World,
) -> Result<Option<R>, E> {
    Claim { source: Some(source), replacement, stage: ClaimStage::Begin(admit), finish }.run(owner, sim_world)
}

struct Claim<F, G> {
    source: Option<super::step::StepUnit>,
    replacement: Option<Option<UnitHandle>>,
    stage: ClaimStage<F>,
    finish: G,
}

enum ClaimStage<F> {
    Begin(F),
    Detach(Option<WaitingSearch>),
    AfterRelease,
}
enum ClaimCall {
    #[cfg(not(test))]
    Search(super::uu_ffi::ResourceSearch, crate::world::game_hooks::PendingDraw),
    Wake(Option<UnitHandle>, Option<UnitHandle>),
}

impl<F, G, R, E> UnitTransition for Claim<F, G>
where
    F: FnOnce(&mut super::step::UnitStep<'_>) -> Result<(), E>,
    G: Fn(super::step::UnitStep<'_>) -> R,
{
    type Output = Result<Option<R>, E>;
    type Call = ClaimCall;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::step::{StepUnit, UnitStep};
        let mut step = UnitStep::resolve(world, self.source.take().unwrap());
        let unit = step.handle;
        self.source = Some(StepUnit::Handle(unit));
        let Some(resource) = self.replacement else { return Break(Ok(Some((self.finish)(step)))) };
        let search = match std::mem::replace(&mut self.stage, ClaimStage::Detach(None)) {
            ClaimStage::Begin(admit) => {
                if let Err(err) = admit(&mut step) {
                    return Break(Err(err));
                }
                #[cfg(test)]
                let unclaimed = step.release_resource().is_none();
                #[cfg(not(test))]
                let unclaimed = match super::uu_ffi::ResourceSearch::release(&mut step) {
                    None => true,
                    Some(Some(search)) => {
                        return Continue(Pause::Call(ClaimCall::Search(search, step.world.defer_gameplay_draw())))
                    }
                    Some(None) => false,
                };
                if unclaimed {
                    if resource.is_some() {
                        step.acquire_resource(resource);
                    }
                    return Break(Ok(Some((self.finish)(step))));
                }
                None
            }
            ClaimStage::Detach(search) => search,
            ClaimStage::AfterRelease => {
                step.install_resource(resource);
                return Break(Ok(Some((self.finish)(step))));
            }
        };
        match step.detach_after_search(resource, search) {
            Some(ResourcePause::Wake(waiting)) => Continue(Pause::Call(ClaimCall::Wake(unit, waiting))),
            Some(ResourcePause::Release(last)) => {
                self.stage = ClaimStage::AfterRelease;
                Continue(Pause::Release(last))
            }
            None => Break(Ok(Some((self.finish)(step)))),
        }
    }
    fn deliver(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        call: Self::Call,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        match call {
            #[cfg(not(test))]
            ClaimCall::Search(search, wait) => {
                // Finish both captures before the draw, even on an empty list.
                let (old, units) = search.record(sim_world);
                let Some(sample) = wait.finish(owner, sim_world) else { return Some(Ok(None)) };
                self.stage = ClaimStage::Detach(Some(WaitingSearch { old: UnitHandle::from_u64(old), units, sample }));
            }
            ClaimCall::Wake(unit, waiting) => {
                #[cfg(not(test))]
                wake_worker(&mut super::cu_body::game::Game::for_owner(owner), unit, waiting, sim_world);
                #[cfg(test)]
                let _ = (owner, unit, waiting);
            }
        }
        None
    }
}

fn wake_worker<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    waiting: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if waiting.is_some() {
        h.unit_start_action(waiting, ACTION_MOVE_TO_RESOURCE, sim_world);
        h.unit_action_changed(unit, waiting, sim_world);
    }
}

/// `PlayEffect(technology)`: the current research's media released (a hero's slot given back), the new research
/// set and its media loaded.
pub fn play_effect<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: i64,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::tech_cases::ResearchChange::Play(technology as i32).run(
        h.world_owner(),
        UnitHandle::opt_u64(unit),
        sim_world,
    );
    #[cfg(test)]
    {
        if h.read_record(unit, Query::Research, sim_world) != 100000 {
            let node = h.current_node(unit, sim_world);
            if node != 0 {
                crate::units::cu_cargo::release_queued_hero(h, unit, node, sim_world);
            }
            if h.read_record(unit, Query::WorldClearing, sim_world) == 0 {
                h.post_unload_technology(unit, sim_world);
            } else {
                h.unload_research_media(unit, sim_world);
            }
        }
        h.write_record(unit, Change::Field(Field::Research(technology as i32)), sim_world);
        if technology as i32 != 100000 {
            h.post_load_technology(unit, technology, sim_world);
        }
    }
}

/// Resolve the release target before any effect destructor can re-enter.
#[derive(Debug, PartialEq, Eq)]
enum FireRelease {
    Fire,
    Cloak,
    None,
}

impl FireRelease {
    fn for_class(mut read: impl FnMut(ClassField) -> i64) -> Self {
        let category = read(ClassField::Category);
        if category == CATEGORY_LAND_CITIZEN || category == CATEGORY_GATE || read(ClassField::IsWall) != 0 {
            Self::Fire
        } else if read(ClassField::UnsignedType) == UNIT_TYPE_MARKET_CP {
            Self::Cloak
        } else {
            Self::None
        }
    }
    #[cfg(test)]
    fn apply<H: CuHost + ?Sized>(self, h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        match self {
            Self::Fire => super::cu_world::AttachedEffect::Fire.release(h, unit, sim_world),
            Self::Cloak => h.remove_cloak_effect(unit, sim_world),
            Self::None => (),
        }
    }
}

#[derive(Clone, Copy)]
struct ReleaseForClass;
impl super::cu_records::RecordQuery for ReleaseForClass {
    type Value = FireRelease;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        FireRelease::for_class(|field| Query::Class(field).get(world, unit))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        FireRelease::for_class(|field| Query::Class(field).recorded(peer, &mut read))
    }
}

pub fn release_fire_effect<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    Cleanup::ClassEffect.run(h, unit, CleanupEnd::Single, sim_world);
    #[cfg(test)]
    h.read_record(unit, ReleaseForClass, sim_world).apply(h, unit, sim_world);
}

#[cfg(not(test))]
pub(super) fn prepare_tools<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    Cleanup::Tools.run(h, unit, CleanupEnd::Single, sim_world)
}

/// `Halt()`: the build targets, the first goal queue and the goals cleared (an air base's queue too); circling or
/// idle.
pub fn halt<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    crate::units::cu_world::clear_build_targets(h, unit, sim_world);
    finish_halt(h, unit, sim_world);
}

/// A disabling airport can replace a spell target's root. Resolve it
/// in the same edit that starts releasing that root's build targets.
#[cfg(not(test))]
pub(crate) fn halt_complex(
    h: &mut (impl CuHost + ?Sized),
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let unit = super::cu_world::drain_build_targets(
        h.world_owner(),
        super::step::StepUnit::ComplexOf(target),
        super::cu_world::BuildQueueStep::Start,
        sim_world,
    );
    if unit.is_none() {
        return false;
    }
    finish_halt(h, unit, sim_world);
    true
}

pub(super) fn finish_halt<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.clear_goal_queue(unit, 0, sim_world);
    h.clear_goals(unit, sim_world);
    if h.is_air_base(unit, sim_world) {
        h.atc_clear_airport_queue(unit, 0, sim_world);
    }
    let action = if h.read_record(unit, Query::Class(ClassField::Circles), sim_world) != 0 {
        ACTION_CIRCLE
    } else {
        ACTION_IDLE
    };
    h.start_action(unit, action, sim_world);
    h.action_changed(unit, sim_world);
}

/// `FleeAfterCalamity(stay)`: a computer's unit goes idle; a human's (unless `stay`, a byte) runs to a random point
/// ahead.
pub fn flee_after_calamity<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    stay: i64,
    sim_world: &mut crate::World,
) {
    if h.read_record(unit, Query::HasComputer, sim_world) != 0 {
        h.start_action(unit, ACTION_IDLE, sim_world);
    } else {
        if stay as u8 != 0 {
            return;
        }
        let mut point = [0.0f32; 4];
        if !h.random_point_ahead(unit, &mut point, sim_world) {
            return;
        }
        h.flee_goal(unit, &mut point, sim_world);
        h.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
    }
    h.action_changed(unit, sim_world);
}

/// `LinkPart(previous)`: the unit unlinked from its previous part and linked after `previous` (both references
/// counted).
pub fn link_part<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    previous: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    relink_part(h.world_owner(), unit, previous, false, sim_world);
    #[cfg(test)]
    {
        let old = h.read_record(unit, LinkedUnit::PreviousPart, sim_world);
        if old.is_some() {
            let next = h.read_record(unit, LinkedUnit::PreviousNext, sim_world);
            if next.is_some() {
                h.dereference(unit, next, sim_world);
            }
            h.write_record(unit, Change::PreviousNext(false), sim_world);
            h.dereference(unit, old, sim_world);
        }
        h.write_record(unit, Change::Link(Link::PreviousPart, previous), sim_world);
        if previous.is_some() {
            h.reference_other(unit, previous, sim_world);
            h.write_record(unit, Change::PreviousNext(true), sim_world);
            h.reference_other(unit, unit, sim_world);
        }
    }
}

pub(super) enum PartLink {
    Detach,
    ClearNext(Option<UnitHandle>),
    Install,
}

impl PartLink {
    /// A final release runs its destructor before clearing the link. Keep
    /// the original previous handle for its release, but resolve the link
    /// to clear again after any destructor changed the chain.
    pub(super) fn advance(
        &mut self,
        mut step: super::step::UnitStep<'_>,
        previous: Option<UnitHandle>,
        deactivate: bool,
    ) -> Option<super::cu_records::FinalRelease> {
        use super::cu_records::FinalRelease;
        loop {
            match *self {
                Self::Detach => {
                    let old = LinkedUnit::PreviousPart.get(step.world, step.handle);
                    if old.is_none() {
                        *self = Self::Install;
                        continue;
                    }
                    *self = Self::ClearNext(old);
                    let next = LinkedUnit::PreviousNext.get(step.world, step.handle);
                    if let Some(last) = FinalRelease::take(step.world, next) {
                        return Some(last);
                    }
                }
                Self::ClearNext(old) => {
                    *self = Self::Install;
                    step.change(Change::PreviousNext(false));
                    if let Some(last) = FinalRelease::take(step.world, old) {
                        return Some(last);
                    }
                }
                Self::Install => {
                    attach_part(&mut step, previous);
                    if deactivate {
                        crate::app::active_ffi::queue_unit_in(step.world, UnitHandle::opt_u64(step.handle), false);
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn relink_part(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    previous: Option<UnitHandle>,
    deactivate: bool,
    sim_world: &mut crate::World,
) {
    Parts { unit, previous, deactivate, link: PartLink::Detach }.run(owner, sim_world)
}

#[cfg(not(test))]
struct Parts {
    unit: Option<UnitHandle>,
    previous: Option<UnitHandle>,
    deactivate: bool,
    link: PartLink,
}

#[cfg(not(test))]
impl UnitTransition for Parts {
    type Output = ();
    type Call = std::convert::Infallible;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        match self.link.advance(super::step::UnitStep::for_tick(world, self.unit), self.previous, self.deactivate) {
            Some(last) => Continue(Pause::Release(last)),
            None => Break(()),
        }
    }
    fn deliver(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        never: Self::Call,
        _sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        match never {}
    }
}

pub(super) fn attach_part(step: &mut crate::units::step::UnitStep<'_>, previous: Option<UnitHandle>) {
    step.change(Change::Link(Link::PreviousPart, previous));
    if previous.is_some() {
        if let Some(id) = step.world.units().id_of_handle(previous) {
            step.world.units_mut().add_holder(id);
        }
        step.change(Change::PreviousNext(true));
        step.retain();
    }
}

/// `ClearGoalQueue(index)`: the first queue's goals abandoned, the queue cleared, the gathered resource released,
/// an air base's queue cleared, the goals refreshed.
#[cfg(not(test))]
pub fn clear_goal_queue<H: CuHost + ?Sized>(
    h: &mut H,
    source: impl super::unit_queries::UnitAddress,
    index: i64,
    sim_world: &mut crate::World,
) {
    let index = index as u32;
    let (unit, _) = super::goals::QueuePass::abandon(index as usize).run_for(h.world_owner(), source, sim_world);
    finish_queue_clear(h, UnitHandle::from_u64(unit), index, sim_world);
}

#[cfg(test)]
pub fn clear_goal_queue<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    index: i64,
    sim_world: &mut crate::World,
) {
    let index = index as u32;
    if index == 0 {
        let mut i = 0;
        while i < h.first_queue_len(unit, sim_world) {
            h.abandon_goal(unit, i, sim_world);
            i += 1;
        }
    }
    h.goal_queue_clear(unit, index as usize, sim_world);
    finish_queue_clear(h, unit, index, sim_world);
}

impl super::step::UnitStep<'_> {
    /// An airport must finish clearing traffic before refreshing links.
    /// A class slot may still be present even when the class is missing.
    fn refresh_after_claim(self) -> bool {
        let Some(class) = self.key.and_then(|id| self.world.units().get(id)?.unit.mUnitClass) else { return false };
        if self.world.class(class).is_some_and(|c| c.fields.is_air_base()) {
            return true;
        }
        super::goals::refresh_both_in(self.world, UnitHandle::opt_u64(self.handle));
        false
    }
}

#[cfg(not(test))]
pub(super) fn finish_queue_clear<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    index: u32,
    sim_world: &mut crate::World,
) {
    let airport = edit_claim(
        h.world_owner(),
        unit.into(),
        Some(None),
        |_| Ok::<_, std::convert::Infallible>(()),
        |step| step.refresh_after_claim(),
        sim_world,
    )
    .unwrap()
    .unwrap_or_default();
    if airport {
        h.atc_clear_airport_queue(unit, i64::from(index), sim_world);
        h.refresh_goals(unit, sim_world);
    }
}

#[cfg(test)]
pub(super) fn finish_queue_clear<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    index: u32,
    sim_world: &mut crate::World,
) {
    h.clear_gathered_resource(unit, sim_world);
    if h.read_record(unit, Query::HasClass, sim_world) != 0 {
        if h.is_air_base(unit, sim_world)
            && h.read_record(unit, Query::Class(ClassField::AirTrafficType), sim_world) != 0
        {
            h.atc_clear_airport_queue(unit, i64::from(index), sim_world);
        }
        h.refresh_goals(unit, sim_world);
    }
}

#[cfg(test)]
#[path = "cu_misc_tests.rs"]
mod tests;
