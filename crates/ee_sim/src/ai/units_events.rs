//! Unit notifications resolve the unit and its linked records in the same World
//! as the receiving player's state. Only scalar values survive the read phase.
use super::next_scan::Roster;
mod report;

#[cfg(test)]
use super::units_save::{UnitEventKind, UnitsEvent};
use super::units_state::{Hit, Trade};
use super::CpHandle;
use crate::ids::{PlayerHandle, PlayerId, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::units::uu_tiles::Tile;
use crate::world::{ClassView, PlayerView, UnitView};
use crate::World;
pub(super) use report::{Happened, Report};

/// An upgrade can retire the old unit while its replacement is waiting
/// for a roster ID. During that tick the owner can read the new state
/// through the old ID. Never follow a conversion across owners.
pub(super) fn pending_upgrade<'w>(world: &'w World, owner: PlayerHandle, old: UnitView<'w>) -> Option<UnitView<'w>> {
    if !old.queued_for_delete() || old.id() == u32::MAX || old.player_in(world)?.key() != owner {
        return None;
    }
    let mut unit = old;
    for &[from, to] in crate::app::active::queued_swaps(world) {
        if from != unit.key() {
            continue;
        }
        unit = UnitView::from_world_handle(world, to)?;
        if unit.player_in(world)?.key() != owner {
            return None;
        }
    }
    // Once the replacement is on the roster, the ordinary Swaps notice
    // owns ID forwarding, held status and the Lua event.
    (unit.id() == u32::MAX && unit.valid() && !unit.queued_for_delete() && unit.hit_points() > 0).then_some(unit)
}

/// `EEUnitClass::IsBuilding`: the class body table's answer for its category.
pub(super) fn is_building(c: &ClassView<'_>) -> bool {
    crate::units::cls_dispatch::is_building(c.category())
}

/// The only statuses announced without a second unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitStatus {
    Created,
    Built,
    Idle,
}

pub(super) enum Notice {
    Damage {
        attacker_player: i32,
        amount: i32,
        lost: i32,
    },
    Dealt(i32),
    Taken,
    /// Created, built or idle.
    Status(UnitStatus),
}

pub(super) enum Event<'a> {
    Swaps(&'a [(UnitHandle, UnitHandle)]),
    Unit(UnitHandle, Notice),
}

/// Unlike direct notifications, damage credit arrives as a player slot.
pub(super) enum Notification<'a> {
    To(CpHandle, Event<'a>),
    Dealt { attacker: crate::ids::PlayerId, victim: UnitHandle, amount: i32 },
}

impl<'a> Notification<'a> {
    fn resolve(self, world: &World, roster: Option<Roster<'_>>) -> Option<(CpHandle, Event<'a>)> {
        match self {
            Self::To(cp, event) => Some((cp, event)),
            Self::Dealt { attacker, victim, amount } => {
                let roster = roster?;
                if u64::from(attacker.raw()) >= roster.num_players() {
                    return None;
                }
                let player = PlayerView::from_world(world, attacker)?;
                player.player().computer()?.objects.units_state?;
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
            Event::Unit(_, Notice::Status(_)) | Event::Swaps(_) => Some(None),
            Event::Unit(_, notice) => view.map(|header| {
                if let Notice::Damage { attacker_player, amount, lost } = notice {
                    if *attacker_player > 0
                        && (*attacker_player as u64) < header.num_players()
                        && PlayerView::from_world_handle(world, me.0).is_some_and(|owner| {
                            header
                                .player(*attacker_player as usize)
                                .is_some_and(|p| p.key() != owner.key() && owner.enemy(p.player_id().index()) != 0)
                        })
                    {
                        *lost = *amount;
                    }
                }
                header.player(0).map(|p| p.key())
            }),
        };
        event.deliver(world, me, gaia, now);
    }
}

impl Event<'_> {
    fn deliver(self, world: &mut World, me: CpHandle, gaia: Option<Option<PlayerHandle>>, now: i32) {
        if let Self::Unit(_, Notice::Damage { .. }) = &self {
            let cp =
                world.player_by_handle_mut(me.0).expect("registered player").computer_mut().expect("computer player");
            cp.fields.last_damaged_time = now;
        }
        if let Some(gaia) = gaia {
            self.record(world, me, gaia, now);
        }
    }

