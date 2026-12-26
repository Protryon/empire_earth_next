use super::*;
use crate::tech::tree_objects as to;
use crate::units::group_host::{GameGroups, GroupWorld, OwnedGroups};
use crate::units::player_native::PlayerMutation;
use crate::units::{
    player::{self, PlayerQuery},
    player_events, player_lists, player_native as native, player_rest, player_units,
};

use crate::ai::units_state::{Pause, RetirePlayer as Scripts, Retirement};
use std::ops::ControlFlow::{self, Break, Continue};

impl RosterRepair {
    /// Re-resolve the controllers now that every surviving town is installed.
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use crate::cp::player_game::{restore_managers, Cp};
        if let Some(queue) = self.deferred {
            for (player, result) in queue {
                restore_managers(&Cp::in_world(owner, player, sim_world), self.version, result, sim_world);
            }
        }
    }
}

/// Restore one player's links after reapplying its purchased civilization.
/// Only presentation leaves the engine. A callback can change the next unit
/// in the roster, so take a fresh world borrow for each subsequent step.
#[must_use]
pub struct LoadedPlayerRepair<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    links: PlayerRepair,
    computer: Option<crate::cp::place_game::EeCpPlaceCtx>,
    roster: &'a mut RosterRepair,
    events: Option<i32>,
}

impl<'a> LoadedPlayerRepair<'a> {
    pub fn new(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        roster: &'a mut RosterRepair,
    ) -> Self {
        Self { owner, links: begin_repair(player, roster.version), computer: None, roster, events: None }
    }

    pub fn advance(&mut self, world: &mut crate::World) -> RepairStep<'_, 'a> {
        if matches!(self.links.phase, LinkPhase::Units(None)) {
            self.computer = crate::cp::player_game::computer_context(world, self.links.player);
            if let Some(ctx) = &mut self.computer {
                ctx.capture = ctx.session.recording.active();
            }
        }
        let callback = self.links.advance(world);
        RepairStep { callback, load: self }
    }
}

#[must_use]
pub struct RepairStep<'step, 'session> {
    callback: RepairCallback,
    load: &'step mut LoadedPlayerRepair<'session>,
}

#[must_use]
#[derive(Debug, Eq, PartialEq)]
pub enum RepairProgress {
    Continue,
    Blink,
    Diagnostic(String),
    Done,
}

impl RepairStep<'_, '_> {
    /// Run after the world borrow ends, including the final manager pass.
    pub fn resume(self, sim_world: &mut crate::World) -> RepairProgress {
        use crate::units::player_areas::Areas;
        let load = self.load;
        let owner = load.owner;
        let player = load.links.player;
        match self.callback {
            RepairCallback::Unit(repair) => repair.finish(owner, sim_world),
            RepairCallback::Relink { unit, group } => crate::units::cu_world::set_patrol_group(
                &mut crate::units::cu_body::game::Game::for_owner(owner),
                Some(unit),
                Some(group),
                sim_world,
            ),
            RepairCallback::AddBuilding(unit) => {
                native::OwnedPlayerAreas { owner, player }.add_unit_to_town(unit, sim_world);
            }
            RepairCallback::Refresh(route) => {
                // A loaded player past the slots is about to go: its number is nobody's, who could own the points.
                let number = sim_world.player_by_handle(player).map(|p| p.player_id());
                if number.and_then(|id| crate::units::rec::order_player(sim_world, id)).is_some() {
                    route.apply(owner, sim_world);
                }
            }
            RepairCallback::Diagnostic(text) => return RepairProgress::Diagnostic(text),
            RepairCallback::Blink => return RepairProgress::Blink,
            RepairCallback::Groups => {
                load.events = Some(load.links.repair_groups(&mut GameGroups::for_owner(owner), sim_world));
            }
            RepairCallback::Done => {
                if let Some(ctx) = load.computer.take() {
                    let result = load.events.expect("group repair precedes manager repair");
                    if let Some(queue) = &mut load.roster.deferred {
                        queue.push((ctx.player, result));
                    } else {
                        use crate::cp::player_game::{restore_managers, Cp};
                        restore_managers(&Cp { owner, ctx }, load.links.version, result, sim_world);
                    }
                }
                return RepairProgress::Done;
            }
        }
        RepairProgress::Continue
    }
}

enum ResetPhase {
    Register(Box<crate::world::Player>),
    Records(PlayerHandle),
    Clear(PlayerHandle, Box<player_events::EventBatch>),
}

enum ResetCallback {
    Groups(PlayerHandle),
    Clear(PlayerHandle, Box<(player_events::EventBatch, player_events::EventBoundary)>),
}

/// Registration precedes group creation. Named players bind the database
/// tree only after the final effect has been installed.
pub struct Construction {
    phase: ResetPhase,
    kind: NewKind,
    named: bool,
}

