//! Synchronous market orders issued by either a player message or an AI script.

use crate::netmsg::bodies::Record;
use crate::netmsg::decisions::{capture_decision, DecisionKind};
use crate::netmsg::execute::{exchange_step, ffi::player_trade_price_in};
use crate::units::player_kind::{add_resource_in, take_resource_in};
use crate::world::game_hooks::GameWorld;

const GOLD: i32 = 5;

/// Read the market again for every lot, including attempts after stock
/// runs out. Each successful lot updates both stocks and the trade balance together.
pub(crate) fn exchange(owner: &dyn GameWorld, sender: u64, record: &Record<'_>) {
    owner.update(|world| exchange_in(world, sender, record));
}

/// The market, stock and capture stream all belong to this World. Each
/// lot observes the previous lot's balance before calculating a new price.
pub(crate) fn exchange_in(world: &mut crate::World, sender: u64, record: &Record<'_>) {
    let sell = record.u8(1);
    let resource = record.i32(2);
    let count = if record.bool(3) { 5 } else { 1 };
    let payment = if sell != 0 { resource } else { GOLD };
    for _ in 0..count {
        // The original price calculation receives the seller flag even
        // though the price helper calls this argument "buy".
        let price = player_trade_price_in(world, sender as usize, resource, sell != 0);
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
            take_resource_in(world, sender, resource, quantity);
            add_resource_in(world, sender, GOLD, gold);
            quantity.wrapping_neg()
        } else {
            add_resource_in(world, sender, resource, quantity);
            take_resource_in(world, sender, GOLD, gold);
            quantity
        };
        if let Some(player) = world.player_by_handle_mut(sender) {
            let balance = &mut player.saved.mResourceTrade[(resource - 2) as usize];
            *balance = balance.wrapping_add(delta);
        }
    }
}
