//! What allies share.

use super::*;

/// One player as the share bonus sees it: whether it holds power 4 and its stances.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShareView {
    pub holds: bool,
    pub enemies: [u32; 17],
}

/// Apply or withdraw the current wonder bonus in one player roster edit.
pub fn share_bonus_in(world: &mut crate::World, remove: bool) {
    let Some((players, limit)) = super::super::player_econ::population_settings(world) else { return };
    if players == 0 {
        return;
    }
    let bonus = world.data.entry(ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32);
    apply_share_bonus(world, players, remove, bonus.float_value, bonus.float_value2, limit);
}

/// `EEWorld::ApplyShareBonus`'s balance for player `i` of `players` (indexed by player id; `None`: no player): 1
/// when it holds power 4 and no enemy (stance 1) holds it, or it holds none and only allies (stance 0) hold it; -1
/// when it holds none and only enemies hold it; else 0.
pub fn share_balance(players: &[Option<ShareView>], i: usize) -> i32 {
    let Some(me) = players[i] else { return 0 };
    let stance = |j: usize| me.enemies.get(j).copied().unwrap_or(0);
    if me.holds {
        let found = (1..players.len()).any(|j| j != i && players[j].is_some_and(|o| stance(j) == 1 && o.holds));
        return if found { 0 } else { 1 };
    }
    let mut balance = 0;
    for (j, other) in players.iter().enumerate().skip(1) {
        let Some(other) = other else { continue };
        if j == i || !other.holds {
            continue;
        }
        match stance(j) {
            0 => {
                if balance < 0 {
                    return 0;
                }
                balance = 1;
            }
            1 => {
                if balance > 0 {
                    return 0;
                }
                balance = -1;
            }
            _ => {}
        }
    }
    balance
}

/// The share bonus's change for a balance: `bonus * limit` given (balance 1) or `bonus2 * limit` taken (-1), each
/// truncated; reversed to remove it.
pub fn share_change(balance: i32, remove: bool, bonus: f32, bonus2: f32, limit: i32) -> i32 {
    let amount = match balance {
        1 => trunc_long(bonus * limit as f32),
        -1 => trunc_long(bonus2 * limit as f32).wrapping_neg(),
        _ => 0,
    };
    if remove {
        amount.wrapping_neg()
    } else {
        amount
    }
}

/// `EEWorld::ApplyShareBonus` (`remove` false) and `RemoveShareBonus` over `World`'s owned players `0..num_players`.
pub fn apply_share_bonus(
    world: &mut crate::world::World,
    num_players: usize,
    remove: bool,
    bonus: f32,
    bonus2: f32,
    limit: i32,
) {
    let views: Vec<Option<ShareView>> = (0..num_players)
        .map(|i| {
            let id = crate::ids::PlayerId::from_index(i)?;
            let pl = world.player(id)?;
            Some(ShareView {
                holds: pl.fields.wonder_state.powers.contains(&WonderPower::Population),
                enemies: pl.saved.enemies,
            })
        })
        .collect();
    for i in 1..num_players {
        if views[i].is_none() {
            continue;
        }
        let change = share_change(share_balance(&views, i), remove, bonus, bonus2, limit);
        if let Some(pl) = crate::ids::PlayerId::from_index(i).and_then(|id| world.player_mut(id)) {
            pl.fields.share_bonus = pl.fields.share_bonus.wrapping_add(change);
        }
    }
}

/// Applies or removes the share bonus across a slice of player record pairs (used by unit tests).
pub fn share_bonus_records(
    players: &mut [Option<(&EeUnitsPlayerSaved, &mut EeUnitsPlayerFields)>],
    remove: bool,
    bonus: f32,
    bonus2: f32,
    limit: i32,
) {
    let views: Vec<Option<ShareView>> = players
        .iter()
        .map(|p| {
            p.as_ref().map(|(saved, fields)| ShareView {
                holds: fields.wonder_state.powers.contains(&WonderPower::Population),
                enemies: saved.enemies,
            })
        })
        .collect();
    for (i, slot) in players.iter_mut().enumerate().skip(1) {
        let Some((_, fields)) = slot else { continue };
        let change = share_change(share_balance(&views, i), remove, bonus, bonus2, limit);
        fields.share_bonus = fields.share_bonus.wrapping_add(change);
    }
}
