//! Player diplomacy and shared sight. Each borrowed edit ends before the next callback.
//!
//! - `SetDiplomaticStance`: an alliance formed (both players' units and events out of sight, the allies' lists,
//!   the stance, back in sight; the wonder timers restarted; the enemy sight power's sharing ended) or broken (the
//!   mirror, the selection of the other's unit dropped), the local terrain's visibility, the store's diplomacy
//!   table, the world's share bonus and the mini-map;
//! - `AddSightSharer`, `RemoveSightSharer` (the land buildings' sight around the change), `SetSharedLOS`.
//!
//! Players are host arguments by address, 0 for this player. The stances are the records' (`mEnemies`), read
//! fresh at each test (a stance toward itself aliases as the original's reference did).

#![allow(clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::player::PlayerMutation;
use crate::units::player::{with_ref, EeUnitsPlayerRefs, Player, PlayerEdit, PlayerHost};
use crate::world::game_hooks::GameWorld;

/// `mWonders`' count of power `i[0]` (the Rust list: player_units.rs)
const POWER_ENEMY_SIGHT: i32 = 5;

/// Save loading fills ally lists before the players occupy their slots.
/// The old game can still own those same player IDs. References are not
/// retained for the Allies list, so no callbacks interrupt this traversal.
pub fn restore_shared_sight(w: &mut crate::World, players: &[PlayerHandle]) {
    use super::player_lists::PlayerList;
    for (i, &other) in players.iter().enumerate() {
        for (j, &player) in players.iter().enumerate() {
            if i == j {
                continue;
            }
            let shares = w
                .player_by_handle(player)
                .zip(w.player_by_handle(other))
                .is_some_and(|(a, b)| a.saved.mSharedLOS && a.is_allied_with(b));
            if shares {
                let lists = w
                    .player_by_handle_mut(player)
                    .and_then(|p| p.lists.as_deref_mut())
                    .expect("live player for mLists");
                lists[PlayerList::Allies].push(other.raw_u64());
            }
        }
    }
}

/// A player as the stance sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    id: usize,
    save_vis: bool,
    stance: u32,
}

/// The local stance just crossed the alliance boundary. Recheck the other
/// player's current stance before editing membership.
#[derive(Clone, Copy)]
pub enum TeamChange {
    Ally(u32, u32),
    Break(u32, u32),
}

impl TeamChange {
    fn toward(self) -> usize {
        match self {
            Self::Ally(a, _) | Self::Break(a, _) => a as usize,
        }
    }
}

struct Reconcile {
    other: PlayerHandle,
    change: TeamChange,
}

impl PlayerMutation for Reconcile {
    type Output = bool;
    fn apply_in(self, world: &mut crate::World) -> bool {
        let stance = world
            .player_by_handle(self.other)
            .and_then(|other| other.saved.mEnemies.get(self.change.toward()))
            .copied()
            .unwrap_or(0);
        if stance != 0 {
            return false;
        }
        match self.change {
            TeamChange::Ally(a, b) => crate::app::teams_ffi::ally_in(world, (a, b)),
            TeamChange::Break(a, b) => crate::app::teams_ffi::break_alliance_in(world, (a, b)),
        }
        true
    }
}

/// The transport decides whether to disconnect a seat. Local cancellation
/// and server migration have no player-record transition.
#[derive(Clone, Copy)]
pub enum Departure {
    Disconnected,
    Finished { won: bool, scenario: bool, local: bool, time: u32 },
}

impl Departure {
    /// An accepted removal addresses the seat by its world index.
    /// Use the published roster while a loaded player is still staged.
    pub fn disconnect_in(world: &mut crate::World, slot: u32) -> bool {
        use crate::world::{PlayerView, WorldView};
        if slot == 0 {
            return false;
        }
        let player = if let Some(view) = WorldView::from_world(world) {
            view.player(slot as usize)
        } else {
            crate::ids::PlayerId::from_index(slot as usize).and_then(|id| PlayerView::from_slot_in(world, id))
        };
        let Some(handle) = player.map(|p| p.key()) else { return false };
        Self::Disconnected.record(world, handle, slot)
    }

