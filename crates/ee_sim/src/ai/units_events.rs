//! Unit notifications resolve the unit and its linked records in the same World
//! as the receiving player's state. Only scalar values survive the read phase.
use super::units_state::*;
use super::CpHandle;
use crate::world::{ClassView, PlayerView, UnitView};
use crate::World;

pub(super) const CAT_LAND_CITIZEN: u64 = 6;
pub(super) const CAT_NAVAL_CITIZEN: u64 = 0x16;
pub(super) const NO_TILE: i64 = -10000;

/// `EEUnitClass::IsBuilding`: the class body table's answer for its category.
pub(super) fn is_building(c: &ClassView<'_>) -> bool {
    let k = c.category();
    crate::units::cls_dispatch::is_building(k as usize)
}

pub(super) enum Notice {
    Damage { attacker_player: i32, amount: i32, lost: i32 },
    Dealt(i32),
    Taken,
    Status(i32),
}

pub(super) enum Event<'a> {
    Swaps(&'a [(u64, u64)]),
    Unit(u64, Notice),
}

/// Only a running standalone session can use installed seats directly.
/// During game setup a staged player must wait for roster publication.
#[derive(Clone, Copy)]
enum Roster<'w> {
    Published(crate::world::WorldView<'w>),
    Installed(&'w World),
}

impl<'w> Roster<'w> {
    fn current(world: &'w World) -> Option<Self> {
        if let Some(view) = crate::world::WorldView::from_world(world) {
            return Some(Self::Published(view));
        }
        #[cfg(not(test))]
        if world.ai_schedule.installed {
            return Some(Self::Installed(world));
        }
        world.shared.clock.standalone_speed().map(|_| Self::Installed(world))
    }

    fn num_players(self) -> u64 {
        match self {
            Self::Published(view) => view.num_players(),
            Self::Installed(_) => crate::ids::PlayerId::MAX_SLOTS as u64,
        }
    }

    fn player(self, slot: usize) -> Option<PlayerView<'w>> {
        match self {
            Self::Published(view) => view.player(slot),
            Self::Installed(world) => PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?),
        }
    }

    fn computer(self, player: PlayerView<'_>) -> Option<CpHandle> {
        match self {
            Self::Published(_) => {
                let cp = CpHandle(player.computer_player_handle());
                (!cp.is_null()).then_some(cp)
            }
            Self::Installed(_) => player.player().computer().map(|_| CpHandle(player.handle())),
        }
    }

    fn time(self) -> i32 {
        match self {
            Self::Published(view) => view.game_time() as i32,
            Self::Installed(world) => world.shared.clock.saved().mGameTime,
        }
    }
}

/// Unlike direct notifications, damage credit arrives as a player slot.
pub(super) enum Notification<'a> {
    To(CpHandle, Event<'a>),
    Dealt { attacker: crate::ids::PlayerId, victim: u64, amount: i32 },
}

impl<'a> Notification<'a> {
    fn resolve(self, world: &World, roster: Option<Roster<'_>>) -> Option<(CpHandle, Event<'a>)> {
        match self {
            Self::To(cp, event) => Some((cp, event)),
            Self::Dealt { attacker, victim, amount } => {
                let roster = roster?;
                if victim == 0 || u64::from(attacker.raw()) >= roster.num_players() {
                    return None;
                }
                let player = PlayerView::from_world(world, attacker)?;
                player.player().computer()?.objects.mUnitsState?;
                Some((roster.computer(player)?, Event::Unit(victim, Notice::Dealt(amount))))
            }
        }
    }
}

#[cfg(not(test))]
impl crate::units::player_native::PlayerMutation for Notification<'_> {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        self.notify(world);
    }
}

impl Notification<'_> {
    fn notify(self, world: &mut World) {
        let view = Roster::current(world);
        let Some((me, mut event)) = self.resolve(world, view) else { return };
        let now = view.map_or(0, Roster::time);
        let gaia = match &mut event {
            Event::Unit(_, Notice::Status(_)) | Event::Swaps(_) => Some(0),
            Event::Unit(_, notice) => view.map(|header| {
                if let Notice::Damage { attacker_player, amount, lost } = notice {
                    if *attacker_player > 0
                        && (*attacker_player as u64) < header.num_players()
                        && PlayerView::from_world_handle(world, me.0).is_some_and(|owner| {
                            header
                                .player(*attacker_player as usize)
                                .is_some_and(|p| p.handle() != owner.handle() && owner.enemy(p.id() as usize) != 0)
                        })
                    {
                        *lost = *amount;
                    }
                }
                header.player(0).map_or(0, |p| p.handle())
            }),
        };
        event.deliver(world, me, gaia, now);
    }
}

