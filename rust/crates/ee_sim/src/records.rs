//! The records C++ classes derive from or embed (the data records pass, docs/progress/headers.md "How to add a
//! record"). Their C declarations, and those of the types they name, go to `include/rust/sim/records.h`
//! (xtask split.rs), a header that declares no function, so a class header that includes only it is not rebuilt
//! by a change to a function. A record is listed here by a `pub use` of its definition, or defined here.

pub use crate::app::storm::EeAppStormFields;
pub use crate::app::voting::EeAppVoting;
pub use crate::astar::area::EeAStarAreaRecord;
pub use crate::astar::area_kinds::{
    EeAStarChokeRecord, EeAStarForestRecord, EeAStarHillRecord, EeAStarPathAreaRecord, EeAStarRectRecord,
};
pub use crate::astar::cm::EeAStarCmRecord;
pub use crate::astar::continent::EeAStarContinentRecord;
pub use crate::astar::sector_rec::{EeAStarSectorRecord, EeAStarSubSectorRecord};
pub use crate::cp::fields::EeCpFields;
pub use crate::cp::herd::EeHerdFields;
pub use crate::cp::town::EeTownFields;
pub use crate::scenario::area_fields::EeScenarioAreaFields;
pub use crate::scenario::fields::{
    EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioMessageFields, EeScenarioObjectFields,
    EeScenarioTriggerFields,
};
pub use crate::scenario::manager::EeScenarioManagerFields;
pub use crate::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};
pub use crate::tech::calamity_class::EeCalamityClassFields;
pub use crate::tech::calamity_record::EeCalamityFields;
pub use crate::tech::contagion_functor::EeContagionFunctorFields;
pub use crate::tech::nodes::{EeTechNodeFields, EeTechTreeFields};
pub use crate::units::goal_obj::EeUnitsGoalBase;
pub use crate::units::group_obj::EeUnitsGroup;
pub use crate::units::obj_fields::{EeUnitsComplexDopFields, EeUnitsGhostFields};
pub use crate::units::physics_save::EeUnitsPhysicsSaved;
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
pub use crate::units::patrol_group::EeUnitsPatrolGroup;
pub use crate::units::player::EeUnitsPlayerRefs;
pub use crate::units::player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEvents};
pub use crate::units::player_lists::{EeUnitsOffMapInfo, EeUnitsPlayerLists};
pub use crate::units::player_save::EeUnitsPlayerSaveIo;
pub use crate::units::unit_save::EeUnitsUnitSaveIo;
pub use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};
pub use crate::units::player_stats::{EeUnitsPlayerStats, EeUnitsStatPoint};
// the unit kind bits and the class bodies' rows (ee/EEUnitKind.h's templates and their callers read them)
pub use crate::units::cls_dispatch::{
    EE_UNITS_BODY_ACTION_CHANGED, EE_UNITS_BODY_ADD_TO_REGION, EE_UNITS_BODY_ADD_TO_TILE, EE_UNITS_BODY_ADJUST_PATH,
    EE_UNITS_BODY_BADLY_HURT, EE_UNITS_BODY_CALL_PARATROOP_PLANE, EE_UNITS_BODY_CAN_ATTACK_MOVE,
    EE_UNITS_BODY_CARGO_ADDED, EE_UNITS_BODY_CARGO_REMOVED, EE_UNITS_BODY_CARGO_UNLOADED,
    EE_UNITS_BODY_CHECK_GROUND_IMPACT, EE_UNITS_BODY_CHECK_WATER_IMPACT, EE_UNITS_BODY_COUNT,
    EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_CREATE_UNIT_AT, EE_UNITS_BODY_FLIES_OVER, EE_UNITS_BODY_GATE_REPLACED,
    EE_UNITS_BODY_GET_SOUND_PARAMETERS, EE_UNITS_BODY_GET_UNLOAD_FAILED_TEXT_ID, EE_UNITS_BODY_GROUND_LOCATION,
    EE_UNITS_BODY_HAS_SUNK, EE_UNITS_BODY_IS_BUILDING, EE_UNITS_BODY_IS_LAND_BUILDING, EE_UNITS_BODY_IS_PART_LEFT_OUT,
    EE_UNITS_BODY_IS_PICKABLE, EE_UNITS_BODY_IS_SELECTABLE, EE_UNITS_BODY_LAUNCH_PROJECTILE, EE_UNITS_BODY_LOAD_MEDIA,
    EE_UNITS_BODY_LOCATION_TO_TILE, EE_UNITS_BODY_REMOVE_FROM_REGION, EE_UNITS_BODY_REMOVE_FROM_TILE,
    EE_UNITS_BODY_SIMPLE_UNIT_CREATED, EE_UNITS_BODY_UNIT_CREATED, EE_UNITS_BODY_UNLOAD_AT, EE_UNITS_BODY_UNLOAD_MEDIA,
    EE_UNITS_BODY_UPDATE, EE_UNITS_BODY_UPDATE_EFFECTS, EE_UNITS_BODY_VIRTUAL70,
};
pub use crate::units::kinds::{
    EE_CLASS_KIND_AIRPLANE, EE_CLASS_KIND_AIR_ANIMAL, EE_CLASS_KIND_AMBIENT, EE_CLASS_KIND_BASIC_CITIZEN,
    EE_CLASS_KIND_BASIC_PRIEST, EE_CLASS_KIND_BOMB, EE_CLASS_KIND_BUILDING, EE_CLASS_KIND_BUILDING_PRIEST,
    EE_CLASS_KIND_FORTRESS, EE_CLASS_KIND_GATE, EE_CLASS_KIND_HELICOPTER, EE_CLASS_KIND_HELICOPTER_PRIEST,
    EE_CLASS_KIND_HELICOPTER_TRANSPORT, EE_CLASS_KIND_LAND, EE_CLASS_KIND_LANDABLE, EE_CLASS_KIND_LAND_CITIZEN,
    EE_CLASS_KIND_LAND_MILITARY_HERO, EE_CLASS_KIND_LAND_PRIEST, EE_CLASS_KIND_LAND_TRANSPORT,
    EE_CLASS_KIND_MINING_BUILDING, EE_CLASS_KIND_MISSILE, EE_CLASS_KIND_NAVAL, EE_CLASS_KIND_NAVAL_BUILDING,
    EE_CLASS_KIND_NAVAL_CITIZEN, EE_CLASS_KIND_NAVAL_PRIEST, EE_CLASS_KIND_NAVAL_TRANSPORT,
    EE_CLASS_KIND_PLANET_SPACESHIP, EE_CLASS_KIND_PROJECTILE, EE_CLASS_KIND_RESOURCE, EE_CLASS_KIND_SEA_ANIMAL,
    EE_CLASS_KIND_SPACESHIP, EE_CLASS_KIND_SPACE_BUILDING, EE_CLASS_KIND_SPACE_TRANSPORT,
    EE_CLASS_KIND_SUBMERGED_NAVAL, EE_CLASS_KIND_TORPEDO, EE_CLASS_KIND_TRANSPORT, EE_GOAL_KIND_ATTACK_GROUND,
    EE_GOAL_KIND_ATTACK_UNIT, EE_GOAL_KIND_BUILD_REPAIR, EE_GOAL_KIND_CAST_CALAMITY, EE_GOAL_KIND_EXPLORE,
    EE_GOAL_KIND_GATHER, EE_GOAL_KIND_HEAL_UNIT, EE_GOAL_KIND_LOAD_CONTAINER, EE_GOAL_KIND_LOAD_GARRISON,
    EE_GOAL_KIND_LOAD_TRANSPORT, EE_GOAL_KIND_LOCATION, EE_GOAL_KIND_PATROL, EE_GOAL_KIND_UNLOAD_TRANSPORT,
    EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_KIND_COMPLEX_UNIT, EE_OBJECT_KIND_UNIT, EE_OBJECT_RTS_UNIT, EE_OBJECT_UNIT,
};
