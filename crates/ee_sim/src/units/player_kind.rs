//! A player's kind (player/tech round 9: EEPlayer's family without a vtable). The original's EEHumanPlayer and
//! EEComputerPlayer overrode 25 of EEPlayer's virtuals; the kind is now a tag in the player's first record
//! ([`EeUnitsPlayerKind`], where the vtable pointer was, so no other record moved) and each overridden call is a match
//! on it here: a computer player's body (ee_sim cp player_game.rs, which calls the player's own body below directly),
//! else the player's own (EEPlayer's: Rust over the player's records, or nothing where the original's was empty).
//! The C++ callers call these exports directly.

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64
#![cfg_attr(test, allow(dead_code, unused_variables, unused_imports))] // the bodies are the game's (not(test))

#[cfg(not(test))]
use crate::cp::player_game as cp;

/// What kind of player an `EEPlayer` is (`EeUnitsPlayerKind::mKind`).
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
    pub mKind: EeUnitsPlayerKindTag,
}

/// Player `p`'s kind (`Plain` for none).
pub fn kind_of(world: &crate::World, p: u64) -> EeUnitsPlayerKindTag {
    crate::units::player::with_player_in(world, p, |pl| pl.kind.mKind).unwrap_or(EeUnitsPlayerKindTag::Plain)
}

/// An event can follow a unit's present owner, a slot during a swap walk,
/// or the player pinned before a previous callback. A missing slot skips
/// notification, while an orphaned unit still takes the ordinary path.
pub(crate) enum Recipient {
    Player(u64),
    Unit(u64),
    Slot(usize),
}

impl crate::cp::Selection for Recipient {
    type Matched<'w> = (u64, Option<&'w crate::world::Player>);

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        let player = match self {
            Self::Player(player) => player,
            Self::Unit(unit) => super::player_units::Roster::OwnerOf(unit).resolve(world),
            Self::Slot(slot) => crate::app::active::player_at(world, slot)?,
        };
        Some((player, world.player_by_handle(player).filter(|p| p.is_computer())))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The player's own bodies (EEPlayer's), which a computer player's bodies call too

/// Production charges follow the linked controller, which can differ
/// from the public player kind while a player is being installed.
pub(super) fn charge_resource_in(world: &mut crate::World, player: u64, index: i32, amount: i32) {
    let computer = super::player::with_player_mut_in(world, player, |pl| {
        super::player_objects::take_resource(pl, i64::from(index), amount)
    });
    if computer == Some(true) && amount > 0 {
        debit_stock(world, player, index, amount);
    }
}

/// The stock belongs to the installed player. A staged handle can have
/// a kind and AI state before its slot owns any resources.
pub(super) fn debit_stock(world: &mut crate::World, player: u64, index: i32, amount: i32) {
    super::player::with_player_mut_in(world, super::player::PlayerLookup::SlotOf(player), |pl| {
        let stock = &mut pl.saved.mResourceCaps[index as usize];
        *stock = stock.wrapping_sub(amount);
    });
}

/// `EEPlayer::CanProduce`.
pub fn own_can_produce(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: u64,
    order: (i32, i32, i32),
    check: bool,
    wonder: i32,
    reason: Option<&mut ee_base::ustring::UWideString>,
) -> bool {
    #[cfg(not(test))]
    return crate::units::player::refs_of(owner, p)
        .is_some_and(|refs| refs.economy(|e| e.can_produce(owner, order, check, wonder, reason)));
    #[cfg(test)]
    false
}

/// `EEPlayer::Pay`.
pub fn own_pay(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, tech: u64, unit_type: i32, fraction: f32) {
    #[cfg(not(test))]
    if let Some(refs) = crate::units::player::refs_of(owner, p) {
        refs.economy(|e| e.pay(tech, unit_type, fraction));
    }
}

/// `EEPlayer::PayImprovement`.
pub fn own_pay_improvement(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, class: u64, improvement: i32) {
    #[cfg(not(test))]
    if let Some(refs) = crate::units::player::refs_of(owner, p) {
        refs.economy(|e| e.pay_improvement(class, improvement));
    }
}

