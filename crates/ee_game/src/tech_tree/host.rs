//! The tech tree's C++ bodies (was EETechTree.cpp's EETechHost and EETechMedia, the tree's file load, its
//! interface refresh and the cost sum's callbacks; EETechTreeEpoch.cpp's node list walks and media; EETechTreeNode.cpp's
//! cost): the walks themselves are ee_sim tech's (nodes.rs); this is the host they call, now Rust over one-statement
//! cases of EETechTree.cpp's `EECore9OpD6` and EETechTreeNode.cpp's `EECore9OpD7` ([`crate::gamecpp::EeGameCpp`]'s `Tk` ops).
//! The trees', epochs', nodes' and node data's plain members are read in place through their Rust records.
//!
//! Simulation code (RUST_PLAN 2.1): the cost's inputs are the C++'s values; the formula is ee_sim's `ee_tech_node_cost`.

use std::ffi::c_void;

use ee_sim::ids::TechNodeId;
use ee_sim::ids::TechTreeId;
use ee_sim::tech::ffi::ee_tech_sum_costs;
use ee_sim::tech::node_media::Media;
use ee_sim::tech::nodes::{EeTechNodeDataFields, TechGame};
use ee_sim::tech::pricing::PreparedCost;
use ee_sim::tech::tech_ids::{ee_tech_clear_node_epochs, ee_tech_set_epoch_count};
use ee_sim::tech::tree::{SumCostsNode, SumCostsView};

use super::load;
use super::objects as ob;
use crate::gamecpp::{h, O, P};
#[cfg(not(test))]
use ee_data::tables::EeDataGameVariantFields;
use ee_sim::tech::node_media::cost_string;
use ee_sim::tech::nodes::EeTechNodeOp;
use ee_sim::tech::store;

/// `kErrorOK`.
const TK_OK: i64 = 0;
/// The statistics series OnResearched resets (EEPlayer::mSavedGroups' 0x13).
const TK_STAT_EPOCHS: i32 = 0x13;

fn node_data(node: TechNodeId) -> EeTechNodeDataFields {
    ob::nd(node)
}

fn media(player: P, what: Media, id: i32, load: bool) {
    let id = id as i64;
    let op = match what {
        Media::Button => {
            ee_sim::world::unit_class_fields::ButtonHandle::from_index(id as i32).load_media(load);
            return;
        }
        Media::AreaEffect => {
            // gAEManager's template media (the original's unload called LoadTemplateMedia again)
            #[cfg(not(test))]
            ee_sim::world::game_hooks::area_records().template_media(id as u32, load);
            return;
        }
        Media::Item => {
            // EEMedia::Get(id)->LoadMedia() / UnloadMedia()
            let item = crate::preload_media::media_get(id as u32 as u64);
            crate::preload_media::media_load(item, load);
            return;
        }
        Media::Sound => {
            crate::gamecpp::sound_object_load(id as i32, load);
            return;
        }
        Media::Class => {
            if load {
                crate::preload::set_unit_class_media(player, id);
                return;
            }
            O::PlUnloadClassMedia
        }
        Media::ClassButtons => {
            if load {
                O::PlLoadButtons
            } else {
                O::PlUnloadClassButtons
            }
        }
        Media::Epoch => {
            // the player's EpochMediaLoaded / EpochMediaUnloaded (a computer player's only)
            // SAFETY: a live player
            ee_sim::units::player_kind::ee_units_player_epoch_media(player as *mut c_void, id as i32, load);
            return;
        }
        Media::Sleep => {
            ee_base::plat_core::time::PlatSleep(1);
            return;
        }
    };
    h(op, player, &[id]);
}

/// EETechTree::UpdateInterface: for the local player's tree, the new epoch's name shown and the main game form's
/// group panel refreshed.
pub fn ee_gamecpp_tech_update_interface(tree: *mut c_void, epoch_changed: bool) {
    let tree = tree as P;
    let current = crate::gamecpp::records::PublishedWorld::capture().current();
    if current == 0 || load::player_index(tree) as i64 != ob::player_id(current) {
        return;
    }
    if epoch_changed {
        show_epoch_name(tree, None);
    } else {
        refresh_group();
    }
}

