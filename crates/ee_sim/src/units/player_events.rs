//! A player's events (`EEPPlayerEventList` and `EEPPlayerEvent`, EEPPlayerEventList.cpp 0x56e5b9..0x56eea6,
//! EEPPlayerEvent.cpp 0x56e1a2..0x56e5b9): the alerts at a map location (1 under attack, 2 a garrison's message, 3 a
//! flare) with their time left. Each event is
//! made or folded into a recent one of its type near it, the newest first, the local player's sound, mini-map ping
//! and chat text, the ping's and the events' timers, the attack event's sight shared at its location while it is
//! active (on, then off five seconds after it started and when it ends), the trim of expired events past 15, the
//! next event to jump to and the saved game's Load and Save. The game consumes ordered presentation outputs
//! separately from the saved events.
//!
//! The current event (`mCurrent`, a pointer in the original) is an event's serial number here; the original could
//! compare it with a deleted event's address, which a serial does the same way.
//!
//! Kept: the duration (5 s for type 2, else 15 s), the fold distance (squared 110), the new event made and announced
//! before the old one is looked at, an old event replaced only once it has expired (else the new one stays
//! silently), the event saved counts, an event's failed load pushed anyway and the loop going on. Defined where the
//! original was not: a count or coordinates read from a short file start at 0 (the original's were uninitialised).
//!
//! Determinism: the original's `float` operations in order, no random draw. Nested additions wait until the current operation completes.

#![allow(clippy::unnecessary_cast)]

use std::collections::VecDeque;

use crate::units::save_prim::SaveIo;
use crate::world::outputs::{AlertChannel, PlayerAlert};

/// One event (`EEPPlayerEvent`'s members).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsPlayerEvent {
    /// `mSource` (the tile the event is about: the camera jumps there)
    pub source_x: i32,
    pub source_y: i32,
    /// `mLocation` (an attack: the attacker's tile, where the sight is shared)
    pub x: i32,
    pub y: i32,
    /// `mType`
    pub kind: i32,
    /// `mTimeRemaining` (ms)
    pub time: f32,
    /// `mTextID` (-1 none)
    pub text: i32,
    /// `mActive`
    pub active: bool,
}

impl Default for EeUnitsPlayerEvent {
    /// `Reset`: no type, no time, both locations off the map, inactive, no text.
    fn default() -> Self {
        EeUnitsPlayerEvent {
            source_x: -10000,
            source_y: -10000,
            x: -10000,
            y: -10000,
            kind: 0,
            time: 0.0,
            text: -1,
            active: false,
        }
    }
}

/// Only these three notifications have playable sound slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertSound {
    UnderAttack,
    Garrison,
    Flare,
}

pub trait EventHost {
    fn has_player(&self) -> bool;
    fn sight(&mut self, event: &EeUnitsPlayerEvent, show: bool);
    fn is_local(&mut self) -> bool;
    fn play_if_idle(&mut self, sound: AlertSound);
    fn ping(&mut self, x: i32, y: i32);
    fn stop_ping(&mut self);
    fn text(&mut self, id: i32);
}

/// The duration of an event's type (`GetDuration`).
pub fn duration(kind: i32) -> f32 {
    if kind == 2 {
        5000.0
    } else {
        15000.0
    }
}

/// The events (`EEPPlayerEventList`'s state).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerEvents {
    /// the events, the newest first, each with its serial number
    pub events: VecDeque<(u64, EeUnitsPlayerEvent)>,
    /// `mPingTimeLeft`
    pub ping: f32,
    /// `mCurrent`'s serial number
    pub current: Option<u64>,
    /// `mNextIndex`
    pub next_index: u32,
    serial: u64,
}

/// `Activate`: an attack event shares its location's sight.
fn activate<H: EventHost + ?Sized>(h: &mut H, e: &mut EeUnitsPlayerEvent) {
    if e.kind != 1 {
        return;
    }
    h.sight(e, true);
    e.active = true;
}

/// `Deactivate`: an active attack event stops sharing it (without a player, the flag only).
fn deactivate<H: EventHost + ?Sized>(h: &mut H, e: &mut EeUnitsPlayerEvent) {
    if h.has_player() {
        if e.kind != 1 || !e.active {
            return;
        }
        h.sight(e, false);
    }
    e.active = false;
}

/// `Reactivate`.
fn reactivate<H: EventHost + ?Sized>(h: &mut H, e: &mut EeUnitsPlayerEvent) {
    e.active = false;
    activate(h, e);
}

