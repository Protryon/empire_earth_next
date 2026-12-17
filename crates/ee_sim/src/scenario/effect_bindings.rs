//! Game services used by scenario effects. The game supplies a concrete implementation at the
//! scenario entry point. No registration or shared transient state is needed.

use ee_base::math::types::Ge3DPoint;

/// Presentation and game services for effects. The caller supplies the game
/// type, leaving the scenario run and its mutable state in the simulation.
pub trait ScenarioServices {
    /// Mirror an already completed seat in the game's saved options.
    fn mark_options_out(slot: u32);
    /// Refresh the local UI after the cinematic has ended.
    fn local_player_out();
    /// Source clock frequency before the scenario changes the speed.
    fn tick_rate(clock: &crate::units::physics_save::SessionClock, previous_speed: f32) -> u32;
    fn redraw_minimap();
    fn project_weather(change: crate::world::environment::WeatherProjection);
    fn start_camera_path();
    fn move_camera(units: [usize; 2], points: [Ge3DPoint; 2], tracking: [bool; 2], duration: f32, zoom: f32);
    fn camera_offset() -> Ge3DPoint;
    fn unit_focus(unit: usize) -> Ge3DPoint;
    fn unit_turn(unit: usize) -> ee_base::math::types::GeTransformation;
    fn append_camera_key(key: crate::scenario::store::ScenarioCameraKey);
    fn has_main_form() -> bool;
    fn refresh_group();
    fn blink_civilization();
    fn blink_scenario();
    fn scenario_form() -> usize;
    fn fade_screen(visible: bool);
    fn register_sound(sample: u32, instance: u32);
}

pub trait EffectBindings {
    fn play_creation_sound(sound: u64);
    fn scenario_sound(index: u32) -> usize;
    fn play_scenario_sound(sound: usize);
    fn sound_path() -> Vec<u8>;
    fn load_sound(path: &[u8]) -> (u32, u32);
    fn chat_log(text: &[u8], color: u32);
    fn display(text: &[u8]);
    fn load_graphic(
        table: &std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
        index: u32,
    ) -> Option<(usize, std::sync::Arc<crate::world::graphic_effects::GraphicEffects>)>;
    fn unload_graphic(graphic: usize);
    fn weather(tiles: &[[i32; 2]], graphic: usize);
    fn placed(point: &Ge3DPoint, graphic: usize);
    fn between(units: [u64; 2], graphic: usize);
    fn on_unit(unit: u64, graphic: usize);
}

use crate::ids::ScenarioElementId;
pub(super) fn register_loaded_sound((sample, instance): (u32, u32), register: impl FnOnce(u32, u32)) {
    if instance != u32::MAX {
        register(sample, instance);
    }
}

pub(super) fn effect_technology(
    store: &crate::scenario::store::ScenarioStore,
    id: Option<ScenarioElementId>,
) -> Option<i32> {
    Some(store.element(id?)?.as_effect()?.mFields.mTechnology)
}

#[cfg(test)]
mod effect_tech_tests {
    #[test]
    fn sound_registration_checks_only_the_instance() {
        super::register_loaded_sound((5, u32::MAX), |_, _| panic!("missing instance"));
        let mut pair = None;
        super::register_loaded_sound((u32::MAX, 9), |s, i| pair = Some((s, i)));
        assert_eq!(pair, Some((u32::MAX, 9)));
    }
    use super::*;

    /// Only a live effect in the supplied scenario can supply a technology.
    #[test]
    fn the_running_effect_s_technology_is_read_by_its_id() {
        use crate::scenario::{lists::ScenarioElementKind, store};
        let mut store = store::ScenarioStore::default();
        let id = store.new_element(ScenarioElementKind::Effects);
        store.element_mut(id).unwrap().as_effect_mut().unwrap().mFields.mTechnology = 37;
        assert_eq!(effect_technology(&store, Some(id)), Some(37));
        store.remove_element(id);
        assert_eq!(effect_technology(&store, Some(id)), None);
        let other = store.new_element(ScenarioElementKind::Conditions);
        assert_eq!(effect_technology(&store, Some(other)), None);
        assert_eq!(effect_technology(&store, None), None);
    }
}
