//! The game UI's numbers for the db control types equal the control table's (once `static_assert`s of EEUIManager.cpp).

use crate::ui_runtime::ui_manager_calls::*;

/// Once EEUIManager.cpp's "ui_manager_calls.rs' ids".
#[test]
fn ui_manager_ids() {
    use ee_base::plat_ui::control::DbControlType;
    for (rust, cpp) in [
        (EE_SCREENS_UMC_STATUS_BUTTON, DbControlType::StatusButton as i64),
        (EE_SCREENS_UMC_MINI_MAP, DbControlType::MiniMap as i64),
        (EE_SCREENS_UMC_ERROR_LOG, DbControlType::ErrorLog as i64),
        (EE_SCREENS_UMC_ATTRIBUTE, DbControlType::Attribute as i64),
        (EE_SCREENS_UMC_MAIN_GAME_STATUS_BAR, DbControlType::MainGameStatusBar as i64),
        (EE_SCREENS_UMC_SELECT_UNITS, DbControlType::SelectUnits as i64),
        (EE_SCREENS_UMC_COMMAND_UNITS, DbControlType::CommandUnits as i64),
        (EE_SCREENS_UMC_PORTRAIT, DbControlType::Portrait as i64),
        (EE_SCREENS_UMC_CHAT_LINE, DbControlType::ChatLine as i64),
        (EE_SCREENS_UMC_WON_STAT_BOX, DbControlType::WonNetStatBox as i64),
        (EE_SCREENS_UMC_UNIT_ICON_BAR, DbControlType::UnitIconBar as i64),
        (EE_SCREENS_UMC_SAVED_GROUP, DbControlType::SavedGroup as i64),
        (EE_SCREENS_UMC_PGS_LINE_GRAPH, DbControlType::PGSLineGraph as i64),
        (EE_SCREENS_UMC_PING, DbControlType::Ping as i64),
        (EE_SCREENS_UMC_WON_ROOMS_BOX, DbControlType::WonNetRoomsBox as i64),
        (EE_SCREENS_UMC_WON_GAMES_BOX, DbControlType::WonNetGamesBox as i64),
    ] {
        assert_eq!(rust as i64, cpp);
    }
}
