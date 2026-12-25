use super::*;
use crate::ids::{PlayerHandle, UnitHandle};

use crate::units::player::EeUnitsPlayerFields;
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::units::player_stats::EeUnitsPlayerStats;

fn seat_id(number: u32) -> crate::ids::PlayerId {
    crate::ids::PlayerId::from_index(number as usize).unwrap()
}

/// Two players: this one (id 1) and the other (address 7, id 2) with its stance toward this one; every call but the
/// reads is logged.
struct World {
    borrows: usize,
    powers: usize,
    stance_after_sharing: Option<u32>,
    saved: std::rc::Rc<std::cell::RefCell<EeUnitsPlayerSaved>>,
    other_stance: u32,
    save_vis: bool,
    viewed_other: bool,
    current: u64,
    log: Vec<String>,
}

fn redraw(world: &mut World, _: &mut crate::World) {
    world.log.push("redraw".into());
}

impl PlayerHost for World {
    fn share_bonus(&mut self, remove: bool) {
        self.log.push(format!("share {remove}"));
    }
    fn request_sharing(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        other: PlayerHandle,
        add: bool,
        _sim_world: &mut crate::World,
    ) {
        if let Some(stance) = self.stance_after_sharing.take() {
            self.other_stance = stance;
        }
        self.log.push(format!("request {} {add}", other.raw()));
    }
}

impl Diplomacy for World {
    type Records<'w> = World;
    fn relations<R>(&mut self, body: impl FnOnce(&mut Self::Records<'_>) -> R, _sim_world: &mut crate::World) -> R {
        self.borrows += 1;
        body(self)
    }
    fn sight(
        &mut self,
        _: &dyn GameWorld,
        p: Option<PlayerHandle>,
        on: bool,
        scope: SightScope,
        _sim_world: &mut crate::World,
    ) {
        let p = PlayerHandle::opt_u64(p);
        let land = scope == SightScope::Land;
        self.log.push(format!("sight {p} {on} {land}"));
        if scope == SightScope::UnitsAndEvents {
            self.log.push(format!("events {p} {on}"));
        }
    }
    fn clear_view(&mut self, _sim_world: &mut crate::World) {
        self.log.push("clear selection".into());
    }
}

impl Relations for World {
    fn enemy_sight_powers(&self) -> usize {
        self.powers
    }

    fn reconcile(&mut self, other: PlayerHandle, change: TeamChange) -> bool {
        self.view(Some(other), Some(change.toward())).stance == 0
    }
    fn view(&self, p: Option<PlayerHandle>, toward: Option<PlayerId>) -> View {
        let other = p == Some(PlayerHandle::fixture(7));
        View {
            id: PlayerId::new(if other { 2 } else { 1 }),
            save_vis: self.save_vis,
            stance: if other {
                self.other_stance
            } else {
                toward.map_or(0, |toward| self.saved.borrow().enemies[toward.index()])
            },
        }
    }
    fn ally(&mut self, p: Option<PlayerHandle>, other: Option<PlayerHandle>, add: bool) {
        let (p, other) = (PlayerHandle::opt_u64(p), PlayerHandle::opt_u64(other));
        self.log.push(format!("ally {p} {other} {add}"));
    }
    fn viewing(&self, _: PlayerHandle) -> bool {
        self.viewed_other
    }
    fn reset_wonders(&mut self, other: PlayerHandle) {
        self.log.push(format!("timers {}", other.raw()));
    }
    fn store_stance(&mut self, target: PlayerId, stance: u32, phase: StancePhase) {
        if matches!(phase, StancePhase::Finish {other} if self.current == 0 || other.raw_u64() == self.current) {
            self.log.push("visibility".into());
        }
        self.saved.borrow_mut().enemies[target.index()] = stance;
        self.log.push("store".into());
        if matches!(phase, StancePhase::Finish { .. }) {
            self.share_bonus(true);
            self.share_bonus(false);
        }
    }
    fn share_sight(&mut self, enabled: bool) {
        self.saved.borrow_mut().shared_los = enabled;
    }
    fn set_sharer(&mut self, other: PlayerHandle, add: bool) {
        self.log.push(format!("sharers {} {add}", other.raw()));
    }
}

#[test]
fn sight_links_are_rechecked_after_each_callback() {
    let flipped = std::cell::Cell::new(false);
    let step = |previous| match UnitHandle::opt_u64(previous) {
        0 => Some((UnitHandle::fixture(10), false)),
        10 => Some((UnitHandle::fixture(20), true)),
        20 if !flipped.get() => Some((UnitHandle::fixture(30), true)),
        _ => None,
    };
    assert_eq!(next_affected(None, step), Some(UnitHandle::fixture(20)));
    flipped.set(true);
    assert_eq!(next_affected(Some(UnitHandle::fixture(20)), step), None);
}

#[test]
fn reciprocal_stance_is_rechecked_after_sharing() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(0);
    w.stance_after_sharing = Some(1);
    let mut r = Records::new();
    r.fields.wonder_state.powers = vec![WonderPower::EnemySight];
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, true, redraw, sim_world));
    assert_eq!(w.log, ["request 7 false", "visibility", "store", "share true", "share false", "redraw"]);
}

