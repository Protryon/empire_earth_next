use super::*;
use crate::ids::PlayerHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alert {
    Show(i32, i32),
    Hide(i32, i32),
    Local,
    StopPing,
    Playing,
    Play(AlertSound),
    Ping(i32, i32),
    Text(i32),
}

struct Log {
    player: bool,
    local: bool,
    playing: bool,
    ops: Vec<Alert>,
}

impl Log {
    fn new() -> Self {
        Log { player: true, local: true, playing: false, ops: Vec::new() }
    }
}

impl EventHost for Log {
    fn has_player(&self) -> bool {
        self.player
    }
    fn sight(&mut self, e: &EeUnitsPlayerEvent, show: bool) {
        self.ops.push(if show { Alert::Show(e.x, e.y) } else { Alert::Hide(e.x, e.y) });
    }
    fn is_local(&mut self) -> bool {
        self.ops.push(Alert::Local);
        self.local
    }
    fn play_if_idle(&mut self, sound: AlertSound) {
        self.ops.push(Alert::Playing);
        if !self.playing {
            self.ops.push(Alert::Play(sound));
        }
    }
    fn ping(&mut self, x: i32, y: i32) {
        self.ops.push(Alert::Ping(x, y));
    }
    fn stop_ping(&mut self) {
        self.ops.push(Alert::StopPing);
    }
    fn text(&mut self, id: i32) {
        self.ops.push(Alert::Text(id));
    }
}

const NONE: (i32, i32) = (-10000, -10000);

#[test]
fn an_attack_shares_its_location_and_is_announced_with_a_ping() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    l.add(&mut h, (10, 10), (12, 13), 1, -1, false);
    assert_eq!(
        h.ops,
        [
            Alert::Show(12, 13),
            Alert::Local,
            Alert::StopPing,
            Alert::Local,
            Alert::Playing,
            Alert::Play(AlertSound::UnderAttack),
            Alert::Ping(10, 10)
        ]
    );
    assert!(l.events[0].1.active);
    assert_eq!(l.events[0].1.time, 15000.0);
    assert_eq!(l.ping, 10000.0);
    assert_eq!(l.current, Some(l.events[0].0));
}

#[test]
fn a_garrison_message_shows_its_text_and_a_flare_pings_longer_without_a_sound_while_one_plays() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    h.playing = true;
    l.add(&mut h, (1, 1), NONE, 2, 0x274e, false);
    assert_eq!(*h.ops.last().unwrap(), Alert::Text(0x274e));
    assert!(!h.ops.iter().any(|event| matches!(event, Alert::Play(_))));
    assert_eq!(l.events[0].1.time, 5000.0);
    l.add(&mut h, (50, 50), NONE, 3, -1, true);
    assert_eq!(l.ping, 20000.0);
    // not the local player: nothing announced
    let mut other = Log::new();
    other.local = false;
    l.add(&mut other, (90, 90), NONE, 3, -1, true);
    assert_eq!(other.ops, [Alert::Local, Alert::Local]);
}

#[test]
fn a_nearby_event_of_the_type_keeps_the_new_one_silently_until_it_has_expired() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    l.add(&mut h, (10, 10), NONE, 2, 5, false);
    h.ops.clear();
    // within squared 110 (7, 7 away: 98): made, the old one still running
    l.add(&mut h, (17, 17), NONE, 2, 6, false);
    assert_eq!(l.events.len(), 2);
    assert!(h.ops.is_empty(), "a type 2 event makes no world call and the fold announces nothing");
    // the old one was the current one: the new one is
    assert_eq!(l.current, Some(l.events[0].0));
    // the nearest match (the newest, at the same tile) expired: dropped, the new one current and announced
    l.events[0].1.time = 0.0;
    l.add(&mut h, (17, 17), NONE, 2, 7, false);
    assert_eq!(l.events.len(), 2);
    assert_eq!(l.events[0].1.text, 7);
    assert_eq!(l.current, Some(l.events[0].0));
    assert_eq!(*h.ops.last().unwrap(), Alert::Text(7));
    // further than squared 110: a new event (8, 7 away: 113)
    l.add(&mut h, (25, 24), NONE, 2, 8, false);
    assert_eq!(l.events.len(), 3);
}

