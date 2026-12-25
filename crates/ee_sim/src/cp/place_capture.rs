//! TEST ONLY: PLCE and CPEV, the computer player's placement, resource centres' and own calls' capture records
//! (ee/EECPPlaceCapture.h, tools/sim_capture.py; whole in Rust since the game's leaves round 2, was
//! EECPPlaceCapture.cpp).
//!
//! Every entry point of EECPPlacement, EECPResourceCenter and their free functions opens a PLCE scope; every
//! EEComputerPlayer event a CPEV scope. The World tracks open scopes by kind: only the outermost scope
//! records. When it closes, one record holds the method, the player id, the words the call added (inputs,
//! outputs, the placement's state, the centres' digest) and, for CPEV, the computer player's state. CPEV records only
//! on the thread that runs the computer players' Update (noted at its first call); the interface thread asks some of
//! them too, at its own times. Off (no capture file), no scope is allocated.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::app::capture::Recording;
use crate::cp::Selection;
use crate::ids::{PlayerHandle, PlayerId};
use std::sync::Arc;
use std::thread::ThreadId;

use super::fields::EeCpFields;
use super::lists::{centers_digest, lists_digest};
use super::placement::placement_digest;
use crate::app::capture_record::{self, FNV_BASIS};
use crate::world::player::Player;

/// Only the outer scope of a kind is open. Nested calls receive None and leave it untouched.
#[derive(Debug, Default)]
pub(crate) struct Scopes {
    event_thread: Option<ThreadId>,
    placement: bool,
    event: bool,
}

impl Scopes {
    fn open(&mut self, events: bool) -> &mut bool {
        if events {
            &mut self.event
        } else {
            &mut self.placement
        }
    }

    fn enter(&mut self, events: bool, thread: ThreadId) -> bool {
        (!events || self.event_thread == Some(thread)) && !std::mem::replace(self.open(events), true)
    }

    fn leave(&mut self, events: bool) {
        *self.open(events) = false;
    }
}

/// A scope's record is complete: the next outermost call opens its own.
fn leave(world: &crate::World, events: bool) {
    world.capture_scopes.placement.borrow_mut().leave(events);
}

/// `EECaptureTag`: the four characters as a little-endian word.
const fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

// The numbers are the capture files' (tools/sim_capture.py).

/// A PLCE record's call: the placement's, a resource centre's or one of their free functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PlacementCall {
    UnitAdded = 24,
    Reset = 25,
    Restore = 26,
    Load = 27,
    Save = 28,
    GateClass = 43,
    WallClass = 45,
    CountOwn = 46,
    NextPlaceSearch = 47,
    CenterAddUnit = 60,
    CenterContains = 61,
    CenterAdoptDropSite = 62,
    CenterLoad = 68,
    CenterRestore = 69,
    CenterIsWithinRadius = 70,
    CenterSave = 71,
    CenterSetUnit = 72,
    CenterSetActive = 73,
    CenterReleaseUnit = 74,
    CenterGetCenter = 75,
}

/// A CPEV record's call: one of the computer player's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum EventCall {
    WorkOutPopulation = 1,
    Regroup = 2,
    UpdateGroups = 3,
    EnterEpoch = 10,
    ChooseCivilization = 11,
    PendingEpoch = 12,
    AvoidsEnemies = 13,
    CanProduce = 14,
    RestoreManagers = 15,
    DamageTaken = 16,
    UnitPlaced = 17,
    UnitTaken = 18,
    UnitCompleted = 19,
    UnitGoalDone = 20,
    SetActive = 21,
    EpochReached = 22,
    UnitStranded = 23,
    PayImprovement = 24,
    UnitsSwapped = 25,
}

/// A call that opens a scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    Placement(PlacementCall),
    Event(EventCall),
}

impl Call {
    fn is_event(self) -> bool {
        matches!(self, Self::Event(_))
    }

    fn tag(self) -> u32 {
        match self {
            Self::Placement(_) => tag(b"PLCE"),
            Self::Event(_) => tag(b"CPEV"),
        }
    }

