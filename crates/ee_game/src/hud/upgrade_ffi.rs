//! The HUD improvement host reads the live selection and owns its tooltip and refusal text.

use crate::hud::upgrade::{self, Change, Unit, UpgradeHost};
use crate::iced_ui::hud_model::Improvement;
use crate::ui_host::{ui14a_direct, ui15a_direct};
use crate::ui_runtime::uit_direct;
use ee_base::ustring::UWideString;

struct Call<'a> {
    owner: Option<&'static crate::sim_world::WorldCell>,
    improvement: &'a mut Improvement,
    reason: UWideString,
    world: &'a mut ee_sim::World,
    help: String,
}

impl<'a> Call<'a> {
    fn new(improvement: &'a mut Improvement, world: &'a mut ee_sim::World) -> Self {
        Self { owner: None, improvement, reason: UWideString::new(), world, help: String::new() }
    }

    fn selected(&self) -> Unit {
        Unit(crate::hud::hud_views::selected_icon(0, self.world).0 as usize)
    }

    fn resource(&mut self, id: i64) {
        self.help.push_str(&String::from_utf8_lossy(crate::hud::hud_direct::resource_string(id).unwrap_or_default()));
    }
}

impl UpgradeHost for Call<'_> {
    fn attribute(&mut self) -> i32 {
        self.improvement.attribute
    }
    fn selection(&mut self) -> Option<Unit> {
        let unit = self.selected();
        (unit.0 != 0).then_some(unit)
    }
    fn has_selection(&mut self) -> bool {
        crate::hud::hud_views::icon_count(self.world) > 0
    }
    fn help_unit(&mut self) -> Unit {
        self.selected()
    }
    fn allowed(&mut self) -> bool {
        crate::ui_runtime::uit_world::improvements_allowed(self.world)
    }
    fn can_buy(&mut self, unit: Unit) -> bool {
        ui14a_direct::can_buy_improvement(
            unit.0 as i64,
            self.improvement.attribute.into(),
            &mut self.reason,
            self.world,
        ) != 0
    }
    fn maxed(&mut self, unit: Unit) -> bool {
        ui14a_direct::improvement_maxed(unit.0 as i64, self.improvement.attribute.into(), self.world) != 0
    }
    fn step(&mut self, unit: Unit) -> f32 {
        uit_direct::improvement_step(unit.0, self.improvement.attribute.into(), self.world)
    }
    fn level(&mut self, unit: Unit) -> i32 {
        ui14a_direct::improvement_level(unit.0 as i64, self.improvement.attribute.into(), self.world) as i32
    }
    fn name(&mut self, unit: Unit) {
        let name =
            ui15a_direct::improvement_name(unit.0 as i64, self.improvement.attribute, self.world).unwrap_or_default();
        self.help.push_str(String::from_utf8_lossy(&name).trim_end_matches('\0'));
    }
    fn gain(&mut self, unit: Unit, level: i32) {
        self.help.push_str(&ui15a_direct::improvement_gain(
            crate::gamecpp::records::UnitKey::Handle(unit.0),
            level,
            self.improvement.attribute,
            self.world,
        ));
    }
    fn cost(&mut self, unit: Unit, level: i32) {
        self.help.push_str(": ");
        let node = crate::hud::upgrade_calls::node(&mut crate::ui_host::game_cpp::Ffi, unit.0, self.world);
        if node == 0 {
            self.help.push_str(upgrade::NO_TECHNOLOGY_NODE);
            return;
        }
        let scale =
            uit_direct::improvement_cost_factor(unit.0, self.improvement.attribute.into(), self.world) * level as f32;
        ui14a_direct::improvement_cost(node, unit.0, scale, &mut self.reason, self.world);
        self.help.push_str(&String::from_utf8_lossy(self.reason.bytes()));
    }
    fn at_maximum(&mut self) {
        self.help.push(' ');
        self.resource(30020);
    }
    fn disallowed(&mut self) {
        self.help.clear();
        self.resource(30022);
    }
    fn play_feedback(&mut self, accepted: bool) {
        crate::ui_runtime::uit_sound::up_sound(u32::from(accepted));
    }
    fn apply(&mut self, unit: Unit, change: Change) {
        ui15a_direct::begin_improvement(
            self.owner.expect("improvement click session"),
            unit.0 as i64,
            self.improvement.attribute,
            matches!(change, Change::Buy),
            true,
            self.world,
        );
    }
    fn has_reason(&mut self) -> bool {
        self.reason.length() > 0
    }
    fn interval(&mut self) -> u32 {
        crate::ui_runtime::uit_lobby::refusal_interval()
    }
    fn last_message(&mut self) -> u32 {
        self.improvement.last_message
    }
    fn now(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn post_reason(&mut self) {
        crate::ui_host::tk_direct::chat_line(self.reason.bytes());
    }
    fn remember_message(&mut self, now: u32) {
        self.improvement.last_message = now;
    }
}

/// HUD clicks use the bound improvement and the live selection without a toolkit button.
pub(crate) fn dispatch_hud(
    owner: &'static crate::sim_world::WorldCell,
    improvement: &mut Improvement,
    right_button: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut host = Call::new(improvement, sim_world);
    host.owner = Some(owner);
    upgrade::hud_click(&mut host, right_button);
}

/// `UpdateCost` lights a stat that has another level. Affordability is checked on purchase.
pub(crate) fn hud_available(mut improvement: Improvement, sim_world: &mut ee_sim::World) -> bool {
    !upgrade::disabled(&mut Call::new(&mut improvement, sim_world))
}

/// Empty help falls back to the database string on a help-only control.
pub(crate) fn hud_help(mut improvement: Improvement, sim_world: &mut ee_sim::World) -> Option<String> {
    let mut host = Call::new(&mut improvement, sim_world);
    if !upgrade::help(&mut host) {
        return None;
    }
    (!host.help.is_empty()).then(|| core::mem::take(&mut host.help))
}
