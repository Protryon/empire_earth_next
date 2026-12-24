//! The records that several modules share: each listed here by a `pub use` of its definition, or defined here.

pub use crate::app::ambient::{EeAppAmbientCounts, EeAppAmbientFields, EeAppAmbientSoundFields};
pub use crate::app::camera::EeAppCameraFields;
pub use crate::app::settings::EeAppSettingsFields;
pub use crate::commands::game_actions::EeScreensGaFields;
pub use crate::gamecpp::db_media::{
    EeGameButton, EeGameCliff, EeGameCliffMembers, EeGameTerrain, EeGameTerrainColor, EeGameTerrainMembers,
};
pub use crate::gamecpp::persist_parts::EeGameSaveHeaderFields;
pub use crate::hud::hud_direct::EeScreensFormCallObjects;
pub use crate::hud::hud_fields::EeScreensStatusBoxCallObjects;
pub use crate::hud::main_form_fields::{
    EeScreensMainFormFields, EeScreensMainFormObjects, EeScreensMainGroupFields, EeScreensStatusBoxFields,
};
pub use crate::physics::{EePhysicsMembers, EePhysicsObject};
pub use crate::rts::mouse::EeRtsMouseFields;
pub use crate::rts::physics::EeRtsPhysicsFields;
pub use crate::ui_runtime::ui_objects::{EeScreensUiManagerFields, EeScreensUserInterfaceFields};
