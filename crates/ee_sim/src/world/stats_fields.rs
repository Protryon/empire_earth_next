//! `EEUnitClassUpgrade`'s plain members, a player's upgrade of a unit class (`stats` of every unit of that class and
//! player), as a Rust record the C++ class derives from (R5b.4, the twenty-eighth round: `class EEUnitClassUpgrade :
//! public EeUnitsUnitClassUpgradeFields`, ee/EEUnit.h). The fields keep their C++ names and types and their order
//! (+0x84 `area_effect_scale` .. +0x168 `is_initialized` in the original); the two volatile busy flags stay C++
//! members (a Rust field cannot be volatile). `Init` and the readers are ee_sim::units::stats'.

use crate::ids::{ButtonHandle, ClassId, GraphicObjectHandle, SoundObjectHandle};

/// `EEUnitClassUpgrade`'s plain members (ee/EEUnit.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitClassUpgradeFields {
    pub area_effect_scale: f32,
    pub conversion_resistance: f32,
    pub conversion_rate: f32,
    pub cost_scale: f32,
    pub build_time_scale: f32,
    pub scale: f32,
    pub range: f32,
    pub area_effect: f32,
    pub line_of_sight: f32,
    pub acceleration: f32,
    pub max_velocity: f32,
    pub angular_acceleration: f32,
    pub max_angular_velocity: f32,
    pub turret_max_angular_velocity: f32,
    /// `EEComplexUnit::SetVelocity` keeps `f21c` at least this (`Init`: the smaller of acceleration and top speed)
    pub bc: f32,
    /// the projectile's launch speed (`SetRange`)
    pub launch_speed: f32,
    pub inverse_acceleration: f32,
    pub inverse_angular_acceleration: f32,
    pub inverse_max_angular_velocity: f32,
    pub inverse_max_velocity: f32,
    pub inverse_turret_max_angular_velocity: f32,
    pub attack: f32,
    pub leadership: f32,
    /// per weapon kind
    pub armor: [f32; 6],
    pub camera_focus: f32,
    pub area_effect_templates: [i32; 4],
    pub wonder_unit_set: i32,
    pub gather_times: [i32; 7],
    pub power_regeneration: i32,
    pub flight_time: i32,
    pub work_rate: i32,
    pub reload_time: i32,
    pub max_object_carry: i32,
    pub repair_rate: i32,
    pub max_hit_points: i32,
    pub power: i32,
    pub carry_amount: i32,
    pub healing_points: i32,
    pub regeneration: i32,
    /// the terrains the unit crosses, a bit per terrain type (0x4000: forest)
    pub terrain_mask: u32,
    pub can_fire_over_walls: bool,
    pub builds_on_elevation: bool,
    pub converts_buildings: bool,
    pub converts_priests: bool,
    pub is_initialized: bool,
}

/// `EEUnitClassUpgrade`'s handle and ID members (units round 11; were C++ members of ee/EEUnit.h), its first base
/// before [`EeUnitsUnitClassUpgradeFields`]: the class it upgrades, then the eight media members `Media()` walks as
/// one array from `button` (button, model, creation and death sounds, two acknowledge and two selection sounds).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsUnitClassUpgradeLinks {
    /// the constructor's argument (`Init` reads the class)
    pub unit_class: Option<ClassId>,
    /// the unit's portrait button
    pub button: Option<ButtonHandle>,
    /// `EEUnit::GetModel`'s
    pub model: Option<GraphicObjectHandle>,
    pub creation_sound: Option<SoundObjectHandle>,
    /// `EEUnitClass::UnitDied` plays it where the unit dies
    pub death_sound: Option<SoundObjectHandle>,
    pub acknowledge_sounds: [Option<SoundObjectHandle>; 2],
    pub selection_sounds: [Option<SoundObjectHandle>; 2],
}

use crate::units::upgrade_media::{MediaLink, SoundSlot};

impl EeUnitsUnitClassUpgradeLinks {
    pub fn sound(&self, slot: SoundSlot) -> Option<SoundObjectHandle> {
        match slot {
            SoundSlot::Creation => self.creation_sound,
            SoundSlot::Death => self.death_sound,
            SoundSlot::AcknowledgeFirst => self.acknowledge_sounds[0],
            SoundSlot::AcknowledgeSecond => self.acknowledge_sounds[1],
            SoundSlot::SelectionFirst => self.selection_sounds[0],
            SoundSlot::SelectionSecond => self.selection_sounds[1],
        }
    }
    pub fn set_media(&mut self, link: MediaLink) {
        match link {
            MediaLink::Button(button) => self.button = Some(button),
            MediaLink::Model(model) => self.model = Some(model),
            MediaLink::Sound(slot, sound) => {
                *match slot {
                    SoundSlot::Creation => &mut self.creation_sound,
                    SoundSlot::Death => &mut self.death_sound,
                    SoundSlot::AcknowledgeFirst => &mut self.acknowledge_sounds[0],
                    SoundSlot::AcknowledgeSecond => &mut self.acknowledge_sounds[1],
                    SoundSlot::SelectionFirst => &mut self.selection_sounds[0],
                    SoundSlot::SelectionSecond => &mut self.selection_sounds[1],
                } = Some(sound);
            }
        }
    }
}

#[cfg(test)]
mod links_tests {
    use super::*;

    #[test]
    fn setting_one_media_member_preserves_all_others() {
        let mut links = EeUnitsUnitClassUpgradeLinks::default();
        let slots = [
            SoundSlot::Creation,
            SoundSlot::Death,
            SoundSlot::AcknowledgeFirst,
            SoundSlot::AcknowledgeSecond,
            SoundSlot::SelectionFirst,
            SoundSlot::SelectionSecond,
        ];
        links.set_media(MediaLink::Button(ButtonHandle::fixture(1)));
        links.set_media(MediaLink::Model(GraphicObjectHandle::fixture(2)));
        for (i, slot) in slots.into_iter().enumerate() {
            links.set_media(MediaLink::Sound(slot, SoundObjectHandle::fixture(i + 3)));
        }
        let sounds = |tags: [usize; 2]| tags.map(SoundObjectHandle::from_raw);
        assert_eq!(
            (links.button, links.model),
            (Some(ButtonHandle::fixture(1)), Some(GraphicObjectHandle::fixture(2)))
        );
        assert_eq!(slots.map(|slot| links.sound(slot)), [3, 4, 5, 6, 7, 8].map(SoundObjectHandle::from_raw));
        assert_eq!([links.creation_sound, links.death_sound], sounds([3, 4]));
        assert_eq!(links.acknowledge_sounds, sounds([5, 6]));
        assert_eq!(links.selection_sounds, sounds([7, 8]));
    }

    #[test]
    fn the_eight_media_members_are_one_array() {
        let p = std::mem::size_of::<Option<SoundObjectHandle>>();
        assert_eq!(std::mem::offset_of!(EeUnitsUnitClassUpgradeLinks, selection_sounds) + 2 * p, 9 * p);
        assert_eq!(std::mem::offset_of!(EeUnitsUnitClassUpgradeLinks, button), p);
        assert!(EeUnitsUnitClassUpgradeLinks::default().model.is_none());
        assert!(EeUnitsUnitClassUpgradeLinks::default().unit_class.is_none());
    }
}
