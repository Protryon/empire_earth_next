//! The unit classes' plain members as records, in the original's order.
//!
//! These records are the only copy of a unit's state. Every reader, the views (view.rs) and the unit store
//! (ee_sim::units::store) included, goes to them.

use crate::ids::TechnologyId;
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

use crate::game_ids::ResourceType;
use crate::ids::{
    ActionHandle, BehaviorId, ClassId, GoalId, GroupId, HerdHandle, PatrolGroupId, PlayerId, SoundInstanceHandle,
    StatsHandle, TilePos, UnitId,
};

/// `RTSUnit`'s plain members (ee/RTSUnit.h; RTSUnit.cpp's `Reset` sets them).
/// Which way a plane, a spaceship or a sea animal turns while it moves, with its number in a save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TurnOrder {
    /// Circle to the left.
    #[default]
    Left = 0,
    /// Circle to the right.
    Right = 1,
    /// Toward the next point.
    Ahead = 5,
}

impl TurnOrder {
    pub const fn raw(self) -> u32 {
        self as u32
    }

    pub const fn from_raw(raw: u32) -> Option<Self> {
        Some(match raw {
            0 => Self::Left,
            1 => Self::Right,
            5 => Self::Ahead,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsRtsUnitFields {
    /// +0x08 the unit whose link in the world's tile chain this is, its own (`None`: not a valid target; the unit
    /// calamities' Virtual4C)
    pub tile_node: Option<UnitId>,
    /// +0x0c the owner's next unit (`EEPlayer::mFirstUnit`), +0x10 the previous one
    pub next: Option<UnitId>,
    pub previous: Option<UnitId>,
    /// +0x14 its tile (`None`: off the map / not selectable by the hot keys)
    pub tile: Option<TilePos>,
    /// +0x18 its owner
    pub player: Option<PlayerId>,
    /// the unit's tile, as (x, y) (`None`: off the map)
    pub tile_xy: Option<[i32; 2]>,
    /// the unit's id (0xffffffff: none; the owner in its top byte)
    pub unit_id: u32,
    /// saved
    pub is_queued_for_delete: bool,
    /// saved as false; Load clears it
    pub is_editor_selected: bool,
    /// true after the constructor
    pub is_node_freed: bool,
    /// named by the asserts "this->mIsValid == true"
    pub is_valid: bool,
    /// The object's class. Each constructor sets its own first, and each destructor on entry.
    pub object_kind: crate::units::kinds::ObjectKind,
    /// New (port): it has an entry in the unit store (ee_sim::units::store)
    pub in_unit_store: bool,
}

impl EeUnitsRtsUnitFields {
    /// Both numbers of "off the map" in the saves, the recordings and the scripts.
    pub const OFF_MAP: i32 = -10000;

    /// The tile two numbers name: saved ones, or a position's, rounded down. The first alone says whether there is
    /// one.
    pub fn tile_from_numbers(x: i32, y: i32) -> Option<[i32; 2]> {
        (x != Self::OFF_MAP).then_some([x, y])
    }

    /// The tile for what measures from it: a unit off the map is far from everything, on the tile (-10000, -10000).
    /// The saves, the recordings and the scripts write the same two numbers.
    pub fn tile_or_far(&self) -> [i32; 2] {
        self.tile_xy.unwrap_or([Self::OFF_MAP; 2])
    }
}

/// `EEUnit`'s plain members (ee/EEUnit.h), then its class, complex unit and stats handles (units round 10).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitFields {
    /// saved
    pub resource_type: ResourceType,
    /// > 0: alive (a load holds the saved fraction's float bits here until `FinishLoad`)
    pub hit_points: i32,
    /// what a resource has left (saved)
    pub resource_amount: i32,
    /// +0x2c
    pub unit_class: Option<ClassId>,
    /// +0x30: the complex unit this unit belongs to (`Some(self_id)` for a complex unit, `None` for a plain `EEUnit`)
    pub complex_unit: Option<UnitId>,
    /// +0x34 (provisional name)
    pub stats: Option<StatsHandle>,
}

/// How many numbers a scenario can keep in each unit.
pub const UNIT_VARIABLES: usize = 3;

/// `EEComplexUnit`'s plain members (ee/EEUnit.h), pointer members, collision tile, effect handles, points, orientations,
/// color, patrol group, and owned arrays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsComplexUnitFields {
    pub height: f32,
    pub initial_contact_heading: f32,
    pub opacity: f32,
    pub f21c: f32,
    pub f220: f32,
    pub launch_yaw: f32,
    pub open_fraction: f32,
    pub heal_search_timer: f32,
    pub push_velocity_x: f32,
    pub push_velocity_y: f32,
    pub velocity: f32,
    pub animation_fraction: f32,
    pub growth: f32,
    pub collision_radius: f32,
    pub collision_resolution_count: f32,
    pub f24c: f32,
    pub sight: f32,
    pub calamity_flags: u32,
    /// unsigned: AIStep compares it with the game time unsigned
    pub next_trigger_time: u32,
    pub current_research: Option<TechnologyId>,
    pub animation: u32,
    pub current_physics_action: u32,
    pub current_physics_order: TurnOrder,
    pub facing: u32,
    pub gate_direction: u32,
    pub num_builders: i32,
    pub crew_hit_points: i32,
    pub production_time: i32,
    pub trail_effect_timer: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub garrison_count: i32,
    pub garrison_population: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub flight_time: i32,
    pub regeneration_timer: i32,
    pub exiting_unit_id: i32,
    pub formation_slot: u32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub last_hit_points: i32,
    pub reload_timer: i32,
    pub cargo_room: i32,
    pub rotting_away_time: i32,
    pub target_search_timer: i32,
    pub num_area_effects: u32,
    pub wake_timer: i32,
    pub work_timer: i32,
    pub positive_morale: i32,
    pub negative_morale: i32,
    pub power_regen_timer: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub power: i32,
    pub num_path_requests: i32,
    pub is_collidable: i32,
    pub formation_rank: i32,
    pub water_state: i32,
    pub ammunition: u32,
    pub weapon_tag_point: u32,
    pub num_orbitals: u32,
    pub num_wheels: u32,
    pub num_turret_angles: i32,
    pub u2fc: u32,
    pub animation_time: u32,
    pub conversion_start_time: u32,
    pub times_updated: u32,
    pub next_frame: i32,
    pub graze_time: u32,
    pub grow_time: u32,
    pub num_attackers: u32,
    /// the cloak's timer (the cloaking calamity sets it)
    pub cloaked: u32,
    /// a game time (compared unsigned)
    pub push_immune_until: u32,
    pub camouflage_timer: u32,
    pub u32c: u32,
    pub ai_state: i32,
    pub l334: i32,
    pub l338: i32,
    pub collision_state: u16,
    pub experience: u16,
    pub is_deletable: bool,
    pub is_commandable: bool,
    pub is_clearance_granted: bool,
    pub is_animation_paused: bool,
    pub is_paid_for: bool,
    pub is_cloakable: bool,
    pub is_cloaked: bool,
    pub is_disabled: bool,
    pub is_locked: bool,
    pub is_tinted: bool,
    pub is_path_done: bool,
    pub has_arrived: bool,
    pub is_built: bool,
    pub is_detached_from_ai: bool,
    pub is_firing_high: bool,
    pub b34f: bool,
    pub is_regrowing: bool,
    pub is_foundation: bool,
    pub can_be_hidden: bool,
    pub is_citizen: bool,
    pub is_packed: bool,
    pub is_special_attack: bool,
    /// untouched by the constructor and Load/Save
    pub u356: u16,
    /// the calamity or spell that disabled it, `None` for an order of the scenario
    pub disabled_reason: Option<crate::ids::CalamityId>,
    pub planet_id: u16,
    pub u35e: u16,
    pub roll: f32,
    /// port: a human shift-queued a build or repair (EEMBuildUnit, EEMRepairUnit)
    pub has_shift_queued_build: bool,
    /// +0x1b8 owned copies of the model's orbitals (was `EEOrbital**`)
    pub orbitals: Vec<EeUnitsOrbital>,
    /// +0x1bc owned copies of the model's wheels (was `EEWheel**`)
    pub wheels: Vec<EeUnitsWheel>,
    /// +0x1c0 provisional name (drop object: the dropped class)
    pub launcher_class: Option<ClassId>,
    /// +0x1c8 provisional name (0x5e407 and the teleport calamity call into it; the unit store reads it)
    pub active_group: Option<GroupId>,
    /// +0x1cc: the unit carrying this one (None: selectable by the aircraft hot key; the fire and plague
    /// functors walk the chain to the outermost carrier)
    pub previous_part: Option<UnitId>,
    /// +0x1d0 the next unit of a linked group (EEDoppelgangerManager 0x20278c walks it)
    pub next_part: Option<UnitId>,
    /// +0x1d4
    pub home_base: Option<UnitId>,
    /// +0x1d8 provisional name (aircraft in an airport: its position is the holder's; the unit store reads it)
    pub container: Option<UnitId>,
    /// +0x1dc (released by Virtual04)
    pub last_attacker: Option<UnitId>,
    /// +0x1e0 provisional name (SetOwner; referenced)
    pub owner: Option<UnitId>,
    /// +0x1e4 (Virtual04: regeneration->ReleaseHeld(this))
    pub holder: Option<UnitId>,
    /// +0x1e8 the unit's current script action (ee/EEUnitAction.h; the unit store reads it)
    pub command: Option<ActionHandle>,
    /// +0x1ec: a goal (EECPASGUHero::CheckCondition tests its kind == 0xb; EECPASGUProphet::CanStillCast casts it
    /// to EEUnitGoal)
    pub active_goal: Option<GoalId>,
    /// +0x1f0: the unit's goal (EEMAddPatrolPoint casts it to EEUGPatrol; kind 0xb: not to be cloaked); the unit
    /// store reads it
    pub goal_state: Option<GoalId>,
    /// +0x1f4
    pub last_resource: Option<UnitId>,
    /// +0x1f8 (SetGatheredResource: referenced, its +0x2b tested)
    pub gathered_resource: Option<UnitId>,
    /// +0x1fc (a unit: the mining building tests its +0x2b/+0x40; provisional name)
    pub mine: Option<UnitId>,
    /// +0x200 the unit's herd (EEHerd AddUnit 0xa1b45 sets it, RemoveUnit 0xa3749 clears it; the unit store reads
    /// it)
    pub herd: Option<HerdHandle>,
    /// +0x204 (ResizeTurretAngles: owned Vec<f32> of turret angles)
    pub turret_angles: Vec<f32>,
    /// +0x208 the unit's behaviour index into `EEUnitBehavior::sTable`
    pub behavior: Option<BehaviorId>,
    /// +0x20c
    pub blocking_unit: Option<UnitId>,
    /// +0x25c
    pub sound: Option<SoundInstanceHandle>,
    /// the tile of the last collision (-10000: none; units round 12, with the handles below)
    pub collision_tile: EeUnitsTilePoint,
    /// saved; -1: none (`ReleaseConversionEffect`)
    pub conversion_effect: EeUnitsEffectHandle,
    /// saved; -1: none (`ReleaseHealEffect`)
    pub heal_effect: EeUnitsEffectHandle,
    /// the fire functor's effect on the unit (saved; 0: none)
    pub fire_effect: EeUnitsEffectHandle,
    // ---- units round 17: the math members
    /// +0x0dc (Set2DPosition; the teleport floors it; saved; -10000: none)
    pub u0dc: U2DPointFloat,
    /// +0x10c provisional name (SetPosition; saved)
    pub projectile_start: Ge3DPoint,
    /// +0x118 (three fldz; not saved)
    pub initial_contact_location: Ge3DPoint,
    /// +0x124 (saved)
    pub last_map_position: Ge3DPoint,
    /// +0x17c (saved)
    pub angular_velocity: GeOrientation,
    /// +0x188 (saved)
    pub orientation: GeOrientation,
    /// +0x1ac (1, 1, 1; saved)
    pub color: GeColor,
    /// +0x1c4 (referenced; ee/EEPPatrolGroup.h names the type `EEPPatrolGroup`)
    pub patrol_group: Option<PatrolGroupId>,
    // ---- units round 18 / Phase 3 Step E3: owned Vec containers (were std::vector / std::deque)
    /// +0x06c the cargo
    pub cargo: Vec<Option<UnitId>>,
    /// +0x048 the production queue
    pub build_queue: Vec<EeUnitsProductionEntry>,
    /// +0x0b4
    pub held_units: Vec<Option<UnitId>>,
    /// +0x0cc the script's unit variables (3 when made)
    /// [`UNIT_VARIABLES`] of them
    pub unit_variables: Vec<i32>,
    /// +0x194 the tiles the path is bounded to
    pub bounded_path_tiles: Vec<EeUnitsTilePoint>,
    /// +0x058 the citizen's build targets (was a `std::deque<EEUnit*>`: pushed at either end, popped at the front)
    pub citizen_build_queue: Vec<Option<UnitId>>,
    /// +0x0a0 the attackers the unit ignores (`IgnoreTarget`; was a `std::deque`: the newest first)
    pub ignored_targets: Vec<EeUnitsIgnoredTarget>,
    // ---- player/tech round 8: the area-effect lists (were `EEUnitAreaEffectList` members at +0x0e4, +0x0f8)
    /// the unit's own area effects (ee_game area_effect_store.rs owns the array; freed by `~EEComplexUnit`)
    pub area_effects: crate::tech::area_effect::EeAreaEffectList,
    /// the effects acting on the unit (likewise)
    pub affecting_area_effects: crate::tech::area_effect::EeAreaEffectList,
}

impl EeUnitsComplexUnitFields {
    /// Disabled by a priest's or a hacker's spell: such a unit is left alone.
    pub fn is_in_a_spell(&self) -> bool {
        use ee_data::known::calamity::{LOGIC_BOMB, MIND_CONTROL};
        self.is_disabled && matches!(self.disabled_reason, Some(MIND_CONTROL | LOGIC_BOMB))
    }
}

/// An owned copy of a model's orbital (`EEOrbital`: model handle, speed, angle).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsOrbital {
    pub model: Option<crate::geom::catalog::ModelId>,
    pub speed: f32,
    pub angle: f32,
}

/// An owned copy of a model's wheel (`EEWheel`: model handle, radius, angle).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsWheel {
    pub model: Option<crate::geom::catalog::ModelId>,
    pub radius: f32,
    pub angle: f32,
}

