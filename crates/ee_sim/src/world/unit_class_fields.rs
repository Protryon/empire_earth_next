//! `EEUnitClass`'s plain members as a record, as the units' records of unit_fields.rs, in the original's order;
//! `air_traffic_type` and `commands` (+0x28, +0x3c in the original, between the names and the research list) come
//! first, then the block from `cruise_altitude` (+0x11c) to `is_paratrooper_bomber` (+0x326). The unused members
//! `mIsMediaLoaded`, `mB329` and `mS32A` are gone. The constructor's copies from the database row are
//! ee_sim::units::unit_class_fields' `fill`.

use crate::game_ids::{ArmorKind, ResourceType};
use crate::ids::TechnologyId;
use crate::ids::{AreaEffectId, FamilyId};
use crate::unit_ids::{AiKind, EEUnitCategory, UnitKinds, WonderPower};
use ee_data::unit_roles::{Role, Roles};

use crate::ids::{
    AiScriptHandle, BehaviorId, ButtonHandle, ClassId, GraphicObjectHandle, SoundObjectHandle, UpgradeDataHandle,
};
use crate::world::graphic_effects::GraphicEffectId;

/// `EEUnitClass`'s plain members (ee/EEUnit.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitClassFields {
    pub air_traffic_type: i32,
    /// the command buttons (30: formation)
    pub commands: [u32; 9],
    pub cruise_altitude: f32,
    pub min_range: f32,
    pub range: f32,
    pub area_effect: f32,
    pub area_effect_scale: f32,
    pub scale: f32,
    pub max_velocity: f32,
    pub f138: f32,
    pub acceleration: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
    pub cost_scale: f32,
    pub turret_max_angular_velocity: f32,
    pub build_time_scale: f32,
    pub garrison_bonus: f32,
    pub max_roll: f32,
    pub facing_offset: f32,
    pub firing_arc: f32,
    pub line_of_sight: f32,
    pub selection_size: f32,
    pub shadow_scale: f32,
    pub l170: f32,
    pub outer_collision_sphere: f32,
    pub inner_collision_sphere: f32,
    pub launch_pitch: f32,
    pub l180: i32,
    pub conversion_resistance: f32,
    pub conversion_rate: f32,
    pub slope_speed_penalty: f32,
    pub bob_height: f32,
    pub bob_pitch: f32,
    pub friendly_damage_factor: f32,
    pub f19c: f32,
    pub heal_threshold: f32,
    pub heal_range: f32,
    pub heal_delay: f32,
    pub load_range: f32,
    pub unload_range: f32,
    pub is_complex: i32,
    pub category: EEUnitCategory,
    pub unit_type: ClassId,
    pub combat_reaction: i32,
    pub weapon: i32,
    pub family: FamilyId,
    pub ammo_type: i32,
    pub ai_kind: AiKind,
    pub counter_kind1: AiKind,
    pub counter_kind2: AiKind,
    pub counter_kind3: AiKind,
    pub kind_flags: UnitKinds,
    pub technology: Option<TechnologyId>,
    pub garrison_technology: TechnologyId,
    pub water_kind: i32,
    /// the base armour per weapon kind
    pub armor: [i32; 6],
    pub l208: i32,
    pub epoch: i32,
    pub reload_time: i32,
    pub attack: i32,
    pub work_rate: i32,
    pub gather_times: [i32; 7],
    pub flight_time: i32,
    pub leadership: i32,
    pub max_object_carry: i32,
    pub influence: i32,
    pub rotting_time: i32,
    pub transport_capacity: i32,
    pub garrison_capacity: i32,
    pub repair_rate: i32,
    pub weight: i32,
    pub hit_points: i32,
    pub name_string_id: i32,
    pub target_search_interval: i32,
    pub resource_type: ResourceType,
    pub resource_amount: i32,
    pub carry_amount: i32,
    pub healing_points: i32,
    pub regeneration: i32,
    pub power_regeneration: i32,
    pub power: i32,
    pub l284: i32,
    pub missile_delay_time: i32,
    pub tile_size: i32,
    pub cloak_radius: i32,
    pub l294: i32,
    pub overlap_unit_set: i32,
    pub ammunition: i32,
    pub num_units: i32,
    pub last_unit_gone_time: i32,
    pub mini_map_color: i32,
    pub initial_garrison_count: i32,
    pub wonder_power: Option<WonderPower>,
    pub wonder_unit_set: i32,
    pub min_conversion_time: i32,
    /// the area-effect template ids
    pub area_effect_templates: [AreaEffectId; 4],
    /// the row of the animals' table, or [`NO_ANIMAL`]
    pub animal_id: i32,
    /// the movement domains (land 2, air 1, sea 4, space 8)
    pub domains: crate::unit_ids::Domains,
    pub b2d1: bool,
    /// per terrain type, whether the class may stand on it
    pub terrain_types: [bool; 17],
    pub is_affected_by_gravity: bool,
    pub uses_ammunition: bool,
    pub shoots_high: bool,
    pub upgrades_area_effect: bool,
    pub upgrades_repair: bool,
    pub upgrades_shock_armor: bool,
    pub upgrades_pierce_armor: bool,
    pub upgrades_arrow_armor: bool,
    pub upgrades_laser_armor: bool,
    pub upgrades_gun_armor: bool,
    pub upgrades_missile_armor: bool,
    pub upgrades_range: bool,
    pub pitches_with_terrain: bool,
    pub rolls_with_terrain: bool,
    pub fires_broadside: bool,
    pub can_attack_ground: bool,
    pub can_fire_over_walls: bool,
    pub is_scenario_selectable: bool,
    pub is_enabled: bool,
    pub faces_camera: bool,
    pub is_decoration: bool,
    pub fires_while_moving: bool,
    pub can_fly: bool,
    pub b2fa: bool,
    pub builds_on_elevation: bool,
    pub blocks_tile: bool,
    pub can_enter_air_transports: bool,
    pub can_enter_land_transports: bool,
    pub can_enter_sea_transports: bool,
    pub can_enter_space_transports: bool,
    pub can_enter_fortresses: bool,
    pub can_garrison: bool,
    pub is_collidable: bool,
    pub can_set_rally_point: bool,
    pub b305: bool,
    pub is_gaia_placeable: bool,
    pub converts_buildings: bool,
    pub converts_priests: bool,
    pub is_player_placeable: bool,
    pub is_vital: bool,
    pub is_cloakable: bool,
    pub is_expansion_unit: bool,
    pub can_enter_airports: bool,
    pub can_enter_carriers: bool,
    pub is_wall: bool,
    /// the contagion functors copy it to the unit's
    pub is_deletable: bool,
    pub is_inactive: bool,
    pub is_attack_unit: bool,
    pub is_defense_unit: bool,
    pub can_cross_forest: bool,
    pub is_obstacle: bool,
    pub is_tree: bool,
    pub is_melee: bool,
    pub can_disband: bool,
    pub is_human: bool,
    pub is_horse: bool,
    pub is_tower: bool,
    pub has_calamity_powers: bool,
    pub is_projectile: bool,
    pub can_change_behavior: bool,
    pub is_cyber: bool,
    pub can_patrol: bool,
    /// set by `CreateUnitClasses` (unit set 0x81)
    pub is_medic: bool,
    pub skips_line_of_fire_check: bool,
    /// set by `CreateUnitClasses` (unit sets 0x8a, 0x97, 0x96)
    pub is_flare: bool,
    pub is_booby_trap: bool,
    pub is_paratrooper_bomber: bool,
    pub has_special_attack: bool,
    /// port (not in the original): the class's `IsLandBuilding()`, set by `CreateUnitClasses` once the class's
    /// vtable is final; the unit store reads it (store.rs)
    pub is_land_building_class: bool,
    /// The roles that a mod gave the unit type; `None`: the game's own.
    pub set_roles: Option<Roles>,
}