/// Base bookkeeping also used by computer players before their AI notifications.
#[cfg(not(test))]
pub(crate) fn own_unit_placed(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    if let Some(refs) = super::player::refs_of(owner, player) {
        super::player::with_ref(&refs, |p| p.unit_placed(owner, unit));
    }
}
#[cfg(not(test))]
pub(crate) fn own_unit_taken(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64, swapped: bool) {
    if let Some(refs) = super::player::refs_of(owner, player) {
        super::player::with_ref(&refs, |p| p.unit_taken(owner, unit, swapped));
    }
}
#[cfg(not(test))]
pub(crate) fn own_unit_completed(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    if let Some(refs) = super::player::refs_of(owner, player) {
        super::player::with_ref(&refs, |p| p.unit_completed(owner, unit));
    }
}

#[cfg(not(test))]
pub(crate) fn own_clear(owner: &dyn crate::world::game_hooks::GameWorld, p: u64) {
    crate::units::player_body::clear(&mut crate::units::group_host::GameGroups::for_owner(owner), p);
}

/// `EEPlayer::UnitsSwapped`: replace handles in physics order.
pub fn own_units_swapped(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, swaps: &[(u64, u64)]) {
    #[cfg(not(test))]
    {
        crate::units::player_body::game::ee_units_player_units_swapped(owner, p, swaps);
    }
    #[cfg(test)]
    let _ = (owner, p, swaps);
}

// ---------------------------------------------------------------------------------------------------------------
// The overridden calls: a match on the kind

/// Credit installed stock and log income before updating computer-player counters.
pub fn add_resource_in(world: &mut crate::World, player: u64, index: i32, amount: i32) {
    super::player::with_player_mut_in(world, super::player::PlayerLookup::SlotOf(player), |pl| {
        let stock = &mut pl.saved.mResourceCaps[index as usize];
        *stock = stock.wrapping_add(amount);
        pl.ai_session().shared.log.income(pl, index, amount);
    });
    #[cfg(not(test))]
    if let Some(pl) = world.player_by_handle(player).filter(|p| p.is_computer()) {
        cp::record_income(pl, index, amount);
    }
}

/// Computer players only pay positive amounts. Human and plain players
/// also accept negative debits as refunds.
pub fn take_resource_in(world: &mut crate::World, player: u64, index: i32, amount: i32) {
    if amount > 0 || kind_of(world, player) != EeUnitsPlayerKindTag::Computer {
        debit_stock(world, player, index, amount);
    }
}

/// Detach an active unit. Computer players also change its AI state.
pub(crate) fn detach_in(world: &mut crate::World, player: u64, unit: u64) {
    let computer = world.player_by_handle(player).is_some_and(|p| p.kind.mKind == EeUnitsPlayerKindTag::Computer);
    let Some(unit) = super::rec::unit_mut_in(world, unit) else { return };
    if computer {
        if unit.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT {
            crate::cp::player_ops::detach_unit(&mut unit.complex);
        }
    } else {
        unit.complex.mIsDetachedFromAI = true;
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
        p.kind.mKind = kind;
        let player = w.register_unplaced_player(p);
        let mut unit = Box::new(crate::world::unit::Unit::new(complex));
        unit.rts.mObjectKind.mValue = if complex { super::kinds::EE_OBJECT_COMPLEX_UNIT } else { 0 };
        unit.complex.mAIState = 45;
        let (id, handle) = w.units_mut().insert(unit, false);
        detach_in(&mut w, player, handle);
        let c = &w.units().get(id).unwrap().complex;
        assert_eq!((c.mIsDetachedFromAI, c.mAIState), (detached, expected));
    }
}

