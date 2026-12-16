//! Technology database loading, presentation and media requests from the simulation.

use std::ffi::c_void;

use ee_sim::ids::TechNodeId;
use ee_sim::tech::node_media::Media;
use ee_sim::tech::pricing::PreparedCost;

use super::load;
use super::objects as ob;
use crate::gamecpp::P;
use ee_sim::tech::node_media::cost_string;
use ee_sim::tech::store;
use ee_sim::units::upgrade_media::Request;

/// `kErrorOK`.
const TK_OK: i64 = 0;

pub(crate) fn media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    areas: &ee_sim::tech::area_records::AreaRecords,
    player: P,
    what: Media,
    id: i32,
    load: bool,
) {
    let id = id as i64;
    let op = match what {
        Media::Button => {
            let data = owner.inspect(|world| world.data().clone());
            ee_sim::world::unit_class_fields::ButtonHandle::from_index(&data, id as i32).load_media(&data, load);
            return;
        }
        Media::AreaEffect => {
            // gAEManager's template media (the original's unload called LoadTemplateMedia again)
            #[cfg(not(test))]
            areas.template_media(owner, id as u32, load);
            #[cfg(test)]
            let _ = areas;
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
                crate::preload::set_unit_class_media(owner, player, id);
                return;
            }
            Request::Unload
        }
        Media::ClassButtons => {
            if load {
                Request::LoadButtons
            } else {
                Request::UnloadButtons
            }
        }
        Media::Epoch => unreachable!("the simulation handles epoch changes"),
        Media::Sleep => {
            ee_base::plat_core::time::PlatSleep(1);
            return;
        }
    };
    crate::gamecpp::player_class_media(owner, player, id as i32, op);
}

pub(crate) fn show_epoch_name() {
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

pub(crate) fn tree(tree: P) -> ee_sim::tech::nodes::TreeWalk<'static> {
    ee_sim::tech::nodes::TreeWalk::in_owner(ob::owner_cell(), ob::live_tree(tree))
}

/// EETechTree::Load (the tech tree file): every epoch block (the original: exactly 15), the epoch count, and the
/// epoch range reset to all epochs.
pub(crate) fn load_database(cell: &crate::sim_world::WorldCell, file: P) -> i32 {
    let tree = cell.update(std::panic::Location::caller(), |w| w.tech_mut().global_tree());
    let mut result = TK_OK;
    crate::gamecpp::gameops_direct::file_open_read(file, &[], &[]);
    let mut length: u32 = 0;
    crate::gamecpp::db_text::file_length(file, &mut length);
    let mut position: i32 = 0;
    let mut count = 0;
    cell.update(std::panic::Location::caller(), |w| w.tech_mut().begin_database());
    while result == TK_OK
        && unsafe { ee_base::fs::CppFile::from_raw(file as *mut _) }.position(&mut position) as i64 == TK_OK
        && (position as u32) < length
    {
        result = load::load_epoch(cell, tree, count, crate::gamecpp::persistent::Pf(file));
        count += 1;
    }
    cell.update(std::panic::Location::caller(), |w| w.tech_mut().finish_database(tree, count as i32));
    crate::gamecpp::gameops_direct::file_close(file, &[], &[]);
    result as i32
}

/// EETechTree::GetNodeIDs (`all`) and GetEpochNodeIDs: the node ids of every epoch, or of one (out of range: none).
pub fn ee_gamecpp_tech_node_ids(tree: P, all: bool, epoch: i32) -> Vec<i32> {
    let tree = ob::live_tree(tree);
    ob::read_tech(|w| w.tech().node_keys(tree, (!all).then_some(epoch)).collect())
}

/// EETechTreeNode::GetCostString: the "Food: n Gold: n ..." text of the node's (virtual) GetCost for a unit class
/// into `out` (a UWideString; wood shown as carbon on the carbon maps; ee_sim tech node_media.rs; 511 bytes at most).
pub fn ee_gamecpp_tech_cost_string(node: TechNodeId, unit_class: i32, scale: f32, out: *mut c_void) {
    let (carbon, price) = ob::read_tech(|world| {
        let carbon = ee_sim::world::WorldView::from_world(world).is_some_and(|v| v.using_carbon());
        (carbon, PreparedCost::in_world(world, node, unit_class))
    });
    let mut cost = |r: i32, s: f32| price.resource(r, s);
    let mut text = cost_string(&mut cost, scale, carbon).into_bytes();
    text.truncate(511);
    text.push(0);
    crate::gamecpp::wstr::assign(out as P, &text);
}

/// Changes the epoch's lists (no host call inside `f`).
fn with_lists<R>(epoch: TechNodeId, f: impl FnOnce(&mut store::EpochLists) -> R) -> R {
    ob::write_tech(|w| f(w.tech_mut().lists_mut(epoch).expect("an epoch's lists")))
}

/// The epoch's nodes, in their map's order.
pub(crate) fn epoch_nodes(epoch: TechNodeId) -> Vec<TechNodeId> {
    ob::read_tech(|w| w.tech().epoch_nodes(epoch))
}

/// [`ee_gamecpp_tech_node_ids`] of every epoch.
pub fn node_ids(tree: P) -> Vec<i32> {
    ee_gamecpp_tech_node_ids(tree, true, 0)
}

/// EETechTreeEpoch::LoadMedia: the media of every unit class the epoch's buildings make (kept in its loaded list),
/// then the epoch's own.
pub fn ee_gamecpp_tech_epoch_load_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    epoch: TechNodeId,
    player: *mut c_void,
) {
    let player = player as P;
    for node in epoch_nodes(epoch) {
        if let Some(unit_class) = owner.inspect(|world| ee_sim::tech::tree_objects::needed_unit_media(world, node)) {
            crate::preload::set_unit_class_media(owner, player, unit_class as i64);
            with_lists(epoch, |l| l.loaded.push(unit_class));
        }
    }
    ee_sim::tech::nodes::TreeWalk::in_owner(owner, ob::live_tree(ob::tree_of(epoch))).node_media(epoch, player, true);
}