    fn number(self) -> u32 {
        match self {
            Self::Placement(call) => call as u32,
            Self::Event(call) => call as u32,
        }
    }
}

/// An open scope that records (one exists only while the capture is on and the scope is its kind's outermost).
pub struct EeCpPlaceScope {
    owner: Arc<Recording>,
    player: PlayerHandle,
    call: Call,
    player_id: Option<PlayerId>,
    words: Vec<u32>,
}

/// The record a closed scope commits (its words already appended).
fn record(scope: EeCpPlaceScope) -> capture_record::Record {
    let mut r = capture_record::Record::for_recording(scope.call.tag(), scope.owner);
    r.u32(scope.call.number());
    r.u32(scope.player_id.map_or(u32::MAX, |id| id.raw().into()));
    r.u32(scope.words.len() as u32);
    for w in &scope.words {
        r.u32(*w);
    }
    r
}

/// The CPEV codec ends at `attack_started`, excluding the player's owned lists.
fn fields_hash(fields: &EeCpFields) -> u64 {
    capture_record::fnv(FNV_BASIS, &crate::combat::captured::bytes_of(fields))
}

/// A player may still be staged. Keep recording the unit argument even
/// when no slot is installed for the player yet.
struct CapturePlayer(PlayerHandle);

impl Selection for CapturePlayer {
    type Matched<'w> = Option<&'w Player>;
    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        Some(super::Owner::Installed(self.0).select_in(world))
    }
}

fn with_player_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    f: impl FnOnce(&crate::World, Option<&Player>) -> R,
    sim_world: &crate::World,
) -> R {
    CapturePlayer(player).read_for(owner, f, sim_world).expect("capture permits missing players")
}

impl EeCpPlaceScope {
    pub(crate) fn word(&mut self, w: u32) {
        self.words.push(w);
    }
    /// The placement's state: the town centre tile, then its data's digest (placement_digest).
    fn state(&mut self, placement: Option<&super::placement::EeCpPlacementObj>) {
        let Some(o) = placement else {
            return;
        };
        let town = o.town_or_far();
        self.word(town[0] as u32);
        self.word(town[1] as u32);
        for w in placement_digest(&o.rust) {
            self.word(w);
        }
    }
    /// The computer player's state (CPEV, at the close): the record's hash, the lists' digest, the town centre tile.
    fn player_state(&mut self, player: &Player) {
        let Some(cp) = player.computer() else { return };
        let h = fields_hash(&cp.fields);
        let lists = lists_digest(cp.fields.lists());
        let town = cp.objects.placement.as_deref().map(super::placement::EeCpPlacementObj::town_or_far);
        self.word(h as u32);
        self.word((h >> 32) as u32);
        for w in lists {
            self.word(w);
        }
        if let Some(town) = town {
            self.word(town[0] as u32);
            self.word(town[1] as u32);
        }
    }
}

/// Opens a scope of `call` for the computer player `player` against an explicit simulation owner.
pub(crate) fn scope_begin_in(
    world: &dyn crate::world::game_hooks::GameWorld,
    owner: &Arc<Recording>,
    player: PlayerHandle,
    call: Call,
    unit: Option<crate::ids::UnitHandle>,
    sim_world: &crate::World,
) -> Option<EeCpPlaceScope> {
    let mut unit_id = None;
    let mut scope = begin(sim_world, owner, player, call, || {
        with_player_in(
            world,
            player,
            |world, installed| {
                unit_id =
                    unit.map(|handle| super::LiveUnit(handle.into()).select_in(world).map_or(0xffff_fffe, |u| u.id()));
                installed.map(Player::player_id)
            },
            sim_world,
        )
    })?;
    if let Some(id) = unit_id {
        scope.word(id);
    }
    Some(scope)
}

fn begin(
    world: &crate::World,
    owner: &Arc<Recording>,
    player: PlayerHandle,
    call: Call,
    player_id: impl FnOnce() -> Option<PlayerId>,
) -> Option<EeCpPlaceScope> {
    if !owner.active()
        || !world.capture_scopes.placement.borrow_mut().enter(call.is_event(), std::thread::current().id())
    {
        return None;
    }
    Some(EeCpPlaceScope { owner: owner.clone(), player, call, player_id: player_id(), words: Vec::new() })
}

