//! The command buttons' reads and calls that take more than one step.

use ee_sim::World;

use crate::hud::hud_direct::FormCallHead;
use crate::ui_host::game_cpp::Cpp;

pub(crate) fn class_present(form: &FormCallHead, class: i64, world: &World) -> bool {
    form.class_at(class, |_| (), world).is_some()
}

pub(crate) fn class_is_gate(form: &FormCallHead, class: i64, world: &World) -> bool {
    let category = form.class_at(class, |class| u64::from(class.fields.mCategory), world);
    category == Some(crate::hud::hud_views::CATEGORY_GATE)
}

pub(crate) fn class_name_id(form: &FormCallHead, class: i64, world: &World) -> i64 {
    form.class_at(class, |class| i64::from(class.fields.mNameStringID), world).unwrap_or(0)
}

/// A land building, and not a naval one.
pub(crate) fn class_is_land_building(c: &mut impl Cpp, form: &FormCallHead, class: i64, world: &World) -> bool {
    let record = c.sbt_class(form, class, world);
    c.sbt_class_is_land_building(record, world) && !c.sbt_class_naval_building(form, class, world)
}

/// Whether the selected group's unit exists and is a priest.
pub(crate) fn is_priest(c: &mut impl Cpp, index: u32, world: &World) -> bool {
    let unit = c.sbt_unit(index.into(), world);
    unit != 0 && c.sbt_unit_is_priest(unit, world)
}

pub(crate) fn chat_string(c: &mut impl Cpp, string: i64) {
    c.sbt_string_clear();
    c.sbt_string_load(string);
    c.sbt_chat_add_string();
}

/// The main panel refills its unit, its flag set or cleared.
pub(crate) fn refill_main_group(c: &mut impl Cpp, flag: bool) {
    c.sbt_main_group_l1c(flag.into());
    c.sbt_main_group_reset();
}

#[cfg(test)]
#[path = "status_button_calls_tests.rs"]
mod tests;
