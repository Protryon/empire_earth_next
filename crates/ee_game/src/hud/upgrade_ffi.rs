//! The HUD improvement host reads the live selection and owns its tooltip and refusal text.

use crate::hud::upgrade::{self, UpgradeHost};
use crate::iced_ui::hud_model::Improvement;
use ee_base::ustring::UWideString;

struct Call<'a> {
    owner: Option<&'static crate::sim_world::WorldCell>,
    improvement: &'a mut Improvement,
    reason: UWideString,
    text: String,
    help: String,
}

impl UpgradeHost for Call<'_> {
    fn append_help(&mut self, text: &str) {
        self.help.push_str(text);
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, sim_world: &mut ee_sim::World) -> i64 {
        use crate::hud::upgrade::*;
        if let Some(r) = crate::hud::hud_views::upgrade(op, sim_world) {
            return r;
        }
        let Self { improvement, reason, text, help, owner } = self;
        let attribute = i64::from(improvement.attribute);
        match op {
            EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_EDITOR => 0,
            EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_ATTRIBUTE => attribute,
            EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_LAST_MESSAGE => i64::from(improvement.last_message),
            EE_SCREENS_UP_OP_SET_FIELD if a == EE_SCREENS_UP_FIELD_LAST_MESSAGE => {
                improvement.last_message = b as u32;
                0
            }
            EE_SCREENS_UP_OP_ALLOWED => crate::ui_runtime::uit_world::upx_allowed(0, 0, 0, sim_world),
            EE_SCREENS_UP_OP_CAN_BUY => {
                // The economy call borrows a UWideString for the refusal reason.
                crate::ui_host::ui14a_direct::can_buy_improvement(a, attribute, reason, sim_world)
            }
            EE_SCREENS_UP_OP_MAXED => crate::ui_host::ui14a_direct::improvement_maxed(a, attribute, sim_world),
            EE_SCREENS_UP_OP_STEP => {
                crate::ui_runtime::uit_direct::improvement_step(a as usize, attribute, sim_world).to_bits() as i64
            }
            EE_SCREENS_UP_OP_SOUND => {
                crate::ui_runtime::uit_sound::up_sound((a == 1) as u32);
                0
            }
            EE_SCREENS_UP_OP_UPGRADE => {
                crate::ui_host::ui15a_direct::begin_improvement(
                    owner.expect("improvement click session"),
                    a,
                    improvement.attribute,
                    b != 0,
                    true,
                    sim_world,
                );
                0
            }
            EE_SCREENS_UP_OP_OUT_LENGTH => i64::from(reason.length()),
            EE_SCREENS_UP_OP_REFUSAL_INTERVAL => crate::ui_runtime::uit_lobby::upx_refusal_interval(0, 0, 0),
            EE_SCREENS_UP_OP_TIME => ee_base::time::current_time() as i64,
            EE_SCREENS_UP_OP_CHAT => {
                crate::ui_host::tk_direct::chat_line(reason.bytes());
                0
            }
            // Hover help is refreshed from the active selection at snapshot time.
            EE_SCREENS_UP_OP_UPDATE_HELP | EE_SCREENS_UP_OP_BASE_HELP => 0,
            EE_SCREENS_UP_OP_LEVEL => crate::ui_host::ui14a_direct::improvement_level(a, attribute, sim_world),
            EE_SCREENS_UP_OP_NODE => {
                crate::hud::upgrade_calls::node(&mut crate::ui_host::game_cpp::Ffi, a as usize, sim_world)
            }
            EE_SCREENS_UP_OP_COST_FACTOR => {
                crate::ui_runtime::uit_direct::improvement_cost_factor(a as usize, attribute, sim_world).to_bits()
                    as i64
            }
            EE_SCREENS_UP_OP_TEXT_COST => {
                crate::ui_host::ui14a_direct::improvement_cost(
                    a as usize,
                    b as usize,
                    f32::from_bits(c as u32),
                    reason,
                    sim_world,
                );
                *text = String::from_utf8_lossy(reason.bytes()).into_owned();
                0
            }
            EE_SCREENS_UP_OP_TEXT_NAME => {
                let name = crate::ui_host::ui15a_direct::improvement_name(a, improvement.attribute, sim_world)
                    .unwrap_or_default();
                *text = String::from_utf8_lossy(&name).trim_end_matches('\0').into();
                0
            }
            EE_SCREENS_UP_OP_TEXT_GAIN => {
                *text = crate::ui_host::ui15a_direct::improvement_gain(
                    crate::gamecpp::records::UnitKey::Handle(a as usize),
                    b as i32,
                    improvement.attribute,
                    sim_world,
                );
                0
            }
            EE_SCREENS_UP_OP_TEXT_STRING => {
                *text = String::from_utf8_lossy(crate::hud::hud_direct::resource_string(a).unwrap_or_default())
                    .into_owned();
                0
            }
            EE_SCREENS_UP_OP_OUT_APPEND => {
                help.push_str(text);
                0
            }
            EE_SCREENS_UP_OP_OUT_SET => {
                help.clone_from(text);
                0
            }
            _ => unreachable!("unexpected improvement input op {op}"),
        }
    }
}

/// HUD clicks use the bound improvement and the live selection without a toolkit button.
pub(crate) fn dispatch_hud(
    owner: &'static crate::sim_world::WorldCell,
    improvement: &mut Improvement,
    right_button: bool,
    sim_world: &mut ee_sim::World,
) {
    upgrade::hud_click(
        &mut Call {
            owner: Some(owner),
            improvement,
            reason: UWideString::new(),
            text: String::new(),
            help: String::new(),
        },
        right_button,
        sim_world,
    );
}

/// Empty help falls back to the database string on a help-only control.
pub(crate) fn hud_help(mut improvement: Improvement, sim_world: &mut ee_sim::World) -> Option<String> {
    let mut host = Call {
        owner: None,
        improvement: &mut improvement,
        reason: UWideString::new(),
        text: String::new(),
        help: String::new(),
    };
    if !upgrade::help(&mut host, sim_world) {
        return None;
    }
    (!host.help.is_empty()).then(|| core::mem::take(&mut host.help))
}