/// The epoch's name (the current epoch's, or `epoch`'s) posted, then the group panel refreshed.
fn show_epoch_name(tree: P, epoch: Option<i64>) {
    let epoch = epoch.unwrap_or_else(|| ob::with_tree(tree, |t| t.mCurrentEpoch as i64));
    let title = ee_sim::tech::tech_ids::ee_tech_epoch_title_id(epoch as i32) as i32;
    ob::with_tree_mut(tree, |t| t.mEpochNameID = title);
    // gUserInterface->PostShowEpochName()
    crate::screens::ui_objects::ui_post(0x404, std::ptr::null_mut(), std::ptr::null_mut());
    refresh_group();
}

/// `if (gUIManager->GetMainGameForm()) ...->mRefreshGroup = true`.
fn refresh_group() {
    crate::gamecpp::records::with_main_form(|m| {
        m.mRefreshGroup = true;
    });
}

/// `ESVERIFY_AT(false, line)` (EEPlayer.cpp's TkAssert).
fn verify_failed(line: i64) {
    ee_base::error::verify("C:\\EEX\\Empire Earth\\Player\\EEPlayer.cpp", line as u32, "false");
}

/// The active variant's record.
#[cfg(not(test))]
pub(crate) fn world_variant() -> EeDataGameVariantFields {
    ee_data::tables::game_variant(ee_sim::world::view::world_options(false).mVariant as usize)
        .expect("active world game variant")
}

pub struct Game;
impl TechGame for Game {
    #[cfg(test)]
    fn trigger(&self, _: TechTreeId, _: i32, _: i32, _: Option<ee_sim::ids::UnitId>) {
        panic!("live scenario services are unavailable in game unit tests")
    }
    #[cfg(not(test))]
    fn trigger(&self, tree: TechTreeId, event: i32, id: i32, unit: Option<ee_sim::ids::UnitId>) {
        let tree = tree.to_raw() as P;
        let (index, player) = (load::player_index(tree), load::player_pointer(tree));
        ee_sim::scenario::event::ee_scenario_ev_trigger::<crate::gamecpp::scenario_host::Game>(
            event,
            index,
            id,
            player as u64,
            crate::gamecpp::records::unit_handle_opt(unit) as u64,
        );
    }
    fn update_interface(&self, tree: TechTreeId, changed: bool) {
        ee_gamecpp_tech_update_interface(tree.to_raw() as *mut c_void, changed)
    }
    fn on_researched(&self, tree: TechTreeId, id: i32) {
        let player = tree_player(tree.to_raw() as P);
        if player != 0 {
            ee_sim::units::player_kind::ee_units_player_epoch_reached(player as *mut c_void, id);
            ee_sim::units::player_stats::series(player as u64, TK_STAT_EPOCHS).raise(1);
        }
    }
    fn count_research(&self, tree: TechTreeId) {
        let player = tree_player(tree.to_raw() as P);
        ee_sim::units::player_stats::series(player as u64, 0x16).raise(1);
    }
    fn count_epoch(&self, tree: TechTreeId) {
        let player = load::player_pointer(tree.to_raw() as P);
        ee_sim::units::player_stats::series(player as u64, 0xc).raise(1);
    }
    fn set_epoch_stat(&self, tree: TechTreeId, epoch: i32) {
        let player = load::player_pointer(tree.to_raw() as P);
        ee_sim::units::player_stats::series(player as u64, 0xc).set(epoch);
    }
    fn unload_unit_media(&self, tree: TechTreeId, class: i32) {
        h(O::PlUnloadClassMedia, tree_player(tree.to_raw() as P), &[class.into()]);
    }
    fn enable_events(&self, enabled: bool) {
        ee_sim::scenario::event_native::set_events_enabled(enabled);
    }
    fn is_local(&self, tree: TechTreeId) -> bool {
        let roster = crate::gamecpp::records::PublishedWorld::capture();
        roster.at(load::player_index(tree.to_raw() as P) as i64) == roster.current()
    }
    fn show_epoch_name(&self, tree: TechTreeId, id: i32) {
        show_epoch_name(tree.to_raw() as P, Some(id.into()));
    }
    fn verify_failed(&self, line: i32) {
        verify_failed(line.into());
    }
    fn needs_unit_media(&self, node: TechNodeId) -> bool {
        load::ee_gamecpp_tech_needs_unit_media(node, true)
    }
    fn class_type(&self, class: i32) -> Option<i32> {
        crate::gamecpp::records::with_class_at(class as usize, |class| class.unit_type() as i32)
    }
    fn media(&self, player: P, kind: Media, id: i32, load: bool) {
        media(player, kind, id, load)
    }
}