/// A placement edit with no game callbacks can open and close its own
/// PLCE scope inside one world borrow. Keep the installed-player check.
pub(crate) fn placement_in(
    world: &crate::World,
    recording: &Arc<Recording>,
    player: PlayerHandle,
    call: PlacementCall,
) -> Option<EeCpPlaceScope> {
    begin(world, recording, player, Call::Placement(call), || {
        super::Owner::Installed(player).select_in(world).map(Player::player_id)
    })
}

/// Open on the issuing world. Keep the scope until the final event edit.
pub(super) fn event_in(
    world: &crate::World,
    recording: &Arc<Recording>,
    player: PlayerHandle,
    call: EventCall,
) -> Option<EeCpPlaceScope> {
    begin(world, recording, player, Call::Event(call), || {
        super::Owner::Installed(player).select_in(world).map(Player::player_id)
    })
}

pub(crate) fn scope_end_in(
    world: &dyn crate::world::game_hooks::GameWorld,
    scope: Option<EeCpPlaceScope>,
    sim_world: &crate::World,
) {
    let Some(mut s) = scope else { return };
    let event = s.call.is_event();
    leave(sim_world, event);
    if event {
        with_player_in(
            world,
            s.player,
            |_, player| {
                if let Some(p) = player {
                    s.player_state(p);
                }
            },
            sim_world,
        );
    }
    record(s).commit();
}

impl EeCpPlaceScope {
    pub(crate) fn finish_event(mut self, world: &crate::World) {
        debug_assert!(self.call.is_event());
        leave(world, true);
        if let Some(player) = super::Owner::Installed(self.player).select_in(world) {
            self.player_state(player);
        }
        record(self).commit();
    }

    pub(crate) fn finish_placement(self, world: &crate::World) {
        debug_assert!(!self.call.is_event());
        leave(world, false);
        record(self).commit();
    }

    pub(super) fn center_state(&mut self, center: &super::lists::CpCenter) {
        self.word(center.units.len() as u32);
        for &id in &center.units {
            self.word(id);
        }
        self.word(center.main);
    }

    /// The placement's state (`None`: nothing).
    pub fn record_state(&mut self, placement: Option<&super::placement::EeCpPlacementObj>) {
        self.state(placement);
    }

    pub(crate) fn record_centers_in(&mut self, world: &crate::World, player: PlayerHandle) {
        let Some(computer) = super::Owner::Installed(player).select_in(world).and_then(Player::computer) else {
            return;
        };
        for w in centers_digest(computer.fields.lists()) {
            self.word(w);
        }
    }
}