/// `Update`: the time counted down; an attack event's sight ends five seconds after it started and when it expires.
fn update<H: EventHost + ?Sized>(h: &mut H, e: &mut EeUnitsPlayerEvent, elapsed: f32) {
    if e.kind == 1 {
        let warning = duration(1) - 5000.0;
        if warning < e.time && e.time - elapsed < warning {
            deactivate(h, e);
        }
    }
    if e.time >= 0.0 {
        e.time -= elapsed;
    }
    if e.kind == 1 && e.time <= 0.0 && e.active {
        deactivate(h, e);
    }
}

impl EeUnitsPlayerEvents {
    /// `MakeEvent`: an event at `source` about `location`, reactivated, at the front; its serial number.
    fn make<H: EventHost + ?Sized>(
        &mut self,
        h: &mut H,
        source: (i32, i32),
        location: (i32, i32),
        kind: i32,
        text: i32,
    ) -> u64 {
        let mut e = EeUnitsPlayerEvent {
            source_x: source.0,
            source_y: source.1,
            x: location.0,
            y: location.1,
            kind,
            time: duration(kind),
            text,
            active: false,
        };
        reactivate(h, &mut e);
        self.serial += 1;
        self.events.push_front((self.serial, e));
        self.serial
    }

    /// `RemoveEvent`: the event at `at` dropped (deactivated first when asked and active).
    fn remove<H: EventHost + ?Sized>(&mut self, h: &mut H, at: usize, deactivate_it: bool) {
        if let Some((_, mut e)) = self.events.remove(at) {
            if deactivate_it && e.active {
                deactivate(h, &mut e);
            }
        }
    }

    /// `StopPing`: the local player's ping off.
    fn stop_ping<H: EventHost + ?Sized>(h: &mut H) {
        if h.is_local() {
            h.stop_ping();
        }
    }

    /// `Announce`: for the local player, the event's alert unless one plays, then the ping (attack, flare) or the
    /// text (garrison).
    fn announce<H: EventHost + ?Sized>(&mut self, h: &mut H, e: &EeUnitsPlayerEvent) {
        if !h.is_local() {
            return;
        }
        let sound = match e.kind {
            1 => AlertSound::UnderAttack,
            2 => AlertSound::Garrison,
            3 => AlertSound::Flare,
            _ => return,
        };
        h.play_if_idle(sound);
        if sound == AlertSound::Garrison {
            h.text(e.text);
        } else {
            h.ping(e.source_x, e.source_y);
            self.ping = if sound == AlertSound::Flare { 20000.0 } else { 10000.0 };
        }
    }

    /// `AddPlayerEvent`: an event of `kind` at `tile` about `from`. Unless `force`, the first event of the type within
    /// squared 110 tiles of `tile` is looked at after the new one is made: replaced (dropped) once it has expired,
    /// else the new one is kept silently; otherwise the new event becomes the current one and is announced.
    pub fn add<H: EventHost + ?Sized>(
        &mut self,
        h: &mut H,
        tile: (i32, i32),
        from: (i32, i32),
        kind: i32,
        text: i32,
        force: bool,
    ) {
        if self.insert(h, tile, from, kind, text, force) {
            self.announce_current(h);
        }
    }

    // A live add must finish sight before it resolves the local player.
    fn insert<H: EventHost + ?Sized>(
        &mut self,
        h: &mut H,
        tile: (i32, i32),
        from: (i32, i32),
        kind: i32,
        text: i32,
        force: bool,
    ) -> bool {
        let mut found = force;
        let mut i = 0usize;
        while !found && i < self.events.len() {
            let e = &self.events[i].1;
            found = e.kind == kind && {
                let dx = e.source_x.wrapping_sub(tile.0);
                let dy = e.source_y.wrapping_sub(tile.1);
                dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= 110
            };
            if !found {
                i += 1;
            }
        }
        let new = self.make(h, tile, from, kind, text);
        if found && !force {
            let at = i + 1;
            let (old, old_time) = (self.events[at].0, self.events[at].1.time);
            let mut removed = false;
            if old_time <= 0.0 {
                removed = true;
                self.remove(h, at, false);
            }
            if self.current == Some(old) {
                self.current = Some(new);
            }
            if !removed {
                self.next_index = 0;
                return false;
            }
        }
        self.next_index = 0;
        self.current = Some(new);
        true
    }

    fn announce_current<H: EventHost + ?Sized>(&mut self, h: &mut H) {
        Self::stop_ping(h);
        let e = self.events[0].1;
        self.announce(h, &e);
    }