/// EETechTree::Load (the tech tree file): every epoch block (the original: exactly 15), the epoch count, and the
/// epoch range reset to all epochs.
pub fn ee_gamecpp_tech_load_file(tree: *mut c_void, file: *mut c_void) -> i32 {
    let (tree, file) = (tree as P, file as P);
    let mut result = TK_OK;
    crate::gamecpp::gameops_direct::file_open_read(file, &[], &[]);
    let mut length: u32 = 0;
    crate::gamecpp::db_text::file_length(file, &mut length);
    let mut position: i32 = 0;
    let mut count: i64 = 0;
    ee_tech_clear_node_epochs();
    while result == TK_OK
        && ee_base::fs::CppFile(file as *mut _).position(&mut position) as i64 == TK_OK
        && (position as u32) < length
    {
        ob::epochs_resize(tree, count + 1);
        result = load::ee_gamecpp_tech_epoch_load(ob::epoch_at(tree, count), file as *mut c_void, tree as *mut c_void)
            as i64;
        count += 1;
    }
    ee_tech_set_epoch_count(count as i32);
    ob::with_tree_mut(tree, |t| {
        t.mStartEpoch = 0;
        t.mIsLoaded = false;
        t.mEndEpoch = (count - 1) as i32;
    });
    crate::gamecpp::gameops_direct::file_close(file, &[], &[]);
    result as i32
}

/// EETechTree::UnloadAll: every epoch unloaded.
pub fn ee_gamecpp_tech_unload_all(tree: *mut c_void) {
    let tree = tree as P;
    for i in 0..ob::epoch_count(tree) {
        ee_gamecpp_tech_epoch_delete_nodes(ob::epoch_at(tree, i), true);
    }
}

/// EETechTree::GetNodeIDs (`all`) and GetEpochNodeIDs: the node ids of every epoch, or of one (out of range: none).
pub fn ee_gamecpp_tech_node_ids(tree: P, all: bool, epoch: i32) -> Vec<i32> {
    let tree = ob::live_tree(tree);
    store::with(|s| {
        let mut ids = Vec::new();
        for (i, &node) in s.tree_fields(tree).epochs().iter().enumerate() {
            if all || i as i64 == epoch as i64 {
                if let Some(lists) = s.lists(node) {
                    ids.extend(lists.nodes.keys().copied());
                }
            }
        }
        ids
    })
}

/// SumCosts visits a node, then asks for each of its five resource costs.
/// Only retain owned pricing data for that run of requests, never a store
/// borrow over availability checks or a recursive visit.
struct TreeSumView {
    tree: ee_sim::ids::TechTreeId,
    current: Option<PreparedCost>,
}

impl SumCostsView for TreeSumView {
    fn node(&mut self, id: i32) -> Option<SumCostsNode> {
        self.current = None;
        let (node, d, researched, unit_class) = store::with(|s| {
            let node = s.tree_get(self.tree, id)?;
            let d = s.node_data(node).expect("a loaded tech node's data");
            Some((node, d.fields, s.fields(node).mIsResearched, d.unit_class(0)))
        })?;
        let available = ob::is_available(node);
        Some(SumCostsNode {
            id: d.mID,
            unit_class,
            prerequisites: [d.mPrerequisite1, d.mPrerequisite2, d.mPrerequisite3, d.mPrerequisite4],
            available,
            researched,
        })
    }
    fn cost(&mut self, id: i32, resource: i32, unit_class: i32) -> i32 {
        let tree = self.tree;
        let price = self.current.get_or_insert_with(|| {
            let node = store::tree_get(tree, id).expect("the tree's tech node");
            PreparedCost::for_node(node, unit_class)
        });
        price.resource(resource, 1.0)
    }
    fn class_technology(&mut self, unit_class: i32) -> i32 {
        ob::class_technology(unit_class as i64) as i32
    }
}

