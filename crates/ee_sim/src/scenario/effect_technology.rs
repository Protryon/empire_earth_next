use crate::ids::ScenarioElementId;
use crate::ids::TechnologyId;
pub(super) fn effect_technology(
    store: &crate::scenario::store::ScenarioStore,
    id: Option<ScenarioElementId>,
) -> Option<TechnologyId> {
    Some(TechnologyId::new(store.element(id?)?.as_effect()?.fields.technology))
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
        store.element_mut(id).unwrap().as_effect_mut().unwrap().fields.technology = 37;
        assert_eq!(effect_technology(&store, Some(id)), Some(TechnologyId::new(37)));
        store.remove_element(id);
        assert_eq!(effect_technology(&store, Some(id)), None);
        let other = store.new_element(ScenarioElementKind::Conditions);
        assert_eq!(effect_technology(&store, Some(other)), None);
        assert_eq!(effect_technology(&store, None), None);
    }
}