    /// `TrimEvents`: expired events dropped from the back while there are more than 15.
    fn trim<H: EventHost + ?Sized>(&mut self, h: &mut H) {
        while self.events.len() > 15 {
            let (serial, e) = *self.events.back().expect("more than 15");
            if e.time > 0.0 {
                break;
            }
            if self.current == Some(serial) {
                self.current = None;
            }
            self.remove(h, self.events.len() - 1, false);
        }
    }

    /// `Clear`: every event dropped from the back, deactivated.
    pub fn clear<H: EventHost + ?Sized>(&mut self, h: &mut H) {
        while let Some(&(serial, _)) = self.events.back() {
            if self.current == Some(serial) {
                self.current = None;
            }
            self.remove(h, self.events.len() - 1, true);
        }
        self.current = None;
    }

    /// `ShowEvents` (`show`) or `HideEvents`: every event activated, or every active one deactivated.
    pub fn show<H: EventHost + ?Sized>(&mut self, h: &mut H, show: bool) {
        if !h.has_player() {
            return;
        }
        for (_, e) in self.events.iter_mut() {
            if show {
                activate(h, e);
            } else if e.active {
                deactivate(h, e);
            }
        }
    }

    /// `RepairEvents`: the active events reactivated.
    pub fn repair<H: EventHost + ?Sized>(&mut self, h: &mut H) {
        for (_, e) in self.events.iter_mut() {
            if e.active {
                reactivate(h, e);
            }
        }
    }

    /// `TickEvents`: the ping and every event counted down, then the trim.
    pub fn tick<H: EventHost + ?Sized>(&mut self, h: &mut H, elapsed: f32) {
        self.ping -= elapsed;
        if self.ping <= 0.0 {
            Self::stop_ping(h);
        }
        for (_, e) in self.events.iter_mut() {
            update(h, e, elapsed);
        }
        self.trim(h);
    }

    /// `GetNextEvent`: the current event, else the next of the 15 newest in turn (none without events).
    pub fn next_event(&mut self) -> Option<EeUnitsPlayerEvent> {
        if self.next_index >= 15 || self.next_index as usize >= self.events.len() {
            self.next_index = 0;
        }
        let event = if self.events.is_empty() {
            None
        } else if let Some(serial) = self.current.take() {
            self.events.iter().find(|(s, _)| *s == serial).map(|&(_, e)| e)
        } else {
            Some(self.events[self.next_index as usize].1)
        };
        self.next_index = self.next_index.wrapping_add(1);
        event
    }

    /// The capture's digest (PLST): FNV-1a 64 of the count, each event's members as words, the current event's index
    /// (-1 none), the next index and the ping.
    pub fn digest(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut word = |w: u32| {
            for b in w.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        };
        word(self.events.len() as u32);
        let mut current: i32 = if self.current.is_none() { -1 } else { -2 };
        for (i, (serial, e)) in self.events.iter().enumerate() {
            if Some(*serial) == self.current {
                current = i as i32;
            }
            for w in [e.source_x, e.source_y, e.x, e.y, e.kind] {
                word(w as u32);
            }
            word(e.time.to_bits());
            word(e.text as u32);
            word(u32::from(e.active));
        }
        word(current as u32);
        word(self.next_index as u32);
        word(self.ping.to_bits());
        h
    }
}

/// `EEPPlayerEvent::Load`: the source, type, time, flag, location and text, each read stopping at the first error.
fn load_event(e: &mut EeUnitsPlayerEvent, prim: &mut impl SaveIo) -> i32 {
    let (mut x, mut y): (i32, i32) = (0, 0);
    let mut r = prim.read_long(&mut x);
    if r != 0 {
        return r;
    }
    r = prim.read_long(&mut y);
    (e.source_x, e.source_y) = (x, y);
    if r != 0 {
        return r;
    }
    r = prim.read_long(&mut e.kind);
    if r != 0 {
        return r;
    }
    r = prim.read_float(&mut e.time);
    if r != 0 {
        return r;
    }
    r = prim.read_bool(&mut e.active);
    if r != 0 {
        return r;
    }
    r = prim.read_long(&mut x);
    if r != 0 {
        return r;
    }
    r = prim.read_long(&mut y);
    (e.x, e.y) = (x, y);
    if r == 0 {
        r = prim.read_long(&mut e.text);
    }
    r
}

