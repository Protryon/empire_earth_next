//! Scenario editor access to player, AI and tech tree records.

#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::editor::editor_players::{CAPPED_RESOURCES, EE_SCREENS_SEPL_AI_COUNT};
use crate::editor::editor_seax::{EE_SCREENS_SEAX_PLAYER_OBSERVER, EE_SCREENS_SEAX_PLAYER_START_EPOCH};
use crate::sim_world::WorldCell;
use crate::tech_tree::objects as to;
use ee_sim::cp::fields::EeCpFields;
use ee_sim::tech::nodes::EeTechTreeFields;
use ee_sim::units::player::{with_player_in, with_player_mut_in};
use ee_sim::units::player_units::Roster;
use ee_sim::world::Player;
#[cfg(test)]
use std::panic::Location;

/// Runs `f` on `player->GetTechTree()`'s record.
fn with_player_tree<R>(player: usize, f: impl FnOnce(&EeTechTreeFields) -> R, sim_world: &ee_sim::World) -> R {
    to::with_tree(to::player_tree(player as _, sim_world), f, sim_world)
}

/// The computer player's flags in the order of the editor's AI page.
fn ai_flags_mut(c: &mut EeCpFields) -> [&mut bool; EE_SCREENS_SEPL_AI_COUNT] {
    [
        &mut c.mActive,
        &mut c.mIsCheating,
        &mut c.mCanAttack,
        &mut c.mCanDefend,
        &mut c.mCanBuild,
        &mut c.mCanExplore,
        &mut c.mIgnoreOthers,
        &mut c.mCanGather,
    ]
}

fn ai_flags(c: &EeCpFields) -> [bool; 8] {
    [c.mActive, c.mIsCheating, c.mCanAttack, c.mCanDefend, c.mCanBuild, c.mCanExplore, c.mIgnoreOthers, c.mCanGather]
}

/// A computer can still be allocated while the editor has detached its AI.
fn linked(player: &Player) -> bool {
    player.objects.mComputerPlayer.raw() as u64 == player.as_handle()
}

// Players are read and changed through the published slot, which includes a staged player during a load.

/// A player's tree: its start, current and end epoch.
pub(crate) struct TreeEpochs {
    pub start: u32,
    pub current: u32,
    pub end: u32,
}

pub(crate) fn epochs(player: u32, sim_world: &ee_sim::World) -> TreeEpochs {
    let read = |t: &EeTechTreeFields| TreeEpochs {
        start: t.mStartEpoch as u32,
        current: t.mCurrentEpoch as u32,
        end: t.mEndEpoch as u32,
    };
    with_player_tree(to::world_player(i64::from(player), sim_world) as usize, read, sim_world)
}

pub(crate) fn set_epochs(
    owner: &WorldCell,
    player: u32,
    epochs: std::ops::RangeInclusive<u32>,
    sim_world: &mut ee_sim::World,
) {
    let player = to::world_player(i64::from(player), sim_world);
    crate::tech_tree::host::tree(owner, to::player_tree(player, sim_world)).reset_epoch_range(
        *epochs.start() as i32,
        *epochs.end() as i32,
        sim_world,
    );
}

/// A row caps the resources from this one on.
const FIRST_CAPPED: usize = 2;

pub(crate) fn resource_cap(player: u32, column: usize, sim_world: &ee_sim::World) -> i32 {
    debug_assert!(column < CAPPED_RESOURCES);
    with_player_in(sim_world, Roster::Slot(player as usize), |p| {
        p.saved.mResourceCaps.get(FIRST_CAPPED + column).copied().unwrap_or_default()
    })
    .unwrap_or_default()
}

/// Returns the cap as it now stands.
pub(crate) fn set_resource_cap(player: u32, (column, cap): (usize, i32), sim_world: &mut ee_sim::World) -> i32 {
    debug_assert!(column < CAPPED_RESOURCES);
    with_player_mut_in(sim_world, Roster::Slot(player as usize), |p| {
        if let Some(slot) = p.saved.mResourceCaps.get_mut(FIRST_CAPPED + column) {
            *slot = cap;
        }
    });
    resource_cap(player, column, sim_world)
}