impl Event<'_> {
    fn deliver(self, world: &mut World, me: CpHandle, gaia: Option<u64>, now: i32) {
        if let Self::Unit(handle, Notice::Damage { .. }) = &self {
            let cp =
                world.player_by_handle_mut(me.0).expect("registered player").computer_mut().expect("computer player");
            cp.fields.mLastDamagedTime = now;
            if *handle == 0 {
                return;
            }
        }
        if let Some(gaia) = gaia {
            self.record(world, me, gaia, now);
        }
    }

    pub(super) fn record(self, world: &mut World, cp: CpHandle, gaia: u64, now: i32) {
        match self {
            Self::Swaps(swaps) => {
                let Some(state_id) = cp.units_key(world) else { return };
                // Preserve pair order, including chains of swaps within a single tick.
                let notifications: Vec<_> = swaps
                    .iter()
                    .filter_map(|&(old, new)| {
                        let old = UnitView::from_world_handle(world, old)?;
                        let new = UnitView::from_world_handle(world, new)?;
                        let mine = |u: UnitView<'_>| u.player_in(world).is_some_and(|p| p.handle() == cp.0);
                        let new_mine = mine(new);
                        if !new_mine && !mine(old) {
                            return None;
                        }
                        let ty = new.class_in(world).map_or(0, |c| c.unit_type() as i32);
                        Some((old.id() as i32, new.id() as i32, new_mine, ty))
                    })
                    .collect();
                if let Some(state) = world.ai_units_states_mut().get_mut(state_id) {
                    state.on_swaps(notifications, now);
                }
            }
            Self::Unit(handle, notice) => {
                let Some(id) = world.units().id_of_handle(handle) else { return };
                notice.record(world, cp, id, gaia, now);
            }
        }
    }
}

/// Take the roster in slot order. The original two lists were
/// each traversed backwards, with every attack issued before any defense.
#[derive(Default)]
struct AttackOrders {
    enemies: Vec<CpHandle>,
    allies: Vec<CpHandle>,
}

impl AttackOrders {
    fn collect(world: &World, view: Roster<'_>, target: PlayerView<'_>) -> Self {
        let mut orders = Self::default();
        for slot in 1..view.num_players() {
            let Some(seat) = view.player(slot as usize) else { continue };
            let Some(cp) = view.computer(seat) else { continue };
            if seat.observer() {
                continue;
            }
            let Some(receiver) = world.player_by_handle(cp.0) else { continue };
            if cp.0 != target.handle() && target.enemy(receiver.raw_id() as usize) != 0 {
                orders.enemies.push(cp);
            } else {
                orders.allies.push(cp);
            }
        }
        orders
    }
}

pub(crate) fn attack_players(world: &mut World, slot: usize, defend: bool) {
    let Some(view) = Roster::current(world) else { return };
    let Some(target) = view.player(slot) else { return };
    let orders = AttackOrders::collect(world, view, target);
    let now = view.time();
    let player = target.id() as i32;
    let attacks = orders.enemies.into_iter().rev().map(|cp| (cp, EV_ATTACK_PLAYER));
    let defenses = orders.allies.into_iter().rev().filter(|_| defend).map(|cp| (cp, EV_DEFEND_PLAYER));
    for (cp, kind) in attacks.chain(defenses) {
        let Some(key) = cp.units_key(world) else { continue };
        if let Some(state) = world.ai_units_states_mut().get_mut(key) {
            state.event_add(kind, 0, player, -1, 0, now);
        }
    }
}

/// Resolve the receiving AI only after its flare has been shown. That
/// notification may replace a player or leave it in observer mode.
pub(crate) fn receive_flare(world: &mut World, player: u64, from: u64, (x, y): (i32, i32)) {
    let Some(p) = world.player_by_handle(player) else { return };
    let roster = Roster::current(world);
    let computer = match roster {
        Some(Roster::Installed(_)) => p.computer().is_some(),
        _ => p.is_computer(),
    };
    if !computer || p.rts.mObserverMode {
        return;
    }
    let Some(key) = CpHandle(player).units_key(world) else { return };
    let sender = PlayerView::from_world_handle(world, from).map_or(0, |p| p.id() as i32);
    let now = roster.map_or(0, Roster::time);
    if let Some(state) = world.ai_units_states_mut().get_mut(key) {
        state.event_add(EV_FLARE, 0, sender, x, y, now);
    }
}

fn on_map(world: &World, u: &UnitView<'_>) -> bool {
    u.tile_xy().0 != NO_TILE && u.tile_in(world).is_some()
}