/// Safe internal `CanProduce` dispatch on `player`.
#[cfg(not(test))]
pub fn can_produce(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: u64,
    tech_cls_cnt: (i32, i32, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::UWideString>,
) -> bool {
    if let Some(cp) = cp::Cp::controller(owner, p) {
        cp::can_produce(cp, tech_cls_cnt, check_cost, wonder_mode, reason)
    } else {
        own_can_produce(owner, p, tech_cls_cnt, check_cost, wonder_mode, reason)
    }
}

/// `UnitPlaced(unit)`.
#[cfg(not(test))]
pub fn unit_placed(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, unit: u64) {
    if let Some(cp) = cp::Cp::controller(owner, p) {
        cp::unit_placed_in(cp, unit);
    } else {
        own_unit_placed(owner, p, unit);
    }
}

/// `UnitTaken(unit, swapped)`.
#[cfg(not(test))]
pub fn unit_taken(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, swapped: bool) {
    notify_taken(owner, Recipient::Unit(unit), unit, swapped);
}

/// Scenario depletion attributes the removal to the player observed at
/// depletion, even if a callback has since transferred the resource.
#[cfg(not(test))]
pub(crate) fn resource_taken(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    notify_taken(owner, Recipient::Player(player), unit, false);
}

#[cfg(not(test))]
fn notify_taken(owner: &dyn crate::world::game_hooks::GameWorld, target: Recipient, unit: u64, swapped: bool) {
    let Some(recipient) = cp::recipient(owner, target, |_, _| ()) else { return };
    if let Some((cp, ())) = recipient.computer {
        cp::unit_taken_in(cp, unit, swapped);
    } else {
        own_unit_taken(owner, recipient.player, unit, swapped);
    }
}

/// `UnitCompleted(unit)`.
#[cfg(not(test))]
pub fn unit_completed(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, unit: u64) {
    if let Some(cp) = cp::Cp::controller(owner, p) {
        cp::unit_completed_in(cp, unit);
    } else {
        own_unit_completed(owner, p, unit);
    }
}

/// `DamageTaken(attacker, amount, unit)`.
#[cfg(not(test))]
pub(super) fn damage_taken(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, hit: (u32, i32)) -> Option<u64> {
    cp::damage_taken_in(owner, (hit.0 as i32, hit.1), unit)
}

/// A stranded unit remains retained while its saved id is on the AI kill list.
pub(crate) struct Stranded {
    pub player: u64,
    pub unit: u64,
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

#[cfg(not(test))]
pub(crate) fn unit_stranded(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    let Some(recipient) = cp::recipient(owner, Recipient::Unit(unit), |_, _| ()) else { return };
    if let Some((cp, ())) = recipient.computer {
        cp::unit_stranded_in(cp, unit);
    }
}

/// Resolve the recipient and its dispatch kind together after the previous
/// notification. Every recipient gets the original ordered pairs.
#[cfg(not(test))]
pub(crate) fn notify_swaps(owner: &dyn crate::world::game_hooks::GameWorld, slot: usize, pairs: &[(u64, u64)]) {
    let Some(recipient) = cp::recipient(owner, Recipient::Slot(slot), |_, _| ()) else { return };
    if let Some((cp, ())) = recipient.computer {
        cp::units_swapped_in(cp, pairs);
    } else {
        own_units_swapped(owner, recipient.player, pairs);
    }
}

#[cfg(not(test))]
pub use crate::cp::player_game::{epoch_media, pay, pay_improvement};

/// Computer players maintain resource centres instead of refreshing town patrols.
#[cfg(not(test))]
pub fn refresh_town_groups_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) {
    use super::player_areas::Areas;
    super::player_native::OwnedPlayerAreas { owner, player }.refresh_towns(super::player_rest::TownRefresh::Normal);
}

#[cfg(not(test))]
pub fn clear(owner: &dyn crate::world::game_hooks::GameWorld, p: u64) {
    if let Some(cp) = cp::Cp::controller(owner, p) {
        cp::clear_in(cp);
    } else {
        own_clear(owner, p);
    }
}

#[test]
fn resource_debits_distinguish_installed_stock_and_the_two_computer_flags() {
    use crate::ids::PlayerId;
    use crate::units::player_objects::ComputerPlayerHandle;
    use crate::world::game_hooks::WorldStore;

    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new_computer());
    pl.rts.mPlayerID = 1;
    pl.kind.mKind = EeUnitsPlayerKindTag::Computer;
    pl.saved.mResourceCaps[2] = 40;
    let player = world.register_unplaced_player(pl);
    let store = WorldStore::new(world);
    let stock = || store.inspect(|world| world.player_by_handle(player).unwrap().saved.mResourceCaps[2]);
    store.update(|w| take_resource_in(w, player, 2, 5));
    assert_eq!(stock(), 40, "staged players have no installed stock");
    store.update(|world| world.install_player_from_handle(PlayerId::new(1).unwrap(), player));
    store.update(|w| take_resource_in(w, player, 2, 5));
    store.update(|w| take_resource_in(w, player, 2, -3));
    assert_eq!(stock(), 35);
    store.inspect(|world| world.shared.log.writer().open(Default::default()));
    store.update(|world| add_resource_in(world, player, 2, 5));
    assert_eq!(stock(), 40);
    assert_eq!(store.inspect(|world| world.shared.log.writer().take(1).income[2]), 5);
    store.update(|world| {
        let pl = world.player_by_handle_mut(player).unwrap();
        pl.kind.mKind = EeUnitsPlayerKindTag::Human;
        pl.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(1);
    });
    store.update(|w| take_resource_in(w, player, 2, -3));
    assert_eq!(stock(), 43, "public dispatch uses the kind tag");
    store.update(|world| {
        charge_resource_in(world, player, 2, -3);
        charge_resource_in(world, player, 2, 4);
    });
    assert_eq!(stock(), 39, "production charges follow the linked computer player");
}

