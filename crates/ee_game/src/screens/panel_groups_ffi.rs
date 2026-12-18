//! Publish the selected panel's group labels to the main game HUD.

use crate::screens::game_calls::string;
use crate::screens::panel_groups::*;

struct Host<'a, 's>(&'a crate::screens::hud_direct::FormCallHead<'s>);

impl GroupHost for Host<'_, '_> {
    fn value(&mut self, which: u32, sim_world: &ee_sim::World) -> i32 {
        match which {
            EE_SCREENS_GROUP_VALUE_CONVERSIONS => crate::screens::ui15a_direct::group_conversions(sim_world),
            EE_SCREENS_GROUP_VALUE_CONVERSIONS_MAX => crate::screens::uit_lobby::group_conversions_max(),
            EE_SCREENS_GROUP_VALUE_WONDERS_TO_WIN => crate::screens::uit_direct::group_wonders_to_win(sim_world),
            EE_SCREENS_GROUP_VALUE_EPOCH_TITLE => (|world: &ee_sim::World| {
                let player = ee_sim::world::WorldView::from_world(world)?.current_player_in(world)?;
                let tree = world.tech().tree_fields(player.player().objects.mTechnologies?);
                Some(world.tech().epoch_title_id(shown_epoch(tree.mStartEpoch, tree.mEndEpoch)))
            })(sim_world)
            .expect("a live tech tree"),
            EE_SCREENS_GROUP_VALUE_HAS_PLAYER => (crate::screens::es_direct::current_player(sim_world) != 0) as i32,
            _ => 0,
        }
    }
    fn print(&mut self, t: &GroupText) {
        let first = string(t.strings[0] as u32);
        let second = if t.strings[1] != -1 { string(t.strings[1] as u32) } else { Vec::new() };
        let text = group_line(t, &first, &second);
        if !t.if_changed || crate::iced_ui::hud_model::label_changed(t.control, &text) {
            crate::iced_ui::hud_model::record_label(t.control, &text);
        }
    }
}

/// Refresh the selected group in the main game HUD.
pub fn ee_screens_group_call(
    rec: &crate::screens::hud_direct::FormCallHead,
    kind: u32,
    call: u32,
    sim_world: &ee_sim::World,
) {
    group_call(kind, call, &mut Host(rec), sim_world);
}
