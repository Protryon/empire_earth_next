//! The player's selection, and the unit in view.

use super::*;

/// Server messages transfer the network view and then restore the saved
/// local view. A release can run a destructor, so re-read the player after
/// each one. With no holder to release, finish in the same world edit.
pub(super) enum ViewChange {
    BeginMessage(LocalSelection),
    Select { player: PlayerHandle, unit: Option<UnitHandle> },
    EndMessage(Option<(PlayerHandle, Option<UnitHandle>, Option<crate::ids::GroupId>)>),
    Install { player: PlayerHandle, unit: Option<UnitHandle>, local: Option<Option<UnitHandle>> },
    RestoreLocal { player: PlayerHandle, unit: Option<UnitHandle> },
}

pub(super) enum ViewCallback {
    Message,
    Release(UnitHandle),
    #[cfg(not(test))]
    Last(super::super::cu_records::FinalRelease),
}

impl ViewChange {
    pub(super) fn advance(mut self, world: &mut crate::World) -> Option<(ViewCallback, Self)> {
        loop {
            let (release, next) = match self {
                Self::BeginMessage(mode) => {
                    let saved = match mode {
                        LocalSelection::Client => {
                            world.executing_local_selection = true;
                            None
                        }
                        LocalSelection::Server(player) => {
                            let (unit, group) = begin_selection(world, player);
                            Some((player, unit, group))
                        }
                    };
                    return Some((ViewCallback::Message, Self::EndMessage(saved)));
                }
                Self::Select { player, unit } => {
                    let old = world.player_by_handle(player).and_then(|pl| pl.objects.selected_viewed_unit);
                    (old, Self::Install { player, unit, local: None })
                }
                Self::EndMessage(None) => {
                    world.executing_local_selection = false;
                    return None;
                }
                Self::EndMessage(Some((player, local, group))) => {
                    let (unit, old) = end_selection(world, player, group);
                    (old, Self::Install { player, unit, local: Some(local) })
                }
                Self::Install { player, unit, local } => {
                    let mut viewed = None;
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.selected_viewed_unit = unit;
                        viewed = pl.objects.viewed_unit;
                    }
                    if let Some(id) = unit.and_then(|unit| world.units().id_of_handle(unit)) {
                        world.units_mut().add_holder(id);
                    }
                    (viewed, Self::RestoreLocal { player, unit: local? })
                }
                Self::RestoreLocal { player, unit } => {
                    // The holder from begin_selection belongs to the restored view.
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.viewed_unit = unit;
                    }
                    return None;
                }
            };
            if let Some(release) = release {
                if cfg!(test) || world.has_outputs() {
                    return Some((ViewCallback::Release(release), next));
                }
                #[cfg(not(test))]
                if let Some(last) = super::super::cu_records::FinalRelease::take(world, Some(release)) {
                    return Some((ViewCallback::Last(last), next));
                }
            }
            self = next;
        }
    }

    pub(super) fn run(
        mut self,
        h: &mut impl GroupHost,
        execute: impl FnOnce(&mut crate::World),
        sim_world: &mut crate::World,
    ) {
        let mut execute = Some(execute);
        while let Some((callback, next)) = h.world_owner().update_in(sim_world, |world| self.advance(world)) {
            match callback {
                ViewCallback::Message => execute.take().expect("one local selection message")(sim_world),
                ViewCallback::Release(unit) => h.dereference_unit(unit, sim_world),
                #[cfg(not(test))]
                ViewCallback::Last(last) => last.finish(h.world_owner(), sim_world),
            }
            self = next;
        }
    }
}

pub fn set_selected_viewed_unit<H: GroupHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    ViewChange::Select { player, unit }.run(h, |_| {}, sim_world);
}

/// The server temporarily makes the network selection active. Keep the
/// viewed unit alive while the caller releases the guard and runs the message.
pub(super) fn begin_selection(
    world: &mut crate::World,
    player: PlayerHandle,
) -> (Option<UnitHandle>, Option<crate::ids::GroupId>) {
    let (unit, active) =
        world.player_by_handle(player).map(|pl| (pl.objects.viewed_unit, pl.objects.active_group)).unwrap_or_default();
    if let Some(id) = unit.and_then(|unit| world.units().id_of_handle(unit)) {
        world.units_mut().add_holder(id);
    }
    if let Some(pl) = world.player_by_handle_mut(player) {
        pl.objects.active_group = pl.objects.selected_group;
    }
    world.executing_local_selection = true;
    (unit, active)
}

pub(super) fn end_selection(
    world: &mut crate::World,
    player: PlayerHandle,
    group: Option<crate::ids::GroupId>,
) -> (Option<UnitHandle>, Option<UnitHandle>) {
    world.executing_local_selection = false;
    let Some(pl) = world.player_by_handle_mut(player) else { return (None, None) };
    pl.objects.selected_group = pl.objects.active_group;
    pl.objects.active_group = group;
    (pl.objects.viewed_unit, pl.objects.selected_viewed_unit)
}