/// Resolve the behavior against the data installed in the unit's world.
pub fn behavior_fields(
    world: &crate::World,
    id: Option<BehaviorId>,
) -> Option<ee_data::tables::EeDataUnitBehaviorFields> {
    world.data.behavior(id?.index())
}

/// The source table's identity for capture and legacy handle comparisons.
pub fn behavior_handle(world: &crate::World, id: Option<BehaviorId>) -> u64 {
    id.map_or(0, |id| world.data.behavior_handle(id.index()) as u64)
}

/// Match by source identity, including two missing rows comparing equal.
pub fn behavior_matches(world: &crate::World, id: Option<BehaviorId>, index: usize) -> bool {
    behavior_handle(world, id) == world.data.behavior_handle(index) as u64
}

/// Only a populated slot representable in the saved unit record has an id.
pub fn behavior_id_from_index(world: &crate::World, index: usize) -> Option<BehaviorId> {
    BehaviorId::from_index(index).filter(|_| world.data.behavior_handle(index) != 0)
}

/// A tile as two C++ `long`s (`EEComplexUnit::mCollisionTile`; the layout of a `U2DPoint<long>`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsTilePoint {
    pub x: i32,
    pub y: i32,
}

/// An effect's handle (`EEEffectHandle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsEffectHandle {
    pub value: u32,
}