#[test]
fn an_attack_event_stops_sharing_five_seconds_in_and_at_its_end() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    l.add(&mut h, (1, 1), (2, 2), 1, -1, true);
    h.ops.clear();
    l.tick(&mut h, 4000.0);
    assert!(l.events[0].1.active);
    l.tick(&mut h, 1500.0);
    assert!(!l.events[0].1.active);
    assert!(h.ops.contains(&Alert::Hide(2, 2)));
    assert_eq!(l.events[0].1.time, 9500.0);
    assert!(!h.ops.contains(&Alert::StopPing));
    // the ping runs out (10 s): the local ping off
    l.tick(&mut h, 5000.0);
    assert!(h.ops.contains(&Alert::StopPing));
}

#[test]
fn expired_events_past_fifteen_are_trimmed_from_the_back() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    for i in 0..18 {
        l.add(&mut h, (i * 100, 0), NONE, 3, -1, true);
    }
    l.events[17].1.time = -1.0;
    l.events[16].1.time = -1.0;
    l.events[14].1.time = -1.0;
    l.tick(&mut h, 0.0);
    // 17 and 16 dropped, 15 still running stops the trim
    assert_eq!(l.events.len(), 16);
}

#[test]
fn the_next_event_is_the_current_one_then_the_newest_in_turn() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    assert_eq!(l.next_event(), None);
    l.add(&mut h, (1, 0), NONE, 3, -1, true);
    l.add(&mut h, (2, 0), NONE, 3, -1, true);
    l.add(&mut h, (3, 0), NONE, 3, -1, true);
    // the current (the newest), then index 1, 2, then 0 again
    let order: Vec<i32> = (0..4).map(|_| l.next_event().unwrap().source_x).collect();
    assert_eq!(order, [3, 2, 1, 3]);
    assert_eq!(l.current, None);
}

#[test]
fn hide_show_clear_and_repair() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    l.add(&mut h, (1, 1), (5, 5), 1, -1, true);
    l.add(&mut h, (2, 2), NONE, 2, -1, true);
    h.ops.clear();
    l.show(&mut h, false);
    assert_eq!(h.ops, [Alert::Hide(5, 5)]);
    l.show(&mut h, true);
    assert_eq!(h.ops, [Alert::Hide(5, 5), Alert::Show(5, 5)]);
    l.repair(&mut h);
    assert_eq!(h.ops.len(), 3);
    // the destructor's clear has no player: the events dropped, no world call
    let mut none = Log::new();
    none.player = false;
    l.clear(&mut none);
    assert!(l.events.is_empty() && none.ops.is_empty() && l.current.is_none());
}

/// A file of words (as player_stats_tests.rs).
use crate::units::save_prim::WordFile as File;
#[test]
fn a_save_loads_back_equal() {
    let mut l = EeUnitsPlayerEvents::default();
    let mut h = Log::new();
    l.add(&mut h, (1, 2), (3, 4), 1, -1, true);
    l.add(&mut h, (5, 6), NONE, 2, 77, true);
    let mut f = File::default();
    assert_eq!(save(&l, &mut f), 0);
    assert_eq!(f.words.len(), 1 + 2 * 8);
    let mut m = EeUnitsPlayerEvents::default();
    assert_eq!(load(&mut m, &mut f), 0);
    let a: Vec<_> = l.events.iter().map(|x| x.1).collect();
    let b: Vec<_> = m.events.iter().map(|x| x.1).collect();
    assert_eq!(a, b);
    // a short file: the event pushed with what was read
    let mut g = File { words: vec![1, 9, 8, 1], at: 0 };
    let mut n = EeUnitsPlayerEvents::default();
    assert_eq!(load(&mut n, &mut g), 0);
    assert_eq!(n.events[0].1, EeUnitsPlayerEvent { source_x: 9, source_y: 8, kind: 1, ..Default::default() });
}

