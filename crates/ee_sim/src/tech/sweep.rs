//! TSWP and TSUM. Take one player header before checksum verification and
//! use a fresh read for each node. Nothing here calls a gameplay callback.
use super::capture_rec::{node_bytes, tag, tree_bytes, Bytes};
use super::nodes::TreeChecksum;
use super::pricing::{producer_number, PreparedCost};
use super::store::{TechNodeData, TechStore};
use super::tree::{sum_costs, SumCostsNode, SumCostsView};
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechTreeId;
use crate::ids::TechnologyId;
use crate::World;
use std::collections::BTreeSet;

fn indexes_safe(data: &TechNodeData, count: usize) -> bool {
    let inside = |class: Option<ClassId>| class.is_some_and(|class| class.index() < count);
    inside(data.unit_class(0)) && (!data.fields.makes_unit || inside(data.fields.unit_class))
}

/// SumCosts dereferences each id inside the technology range. A missing
/// node or an out-of-range upgrade must skip this part of the sweep.
fn sum_safe(
    store: &TechStore,
    tree: TechTreeId,
    id: Option<TechnologyId>,
    visiting: &mut BTreeSet<TechnologyId>,
    classes: &[Option<TechnologyId>],
) -> bool {
    let Some(id) = id.filter(|id| id.in_range()) else { return true };
    let Some(node) = store.tree_get(tree, id) else { return false };
    if visiting.contains(&id) {
        return true;
    }
    let Some(data) = store.node_data(node) else { return false };
    if !indexes_safe(data, classes.len()) {
        return false;
    }
    visiting.insert(id);
    let d = &data.fields;
    let safe = d
        .prerequisites
        .into_iter()
        .map(|id| TechnologyId::from_record(id.raw()))
        .chain(data.unit_class(0).and_then(|class| classes.get(class.index())).copied())
        .all(|next| sum_safe(store, tree, next, visiting, classes));
    visiting.remove(&id);
    safe
}

struct Prices<'a> {
    world: &'a World,
    tree: TechTreeId,
    current: Option<PreparedCost>,
}

impl SumCostsView for Prices<'_> {
    fn node(&mut self, id: TechnologyId) -> Option<SumCostsNode> {
        self.current = None;
        let s = self.world.tech();
        let node = s.tree_get(self.tree, id)?;
        let data = s.node_data(node).expect("loaded technology");
        let d = &data.fields;
        Some(SumCostsNode {
            id: d.id,
            unit_class: data.unit_class(0),
            prerequisites: d.prerequisites.map(|id| TechnologyId::from_record(id.raw())),
            available: self.world.tech_available(node),
            researched: s.fields(node).is_researched,
        })
    }

    fn cost(&mut self, id: TechnologyId, resource: ResourceType, unit_class: Option<ClassId>) -> i32 {
        let price = self.current.get_or_insert_with(|| {
            let node = self.world.tech().tree_get(self.tree, id).expect("live technology");
            PreparedCost::in_world(self.world, node, unit_class)
        });
        price.resource(self.world, resource, 1.0)
    }

    fn class_technology(&mut self, class: ClassId) -> Option<TechnologyId> {
        let class = self.world.class(class)?;
        let player = crate::tech::tree_objects::attached_player_in(self.world, self.tree);
        self.world.technology_of(self.world.player_by_handle(player), class)
    }
}

/// The recursive visits all stay inside sum_costs. Only its outer call
/// emits TSUM, after the individual prices have emitted their TCST rows.
pub(super) fn sum_record(
    world: &World,
    tree: TechTreeId,
    id: Option<TechnologyId>,
    class: Option<ClassId>,
) -> [i32; 7] {
    let mut costs = [0; 7];
    let mut r = Bytes::default();
    r.i32(world.tech().tree_fields(tree).player_index.into())
        .i32(TechnologyId::to_record(id).into())
        .i32(producer_number(class).into());
    for c in costs {
        r.i32(c.into());
    }
    sum_costs(&mut Prices { world, tree, current: None }, id, class, &mut costs);
    for c in costs {
        r.i32(c.into());
    }
    world.shared.recording.commit(tag(b"TSUM"), &r.0);
    costs
}

/// A player's file order and header remain stable across verification.
/// No world reference survives the error reporting callback.
pub struct Sweep {
    tree: TechTreeId,
    slot: i32,
    ids: Vec<TechnologyId>,
    head: Bytes,
    recording: std::sync::Arc<crate::app::capture::Recording>,
}