/// `EEComplexUnit::mBuildQueue`'s element (`EEProductionEntry`): a queued research or production order, its technology
/// and its player flag (0x1f5f97 pushes the pair). The layout's build entry stride and offsets are derived from it
/// (layout.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsProductionEntry {
    pub technology: TechnologyId,
    pub flag: i32,
}

/// `EEComplexUnit::mIgnoredTargets`' element (`EEComplexUnitAttacker`): an attacker the unit ignores until a game time.
/// All zero when made (`push_front(EEComplexUnitAttacker())`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsIgnoredTarget {
    /// the attacked unit's tile
    pub tile_x: i32,
    pub tile_y: i32,
    /// the attacker's tile
    pub from_x: i32,
    pub from_y: i32,
    pub unit_id: u32,
    /// the game time the entry runs out (the tick's time plus 30000)
    pub time: u32,
}

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<crate::world::unit::Unit>();
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behavior_ids_resolve_only_in_the_supplied_world_and_preserve_source_handles() {
        use ee_data::tables::{EeDataUnitBehaviorFields, SimulationData};

        let make = |handle, can_flee| {
            let mut data = SimulationData::default();
            data.behaviors.resize(4, None);
            data.behaviors[1] = Some((handle, EeDataUnitBehaviorFields { can_flee, ..Default::default() }));
            let mut world = crate::World::new();
            world.install_data(data.into());
            world
        };
        let first = make(0x1000, true);
        let other = make(0x2000, false);
        let id = behavior_id_from_index(&first, 1);
        assert_eq!(id, Some(BehaviorId::new(1)));
        assert!(behavior_fields(&first, id).unwrap().can_flee);
        assert!(!behavior_fields(&other, id).unwrap().can_flee);
        assert_eq!(behavior_handle(&first, id), 0x1000);
        assert_eq!(behavior_handle(&other, id), 0x2000);
        assert_eq!(other.data.behavior_index(0x1000), None);
        assert_eq!(first.data.behavior_index(0x1000), Some(1));
        assert_eq!(behavior_id_from_index(&first, 2), None);
        assert_eq!(behavior_id_from_index(&first, 4), None);
        assert!(behavior_matches(&first, None, 2));
        // The capture scan kept the last match, even for an empty table row.
        assert_eq!(first.data.behavior_index(0), Some(3));
    }

    #[test]
    fn the_pointer_members_default_to_null() {
        let (r, u, c) =
            (EeUnitsRtsUnitFields::default(), EeUnitsUnitFields::default(), EeUnitsComplexUnitFields::default());
        assert!(
            r.tile_node.is_none()
                && r.tile.is_none()
                && r.player.is_none()
                && u.unit_class.is_none()
                && u.stats.is_none()
                && c.launcher_class.is_none()
                && c.owner.is_none()
                && c.command.is_none()
                && c.herd.is_none()
                && c.sound.is_none()
        );
    }
}