    /// Finish marks the player as observing before team changes. Disconnect
    /// checks the old observer state and releases the slot after team changes.
    pub fn record(self, world: &mut crate::World, handle: PlayerHandle, slot: u32) -> bool {
        if matches!(self, Self::Finished { won: false, local: true, .. }) && world.defeat_guard.prevent_local_defeat() {
            return false;
        }
        let Some(player) = world.player_by_handle_mut(handle) else { return false };
        match self {
            Self::Disconnected => {
                if !player.rts.mObserverMode {
                    player.saved.mDisconnected = true;
                }
            }
            Self::Finished { .. } => player.rts.mObserverMode = true,
        }
        crate::app::teams_ffi::remove_player_in(world, slot);
        let player = world.player_by_handle_mut(handle).expect("departing player");
        match self {
            Self::Disconnected => {
                player.rts.mObserverMode = true;
                player.rts.mSlot = u8::MAX;
            }
            Self::Finished { won, scenario, time, .. } => {
                if !scenario || won {
                    player.rts.mSeesAll = true;
                }
                player.statistics.mEndTime = time;
            }
        }
        true
    }
}

/// The initial write precedes sight callbacks. The final one follows
/// them and publishes the visibility and population changes together.
#[derive(Clone, Copy)]
pub enum StancePhase {
    BeforeSight,
    Finish { other: PlayerHandle },
}

fn publish_stance(world: &mut crate::World, player: PlayerHandle, (target, stance): (usize, u32), phase: StancePhase) {
    if let StancePhase::Finish { other } = phase {
        let records = crate::world::view::WorldPublication::for_player(
            world.player_by_handle(player).map(crate::world::PlayerView::from_player),
        );
        let local = records.view_in(world).and_then(|view| view.current_player_key());
        if let Some(local) = local.filter(|&p| p == player || p == other) {
            super::player_body::refresh_terrain_visibility(world, local);
        }
    }
    super::players::set_stance(world, player.raw_u64(), target, stance);
    if matches!(phase, StancePhase::Finish { .. }) {
        super::player_units::share_bonus_in(world, true);
        super::player_units::share_bonus_in(world, false);
    }
}

