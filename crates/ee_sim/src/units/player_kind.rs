//! A player's kind (player/tech round 9: EEPlayer's family without a vtable). The original's EEHumanPlayer and
//! EEComputerPlayer overrode 25 of EEPlayer's virtuals; the kind is now a tag in the player's first record
//! ([`EeUnitsPlayerKind`], where the vtable pointer was, so no other record moved) and each overridden call is a match
//! on it here: a computer player's body (ee_sim cp player_game.rs, which calls the player's own body below directly),
//! else the player's own (over the player's records, or nothing where the original's was empty).

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64
#![cfg_attr(test, allow(dead_code, unused_variables, unused_imports))] // the bodies are the game's (not(test))

#[cfg(not(test))]
use crate::cp::player_game as cp;
use crate::game_ids::ResourceType;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, PlayerHandle, UnitHandle};

/// What kind of player an `EEPlayer` is (`EeUnitsPlayerKind::kind`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EeUnitsPlayerKindTag {
    /// constructing or destroying (the original's EEPlayer vtable: every override inactive)
    #[default]
    Plain = 0,
    /// a human player (was EEHumanPlayer)
    Human = 1,
    /// a computer player (an EEComputerPlayer)
    Computer = 2,
}

/// A player's kind tag (`Plain`, `Human`, or `Computer`).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeUnitsPlayerKind {
    pub kind: EeUnitsPlayerKindTag,
}

/// `player`'s kind (`Plain` for none).
pub fn kind_of(world: &crate::World, player: impl crate::ids::PlayerKey) -> EeUnitsPlayerKindTag {
    world.player_by_handle(player).map_or(EeUnitsPlayerKindTag::Plain, |pl| pl.kind.kind)
}

/// An event can follow a unit's present owner, a slot during a swap walk,
/// or the player pinned before a previous callback. A missing slot skips
/// notification, while an orphaned unit still takes the ordinary path.
pub(crate) enum Recipient {
    Player(Option<PlayerHandle>),
    Unit(UnitHandle),
    Slot(usize),
}

impl crate::cp::Selection for Recipient {
    type Matched<'w> = (Option<PlayerHandle>, Option<&'w crate::world::Player>);

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        let player = match self {
            Self::Player(player) => player,
            Self::Unit(unit) => super::player_units::Roster::OwnerOf(Some(unit)).resolve_key(world),
            Self::Slot(slot) => Some(crate::app::active::player_at(world, slot)?),
        };
        Some((player, world.player_by_handle(player).filter(|p| p.is_computer())))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The player's own bodies (EEPlayer's), which a computer player's bodies call too

/// Production charges follow the linked controller, which can differ
/// from the public player kind while a player is being installed.
pub(super) fn charge_resource_in(world: &mut crate::World, player: PlayerHandle, resource: ResourceType, amount: i32) {
    let computer = super::player::with_player_mut_in(world, player, |pl| {
        super::player_objects::take_resource(pl, resource, amount)
    });
    if computer == Some(true) && amount > 0 {
        debit_stock(world, player, resource, amount);
    }
}

/// The stock belongs to the installed player. A staged handle can have
/// a kind and AI state before its slot owns any resources.
pub(super) fn debit_stock(world: &mut crate::World, player: PlayerHandle, resource: ResourceType, amount: i32) {
    super::player::with_player_mut_in(world, super::player::PlayerLookup::SlotOf(Some(player)), |pl| {
        let stock = &mut pl.saved.resource_caps[resource.index()];
        *stock = stock.wrapping_sub(amount);
    });
}

/// Charge an order that enters without an existing player edit.
#[cfg(not(test))]
pub fn pay(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    tech: Option<crate::ids::TechNodeId>,
    unit_type: ClassId,
    fraction: f32,
    sim_world: &mut crate::World,
) {
    super::player::PlayerEdit::run(
        owner,
        player,
        |edit| cp::pay_in(edit.world, player, tech, Some(unit_type), fraction),
        sim_world,
    );
}