#[test]
fn the_digest_follows_the_captures_words() {
    let mut l = EeUnitsPlayerEvents::default();
    let empty = l.digest();
    let mut h = Log::new();
    l.add(&mut h, (1, 2), NONE, 3, -1, true);
    assert_ne!(l.digest(), empty);
    // an empty list: the count 0, the current -1, the index 0, the ping 0.0
    let mut x: u64 = 0xcbf29ce484222325;
    for w in [0u32, u32::MAX, 0, 0] {
        for b in w.to_le_bytes() {
            x = (x ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    assert_eq!(empty, x);
}

fn drive(owner: &dyn GameWorld, mut batch: EventBatch, sim_world: &mut crate::World) -> Option<()> {
    while let Some(boundary) = {
        let world = &mut *sim_world;
        batch.advance(world)
    } {
        boundary.deliver(owner, sim_world);
    }
    batch.accepted
}

fn addition(owner: u64, add: DeferredAdd) -> EventBatch {
    EventBatch {
        next: Some(Delivery::Player(PlayerHandle::from_u64(owner).unwrap(), Edit::Add(add))),
        ..EventBatch::default()
    }
}

/// Emulate the game boundary. The ping can trigger another alert only after
/// the world lock is released, while the original list is still checked out.
#[derive(Default)]
struct AddingOwner {
    world: std::sync::Mutex<crate::World>,
    log: std::sync::Mutex<Vec<PlayerAlert>>,
}

impl GameWorld for AddingOwner {
    fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        f(&self.world.try_lock().expect("nested alert read"));
    }

    fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        let mut world = self.world.try_lock().expect("nested alert write");
        f(&mut world);
        self.observe_phase(&mut world);
    }
    fn observe_phase(&self, sim_world: &mut crate::World) {
        let outputs = sim_world.take_outputs().unwrap_or_default();
        for output in outputs {
            let crate::world::outputs::Output::PlayerAlert(alert) = output else { panic!("unexpected output") };
            self.log.lock().unwrap().push(alert);
            if let PlayerAlert::Ping { x: 40, y: 40 } = alert {
                let owner: &dyn GameWorld = self;
                let slot = crate::ids::PlayerId::new(1).unwrap();
                let player = sim_world.player_handle(slot);
                for tile in [(80, 80), (120, 120)] {
                    drive(
                        owner,
                        addition(
                            player,
                            DeferredAdd {
                                local: None,
                                tile,
                                from: NONE,
                                kind: 3,
                                player: PlayerHandle::from_u64(player).unwrap(),
                                text: -1,
                                force: false,
                            },
                        ),
                        sim_world,
                    )
                    .expect("a live player");
                }
                assert_eq!(
                    sim_world.player(slot).unwrap().events.deferred.as_ref().map(Vec::len),
                    Some(2),
                    "the nested events are pending while the list is out"
                );
            }
        }
    }
}

/// An event added by a host call made inside an operation on the player's own list (here another add, whose host
/// calls are the same as a tick's) lands on the list once the operation is done; it was dropped while the list was
/// out of the World. Runs through the World lock.
#[test]
fn an_event_added_during_the_lists_own_operation_is_kept() {
    let session = AddingOwner::default();
    let owner: &dyn GameWorld = &session;
    let (p, channel) = owner.update(|w| {
        let mut pl = Box::new(crate::world::player::Player::new());
        pl.events = EeUnitsPlayerEventList::new(w);
        let result = (w.name_player(&mut pl), pl.events.channel.unwrap());
        w.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
        result
    });
    // Unpublished worlds have no current viewer, so the outer alert is marked
    // as the viewer's own. Its nested add still looks the viewer up.
    let local = |tile| {
        addition(
            p.raw_u64(),
            DeferredAdd { local: Some(true), tile, from: NONE, kind: 3, player: p, text: -1, force: false },
        )
    };
    owner.update(|sim_world| drive(owner, local((1, 1)), sim_world)).unwrap();
    let tiles = || {
        owner.inspect(|world| {
            crate::units::player::with_player_in(world, p, |pl| {
                pl.events
                    .events
                    .as_ref()
                    .map(|l| l.events.iter().map(|(_, e)| (e.source_x, e.source_y)).collect::<Vec<_>>())
            })
            .flatten()
            .unwrap_or_default()
        })
    };
    assert_eq!(tiles(), [(1, 1)]);
    owner.update(|sim_world| drive(owner, local((40, 40)), sim_world)).unwrap();
    assert_eq!(tiles(), [(120, 120), (80, 80), (40, 40), (1, 1)]);
    // the list's own operations run with the list out of the World as well
    let pending = owner.update(|world| EventBatch::reset(world.player_by_handle_mut(p).unwrap())).unwrap();
    assert!(
        owner.update(|sim_world| drive(owner, EventBatch::clear(p, true), sim_world)).is_none(),
        "a second clear cannot reserve the detached list"
    );
    owner.update(|sim_world| drive(owner, pending, sim_world)).unwrap();
    assert_eq!(tiles(), []);
    assert!(owner
        .inspect(|world| crate::units::player::with_player_in(world, p, |pl| pl.events.deferred.is_none()))
        .unwrap());
    let mut player = owner.update(|w| w.take_player_by_addr(p.raw())).unwrap();
    owner.update(|world| player.events.shutdown(world));
    assert!(player.events.events.is_none());
    assert!(player.events.channel.is_none());
    owner.update(|world| player.events.shutdown(world));
    assert_eq!(
        session.log.into_inner().unwrap(),
        [
            PlayerAlert::Open(channel),
            PlayerAlert::StopPing,
            PlayerAlert::PlayIfIdle { channel, sound: AlertSound::Flare },
            PlayerAlert::Ping { x: 1, y: 1 },
            PlayerAlert::StopPing,
            PlayerAlert::PlayIfIdle { channel, sound: AlertSound::Flare },
            PlayerAlert::Ping { x: 40, y: 40 },
            PlayerAlert::Close(channel),
        ]
    );
}

#[test]
fn alert_outputs_release_individually_and_cannot_replace_a_new_channel() {
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.events = EeUnitsPlayerEventList::new(&mut world);
    let channel = player.events.channel.unwrap();
    let owner = world.register_unplaced_player(player);
    assert!(world.take_outputs().is_some());
    let add =
        DeferredAdd { local: Some(true), tile: (1, 2), from: NONE, kind: 3, player: owner, text: -1, force: true };
    let mut batch = EventBatch { next: Some(Delivery::Player(owner, Edit::Add(add))), ..EventBatch::default() };
    for alert in [
        PlayerAlert::StopPing,
        PlayerAlert::PlayIfIdle { channel, sound: AlertSound::Flare },
        PlayerAlert::Ping { x: 1, y: 2 },
    ] {
        assert!(matches!(batch.advance(&mut world), Some(EventBoundary(None))));
        assert_eq!(world.take_outputs().unwrap(), [Output::PlayerAlert(alert)]);
        assert!(world.player_by_handle(owner).unwrap().events.deferred.is_some());
    }
    let replacement = EeUnitsPlayerEventList::new(&mut world);
    let new_channel = replacement.channel;
    world.player_by_handle_mut(owner).unwrap().events = replacement;
    assert!(batch.advance(&mut world).is_none());
    let list = &world.player_by_handle(owner).unwrap().events;
    assert_eq!(list.channel, new_channel);
    assert!(list.events.as_ref().unwrap().events.is_empty());
}

#[test]
fn clearing_a_session_retires_its_channels_without_recycling_them() {
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.events = EeUnitsPlayerEventList::new(&mut world);
    let channel = player.events.channel.unwrap();
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    assert_eq!(world.take_outputs().unwrap(), [Output::PlayerAlert(PlayerAlert::Open(channel))]);
    world.clear();
    let next = EeUnitsPlayerEventList::new(&mut world).channel.unwrap();
    assert_ne!(channel, next);
    assert_eq!(
        world.take_outputs().unwrap(),
        [Output::PlayerAlert(PlayerAlert::Close(channel)), Output::PlayerAlert(PlayerAlert::Open(next))]
    );
}

#[test]
fn event_visibility_requires_two_present_allies_sharing_sight() {
    use crate::{ids::PlayerId, world::Player};
    let mut world = crate::World::default();
    let [a, b] = [1, 2].map(|id| {
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = id as _;
        pl.saved.mSharedLOS = true;
        pl.saved.mEnemies.fill(0);
        let handle = world.name_player(&mut pl);
        world.set_player(PlayerId::new(id).unwrap(), pl);
        handle
    });
    assert!(allied_sight(&world, a, b));
    let id = PlayerId::new(2).unwrap();
    world.player_mut(id).unwrap().saved.mEnemies[1] = 1;
    assert!(!allied_sight(&world, a, b));
    assert!(!allied_sight(&world, b, a));
    world.player_mut(id).unwrap().saved.mEnemies[1] = 0;
    world.player_mut(id).unwrap().saved.mSharedLOS = false;
    assert!(!allied_sight(&world, a, b));
    world.take_player(id);
    assert!(!allied_sight(&world, a, b));
}

#[test]
fn alerts_resolve_owner_and_distinguish_a_projectile_from_a_converter() {
    use crate::world::{Player, Unit};
    let mut w = crate::World::new();
    let mut player = Box::new(Player::new());
    let handle = w.name_player(&mut player);
    let slot = crate::ids::PlayerId::new(1).unwrap();
    w.set_player(slot, player);
    let mut victim = Unit::new(false);
    victim.rts.mPlayer = Some(slot);
    victim.rts.mTileX = 7;
    victim.rts.mTileY = 8;
    let mut source = Box::new(Unit::new(true));
    source.rts.mTileX = -5;
    source.rts.mTileY = 6;
    let (id, attacker) = w.units_mut().insert(source, false);
    let attacker = crate::ids::UnitHandle::from_u64(attacker).unwrap();
    let text = UnitAlert::Text(19).prepare(&w, &victim).unwrap();
    assert_eq!((text.player, text.kind, text.text, text.from), (handle, 2, 19, (-10000, -10000)));
    let damage = UnitAlert::Attack(Some(attacker)).prepare(&w, &victim).unwrap();
    assert_eq!((damage.tile, damage.from), ((7, 8), (7, 8)));
    assert_eq!(UnitAlert::Conversion(attacker).prepare(&w, &victim).unwrap().from, (-5, 6));
    let mut container = Box::new(Unit::new(true));
    container.rts.mTileX = 21;
    container.rts.mTileY = 22;
    let carrier = w.units_mut().insert(container, false).0;
    let owner = w.units_mut().insert(Box::new(Unit::new(true)), false).0;
    w.units_mut().get_mut(owner).unwrap().complex.mContainer = Some(carrier);
    let u = w.units_mut().get_mut(id).unwrap();
    u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
    u.unit.mComplexUnit = Some(id);
    u.complex.mOwner = Some(owner);
    assert_eq!(UnitAlert::Attack(Some(attacker)).prepare(&w, &victim).unwrap().from, (21, 22));
    victim.rts.mTileX = -10000;
    assert!(UnitAlert::Attack(Some(attacker)).prepare(&w, &victim).is_none());
    assert!(UnitAlert::Conversion(attacker).prepare(&w, &victim).is_some());
    w.units_mut().remove(id);
    assert!(UnitAlert::Conversion(attacker).prepare(&w, &victim).is_none());
}

#[test]
fn unit_alert_reserves_the_correct_list_and_defers_nested_messages() {
    use crate::world::{Player, Unit};
    let mut w = crate::World::new();
    let mut player = Box::new(Player::new());
    let handle = w.name_player(&mut player);
    let slot = crate::ids::PlayerId::new(3).unwrap();
    player.events = EeUnitsPlayerEventList::new(&mut w);
    w.set_player(slot, player);
    let mut unit = Box::new(Unit::new(false));
    unit.rts.mPlayer = Some(slot);
    unit.rts.mTileX = 10;
    unit.rts.mTileY = 11;
    let (_, u) = w.units_mut().insert(unit, false);
    let u = crate::ids::UnitHandle::from_u64(u).unwrap();
    let missing = crate::ids::UnitHandle::fixture(usize::MAX);
    assert!(UnitAlert::Conversion(missing).begin(&mut w, u).is_none());
    assert!(w.player(slot).unwrap().events.deferred.is_none());
    let (ListAccess::Owned { owner, mut list }, add) = UnitAlert::Text(4).begin(&mut w, u).unwrap() else {
        panic!("first event must own list")
    };
    assert_eq!(owner, handle);
    assert_eq!((add.tile, add.player), ((10, 11), handle));
    for text in [5, 6] {
        assert!(matches!(UnitAlert::Text(text).begin(&mut w, u), Some((ListAccess::Queued, _))));
    }
    let deferred = w.player(slot).unwrap().events.deferred.as_ref().unwrap();
    assert_eq!(deferred.iter().map(|e| e.text).collect::<Vec<_>>(), [5, 6]);
    list.shutdown(&mut w);
}

#[test]
fn standalone_attacks_share_temporary_sight_without_a_viewer() {
    use crate::world::{game_hooks::WorldStore, Map, Player};
    let mut world = crate::World::new();
    world.set_standalone_rate(2, 1.);
    let seats = [1, 2, 3].map(|id| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = u32::from(id);
        player.saved.mSharedLOS = id != 3;
        player.saved.mEnemies.fill(0);
        player.lists = Some(Box::default());
        player.events.events = Some(Box::default());
        let seat = crate::ids::PlayerId::new(id).unwrap();
        world.set_player(seat, player);
        world.player_key(seat).unwrap()
    });
    crate::units::player_diplomacy::restore_shared_sight(&mut world, &seats);
    let mut map = Box::new(Map::new(1.));
    map.configure_dimensions(4, 4, 4);
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(4, 3, Some(index));
    world.install_map(map);
    let store = WorldStore::new(world);
    let player = seats[0].raw_u64();
    let counts = || {
        store.inspect(|w| {
            let tile = w.map().unwrap().tile(4, 3).unwrap();
            [1, 2, 3].map(|id| tile.visibility(id))
        })
    };
    let attack = DeferredAdd {
        local: None,
        tile: (1, 1),
        from: (4, 3),
        kind: 1,
        player: PlayerHandle::from_u64(player).unwrap(),
        text: -1,
        force: false,
    };
    (&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| drive(&store, addition(player, attack), sim_world))
        .unwrap();
    assert_eq!(counts(), [2, 2, 0]);
    // Disabling sharing must hide the alert from the ally under the old
    // flag before restoring the owner's sight under the new one.
    let refs = crate::units::player::refs_of(&store, PlayerHandle::from_u64(player)).unwrap();
    store.update(|sim_world| crate::units::player_diplomacy::set_shared_los(&refs, false, sim_world));
    assert_eq!(counts(), [2, 1, 0]);
    store.update(|sim_world| crate::units::player_diplomacy::set_shared_los(&refs, true, sim_world));
    assert_eq!(counts(), [2, 2, 0]);
    (&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| drive(&store, EventBatch::tick(PlayerHandle::from_u64(player).unwrap(), 4999.), sim_world))
        .unwrap();
    assert_eq!(counts(), [2, 2, 0]);
    (&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| drive(&store, EventBatch::tick(PlayerHandle::from_u64(player).unwrap(), 2.), sim_world))
        .unwrap();
    assert_eq!(counts(), [1, 1, 0]);
    assert!(store.update(crate::World::take_outputs).is_none());
}