/// The `animal_id` of a class that is no animal.
pub const NO_ANIMAL: i32 = 1000;

impl EeUnitsUnitClassFields {
    /// Whether the class allows improvement of this armor.
    pub fn upgrades_armor(&self, kind: ArmorKind) -> bool {
        match kind {
            ArmorKind::Shock => self.upgrades_shock_armor,
            ArmorKind::Arrow => self.upgrades_arrow_armor,
            ArmorKind::Pierce => self.upgrades_pierce_armor,
            ArmorKind::Gun => self.upgrades_gun_armor,
            ArmorKind::Laser => self.upgrades_laser_armor,
            ArmorKind::Missile => self.upgrades_missile_armor,
        }
    }

    pub fn is_animal(&self) -> bool {
        self.animal_id != NO_ANIMAL
    }
    pub fn has_role(&self, role: Role) -> bool {
        role.is_of(self.set_roles, self.unit_type, Some(self.category))
    }
}

/// `EEUnitClass`'s handle and ID members, in the original's member order (+0x060 `ai_script` .. +0x118 `behavior`). A
/// record of its own: `fill` writes the plain record whole after the constructor has set these. The 29 effects are
/// contiguous from `attached_effect` (`GetEffects`' array).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsUnitClassLinks {
    /// the class's AI script (EEUnitAction::GetScript of its name: a Rust script's handle)
    pub ai_script: Option<AiScriptHandle>,
    pub attached_effect: Option<GraphicEffectId>,
    pub death_effect: Option<GraphicEffectId>,
    pub damage_effect: Option<GraphicEffectId>,
    pub heal_effect: Option<GraphicEffectId>,
    pub fire_trail_effect: Option<GraphicEffectId>,
    pub trail_effect: Option<GraphicEffectId>,
    pub muzzle_flash_effect: Option<GraphicEffectId>,
    pub ripple_effect: Option<GraphicEffectId>,
    pub splash_effect: Option<GraphicEffectId>,
    pub impact_sparks_effect: Option<GraphicEffectId>,
    pub impact_blood_effect: Option<GraphicEffectId>,
    pub effect090: Option<GraphicEffectId>,
    pub creation_effect: Option<GraphicEffectId>,
    pub effect098: Option<GraphicEffectId>,
    pub effect09c: Option<GraphicEffectId>,
    pub effect0a0: Option<GraphicEffectId>,
    pub effect0a4: Option<GraphicEffectId>,
    pub effect0a8: Option<GraphicEffectId>,
    pub special_attack_effect: Option<GraphicEffectId>,
    pub effect0b0: Option<GraphicEffectId>,
    pub shot_effect: Option<GraphicEffectId>,
    pub leprosy_effect: Option<GraphicEffectId>,
    pub plague_effect: Option<GraphicEffectId>,
    pub pulse_cannon_effect: Option<GraphicEffectId>,
    pub morale_effect: Option<GraphicEffectId>,
    pub battle_cry_effect: Option<GraphicEffectId>,
    pub shell_hole_effect: Option<GraphicEffectId>,
    pub effect0d0: Option<GraphicEffectId>,
    pub blood_stain_effect: Option<GraphicEffectId>,
    /// the class media (LoadClassMedia, UnloadClassMedia)
    pub model: Option<GraphicObjectHandle>,
    pub button: Option<ButtonHandle>,
    pub creation_sound: Option<SoundObjectHandle>,
    pub acknowledge_sounds: [Option<SoundObjectHandle>; 2],
    pub selection_sounds: [Option<SoundObjectHandle>; 2],
    pub death_sound: Option<SoundObjectHandle>,
    /// the related classes (referenced; the destructor dereferences them)
    pub projectile_class: Option<ClassId>,
    pub scaffolding_class: Option<ClassId>,
    /// `VirtualC4` creates a unit of it where the unit dies
    pub death_class: Option<ClassId>,
    pub death_spawn_class: Option<ClassId>,
    pub remains_class: Option<ClassId>,
    /// the class it packs/unpacks into (EEMPackUnpack)
    pub packed_class: Option<ClassId>,
    /// the class's physics model
    pub physics_model: Option<crate::units::pm::Kind>,
    /// the record's upgrade table (`EEUCUpgradeTable::sTable`'s entry: its Rust record)
    pub improvements: Option<UpgradeDataHandle>,
    /// the units' default behaviour (EEUnitBehavior::sTable[record->mBehavior])
    pub behavior: Option<BehaviorId>,
}

