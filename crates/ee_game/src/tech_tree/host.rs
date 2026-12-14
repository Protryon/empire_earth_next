//! The tech tree's C++ bodies (was EETechTree.cpp's EETechHost and EETechMedia, the tree's file load, its
//! interface refresh and the cost sum's callbacks; EETechTreeEpoch.cpp's node list walks and media; EETechTreeNode.cpp's
//! cost): the walks themselves are ee_sim tech's (nodes.rs); this is the host they call, now Rust over one-statement
//! cases of EETechTree.cpp's `EECore9OpD6` and EETechTreeNode.cpp's `EECore9OpD7` ([`crate::gamecpp::EeGameCpp`]'s `Tk` ops).
//! The trees', epochs', nodes' and node data's plain members are read in place through their Rust records.
//!
//! Simulation code (RUST_PLAN 2.1): the cost's inputs are the C++'s values; the formula is ee_sim's `ee_tech_node_cost`.

use std::ffi::c_void;

use ee_sim::ids::TechNodeId;
use ee_sim::tech::ffi::ee_tech_sum_costs;
use ee_sim::tech::node_media::{EE_TECH_HOST_MEDIA, EE_TECH_HOST_MEDIA_EFFECT};
use ee_sim::tech::nodes::{
    EeTechHostIo, EeTechNodeDataFields, EE_TECH_HOST_ASSERT, EE_TECH_HOST_CLASS_TYPE, EE_TECH_HOST_EFFECT,
    EE_TECH_HOST_EFFECT_COUNT, EE_TECH_HOST_EPOCH, EE_TECH_HOST_EPOCHS, EE_TECH_HOST_EVENTS_ENABLED,
    EE_TECH_HOST_IS_LOCAL, EE_TECH_HOST_NEEDS_UNIT_MEDIA, EE_TECH_HOST_NODE, EE_TECH_HOST_ON_RESEARCHED,
    EE_TECH_HOST_SHOW_EPOCH_NAME, EE_TECH_HOST_STATISTIC, EE_TECH_HOST_TRIGGER, EE_TECH_HOST_UNLOAD_UNIT_MEDIA,
    EE_TECH_HOST_UPDATE_INTERFACE,
};
use ee_sim::tech::nodes_capture::{EE_TECH_HOST_PLAYER_INDEX, EE_TECH_HOST_UNIT_ID};
use ee_sim::tech::pricing::PreparedCost;
use ee_sim::tech::tech_ids::{ee_tech_clear_node_epochs, ee_tech_set_epoch_count};
use ee_sim::tech::tree::{SumCostsNode, SumCostsView};

use super::load;
use super::objects as ob;
use crate::gamecpp::{h, O, P};
use ee_data::tables::EeDataGameVariantFields;
use ee_sim::tech::node_media::cost_string;
use ee_sim::tech::nodes::EeTechNodeOp;
use ee_sim::tech::store;

/// `kErrorOK`.
const TK_OK: i64 = 0;
/// The statistics series OnResearched resets (EEPlayer::mSavedGroups' 0x13).
const TK_STAT_EPOCHS: i64 = 0x13;

fn node_data(node: TechNodeId) -> EeTechNodeDataFields {
    ob::nd(node)
}

