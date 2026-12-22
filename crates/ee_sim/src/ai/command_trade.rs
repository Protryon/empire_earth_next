//! Synchronous market orders issued by either a player message or an AI script.

use crate::ids::PlayerHandle;
use crate::netmsg::decisions::{capture_decision, DecisionKind};
use crate::netmsg::execute::{exchange_step, ffi::player_trade_price_in};
use crate::units::player_kind::{add_resource_in, take_resource_in};

const GOLD: i32 = 5;

pub(crate) struct Exchange {
    pub sell: u8,
    pub resource: i32,
    pub bulk: bool,
}

/// The market, stock and capture stream all belong to this World. Each
/// lot observes the previous lot's balance before calculating a new price.
pub(crate) fn exchange_in(world: &mut crate::World, sender: Option<PlayerHandle>, order: Exchange) {
    let Exchange { sell, resource, bulk } = order;
    let count = if bulk { 5 } else { 1 };
    let payment = if sell != 0 { resource } else { GOLD };
    for _ in 0..count {
        // The original price calculation receives the seller flag even
        // though the price helper calls this argument "buy".
        let price = player_trade_price_in(world, PlayerHandle::opt_raw(sender), resource, sell != 0);
        let have = world
            .player_by_handle(sender)
            .and_then(|p| p.saved.mResourceCaps.get(payment as usize))
            .copied()
            .unwrap_or_default();
        let (price, have) = (i64::from(price), i64::from(have));
        let step = exchange_step(sell != 0, price, have);
        capture_decision(
            &world.shared.recording,
            DecisionKind::ExchangeStep,
            &[i64::from(sell), price, have, i64::from(step.apply), step.cost, step.amount],
        );
        if step.apply == 0 {
            continue;
        }
        let (quantity, gold) = (step.cost as i32, step.amount as i32);

        let delta = if sell != 0 {
            take_resource_in(world, PlayerHandle::opt_u64(sender), resource, quantity);
            add_resource_in(world, PlayerHandle::opt_u64(sender), GOLD, gold);
            quantity.wrapping_neg()
        } else {
            add_resource_in(world, PlayerHandle::opt_u64(sender), resource, quantity);
            take_resource_in(world, PlayerHandle::opt_u64(sender), GOLD, gold);
            quantity
        };
        if let Some(player) = world.player_by_handle_mut(sender) {
            let balance = &mut player.saved.mResourceTrade[(resource - 2) as usize];
            *balance = balance.wrapping_add(delta);
        }
    }
}