/// The class's 29 effects and 6 related classes in the constructor's order (the record's: EEUnitClass.cpp's member
/// pointer tables until units round 11).
pub const EE_UNIT_CLASS_EFFECTS: usize = 29;

impl EeUnitsUnitClassLinks {
    /// Effect `i` of the constructor's order: death, damage, heal, fire trail, trail, muzzle flash, ripple, splash,
    /// impact sparks, impact blood, attached, then the members from `effect090` on in their own order.
    pub fn effect_slot(&mut self, i: usize) -> &mut Option<GraphicEffectId> {
        let member = match i {
            0..=9 => i + 1,
            10 => 0,
            _ => i,
        };
        match member {
            0 => &mut self.attached_effect,
            1 => &mut self.death_effect,
            2 => &mut self.damage_effect,
            3 => &mut self.heal_effect,
            4 => &mut self.fire_trail_effect,
            5 => &mut self.trail_effect,
            6 => &mut self.muzzle_flash_effect,
            7 => &mut self.ripple_effect,
            8 => &mut self.splash_effect,
            9 => &mut self.impact_sparks_effect,
            10 => &mut self.impact_blood_effect,
            11 => &mut self.effect090,
            12 => &mut self.creation_effect,
            13 => &mut self.effect098,
            14 => &mut self.effect09c,
            15 => &mut self.effect0a0,
            16 => &mut self.effect0a4,
            17 => &mut self.effect0a8,
            18 => &mut self.special_attack_effect,
            19 => &mut self.effect0b0,
            20 => &mut self.shot_effect,
            21 => &mut self.leprosy_effect,
            22 => &mut self.plague_effect,
            23 => &mut self.pulse_cannon_effect,
            24 => &mut self.morale_effect,
            25 => &mut self.battle_cry_effect,
            26 => &mut self.shell_hole_effect,
            27 => &mut self.effect0d0,
            28 => &mut self.blood_stain_effect,
            _ => panic!("a class has 29 effects"),
        }
    }