/// Both players and their lists belong to the same borrowed simulation.
/// Sight, event, selection and redraw calls happen outside this phase.
pub trait Relations {
    fn view(&self, player: Option<PlayerHandle>, toward: usize) -> View;
    fn enemy_sight_powers(&self) -> usize;
    fn reconcile(&mut self, other: PlayerHandle, change: TeamChange) -> bool;
    fn ally(&mut self, player: Option<PlayerHandle>, other: Option<PlayerHandle>, add: bool);
    fn set_sharer(&mut self, other: PlayerHandle, add: bool);
    fn share_sight(&mut self, enabled: bool);
    fn reset_wonders(&mut self, other: PlayerHandle);
    fn store_stance(&mut self, target: usize, stance: u32, phase: StancePhase);
    fn viewing(&self, other: PlayerHandle) -> bool;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SightScope {
    Land,
    Units,
    UnitsAndEvents,
}

pub trait Diplomacy {
    type Records<'w>: Relations;
    fn relations<R>(&mut self, body: impl FnOnce(&mut Self::Records<'_>) -> R, sim_world: &mut crate::World) -> R;
    fn sight(
        &mut self,
        session: &dyn GameWorld,
        player: Option<PlayerHandle>,
        on: bool,
        scope: SightScope,
        sim_world: &mut crate::World,
    );
    fn clear_view(&mut self, sim_world: &mut crate::World);
}

impl PlayerEdit<'_> {
    fn next_sight(&self, previous: Option<UnitHandle>, land_only: bool) -> Option<UnitHandle> {
        next_affected(previous, |previous| {
            let unit = super::player_units::next_unit_in(self.world, self.player, previous)?;
            let affects = !land_only
                || crate::world::UnitView::from_world_handle(self.world, unit)
                    .and_then(|u| u.class_in(self.world))
                    .is_some_and(|c| c.land_building());
            Some((unit, affects))
        })
    }

    fn resolve(&self, player: Option<PlayerHandle>) -> PlayerHandle {
        player.unwrap_or(self.player)
    }

    fn list(
        &mut self,
        player: Option<PlayerHandle>,
        list: super::player_lists::PlayerList,
        other: Option<PlayerHandle>,
        add: bool,
    ) {
        // Ally and sight lists are plain handles. Add always appends and
        // removal erases only the first match, including duplicate powers.
        let player = self.resolve(player);
        let other = self.resolve(other);
        // A minimal installed seat may never have held a relationship.
        // Its first incoming sight power creates the list on demand.
        let installed = self.world.standalone_match();
        let seat = self.world.player_by_handle_mut(player).expect("live relationship owner");
        if installed && seat.lists.is_none() {
            if !add {
                return;
            }
            seat.lists = Some(Box::default());
        }
        let lists = seat.lists.as_deref_mut().expect("live player for mLists");
        if add {
            lists[list].push(other.raw_u64())
        } else {
            lists.remove(list, other.raw_u64());
        }
    }
}

impl Relations for PlayerEdit<'_> {
    fn view(&self, player: Option<PlayerHandle>, toward: usize) -> View {
        let Some(p) = self.world.player_by_handle(self.resolve(player)) else { return View::default() };
        View {
            id: p.raw_id() as usize,
            save_vis: p.rts.mSaveVisMap,
            stance: p.saved.mEnemies.get(toward).copied().unwrap_or(0),
        }
    }
    fn enemy_sight_powers(&self) -> usize {
        self.world
            .player_by_handle(self.player)
            .map_or(0, |pl| pl.fields.mWonderState.powers.iter().filter(|&&p| p == POWER_ENEMY_SIGHT).count())
    }
    fn reconcile(&mut self, other: PlayerHandle, change: TeamChange) -> bool {
        Reconcile { other, change }.apply_in(self.world)
    }
    fn ally(&mut self, player: Option<PlayerHandle>, other: Option<PlayerHandle>, add: bool) {
        self.list(player, super::player_lists::PlayerList::Allies, other, add)
    }
    fn share_sight(&mut self, enabled: bool) {
        self.world.player_by_handle_mut(self.player).expect("sight owner").saved.mSharedLOS = enabled;
    }
    fn set_sharer(&mut self, other: PlayerHandle, add: bool) {
        self.list(None, super::player_lists::PlayerList::SightSharers, Some(other), add)
    }
    fn reset_wonders(&mut self, other: PlayerHandle) {
        super::player_rest::WonderChange::Restart { other }.update(self.world, self.player);
    }
    fn store_stance(&mut self, target: usize, stance: u32, phase: StancePhase) {
        publish_stance(self.world, self.player, (target, stance), phase)
    }
    fn viewing(&self, other: PlayerHandle) -> bool {
        let Some(pl) = self.world.player_by_handle(self.player) else { return false };
        let handle = pl.objects.mViewedUnit.raw() as u64;
        super::rec::unit_in(self.world, handle)
            .and_then(|u| u.rts.mPlayer)
            .is_some_and(|id| self.world.player_key(id) == Some(other))
    }
}

fn next_affected(
    mut previous: Option<UnitHandle>,
    mut step: impl FnMut(Option<UnitHandle>) -> Option<(UnitHandle, bool)>,
) -> Option<UnitHandle> {
    while let Some((unit, affects)) = step(previous) {
        if affects {
            return Some(unit);
        }
        previous = Some(unit);
    }
    None
}

impl Diplomacy for EeUnitsPlayerRefs<'_> {
    type Records<'w> = PlayerEdit<'w>;
    fn relations<R>(&mut self, body: impl FnOnce(&mut Self::Records<'_>) -> R, sim_world: &mut crate::World) -> R {
        PlayerEdit::run(self.owner, self.handle(), body, sim_world)
    }
    fn sight(
        &mut self,
        session: &dyn GameWorld,
        player: Option<PlayerHandle>,
        on: bool,
        scope: SightScope,
        sim_world: &mut crate::World,
    ) {
        let player = self.resolve(player);
        SightChange::Sweep { on, scope }.run(self, session, player, sim_world);
    }
    fn clear_view(&mut self, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::selection::update_selection(
            &mut crate::units::group_host::GameGroups::for_owner(self.owner),
            self.resolve(None),
            None,
            true,
            sim_world,
        );
        #[cfg(test)]
        unreachable!("test uses a diplomacy host")
    }
}

/// Yield only when a callback can observe or change a pending stance.
enum StanceAction {
    Unchanged,
    Share { count: usize, me: usize, target: usize },
    Sight { target: usize },
    Clear { target: usize },
    Redraw,
}

#[derive(Clone, Copy)]
struct StanceEdit {
    other: PlayerHandle,
    stance: u32,
}

impl StanceEdit {
    // A network slot can differ from the player's raw ID during slot changes.
    fn start(self, r: &mut impl Relations, map: bool, target: u32) -> (bool, StanceAction) {
        let allied = r.view(None, target as usize).stance == 0;
        (allied, self.begin(r, map))
    }