#[test]
fn shared_alert_sight_immediately_updates_only_the_published_terrain() {
    use crate::ids::PlayerId;
    use crate::world::{
        game_hooks::{GameSession, WorldStore},
        view_tests::FakeWorld,
        Map, Player, WorldView,
    };

    let mut header = FakeWorld::default();
    let mut world = crate::World::new();
    let make_map = || {
        let mut map = Box::new(Map::new(1.0));
        map.terrain.create_flat_mesh(4, 4);
        map
    };
    let published = world.install_map(make_map());
    header.rts.mMap = published as usize;
    // The editor may install another map while the RTS game is still published.
    world.install_map(make_map());
    let [local, ally] = [1, 2].map(|id| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = id as _;
        player.saved.mSharedLOS = true;
        player.saved.mEnemies.fill(0);
        player.events.events = Some(Box::default());
        let handle = world.name_player(&mut player);
        world.set_player(PlayerId::new(id).unwrap(), player);
        handle
    });
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 3;
    header.rts.mPlayers[1] = local.raw();
    header.rts.mPlayers[2] = ally.raw();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let store = WorldStore::new(world);

    let attack = || {
        addition(
            ally.raw_u64(),
            DeferredAdd { local: None, tile: (1, 1), from: (4, 3), kind: 1, player: ally, text: -1, force: false },
        )
    };
    let counts = || {
        store.inspect(|world| {
            (
                world.map_by_handle(published).unwrap().terrain.tile(4, 3).reference_count,
                world.map().unwrap().terrain.tile(4, 3).reference_count,
            )
        })
    };
    store.update(|sim_world| drive(&store, attack(), sim_world)).unwrap();
    assert_eq!(counts(), (2, 0));
    let tick = |elapsed| {
        let mut batch = EventBatch::tick(ally, elapsed);
        while let Some(boundary) = store.update(|w| batch.advance(w)) {
            store.update(|sim_world| boundary.deliver(&store, sim_world));
        }
    };
    tick(4999.0);
    assert_eq!(counts(), (2, 0));
    tick(2.0);
    assert_eq!(counts(), (1, 0));
    store.update(|sim_world| drive(&store, EventBatch::clear(ally, true), sim_world)).unwrap();
    assert_eq!(counts(), (1, 0));

    store.update(|world| world.player_mut(PlayerId::new(2).unwrap()).unwrap().saved.mSharedLOS = false);
    store.update(|sim_world| drive(&store, attack(), sim_world)).unwrap();
    assert_eq!(counts(), (1, 0));
    assert!(store.update(crate::World::take_outputs).is_none());
}