    /// Effect handle at raw member index `i` from `attached_effect` (`GetEffects()[i]`, `i < 29`).
    pub fn effect_member(&self, i: usize) -> Option<GraphicEffectId> {
        match i {
            0 => self.attached_effect,
            1 => self.death_effect,
            2 => self.damage_effect,
            3 => self.heal_effect,
            4 => self.fire_trail_effect,
            5 => self.trail_effect,
            6 => self.muzzle_flash_effect,
            7 => self.ripple_effect,
            8 => self.splash_effect,
            9 => self.impact_sparks_effect,
            10 => self.impact_blood_effect,
            11 => self.effect090,
            12 => self.creation_effect,
            13 => self.effect098,
            14 => self.effect09c,
            15 => self.effect0a0,
            16 => self.effect0a4,
            17 => self.effect0a8,
            18 => self.special_attack_effect,
            19 => self.effect0b0,
            20 => self.shot_effect,
            21 => self.leprosy_effect,
            22 => self.plague_effect,
            23 => self.pulse_cannon_effect,
            24 => self.morale_effect,
            25 => self.battle_cry_effect,
            26 => self.shell_hole_effect,
            27 => self.effect0d0,
            28 => self.blood_stain_effect,
            _ => None,
        }
    }

    /// Related class `k`: projectile, scaffolding, death, death spawn, packed, remains.
    pub fn related_class(&self, k: usize) -> Option<ClassId> {
        match k {
            0 => self.projectile_class,
            1 => self.scaffolding_class,
            2 => self.death_class,
            3 => self.death_spawn_class,
            4 => self.packed_class,
            5 => self.remains_class,
            _ => panic!("a class has 6 related classes"),
        }
    }

