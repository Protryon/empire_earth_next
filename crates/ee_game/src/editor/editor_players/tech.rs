//! Technology lists use the same IDs for selection, transfers, the dependency marks and the replay.
//! MSVC's sort order for duplicate labels is part of the scenario editor's behavior.

use ee_sim::ids::{PlayerId, TechnologyId};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Enabled,
    Disabled,
}

impl Side {
    pub const ALL: [Self; 2] = [Self::Enabled, Self::Disabled];
    pub fn id(self) -> u32 {
        0x154 + self as u32
    }
    pub fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x154)? as usize).copied()
    }
    pub fn other(self) -> Self {
        match self {
            Self::Enabled => Self::Disabled,
            Self::Disabled => Self::Enabled,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TechList {
    pub ids: Arc<[TechnologyId]>,
    pub labels: Arc<[String]>,
    pub selected: Option<usize>,
    pub top: usize,
}

pub type Lists = [TechList; 2];

#[derive(Clone, Debug)]
pub struct Request {
    #[cfg(not(test))]
    pub(super) owner: &'static crate::sim_world::WorldCell,
    pub filter: super::TechFilter,
    pub player: PlayerId,
    pub by_epoch: bool,
    pub rebuild: Option<Lists>,
}

#[cfg(not(test))]
impl Request {
    pub fn run(self, sim_world: &ee_sim::World) -> Lists {
        if let Some(lists) = self.rebuild {
            return live::rebuild(
                self.owner,
                lists.map(|list| list.ids.to_vec()),
                self.filter,
                self.by_epoch,
                sim_world,
            );
        }
        crate::editor::editor_world::traced(
            sim_world,
            crate::ui_host::sgvw::EditorOp::FillTechs,
            [self.filter as i32, self.player.raw().into(), 0, 0],
            |world| live::fill(self.owner, self.filter, self.player, self.by_epoch, world),
        )
    }
}

impl TechList {
    // 450 pixels with a 3 pixel border at either end and a 17 pixel line height.
    pub const SHOWN: usize = (449 - 6) / 17;
    pub fn select(&mut self, line: usize) {
        if line >= self.ids.len() {
            return;
        }
        self.selected = Some(line);
        self.top = self.top.clamp((line + 1).saturating_sub(Self::SHOWN), line);
    }
    fn selected_id(&self) -> Option<TechnologyId> {
        self.ids.get(self.selected?).copied()
    }
    pub fn restore(&mut self, id: Option<TechnologyId>) {
        let line = id.and_then(|t| self.ids.iter().position(|&id| id == t)).unwrap_or(0);
        self.select(line);
    }

    /// Select the next technology left in this list after a transfer. The reverse search stops before row zero.
    pub fn neighbor(
        &self,
        range: std::ops::RangeInclusive<usize>,
        stays: impl Fn(TechnologyId) -> bool,
    ) -> Option<TechnologyId> {
        self.ids.get(range.clone())?;
        let (first, last) = range.into_inner();
        self.ids[last..].iter().chain(self.ids[..=first].iter().skip(1).rev()).copied().find(|&t| stays(t))
    }
    pub fn marks(&self, depends: impl Fn(TechnologyId, TechnologyId) -> bool) -> Vec<usize> {
        let Some(selected) = self.selected_id() else { return Vec::new() };
        self.ids
            .iter()
            .skip(self.top)
            .take(Self::SHOWN)
            .enumerate()
            .filter_map(|(row, &t)| (self.selected != Some(row + self.top) && depends(t, selected)).then_some(row))
            .collect()
    }
}

/// One tech's sort key: its epoch (of the id) and its name's bytes.
#[derive(Clone)]
struct Key {
    epoch: i32,
    name: Vec<u8>,
}

/// The four orders of `Rebuild` (`EESETLEpochUnitLess`, `EESETLEpochTechLess`: by epoch then name;
/// `EESETLUnitLess`, `EESETLTechLess`: by name; names in byte order, as `PlatMbsCmp`).
fn less(by_epoch: bool, l: &Key, r: &Key) -> bool {
    if by_epoch {
        l.epoch < r.epoch || (l.epoch == r.epoch && l.name < r.name)
    } else {
        l.name < r.name
    }
}

/// `Rebuild`'s sort: the ids ordered as `std::sort` with the predicate over their keys.
fn sort_techs(techs: &mut [TechnologyId], keys: &dyn Fn(TechnologyId) -> Key, by_epoch: bool) {
    let mut keyed: Vec<(TechnologyId, usize)> = Vec::with_capacity(techs.len());
    let mut table: Vec<Key> = Vec::with_capacity(techs.len());
    for &t in techs.iter() {
        keyed.push((t, table.len()));
        table.push(keys(t));
    }
    ee_sim::units::msvc_sort::sort_by(&mut keyed, |a, b| less(by_epoch, &table[a.1], &table[b.1]));
    for (d, s) in techs.iter_mut().zip(keyed) {
        *d = s.0;
    }
}

#[cfg(not(test))]
pub(crate) mod live {
    use super::*;
    use crate::editor::{editor_form_ffi as form, editor_players::TechFilter, editor_seplx};
    use crate::tech_tree::objects::{player_tree, published_player};
    use crate::ui_host::{tech_direct as tech, ui14a_direct as tree};

    struct Row {
        sort_epoch: i32,
        label_epoch: i32,
        name_id: i64,
    }

    pub fn rebuild(
        _owner: &crate::sim_world::WorldCell,
        input: [Vec<TechnologyId>; 2],
        filter: TechFilter,
        by_epoch: bool,
        sim_world: &ee_sim::World,
    ) -> Lists {
        // Resolve both lists against the same database. String lookups can
        // enter the UI, so keep only numeric sort and label inputs here.
        let rows = {
            let world = sim_world;
            let store = world.tech();
            input
                .iter()
                .flatten()
                .map(|&id| {
                    let node = store
                        .existing_global_tree()
                        .and_then(|tree| store.tree_get(tree, id))
                        .expect("the tree's tech node");
                    let data = &store.node_data(node).expect("a loaded tech node's data").fields;
                    let name_id = if filter == TechFilter::Technologies {
                        i64::from(data.name_id)
                    } else {
                        ee_sim::units::rec::ClassRef::at(data.unit_class as usize)
                            .and_then(|class| class.resolve(world))
                            .map_or(0, |class| i64::from(class.fields.name_string_id))
                    };
                    (id, Row { sort_epoch: store.epoch_of(id), label_epoch: store.epoch_of(data.id), name_id })
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let name = |id| crate::hud::hud_direct::resource_string(rows[&id].name_id).unwrap_or_default();
        input.map(|mut ids| {
            sort_techs(&mut ids, &|t| Key { epoch: rows[&t].sort_epoch, name: name(t).to_vec() }, by_epoch);
            let labels = ids
                .iter()
                .map(|&id| {
                    let text = name(id);
                    let text = String::from_utf8_lossy(text);
                    if by_epoch {
                        let epoch = rows[&id].label_epoch.wrapping_add(1);
                        format!("{epoch}: {text}")
                    } else {
                        text.into_owned()
                    }
                })
                .collect();
            TechList { ids: ids.into(), labels, ..Default::default() }
        })
    }

    pub fn fill(
        owner: &crate::sim_world::WorldCell,
        filter: TechFilter,
        player: PlayerId,
        by_epoch: bool,
        sim_world: &ee_sim::World,
    ) -> Lists {
        let ids = editor_seplx::visible_techs(filter, player, sim_world);
        rebuild(owner, ids, filter, by_epoch, sim_world)
    }

    fn tree_of(player: PlayerId, sim_world: &ee_sim::World) -> Option<ee_sim::ids::TechTreeId> {
        player_tree(published_player(player.raw().into(), sim_world), sim_world)
    }

    pub fn marks(list: &TechList, side: Side, player: PlayerId, sim_world: &ee_sim::World) -> Vec<usize> {
        if list.selected.is_none() {
            return Vec::new();
        }
        let Some(tree) = tree_of(player, sim_world) else { return Vec::new() };
        list.marks(|t, s| match side {
            Side::Enabled => tree::sh_tree_depends(tree, t, s, sim_world),
            Side::Disabled => tree::sh_tree_depends(tree, s, tech::sh_tree_data_id(tree, t, sim_world), sim_world),
        })
    }

    /// The action mutates the world's technology tree and can re-enter the editor via MarkChanged.
    /// Only hold a form lock when reading or publishing the two lists.
    pub fn transfer(
        shell: Option<crate::ui_runtime::world_form::FormKey>,
        side: Side,
        range: std::ops::RangeInclusive<usize>,
        sim_world: &mut ee_sim::World,
    ) {
        let Some(shell) = shell else { return };
        let Some((lists, player, filter, by_epoch)) = form::technologies(Some(shell)) else { return };
        let (_, owner, _) = form::building_tab(shell);
        let source = &lists[side as usize];
        let Some(moving) = source.ids.get(range.clone()).filter(|ids| !ids.is_empty()) else { return };
        let Some(tree) = tree_of(player, sim_world) else { return };
        let disable = side == Side::Enabled;
        let mut reached = false;
        for &id in moving {
            tree::sh_tree_set_obsoleted(owner, tree, id, disable, sim_world);
            reached |= tree::sh_tree_epoch_reached(tree, id, sim_world);
        }
        if reached {
            crate::ui_host::ui15a_direct::sh_tree_mark_player(tree, sim_world);
        }
        let next = source.neighbor(range, |id| tree::sh_tree_obsoleted(tree, id, sim_world) != disable);
        let other = side.other() as usize;
        let saved = lists[other].selected_id();
        let mut rebuilt = fill(owner, filter, player, by_epoch, sim_world);
        rebuilt[side as usize].restore(next);
        rebuilt[other].restore(saved);
        form::update_model(Some(shell), |state| state.tech_lists = rebuilt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tech(id: i32) -> TechnologyId {
        TechnologyId::new(id)
    }

    #[test]
    fn transferred_technologies_keep_the_next_survivor_and_the_other_selection() {
        let mut list = TechList { ids: Arc::from([41, 43, 47, 53, 59].map(TechnologyId::new)), ..Default::default() };
        assert_eq!(list.neighbor(1..=2, |id| id == tech(59)), Some(tech(59)));
        assert_eq!(list.neighbor(3..=4, |id| id == tech(43)), Some(tech(43)));
        assert_eq!(list.neighbor(1..=4, |id| id == tech(41)), None);
        assert_eq!(list.neighbor(0..=5, |_| true), None);
        list.restore(Some(tech(47)));
        assert_eq!(list.selected, Some(2));
        list.restore(None);
        assert_eq!(list.selected, Some(0));
        list.select(100);
        assert_eq!(list.selected, Some(0));
    }

    #[test]
    fn marks_only_include_visible_dependents_relative_to_the_window() {
        let mut list = TechList { ids: (0..80).map(TechnologyId::new).collect(), ..Default::default() };
        list.select(40);
        assert_eq!(list.top, 15);
        assert_eq!(list.marks(|t, s| s == tech(40) && [13, 16, 40, 41].contains(&t.raw())), [1]);
        list.select(0);
        assert_eq!(list.top, 0);
        assert_eq!(list.marks(|t, _| t == tech(1)), [1]);
    }

    #[test]
    fn rebuild_sorts_by_epoch_then_name_as_msvc_sort() {
        // equal keys keep the introsort's order; the names sort bytewise
        let names = |t: TechnologyId| -> Key {
            let t = t.raw();
            let n: &[u8] = match t % 4 {
                0 => b"Archer",
                1 => b"Zebra",
                2 => b"archer",
                _ => b"Archer",
            };
            Key { epoch: t / 10, name: n.to_vec() }
        };
        let mut v: Vec<TechnologyId> = (0..60).rev().map(TechnologyId::new).collect();
        sort_techs(&mut v, &names, true);
        for w in v.windows(2) {
            let (a, b) = (names(w[0]), names(w[1]));
            assert!(!less(true, &b, &a));
        }
        // the same permutation as the MSVC sort over the ids with the keys' predicate
        let mut ids: Vec<TechnologyId> = (0..60).rev().map(TechnologyId::new).collect();
        ee_sim::units::msvc_sort::sort_by(&mut ids, |a, b| less(true, &names(*a), &names(*b)));
        assert_eq!(v, ids);
        // by name only
        let mut w: Vec<TechnologyId> = (0..8).map(TechnologyId::new).collect();
        sort_techs(&mut w, &names, false);
        assert_eq!(names(w[0]).name, b"Archer");
        assert_eq!(names(w[7]).name, b"archer");
    }
}
