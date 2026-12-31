//! Shared simulation records and reexports used by the game and simulation crates.

pub use crate::app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};
pub use crate::app::storm::EeAppStormFields;
pub use crate::astar::area::EeAStarAreaRecord;
pub use crate::astar::area_kinds::{
    EeAStarChokeRecord, EeAStarForestRecord, EeAStarHillRecord, EeAStarPathAreaRecord, EeAStarRectRecord,
};
pub use crate::astar::cm::EeAStarCmRecord;
pub use crate::astar::continent::EeAStarContinentRecord;
pub use crate::astar::sector_rec::{EeAStarSectorRecord, EeAStarSubSectorRecord};
pub use crate::cp::fields::EeCpFields;
pub use crate::cp::herd::EeHerdFields;
pub use crate::cp::objects::EeCpObjects;
pub use crate::cp::town::EeTownFields;
pub use crate::scenario::area_fields::EeScenarioAreaFields;
pub use crate::scenario::elements::{
    EESMArea, EESMCondition, EESMDialogMessage, EESMEffect, EESMMediaStrings, EESMObject, EESMTrigger,
    EeScenarioManagerData, EeScenarioMessages,
};
pub use crate::scenario::fields::{
    EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioMessageFields, EeScenarioObjectFields,
    EeScenarioTriggerFields,
};
pub use crate::scenario::manager::EeScenarioManagerFields;
pub use crate::tech::area_effect::{
    EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectList, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks,
    EeAreaEffectTemplateList,
};
pub use crate::tech::calamity_class::EeCalamityClassFields;
pub use crate::tech::calamity_record::{EeCalamityFields, EeCalamityLinks, EeCalamityTail, EeCalamityTile};
pub use crate::tech::contagion_functor::EeContagionFunctorFields;
pub use crate::tech::nodes::{EeTechNodeFields, EeTechTreeFields};

pub use crate::units::obj_fields::{EeUnitsComplexDopFields, EeUnitsGhostFields};
pub use crate::units::physics_save::EeUnitsPhysicsSaved;
pub use crate::units::player_civ::{EeCivUpgradeList, EeGameCivFields};
pub use crate::units::player_kind::EeUnitsPlayerKind;
pub use crate::units::player_objects::{EeRtsUnitBucket, EeUnitsPlayerNames, EeUnitsPlayerObjects};
pub use crate::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};
pub use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
pub use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
pub use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
pub use crate::world::unit_fields::{
    EeUnitsComplexUnitFields, EeUnitsIgnoredTarget, EeUnitsProductionEntry, EeUnitsRtsUnitFields, EeUnitsUnitFields,
};
// types the class headers name in members and declarations (EEPlayer.h: its lists, events, groups, statistics)
pub use crate::units::atc::EeUnitsAtc;
pub use crate::units::goals::EeUnitsGoalQueue;
pub use crate::units::group_obj::EeUnitsPlayerGroups;
pub use crate::units::kinds::ObjectKind;
pub use crate::units::patrol_group::EeUnitsPatrolGroup;
pub use crate::units::player::EeUnitsPlayerRefs;
pub use crate::units::player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEventList, EeUnitsPlayerEvents};
pub use crate::units::player_lists::{EeUnitsOffMapInfo, EeUnitsPlayerLists};
pub use crate::units::player_save::EeUnitsPlayerSaveIo;
pub use crate::units::player_stats::{EeUnitsPlayerStatistics, EeUnitsPlayerStats, EeUnitsStatPoint};
pub use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};

// The world, session and weather records retain offset checks here and in ee_game.
use crate::save_versions::SaveVersion;
use ee_base::math::types as m;