/// Base bookkeeping also used by computer players before their AI notifications.
#[cfg(not(test))]
pub(crate) fn own_unit_placed(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    if let Some(refs) = super::player::refs_of(owner, Some(player)) {
        super::player::with_ref(&refs, |p| p.unit_placed(owner, unit, sim_world));
    }
}
#[cfg(not(test))]
pub(crate) fn own_unit_taken(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit: UnitHandle,
    swapped: bool,
    sim_world: &mut crate::World,
) {
    if let Some(refs) = super::player::refs_of(owner, Some(player)) {
        super::player::with_ref(&refs, |p| p.unit_taken(owner, unit, swapped, sim_world));
    }
}
#[cfg(not(test))]
pub(crate) fn own_unit_completed(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    if let Some(refs) = super::player::refs_of(owner, Some(player)) {
        super::player::with_ref(&refs, |p| p.unit_completed(owner, unit, sim_world));
    }
}

#[cfg(not(test))]
pub(crate) fn own_clear(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    sim_world: &mut crate::World,
) {
    crate::units::player_body::clear(&mut crate::units::group_host::GameGroups::for_owner(owner), p, sim_world);
}

/// `EEPlayer::UnitsSwapped`: replace handles in physics order.
pub fn own_units_swapped(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    swaps: &[(crate::ids::UnitHandle, crate::ids::UnitHandle)],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    {
        crate::units::player_body::game::player_units_swapped(owner, p, swaps, sim_world);
    }
    #[cfg(test)]
    let _ = (owner, p, swaps);
}

// ---------------------------------------------------------------------------------------------------------------
// The overridden calls: a match on the kind

/// Credit installed stock and log income before updating computer-player counters.
pub fn add_resource_in(world: &mut crate::World, player: PlayerHandle, resource: ResourceType, amount: i32) {
    super::player::with_player_mut_in(world, super::player::PlayerLookup::SlotOf(Some(player)), |pl| {
        let stock = &mut pl.saved.resource_caps[resource.index()];
        *stock = stock.wrapping_add(amount);
        pl.ai_session().log.income(pl, resource, amount);
    });
    #[cfg(not(test))]
    if let Some(pl) = world.player_by_handle(player).filter(|p| p.is_computer()) {
        cp::record_income(world, pl, resource, amount);
    }
}

/// Computer players only pay positive amounts. Human and plain players
/// also accept negative debits as refunds.
pub fn take_resource_in(world: &mut crate::World, player: PlayerHandle, resource: ResourceType, amount: i32) {
    if amount > 0 || kind_of(world, player) != EeUnitsPlayerKindTag::Computer {
        debit_stock(world, player, resource, amount);
    }
}

/// Detach an active unit. Computer players also change its AI state.
pub(crate) fn detach_in(world: &mut crate::World, player: Option<PlayerHandle>, unit: Option<UnitHandle>) {
    let computer = world.player_by_handle(player).is_some_and(|p| p.kind.kind == EeUnitsPlayerKindTag::Computer);
    let Some(unit) = super::rec::unit_mut_in(world, unit) else { return };
    if computer {
        if unit.rts.object_kind.is_complex() {
            crate::cp::player_ops::detach_unit(&mut unit.complex);
        }
    } else {
        unit.complex.is_detached_from_ai = true;
    }
}

#[test]
fn only_computer_owned_complex_units_enter_the_detached_state() {
    let mut w = crate::World::new();
    for (kind, complex, detached, expected) in [
        (EeUnitsPlayerKindTag::Human, true, true, 45),
        (EeUnitsPlayerKindTag::Computer, false, false, 45),
        (EeUnitsPlayerKindTag::Computer, true, true, 290008),
    ] {
        let mut p = Box::new(crate::world::Player::new());
        p.kind.kind = kind;
        let player = w.register_unplaced_player(p);
        let mut unit = Box::new(crate::world::unit::Unit::new(complex));
        unit.rts.object_kind =
            if complex { super::kinds::ObjectKind::ComplexUnit } else { super::kinds::ObjectKind::RtsUnit };
        unit.complex.ai_state = 45;
        let (id, handle) = w.units_mut().insert(unit, false);
        detach_in(&mut w, Some(player), Some(handle));
        let c = &w.units().get(id).unwrap().complex;
        assert_eq!((c.is_detached_from_ai, c.ai_state), (detached, expected));
    }
}