impl Sweep {
    pub fn prepare(world: &World, player: impl crate::ids::PlayerKey, slot: i32) -> Option<(Self, TreeChecksum)> {
        let tree = world.player(world.player_id_of_addr(player)?)?.objects.technologies?;
        let s = world.tech();
        let fields = s.tree_fields(tree);
        let mut ids: Vec<_> = s.node_keys(tree, None).collect();
        for &epoch in fields.epochs() {
            ids.push(s.node_data(epoch).expect("loaded epoch").fields.id);
        }
        let mut head = Bytes::default();
        head.u32(0);
        head.0.extend(tree_bytes(fields, fields.player_index).0);
        head.u32(ids.len() as u32);
        Some((Self { tree, slot, ids, head, recording: world.shared.recording.clone() }, s.tree_checksum(tree)))
    }

    pub fn write_header(&mut self, checksum: u32) {
        self.head.u32(checksum);
        self.recording.commit(tag(b"TSWP"), &self.head.0);
    }

    pub fn ids(&self) -> &[TechnologyId] {
        &self.ids
    }

    pub fn write_node(&self, world: &World, id: TechnologyId, classes: &[Option<TechnologyId>]) {
        let store = world.tech();
        let Some(node) = store.tree_get(self.tree, id) else { return };
        let data = store.node_data(node).expect("loaded node");
        let f = store.fields(node);
        let mut r = Bytes::default();
        r.u32(1).i32(self.slot.into());
        r.0.extend(node_bytes(f, Some(&data.fields), f.tree.map(|t| store.tree_fields(t)), store.epochs.count).0);
        r.u32(store.is_available(node) as u32).u32(store.is_obsolete(node) as u32);
        let class = data.unit_class(0);
        r.i32(ClassId::to_record(class).into());
        let safe = indexes_safe(data, classes.len());
        r.u32(safe as u32);
        if safe {
            let price = PreparedCost::in_world(world, node, class);
            for resource in 0..7 {
                for scale in [1.0, 0.75, 1.5] {
                    r.i32(price.resource(world, ResourceType::new(resource), scale).into());
                }
            }
        }
        if sum_safe(store, self.tree, Some(id), &mut BTreeSet::new(), classes) {
            let costs = sum_record(world, self.tree, Some(id), class);
            r.u32(1);
            for c in costs {
                r.i32(c.into());
            }
        } else {
            r.u32(0);
        }
        for chunk in self.ids.chunks(32) {
            let mut bits = 0;
            for (j, &other) in chunk.iter().enumerate() {
                if store.node_depends_on(self.tree, node, other) {
                    bits |= 1u32 << j;
                }
            }
            r.u32(bits);
        }
        self.recording.commit(tag(b"TSWP"), &r.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_uses_only_the_selected_tree_and_its_unresearched_prerequisites() {
        const NONE: i32 = TechnologyId::to_record(None);
        let mut world = World::new();
        let s = world.tech_mut();
        let tree = s.new_tree();
        let epoch = s.prepare_epoch(tree, 0);
        for (id, cost, prerequisite) in [(1000, 15, 1001), (1001, 23, NONE)] {
            let n = s.prepare_node(epoch);
            let d = &mut s.node_data_mut(n).unwrap().fields;
            d.id = TechnologyId::new(id);
            d.default_unit_class = Some(ClassId::new(0));
            d.costs[2] = cost;
            d.prerequisites = [prerequisite, NONE, NONE, NONE].map(TechnologyId::new);
            let fields = s.fields_mut(n);
            fields.is_available = true;
            fields.is_researched = false;
            fields.is_obsolete = false;
            fields.scen_editor_obsoleted = false;
            fields.obsolete_epoch = 10;
            s.index_database_node(epoch, 0, n);
        }
        assert!(sum_safe(s, tree, Some(TechnologyId::new(1000)), &mut BTreeSet::new(), &[None]));
        let prereq = s.tree_get(tree, TechnologyId::new(1001)).unwrap();
        assert_eq!(sum_record(&world, tree, Some(TechnologyId::new(1000)), None), [0, 0, 38, 0, 0, 0, 0]);
        world.tech_mut().fields_mut(prereq).is_researched = true;
        assert_eq!(sum_record(&world, tree, Some(TechnologyId::new(1000)), None), [0, 0, 15, 0, 0, 0, 0]);
    }

    #[test]
    fn only_ids_inside_the_tech_range_require_matching_nodes() {
        let mut store = TechStore::default();
        let tree = store.new_tree();
        let mut visiting = BTreeSet::new();
        assert!(sum_safe(&store, tree, Some(TechnologyId::new(-1)), &mut visiting, &[]));
        assert!(sum_safe(&store, tree, None, &mut visiting, &[]));
        assert!(!sum_safe(&store, tree, Some(TechnologyId::new(1001)), &mut visiting, &[]));
    }
}