#[test]
fn flare_keeps_ally_order_across_callbacks_and_reserves_live_lists() {
    use crate::units::player_lists::PlayerList;
    let mut world = crate::World::new();
    let mut player = || {
        let mut p = Box::new(crate::world::Player::new());
        p.lists = Some(Box::default());
        p.events.deferred = Some(Vec::new());
        world.register_unplaced_player(p)
    };
    let (sender, first, second) = (player(), player(), player());
    let allies = &mut world.player_by_handle_mut(sender).unwrap().lists.as_mut().unwrap()[PlayerList::Allies];
    allies.extend([first.raw_u64(), 0, second.raw_u64(), first.raw_u64()]);
    let flare = Flare { sender, tile: (5, 3), allies: None, notify: None };
    let (Some((ListAccess::Queued, add)), Some(mut flare)) = flare.reserve(&mut world) else { panic!("sender event") };
    assert_eq!(add.player, sender);
    world.player_by_handle_mut(sender).unwrap().lists.as_mut().unwrap()[PlayerList::Allies].clear();
    for expected in [first, second, first] {
        let (Some((ListAccess::Queued, add)), Some(next)) = flare.reserve(&mut world) else { panic!("ally event") };
        assert_eq!((add.player, add.tile, add.force), (expected, (5, 3), true));
        assert_eq!(next.notify, Some(expected));
        flare = next;
    }
    assert!(matches!(flare.reserve(&mut world), (None, None)));
    assert_eq!(world.player_by_handle(first).unwrap().events.deferred.as_ref().unwrap().len(), 2);
}

