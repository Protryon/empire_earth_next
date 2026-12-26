//! Prices, eligibility and progress from the selected player's live economy.
use crate::panel::{Resource, Trade};
use ee_sim::{
    game_ids::{EEImprovementKind, ResourceType},
    ids::{ClassId, PlayerHandle, PlayerId},
    tech::pricing::PreparedCost,
    units::{improve, player::ImprovementOrder, player_econ::game::EconomyView},
    World,
};

pub fn price(world: &World, player: Option<PlayerHandle>, resource: Resource, buy: bool) -> i32 {
    let row = ResourceType::STOCKED[resource.index()];
    ee_sim::netmsg::execute::ffi::player_trade_price_in(world, player, row, buy)
}

pub fn exchange(world: &World, local: PlayerId, trade: Trade) -> Option<(i32, bool)> {
    let player = world.player(local)?;
    let gold = price(world, Some(player.handle()), trade.resource, !trade.sell);
    let (resource, need) = trade.needs(gold.into());
    Some((gold, i64::from(player.saved.resource_caps[resource as usize]) >= need))
}

pub struct Improvement {
    pub kind: EEImprovementKind,
    pub level: i32,
    pub waiting: usize,
    pub running: bool,
    pub affordable: bool,
    pub maxed: bool,
    pub cost: [i32; 5],
}

/// One queue is shared by every unit of a class. The economy's level includes
/// the pending purchases and starts at one. Display completed upgrades only.
pub fn upgrade(world: &World, local: PlayerId, unit_type: ClassId, kind: EEImprovementKind) -> Option<Improvement> {
    if !world.world_record.unit_improvements_allowed || kind == EEImprovementKind::kImprovementRepair {
        return None;
    }
    let player = world.player(local)?;
    let class = world.class(unit_type)?;
    let row = class.links.improvements?.fields(world.data())?;
    let factor = row.factors.get(kind as usize)?;
    if factor.offset <= 0. || !improve::improve_can_upgrade_class(&class.fields, kind) {
        return None;
    }
    let tech = world.technology_of(Some(player), class)?;
    let node = world.tech().tree_get(player.objects.technologies?, tech)?;
    let order = ImprovementOrder { unit_type, kind };
    let economy = EconomyView { world, player: Some(player.handle()) };
    let level = economy.level(order);
    if level < 1 {
        return None;
    }
    let waiting = economy.queued(order).max(0) as usize;
    let running = player.fields.queued.map.get(&unit_type).is_some_and(|(_, queue)| queue.first() == Some(&kind));
    let cost = PreparedCost::in_world(world, node, None);
    let scale = level as f32 * factor.scale;
    let maxed = economy.maxed(order, world);
    Some(Improvement {
        kind,
        level: level - 1 - waiting as i32 - i32::from(running),
        waiting,
        running,
        maxed,
        affordable: !maxed && economy.can_buy(order, None, world),
        cost: ResourceType::STOCKED.map(|r| cost.resource(world, r, scale)),
    })
}