/// `RTSWorld`'s plain members, their C++ names and types (ee/EEWorld.h; was +0x74..+0xd8 of the original).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeRtsWorldFields {
    /// the players by index (`num_players` used)
    pub players: [Option<crate::ids::PlayerHandle>; 17],
    /// the installed map's handle (0: none)
    pub map: Option<crate::ids::MapHandle>,
    /// 1.0 (EEPWorldHelper's "TheGameSpeed")
    pub game_speed: f32,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub num_players: u32,
    /// 800 (EEPWorldHelper's "ThePopulationLimit")
    pub population_limit: i32,
    /// the limit split among the active players (`UpdatePlayerPopulationLimit`)
    pub player_population_limit: i32,
    /// the camera (`SetCameraTransformation`; the original's +0x1c)
    pub transformation: m::GeTransformation,
    /// the camera's line of sight (the original's +0x5c)
    pub line: m::Ge3DLine,
}

/// `EEWorld`'s plain members, their C++ names and types, in the class's order (ee/EEWorld.h; the original's
/// +0xb18..+0xba5 but the voting).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeWorldFields {
    /// Preserve record offsets. The shared World owns the placement lock.
    pub reserved_ghost_lock: usize,
    /// what ee/EEEffectManager.h calls gEffectManager
    pub effect_manager: Option<crate::ids::EffectManagerHandle>,
    /// Preserve record offsets. World owns the live influence table.
    pub reserved_influence_table: usize,
    /// "The Scenario Manager"
    pub scenario_manager: Option<crate::ids::ScenarioManagerId>,
    pub environment_manager: Option<crate::ids::EnvironmentHandle>,
    /// the saved calamities (its +0xc is the contagion manager)
    pub calamity_helper: Option<crate::ids::CalamityHelperHandle>,
    /// all 1
    pub ub30: [i32; 10],
    /// 2
    pub ub58: i32,
    /// Preserve the header offsets after moving both area sequences into World.
    pub reserved_area_ids: [u32; 2],
    pub saved_game_speed: f32,
    /// "TheTimeOfDay"
    pub time_of_day: f32,
    pub wind_yaw: f32,
    /// Preserve offsets after moving collision settings into the simulation.
    pub reserved_collision_flags: i32,
    pub ub80: i32,
    /// the local player's index
    pub current_player: i32,
    /// "TheNumberOfWondersToWin" (1)
    pub number_of_wonders_to_win: u32,
    /// 3
    pub max_players: i32,
    pub start_time: i32,
    pub lag_status: u16,
    /// "TheVictoryEnabled"
    pub victory_enabled: bool,
    pub game_screen_active: bool,
    pub loading_saved_game: bool,
    pub clearing: bool,
    /// "TheCheatCodesAllowed"
    pub cheats_enabled: bool,
    /// "TheUnitImprovementsAllowed" (true)
    pub unit_improvements_allowed: bool,
    pub show_collision_spheres: bool,
    /// true
    pub bb9d: bool,
    pub reserved_selection_flag: bool,
    /// "TheTeamsLocked"
    pub teams_locked: bool,
    /// the wheel/hot-key zoom skip the camera-mode reset
    pub in_cinematic: bool,
    pub user_paused: bool,
    /// "UsingCarbon"
    pub using_carbon: bool,
    /// the original's +0x928 (a vector or point: three fldz)
    pub u928: m::GeVector,
    pub u934: m::GeVector,
    pub u940: m::GeTransformation,
    /// the sky's directions (the time of day's transformation of the sun's and moon's)
    pub moon_direction: m::GeVector,
    pub sun_direction: m::GeVector,
    /// the wind (10 readers each of the original's +0x998/+0x99c/+0x9a0)
    pub wind_direction: m::GeVector,
}