/// `EEPPlayerEventList::Load`: the count, then each event (pushed at the back whatever its load gave).
pub fn load(list: &mut EeUnitsPlayerEvents, prim: &mut impl SaveIo) -> i32 {
    let mut count = 0;
    let r = prim.read_ulong(&mut count);
    if r == 0 {
        for _ in 0..count {
            let mut e = EeUnitsPlayerEvent::default();
            load_event(&mut e, prim);
            list.serial += 1;
            list.events.push_back((list.serial, e));
        }
    }
    r
}

/// `EEPPlayerEventList::Save`: the count, then each event's words until a write fails.
pub fn save(list: &EeUnitsPlayerEvents, prim: &mut impl SaveIo) -> i32 {
    let mut r = prim.write_ulong(list.events.len() as u32);
    for (_, e) in &list.events {
        if r != 0 {
            break;
        }
        r = prim.write_long(e.source_x);
        if r == 0 {
            r = prim.write_long(e.source_y);
        }
        if r == 0 {
            r = prim.write_long(e.kind);
        }
        if r == 0 {
            r = prim.write_float(e.time);
        }
        if r == 0 {
            r = prim.write_bool(e.active);
        }
        if r == 0 {
            r = prim.write_long(e.x);
        }
        if r == 0 {
            r = prim.write_long(e.y);
        }
        if r == 0 {
            r = prim.write_long(e.text);
        }
    }
    r
}

/// The list retains its playback identity while outside the world during delivery.
#[derive(Debug, Default)]
pub struct EeUnitsPlayerEventList {
    pub events: Option<Box<EeUnitsPlayerEvents>>,
    channel: Option<AlertChannel>,
    /// Set on the World's placeholder while the list itself is out of the World: the adds made
    /// meanwhile, made on the list once it is back (in order).
    pub deferred: Option<Vec<DeferredAdd>>,
}

/// An add made while the player's list was out of the World ([`EeUnitsPlayerEventList::deferred`]).
#[derive(Debug, Clone, Copy)]
pub struct DeferredAdd {
    tile: (i32, i32),
    from: (i32, i32),
    kind: i32,
    player: u64,
    text: i32,
    force: bool,
}

use crate::world::game_hooks::GameWorld;

/// Alerts whose destination is the current owner and tile of a unit.
pub(super) enum UnitAlert {
    Text(i32),
    Attack(u64),
    Conversion(u64),
}

impl UnitAlert {
    fn prepare(self, world: &crate::World, unit: &crate::world::Unit) -> Option<DeferredAdd> {
        let coords = |u: &crate::world::Unit| (u.rts.mTileX, u.rts.mTileY);
        let tile = coords(unit);
        let (from, kind, text) = match self {
            Self::Text(text) => ((-10000, -10000), 2, text),
            // Conversion warnings use the converter's actual tile, even
            // when a coordinate is negative.
            Self::Conversion(converter) => (coords(world.units().get_by_handle(converter)?), 1, -1),
            Self::Attack(attacker) => {
                if i64::from(tile.0) == crate::units::eu_body::OFF_MAP {
                    return None;
                }
                let other = world.units().get_by_handle(attacker);
                let owner = other
                    .filter(|o| o.rts.mTileNode.is_some())
                    .and_then(|o| world.units().get(o.unit.mComplexUnit?))
                    .and_then(|cx| world.units().get(cx.complex.mOwner?));
                let source = owner.and_then(|o| world.units().get(o.complex.mContainer?)).or(owner).or(other);
                (crate::units::eu_hit::event_origin(tile, source.map(coords)), 1, -1)
            }
        };
        let player = crate::units::rec::player_handle_in(world, unit.rts.mPlayer);
        Some(DeferredAdd { tile, from, kind, player, text, force: false })
    }

    /// Resolve the source and reserve its owner's list in one operation.
    /// Reentrant alerts are queued on the same placeholder as direct adds.
    fn begin(self, world: &mut crate::World, handle: u64) -> Option<(ListAccess, DeferredAdd)> {
        let unit = crate::units::rec::unit_in(world, handle)?;
        let owner = unit.rts.mPlayer?;
        let add = self.prepare(world, unit)?;
        let access = ListAccess::take(world.player_mut(owner)?, Some(add))?;
        Some((access, add))
    }

    #[cfg(not(test))]
    pub(super) fn post(self, session: &dyn GameWorld, unit: u64) {
        if unit != 0 {
            Delivery::Unit(PostAlert { alert: self, unit, damage: None }).run(session);
        }
    }
}