fn attacker_id(world: &World, me: &PlayerView<'_>, gaia: u64, victim: Option<UnitView<'_>>, living_only: bool) -> i32 {
    let Some(a) = victim.and_then(|u| u.last_attacker_id()).and_then(|id| UnitView::from_world_id(world, id)) else {
        return 0;
    };
    if living_only && a.hit_points() <= 0 {
        return 0;
    }
    let friendly = a
        .player_in(world)
        .is_some_and(|p| p.handle() == me.handle() || (p.handle() != gaia && me.enemy(p.id() as usize) == 0));
    if friendly
        || (a.tile_xy().0 != NO_TILE
            && a.tile_in(world).is_some_and(|t| t.visibility(me.id() as usize) > 1 || me.sees_all()))
    {
        a.id() as i32
    } else {
        0
    }
}

impl Notice {
    pub(super) fn record(self, world: &mut World, cp: CpHandle, unit: crate::ids::UnitId, gaia: u64, now: i32) {
        let Some(u) = UnitView::from_world_id(world, unit) else { return };
        let Some(player) = world.player_by_handle(cp.0) else { return };
        let Some(key) = player.computer().and_then(|c| c.objects.mUnitsState) else { return };
        let me = PlayerView::from_player(player);
        let id = u.id() as i32;
        match self {
            Self::Damage { attacker_player, amount, lost } => {
                let attacker = attacker_id(world, &me, gaia, u.complex_unit_in(world), true);
                let citizen =
                    u.class_in(world).is_some_and(|c| matches!(c.category(), CAT_LAND_CITIZEN | CAT_NAVAL_CITIZEN));
                let (x, y) = u.tile_xy();
                let mapped = on_map(world, &u);
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.on_damage(id, attacker_player, amount, lost, attacker, citizen, mapped, x as i32, y as i32, now);
                }
            }
            Self::Dealt(amount) => {
                let Some(p) = u.player_in(world) else { return };
                if p.handle() == me.handle() || p.handle() == gaia || me.enemy(p.id() as usize) == 0 {
                    return;
                }
                let (x, y) = u.tile_xy();
                let mapped = on_map(world, &u);
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.trade(mapped, x as i32, y as i32, 0, amount, now);
                }
            }
            Self::Taken => {
                // Kill calls UnitTaken before setting hit points to zero. A live
                // unit has only converted if its owner has already changed.
                let killer = attacker_id(world, &me, gaia, u.is_complex().then_some(u), false);
                let converted = u.hit_points() > 0 && u.player_in(world).is_some_and(|p| p.handle() != me.handle());
                let unit_type = u.class_in(world).map_or(-1, |c| c.unit_type() as i32);
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.event_add(if converted { EV_CONVERTED } else { EV_DIED }, id, killer, unit_type, 0, now);
                    s.held.remove(&id);
                }
            }
            Self::Status(kind) => {
                let unit_type = match (kind, u.class_in(world)) {
                    (EV_CREATED, Some(c)) => c.unit_type() as i32,
                    (EV_BUILT, Some(c)) if is_building(&c) => c.unit_type() as i32,
                    (EV_IDLE, class) => class.map_or(0, |c| c.unit_type() as i32),
                    _ => return,
                };
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    if kind != EV_IDLE || s.held.contains(&id) {
                        s.event_add(kind, id, 0, unit_type, 0, now);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId, TilePos};
    use crate::world::{Map, Player, Unit, UnitClass};

    #[test]
    fn swapped_handles_follow_ownership_and_order_before_callbacks() {
        let mut world = World::new();
        let player = Box::new(Player::new_computer());
        let cp = CpHandle(player.as_handle());
        let me = PlayerId::new(1).unwrap();
        world.set_player(me, player);
        let mut add = |id, owner| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = 2;
            unit.rts.mUnitID = id;
            unit.rts.mPlayer = owner;
            world.units_mut().insert(unit, false).1
        };
        let a = add(41, Some(me));
        let b = add(42, Some(me));
        let c = add(43, None);
        let swaps = [(0, a), (c, c), (a, b), (b, c)];
        Event::Swaps(&swaps).record(&mut world, cp, 0, 1);
        assert!(cp.units_in(&world).is_none());
        let key = cp.ensure_units(&mut world);
        world.ai_units_states_mut().get_mut(key).unwrap().held.insert(41);
        Event::Swaps(&swaps).record(&mut world, cp, 0, 2);
        let state = cp.units_in(&world).unwrap();
        assert!(state.held.is_empty());
        assert_eq!(
            state.events.iter().map(|e| (e.unit, e.other, e.time)).collect::<Vec<_>>(),
            [(41, 42, 2), (42, 43, 2)]
        );
    }

    #[test]
    fn damage_always_stamps_the_player_even_when_there_is_no_unit_to_notify() {
        let mut world = World::new();
        let cp = CpHandle(world.register_unplaced_player(Box::new(Player::new_computer())));
        let hit = |unit| Event::Unit(unit, Notice::Damage { attacker_player: 0, amount: 2, lost: 0 });
        hit(0).deliver(&mut world, cp, None, -8);
        assert_eq!(world.player_by_handle(cp.0).unwrap().computer().unwrap().fields.mLastDamagedTime, -8);
        assert!(cp.units_in(&world).is_none());
        cp.ensure_units(&mut world);
        hit(0).deliver(&mut world, cp, Some(0), 42);
        assert_eq!(world.player_by_handle(cp.0).unwrap().computer().unwrap().fields.mLastDamagedTime, 42);
        assert!(cp.units_in(&world).unwrap().events.is_empty());
    }

    #[test]
    fn damage_credit_requires_a_published_player_and_live_computer_state() {
        use crate::units::player_objects::ComputerPlayerHandle;
        let mut world = World::new();
        let slot = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new_computer());
        let cp = CpHandle(player.as_handle());
        player.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(cp.0 as usize);
        world.set_player(slot, player);
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.mNumPlayers = 3;
        fn roster(h: &crate::world::view_tests::FakeWorld) -> Option<Roster<'_>> {
            Some(Roster::Published(crate::world::WorldView::fixture(h)))
        }
        let dealt = || Notification::Dealt { attacker: slot, victim: 12, amount: 7 };
        assert!(dealt().resolve(&world, roster(&header)).is_none());
        cp.ensure_units(&mut world);
        assert!(dealt().resolve(&world, Roster::current(&world)).is_none());
        header.rts.mNumPlayers = 2;
        assert!(dealt().resolve(&world, roster(&header)).is_none());
        header.rts.mNumPlayers = 3;
        let (receiver, event) = dealt().resolve(&world, roster(&header)).unwrap();
        assert_eq!(receiver, cp);
        assert!(matches!(event, Event::Unit(12, Notice::Dealt(7))));
        assert!(Notification::To(cp, event).resolve(&world, None).is_some());
        world.set_player(slot, Box::new(Player::new()));
        assert!(dealt().resolve(&world, roster(&header)).is_none());
    }

    #[test]
    fn player_events_keep_flare_coordinates_and_ignore_observers_and_absent_state() {
        let mut world = World::new();
        let receiver = Box::new(Player::new_computer());
        let cp = CpHandle(receiver.as_handle());
        world.set_player(PlayerId::new(1).unwrap(), receiver);
        world.shared.clock.set_standalone_rate(1, 1.);
        let mut sender = Box::new(Player::new());
        sender.rts.mPlayerID = 3;
        let from = sender.as_handle();
        world.set_player(PlayerId::new(3).unwrap(), sender);
        receive_flare(&mut world, cp.0, from, (11, 12));
        assert!(cp.units_in(&world).is_none());
        cp.ensure_units(&mut world);
        receive_flare(&mut world, cp.0, from, (17, 41));
        world.player_by_handle_mut(cp.0).unwrap().rts.mObserverMode = true;
        receive_flare(&mut world, cp.0, from, (1, 2));
        let events = &cp.units_in(&world).unwrap().events;
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].kind, events[0].other, events[0].unit_type, events[0].amount), (EV_FLARE, 3, 17, 41));
    }

    #[test]
    fn attack_orders_follow_the_published_roster_and_target_diplomacy() {
        check_attack_orders(true);
    }

    #[test]
    fn installed_attack_orders_need_neither_a_header_nor_computer_links() {
        check_attack_orders(false);
    }

    fn check_attack_orders(published: bool) {
        use crate::units::player_objects::ComputerPlayerHandle;
        use crate::world::WorldView;
        let mut w = World::new();
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.mNumPlayers = 6;
        let mut seats = Vec::new();
        for i in 0..6 {
            let mut p = Box::new(Player::new_computer());
            p.rts.mPlayerID = i as u32;
            p.rts.mObserverMode = i == 4;
            if i == 1 {
                for enemy in [0, 1, 2, 4, 5] {
                    p.saved.mEnemies[enemy] = 1;
                }
            }
            let cp = CpHandle(p.as_handle());
            if published {
                p.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(cp.0 as usize);
                header.rts.mPlayers[i] = std::ptr::with_exposed_provenance_mut(cp.0 as usize);
            }
            w.set_player(PlayerId::new(i as u8).unwrap(), p);
            cp.ensure_units(&mut w);
            seats.push(cp);
        }
        attack_players(&mut w, 1, true); // Staged players cannot receive orders.
        w.shared.clock.update(|c| c.mGameTime = 153);
        w.shared.clock.set_standalone_rate(1, 1.);
        if published {
            crate::world::game_hooks::GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
        }
        attack_players(&mut w, 1, false);
        attack_players(&mut w, 1, true);
        for (i, cp) in seats.into_iter().enumerate() {
            let events = &cp.units_in(&w).unwrap().events;
            assert!(events.iter().all(|e| e.time == if published { 0 } else { 153 }));
            let kinds = events.iter().map(|e| e.kind).collect::<Vec<_>>();
            match i {
                0 | 4 => assert!(kinds.is_empty()),
                2 | 5 => assert_eq!(kinds, [EV_ATTACK_PLAYER, EV_ATTACK_PLAYER]),
                _ => assert_eq!(kinds, [EV_DEFEND_PLAYER]),
            }
            assert!(events.iter().all(|e| (e.other, e.unit_type, e.amount) == (1, -1, 0)));
        }
    }

    #[test]
    fn events_use_the_supplied_world_and_keep_damage_and_removal_rules_distinct() {
        let mut world = World::new();
        let me = PlayerId::new(1).unwrap();
        let enemy = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new_computer());
        player.rts.mPlayerID = 1;
        player.saved.mEnemies[2] = 1;
        let cp = CpHandle(player.as_handle());
        world.set_player(me, player);
        let mut other = Box::new(Player::new());
        other.rts.mPlayerID = 2;
        world.set_player(enemy, other);
        let key = cp.ensure_units(&mut world);
        let state = world.ai_units_states_mut().get_mut(key).unwrap();
        state.held.insert(42);
        state.danger_begin(4, 4);
        let mut map = Box::new(Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        world.install_map(map);
        let mut class = UnitClass::new();
        class.fields.mCategory = CAT_LAND_CITIZEN as u32;
        class.fields.mUnitType = 55;
        world.unit_classes_mut().insert(ClassId::new(3), class);
        let mut attacker = Box::new(Unit::new(true));
        attacker.rts.mUnitID = 43;
        attacker.rts.mObjectKind.mValue = 2;
        attacker.rts.mPlayer = Some(me);
        attacker.unit.mHitPoints = 0;
        let (attacker_id, _) = world.units_mut().insert(attacker, false);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = 2;
        unit.rts.mUnitID = 42;
        unit.rts.mPlayer = Some(me);
        unit.rts.mTile = Some(TilePos::new(0, 0));
        unit.unit.mHitPoints = 1;
        unit.unit.mUnitClass = Some(ClassId::new(3));
        unit.complex.mLastAttacker = Some(attacker_id);
        let (id, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);

        Event::Unit(handle, Notice::Status(EV_IDLE)).record(&mut world, cp, 0, 10);
        world.shared.clock.set_standalone_rate(1, 1.);
        let notify = |world: &mut World, time, event: Notification<'_>| {
            world.shared.clock.update(|c| c.mGameTime = time);
            event.notify(world);
        };
        let hit = Notice::Damage { attacker_player: 2, amount: 3, lost: 0 };
        let dealt = |amount| Notification::Dealt { attacker: me, victim: handle, amount };
        let taken = || Notification::To(cp, Event::Unit(handle, Notice::Taken));
        notify(&mut world, 20, Notification::To(cp, Event::Unit(handle, hit)));
        notify(&mut world, 30, dealt(8));
        notify(&mut world, 40, taken());
        Notice::Status(EV_IDLE).record(&mut world, cp, id, 0, 50);
        world.units_mut().get_mut(id).unwrap().rts.mPlayer = Some(enemy);
        notify(&mut world, 60, dealt(5));
        notify(&mut world, 70, taken());
        assert_eq!(world.player(me).unwrap().computer().unwrap().fields.mLastDamagedTime, 20);
        let state = world.ai_units_states().get(key).unwrap();
        assert_eq!(
            state.events.iter().map(|e| (e.kind, e.time)).collect::<Vec<_>>(),
            [(EV_IDLE, 10), (EV_ATTACKED, 20), (EV_DIED, 40), (EV_CONVERTED, 70)]
        );
        assert_eq!(state.events[1].other, 0);
        assert_eq!(state.events[2].other, 43);
        assert_eq!(state.events[2].unit_type, 55);
        assert_eq!(state.trades.get(&(0, 0)), Some(&(3, 5)));
        assert_eq!(state.hurt, [(0, 20)]);
        assert!(!state.held.contains(&42));
    }
}
