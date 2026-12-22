//! State owned by the HUD status box.

#![allow(non_snake_case)]

#[derive(Clone, Debug, Default)]
pub struct EeScreensStatusBoxCallObjects {
    pub mBox: crate::hud::main_form_fields::StatusFields,
    pub mUnit: Option<ee_sim::ids::UnitId>,
    pub mComplex: Option<ee_sim::ids::UnitId>,
}
