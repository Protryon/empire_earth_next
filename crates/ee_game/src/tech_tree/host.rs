//! Technology database loading, presentation and media requests from the simulation.

use ee_sim::ids::TechNodeId;
use ee_sim::tech::pricing::PreparedCost;

use super::load;
use super::objects as ob;
use crate::gamecpp::P;
use ee_sim::tech::node_media::cost_string;

/// `kErrorOK`.
const TK_OK: i64 = 0;

pub(crate) fn show_epoch_name() {
    // gUserInterface->PostShowEpochName()
    crate::ui_runtime::ui_objects::UiSignal::ShowEpochName.post();
    refresh_group();
}

/// `if (gUIManager->GetMainGameForm()) ...->mRefreshGroup = true`.
fn refresh_group() {
    crate::gamecpp::records::with_main_form(|m| {
        m.mRefreshGroup = true;
    });
}

pub(crate) fn tree(cell: &crate::sim_world::WorldCell, tree: P) -> ee_sim::tech::nodes::TreeWalk<'_> {
    ee_sim::tech::nodes::BoundTree::live(&cell.shared(), ob::live_tree(tree)).walk_in(cell)
}

/// EETechTree::Load (the tech tree file): every epoch block (the original: exactly 15), the epoch count, and the
/// epoch range reset to all epochs.
pub(crate) fn load_database(
    cell: &crate::sim_world::WorldCell,
    file: ee_base::fs::FileHandle,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let tree = {
        let w = &mut *sim_world;
        w.tech_mut().global_tree()
    };
    let mut result = TK_OK;
    let _ = crate::gamecpp::db_text::file_open_read(file);
    let length = file.length().unwrap_or(0);
    let mut count = 0;
    ({
        let w = &mut *sim_world;
        w.tech_mut().begin_database()
    });
    while result == TK_OK && file.position().is_ok_and(|position| (position as u32) < length) {
        result = load::load_epoch(cell, tree, count, crate::gamecpp::persistent::Pf(file), sim_world);
        count += 1;
    }
    ({
        let w = &mut *sim_world;
        w.tech_mut().finish_database(tree, count as i32);
        w.tech_mut().set_eras(crate::gamecpp::db_text::eras());
        w.tech_mut().set_rows(crate::gamecpp::db_text::saved_rows())
    });
    if crate::mods::table("epochs").is_some() {
        let titles = sim_world.tech().epoch_titles();
        let name = |epoch| {
            let title = u16::try_from(titles.title_id(epoch)).ok();
            title.and_then(ee_base::util::strings::resource_string).unwrap_or_default().to_string()
        };
        crate::lobby::strings::set_epochs((0..titles.count).map(name).collect());
    }
    let _ = crate::gamecpp::db_text::file_close(file);
    result as i32
}

/// EETechTree::GetNodeIDs (`all`) and GetEpochNodeIDs: the node ids of every epoch, or of one (out of range: none).
pub fn ee_gamecpp_tech_node_ids(tree: P, all: bool, epoch: i32, sim_world: &ee_sim::World) -> Vec<i32> {
    let tree = ob::live_tree(tree);
    sim_world.tech().node_keys(tree, (!all).then_some(epoch)).collect()
}

/// EETechTreeNode::GetCostString: the "Food: n Gold: n ..." text of the node's (virtual) GetCost for a unit class
/// into `out` (wood shown as carbon on the carbon maps; ee_sim tech node_media.rs; 511 bytes at most).
pub(crate) fn write_tech_cost(
    node: TechNodeId,
    unit_class: i32,
    scale: f32,
    out: &mut ee_base::ustring::ByteText,
    sim_world: &ee_sim::World,
) {
    let (carbon, price) = {
        let carbon = ee_sim::world::WorldView::from_world(sim_world).is_some_and(|v| v.using_carbon());
        (carbon, PreparedCost::in_world(sim_world, node, unit_class))
    };
    let mut cost = |r: i32, s: f32| price.resource(sim_world, r, s);
    let mut text = cost_string(&mut cost, scale, carbon).into_bytes();
    text.truncate(511);
    text.push(0);
    out.assign_bytes(&text);
}

/// [`ee_gamecpp_tech_node_ids`] of every epoch.
pub fn node_ids(tree: P, sim_world: &ee_sim::World) -> Vec<i32> {
    ee_gamecpp_tech_node_ids(tree, true, 0, sim_world)
}

/// EETechTreeEpoch::LoadMedia: the media of every unit class the epoch's buildings make (kept in its loaded list),
/// then the epoch's own.
pub(super) fn ee_gamecpp_tech_epoch_load_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    epoch: TechNodeId,
    player: P,
    nodes: Vec<TechNodeId>,
    sim_world: &mut ee_sim::World,
) {
    for node in nodes {
        if let Some(unit_class) = ee_sim::tech::tree_objects::needed_unit_media(sim_world, node) {
            crate::preload::set_unit_class_media(owner, player, unit_class as i64, sim_world);
            owner.update_in(sim_world, |world| {
                world.tech_mut().lists_mut(epoch).expect("an epoch's lists").loaded.push(unit_class)
            });
        }
    }
    let media = {
        let world = &*sim_world;
        world.tech().fields(epoch).mTree.expect("a live tech tree");
        ee_sim::tech::node_media::NodeMedia::read(world.tech(), epoch)
    };
    media.apply(owner, ee_sim::ids::PlayerHandle::from_raw(player), true, sim_world);
}
