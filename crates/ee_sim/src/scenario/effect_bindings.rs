//! Game services used by scenario effects. The game supplies a concrete implementation at the
//! scenario entry point. No registration or shared transient state is needed.

use ee_base::math::types::Ge3DPoint;

/// Presentation and game services for effects. The caller supplies the game
/// type, leaving the scenario run and its mutable state in the simulation.
pub trait ScenarioServices {
    fn redraw_minimap();
    fn project_weather(change: crate::world::environment::WeatherProjection);
}

pub trait EffectBindings {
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
pub(super) fn effect_technology(
    store: &crate::scenario::store::ScenarioStore,
    id: Option<ScenarioElementId>,
) -> Option<i32> {
    Some(store.element(id?)?.as_effect()?.mFields.mTechnology)
}

#[cfg(test)]
mod effect_tech_tests {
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
