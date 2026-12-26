//! Adapter for the live icon bar. Only atlas indices and health values cross
//! to iced, never unit or button handles.

use crate::hud::{hud_sends, hud_views, icon_bar::*, icon_bar_ops};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use ee_data::mod_events::{ScriptValue, ViewEvent};
use ee_mods::Answered;
use ee_sim::{
    ids::{ClassId, SavedUnitId},
    World,
};

use crate::mods::presentation;

pub(crate) enum Bar {
    Refresh(f32),
    HudInput,
}

impl IconBarHost for Bar {
    fn width(&mut self, _: &World) -> f32 {
        match self {
            Self::Refresh(width) => *width,
            Self::HudInput => unreachable!("only a refresh requests the icon bar width"),
        }
    }

    fn group_count(&mut self, world: &World) -> usize {
        hud_views::icon_count(world)
    }

    fn group_unit(&mut self, index: usize, world: &World) -> Option<IconUnit> {
        hud_views::selected_icon(index, world)
    }

    fn cargo_count(&mut self, unit: IconUnit, world: &World) -> usize {
        unit.cargo_count(world)
    }

    fn cargo(&mut self, unit: IconUnit, index: usize, world: &World) -> Option<IconUnit> {
        unit.cargo(index, world)
    }

    fn icon(&mut self, unit: IconUnit, world: &World) -> (Option<ee_sim::ids::ButtonHandle>, f32) {
        unit.icon(world)
    }

    fn id(&mut self, unit: IconUnit, world: &World) -> SavedUnitId {
        unit.id(world)
    }

    fn unit_type(&mut self, unit: IconUnit, world: &World) -> ClassId {
        unit.unit_type(world)
    }

    fn tile(&mut self, unit: IconUnit, world: &World) -> (i32, i32) {
        unit.tile(world)
    }

    fn class(&mut self, unit: IconUnit, world: &World) -> UnitClass {
        icon_bar_ops::class(&mut Ffi, unit, world)
    }

    fn queued_goal(&mut self, unit: IconUnit, queue: u8, world: &World) -> bool {
        Ffi.ib_queued_goal(unit.0, queue, world)
    }

    fn no_goals(&mut self, unit: IconUnit, world: &World) -> bool {
        icon_bar_ops::no_goals(&mut Ffi, unit, world)
    }

    fn has_cards(&self) -> bool {
        presentation::hears(ViewEvent::SelectionCard)
    }

    fn card(&mut self, unit: IconUnit, world: &World) -> Card {
        let class = world.units().get_by_handle(unit.0).and_then(|u| world.class(u.unit.unit_class?));
        let Some(class) = class.map(|class| &class.fields) else { return Card::OWN };
        let args = [
            world.script_unit(unit.0),
            ScriptValue::Whole(class.unit_type.raw().into()),
            ScriptValue::Whole(class.family.raw().into()),
            ScriptValue::Whole(class.category as i64),
        ];
        let own = ScriptValue::Whole(Card::OWN.number.into());
        match presentation::ask(world, ViewEvent::SelectionCard, &args, own) {
            Answered { value: ScriptValue::Whole(number), by } => Card { by, number: number as i32 },
            _ => Card::OWN,
        }
    }

    fn card_number(&mut self, first: IconUnit, count: usize, number: i32, world: &World) -> i32 {
        let args = [world.script_unit(first.0), ScriptValue::Whole(count as i64)];
        presentation::ask_whole(world, ViewEvent::SelectionCardNumber, &args, number)
    }

    fn sound(&mut self, sound: Sound) {
        icon_bar_ops::play(&mut Ffi, sound);
    }

    fn send(&mut self, order: Order) {
        hud_sends::send(&hud_sends::icon_bar(order));
    }

    fn select_these(&mut self, ids: &[i32]) {
        crate::gamecpp::msg_objs::select_these(ids).into_iter().for_each(crate::ui_host::hud_controls::ib_send);
    }
}