/// `EEGameState`'s plain members, their C++ names and types, in the class's order (ee/EEGameState.h; the
/// original's +0x4c0..+0x503): the made game's objects and the numbers `Init`, `Create` and the loader set.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeGameStateFields {
    /// `Create`: new EEMap
    pub map: Option<crate::ids::MapHandle>,
    pub scenario_manager: Option<crate::ids::ScenarioManagerId>,
    pub environment_manager: Option<crate::ids::EnvironmentHandle>,
    pub effect_manager: Option<crate::ids::EffectManagerHandle>,
    pub calamity_helper: Option<crate::ids::CalamityHelperHandle>,
    /// `Init`: 1.0
    pub zoom: f32,
    /// `Init`: 0.35
    pub time_of_day: f32,
    /// `Init`: 1.0
    pub game_speed: f32,
    pub local_player: i32,
    pub random_seed: i32,
    // The original layout stores only the first word as signed.
    major_version: i32,
    minor_version: u32,
    /// `Init`: 3; `Create`: 0
    pub num_players_made: i32,
    pub town_id_counter: i32,
    pub herd_id_counter: i16,
    /// EEPWorldHelper::Restore copies its signed char byte for byte
    pub c4fa: i8,
    pub b4fb: bool,
    pub is_loaded_game: bool,
    pub in_scenario_editor: bool,
    /// `Init`: true
    pub teams_locked: bool,
    /// `Init`: true
    pub unit_improvements_allowed: bool,
    pub using_carbon: bool,
    pub b501: bool,
    pub reveal_map: bool,
    /// `Create`: the map's size * 0.5, z 0 (the loader's camera centre)
    pub map_center: m::Ge3DPoint,
}

/// `EEServer`'s plain members, in the class's order (ee/EEServer.h; the original's +0x22c..+0x34d without its
/// votes on edicts): the loads, the lag mask, the fast selection ids and the session flags (the server's second base, after
/// `NESynchronousServer`; gamecpp session_objs.rs `server_tail`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeServerFields {
    pub lag_mask: u16,
    /// the load responses so far (`EEMStartLoadingResponse`); the lobby's Start clears it
    pub num_load_responses: u8,
    /// 2 when all have loaded, 0 at the start; the lobby's Start sets it
    pub load_state: u8,
    /// `BootPlayer` counts the dropped loaders
    pub num_dropped_loaders: u8,
    /// Indexed by world player ID (Gaia and players 1..=16). The final
    /// entry occupies the original trailing byte at +0x348.
    pub fast_selection: [u8; crate::ids::PlayerId::MAX_SLOTS],
    /// the local player's
    pub fast_selection_id: u8,
    /// some selection messages execute twice when set
    pub is_executing_selection: bool,
    pub is_migrating: bool,
    pub has_left_game: bool,
}

/// `EEClient`'s plain members, in the class's order (ee/EEClient.h; the original's +0xe0..+0xfc; the client's
/// second base, after `NESynchronousClient`; gamecpp session_objs.rs `client_tail`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeClientFields {
    /// set once the local player has left
    pub has_left_game: bool,
    /// 0xff
    pub ui_slot_number: u8,
    /// Indexed by world player ID, including the entry at +0xf2 for player 16.
    pub fast_selection: [u8; crate::ids::PlayerId::MAX_SLOTS],
    /// the local player's
    pub fast_selection_id: u8,
    /// some selection messages execute twice when set
    pub is_executing_selection: bool,
    pub is_migrating: bool,
    /// true
    pub allow_server_migration: bool,
    pub ignore_connection_timeout: bool,
    pub is_server_lost: bool,
    pub has_loaded: bool,
    pub server_lost_after_loading: bool,
    pub was_booted: bool,
    /// how far the host has let this machine's physics go
    pub current_physics_tick: u32,
    /// Whether the host of a multiplayer game accepted this client. None: it has not answered yet.
    pub accepted: Option<bool>,
}

/// `EEEnvironmentManager`'s numeric prefix, in the class's order (ee/EEEnvironmentManager.h; the
/// original's +0x30..+0x59; the manager's second base, after `FSPersistent`; gamecpp weather.rs).
#[repr(C)]
#[derive(Debug, Default)]
pub struct EeEnvironmentFields {
    pub state: i32,
    pub wind: f32,
    pub wind_target: f32,
    pub wind_rate: f32,
    /// 0.25
    pub f40: f32,
    /// 0.75
    pub f44: f32,
    pub next_step: u32,
    /// 3
    pub max_storms: i32,
    pub l50: u32,
    /// 5000
    pub interval: i32,
    pub is_enabled: bool,
    /// the storm colours (`gStormColor` on a reset; Load and Save: the colour's own)
    pub c18: m::GeColor,
    pub c24: m::GeColor,
    /// Kept through loading, activation and teardown. Only the preceding
    /// weather values are serialized by the manager's field-wise codec.
    pub environment: std::sync::Arc<crate::world::environment::Environment>,
}