    fn begin(&self, r: &mut impl Relations, map: bool) -> StanceAction {
        let me = r.view(None, 0);
        let other = r.view(Some(self.other), me.id);
        let old = r.view(None, other.id).stance;
        if old == self.stance {
            return StanceAction::Unchanged;
        }
        if me.save_vis && other.save_vis {
            if self.stance == 0 && !map {
                r.ally(None, Some(self.other), true);
            } else if self.stance == 0 || old == 0 {
                let count = r.enemy_sight_powers();
                if count != 0 {
                    return StanceAction::Share { count, me: me.id, target: other.id };
                }
                return self.after_sharing(r, other.id, other.stance);
            }
        }
        self.publish(r, other.id)
    }

    fn after_sharing(&self, r: &mut impl Relations, target: usize, reciprocal: u32) -> StanceAction {
        if reciprocal != 0 {
            return self.publish(r, target);
        }
        if self.stance == 0 {
            r.reset_wonders(self.other);
        }
        StanceAction::Sight { target }
    }

    fn publish(&self, r: &mut impl Relations, target: usize) -> StanceAction {
        r.store_stance(target, self.stance, StancePhase::Finish { other: self.other });
        StanceAction::Redraw
    }
}

enum SightChange {
    Sweep { on: bool, scope: SightScope },
    Sharing(bool),
    Sharer { other: PlayerHandle, add: bool },
}

impl SightChange {
    fn run(
        self,
        host: &mut (impl PlayerHost + ?Sized),
        session: &dyn GameWorld,
        player: PlayerHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player_events::EventBatch;
        use std::ops::ControlFlow::{Break, Continue};
        let (mut on, scope) = match self {
            Self::Sweep { on, scope } => (on, scope),
            Self::Sharing(_) => (false, SightScope::UnitsAndEvents),
            Self::Sharer { .. } => (false, SightScope::Land),
        };
        // `None` once the walk is over, `Some(None)` before its first unit.
        let mut previous = Some(None);
        let mut events = (scope == SightScope::UnitsAndEvents).then(|| EventBatch::show(player, on));
        loop {
            let step = PlayerEdit::run(
                session,
                player,
                |r| {
                    // Check once before removing any sight. A nested callback may
                    // change the flag, but the requested transition must finish.
                    if let Self::Sharing(flag) = self {
                        if !on
                            && previous == Some(None)
                            && r.world.player_by_handle(player).expect("sight owner").saved.mSharedLOS == flag
                        {
                            return None;
                        }
                    }
                    loop {
                        // Once event delivery begins, a callback cannot restart the unit walk.
                        previous = previous.and_then(|unit| r.next_sight(unit, scope == SightScope::Land)).map(Some);
                        if let Some(Some(unit)) = previous {
                            return Some(Continue(unit));
                        }
                        if let Some(boundary) = events.as_mut().and_then(|batch| batch.advance(r.world)) {
                            return Some(Break(boundary));
                        }
                        // The last removal, the relationship change and the first
                        // restore scan share a borrow. Only LOS sweeps touch events.
                        match self {
                            Self::Sharing(flag) if !on => r.share_sight(flag),
                            Self::Sharer { other, add } if !on => r.set_sharer(other, add),
                            _ => return None,
                        }
                        on = true;
                        previous = Some(None);
                        events = (scope == SightScope::UnitsAndEvents).then(|| EventBatch::show(player, on));
                    }
                },
                sim_world,
            );
            match step {
                Some(Continue(unit)) => host.complex_sight(session, unit, on, sim_world),
                Some(Break(boundary)) => boundary.deliver(session, sim_world),
                None => break,
            }
        }
    }
}

impl<'a, H: PlayerHost + Diplomacy + ?Sized> Player<'a, H> {
    /// Recheck the reciprocal stance after sight and selection notifications.
    #[allow(clippy::too_many_arguments)]
    fn change_stance(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        ids: [u32; 2],
        other: PlayerHandle,
        stance: u32,
        map: bool,
        redraw: impl FnOnce(&mut H, &mut crate::World),
        sim_world: &mut crate::World,
    ) -> Option<TeamChange> {
        let edit = StanceEdit { other, stance };
        let (allied, action) = self.h.relations(|r| edit.start(r, map, ids[1]), sim_world);
        self.finish_stance(owner, edit, action, redraw, sim_world);
        self.reconcile_stance(ids, edit, allied, sim_world)
    }