#[test]
fn deferred_build_messages_follow_the_site_but_stay_with_the_builder() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut builder = Box::new(crate::world::Player::new());
    builder.events.deferred = Some(Vec::new());
    let owner = world.name_player(&mut builder);
    world.set_player(slot, builder);
    let mut site = Box::new(crate::world::Unit::new(true));
    site.rts.mPlayer = crate::ids::PlayerId::new(2);
    site.rts.mTileX = 8;
    site.rts.mTileY = 11;
    let (_, handle) = world.units_mut().insert(site, false);
    for (target, repair) in [(handle, false), (0, true)] {
        let mut batch = EventBatch::site(&world, owner, target, repair);
        assert!(batch.advance(&mut world).is_none());
    }
    let messages = world.player(slot).unwrap().events.deferred.as_ref().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!((messages[0].player, messages[0].tile, messages[0].text), (owner, (8, 11), 0x273a));
    assert_eq!((messages[1].tile, messages[1].text), ((0, 0), 0x7c42));
}

#[test]
fn a_scenario_flare_and_a_unit_message_stay_in_their_original_order_during_reentry() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.events.deferred = Some(Vec::new());
    let handle = world.name_player(&mut player);
    world.set_player(slot, player);
    let mut u = Box::new(crate::world::Unit::new(false));
    u.rts.mPlayer = Some(slot);
    u.rts.mTileX = 8;
    u.rts.mTileY = 9;
    let (_, unit) = world.units_mut().insert(u, false);
    assert!(EventBatch::scenario_flare(handle, (5, 7), Some(true)).advance(&mut world).is_none());
    assert!(EventBatch::unit(&mut world, crate::ids::UnitHandle::from_u64(unit).unwrap(), UnitAlert::Text(11))
        .advance(&mut world)
        .is_none());
    let messages = world.player(slot).unwrap().events.deferred.as_ref().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].local, Some(true));
    assert_eq!(messages[1].local, None);
    assert_eq!((messages[0].kind, messages[0].tile, messages[0].force), (3, (5, 7), true));
    assert_eq!((messages[1].kind, messages[1].tile, messages[1].text), (2, (8, 9), 11));
}