/// Safe internal `CanProduce` dispatch on `player`.
#[cfg(not(test))]
pub fn can_produce(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    tech_cls_cnt: (Option<TechnologyId>, Option<ClassId>, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::ByteText>,
    sim_world: &mut crate::World,
) -> bool {
    super::player::PlayerEdit::run(
        owner,
        p,
        |edit| can_produce_in(edit.world, p, tech_cls_cnt, check_cost, wonder_mode, reason),
        sim_world,
    )
}

/// Use the live kind tag even if a computer link is still staged.
#[cfg(not(test))]
pub(super) fn can_produce_in(
    world: &mut crate::World,
    player: PlayerHandle,
    order: (Option<TechnologyId>, Option<ClassId>, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::ByteText>,
) -> bool {
    if let Some(computer) = world.player_by_handle(player).filter(|p| p.is_computer()).map(|p| p.handle()) {
        cp::can_produce_in(world, computer, order, check_cost, wonder_mode, reason)
    } else {
        super::player_econ::game::approved_production(world, Some(player), order, check_cost, wonder_mode, reason)
            .is_some()
    }
}

/// `UnitPlaced(unit)`.
#[cfg(not(test))]
pub fn unit_placed(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    let computer = cp::Cp::controller(owner, p, sim_world);
    if let Some(cp) = computer {
        cp::unit_placed_in(cp, unit, sim_world);
    } else {
        own_unit_placed(owner, p, unit, sim_world);
    }
}

/// `UnitTaken(unit, swapped)`.
#[cfg(not(test))]
pub fn unit_taken(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    swapped: bool,
    sim_world: &mut crate::World,
) {
    notify_taken(owner, Recipient::Unit(unit), unit, swapped, sim_world);
}

/// Scenario depletion attributes the removal to the player observed at
/// depletion, even if a callback has since transferred the resource.
#[cfg(not(test))]
pub(crate) fn resource_taken(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    notify_taken(owner, Recipient::Player(player), unit, false, sim_world);
}

#[cfg(not(test))]
fn notify_taken(
    owner: &dyn crate::world::game_hooks::GameWorld,
    target: Recipient,
    unit: UnitHandle,
    swapped: bool,
    sim_world: &mut crate::World,
) {
    let Some(recipient) = cp::recipient(owner, target, |_, _| (), sim_world) else { return };
    if let Some((cp, ())) = recipient.computer {
        cp::unit_taken_in(cp, unit, swapped, sim_world);
    } else if let Some(player) = recipient.player {
        own_unit_taken(owner, player, unit, swapped, sim_world);
    }
}

/// A stranded unit remains retained while its saved id is on the AI kill list.
pub(crate) struct Stranded {
    pub player: PlayerHandle,
    pub unit: Option<UnitHandle>,
}

impl super::player::PlayerMutation for Stranded {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let mut step = super::step::UnitStep::new(world, self.unit, false);
        let id = step.key.map_or(u32::MAX, |_| step.id);
        step.retain();
        let player = world.player_by_handle_mut(self.player).expect("registered player");
        player.computer_mut().expect("computer player").fields.lists_mut().kill.push(id);
    }
}

/// Computer players maintain resource centres instead of refreshing town patrols.
#[cfg(not(test))]
pub fn refresh_town_groups_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    use super::player_areas::Areas;
    super::player_native::OwnedPlayerAreas { owner, player }
        .refresh_towns(super::player_rest::TownRefresh::Normal, sim_world);
}

#[cfg(not(test))]
pub fn clear(owner: &dyn crate::world::game_hooks::GameWorld, p: PlayerHandle, sim_world: &mut crate::World) {
    if let Some(cp) = cp::Cp::controller(owner, p, sim_world) {
        cp::clear_in(cp, sim_world);
    } else {
        own_clear(owner, p, sim_world);
    }
}

