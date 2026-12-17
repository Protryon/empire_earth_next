//! The staging screen's live model (`won_staging.rs`): the lobby service's staging room (the Internet page's or the
//! LAN page's), its texts through `ee_won_lobby::lobbystrings`, the map types from the game's random map generators
//! (as the old GUI's map type combo, `EELobbyFillMapTypeCombo`) and the game's player colours.

use ee_won_lobby::lobbystrings;

use super::super::won_staging as ws;

/// The number of player colours the staging room offers.
const PLAYER_COLORS: usize = 16;

fn texts() -> ws::Texts {
    ws::Texts::read(|r, n| lobbystrings::strings().get(r, n).map(str::to_owned))
}

fn map_types() -> Vec<String> {
    let catalog = crate::screens::ui_objects::map_generators();
    (0..catalog.count()).map(|i| catalog.display_name(i).unwrap_or_default()).collect()
}

/// The game's player colours as red, green and blue (each channel `trunc(v * 255)`, clamped).
fn colors() -> Vec<[u8; 3]> {
    (0..PLAYER_COLORS)
        .map(|index| {
            let mut color = [0.0f32; 3];
            ee_data::tables::ee_data_player_color(index, 0, &mut color);
            color.map(|v| ((v * 255.0) as i32).clamp(0, 255) as u8)
        })
        .collect()
}

pub(in super::super) fn read_won_staging_snapshot() -> ws::Snapshot {
    if super::protocol_live::active() {
        if let Some(snap) = super::protocol_live::with(|l| l.staging_snapshot(texts(), map_types(), colors())) {
            return snap;
        }
    }
    if super::lan_protocol_live::in_staging() {
        if let Some(snap) = super::lan_protocol_live::staging_snapshot(texts(), map_types(), colors()) {
            return snap;
        }
    }
    ws::Snapshot { texts: texts(), ..Default::default() }
}

pub(in super::super) fn dispatch_won_staging_action(action: ws::Action) {
    if super::protocol_live::active() {
        return super::protocol_live::with(|l| l.staging_action(action));
    }
    if super::lan_protocol_live::in_staging() {
        super::lan_protocol_live::staging_action(action);
    }
}
