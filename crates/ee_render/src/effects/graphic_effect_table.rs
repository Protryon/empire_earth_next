//! Renderer view of the session's retained graphic effect records.
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::world::game_hooks::test_shared;
use ee_sim::world::graphic_effects::{GraphicEffectId, GraphicKind};

pub(crate) struct TestEffect(pub GraphicEffectId);
impl TestEffect {
    pub(crate) fn new(
        table: &std::sync::Arc<ee_sim::world::graphic_effects::GraphicEffects>,
        fields: EeDataGraphicEffectFields,
        object: Option<ee_sim::ids::GraphicObjectHandle>,
    ) -> Self {
        Self(table.fixture(fields, object))
    }
    /// The fixture's id.
    pub(crate) fn id(&self) -> Option<GraphicEffectId> {
        Some(self.0)
    }
}
#[path = "graphic_effect_table_tests.rs"]
mod tests;