pub(crate) fn shared_los(player: u32, sim_world: &ee_sim::World) -> bool {
    with_player_in(sim_world, Roster::Slot(player as usize), |p| p.saved.mSharedLOS).unwrap_or_default()
}

/// Reads the AI of a player that has one attached.
fn with_ai<R: Default>(player: u32, read: impl FnOnce(&EeCpFields) -> R, sim_world: &ee_sim::World) -> R {
    with_player_in(sim_world, Roster::Slot(player as usize), |p| {
        p.computer().filter(|_| linked(p)).map(|ai| read(&ai.fields)).unwrap_or_default()
    })
    .unwrap_or_default()
}

pub(crate) fn citizens(player: u32, sim_world: &ee_sim::World) -> f32 {
    with_ai(player, |ai| ai.mCitizenPercentage, sim_world)
}

pub(crate) fn ai_flag(player: u32, flag: usize, sim_world: &ee_sim::World) -> bool {
    with_ai(player, |ai| ai_flags(ai)[flag], sim_world)
}

/// Not for the first flag, active: setting it notifies the unit manager (`player_ops::set_active_in`).
pub(crate) fn set_ai_flag(player: u32, flag: usize, on: bool, sim_world: &mut ee_sim::World) {
    debug_assert_ne!(flag, 0);
    with_player_mut_in(sim_world, Roster::Slot(player as usize), |p| {
        if !linked(p) {
            return;
        }
        if let Some(ai) = p.computer_mut() {
            *ai_flags_mut(&mut ai.fields)[flag] = on;
        }
    });
}

pub(crate) fn owner_id(handle: usize, sim_world: &ee_sim::World) -> i32 {
    crate::hud::hud_views::unit_owner(
        crate::gamecpp::records::UnitKey::Handle(handle),
        |_, _, player| Some(player.id() as i32),
        sim_world,
    )
    .unwrap_or(0)
}

/// The actions' statement `op` of `ee_screenscpp_seax` (`p` the player).
pub(crate) fn seax(_owner: Option<&WorldCell>, op: u32, p: usize, sim_world: &ee_sim::World) -> Option<isize> {
    Some(match op {
        EE_SCREENS_SEAX_PLAYER_START_EPOCH => with_player_tree(p, |t| t.mStartEpoch as i32 as isize, sim_world),
        EE_SCREENS_SEAX_PLAYER_OBSERVER => {
            ({
                let world = sim_world;
                world.player_by_handle(p as u64).map(|player| isize::from(player.rts.mObserverMode))
            })?
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_flags_are_independent_and_follow_the_ai_page_order() {
        let mut ai = EeCpFields::default();
        for k in 0..8 {
            *ai_flags_mut(&mut ai)[k] = true;
            assert_eq!(ai_flags(&ai), std::array::from_fn(|i| i == k));
            *ai_flags_mut(&mut ai)[k] = false;
        }
    }

    #[test]
    fn missing_player_has_no_observer_or_ai_record() {
        let sim_world = &mut ee_sim::World::new();
        let owner = WorldCell::isolated();
        assert_eq!(seax(Some(&owner), EE_SCREENS_SEAX_PLAYER_OBSERVER, 0, sim_world), None);
        assert_eq!(citizens(0, sim_world), 0.);
        assert!(!ai_flag(0, 1, sim_world));
    }

    #[test]
    fn observer_lookup_accepts_only_a_player_from_the_editors_world() {
        let owner = WorldCell::isolated();
        let other = WorldCell::isolated();
        let mut player = Box::new(Player::new_computer());
        player.rts.mObserverMode = true;
        owner.update(Location::caller(), |w| w.name_player(&mut player));
        assert!(!linked(&player));
        let handle = owner.update(Location::caller(), |w| w.register_unplaced_player(player)) as usize;
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| seax(
                Some(&owner),
                EE_SCREENS_SEAX_PLAYER_OBSERVER,
                handle,
                sim_world
            )),
            Some(1)
        );
        assert_eq!(
            (&other as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| seax(
                Some(&other),
                EE_SCREENS_SEAX_PLAYER_OBSERVER,
                handle,
                sim_world
            )),
            None
        );
    }
}