/// AI reactions can reenter gameplay before attack credit and the alert.
/// Ordinary players have no intervening callbacks.
#[cfg(not(test))]
pub(super) fn post_attack(session: &dyn GameWorld, unit: u64, attacker: u64, hit: (u32, i32)) {
    let recipient = super::player_kind::damage_taken(session, unit, hit);
    let damage = Some(Damage { recipient, attacker: hit.0, amount: hit.1 });
    if unit != 0 {
        Delivery::Unit(PostAlert { alert: UnitAlert::Attack(attacker), unit, damage }).run(session);
    }
}

#[cfg(not(test))]
struct Damage {
    recipient: Option<u64>,
    attacker: u32,
    amount: i32,
}

#[cfg(not(test))]
struct PostAlert {
    damage: Option<Damage>,
    alert: UnitAlert,
    unit: u64,
}

type ReservedEvent = (ListAccess, DeferredAdd);

#[cfg(not(test))]
impl PostAlert {
    fn reserve(self, world: &mut crate::World) -> Option<ReservedEvent> {
        if let Some(Damage { recipient, attacker, amount }) = self.damage {
            if let Some(player) = recipient {
                super::player_body::record_damage(world, player, attacker as usize, amount);
            }
            if let Some(id) = u8::try_from(attacker).ok().filter(|&id| id != 0).and_then(crate::ids::PlayerId::new) {
                crate::ai::units_bind::on_dealt_in(world, id, amount, self.unit);
            }
        }
        self.alert.begin(world, self.unit)
    }
}

fn flare_allies(world: &crate::World, sender: u64) -> Vec<u64> {
    use super::player_lists::{with_player_lists_in, PlayerList};
    with_player_lists_in(world, sender, |lists| lists[PlayerList::Allies].clone()).unwrap_or_default()
}

/// The simulation harness sends only the AI notifications. There are no
/// visual callbacks to release the borrow for in this path.
pub fn notify_flare(world: &mut crate::World, sender: u64, tile: (i32, i32)) -> usize {
    let allies = flare_allies(world, sender);
    for &player in &allies {
        crate::ai::units_events::receive_flare(world, player, sender, tile);
    }
    allies.len()
}

struct Flare {
    sender: u64,
    tile: (i32, i32),
    allies: Option<std::vec::IntoIter<u64>>,
    notify: Option<u64>,
}