#[test]
fn removing_a_duplicate_sight_sharer_keeps_the_later_entry() {
    let mut w = crate::World::new();
    let mut p = Box::new(crate::world::Player::new());
    p.lists = Some(Box::default());
    let me = w.register_unplaced_player(p);
    struct Session(std::sync::Mutex<crate::World>, std::sync::atomic::AtomicUsize);
    use std::{panic::Location, sync::atomic::Ordering};
    impl GameWorld for Session {
        fn read(&self, _: &'static Location<'static>, _: &mut dyn FnMut(&crate::World)) {
            panic!("scan outside sight edit");
        }
        fn write(&self, _: &'static Location<'static>, apply: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            apply(&mut self.0.try_lock().unwrap());
        }
    }
    let owner = Session(std::sync::Mutex::new(w), Default::default());
    let refs = crate::units::player::refs_of(&owner, Some(me)).unwrap();
    with_ref(&refs, |p| {
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.sight_sharer(&owner, PlayerHandle::fixture(7), true, sim_world));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.sight_sharer(&owner, PlayerHandle::fixture(8), true, sim_world));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.sight_sharer(&owner, PlayerHandle::fixture(7), true, sim_world));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.sight_sharer(&owner, PlayerHandle::fixture(7), false, sim_world));
    });
    // No buildings means neither scan has to yield for a callback.
    assert_eq!(owner.1.into_inner(), 4);
    let w = owner.0.into_inner().unwrap();
    let lists = w.player_by_handle(me).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists.sight_sharers, [8, 7].map(PlayerHandle::fixture));
}

struct Records {
    saved: Box<EeUnitsPlayerSaved>,
    fields: Box<EeUnitsPlayerFields>,
    stats: EeUnitsPlayerStats,
}

impl Records {
    fn new() -> Self {
        let mut r = Records { saved: Box::default(), fields: Box::default(), stats: EeUnitsPlayerStats::default() };
        r.saved.enemies = [1; 17];
        r
    }
    fn run(&mut self, w: &mut World, body: impl FnOnce(&mut Player<World>)) {
        let saved = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut *self.saved)));
        let fields = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut *self.fields)));
        w.saved = saved.clone();
        w.powers = fields.borrow().wonder_state.count(WonderPower::EnemySight);
        let mut p = Player {
            h: w,
            backing: crate::units::player::PlayerBacking::Test {
                saved: std::rc::Rc::clone(&saved),
                fields: std::rc::Rc::clone(&fields),
                stats: Some(&self.stats),
            },
        };
        body(&mut p);
        *self.saved = saved.take();
        *self.fields = fields.take();
    }
}

fn world(other_stance: u32) -> World {
    World {
        borrows: 0,
        powers: 0,
        stance_after_sharing: None,
        saved: Default::default(),
        other_stance,
        save_vis: true,
        viewed_other: false,
        current: 0,
        log: Vec::new(),
    }
}

#[test]
fn a_mutual_alliance_moves_both_players_sight_and_lists_the_allies() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(0);
    let mut r = Records::new();
    r.fields.wonder_state.powers = vec![WonderPower::EnemySight, WonderPower::FarSight, WonderPower::EnemySight];
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, true, redraw, sim_world));
    assert_eq!(r.saved.enemies[2], 0);
    assert_eq!(
        w.log,
        [
            "request 7 false", // the enemy sight power, once per holding
            "request 7 false",
            "timers 7", // the wonder timers
            "sight 0 false false",
            "events 0 false",
            "sight 7 false false",
            "events 7 false",
            "ally 0 7 true",
            "ally 7 0 true",
            "store", // the store's table at the alliance
            "sight 0 true false",
            "events 0 true",
            "sight 7 true false",
            "events 7 true",
            "visibility", // this player is the local one: its terrain
            "store",
            "share true",
            "share false",
            "redraw",
        ]
    );
}

#[test]
fn a_one_sided_alliance_only_changes_the_stance() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(1);
    w.current = 99;
    let mut r = Records::new();
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, true, redraw, sim_world));
    assert_eq!(r.saved.enemies[2], 0);
    assert_eq!(w.borrows, 1);
    assert_eq!(w.log, ["store", "share true", "share false", "redraw"]);
    // without a map the ally is listed at once
    let mut w = world(1);
    w.current = 99;
    let mut r = Records::new();
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, false, redraw, sim_world));
    assert_eq!(w.borrows, 1);
    assert_eq!(w.log[0], "ally 0 7 true");
    // the same stance: nothing
    let mut w = world(1);
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, false, redraw, sim_world));
    assert!(w.log.is_empty());
}