#[test]
fn recipients_follow_unit_transfers_but_keep_pinned_and_staged_players() {
    use crate::cp::Selection;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.kind.mKind = EeUnitsPlayerKindTag::Computer;
    let handle = world.register_unplaced_player(ai);
    let mut member = Box::new(crate::world::Unit::new(false));
    member.rts.mPlayer = Some(slot);
    let (id, unit) = world.units_mut().insert(member, false);
    let lookup = |world: &crate::World, source: Recipient| {
        source.read_in(world, |_, (player, cp)| (player, cp.map(crate::world::Player::as_handle)))
    };
    assert_eq!(lookup(&world, Recipient::Player(handle)), Some((handle, Some(handle))));
    assert_eq!(lookup(&world, Recipient::Slot(1)), None);
    world.install_player_from_handle(slot, handle);
    assert_eq!(lookup(&world, Recipient::Slot(1)), Some((handle, Some(handle))));
    assert_eq!(lookup(&world, Recipient::Unit(unit)), Some((handle, Some(handle))));
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = None;
    assert_eq!(lookup(&world, Recipient::Unit(unit)), Some((0, None)));
    assert_eq!(lookup(&world, Recipient::Player(handle)), Some((handle, Some(handle))));
    world.player_by_handle_mut(handle).unwrap().kind.mKind = EeUnitsPlayerKindTag::Human;
    assert_eq!(lookup(&world, Recipient::Player(handle)), Some((handle, None)));
}

#[test]
fn stranded_notice_retains_the_same_generation_it_queues() {
    use super::player::PlayerMutation;
    let mut world = crate::World::new();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.computer_mut().unwrap().fields.mLists = Some(Box::default());
    let player = world.register_unplaced_player(ai);
    let mut member = Box::new(crate::world::Unit::new(false));
    member.rts.mUnitID = 0x62;
    let (id, unit) = world.units_mut().insert(member, false);
    Stranded { player, unit }.apply_in(&mut world);
    Stranded { player, unit: 0 }.apply_in(&mut world);
    assert_eq!(world.units().holders(id), Some(2));
    let cp = world.player_by_handle(player).unwrap().computer().unwrap();
    assert_eq!(cp.fields.lists().kill, [0x62, u32::MAX]);
}