/// EETechTree::SumCostsUncaptured: the resource costs of a tech and every unresearched prerequisite and upgrade path
/// to it (ee_sim's sum over the tree's nodes).
pub fn ee_gamecpp_tech_sum_costs(tree: *mut c_void, id: i32, unit_class: i32, costs: &mut [i32; 7]) {
    let Some(tree) = ob::tree_id(tree as P) else {
        return;
    };
    ee_tech_sum_costs(&mut TreeSumView { tree, current: None }, id, unit_class, costs);
}

/// EETechTreeNode::GetCostString: the "Food: n Gold: n ..." text of the node's (virtual) GetCost for a unit class
/// into `out` (a UWideString; wood shown as carbon on the carbon maps; ee_sim tech node_media.rs; 511 bytes at most).
pub fn ee_gamecpp_tech_cost_string(node: TechNodeId, unit_class: i32, scale: f32, out: *mut c_void) {
    // SAFETY: the world's bool member
    let carbon =
        crate::gamecpp::records::world(crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize).mUsingCarbon;
    let price = PreparedCost::for_node(node, unit_class);
    let mut cost = |r: i32, s: f32| price.resource(r, s);
    let mut text = cost_string(&mut cost, scale, carbon).into_bytes();
    text.truncate(511);
    text.push(0);
    crate::gamecpp::wstr::assign(out as P, &text);
}

pub(crate) use ee_sim::tech::tree_objects::tree_player;

/// Changes the epoch's lists (no host call inside `f`).
fn with_lists<R>(epoch: TechNodeId, f: impl FnOnce(&mut store::EpochLists) -> R) -> R {
    store::with_mut(|s| f(s.lists_mut(epoch).expect("an epoch's lists")))
}

/// A node into its epoch by its id (a node already there under the id is kept: std::map::insert).
pub(crate) fn epoch_insert(epoch: TechNodeId, node: TechNodeId) {
    let id = node_data(node).mID;
    with_lists(epoch, |l| {
        l.nodes.entry(id).or_insert(node);
    });
}

/// The epoch's nodes, in their map's order.
pub(crate) fn epoch_nodes(epoch: TechNodeId) -> Vec<TechNodeId> {
    store::epoch_nodes(epoch)
}

/// EETechTreeEpoch's destructor's body: its nodes deleted (its lists go with the epoch: objects.rs node_delete).
pub(crate) fn ee_gamecpp_tech_epoch_free(epoch: TechNodeId) {
    ee_gamecpp_tech_epoch_delete_nodes(epoch, false);
}

/// EETechTreeEpoch::DeleteNodes (`unload`: Unload, each node unloaded first, then the epoch's data deleted; 0).
pub fn ee_gamecpp_tech_epoch_delete_nodes(epoch: TechNodeId, unload: bool) -> i32 {
    for node in epoch_nodes(epoch) {
        if unload {
            load::ee_gamecpp_tech_node_unload(node);
        }
        ob::node_delete(node);
    }
    with_lists(epoch, |l| l.nodes.clear());
    if unload {
        ob::data_delete(epoch);
    }
    0
}

/// [`ee_gamecpp_tech_node_ids`] of every epoch.
pub fn node_ids(tree: P) -> Vec<i32> {
    ee_gamecpp_tech_node_ids(tree, true, 0)
}

/// EETechTreeEpoch::LoadMedia: the media of every unit class the epoch's buildings make (kept in its loaded list),
/// then the epoch's own.
pub fn ee_gamecpp_tech_epoch_load_media(epoch: TechNodeId, player: *mut c_void) {
    let player = player as P;
    for node in epoch_nodes(epoch) {
        if load::ee_gamecpp_tech_needs_unit_media(node, true) {
            let unit_class = node_data(node).mUnitClass;
            crate::preload::set_unit_class_media(player, unit_class as i64);
            with_lists(epoch, |l| l.loaded.push(unit_class));
        }
    }
    ob::walk(epoch, EeTechNodeOp::Media, 1, false, player);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_statistic_series_is_the_epochs() {
        assert_eq!(TK_STAT_EPOCHS, 0x13);
    }
}