    pub(super) fn record(self, world: &mut World, cp: CpHandle, gaia: Option<PlayerHandle>, now: i32) {
        match self {
            Self::Swaps(swaps) => {
                let Some(state_id) = cp.units_key(world) else { return };
                // Preserve pair order, including chains of swaps within a single tick.
                let notifications: Vec<_> = swaps
                    .iter()
                    .filter_map(|&(old, new)| {
                        let old = UnitView::from_world_handle(world, old)?;
                        let new = UnitView::from_world_handle(world, new)?;
                        let mine = |u: UnitView<'_>| u.player_in(world).is_some_and(|p| p.key() == cp.0);
                        let new_mine = mine(new);
                        if !new_mine && !mine(old) {
                            return None;
                        }
                        let ty = new.class_in(world).map(|c| c.unit_type()).unwrap_or_default();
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
            if cp.0 != target.key() && target.enemy(receiver.player_id().index()) != 0 {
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
    let player = target.player_id();
    let attacks = orders.enemies.into_iter().rev().map(|cp| (cp, Happened::AttackPlayer(player)));
    let defenses = orders.allies.into_iter().rev().filter(|_| defend).map(|cp| (cp, Happened::DefendPlayer(player)));
    for (cp, what) in attacks.chain(defenses) {
        let Some(key) = cp.units_key(world) else { continue };
        if let Some(state) = world.ai_units_states_mut().get_mut(key) {
            state.event_add(0, what, now);
        }
    }
}

/// Resolve the receiving AI only after its flare has been shown. That
/// notification may replace a player or leave it in observer mode.
pub(crate) fn receive_flare(
    world: &mut World,
    player: Option<PlayerHandle>,
    from: Option<PlayerHandle>,
    (x, y): (i32, i32),
) {
    let Some(p) = world.player_by_handle(player) else { return };
    let roster = Roster::current(world);
    let computer = match roster {
        Some(Roster::Installed(_)) => p.computer().is_some(),
        _ => p.is_computer(),
    };
    if !computer || p.rts.observer_mode {
        return;
    }
    let Some(key) = CpHandle(p.handle()).units_key(world) else { return };
    let player = PlayerView::from_world_handle(world, from).map_or(PlayerId::GAIA, |p| p.player_id());
    let now = roster.map_or(0, Roster::time);
    if let Some(state) = world.ai_units_states_mut().get_mut(key) {
        state.event_add(0, Happened::Flare { player, x, y }, now);
    }
}

/// Both the coordinates and a live map tile are needed to credit a trade.
fn mapped_tile(world: &World, u: &UnitView<'_>) -> Option<Tile> {
    let tile = u.rts_fields().tile_xy?;
    u.tile_in(world)?;
    Some(tile)
}

fn attacker_id(
    world: &World,
    me: &PlayerView<'_>,
    gaia: Option<PlayerHandle>,
    victim: Option<UnitView<'_>>,
    living_only: bool,
) -> Option<i32> {
    let a = UnitView::from_world_id(world, victim?.last_attacker_id()?)?;
    if living_only && a.hit_points() <= 0 {
        return None;
    }
    let friendly = a
        .player_in(world)
        .is_some_and(|p| p.key() == me.key() || (Some(p.key()) != gaia && me.enemy(p.player_id().index()) == 0));
    if friendly
        || (a.tile_xy().is_some()
            && a.tile_in(world).is_some_and(|t| t.visibility(me.player_id().index()) > 1 || me.sees_all()))
    {
        (a.id() != 0).then_some(a.id() as i32)
    } else {
        None
    }
}

impl Notice {
    pub(super) fn record(
        self,
        world: &mut World,
        cp: CpHandle,
        unit: crate::ids::UnitId,
        gaia: Option<PlayerHandle>,
        now: i32,
    ) {
        let Some(u) = UnitView::from_world_id(world, unit) else { return };
        let Some(player) = world.player_by_handle(cp.0) else { return };
        let Some(key) = player.computer().and_then(|c| c.objects.units_state) else { return };
        let me = PlayerView::from_player(player);
        let id = u.id() as i32;
        match self {
            Self::Damage { attacker_player, amount, lost } => {
                let attacker = attacker_id(world, &me, gaia, u.complex_unit_in(world), true);
                let citizen = u.class_in(world).is_some_and(|c| {
                    matches!(
                        c.category(),
                        EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
                    )
                });
                let tile = mapped_tile(world, &u);
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.on_damage(Hit { unit: id, attacker_player, amount, lost, attacker, citizen, tile }, now);
                }
            }
            Self::Dealt(amount) => {
                let Some(p) = u.player_in(world) else { return };
                if p.key() == me.key() || Some(p.key()) == gaia || me.enemy(p.player_id().index()) == 0 {
                    return;
                }
                let tile = mapped_tile(world, &u);
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.trade(tile, Trade { lost: 0, dealt: amount }, now);
                }
            }
            Self::Taken => {
                // Kill calls UnitTaken before setting hit points to zero. A live
                // unit has only converted if its owner has already changed.
                let killer = attacker_id(world, &me, gaia, u.is_complex().then_some(u), false);
                let converted = u.hit_points() > 0 && u.player_in(world).is_some_and(|p| p.key() != me.key());
                let unit_type = u.class_in(world).map(|c| c.unit_type());
                let what = if converted {
                    Happened::Converted { killer, unit_type }
                } else {
                    Happened::Died { killer, unit_type, tile: mapped_tile(world, &u) }
                };
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    s.event_add(id, what, now);
                    s.held.remove(&id);
                }
            }
            Self::Status(kind) => {
                let what = match (kind, u.class_in(world)) {
                    (UnitStatus::Created, Some(c)) => Happened::Created(c.unit_type()),
                    (UnitStatus::Built, Some(c)) if is_building(&c) => Happened::Built(c.unit_type()),
                    (UnitStatus::Idle, class) => Happened::Idle(class.map(|c| c.unit_type()).unwrap_or_default()),
                    _ => return,
                };
                if let Some(s) = world.ai_units_states_mut().get_mut(key) {
                    if kind != UnitStatus::Idle || s.held.contains(&id) {
                        s.event_add(id, what, now);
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
    fn only_the_owner_can_follow_an_upgrade_before_the_new_id_is_published() {
        use crate::world::outputs::UnitSwap;

        let mut world = World::new();
        let me = PlayerId::new(1).unwrap();
        let other = PlayerId::new(2).unwrap();
        for id in [me, other] {
            world.set_player(id, Box::new(Player::new_computer()));
        }
        let owner = world.player_key(me).unwrap();
        let enemy = world.player_key(other).unwrap();
        let mut add = |id, player, dead| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.rts.unit_id = id;
            unit.rts.is_valid = true;
            unit.rts.is_queued_for_delete = dead;
            unit.rts.player = Some(player);
            unit.unit.hit_points = if dead { 0 } else { 625 };
            world.units_mut().insert(unit, false)
        };
        let (old, hull) = add(41, me, true);
        let (mid, _) = add(u32::MAX, me, true);
        let (new, upgrade) = add(u32::MAX, me, false);
        let (lost, captured) = add(42, me, true);
        let (converted, _) = add(u32::MAX, other, false);
        let (named, _) = add(43, me, false);
        let (prior, retired) = add(44, me, true);
        let lookup = |world: &World, player, handle| {
            let before = UnitView::from_world_handle(world, handle).unwrap();
            pending_upgrade(world, player, before).map(|u| (u.key(), u.hit_points()))
        };
        assert_eq!(lookup(&world, owner, hull), None);
        assert!(world.queue_unit_swap(UnitSwap { old, new: mid }));
        assert_eq!(lookup(&world, owner, hull), None);
        assert!(world.queue_unit_swap(UnitSwap { old: mid, new }));
        assert_eq!(lookup(&world, owner, hull), Some((upgrade, 625)));
        assert_eq!(lookup(&world, enemy, hull), None);
        assert!(world.queue_unit_swap(UnitSwap { old: lost, new: converted }));
        assert_eq!(lookup(&world, owner, captured), None);
        assert_eq!(lookup(&world, enemy, captured), None);
        assert!(world.queue_unit_swap(UnitSwap { old: prior, new: named }));
        assert_eq!(lookup(&world, owner, retired), None);
    }

    #[test]
    fn swapped_handles_follow_ownership_and_order_before_callbacks() {
        let mut world = World::new();
        let mut player = Box::new(Player::new_computer());
        let cp = CpHandle(world.name_player(&mut player));
        let me = PlayerId::new(1).unwrap();
        world.set_player(me, player);
        let mut add = |id, owner| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.rts.unit_id = id;
            unit.rts.player = owner;
            world.units_mut().insert(unit, false).1
        };
        let a = add(41, Some(me));
        let b = add(42, Some(me));
        let c = add(43, None);
        let swaps = [(UnitHandle::fixture(usize::MAX), a), (c, c), (a, b), (b, c)];
        Event::Swaps(&swaps).record(&mut world, cp, None, 1);
        assert!(cp.units_in(&world).is_none());
        let key = cp.ensure_units(&mut world);
        world.ai_units_states_mut().get_mut(key).unwrap().held.insert(41);
        Event::Swaps(&swaps).record(&mut world, cp, None, 2);
        let state = cp.units_in(&world).unwrap();
        assert!(state.held.is_empty());
        assert_eq!(
            state.events.iter().copied().map(UnitsEvent::from).map(|e| (e.unit, e.other, e.time)).collect::<Vec<_>>(),
            [(41, 42, 2), (42, 43, 2)]
        );
    }

    #[test]
    fn damage_always_stamps_the_player_even_when_there_is_no_unit_to_notify() {
        let mut world = World::new();
        let cp = CpHandle(world.register_unplaced_player(Box::new(Player::new_computer())));
        let hit = |unit| Event::Unit(unit, Notice::Damage { attacker_player: 0, amount: 2, lost: 0 });
        hit(UnitHandle::fixture(usize::MAX)).deliver(&mut world, cp, None, -8);
        assert_eq!(world.player_by_handle(cp.0).unwrap().computer().unwrap().fields.last_damaged_time, -8);
        assert!(cp.units_in(&world).is_none());
        cp.ensure_units(&mut world);
        hit(UnitHandle::fixture(usize::MAX)).deliver(&mut world, cp, Some(None), 42);
        assert_eq!(world.player_by_handle(cp.0).unwrap().computer().unwrap().fields.last_damaged_time, 42);
        assert!(cp.units_in(&world).unwrap().events.is_empty());
    }

    #[test]
    fn damage_credit_requires_a_published_player_and_live_computer_state() {
        let mut world = World::new();
        let slot = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new_computer());
        let cp = CpHandle(world.name_player(&mut player));
        player.objects.computer_player = Some(cp.0);
        world.set_player(slot, player);
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 3;
        fn roster<'a>(h: &'a crate::world::view_tests::FakeWorld, world: &'a World) -> Option<Roster<'a>> {
            Some(Roster::Published(crate::world::WorldView::fixture(h).in_arena(world)))
        }
        let dealt = || Notification::Dealt { attacker: slot, victim: UnitHandle::fixture(12), amount: 7 };
        assert!(dealt().resolve(&world, roster(&header, &world)).is_none());
        cp.ensure_units(&mut world);
        assert!(dealt().resolve(&world, Roster::current(&world)).is_none());
        header.rts.num_players = 2;
        assert!(dealt().resolve(&world, roster(&header, &world)).is_none());
        header.rts.num_players = 3;
        let (receiver, event) = dealt().resolve(&world, roster(&header, &world)).unwrap();
        assert_eq!(receiver, cp);
        assert!(matches!(event, Event::Unit(unit, Notice::Dealt(7)) if unit.raw() == 12));
        assert!(Notification::To(cp, event).resolve(&world, None).is_some());
        world.set_player(slot, Box::new(Player::new()));
        assert!(dealt().resolve(&world, roster(&header, &world)).is_none());
    }

    #[test]
    fn player_events_keep_flare_coordinates_and_ignore_observers_and_absent_state() {
        let mut world = World::new();
        let mut receiver = Box::new(Player::new_computer());
        let cp = CpHandle(world.name_player(&mut receiver));
        world.set_player(PlayerId::new(1).unwrap(), receiver);
        world.set_standalone_rate(1, 1.);
        let mut sender = Box::new(Player::new());
        sender.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
        let from = world.name_player(&mut sender);
        world.set_player(PlayerId::new(3).unwrap(), sender);
        receive_flare(&mut world, Some(cp.0), Some(from), (11, 12));
        assert!(cp.units_in(&world).is_none());
        cp.ensure_units(&mut world);
        receive_flare(&mut world, Some(cp.0), Some(from), (17, 41));
        world.player_by_handle_mut(cp.0).unwrap().rts.observer_mode = true;
        receive_flare(&mut world, Some(cp.0), Some(from), (1, 2));
        let events = &cp.units_in(&world).unwrap().events;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].what, Happened::Flare { player: PlayerId::new(3).unwrap(), x: 17, y: 41 });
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
        use crate::world::WorldView;
        let mut w = World::new();
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 6;
        let mut seats = Vec::new();
        for i in 0..6 {
            let mut p = Box::new(Player::new_computer());
            p.rts.player_id = crate::ids::PlayerId::from_index(i).unwrap();
            p.rts.observer_mode = i == 4;
            if i == 1 {
                for enemy in [0, 1, 2, 4, 5] {
                    p.saved.enemies[enemy] = 1;
                }
            }
            let cp = CpHandle(w.name_player(&mut p));
            if published {
                p.objects.computer_player = Some(cp.0);
                header.rts.players[i] = Some(cp.0);
            }
            w.set_player(PlayerId::new(i as u8).unwrap(), p);
            cp.ensure_units(&mut w);
            seats.push(cp);
        }
        attack_players(&mut w, 1, true); // Staged players cannot receive orders.
        let mut saved = w.physics_snapshot(None);
        saved.game_time = 153;
        w.install_legacy_physics(saved);
        w.set_standalone_rate(1, 1.);
        if published {
            crate::world::game_hooks::GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
        }
        attack_players(&mut w, 1, false);
        attack_players(&mut w, 1, true);
        for (i, cp) in seats.into_iter().enumerate() {
            let events = &cp.units_in(&w).unwrap().events;
            assert!(events.iter().all(|e| e.time == if published { 0 } else { 153 }));
            let target = PlayerId::new(1).unwrap();
            let kinds = events.iter().map(|e| e.what).collect::<Vec<_>>();
            match i {
                0 | 4 => assert!(kinds.is_empty()),
                2 | 5 => assert_eq!(kinds, [Happened::AttackPlayer(target); 2]),
                _ => assert_eq!(kinds, [Happened::DefendPlayer(target)]),
            }
            assert!(events.iter().all(|e| e.unit == 0));
        }
    }

    #[test]
    fn events_use_the_supplied_world_and_keep_damage_and_removal_rules_distinct() {
        let mut world = World::new();
        let me = PlayerId::new(1).unwrap();
        let enemy = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new_computer());
        player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        player.saved.enemies[2] = 1;
        let cp = CpHandle(world.name_player(&mut player));
        world.set_player(me, player);
        let mut other = Box::new(Player::new());
        other.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        world.set_player(enemy, other);
        let key = cp.ensure_units(&mut world);
        let state = world.ai_units_states_mut().get_mut(key).unwrap();
        state.held.insert(42);
        state.danger_begin(4, 4);
        let mut map = Box::new(Map::new(1.0));
        map.rts.size = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        world.install_map(map);
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        class.fields.unit_type = ClassId::new(55);
        world.unit_classes_mut().insert(ClassId::new(3), class);
        let mut attacker = Box::new(Unit::new(true));
        attacker.rts.unit_id = 43;
        attacker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        attacker.rts.player = Some(me);
        attacker.rts.tile_xy = Some([0, 0]);
        attacker.unit.hit_points = 0;
        let (attacker_id, _) = world.units_mut().insert(attacker, false);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = 42;
        unit.rts.player = Some(me);
        unit.rts.tile = Some(TilePos::new(0, 0));
        unit.rts.tile_xy = Some([0, 0]);
        unit.unit.hit_points = 1;
        unit.unit.unit_class = Some(ClassId::new(3));
        unit.complex.last_attacker = Some(attacker_id);
        let (id, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);

        Event::Unit(handle, Notice::Status(UnitStatus::Idle)).record(&mut world, cp, None, 10);
        world.set_standalone_rate(1, 1.);
        let notify = |world: &mut World, time, event: Notification<'_>| {
            let mut saved = world.physics_snapshot(None);
            saved.game_time = time;
            world.install_legacy_physics(saved);
            event.notify(world);
        };
        let hit = Notice::Damage { attacker_player: 2, amount: 3, lost: 0 };
        let dealt = |amount| Notification::Dealt { attacker: me, victim: handle, amount };
        let taken = || Notification::To(cp, Event::Unit(handle, Notice::Taken));
        notify(&mut world, 20, Notification::To(cp, Event::Unit(handle, hit)));
        notify(&mut world, 30, dealt(8));
        notify(&mut world, 40, taken());
        Notice::Status(UnitStatus::Idle).record(&mut world, cp, id, None, 50);
        world.units_mut().get_mut(id).unwrap().rts.player = Some(enemy);
        notify(&mut world, 60, dealt(5));
        notify(&mut world, 70, taken());
        assert_eq!(world.player(me).unwrap().computer().unwrap().fields.last_damaged_time, 20);
        let state = world.ai_units_states().get(key).unwrap();
        assert_eq!(
            state.events.iter().copied().map(UnitsEvent::from).map(|e| (e.kind, e.time)).collect::<Vec<_>>(),
            [
                (UnitEventKind::Idle, 10),
                (UnitEventKind::Attacked, 20),
                (UnitEventKind::Died, 40),
                (UnitEventKind::Converted, 70)
            ]
        );
        assert_eq!(state.events[1].what, Happened::Attacked { attacker: None, player: 2, damage: 3 });
        assert_eq!(
            state.events[2].what,
            Happened::Died { killer: Some(43), unit_type: Some(ClassId::new(55)), tile: Some([0, 0]) }
        );
        assert_eq!(state.trades.get(&(0, 0)), Some(&Trade { lost: 3, dealt: 5 }));
        assert_eq!(state.hurt, [(0, 20)]);
        assert!(!state.held.contains(&42));
    }
}
