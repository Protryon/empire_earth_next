//! State owned by the HUD status box.

#[derive(Clone, Debug, Default)]
pub struct EeScreensStatusBoxCallObjects {
    pub status_box: crate::hud::main_form_fields::StatusFields,
    pub unit: Option<ee_sim::ids::UnitId>,
    pub complex: Option<ee_sim::ids::UnitId>,
}