/// The media mask's media kinds (ee_sim tech node_media.rs EE_TECH_MEDIA_*): one media call on the player's behalf.
fn media(player: P, what: i32, id: i32, load: bool) {
    use ee_sim::tech::node_media::{
        EE_TECH_MEDIA_AREA_EFFECT, EE_TECH_MEDIA_BUTTON, EE_TECH_MEDIA_CLASS, EE_TECH_MEDIA_CLASS_BUTTONS,
        EE_TECH_MEDIA_EPOCH, EE_TECH_MEDIA_ITEM, EE_TECH_MEDIA_SLEEP, EE_TECH_MEDIA_SOUND,
    };
    let id = id as i64;
    let op = match what {
        EE_TECH_MEDIA_BUTTON => {
            // EEButtonObject::Get(id)->Acquire() / Release() (ee_game's bodies)
            let button = ob::button_get(id) as *mut c_void;
            if load {
                crate::gamecpp::db_media::ee_gamecpp_db_button_acquire(button);
            } else {
                crate::gamecpp::db_media::ee_gamecpp_db_button_release(button);
            }
            return;
        }
        EE_TECH_MEDIA_AREA_EFFECT => {
            // gAEManager's template media (the original's unload called LoadTemplateMedia again)
            #[cfg(not(test))]
            crate::screens::area_effect_ffi::ee_screens_aem_template_media(
                crate::screens::ae_direct::aem_manager(),
                id as u64,
                load,
            );
            return;
        }
        EE_TECH_MEDIA_ITEM => {
            // EEMedia::Get(id)->LoadMedia() / UnloadMedia()
            let item = crate::preload_media::media_get(id as u32 as u64);
            crate::preload_media::media_load(item, load);
            return;
        }
        EE_TECH_MEDIA_SOUND => {
            crate::gamecpp::sound_object_load(id as i32, load);
            return;
        }
        EE_TECH_MEDIA_CLASS => {
            if load {
                crate::preload::set_unit_class_media(player, id);
                return;
            }
            O::PlUnloadClassMedia
        }
        EE_TECH_MEDIA_CLASS_BUTTONS => {
            if load {
                O::PlLoadButtons
            } else {
                O::PlUnloadClassButtons
            }
        }
        EE_TECH_MEDIA_EPOCH => {
            // the player's EpochMediaLoaded / EpochMediaUnloaded (a computer player's only)
            // SAFETY: a live player
            ee_sim::units::player_kind::ee_units_player_epoch_media(player as *mut c_void, id as i32, load);
            return;
        }
        EE_TECH_MEDIA_SLEEP => {
            ee_base::plat_core::time::PlatSleep(1);
            return;
        }
        _ => return,
    };
    h(op, player, &[id]);
}