#[test]
fn breaking_a_mutual_alliance_drops_the_allies_and_the_viewed_unit() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(0);
    w.viewed_other = true;
    w.current = 7;
    let mut r = Records::new();
    r.saved.enemies[2] = 0;
    r.fields.wonder_state.powers = vec![WonderPower::EnemySight];
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 2, true, redraw, sim_world));
    assert_eq!(r.saved.enemies[2], 2);
    assert_eq!(
        w.log,
        [
            "request 7 true",
            "sight 0 false false",
            "sight 7 false false",
            "ally 0 7 false",
            "ally 7 0 false",
            "store",
            "sight 0 true false",
            "sight 7 true false",
            "clear selection",
            "visibility", // the other player is the local one
            "store",
            "share true",
            "share false",
            "redraw",
        ]
    );
}

#[test]
fn without_the_saved_visibility_only_the_stance_changes() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(0);
    w.save_vis = false;
    w.current = 99;
    let mut r = Records::new();
    r.run(&mut w, |p| p.set_diplomatic_stance(owner, PlayerHandle::fixture(7), 0, true, redraw, sim_world));
    assert_eq!(w.log, ["store", "share true", "share false", "redraw"]);
}

#[test]
fn sight_sharers_and_the_shared_line_of_sight() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(0);
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.sight_sharer(owner, PlayerHandle::fixture(7), true, sim_world);
        p.sight_sharer(owner, PlayerHandle::fixture(7), false, sim_world);
    });
    assert_eq!(
        w.log,
        [
            "sight 0 false true",
            "sharers 7 true",
            "sight 0 true true",
            "sight 0 false true",
            "sharers 7 false",
            "sight 0 true true"
        ]
    );
    w.log.clear();
    r.saved.shared_los = true;
    r.run(&mut w, |p| {
        p.set_shared_los(true, sim_world);
        p.set_shared_los(false, sim_world);
    });
    assert!(!r.saved.shared_los);
    assert_eq!(w.log, ["sight 0 false false", "events 0 false", "sight 0 true false", "events 0 true"]);
}

#[test]
fn team_change_rechecks_the_reciprocal_stance_after_redraw() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(1);
    let mut r = Records::new();
    r.run(&mut w, |p| {
        let change = p.change_stance(
            owner,
            [seat_id(1), seat_id(2)],
            PlayerHandle::fixture(7),
            0,
            true,
            |w, _sim_world| {
                assert_eq!(w.log.last().unwrap(), "share false");
                w.other_stance = 0;
            },
            sim_world,
        );
        assert!(matches!(change, Some(TeamChange::Ally(a, b)) if [a, b] == [seat_id(1), seat_id(2)]));
        assert!(p
            .change_stance(
                owner,
                [seat_id(1), seat_id(2)],
                PlayerHandle::fixture(7),
                0,
                true,
                |_, _| panic!("unchanged stance must not redraw"),
                sim_world
            )
            .is_none());
    });
}

#[test]
fn only_mutual_stance_transitions_change_teams() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = world(1);
    let mut r = Records::new();
    r.run(&mut w, |p| {
        assert!(p
            .change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 0, true, redraw, sim_world)
            .is_none());
        assert!(p
            .change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 1, true, redraw, sim_world)
            .is_none());
    });
    w.other_stance = 0;
    r.run(&mut w, |p| {
        assert!(matches!(
            p.change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 0, true, redraw, sim_world),
            Some(TeamChange::Ally(a, b)) if [a, b] == [seat_id(1), seat_id(2)]
        ));
        assert!(p
            .change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 0, true, redraw, sim_world)
            .is_none());
        assert!(matches!(
            p.change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 1, true, redraw, sim_world),
            Some(TeamChange::Break(a, b)) if [a, b] == [seat_id(1), seat_id(2)]
        ));
        assert!(p
            .change_stance(owner, [seat_id(1), seat_id(2)], PlayerHandle::fixture(7), 2, true, redraw, sim_world)
            .is_none());
    });
}

#[test]
fn load_uses_each_staged_players_own_sight_setting_and_archive_order() {
    use crate::units::player_lists::EeUnitsPlayerLists;
    let mut w = crate::World::new();
    let mut add = |id, shares| {
        let mut p = Box::new(crate::world::Player::new());
        p.rts.player_id = id;
        p.saved.shared_los = shares;
        p.lists = Some(Box::<EeUnitsPlayerLists>::default());
        w.register_unplaced_player(p)
    };
    let (a, b, c) = (add(seat_id(1), true), add(seat_id(2), false), add(seat_id(3), true));
    let mut old = Box::new(crate::world::Player::new());
    old.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    old.saved.enemies[2] = 1;
    w.set_player(crate::ids::PlayerId::new(1).unwrap(), old);
    w.player_by_handle_mut(c).unwrap().saved.enemies[2] = 1;
    super::restore_shared_sight(&mut w, &[c, a, b]);
    let allies = |p| &w.player_by_handle(p).unwrap().lists.as_deref().unwrap().allies;
    assert_eq!(allies(a), &[c, b]);
    assert!(allies(b).is_empty());
    assert_eq!(allies(c), &[a]);
}