/// Notes the thread that runs the computer players' Update (CPEV records only there): its first call while the
/// capture is on.
pub fn cp_capture_thread(world: &crate::World) {
    if world.shared.recording.active() {
        world.capture_scopes.placement.borrow_mut().event_thread.get_or_insert_with(|| std::thread::current().id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_little_endian_words() {
        assert_eq!(tag(b"PLCE"), 0x4543_4c50);
        assert_eq!(tag(b"CPEV"), 0x5645_5043);
    }

    #[test]
    fn only_the_outermost_scope_of_a_kind_records() {
        let mut scopes = Scopes::default();
        let thread = std::thread::current().id();
        let other = std::thread::spawn(|| std::thread::current().id()).join().unwrap();
        assert!(!scopes.enter(true, thread));
        scopes.event_thread = Some(thread);
        assert!(scopes.enter(false, thread));
        assert!(!scopes.enter(false, thread));
        assert!(scopes.enter(true, thread));
        assert!(!scopes.enter(true, other));
        scopes.leave(false);
        assert!(scopes.enter(false, other));
        assert!(!scopes.enter(true, thread));
        scopes.leave(true);
        assert!(!scopes.enter(true, other));
        assert!(scopes.enter(true, thread));
    }

    #[test]
    fn missing_placement_records_use_the_supplied_world() {
        let gone = crate::ids::UnitHandle::fixture(usize::MAX);
        let sim_world = &mut crate::World::new();
        let world = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
        let recording = Arc::new(Recording::default());
        recording.attach(std::io::sink(), &[]).unwrap();
        let mut scope = scope_begin_in(
            &world,
            &recording,
            PlayerHandle::fixture(1),
            Call::Placement(PlacementCall::CenterAddUnit),
            Some(gone),
            sim_world,
        )
        .unwrap();
        assert_eq!(scope.player_id, None);
        let owner: &dyn crate::world::game_hooks::GameWorld = &world;
        owner.inspect(|w| scope.record_centers_in(w, PlayerHandle::fixture(1)));
        assert_eq!(scope.words, [0xffff_fffe]);
        scope_end_in(&world, Some(scope), sim_world);
        let (unit, id) = owner.update(|world| {
            let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            (unit, world.units().get(key).unwrap().rts.unit_id)
        });
        let next = owner
            .update(|sim_world| {
                scope_begin_in(
                    owner,
                    &recording,
                    PlayerHandle::fixture(1),
                    Call::Placement(PlacementCall::CenterAddUnit),
                    Some(unit),
                    sim_world,
                )
            })
            .unwrap();
        assert_eq!(next.player_id, None);
        assert_eq!(next.words, [id]);
        assert!(owner
            .update(|sim_world| scope_begin_in(
                owner,
                &recording,
                PlayerHandle::fixture(1),
                Call::Placement(PlacementCall::CenterContains),
                Some(gone),
                sim_world
            ))
            .is_none());
        owner.update(|sim_world| scope_end_in(owner, Some(next), sim_world));
    }

    #[test]
    fn nested_borrowed_events_keep_the_outer_capture_only() {
        let world = crate::World::new();
        let recording = world.shared.recording.clone();
        recording.attach(std::io::sink(), &[]).unwrap();
        assert!(event_in(&world, &recording, PlayerHandle::fixture(1), EventCall::WorkOutPopulation).is_none());
        cp_capture_thread(&world);
        let outer = event_in(&world, &recording, PlayerHandle::fixture(1), EventCall::WorkOutPopulation).unwrap();
        assert!(event_in(&world, &recording, PlayerHandle::fixture(1), EventCall::Regroup).is_none());
        outer.finish_event(&world);
        event_in(&world, &recording, PlayerHandle::fixture(1), EventCall::UpdateGroups).unwrap().finish_event(&world);
    }

    #[test]
    fn borrowed_placement_does_not_close_the_outer_record() {
        let world = crate::World::new();
        let recording = Arc::new(Recording::default());
        recording.attach(std::io::sink(), &[]).unwrap();
        let outer = placement_in(&world, &recording, PlayerHandle::fixture(1), PlacementCall::UnitAdded).unwrap();
        assert_eq!(outer.player_id, None);
        assert!(placement_in(&world, &recording, PlayerHandle::fixture(1), PlacementCall::Reset).is_none());
        assert!(placement_in(&world, &recording, PlayerHandle::fixture(1), PlacementCall::CountOwn).is_none());
        outer.finish_placement(&world);
        placement_in(&world, &recording, PlayerHandle::fixture(1), PlacementCall::Load)
            .unwrap()
            .finish_placement(&world);
    }

    #[test]
    fn a_record_holds_method_player_and_words() {
        let s = EeCpPlaceScope {
            owner: Arc::default(),
            player: PlayerHandle::fixture(1),
            call: Call::Placement(PlacementCall::Load),
            player_id: PlayerId::new(3),
            words: vec![1, 0xffff_fffe],
        };
        let r = record(s);
        assert_eq!(r.tag, tag(b"PLCE"));
        let words: Vec<u32> = r.data.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(words, vec![27, 3, 2, 1, 0xffff_fffe]);
    }

    #[test]
    fn the_fields_hash_covers_the_record_to_its_last_member() {
        let mut f = EeCpFields::default();
        let a = fields_hash(&f);
        f.attack_started = true;
        assert_ne!(fields_hash(&f), a);
    }
}
