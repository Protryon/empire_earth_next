//! The unit classes' numbers that the tree's effects change.

use super::*;

// ---- gTechTree's event effects by unit type (was sUnitClassInfo, EETechTree.cpp)

/// The effect kinds the table keeps a list for: the model and the sounds.
const MEDIA_KINDS: [EETechEffectKind; 7] = [
    EETechEffectKind::kTechEffectUnitModel,
    EETechEffectKind::kTechEffectAcknowledgeSound,
    EETechEffectKind::kTechEffectCreationSound,
    EETechEffectKind::kTechEffectDeathSound,
    EETechEffectKind::kTechEffectSelectionSound,
    EETechEffectKind::kTechEffectAcknowledgeSound2,
    EETechEffectKind::kTechEffectSelectionSound2,
];

/// One unit type's entry: per media kind the techs whose research event changes it, the technology that upgrades it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitClassInfo {
    pub techs: [Vec<TechnologyId>; 7],
    pub technology: Option<TechnologyId>,
}

pub(super) type UnitClassTable = std::collections::BTreeMap<ClassId, UnitClassInfo>;

/// Preserve event order while gathering changes outside the World borrow.
pub(super) enum ClassEffect {
    Upgrade { unit_type: ClassId, technology: TechnologyId },
    Media { unit_type: ClassId, kind: usize, technology: TechnologyId },
}

pub(super) fn apply_class_effects(table: &mut UnitClassTable, effects: Vec<ClassEffect>) {
    for effect in effects {
        match effect {
            ClassEffect::Upgrade { unit_type, technology } => {
                table.entry(unit_type).or_default().technology = Some(technology)
            }
            ClassEffect::Media { unit_type, kind, technology } => {
                table.entry(unit_type).or_default().techs[kind].push(technology);
            }
        }
    }
}

/// `EETechTree::BuildUnitClassInfo`. The epoch list supplies traversal order.
/// Look up each ID again through the catalog, as in the original tree walk.
pub(super) fn class_effects(
    store: &store::TechStore,
    tree: TechTreeId,
    classes: &crate::world::UnitClassTable,
    events: &crate::scenario::event::EvTable,
) -> Vec<ClassEffect> {
    let data = |n| &store.node_data(n).expect("a loaded tech node's data").fields;
    let class_type = |id: ClassId| classes.get(id).map(|class| class.fields.unit_type);
    let mut changes = Vec::new();
    for epoch in 0..store.epochs.count {
        let nodes = store.tree_fields(tree).epoch(epoch.into()).and_then(|e| store.lists(e));
        let ids = nodes.into_iter().flat_map(|l| l.nodes.values()).map(|&node| data(node).id);
        for id in ids.chain(std::iter::once(TechnologyId::of_epoch(epoch))) {
            let Some(n) = store.tree_get(tree, id) else { continue };
            let event = data(n).researched_event;
            if event <= 0 {
                continue;
            }
            let Some(row) = events.event_by_id(event) else { continue };
            for j in 0..row.num_effects as i32 {
                let Some(effect) = events.event_step(event, Some(j as usize), Some(100000)).1.and_then(|s| s.effect)
                else {
                    continue;
                };
                if effect.kind() == Some(EETechEffectKind::kTechEffectObsolete) {
                    let built =
                        store.tree_get(tree, TechnologyId::new(effect.technology)).and_then(|t| data(t).unit_class);
                    if let Some(unit_type) = built.and_then(class_type) {
                        changes.push(ClassEffect::Upgrade { unit_type, technology: id });
                    }
                } else if let Some(class) = effect.unit_class.filter(|&id| id != ClassId::default()) {
                    if let (Some(unit_type), Some(kind)) =
                        (class_type(class), MEDIA_KINDS.iter().position(|m| Some(*m) == effect.kind()))
                    {
                        changes.push(ClassEffect::Media { unit_type, kind, technology: id });
                    }
                }
            }
        }
    }
    changes
}

/// Run after class links have settled, under the same borrow. No media or
/// scenario callbacks run while the class index is being populated.
pub(crate) fn build_class_info(world: &mut crate::World) {
    let tree = world.tech_mut().global_tree();
    let changes = class_effects(world.tech(), tree, world.unit_classes(), &world.tech().events);
    apply_class_effects(&mut world.tech_class_info, changes);
}

/// Later effects of the same media kind and unit type, after the first matching event.
pub(super) fn later_effects(
    table: &UnitClassTable,
    id: TechnologyId,
    unit_type: ClassId,
    kind: EETechEffectKind,
) -> Option<&[TechnologyId]> {
    let k = MEDIA_KINDS.iter().position(|m| *m == kind)?;
    let list = &table.get(&unit_type)?.techs[k];
    let at = list.iter().position(|x| *x == id)?;
    Some(&list[at + 1..])
}
