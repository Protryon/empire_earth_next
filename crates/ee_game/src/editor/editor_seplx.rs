//! The Players tab's civilization catalog and the technologies its lists are filled from.

// (the casts of the C `unsigned long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::editor::editor_players::civs::Catalog;
use crate::editor::editor_players::*;
use crate::hud::hud_direct::resource_string;
use ee_sim::ids::PlayerId;

/// The strings (ee/EEStringIDs.h; EESERBUnitTypes.cpp asserts them).
pub const EE_SCREENS_SEPX_IDS_NONE: i64 = 13001;
pub const EE_SCREENS_SEPX_IDS_UNKNOWN_CIVILIZATION: i64 = 30464;
pub const EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ALLIES: i32 = 8600;
pub const EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ENEMIES: i32 = 8601;
pub const EE_SCREENS_SEPX_IDS_SET: i64 = 30481;
pub const EE_SCREENS_SEPX_IDS_UNIT_FAMILY_FIRST: i64 = 31951;

/// Filename bytes can be non-UTF-8. Keep them separate from the localized display names.
pub(crate) trait CivHost {
    /// The players' own civilization files, without their extension, in the folder's order.
    fn custom_files(&mut self) -> Vec<Vec<u8>>;
    fn file(&self, player: PlayerId, sim_world: &ee_sim::World) -> Vec<u8>;
    fn set_file(&mut self, player: PlayerId, file: &[u8], sim_world: &mut ee_sim::World);
    /// Apply the player's civilization file to its technology tree.
    fn apply_file(&mut self, player: PlayerId, sim_world: &mut ee_sim::World);
}

/// `gResource->GetString(id, out)`: the string, or `out` left as it was when there is none.
fn get_string(id: i64, out: &mut Vec<u8>) {
    if let Some(s) = resource_string(id) {
        *out = s.to_vec();
    }
}

/// Resolve each civilization's label and stable file name once per tab load.
pub(crate) fn civ_catalog(x: &mut impl CivHost, premade: &[ee_sim::tech::civ::EeTechCivEntry]) -> Catalog {
    let mut text = Vec::new();
    get_string(EE_SCREENS_SEPX_IDS_NONE, &mut text);
    let mut entries = vec![(String::from_utf8_lossy(&text).into_owned(), Vec::new())];
    for civ in premade {
        get_string(i64::from(civ.mNameID), &mut text);
        let file = civ.mFileName.into_iter().take_while(|&c| c != 0).map(|c| c as u8).collect();
        entries.push((String::from_utf8_lossy(&text).into_owned(), file));
    }
    for name in x.custom_files() {
        entries.push((String::from_utf8_lossy(&name).into_owned(), name));
    }
    text.clear();
    get_string(EE_SCREENS_SEPX_IDS_UNKNOWN_CIVILIZATION, &mut text);
    Catalog { entries: entries.into(), unknown: String::from_utf8_lossy(&text).as_ref().into() }
}

/// Apply only explicit changes. An unresolved scenario file has no replacement.
pub(crate) fn civ_apply(
    x: &mut impl CivHost,
    player: PlayerId,
    selected: Option<&[u8]>,
    sim_world: &mut ee_sim::World,
) -> bool {
    let Some(file) = selected else {
        return false;
    };
    if file == x.file(player, sim_world) {
        return false;
    }
    x.set_file(player, file, sim_world);
    if !file.is_empty() {
        x.apply_file(player, sim_world);
    }
    true
}

/// The list a technology belongs to, by its unit class: whether that is a land building, and its AI kind.
pub(crate) fn tech_filter(class: Option<(bool, u32)>) -> TechFilter {
    /// `kAIKindHero`
    const AI_KIND_HERO: u32 = 0x1b;
    match class {
        None => TechFilter::Technologies,
        Some((true, _)) => TechFilter::Buildings,
        Some((false, AI_KIND_HERO)) => TechFilter::Heroes,
        Some(_) => TechFilter::Units,
    }
}

#[cfg(test)]
#[path = "editor_seplx_tests.rs"]
mod tests;

#[cfg(not(test))]
thread_local! {
    /// The database tree's technologies by [`TechFilter`].
    static TECHS: core::cell::RefCell<[Vec<i32>; 4]> =
        const { core::cell::RefCell::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]) };
}

/// Sort the database tree's technologies into the lists [`visible_techs`] reads.
#[cfg(not(test))]
pub(crate) fn collect_techs(sim_world: &mut ee_sim::World) {
    use crate::tech_tree::objects::{get, global_tree, nd};
    let tree = global_tree(sim_world);
    let mut lists: [Vec<i32>; 4] = Default::default();
    for id in crate::tech_tree::host::node_ids(tree, sim_world) {
        let class = nd(get(tree, id, sim_world).expect("the database tree's node"), sim_world).mUnitClass;
        let facts = usize::try_from(class).ok().and_then(|class| {
            crate::gamecpp::records::with_class_at_in(sim_world, class, |c| {
                (
                    crate::editor::editor_selt::is_land_building(c.category() as u32),
                    c.unit_class().fields.mAIKind as u32,
                )
            })
        });
        lists[tech_filter(facts) as usize].push(id);
    }
    TECHS.with(|t| *t.borrow_mut() = lists);
}

#[cfg(not(test))]
pub(crate) fn visible_techs(filter: TechFilter, player: PlayerId, sim_world: &ee_sim::World) -> [Vec<i32>; 2] {
    use crate::tech_tree::objects::{get, nd, nf, player_tree};
    let tree = player_tree(crate::gamecpp::records::player_in(sim_world, player.index()), sim_world);
    TECHS.with(|t| {
        let mut lists = [Vec::new(), Vec::new()];
        for &id in &t.borrow()[filter as usize] {
            if let Some(node) = get(tree, id, sim_world) {
                if nd(node, sim_world).mShowInEditor {
                    lists[usize::from(nf(node, sim_world).mScenEditorObsoleted)].push(id);
                }
            }
        }
        lists
    })
}