pub struct ConstructionPause {
    callback: ResetCallback,
    kind: NewKind,
    named: bool,
}

pub struct Constructed {
    player: PlayerHandle,
    warnings: crate::ai::personality::Warnings,
}

impl Constructed {
    pub fn report(self) -> PlayerHandle {
        self.warnings.report();
        self.player
    }
}

impl Construction {
    pub fn new(player: Box<crate::world::Player>, kind: NewKind, named: bool) -> Self {
        Self { phase: ResetPhase::Register(player), kind, named }
    }

    pub fn advance(self, world: &mut crate::World) -> ControlFlow<Constructed, ConstructionPause> {
        self.advance_at(world, None)
    }

    /// The candidate has no registration callbacks. Its newly created groups
    /// cannot contain running orders, selection members or viewed units.
    /// Do not silently skip any other delivery boundary.
    pub(crate) fn stage_native(self, world: &mut crate::World, difficulty: u32) -> Result<PlayerHandle, &'static str> {
        let Continue(ConstructionPause { callback: ResetCallback::Groups(handle), kind, named }) =
            self.advance_at(world, Some(difficulty))
        else {
            return Err("unexpected native registration phase");
        };
        let next = Self { phase: ResetPhase::Records(handle), kind, named };
        match next.advance_at(world, Some(difficulty)) {
            Break(done) => Ok(done.player),
            Continue(_) => Err("native registration requires external delivery"),
        }
    }

    fn advance_at(
        self,
        world: &mut crate::World,
        difficulty: Option<u32>,
    ) -> ControlFlow<Constructed, ConstructionPause> {
        let Self { phase, kind, named } = self;
        let pause = |callback| Continue(ConstructionPause { callback, kind, named });
        let player = match phase {
            ResetPhase::Register(player) => {
                let handle = RegisterPlayer(player).install(world);
                go::ResetGroups(handle).apply_in(world);
                return pause(ResetCallback::Groups(handle));
            }
            ResetPhase::Records(player) => {
                if let Some(mut clear) = reset_records(world, player) {
                    if let Some(boundary) = clear.advance(world) {
                        return pause(ResetCallback::Clear(player, Box::new((clear, boundary))));
                    }
                }
                player
            }
            ResetPhase::Clear(player, mut clear) => {
                if let Some(boundary) = clear.advance(world) {
                    return pause(ResetCallback::Clear(player, Box::new((*clear, boundary))));
                }
                player
            }
        };
        if let Some(pl) = world.player_by_handle_mut(player) {
            crate::units::player_tick::reset_trade_and_buildings(&mut pl.saved);
        }
        FinishReset { handle: player, target: ResetTarget::Controller(kind), bind_tree: named }.finish(world);
        let mut warnings = crate::ai::personality::Warnings::default();
        if kind == NewKind::Computer {
            if let Some(level) = difficulty {
                crate::cp::player_game::construct_at_difficulty(world, player, &mut warnings, level);
            } else {
                crate::cp::player_game::construct_in(world, player, &mut warnings);
            }
        }
        Break(Constructed { player, warnings })
    }
}