    /// Related class `k`: projectile, scaffolding, death, death spawn, packed, remains.
    pub fn related_slot(&mut self, k: usize) -> &mut Option<ClassId> {
        match k {
            0 => &mut self.projectile_class,
            1 => &mut self.scaffolding_class,
            2 => &mut self.death_class,
            3 => &mut self.death_spawn_class,
            4 => &mut self.packed_class,
            5 => &mut self.remains_class,
            _ => panic!("a class has 6 related classes"),
        }
    }
}

/// The record's effect id `i` (the constructor's order).
pub fn record_effect(r: &ee_data::tables::DbUnitClass, i: usize) -> i32 {
    [
        r.death_effect,
        r.damage_effect,
        r.heal_effect,
        r.unused_fire_trail_effect,
        r.trail_effect,
        r.muzzle_flash_effect,
        r.ripple_effect,
        r.splash_effect,
        r.impact_sparks_effect,
        r.impact_blood_effect,
        r.attached_effect,
        r.unused_effect1,
        r.creation_effect,
        r.unused_effect2,
        r.unused_effect3,
        r.unused_effect4,
        r.unused_effect5,
        r.unused_effect6,
        r.special_attack_effect,
        r.unused_effect7,
        r.shot_effect,
        r.leprosy_effect,
        r.plague_effect,
        r.pulse_cannon_effect,
        r.morale_effect,
        r.battle_cry_effect,
        r.shell_hole_effect,
        r.unused_effect8,
        r.blood_stain_effect,
    ][i]
}

/// The record's related unit type `k` ([`EeUnitsUnitClassLinks::related_slot`]'s order).
pub fn record_related(r: &ee_data::tables::DbUnitClass, k: usize) -> i32 {
    [r.projectile_type, r.scaffolding_type, r.death_type, r.death_spawn_type, r.packed_type, r.remains_type][k]
}

#[cfg(test)]
mod links_tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_effects_are_one_array_and_the_media_follow() {
        let p = size_of::<Option<GraphicEffectId>>();
        assert_eq!(p, 8);
        assert_eq!(
            offset_of!(EeUnitsUnitClassLinks, blood_stain_effect) - offset_of!(EeUnitsUnitClassLinks, attached_effect),
            28 * p
        );
        assert_eq!(offset_of!(EeUnitsUnitClassLinks, model), 30 * p);
        assert!(EeUnitsUnitClassLinks::default().behavior.is_none());
        assert!(EeUnitsUnitClassLinks::default().projectile_class.is_none());
    }

    #[test]
    fn the_slots_follow_the_constructors_order() {
        let mut l = EeUnitsUnitClassLinks::default();
        for i in 0..29 {
            *l.effect_slot(i) = GraphicEffectId::from_handle(100 + i as u64);
        }
        let effects = [
            (0, l.death_effect),
            (9, l.impact_blood_effect),
            (10, l.attached_effect),
            (11, l.effect090),
            (12, l.creation_effect),
            (18, l.special_attack_effect),
            (24, l.morale_effect),
            (28, l.blood_stain_effect),
        ];
        for (i, effect) in effects {
            assert_eq!(effect, GraphicEffectId::from_handle(100 + i as u64), "effect {i}");
        }
        *l.related_slot(4) = Some(ClassId::new(4));
        *l.related_slot(5) = Some(ClassId::new(5));
        assert_eq!((l.packed_class, l.remains_class), (Some(ClassId::new(4)), Some(ClassId::new(5))));
    }

    #[test]
    fn the_records_ids_follow_the_constructors_order() {
        let mut r = ee_data::tables::DbUnitClass { heal_effect: 3, unused_fire_trail_effect: 4, ..Default::default() };
        r.attached_effect = 11;
        r.pulse_cannon_effect = 24;
        r.morale_effect = 25;
        r.packed_type = 50;
        r.remains_type = 60;
        assert_eq!([2, 3, 10, 23, 24].map(|i| record_effect(&r, i)), [3, 4, 11, 24, 25]);
        assert_eq!([record_related(&r, 4), record_related(&r, 5)], [50, 60]);
    }
}