/// A fast client message already has the correct selection active. The
/// server swaps in the player's network group and retains the local view.
pub enum LocalSelection {
    Client,
    Server(PlayerHandle),
}

impl LocalSelection {
    /// The server's form. Without a local player there is no selection to swap, and the message still runs.
    pub fn server(local: Option<PlayerHandle>) -> Self {
        local.map_or(Self::Client, Self::Server)
    }

    pub fn execute<H: GroupHost>(
        self,
        h: &mut H,
        execute: impl FnOnce(&mut crate::World),
        sim_world: &mut crate::World,
    ) {
        ViewChange::BeginMessage(self).run(h, execute, sim_world);
    }
}

/// Capture the active selection once alongside the first complex unit.
/// Re-read the successor after every replacement.
#[cfg(test)]
#[derive(Default)]
pub struct SwapWalk {
    pub(in crate::units) previous: Option<UnitHandle>,
    pub(in crate::units) active: Option<crate::ids::GroupId>,
}

/// `UnitsSwapped(swaps)`: every complex unit and air traffic controller replaces the old units by the new ones; each
/// (old, new) pair (both there) moves out of the selection and the hot-key groups (the new unit in when it is of
/// the old one's player), the interface is told for the local player, an unbuilt wall becomes a construction site
/// and a wonder is replaced.
pub fn units_swapped<H: PlayerBodyHost>(
    h: &mut H,
    p: PlayerHandle,
    swaps: &[(UnitHandle, UnitHandle)],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let group = {
        let swaps: Vec<_> = swaps.iter().map(|&(old, new)| (Some(old), Some(new))).collect();
        super::super::cu_world::replace_player_units(h.world_owner(), p, &swaps, sim_world)
    };
    #[cfg(test)]
    let group = {
        let mut walk = SwapWalk::default();
        while let Some(unit) = h.next_complex(p, &mut walk) {
            h.replace_complex(unit, swaps);
            walk.previous = Some(unit);
        }
        walk.active
    };
    h.replace_air_traffic(p, swaps, sim_world);
    for &(old, new) in swaps {
        if let Some(group) = group {
            go::swap_selection(h, p, group, (old, new), sim_world);
        }
        h.swap_player_lists(PlayerListSwap { player: p, old, new }, sim_world);
    }
}

/// A wall gains its site holder before the old wonder can be released.
/// Return the pending wonder replacement so teardown can run outside the borrow.
pub(in crate::units) fn swap_player_lists(world: &mut crate::World, swap: PlayerListSwap) -> bool {
    let PlayerListSwap { player, old, new } = swap;
    let wall = super::super::rec::unit_in(world, new).is_some_and(|u| {
        !u.complex.is_built && u.unit.unit_class.and_then(|id| world.class(id)).is_some_and(|c| c.fields.is_wall)
    });
    let lists =
        world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
    let add = wall && !lists.sites.contains(&new);
    if add {
        lists.sites.push(new);
    }
    let replaced = if let Some(slot) = lists.wonders.iter_mut().find(|u| **u == old) {
        *slot = new;
        true
    } else {
        false
    };
    if add {
        if let Some(id) = world.units().id_of_handle(new) {
            world.units_mut().add_holder(id);
        }
    }
    replaced
}

/// `UnselectAllUnits()`: no viewed unit, the selection emptied.
pub fn unselect_all_units<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    sel::update_selection(h, p, None, true, sim_world);
    go::clear_active_selection(h, p, sim_world);
}

/// `ClearSavedGroup(index)`: the hot-key group emptied, the interface told (index + 1).
pub fn clear_saved_group<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, index: i32, sim_world: &mut crate::World) {
    go::clear_saved_button(h, p, index, sim_world);
}

/// `KillStrandedUnits()`: each stranded unit (the last first) killed, taken from the player and released; the list
/// emptied.
#[cfg(not(test))]
pub fn kill_stranded_units(
    h: &mut super::super::group_host::GameGroups<'_>,
    p: PlayerHandle,
    sim_world: &mut crate::World,
) {
    use super::super::group_host::GroupWorld;
    use super::super::player_units::{StrandedAction, StrandedCleanup};
    let mut cleanup = StrandedCleanup::new(p);
    while let Some(next) = h.world_owner().update_in(sim_world, |world| cleanup.advance(world)) {
        match next {
            StrandedAction::Kill(unit) => unit.kill(h.world_owner(), false, false, false, sim_world),
            StrandedAction::Release(last) => last.finish(h.world_owner(), sim_world),
        }
    }
}