    fn reconcile_stance(
        &mut self,
        [a, b]: [u32; 2],
        edit: StanceEdit,
        allied: bool,
        sim_world: &mut crate::World,
    ) -> Option<TeamChange> {
        let StanceEdit { other, stance } = edit;
        if allied == (stance == 0) {
            return None;
        }
        let change = if stance == 0 { TeamChange::Ally(a, b) } else { TeamChange::Break(a, b) };
        self.h.relations(|r| r.reconcile(other, change), sim_world).then_some(change)
    }

    /// `EEPlayer::SetDiplomaticStance(other, stance, map)`.
    fn set_diplomatic_stance(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        other: PlayerHandle,
        stance: u32,
        map: bool,
        redraw: impl FnOnce(&mut H, &mut crate::World),
        sim_world: &mut crate::World,
    ) {
        let edit = StanceEdit { other, stance };
        let action = self.h.relations(|r| edit.begin(r, map), sim_world);
        self.finish_stance(owner, edit, action, redraw, sim_world);
    }

    fn finish_stance(
        &mut self,
        owner: &dyn GameWorld,
        edit: StanceEdit,
        mut action: StanceAction,
        redraw: impl FnOnce(&mut H, &mut crate::World),
        sim_world: &mut crate::World,
    ) {
        let StanceEdit { other, stance } = edit;
        let joining = stance == 0;
        loop {
            action = match action {
                StanceAction::Unchanged => break,
                StanceAction::Share { count, me, target } => {
                    for _ in 0..count {
                        self.h.request_sharing(owner, other.raw_u64(), !joining, sim_world);
                    }
                    self.h.relations(
                        |r| {
                            let reciprocal = r.view(Some(other), me).stance;
                            edit.after_sharing(r, target, reciprocal)
                        },
                        sim_world,
                    )
                }
                StanceAction::Sight { target } => {
                    let scope = if joining { SightScope::UnitsAndEvents } else { SightScope::Units };
                    for p in [None, Some(other)] {
                        self.h.sight(owner, p, false, scope, sim_world);
                    }
                    self.h.relations(
                        |r| {
                            r.ally(None, Some(other), joining);
                            r.ally(Some(other), None, joining);
                            r.store_stance(target, stance, StancePhase::BeforeSight);
                        },
                        sim_world,
                    );
                    for p in [None, Some(other)] {
                        self.h.sight(owner, p, true, scope, sim_world);
                    }
                    self.h.relations(
                        |r| {
                            if !joining && r.viewing(other) {
                                StanceAction::Clear { target }
                            } else {
                                edit.publish(r, target)
                            }
                        },
                        sim_world,
                    )
                }
                StanceAction::Clear { target } => {
                    self.h.clear_view(sim_world);
                    self.h.relations(|r| edit.publish(r, target), sim_world)
                }
                StanceAction::Redraw => {
                    redraw(self.h, sim_world);
                    break;
                }
            }
        }
    }