/// EETechTree::UpdateInterface: for the local player's tree, the new epoch's name shown and the main game form's
/// group panel refreshed.
pub fn ee_gamecpp_tech_update_interface(tree: *mut c_void, epoch_changed: bool) {
    let tree = tree as P;
    let current = crate::gamecpp::records::PlayerRoster::capture().current();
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
pub(crate) fn world_variant() -> EeDataGameVariantFields {
    ee_data::tables::game_variant(ee_sim::world::view::world_options(false).mVariant as usize)
        .expect("active world game variant")
}

/// The walks' host (ee_sim tech nodes.rs EE_TECH_HOST_*; was EETechTree.cpp's EETechHost): the tree's containers, the
/// entry points the simulation capture wraps, the world, the events, the interface and the media.
pub fn ee_gamecpp_tech_host(tree: ee_sim::tech::nodes::TechCtx, op: i32, io: &mut EeTechHostIo) -> i32 {
    let tree = tree.0;
    // the call's node (the ops that read it are passed one)
    let node = io.node;
    let node = || node.expect("the call's tech node");
    let unit = io.unit as P;
    let v = &mut io.v;
    match op {
        EE_TECH_HOST_EPOCHS => v[0] = ob::epoch_count(tree) as i32,
        EE_TECH_HOST_EPOCH => io.node = Some(ob::epoch_at(tree, v[0] as i64)),
        EE_TECH_HOST_PLAYER_INDEX => v[0] = load::player_index(tree) as i64 as i32,
        EE_TECH_HOST_UNIT_ID => {
            // the complex unit's mUnitID
            let id = ee_sim::units::unit_geom::with_unit(unit as u64, |u| u.id());
            v[0] = if unit != 0 { id.unwrap_or(0) as i32 } else { -1 };
        }
        EE_TECH_HOST_NODE => {
            let Some(found) = ob::get(tree, v[0] as i32) else {
                return 0;
            };
            io.node = Some(found);
            return 1;
        }
        EE_TECH_HOST_NEEDS_UNIT_MEDIA => return load::ee_gamecpp_tech_needs_unit_media(node(), true) as i32,
        EE_TECH_HOST_TRIGGER => {
            let (index, player) = (load::player_index(tree), load::player_pointer(tree));
            ee_sim::scenario::event::ee_scenario_ev_trigger(
                v[0] as i32,
                index,
                v[1] as i32,
                player as *mut c_void,
                unit as *mut c_void,
            );
        }
        EE_TECH_HOST_UPDATE_INTERFACE => ee_gamecpp_tech_update_interface(tree as *mut c_void, v[0] != 0),
        EE_TECH_HOST_ON_RESEARCHED => {
            // OnResearched 0x1ccdac: the player's epoch hook and statistics series 0x13 (its unit: always NULL)
            let player = tree_player(tree);
            if player != 0 {
                // SAFETY: a live player
                ee_sim::units::player_kind::ee_units_player_epoch_reached(player as *mut c_void, v[0] as i32);
                // SAFETY: as above (`mSavedGroups.Reset(0x13, 1)`)
                ee_sim::units::player_stats::player_record(player as u64, 1, TK_STAT_EPOCHS, 1);
            }
        }
        EE_TECH_HOST_STATISTIC => {
            // `mSavedGroups.Set(series, value)` (v[0] 2) or `Reset(series, 1)` of the tree's player
            let player = if v[0] == 1 { tree_player(tree) } else { load::player_pointer(tree) };
            let (what, value) = if v[0] == 2 { (0, v[2] as i64) } else { (1, 1) };
            // SAFETY: the tree's live player
            ee_sim::units::player_stats::player_record(player as u64, what, v[1] as i64, value);
        }
        EE_TECH_HOST_UNLOAD_UNIT_MEDIA => {
            let player = tree_player(tree);
            h(O::PlUnloadClassMedia, player, &[v[0] as i64]);
        }
        EE_TECH_HOST_EVENTS_ENABLED => {
            ee_sim::scenario::event_native::set_events_enabled(v[0] != 0);
        }
        EE_TECH_HOST_IS_LOCAL => {
            let roster = crate::gamecpp::records::PlayerRoster::capture();
            return (roster.at(load::player_index(tree) as i64) == roster.current()) as i32;
        }
        EE_TECH_HOST_SHOW_EPOCH_NAME => show_epoch_name(tree, Some(v[0] as i64)),
        EE_TECH_HOST_ASSERT => {
            verify_failed(v[0] as i64);
        }
        EE_TECH_HOST_EFFECT_COUNT => {
            return ee_sim::scenario::event::event_effect_count(node_data(node()).mResearchedEvent)
                .map_or(0, |n| n as i32);
        }
        EE_TECH_HOST_EFFECT => {
            let e = effect(node(), v[0]);
            (v[0], v[1], v[2]) = (e.mKind, e.mUnitClass, e.mTechnology);
        }
        EE_TECH_HOST_MEDIA_EFFECT => {
            let e = effect(node(), v[0]);
            v[0] = e.mKind;
            v[1] = match e.mKind {
                1 => e.mButton,
                2 => e.mAreaEffect,
                6 => e.mMediaIndex,
                0x13 => e.mNewUnitClass,
                _ => e.mSoundID,
            };
            v[2] = (e.mAttribute == 0x28) as i32;
        }
        EE_TECH_HOST_MEDIA => media(unit, v[0], v[1], v[2] != 0),
        EE_TECH_HOST_CLASS_TYPE => {
            let Some(kind) = crate::gamecpp::records::with_class_at(v[0] as usize, |class| class.unit_type()) else {
                return 0;
            };
            v[0] = kind as i32;
            return 1;
        }
        _ => {}
    }
    0
}

/// Effect `i` of the node's researched event (a record of gEventEffects, copied out).
fn effect(node: TechNodeId, i: i32) -> ee_sim::scenario::event::EeScenarioEvEffect {
    let ev_id = node_data(node).mResearchedEvent;
    let id = ee_sim::scenario::event::event_effect_index(ev_id, i as u32 as usize).unwrap_or(100000);
    ee_sim::scenario::event::effect_by_index(id as u32).unwrap_or_default()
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