#[test]
fn resource_debits_distinguish_installed_stock_and_the_two_computer_flags() {
    use crate::ids::PlayerId;
    use crate::world::game_hooks::WorldStore;

    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new_computer());
    pl.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    pl.kind.kind = EeUnitsPlayerKindTag::Computer;
    pl.saved.resource_caps[2] = 40;
    let player = world.register_unplaced_player(pl);
    let store = WorldStore::new(world);
    let stock = || store.inspect(|world| world.player_by_handle(player).unwrap().saved.resource_caps[2]);
    store.update(|w| take_resource_in(w, player, ResourceType::FOOD, 5));
    assert_eq!(stock(), 40, "staged players have no installed stock");
    store.update(|world| world.install_player_from_handle(PlayerId::new(1).unwrap(), player));
    store.update(|w| take_resource_in(w, player, ResourceType::FOOD, 5));
    store.update(|w| take_resource_in(w, player, ResourceType::FOOD, -3));
    assert_eq!(stock(), 35);
    store.inspect(|world| world.shared.log.start());
    store.update(|world| add_resource_in(world, player, ResourceType::FOOD, 5));
    assert_eq!(stock(), 40);
    assert_eq!(store.inspect(|world| world.shared.log.take(1).income[2]), 5);
    store.update(|world| {
        let pl = world.player_by_handle_mut(player).unwrap();
        pl.kind.kind = EeUnitsPlayerKindTag::Human;
        pl.objects.computer_player = Some(PlayerHandle::fixture(1));
    });
    store.update(|w| take_resource_in(w, player, ResourceType::FOOD, -3));
    assert_eq!(stock(), 43, "public dispatch uses the kind tag");
    store.update(|world| {
        charge_resource_in(world, player, ResourceType::FOOD, -3);
        charge_resource_in(world, player, ResourceType::FOOD, 4);
    });
    assert_eq!(stock(), 39, "production charges follow the linked computer player");
}

#[test]
fn recipients_follow_unit_transfers_but_keep_pinned_and_staged_players() {
    use crate::cp::Selection;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.kind.kind = EeUnitsPlayerKindTag::Computer;
    let handle = world.register_unplaced_player(ai);
    let mut member = Box::new(crate::world::Unit::new(false));
    member.rts.player = Some(slot);
    let (id, unit) = world.units_mut().insert(member, false);
    let lookup = |world: &crate::World, source: Recipient| {
        source.read_in(world, |_, (player, cp)| (player, cp.map(crate::world::Player::handle)))
    };
    assert_eq!(lookup(&world, Recipient::Player(Some(handle))), Some((Some(handle), Some(handle))));
    assert_eq!(lookup(&world, Recipient::Slot(1)), None);
    world.install_player_from_handle(slot, handle);
    assert_eq!(lookup(&world, Recipient::Slot(1)), Some((Some(handle), Some(handle))));
    assert_eq!(lookup(&world, Recipient::Unit(unit)), Some((Some(handle), Some(handle))));
    world.units_mut().get_mut(id).unwrap().rts.player = None;
    assert_eq!(lookup(&world, Recipient::Unit(unit)), Some((None, None)));
    assert_eq!(lookup(&world, Recipient::Player(Some(handle))), Some((Some(handle), Some(handle))));
    world.player_by_handle_mut(handle).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
    assert_eq!(lookup(&world, Recipient::Player(Some(handle))), Some((Some(handle), None)));
}

#[test]
fn stranded_notice_retains_the_same_generation_it_queues() {
    use super::player::PlayerMutation;
    let mut world = crate::World::new();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.computer_mut().unwrap().fields.lists = Some(Box::default());
    let player = world.register_unplaced_player(ai);
    let mut member = Box::new(crate::world::Unit::new(false));
    member.rts.unit_id = 0x62;
    let (id, unit) = world.units_mut().insert(member, false);
    Stranded { player, unit: Some(unit) }.apply_in(&mut world);
    Stranded { player, unit: None }.apply_in(&mut world);
    assert_eq!(world.units().holders(id), Some(2));
    let cp = world.player_by_handle(player).unwrap().computer().unwrap();
    assert_eq!(cp.fields.lists().kill, [0x62, u32::MAX]);
}