    /// `AddSightSharer` (`add`) / `RemoveSightSharer`: player `other` in or out of the sharers, the land
    /// buildings' sight off before and on after.
    pub fn sight_sharer(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        other: PlayerHandle,
        add: bool,
        sim_world: &mut crate::World,
    ) {
        if let super::player::PlayerBacking::World(player) = self.backing {
            if std::ptr::addr_eq(self.h.live().owner, owner) {
                SightChange::Sharer { other, add }.run(self.h, owner, player, sim_world);
                return;
            }
        }
        // A separate sight session cannot edit the player's own lists.
        self.h.sight(owner, None, false, SightScope::Land, sim_world);
        self.h.relations(|r| r.set_sharer(other, add), sim_world);
        self.h.sight(owner, None, true, SightScope::Land, sim_world);
    }

    /// `SetSharedLOS`: on a change, every unit's sight and the events off, the flag, then on again.
    pub fn set_shared_los(&mut self, flag: bool, sim_world: &mut crate::World) {
        #[cfg(test)]
        if let super::player::PlayerBacking::Test { saved, .. } = &self.backing {
            let session = &super::player::UnusedWorld;
            if saved.borrow().mSharedLOS != flag {
                self.h.sight(session, None, false, SightScope::UnitsAndEvents, sim_world);
                self.h.relations(|r| r.share_sight(flag), sim_world);
                self.h.sight(session, None, true, SightScope::UnitsAndEvents, sim_world);
            }
            return;
        }
        set_shared_los(self.h.live(), flag, sim_world);
    }
}

/// A synchronous diplomacy order from the game, a script or a scenario.
/// Invalidate the minimap before checking the reciprocal stance.
pub struct WorldStance {
    pub ids: [u32; 2],
    pub players: [PlayerHandle; 2],
    pub stance: u32,
    pub map: bool,
}

/// Network admission can already borrow both participants. Continue
/// after releasing that edit, up to the redraw and team reconciliation.
#[must_use]
pub struct PendingStance {
    pub sender: PlayerHandle,
    ids: [u32; 2],
    edit: StanceEdit,
    allied: bool,
    action: StanceAction,
}

impl PendingStance {
    pub fn finish(self, owner: &dyn GameWorld, redraw: impl FnOnce(&mut crate::World), sim_world: &mut crate::World) {
        let refs = crate::units::player::refs_of(owner, Some(self.sender)).expect("live player");
        with_ref(&refs, |player| {
            player.finish_stance(owner, self.edit, self.action, |_, world| redraw(world), sim_world);
            player.reconcile_stance(self.ids, self.edit, self.allied, sim_world);
        });
    }
}

impl WorldStance {
    pub(crate) fn begin(self, world: &mut crate::World) -> PendingStance {
        let Self { ids, players: [sender, other], stance, map } = self;
        let edit = StanceEdit { other, stance };
        let (allied, action) = edit.start(&mut PlayerEdit { world, player: sender }, map, ids[1]);
        PendingStance { sender, ids, edit, allied, action }
    }

    /// Game and scenario orders still redraw synchronously before team reconciliation.
    pub fn apply_with_redraw(
        self,
        owner: &dyn GameWorld,
        redraw: impl FnOnce(&mut crate::World),
        sim_world: &mut crate::World,
    ) {
        let Self { ids, players, stance, map } = self;
        let refs = crate::units::player::refs_of(owner, Some(players[0])).expect("live player");
        with_ref(&refs, |player| {
            player.change_stance(owner, ids, players[1], stance, map, |_, sim_world| redraw(sim_world), sim_world);
        });
    }
}

pub fn set_stance(
    owner: &dyn crate::world::game_hooks::GameWorld,
    refs: &EeUnitsPlayerRefs<'_>,
    other: PlayerHandle,
    stance: u32,
    map: bool,
    redraw: impl FnOnce(&mut crate::World),
    sim_world: &mut crate::World,
) {
    with_ref(refs, |p| p.set_diplomatic_stance(owner, other, stance, map, |_, world| redraw(world), sim_world))
}

pub fn set_shared_los(refs: &EeUnitsPlayerRefs<'_>, enabled: bool, sim_world: &mut crate::World) {
    let mut host = *refs;
    SightChange::Sharing(enabled).run(&mut host, refs.owner, refs.resolve(None), sim_world);
}

#[cfg(test)]
#[path = "player_diplomacy_tests.rs"]
mod tests;
