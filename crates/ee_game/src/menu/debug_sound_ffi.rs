//! The selected unit's debug sound panel.
use crate::gamecpp::records;
use crate::iced_ui::debug_sound::Message;
use crate::menu::debug_sound::{self, Slider};
use crate::menu::debug_sound_calls::Host;
use crate::preload_media;
use crate::ui_host::game_cpp::Ffi;
use ee_sim::ids::{SoundObjectHandle, UnitHandle};
use ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks;

pub(crate) fn run(message: Message, sim_world: &mut ee_sim::World) {
    let Some(command) = message.command() else { return };
    execute(command, sim_world);
}

pub(crate) fn execute(command: debug_sound::Command, sim_world: &mut ee_sim::World) -> bool {
    debug_sound::execute(&mut Host(Ffi), command, sim_world)
}

pub(crate) fn first_selected_unit(sim_world: &ee_sim::World) -> Option<UnitHandle> {
    crate::gamecpp::utilities::first_selected_unit(records::user_interface().owner, sim_world)
}

pub(crate) fn has_complex(unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> bool {
    records::with_unit_in(unit, |u| u.unit.mComplexUnit.is_some(), sim_world)
}

/// The sound of the unit's class or of its class's model, if it has one.
pub(crate) fn sound_of(
    unit: Option<UnitHandle>,
    slider: Slider,
    sim_world: &ee_sim::World,
) -> Option<SoundObjectHandle> {
    let class = records::complex_unit(unit, sim_world);
    let of_class = |sound: fn(EeUnitsUnitClassLinks) -> Option<SoundObjectHandle>| {
        sound(records::try_with_unit_class_in(class, |class| class.links, sim_world).expect("live unit class"))
    };
    let of_model = |second, index| {
        let model = records::try_with_unit_class(class, |class| class.links.mModel, sim_world).flatten();
        preload_media::graphic_sound(model, second, index, sim_world)
    };
    match slider {
        Slider::AcknowledgeOne => of_class(|class| class.mAcknowledgeSounds[0]),
        Slider::AcknowledgeTwo => of_class(|class| class.mAcknowledgeSounds[1]),
        Slider::Creation => of_class(|class| class.mCreationSound),
        Slider::Death => of_class(|class| class.mDeathSound),
        Slider::SelectionOne => of_class(|class| class.mSelectionSounds[0]),
        Slider::SelectionTwo => of_class(|class| class.mSelectionSounds[1]),
        Slider::FirstModelStart => of_model(false, 0),
        Slider::SecondModelStart => of_model(true, 0),
        Slider::FirstModelEnd => of_model(false, 13),
        Slider::SecondModelEnd => of_model(true, 13),
    }
}

pub(crate) fn set_volume(sound: SoundObjectHandle, volume: f32) {
    preload_media::sound_set_volume(sound, volume);
}