impl ConstructionPause {
    pub fn resume(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> Construction {
        let phase = match self.callback {
            ResetCallback::Groups(player) => {
                clear_reset_groups(&mut GameGroups::for_owner(owner), player, sim_world);
                ResetPhase::Records(player)
            }
            ResetCallback::Clear(player, clear) => {
                let (batch, boundary) = *clear;
                boundary.deliver(owner, sim_world);
                ResetPhase::Clear(player, Box::new(batch))
            }
        };
        Construction { phase, kind: self.kind, named: self.named }
    }
}

enum Phase {
    Scripts(Scripts),
    BeginResources,
    Resources(RetireAssets),
    Detach,
}

enum Callback {
    Script(Pause),
    Released(Box<crate::ai::units_state::Released>),
    Asset(ReleaseAsset),
    Areas,
}

/// Keep the allocation registered until the script and all gameplay
/// resources are released. A script reset never detaches the player.
pub struct PlayerRetirement {
    player: PlayerHandle,
    reason: Retirement,
    phase: Phase,
}

pub struct RetirementPause {
    cursor: PlayerRetirement,
    callback: Callback,
}

impl PlayerRetirement {
    /// Drive retirement through any callbacks into the live world.
    pub fn finish(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        world: &mut crate::World,
    ) -> Option<Box<crate::world::Player>> {
        loop {
            self = match self.advance(world) {
                Break(player) => return player,
                Continue(pause) => pause.resume(owner, world)?,
            };
        }
    }
    pub fn reset_scripts(player: PlayerHandle) -> Self {
        Self { player, reason: Retirement::Reset, phase: Phase::Scripts(Scripts::Detach(Retirement::Reset)) }
    }
    pub fn destroy(player: PlayerHandle) -> Self {
        Self { player, reason: Retirement::Destroy, phase: Phase::Scripts(Scripts::Delete) }
    }
    pub fn advance(
        mut self,
        world: &mut crate::World,
    ) -> ControlFlow<Option<Box<crate::world::Player>>, RetirementPause> {
        let callback = match &mut self.phase {
            Phase::BeginResources => {
                let mut cursor = RetireAssets::Tree;
                let next = cursor.advance(world, self.player);
                self.phase = Phase::Resources(cursor);
                next.map_or(Callback::Areas, Callback::Asset)
            }
            Phase::Scripts(scripts) => match scripts.advance(world, crate::ai::CpHandle(self.player)) {
                None => return Break(None),
                Some(Continue(pause)) => Callback::Script(pause),
                Some(Break(released)) => Callback::Released(Box::new(released)),
            },
            Phase::Resources(cursor) => cursor.advance(world, self.player).map_or(Callback::Areas, Callback::Asset),
            Phase::Detach => return Break(RetirePlayer(self.player).detach(world)),
        };
        Continue(RetirementPause { cursor: self, callback })
    }
}

impl RetirementPause {
    pub fn resume(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<PlayerRetirement> {
        let Self { mut cursor, callback } = self;
        let p = cursor.player;
        match callback {
            Callback::Script(Pause::ReleaseUnit(unit)) => {
                crate::units::cu_fwd_view::release_unit_ref_in(owner, unit, sim_world)
            }
            Callback::Script(Pause::Close(vm)) => vm.close(),
            Callback::Released(released) => {
                drop(released);
                if cursor.reason == Retirement::Reset {
                    return None;
                }
                release_before_tree(&mut GameGroups::for_owner(owner), p, sim_world);
                cursor.phase = Phase::BeginResources;
            }
            Callback::Asset(ReleaseAsset::Tree(id)) => to::delete_tree(sim_world, id),
            Callback::Asset(ReleaseAsset::Airport(airport)) => airport.release(owner, sim_world),
            Callback::Areas => {
                release_after_upgrades(&mut GameGroups::for_owner(owner), p, sim_world);
                cursor.phase = Phase::Detach;
            }
        }
        Some(cursor)
    }
}

pub(crate) use super::CreateTechTree;
use crate::ids::UnitSetHandle;
struct CamouflageUnits;
impl PlayerQuery for CamouflageUnits {
    type Output = Option<UnitSetHandle>;
    fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
        // The power table also has entries for unloaded slots.
        let index = known::civ_power::CAMOUFLAGE.row() as usize;
        w.tech()
            .civ
            .powers
            .get(index)
            .and_then(|power| crate::app::unit_sets::set_handle_in(w, power.unit_set as u32 as usize))
    }
}
struct CamouflageMember {
    unit: UnitHandle,
    set: Option<UnitSetHandle>,
    on: bool,
}
impl PlayerQuery for CamouflageMember {
    type Output = Option<UnitHandle>;
    fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let unit = crate::world::UnitView::from_world_handle(w, self.unit)?;
        let complex = unit.complex_key_in(w)?;
        let kind = unit.class_in(w).map(|c| c.unit_type()).unwrap_or_default();
        if !crate::app::unit_sets::contains_handle_in(w, self.set, kind) {
            return None;
        }
        if self.on
            && crate::world::UnitView::from_world_handle(w, complex)?.command_type() != EEUnitActionID::kActionIdle
        {
            return None;
        }
        Some(complex)
    }
}
struct Camouflage {
    player: PlayerHandle,
    on: bool,
}

impl PlayerMutation for Camouflage {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let set = CamouflageUnits.read(world, Some(self.player));
        if set.is_none() {
            return;
        }
        let timer = self.on.then(|| world.data.entry(WORLD_CAMOUFLAGE_TIMING).long_value as u32);
        // Only flags and timers change. Neither the owner list nor the
        // part links can be changed by a callback during this walk.
        let mut previous = None;
        while let Some(unit) = player_units::next_unit_in(world, self.player, previous) {
            previous = Some(unit);
            let member = CamouflageMember { unit, set, on: self.on };
            if let Some(target) = member.read(world, Some(self.player)) {
                player_rest::camouflage_timer(world.units_mut(), target, timer);
            }
        }
    }
}

