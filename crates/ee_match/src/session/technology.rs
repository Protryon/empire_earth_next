//! Resolve producer-specific costs and requirements against the local player's live tree.
use ee_match_api::{Actor, Choice, Quote, Spell, Upgrade};
use ee_sim::tech::calamity_class::{target_kind, ClassKey, TargetKind};
use ee_sim::{
    game_ids::ResourceType,
    ids::{ClassId, PlayerId, TechnologyId},
    tech::{pricing::PreparedCost, tree_objects::build_time},
    unit_ids::EEUnitCategory,
    World,
};
use std::collections::BTreeSet;

pub fn choice(world: &World, me: PlayerId, producer: ClassId, tech: u32) -> Option<Choice> {
    let s = world.tech();
    let tree = world.player(me)?.objects.technologies?;
    let node = s.tree_get(tree, TechnologyId::new(i32::try_from(tech).ok()?))?;
    let data = s.node_data(node)?;
    let f = &data.fields;
    if !data.contains_class(producer) || s.is_obsolete(node) || !matches!(f.kind, 1..=7) {
        return None;
    }
    let spell = if f.kind == ee_sim::tech_tree_ids::EETechKind::kTechKindCalamity as i32 {
        let class = world.calamity_classes.class(ClassKey::Index(f.calamity?))?;
        let target = target_kind(class.kind?);
        Some(Spell {
            cost: class.cost,
            range: class.range,
            unit: target == TargetKind::Unit,
            global: target == TargetKind::Global || tech == ee_data::known::tech::CONQUISTADORS_SPELL.raw() as u32,
        })
    } else {
        None
    };
    let product = f.unit_class.filter(|_| f.makes_unit && spell.is_none());
    let unit = product.and_then(|id| world.class(id));
    let place = unit.is_some_and(|c| {
        c.fields.is_land_building_class
            || matches!(
                c.fields.category,
                EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding
            )
    });
    let cost = PreparedCost::in_world(world, node, Some(producer));
    Some(Choice {
        producer: producer.raw(),
        tech,
        product: product.map_or(0, |p| p.raw()),
        price: ResourceType::STOCKED.map(|r| cost.resource(world, r, 1.)),
        duration: build_time(world, node),
        kind: f.kind,
        spell,
        place,
        wall: unit.is_some_and(|c| c.fields.is_wall && c.fields.category != EEUnitCategory::kUnitCategoryGate),
        gate: unit.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryGate),
        available: s.fields(node).is_allowed && s.is_available(node),
        progress: s.node(node)?.is_epoch().then(|| {
            let epoch = s.fields(node);
            [epoch.current_sol, epoch.required_sol]
        }),
        counts: f.counts_toward_epoch && !s.fields(node).is_researched,
    })
}

pub fn menu(world: &World, me: PlayerId, actors: &[Actor]) -> Vec<Choice> {
    let s = world.tech();
    let Some(tree) = world.player(me).and_then(|p| p.objects.technologies) else { return vec![] };
    let current = s.tree_fields(tree).current_epoch;
    let next = s.tree_fields(tree).epoch(i64::from(current) + 1).and_then(|id| s.node_data(id)).map(|d| d.fields.id);
    let owned = actors
        .iter()
        .filter(|a| a.owner == me.raw() && a.built && a.commandable)
        .map(|a| ClassId::new(a.class))
        .collect::<BTreeSet<_>>();
    let mut options = Vec::new();
    for parent in owned {
        let Some(class) = world.class(parent) else { continue };
        // The desktop panel walks the class's research slots in database
        // order. They already include the epoch action on eligible producers.
        for &tech in class.research_technologies() {
            let Some(node) = s.tree_get(tree, tech) else { continue };
            if !s.fields(node).is_allowed || (!s.is_available(node) && Some(tech) != next) {
                continue;
            }
            if let Some(option) = choice(world, me, parent, tech.raw() as u32) {
                options.push(option);
            }
        }
    }
    options
}

pub fn upgrades(world: &World, local: PlayerId, class: ClassId) -> Vec<Upgrade> {
    ee_sim::game_ids::EEImprovementKind::all()
        .filter_map(|kind| {
            let offer = ee_hud::economy::upgrade(world, local, class, kind)?;
            Some(Upgrade {
                kind: offer.kind as u32,
                level: offer.level,
                pending: offer.waiting + usize::from(offer.running),
                running: offer.running,
                affordable: offer.affordable,
                maxed: offer.maxed,
                cost: offer.cost,
            })
        })
        .collect()
}

pub fn trades(world: &World, local: PlayerId) -> Vec<Quote> {
    use ee_hud::panel::{Command, TRADES};
    TRADES
        .into_iter()
        .filter_map(|trade| {
            let (gold, affordable) = ee_hud::economy::exchange(world, local, trade)?;
            Some(Quote { button: Command::Trade(trade).button(), gold, affordable })
        })
        .collect()
}
