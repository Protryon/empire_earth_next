//! Scenario editor access to player, AI and tech tree records.

#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::editor::editor_players::EE_SCREENS_SEPL_OP_EPOCH_RANGE;
use crate::editor::editor_seax::{EE_SCREENS_SEAX_PLAYER_OBSERVER, EE_SCREENS_SEAX_PLAYER_START_EPOCH};
use crate::editor::editor_sepl::{
    EE_SCREENS_SEPX_AI_GET, EE_SCREENS_SEPX_AI_SET, EE_SCREENS_SEPX_CAP, EE_SCREENS_SEPX_CITIZENS,
    EE_SCREENS_SEPX_CURRENT_EPOCH, EE_SCREENS_SEPX_END_EPOCH, EE_SCREENS_SEPX_LOS, EE_SCREENS_SEPX_SET_CAP,
    EE_SCREENS_SEPX_START_EPOCH,
};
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

/// Computer player `c`'s flag k of the editor's AI page (`EE_SCREENS_SEPX_AI_GET + k`).
fn ai_flag(c: &mut EeCpFields, k: u32) -> Option<&mut bool> {
    Some(match k {
        0 => &mut c.mActive,
        1 => &mut c.mIsCheating,
        2 => &mut c.mCanAttack,
        3 => &mut c.mCanDefend,
        4 => &mut c.mCanBuild,
        5 => &mut c.mCanExplore,
        6 => &mut c.mIgnoreOthers,
        7 => &mut c.mCanGather,
        _ => return None,
    })
}

fn ai_flags(c: &EeCpFields) -> [bool; 8] {
    [c.mActive, c.mIsCheating, c.mCanAttack, c.mCanDefend, c.mCanBuild, c.mCanExplore, c.mIgnoreOthers, c.mCanGather]
}

/// A computer can still be allocated while the editor has detached its AI.
fn linked(player: &Player) -> bool {
    player.objects.mComputerPlayer.raw() as u64 == player.as_handle()
}

/// Resolve the published slot, including a staged player during load. SetActive
/// has its own handler because it notifies the unit manager.
pub(crate) fn sepx(
    _owner: Option<&WorldCell>,
    op: u32,
    i: &[i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    let player = || to::world_player(i64::from(i[0]), sim_world) as usize;
    let slot = Roster::Slot(i[0] as usize);
    const AI_LAST: u32 = EE_SCREENS_SEPX_AI_GET + 7;
    const SET_FIRST: u32 = EE_SCREENS_SEPX_AI_SET + 1;
    const SET_LAST: u32 = EE_SCREENS_SEPX_AI_SET + 7;
    Some(match op {
        EE_SCREENS_SEPX_CURRENT_EPOCH => with_player_tree(player(), |t| t.mCurrentEpoch as i32, sim_world),
        EE_SCREENS_SEPX_END_EPOCH => with_player_tree(player(), |t| t.mEndEpoch as i32, sim_world),
        EE_SCREENS_SEPX_START_EPOCH => with_player_tree(player(), |t| t.mStartEpoch as i32, sim_world),
        EE_SCREENS_SEPX_CAP | EE_SCREENS_SEPX_LOS | EE_SCREENS_SEPX_CITIZENS | EE_SCREENS_SEPX_AI_GET..=AI_LAST => {
            if op == EE_SCREENS_SEPX_CITIZENS {
                f[0] = 0.;
            }
            {
                let world: &ee_sim::World = sim_world;
                with_player_in(world, slot, |player| match op {
                    EE_SCREENS_SEPX_CAP => player.saved.mResourceCaps.get(i[2] as usize).copied().unwrap_or_default(),
                    EE_SCREENS_SEPX_LOS => i32::from(player.saved.mSharedLOS),
                    _ => {
                        let Some(ai) = player.computer().filter(|_| linked(player)) else { return 0 };
                        if op == EE_SCREENS_SEPX_CITIZENS {
                            f[0] = ai.fields.mCitizenPercentage;
                            0
                        } else {
                            i32::from(ai_flags(&ai.fields)[(op - EE_SCREENS_SEPX_AI_GET) as usize])
                        }
                    }
                })
                .unwrap_or_default()
            }
        }
        EE_SCREENS_SEPX_SET_CAP | SET_FIRST..=SET_LAST => {
            let world: &mut ee_sim::World = sim_world;
            with_player_mut_in(world, slot, |player| {
                if op == EE_SCREENS_SEPX_SET_CAP {
                    let Some(cap) = player.saved.mResourceCaps.get_mut(i[2] as usize) else { return 0 };
                    *cap = i[3];
                    return *cap;
                }
                if !linked(player) {
                    return 0;
                }
                let Some(ai) = player.computer_mut() else { return 0 };
                let Some(flag) = ai_flag(&mut ai.fields, op - EE_SCREENS_SEPX_AI_SET) else { return 0 };
                *flag = i[3] != 0;
                i32::from(*flag)
            })
            .unwrap_or_default()
        }
        _ => return None,
    })
}

/// The players' statement `op` of `ee_screenscpp_sepl`: player i0's epoch range reset to i1..i2.
pub(crate) fn sepl(owner: Option<&WorldCell>, op: u32, i: &[i32; 4], sim_world: &mut ee_sim::World) -> Option<i32> {
    let owner = owner?;
    (op == EE_SCREENS_SEPL_OP_EPOCH_RANGE).then(|| {
        let player = to::world_player(i64::from(i[0]), sim_world);
        crate::tech_tree::host::tree(owner, to::player_tree(player, sim_world))
            .reset_epoch_range(i[1], i[2], sim_world);
        0
    })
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
            *ai_flag(&mut ai, k).unwrap() = true;
            let values = ai_flags(&ai);
            assert_eq!(values, std::array::from_fn(|i| i == k as usize));
            *ai_flag(&mut ai, k).unwrap() = false;
        }
        assert!(ai_flag(&mut ai, 8).is_none());
    }

    #[test]
    fn missing_player_has_no_observer_or_ai_record() {
        let sim_world = &mut ee_sim::World::new();
        let owner = WorldCell::isolated();
        assert_eq!(seax(Some(&owner), EE_SCREENS_SEAX_PLAYER_OBSERVER, 0, sim_world), None);
        let mut f = [1.; 4];
        assert_eq!(sepx(Some(&owner), EE_SCREENS_SEPX_CITIZENS, &[0; 4], &mut f, sim_world), Some(0));
        assert_eq!(f[0], 0.);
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