#[test]
fn reconciliation_and_departure_use_the_borrowed_roster_and_leave_other_seats_live() {
    use crate::app::teams_ffi::all_in;
    let mut w = crate::World::new();
    let mut first = Box::new(crate::world::Player::new());
    let mut second = Box::new(crate::world::Player::new());
    let (a, b) = (w.name_player(&mut first), w.name_player(&mut second));
    second.saved.enemies[1] = 1;
    w.set_player(crate::ids::PlayerId::from_index(1).unwrap(), first);
    w.set_player(crate::ids::PlayerId::from_index(2).unwrap(), second);
    let join = || Reconcile { other: b, change: TeamChange::Ally(seat_id(1), seat_id(2)) };
    assert!(!join().apply_in(&mut w));
    assert!(all_in(&w).is_empty());
    w.player_by_handle_mut(b).unwrap().saved.enemies[1] = 0;
    assert!(join().apply_in(&mut w));
    assert_eq!(all_in(&w), &[vec![seat_id(1), seat_id(2)]]);
    Departure::Finished { local: false, won: true, scenario: true, time: 93 }.record(
        &mut w,
        a,
        crate::ids::PlayerId::new(1).unwrap(),
    );
    assert_eq!(all_in(&w), &[vec![seat_id(2)]]);
    let former = w.player_by_handle(a).unwrap();
    assert!(former.rts.sees_all);
    assert_eq!(former.statistics.end_time, 93);
    assert!(!former.saved.disconnected);
    Departure::Disconnected.record(&mut w, b, crate::ids::PlayerId::new(2).unwrap());
    assert!(w.player_by_handle(b).unwrap().saved.disconnected);
    // Removing the final player keeps an empty team in the retail list.
    assert_eq!(all_in(&w), &[Vec::new()]);
}

#[test]
fn each_phase_stores_its_stance() {
    let mut w = crate::World::new();
    let player = w.register_unplaced_player(Box::new(crate::world::Player::new()));
    publish_stance(&mut w, player, (seat_id(2), 1), StancePhase::BeforeSight);
    assert_eq!(w.player_by_handle(player).unwrap().saved.enemies[2], 1);
    publish_stance(&mut w, player, (seat_id(2), 0), StancePhase::Finish { other: PlayerHandle::fixture(7) });
    assert_eq!(w.player_by_handle(player).unwrap().saved.enemies[2], 0);
}

#[test]
fn disconnect_checks_observer_status_before_marking_out() {
    let mut w = crate::World::new();
    let mut p = Box::new(crate::world::Player::new());
    p.rts.observer_mode = true;
    let pl = w.register_unplaced_player(p);
    Departure::Disconnected.record(&mut w, pl, crate::ids::PlayerId::new(1).unwrap());
    assert!(!w.player_by_handle(pl).unwrap().saved.disconnected);
}

#[test]
fn guard_blocks_only_a_local_loss_and_finishing_keeps_the_network_slot() {
    let mut world = crate::World::new();
    world.defeat_guard.configure(true);
    let mut seat = Box::new(crate::world::Player::new());
    seat.rts.observer_mode = false;
    seat.rts.slot = 9;
    seat.rts.sees_all = false;
    let player = world.name_player(&mut seat);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), seat);
    crate::app::teams_ffi::append_in(&mut world, vec![vec![seat_id(1)]]);
    let finish = |local| Departure::Finished { won: false, scenario: true, local, time: 731 };
    assert!(!finish(true).record(&mut world, player, crate::ids::PlayerId::new(1).unwrap()));
    assert!(crate::app::teams_ffi::contains_in(&world, 0, seat_id(1)));
    assert!(!world.player_by_handle(player).unwrap().rts.observer_mode);
    assert!(finish(false).record(&mut world, player, crate::ids::PlayerId::new(1).unwrap()));
    assert!(!crate::app::teams_ffi::contains_in(&world, 0, seat_id(1)));
    let seat = world.player_by_handle(player).unwrap();
    assert!(seat.rts.observer_mode);
    assert!(!seat.rts.sees_all);
    assert!(!seat.saved.disconnected);
    assert_eq!((seat.statistics.end_time, seat.rts.slot), (731, 9));
    assert_eq!(world.defeat_guard.hits(), 1);
}
