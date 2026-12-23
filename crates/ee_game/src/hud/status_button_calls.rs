//! The command buttons' reads and calls that take more than one step.

use ee_sim::ids::ClassId;
use ee_sim::unit_ids::EEUnitCategory;
use ee_sim::World;

use crate::hud::hud_direct::FormCallHead;
use crate::ui_host::game_cpp::Cpp;

pub(crate) fn class_present(form: &FormCallHead, class: ClassId, world: &World) -> bool {
    form.class_at(class, |_| (), world).is_some()
}

pub(crate) fn class_is_gate(form: &FormCallHead, class: ClassId, world: &World) -> bool {
    form.class_at(class, |class| class.fields.mCategory == EEUnitCategory::kUnitCategoryGate as u32, world)
        .unwrap_or(false)
}

pub(crate) fn class_name_id(form: &FormCallHead, class: ClassId, world: &World) -> i64 {
    form.class_at(class, |class| i64::from(class.fields.mNameStringID), world).unwrap_or(0)
}

/// A land building, and not a naval one.
pub(crate) fn class_is_land_building(c: &mut impl Cpp, form: &FormCallHead, class: ClassId, world: &World) -> bool {
    c.sbt_class(form, class, world).is_some_and(|class| c.sbt_class_is_land_building(class, world))
        && !c.sbt_class_naval_building(form, class, world)
}

/// Whether the selected group's unit exists and is a priest.
pub(crate) fn is_priest(c: &mut impl Cpp, index: u32, world: &World) -> bool {
    c.sbt_unit(index, world).is_some_and(|unit| c.sbt_unit_is_priest(unit, world))
}

pub(crate) fn chat_string(c: &mut impl Cpp, string: u32) {
    c.sbt_chat_add_string(string.into());
}

/// The main panel refills its unit, its flag set or cleared.
pub(crate) fn refill_main_group(c: &mut impl Cpp, flag: bool) {
    c.sbt_main_group_l1c(flag.into());
    c.sbt_main_group_reset();
}

#[cfg(test)]
#[path = "status_button_calls_tests.rs"]
mod tests;