impl Flare {
    fn reserve(mut self, world: &mut crate::World) -> (Option<ReservedEvent>, Option<Self>) {
        loop {
            // Notify even when the event list was absent or already busy.
            if let Some(ally) = self.notify.take() {
                crate::ai::units_events::receive_flare(world, ally, self.sender, self.tile);
            }
            let player = if let Some(allies) = &mut self.allies {
                let Some(ally) = allies.next() else { return (None, None) };
                self.notify = Some(ally);
                ally
            } else {
                self.allies = Some(flare_allies(world, self.sender).into_iter());
                self.sender
            };
            let add = DeferredAdd { tile: self.tile, from: (-10000, -10000), kind: 3, player, text: -1, force: true };
            if let Some(access) = world.player_by_handle_mut(player).and_then(|pl| ListAccess::take(pl, Some(add))) {
                let more =
                    self.notify.is_some() || self.allies.as_ref().is_some_and(|list| !list.as_slice().is_empty());
                return (Some((access, add)), more.then_some(self));
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Sight {
    tile: [i32; 2],
    show: bool,
}

struct SightCall {
    player: u64,
    sight: Sight,
    source: Option<(u64, crate::world::view::WorldPublication)>,
    display: Option<crate::app::minimap::SightDisplay>,
}

impl Sight {
    // Read the viewer and the published map anew for every sight change.
    fn prepare(self, world: &crate::World, player: u64) -> SightCall {
        let view = crate::world::WorldView::from_world(world);
        let local = view.and_then(|w| w.current_player()).map(|p| p.handle());
        let shared = local.is_some_and(|owner| owner == player || allied_sight(world, owner, player));
        let [x, y] = self.tile;
        // A published world without a tile still captures a null tile.
        let source = view.map(|w| {
            let tile = w.map().and_then(|m| m.tile(x.into(), y.into())).map_or(0, |t| t.handle());
            (tile, crate::world::view::WorldPublication::from_world(world))
        });
        SightCall {
            player,
            sight: self,
            source,
            display: shared.then(|| crate::app::minimap::SightDisplay::new(world)),
        }
    }

    fn finish(self, world: &mut crate::World) {
        super::tile_sight_host::terrain_sight(world, super::rec::MapSource::Published, self.tile, self.show);
    }
}

impl SightCall {
    fn deliver(self, session: &dyn GameWorld) {
        #[cfg(test)]
        let _ = (session, self.player, self.sight, self.source, self.display);
        #[cfg(not(test))]
        if let Some((tile, publication)) = self.source {
            use crate::units::tile_sight_host::{player_change, OwnedGame};
            let token = publication.read_for(session);
            let Sight { tile: coords, show } = self.sight;
            player_change(&mut OwnedGame { owner: session, token: &token }, self.player, tile, coords, true, show);
            if let Some(display) = self.display {
                crate::app::minimap::live::count_cell(&display, token.view(), coords[0], coords[1], show);
            }
        }
    }
}

// Keep the list detached until every sight call and presentation output
// has been delivered. Both can cause reentrant additions to this list.
struct LiveEvents<'a> {
    world: &'a crate::World,
    player: u64,
    channel: Option<AlertChannel>,
    effects: &'a mut VecDeque<Effect>,
}

impl EventHost for LiveEvents<'_> {
    fn has_player(&self) -> bool {
        self.player != 0
    }
    fn sight(&mut self, e: &EeUnitsPlayerEvent, show: bool) {
        self.effects.push_back(Effect::Sight(Sight { tile: [e.x, e.y], show }));
    }
    fn is_local(&mut self) -> bool {
        super::player_units::Roster::Current.resolve(self.world) == self.player
    }
    fn play_if_idle(&mut self, sound: AlertSound) {
        if let Some(channel) = self.channel {
            self.effects.push_back(Effect::Alert(PlayerAlert::PlayIfIdle { channel, sound }));
        }
    }
    fn ping(&mut self, x: i32, y: i32) {
        self.effects.push_back(Effect::Alert(PlayerAlert::Ping { x, y }));
    }
    fn stop_ping(&mut self) {
        self.effects.push_back(Effect::Alert(PlayerAlert::StopPing));
    }
    fn text(&mut self, id: i32) {
        self.effects.push_back(Effect::Alert(PlayerAlert::Text(id)));
    }
}

/// Both players must share sight and neither may be at war with the other.
fn allied_sight(world: &crate::World, local: u64, player: u64) -> bool {
    let placed = |handle| world.player_id_of_addr(handle as usize).and_then(|id| world.player(id));
    let (Some(l), Some(p)) = (placed(local), placed(player)) else { return false };
    l.saved.mEnemies[p.raw_id() as usize] == 0
        && p.saved.mEnemies[l.raw_id() as usize] == 0
        && l.saved.mSharedLOS
        && p.saved.mSharedLOS
}

impl EeUnitsPlayerEventList {
    pub fn new(world: &mut crate::World) -> Self {
        Self { events: Some(Box::default()), channel: Some(world.open_alerts()), deferred: None }
    }
    pub fn shutdown(&mut self, world: &mut crate::World) {
        self.events = None;
        if let Some(channel) = self.channel.take() {
            world.player_alert(PlayerAlert::Close(channel));
        }
    }
}

/// Only additions may succeed while the player's list is out. Distinguish
/// queued work from a missing list so it never runs twice.
enum ListAccess {
    Queued,
    Owned { owner: u64, list: EeUnitsPlayerEventList },
}

impl ListAccess {
    fn take(pl: &mut crate::world::Player, add: Option<DeferredAdd>) -> Option<Self> {
        if let Some(queue) = pl.events.deferred.as_mut() {
            queue.push(add?);
            return Some(Self::Queued);
        }
        pl.events.events.as_ref()?;
        let list = std::mem::take(&mut pl.events);
        // A teardown during delivery must still close this channel.
        pl.events.channel = list.channel;
        pl.events.deferred = Some(Vec::new());
        Some(Self::Owned { owner: pl.as_handle(), list })
    }
}

enum Edit {
    Add(DeferredAdd),
    Clear(u64),
    #[cfg(not(test))]
    Show(bool),
    #[cfg(not(test))]
    Repair,
    Tick(f32),
}

enum Delivery {
    #[cfg(not(test))]
    Unit(PostAlert),
    Flare(Flare),
    Build {
        player: u64,
        target: u64,
        repair: bool,
    },
    Player(u64, Edit),
    Detached(ListAccess, u64),
}

impl Delivery {
    fn reserve(self, world: &mut crate::World, next: &mut Option<Self>) -> Option<(ListAccess, Edit)> {
        let event = match self {
            Self::Build { player, target, repair } => {
                let tile = world.units().get_by_handle(target).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
                let text = if repair { 0x7c42 } else { 0x273a };
                let add = DeferredAdd { tile, from: (-10000, -10000), kind: 2, player, text, force: false };
                let access = super::player::with_player_mut_in(world, player, |pl| ListAccess::take(pl, Some(add)))??;
                Some((access, add))
            }
            Self::Player(owner, edit) => {
                let add = match &edit {
                    Edit::Add(add) => Some(*add),
                    _ => None,
                };
                let access = super::player::with_player_mut_in(world, owner, |pl| ListAccess::take(pl, add))??;
                return Some((access, edit));
            }
            Self::Detached(access, player) => return Some((access, Edit::Clear(player))),
            #[cfg(not(test))]
            Self::Unit(post) => post.reserve(world),
            Self::Flare(flare) => {
                let (event, remaining) = flare.reserve(world);
                *next = remaining.map(Self::Flare);
                event
            }
        };
        event.map(|(access, add)| (access, Edit::Add(add)))
    }

    fn run(self, session: &dyn GameWorld) -> Option<()> {
        let mut batch = EventBatch { next: Some(self), ..EventBatch::default() };
        while let Some(call) = session.update(|world| batch.advance(world)) {
            call.deliver(session);
        }
        batch.accepted
    }
}

struct Active {
    owner: u64,
    player: u64,
    list: EeUnitsPlayerEventList,
}

enum Effect {
    Sight(Sight),
    Alert(PlayerAlert),
    StartAnnouncement,
    Announce,
}

/// An alert has already been published by the edit. Sight changes also
/// require a live callback before resuming terrain and event processing.
#[must_use]
pub struct EventBoundary(Option<SightCall>);

impl EventBoundary {
    pub fn deliver(self, session: &dyn GameWorld) {
        if let Some(call) = self.0 {
            call.deliver(session);
        }
    }
}

#[derive(Default)]
pub struct EventBatch {
    next: Option<Delivery>,
    accepted: Option<()>,
    active: Option<Active>,
    effects: VecDeque<Effect>,
    terrain: Option<Sight>,
    deferred: Vec<(u64, DeferredAdd)>,
}

impl EventBatch {
    /// Show the sender's flare, then show and notify allies in list order.
    pub fn flare(sender: u64, tile: (i32, i32)) -> Self {
        let flare = Flare { sender, tile, allies: None, notify: None };
        Self { next: Some(Delivery::Flare(flare)), ..Self::default() }
    }

    pub fn message(player: u64, tile: (i32, i32), text: i32) -> Self {
        let add = DeferredAdd { tile, from: (-10000, -10000), kind: 2, player, text, force: false };
        Self { next: Some(Delivery::Player(player, Edit::Add(add))), ..Self::default() }
    }

    pub(super) fn tick(player: u64, elapsed: f32) -> Self {
        Self { next: Some(Delivery::Player(player, Edit::Tick(elapsed))), ..Self::default() }
    }

    // Advance until a callback needs to run. A reentrant add sees the
    // placeholder and is delivered before the next ally, in insertion order.
    pub fn advance(&mut self, world: &mut crate::World) -> Option<EventBoundary> {
        // Sight and minimap work precede terrain, which the next capture reads.
        if let Some(previous) = self.terrain.take() {
            previous.finish(world);
        }
        loop {
            if let Some(Active { player, list, .. }) = &mut self.active {
                while let Some(effect) = self.effects.pop_front() {
                    let mut host =
                        LiveEvents { world, player: *player, channel: list.channel, effects: &mut self.effects };
                    match effect {
                        Effect::Sight(change) => {
                            let call = change.prepare(world, *player);
                            self.terrain = call.display.is_some().then_some(change);
                            return Some(EventBoundary(Some(call)));
                        }
                        Effect::Alert(alert) => {
                            world.player_alert(alert);
                            return Some(EventBoundary(None));
                        }
                        Effect::StartAnnouncement => {
                            EeUnitsPlayerEvents::stop_ping(&mut host);
                            // StopPing may change the current viewer before announce.
                            self.effects.push_back(Effect::Announce);
                        }
                        Effect::Announce => {
                            let events = list.events.as_mut().expect("reserved events");
                            let e = events.events[0].1;
                            events.announce(&mut host, &e);
                        }
                    }
                }
            }
            if let Some(Active { owner, list, .. }) = self.active.take() {
                if let Some(pl) = world.player_by_handle_mut(owner) {
                    // A callback may have closed or replaced the list.
                    if pl.events.channel == list.channel {
                        if let Some(queued) = pl.events.deferred.take() {
                            self.deferred.extend(queued.into_iter().rev().map(|add| (owner, add)));
                        }
                        pl.events = list;
                    }
                }
            }
            let work = match self.deferred.pop() {
                Some((owner, add)) => Delivery::Player(owner, Edit::Add(add)),
                None => self.next.take()?,
            };
            let Some((access, edit)) = work.reserve(world, &mut self.next) else { continue };
            self.accepted = Some(());
            let ListAccess::Owned { owner, mut list } = access else { continue };
            let player = match &edit {
                Edit::Add(add) => add.player,
                Edit::Clear(player) => *player,
                _ => owner,
            };
            let mut host = LiveEvents { world, player, channel: list.channel, effects: &mut self.effects };
            let events = list.events.as_mut().expect("reserved events");
            match edit {
                Edit::Add(add) => {
                    if events.insert(&mut host, add.tile, add.from, add.kind, add.text, add.force) {
                        self.effects.push_back(Effect::StartAnnouncement);
                    }
                }
                Edit::Clear(_) => events.clear(&mut host),
                #[cfg(not(test))]
                Edit::Show(show) => events.show(&mut host, show),
                #[cfg(not(test))]
                Edit::Repair => events.repair(&mut host),
                Edit::Tick(elapsed) => events.tick(&mut host, elapsed),
            }
            self.active = Some(Active { owner, player, list });
        }
    }
}

/// Detach during the player edit, then release the borrow before clearing alerts.
pub(super) struct PendingClear(ListAccess);

impl PendingClear {
    pub(super) fn take(player: &mut crate::world::Player) -> Option<Self> {
        ListAccess::take(player, None).map(Self)
    }
    pub(super) fn run(self, session: &dyn GameWorld, player: u64) {
        Delivery::Detached(self.0, player).run(session);
    }
}

pub(crate) fn clear(owner: &dyn GameWorld, p: u64, owned: bool) -> Option<()> {
    Delivery::Player(p, Edit::Clear(if owned { p } else { 0 })).run(owner)
}

#[cfg(not(test))]
pub(crate) fn show(owner: &dyn GameWorld, p: u64, show: bool) {
    Delivery::Player(p, Edit::Show(show)).run(owner);
}

#[cfg(not(test))]
pub(crate) fn repair(owner: &dyn GameWorld, p: u64) {
    Delivery::Player(p, Edit::Repair).run(owner);
}

/// A construction or repair event belongs to the builder's player even
/// when the target is owned by an ally. Resolve its tile when reserving the list.
pub(super) fn post_build(session: &dyn GameWorld, player: u64, target: u64, repair: bool) {
    Delivery::Build { player, target, repair }.run(session);
}

/// Add an event to the player's list, with no source location.
pub fn player_add(
    owner: &dyn GameWorld,
    p: u64,
    tile: (i32, i32),
    kind: i32,
    player: u64,
    text: i32,
    force: bool,
) -> Option<()> {
    Delivery::Player(p, Edit::Add(DeferredAdd { tile, from: (-10000, -10000), kind, player, text, force })).run(owner)
}

/// Add a unit event on its own player's list.
pub fn player_add_from(
    session: &dyn GameWorld,
    p: u64,
    tile: (i32, i32),
    from: (i32, i32),
    kind: i32,
    text: i32,
) -> Option<()> {
    Delivery::Player(p, Edit::Add(DeferredAdd { tile, from, kind, player: p, text, force: false })).run(session)
}

/// `GetNextEvent`'s source tile, or `None` without an event.
pub fn ee_units_events_next(events: &mut EeUnitsPlayerEvents) -> Option<(i32, i32)> {
    events.next_event().map(|e| (e.source_x, e.source_y))
}

pub fn ee_units_events_file(list: &mut EeUnitsPlayerEventList, prim: &mut impl SaveIo, save_it: bool) -> i32 {
    list.events.as_deref_mut().map_or(0, |events| if save_it { save(events, prim) } else { load(events, prim) })
}

/// TEST ONLY: the capture's digest of the list ([`EeUnitsPlayerEvents::digest`]).
pub fn ee_units_events_digest(events: &EeUnitsPlayerEvents) -> u64 {
    events.digest()
}

#[cfg(test)]
#[path = "player_events_tests.rs"]
mod tests;