macro_rules! impl_player_body_host {
    ($($ty:tt)+) => {
        impl PlayerBodyHost for $($ty)+ {
            fn delete_town(&mut self, town: TownHandle, sim_world: &mut crate::World) {
                crate::cp::town_game::delete_town_in(self.world_owner(), town, sim_world);
            }
            fn delete_herd(&mut self, herd: HerdHandle, sim_world: &mut crate::World) {
                crate::cp::herd_game::delete_herd_in(self.world_owner(), herd, sim_world);
            }
            fn swap_player_lists(&mut self, swap: PlayerListSwap, sim_world: &mut crate::World) {
                self.drain_lists([player_lists::ListEdit::Swap(swap)], sim_world);
            }
            fn unregister_doppelgangers(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                use crate::units::dm_body;
                let sweep = dm_body::ImageSweep::prepare(sim_world, Some(player));
                sweep.apply(&mut dm_body::game::Game::for_owner(self.world_owner()), sim_world);
            }
            fn clear_events(&mut self, player: PlayerHandle, owned: bool, sim_world: &mut crate::World) {
                self.deliver_events(player_events::EventBatch::clear(player,owned), None, sim_world);
            }
            fn herd_repair(&mut self, herd: HerdHandle, version: SaveVersion, sim_world: &mut crate::World) {
                crate::cp::herd_game::repair_pointers_in(self.world_owner(), herd, version, sim_world);
            }
            fn register_herds(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                use crate::units::player_areas::{Areas,AreaKind};
                native::OwnedPlayerAreas{owner:self.world_owner(),player}.register_areas(AreaKind::Herd, sim_world);
            }
            fn repair_events_and_selection(&mut self, player: PlayerHandle, _version: SaveVersion, sim_world: &mut crate::World) -> i32 {
                self.deliver_events(player_events::EventBatch::repair(player), Some(player), sim_world);
                0
            }
            fn keep_mobile(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World) {
                crate::units::ag_host::GroupAction::KeepMobile.apply(self.world_owner(),group, sim_world);
            }
            fn plan_patrol(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World) {
                // Restoring a patrol enqueues patrol goals, never local order markers.
                crate::units::ag::plan(&mut crate::units::ag_host::AgGame{owner:self.world_owner(),markers:false}, group, sim_world);
            }
            fn apply_camouflage(&mut self,player: PlayerHandle, on: bool, sim_world: &mut crate::World) {
                { let world = sim_world;
                    let power=known::civ_power::CAMOUFLAGE;
                    if crate::units::player_civ::has_power_in(world,player,power) {
                        Camouflage {player,on}.apply_in(world);
                    }
                }
            }
            fn replace_air_traffic(&mut self, player: PlayerHandle, swaps: &[(UnitHandle, UnitHandle)], sim_world: &mut crate::World) {
                crate::units::atc::replace_player_units(self.world_owner(), player, swaps, sim_world);
            }
            fn clear_units(&mut self, player: PlayerHandle, list: HeldUnits, sim_world: &mut crate::World) {
                self.drain_lists([player_lists::ListEdit::Units(player, list, player_lists::ListOp::Clear)], sim_world);
            }
            fn clear_routes(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                self.drain_lists([
                    player_lists::ListEdit::OffMap(player, player_lists::OffMapOp::Clear),
                    player_lists::ListEdit::ClearPatrols(player),
                ], sim_world);
            }
        }
    };
}

impl OwnedGroups<'_> {
    fn deliver_events(
        &self,
        mut batch: player_events::EventBatch,
        repair: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        enum Pause {
            Event(player_events::EventBoundary),
            Release(crate::units::cu_records::FinalRelease),
        }
        let mut selection = None;
        while let Some(pause) = self.world_owner().update_in(sim_world, |world| {
            if selection.is_none() {
                if let Some(event) = batch.advance(world) {
                    return Some(Pause::Event(event));
                }
                // Requeue only once after event callbacks. A last holder can
                // change the active group before we install its selection.
                selection = player::PlayerEdit { world, player: repair? }.repair_selection();
            }
            selection.as_mut()?.advance(world).map(Pause::Release)
        }) {
            match pause {
                Pause::Event(boundary) => boundary.deliver(self.world_owner(), sim_world),
                Pause::Release(last) => last.finish(self.world_owner(), sim_world),
            }
        }
    }

    fn drain_lists<const N: usize>(&self, edits: [player_lists::ListEdit; N], sim_world: &mut crate::World) {
        let mut drain = player_lists::ListDrain::new(edits);
        while let Some(release) = self.world_owner().update_in(sim_world, |world| drain.advance(world)) {
            release.finish(self.world_owner(), sim_world);
            if drain.done() {
                break;
            }
        }
    }
}

impl_player_body_host!(OwnedGroups<'_>);

/// `UnitsSwapped(swaps)`.
pub(crate) fn player_units_swapped(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    swaps: &[(UnitHandle, UnitHandle)],
    sim_world: &mut crate::World,
) {
    units_swapped(&mut GameGroups::for_owner(owner), player, swaps, sim_world)
}