impl EeGameStateFields {
    pub fn save_version(&self) -> SaveVersion {
        SaveVersion::new(self.major_version as u32, self.minor_version)
    }

    pub fn set_save_version(&mut self, version: SaveVersion) {
        self.major_version = version.major as i32;
        self.minor_version = version.minor;
    }
}

impl Default for EeGameStateFields {
    /// All zero (no objects made).
    fn default() -> Self {
        Self {
            map: None,
            scenario_manager: None,
            environment_manager: None,
            effect_manager: None,
            calamity_helper: None,
            zoom: 0.0,
            time_of_day: 0.0,
            game_speed: 0.0,
            local_player: 0,
            random_seed: 0,
            major_version: 0,
            minor_version: 0,
            num_players_made: 0,
            town_id_counter: 0,
            herd_id_counter: 0,
            c4fa: 0,
            b4fb: false,
            is_loaded_game: false,
            in_scenario_editor: false,
            teams_locked: false,
            unit_improvements_allowed: false,
            using_carbon: false,
            b501: false,
            reveal_map: false,
            map_center: m::Ge3DPoint::default(),
        }
    }
}

impl Default for EeRtsWorldFields {
    /// All zero (no players, no map).
    fn default() -> Self {
        Self {
            players: [None; 17],
            map: None,
            game_speed: 0.0,
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            num_players: 0,
            population_limit: 0,
            player_population_limit: 0,
            transformation: m::GeTransformation::default(),
            line: m::Ge3DLine::default(),
        }
    }
}

impl Default for EeWorldFields {
    /// All zero (no managers, every flag false).
    fn default() -> Self {
        Self {
            reserved_ghost_lock: 0,
            effect_manager: None,
            reserved_influence_table: 0,
            scenario_manager: None,
            environment_manager: None,
            calamity_helper: None,
            ub30: [0; 10],
            ub58: 0,
            reserved_area_ids: [0; 2],
            saved_game_speed: 0.0,
            time_of_day: 0.0,
            wind_yaw: 0.0,
            reserved_collision_flags: 0,
            ub80: 0,
            current_player: 0,
            number_of_wonders_to_win: 0,
            max_players: 0,
            start_time: 0,
            lag_status: 0,
            victory_enabled: false,
            game_screen_active: false,
            loading_saved_game: false,
            clearing: false,
            cheats_enabled: false,
            unit_improvements_allowed: false,
            show_collision_spheres: false,
            bb9d: false,
            reserved_selection_flag: false,
            teams_locked: false,
            in_cinematic: false,
            user_paused: false,
            using_carbon: false,
            u928: m::GeVector::default(),
            u934: m::GeVector::default(),
            u940: m::GeTransformation::default(),
            moon_direction: m::GeVector::default(),
            sun_direction: m::GeVector::default(),
            wind_direction: m::GeVector::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_version_keeps_both_header_words() {
        let mut fields = EeGameStateFields::default();
        assert_eq!(fields.save_version(), SaveVersion::default());
        for version in [SaveVersion::CURRENT, SaveVersion::new(0x8000_0000, u32::MAX), SaveVersion::new(u32::MAX, 0)] {
            fields.set_save_version(version);
            assert_eq!(fields.save_version(), version);
        }
        assert_eq!(fields.major_version, -1);
        assert_eq!(fields.minor_version, 0);
    }

    #[test]
    fn the_records_are_plain_c_layouts() {
        // the links first, then the 32-bit members without a gap, in the original's order
        assert_eq!(std::mem::offset_of!(EeRtsWorldFields, map), 17 * std::mem::size_of::<u64>());
        let first = std::mem::offset_of!(EeWorldFields, ub30);
        assert!(std::mem::offset_of!(EeWorldFields, scenario_manager) < first);
        let l = std::mem::size_of::<i32>();
        assert_eq!(std::mem::offset_of!(EeWorldFields, saved_game_speed), first + 13 * l);
        assert_eq!(std::mem::offset_of!(EeWorldFields, ub58), first + 10 * l);
    }
}
