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

/// The recipient and dispatch kind must refer to the same owner. Do not
/// hold either record across notifications to the player or computer.
#[cfg(not(test))]
#[derive(Clone, Copy)]
struct UnitRecipient;
#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for UnitRecipient {
    type Value = (u64, EeUnitsPlayerKindTag);
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        let player = super::rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer);
        let handle = super::rec::player_handle_in(world, player);
        (handle, kind_of(world, handle))
    }
}

/// Whether player `p` is a computer player.
pub fn is_computer(owner: &dyn crate::world::game_hooks::GameWorld, p: u64) -> bool {
    owner.inspect(|w| kind_of(w, p)) == EeUnitsPlayerKindTag::Computer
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
        refs.economy(|e| e.pay(owner, tech, unit_type, fraction));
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
pub(crate) fn own_damage_taken(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, attacker: i32, amount: i32) {
    crate::units::player_body::damage_taken(
        &mut crate::units::group_host::GameGroups::for_owner(owner),
        p,
        attacker as i64,
        amount as i64,
    );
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
pub(crate) fn add_resource_in(world: &mut crate::World, player: u64, index: i32, amount: i32) {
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

pub fn add_resource(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, index: i32, amount: i32) {
    owner.update(|world| add_resource_in(world, player, index, amount));
}

/// Computer players only pay positive amounts. Human and plain players
/// also accept negative debits as refunds.
pub(crate) fn take_resource_in(world: &mut crate::World, player: u64, index: i32, amount: i32) {
    if amount > 0 || kind_of(world, player) != EeUnitsPlayerKindTag::Computer {
        debit_stock(world, player, index, amount);
    }
}

pub fn take_resource(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, index: i32, amount: i32) {
    owner.update(|world| take_resource_in(world, player, index, amount));
}

/// `DetachUnitFromAI(unit)`: the unit marked detached (a computer player's also sets its AI state).
#[cfg(not(test))]
pub fn detach_unit(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    owner.update(|w| detach_in(w, player, unit));
}

pub(super) fn detach_in(world: &mut crate::World, player: u64, unit: u64) {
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
    if is_computer(owner, p) {
        cp::can_produce_in(owner, p, tech_cls_cnt, check_cost, wonder_mode, reason)
    } else {
        own_can_produce(owner, p, tech_cls_cnt, check_cost, wonder_mode, reason)
    }
}

/// `UnitPlaced(unit)`.
#[cfg(not(test))]
pub fn unit_placed(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, unit: u64) {
    if is_computer(owner, p) {
        cp::unit_placed_in(owner, p, unit);
    } else {
        own_unit_placed(owner, p, unit);
    }
}

/// `UnitTaken(unit, swapped)`.
#[cfg(not(test))]
pub fn unit_taken(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, swapped: bool) {
    use crate::units::cu_records::RecordQuery;
    notify_taken(owner, UnitRecipient.live_in(owner, unit), unit, swapped);
}

/// Scenario depletion attributes the removal to the player observed at
/// depletion, even if a callback has since transferred the resource.
#[cfg(not(test))]
pub(crate) fn resource_taken(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    let kind = owner.inspect(|world| kind_of(world, player));
    notify_taken(owner, (player, kind), unit, false);
}

#[cfg(not(test))]
fn notify_taken(
    owner: &dyn crate::world::game_hooks::GameWorld,
    (p, kind): (u64, EeUnitsPlayerKindTag),
    unit: u64,
    swapped: bool,
) {
    if kind == EeUnitsPlayerKindTag::Computer {
        cp::unit_taken_in(owner, p, unit, swapped);
    } else {
        own_unit_taken(owner, p, unit, swapped);
    }
}

/// `UnitCompleted(unit)`.
#[cfg(not(test))]
pub fn unit_completed(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, unit: u64) {
    if is_computer(owner, p) {
        cp::unit_completed_in(owner, p, unit);
    } else {
        own_unit_completed(owner, p, unit);
    }
}

/// `DamageTaken(attacker, amount, unit)`.
#[cfg(not(test))]
pub fn damage_taken(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, (attacker, amount): (i32, i32)) {
    use crate::units::cu_records::RecordQuery;
    let (p, kind) = UnitRecipient.live_in(owner, unit);
    if kind == EeUnitsPlayerKindTag::Computer {
        cp::damage_taken_in(owner, p, (attacker, amount), unit);
    } else {
        own_damage_taken(owner, p, attacker, amount);
    }
}

/// Tree walks with a session keep epoch notifications in the same world.
#[cfg(not(test))]
pub fn epoch_media(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, epoch: i32, loaded: bool) {
    if is_computer(owner, player) {
        cp::epoch_media_in(owner, player, epoch, loaded);
    }
}

#[cfg(not(test))]
pub fn epoch_reached(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, epoch: i32) {
    if is_computer(owner, player) {
        cp::epoch_reached_in(owner, player, epoch);
    }
}

/// Keep the initial ally order across reentrant event callbacks.
#[cfg(not(test))]
pub fn flare_allies(owner: &dyn crate::world::game_hooks::GameWorld, sender: u64) -> Vec<u64> {
    use super::player_lists::{player_list, PlayerList};
    player_list(owner, sender, PlayerList::Allies)
}

/// Resolve the current player again after the flare has been shown.
#[cfg(not(test))]
pub fn flare_received(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, from: u64, tile: (i32, i32)) {
    if is_computer(owner, player) {
        cp::flare_in(owner, player, from, tile);
    }
}

#[cfg(not(test))]
pub(crate) fn unit_stranded(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    if is_computer(owner, player) {
        cp::unit_stranded_in(owner, player, unit);
    }
}

/// Convert the physics pairs once. AI, player, goal and air traffic updates
/// all borrow the same ordered list, including pairs with a null handle.
#[cfg(not(test))]
pub fn units_swapped(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, swaps: &[[usize; 2]]) {
    let pairs: Vec<_> = swaps.iter().map(|&[old, new]| (old as u64, new as u64)).collect();
    if is_computer(owner, player) {
        cp::units_swapped_in(owner, player, &pairs);
    } else {
        own_units_swapped(owner, player, &pairs);
    }
}

/// `PayImprovement(class, improvement)`.
#[cfg(not(test))]
pub fn pay_improvement(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, class: u64, improvement: i32) {
    if is_computer(owner, p) {
        cp::pay_improvement_in(owner, p, class, improvement);
    } else {
        own_pay_improvement(owner, p, class, improvement);
    }
}

/// Pay for a technology through the owning player's economy.
#[cfg(not(test))]
pub fn pay(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, tech: u64, unit_type: i32, fraction: f32) {
    if is_computer(owner, player) {
        cp::pay_in(owner, player, (tech, unit_type, fraction));
    } else {
        own_pay(owner, player, tech, unit_type, fraction);
    }
}

/// Computer players maintain resource centres instead of refreshing town patrols.
#[cfg(not(test))]
pub fn refresh_town_groups_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) {
    let refresh = owner.inspect(|world| {
        crate::units::player::with_player_in(world, player, |pl| pl.kind.mKind != EeUnitsPlayerKindTag::Computer)
            .unwrap_or(false)
    });
    if refresh {
        let mut groups = crate::units::group_host::GameGroups::for_owner(owner);
        crate::units::player_rest::refresh_town_groups(&mut groups, player);
    }
}

/// `UnitGoalDone(unit)`.
#[cfg(not(test))]
pub fn unit_goal_done(owner: &dyn crate::world::game_hooks::GameWorld, p: u64, unit: u64) {
    super::player_rest::game::finish_goal_in(owner, p, unit);
}

#[cfg(not(test))]
pub fn clear(owner: &dyn crate::world::game_hooks::GameWorld, p: u64) {
    if is_computer(owner, p) {
        cp::clear_in(owner, p);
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
    take_resource(&store, player, 2, 5);
    assert_eq!(stock(), 40, "staged players have no installed stock");
    store.update(|world| world.install_player_from_handle(PlayerId::new(1).unwrap(), player));
    take_resource(&store, player, 2, 5);
    take_resource(&store, player, 2, -3);
    assert_eq!(stock(), 35);
    store.inspect(|world| world.shared.log.writer().open(Default::default()));
    add_resource(&store, player, 2, 5);
    assert_eq!(stock(), 40);
    assert_eq!(store.inspect(|world| world.shared.log.writer().take(1).income[2]), 5);
    store.update(|world| {
        let pl = world.player_by_handle_mut(player).unwrap();
        pl.kind.mKind = EeUnitsPlayerKindTag::Human;
        pl.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(1);
    });
    take_resource(&store, player, 2, -3);
    assert_eq!(stock(), 43, "public dispatch uses the kind tag");
    store.update(|world| {
        charge_resource_in(world, player, 2, -3);
        charge_resource_in(world, player, 2, 4);
    });
    assert_eq!(stock(), 39, "production charges follow the linked computer player");
}
