//! Shared command gameplay operations. The HUD resolves button and tech identities by slot.

use crate::hud::hud_direct::FormCallHead;
use crate::hud::status_button::*;
use crate::ui_host::game_cpp::Cpp;

/// One button op (`op` without `EE_SCREENS_MF_OP_SB`; `cc` the io's first number); 0 for an op the host does not
/// know, as the C++'s.
pub(crate) fn call(
    c: &mut impl Cpp,
    rec: &mut FormCallHead,
    op: u32,
    a: i64,
    b: i64,
    _cc: i64,
    sim_world: &ee_sim::World,
) -> i64 {
    match op {
        EE_SCREENS_SB_OP_MAIN_GROUP => main_group_refill(c, a == 0),
        EE_SCREENS_SB_OP_UNIT_POWER => {
            let unit = c.sbt_unit(a, sim_world);
            return if b != 0 { c.sbt_unit_get_power(unit, sim_world) } else { c.sbt_unit_power(unit, sim_world) };
        }
        EE_SCREENS_SB_OP_UNLOAD_COST => return i64::from(ee_sim::units::ucx_transports::FORTRESS_UNLOAD_COST),
        EE_SCREENS_SB_OP_FIRST_CATEGORY => return c.sbt_first_category(rec, sim_world),
        EE_SCREENS_SB_OP_FIRST_TYPE => return c.sbt_first_type(rec, sim_world),
        EE_SCREENS_SB_OP_SEND if a == EE_SCREENS_SB_SEND_UNLOAD => c.sbt_send_unload(rec, sim_world),
        EE_SCREENS_SB_OP_GAME_RESOURCES => return c.sbt_game_resources(sim_world),
        EE_SCREENS_SB_OP_GAME_CLOCK => return c.sbt_game_clock(sim_world).to_bits() as i64,
        EE_SCREENS_SB_OP_WORLD_LONG => return c.sbt_world_long(a),
        EE_SCREENS_SB_OP_CHAT_STRING => {
            c.sbt_string_clear();
            c.sbt_string_load(a);
            c.sbt_chat_add_string();
        }
        EE_SCREENS_SB_OP_SHIFT => return c.sbt_shift() as i64,
        EE_SCREENS_SB_OP_CLASS_PRESENT | EE_SCREENS_SB_OP_CLASS_GATE | EE_SCREENS_SB_OP_CLASS_NAME_ID => {
            return rec
                .class_at(
                    a,
                    |class| match op {
                        EE_SCREENS_SB_OP_CLASS_PRESENT => 1,
                        EE_SCREENS_SB_OP_CLASS_GATE => {
                            i64::from(u64::from(class.fields.mCategory) == crate::hud::hud_views::CATEGORY_GATE)
                        }
                        _ => i64::from(class.fields.mNameStringID),
                    },
                    sim_world,
                )
                .unwrap_or(0);
        }
        EE_SCREENS_SB_OP_CLASS_LAND_BUILDING => {
            let class = c.sbt_class(rec, a, sim_world);
            return (c.sbt_class_is_land_building(class, sim_world) && !c.sbt_class_naval_building(rec, a, sim_world))
                as i64;
        }
        EE_SCREENS_SB_OP_CALAMITY_CLASS_COST => {
            let calamity = c.sbt_calamity_class(a, sim_world);
            return c.sbt_calamity_cost(calamity, sim_world);
        }
        EE_SCREENS_SB_OP_IN_FANATIC_SET => return c.sbt_in_fanatic_set(rec, a, sim_world) as i64,
        EE_SCREENS_SB_OP_UNIT_CLOAKED => {
            let unit = c.sbt_unit(a, sim_world);
            return c.sbt_unit_cloaked(unit, sim_world) as i64;
        }
        EE_SCREENS_SB_OP_HELP_TEXT => return help_text(c, rec, a, b, sim_world),
        EE_SCREENS_SB_OP_TRADE_PRICE => return c.sbt_trade_price(a, b != 0, sim_world),
        EE_SCREENS_SB_OP_UNIT_PRIEST => {
            let unit = c.sbt_unit(a, sim_world);
            return (unit != 0 && c.sbt_unit_is_priest(unit, sim_world)) as i64;
        }
        EE_SCREENS_SB_OP_CONVERSION_COST => {
            let unit = c.sbt_unit(a, sim_world);
            return c.sbt_conversion_cost(unit, sim_world);
        }
        EE_SCREENS_SB_OP_CLASS_UPGRADE_NAMED => {
            let class = c.sbt_class(rec, a, sim_world);
            return c.sbt_class_upgrade_named(class, sim_world) as i64;
        }
        EE_SCREENS_SB_OP_CLASS_POPULATION => {
            let class = c.sbt_class(rec, a, sim_world);
            return c.sbt_class_population(class, sim_world);
        }
        _ => {}
    }
    0
}

/// The help text's pieces into the record's text (`EE_SCREENS_SB_TEXT_*` a): its length, -1 without a hot key.
fn help_text(c: &mut impl Cpp, rec: &mut FormCallHead, a: i64, b: i64, sim_world: &ee_sim::World) -> i64 {
    match a {
        EE_SCREENS_SB_TEXT_STRING => c.sbt_text_string(rec, b),
        EE_SCREENS_SB_TEXT_UPGRADE_NAME => c.sbt_text_upgrade_name(rec, b, sim_world),
        _ => {}
    }
    c.sbt_text_length(rec)
}

/// `EEUIManager::Fn26FA6A` (`set`) / `Fn26FA55`: the main panel refills its unit, its flag set or cleared.
fn main_group_refill(c: &mut impl Cpp, set: bool) {
    c.sbt_main_group_l1c(set as i64);
    c.sbt_main_group_reset();
}

#[cfg(test)]
#[path = "status_button_calls_tests.rs"]
mod tests;
