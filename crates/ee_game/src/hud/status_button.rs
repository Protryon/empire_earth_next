//! The main game form's command buttons: their presses, their faces and their help.
//!
//! A button is either a command (an `EEButtonObject` index) or a tech tree node (a unit to build or train, a
//! technology to research, a calamity). The decisions are here; [`ButtonHost`] reads the world and acts.

use crate::rts::mouse::PointerShape;
use ee_sim::World;

use crate::hud::command_panel::{
    self, command_mode, ButtonIcon, ButtonTest, Command, EeScreensButtonFacts, EeScreensButtonUnit, TechName,
};
use crate::hud::main_form::UnitMenu;
use crate::hud::resource::Resource;
use crate::input::mouse_modes::MouseMode;

/// A market trade: 100 of a resource bought or sold for gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub resource: Resource,
    pub sell: bool,
}

/// The market's trades in the order of its buttons: food, wood, stone and gold bought, then sold.
pub const TRADES: [Trade; 8] = {
    const fn trade(resource: Resource, sell: bool) -> Trade {
        Trade { resource, sell }
    }
    [
        trade(Resource::Food, false),
        trade(Resource::Wood, false),
        trade(Resource::Stone, false),
        trade(Resource::Iron, false),
        trade(Resource::Food, true),
        trade(Resource::Wood, true),
        trade(Resource::Stone, true),
        trade(Resource::Iron, true),
    ]
};

impl Trade {
    /// The resource and the amount it takes: 100 of the resource to sell, or a purchase's price in gold.
    fn needs(self, price: i64) -> (Resource, i64) {
        if self.sell {
            (self.resource, 100)
        } else {
            (Resource::Gold, price)
        }
    }
}

/// A message a press sends to the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonMessage {
    /// The first selected unit unloads where it stands.
    Unload,
    Stop,
    Disband,
    SelfDestruct,
    Patrol,
    ReplantFarms,
    ClearAirport,
    Explore,
    Lock(bool),
    Pack(bool),
    GoFanatic,
    JustInTime,
    Exchange {
        trade: Trade,
        shift: bool,
    },
    /// The button's technology, or five of its units.
    Research {
        five: bool,
    },
    CancelResearch {
        five: bool,
    },
}

/// A text of the help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpText {
    /// The language's string.
    String(i64),
    /// The hot key of the command's button (none without one).
    ObjectHotKey,
    /// The hot key of the node (none without one).
    NodeHotKey,
    /// The current player's upgrade name of the class at the table index.
    UpgradeName(i64),
    /// The node's cost for the shown unit.
    Cost,
}

/// How the toolkit's button looked; the HUD draws its own hover and press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonLook {
    pub state: u32,
    pub normal_is_pressed: bool,
    pub focused_is_pressed: bool,
    pub no_pressed: bool,
}

/// The button, its technology's node, the selection and the calls a press makes.
pub trait ButtonHost {
    fn is_command(&mut self) -> bool;
    /// Its `EEButtonObject` index.
    fn button(&mut self) -> Option<Command>;

    // the node
    fn node_present(&mut self, world: &World) -> bool;
    fn node_kind(&mut self, world: &World) -> i32;
    /// The table index of the class the node makes.
    fn node_class(&mut self, world: &World) -> i64;
    fn node_makes_unit(&mut self, world: &World) -> bool;
    fn node_contains(&mut self, unit_type: i64, world: &World) -> bool;
    fn node_name_id(&mut self, world: &World) -> i32;
    fn node_calamity(&mut self, world: &World) -> u32;
    /// The power the node's calamity costs.
    fn node_calamity_cost(&mut self, world: &World) -> i64;
    fn calamity_cost(&mut self, calamity: u32, world: &World) -> i32;

    // the class at a table index
    fn class_present(&mut self, class: i64, world: &World) -> bool;
    fn class_is_land_building(&mut self, class: i64, world: &World) -> bool;
    fn class_is_gate(&mut self, class: i64, world: &World) -> bool;
    /// Whether the current player's upgrade of the class has a name.
    fn class_upgrade_named(&mut self, class: i64, world: &World) -> bool;
    fn class_population(&mut self, class: i64, world: &World) -> i32;
    fn class_name_id(&mut self, class: i64, world: &World) -> i64;

    // the selected group
    /// `None` without a group.
    fn group_count(&mut self, world: &World) -> Option<u32>;
    fn has_unit(&mut self, index: u32, world: &World) -> bool;
    fn unit_type(&mut self, index: u32, world: &World) -> i64;
    /// The power the unit holds, as the unload counts it.
    fn held_power(&mut self, index: u32, world: &World) -> i64;
    fn power(&mut self, index: u32, world: &World) -> i64;
    fn is_cloaked(&mut self, index: u32, world: &World) -> bool;
    fn is_priest(&mut self, index: u32, world: &World) -> bool;
    fn conversion_cost(&mut self, index: u32, world: &World) -> i32;
    fn in_fanatic_set(&mut self, unit_type: i64, world: &World) -> bool;
    /// Take the first selected unit as the transport; whether there is one.
    fn find_transport(&mut self, world: &mut World) -> bool;
    fn transport_category(&mut self, world: &World) -> i64;
    fn transport_type(&mut self, world: &World) -> i64;

    // the game
    fn unload_cost(&mut self) -> i64;
    fn game_resources(&mut self, world: &World) -> i32;
    fn game_clock(&mut self, world: &World) -> f32;
    /// A number of the world table.
    fn world_long(&mut self, index: i64) -> i64;
    /// Whether the current player can produce `count` of the button's technology; a refusal's reason is kept.
    fn can_produce(&mut self, count: i64, world: &mut World) -> bool;
    /// The same for one, without the reason.
    fn can_produce_quietly(&mut self, world: &mut World) -> bool;
    fn resource(&mut self, resource: Resource, world: &mut World) -> i64;
    fn trade_price(&mut self, trade: Trade, world: &World) -> i64;
    /// The trade a market button makes (a recorded host has its own).
    fn trade(&mut self, trade: Trade) -> Option<Trade> {
        Some(trade)
    }
    /// Whether the current player has 100 of the resource to sell, or the gold the purchase costs.
    fn can_afford_trade(&mut self, trade: Trade, world: &mut World) -> bool {
        let price = if trade.sell { 0 } else { self.trade_price(trade, world) };
        let (resource, amount) = trade.needs(price);
        self.resource(resource, world) >= amount
    }
    fn shift_held(&mut self) -> bool;
    fn time(&mut self) -> u32;
    /// When the button last put a refusal in the chat.
    fn last_refusal(&mut self) -> u32;
    fn set_last_refusal(&mut self, time: u32);
    fn help_text(&mut self, text: HelpText, world: &World) -> Option<Vec<u8>>;

    // what a press does
    fn send(&mut self, message: ButtonMessage, world: &mut World);
    fn play_sound(&mut self, sound: i64, world: &mut World);
    /// A panel of the command group and its background.
    fn show_menu(&mut self, menu: UnitMenu, shown: bool, world: &mut World);
    /// Refill the main panel's unit, its flag set or cleared.
    fn refill_main_group(&mut self, flag: bool);
    /// Rebuild the command panel at the next refresh.
    fn refresh_group(&mut self, world: &mut World);
    fn lock_cursor(&mut self, world: &mut World);
    fn set_pointer(&mut self, pointer: PointerShape, world: &mut World);
    fn set_ui_state(&mut self, mode: MouseMode, world: &mut World);
    fn show_cancel(&mut self);
    /// The heal or the convert mode, for a selection that has units.
    fn start_targeting(&mut self, mode: MouseMode, world: &mut World);
    fn start_wall(&mut self, world: &mut World);
    fn start_gate(&mut self, world: &mut World);
    fn start_calamity(&mut self, world: &mut World);
    fn build_unit(&mut self, world: &mut World);
    /// The language's string into the chat log.
    fn chat_string(&mut self, string: i64);
    /// The language's string as the kept reason.
    fn set_reason(&mut self, string: i64, world: &mut World);
    /// The kept reason into the chat log.
    fn chat_reason(&mut self, world: &mut World);

    // the button's face
    fn queued_count(&mut self) -> i64;
    fn show_queued_count(&mut self, _shown: bool) {}
    fn set_available(&mut self, available: bool);
    /// Whether the button has an icon.
    fn has_object(&mut self) -> bool;
    fn look(&mut self) -> ButtonLook {
        ButtonLook::default()
    }
    /// The face to draw.
    fn set_icon(&mut self, icon: Option<ButtonIcon>);
}

// the original's constants
/// `kUnitTypeTeleporter`.
pub const EE_SCREENS_SB_TYPE_TELEPORTER: i64 = 0x313;
/// `kUnitCategoryFortress`.
pub const EE_SCREENS_SB_CATEGORY_FORTRESS: i64 = 0x1d;
/// `kSoundButton1`, `kSoundButton2`.
pub const EE_SCREENS_SB_SOUND_BUTTON1: i64 = 0x207;
pub const EE_SCREENS_SB_SOUND_BUTTON2: i64 = 0x208;
/// `kWorldDeathmatchJitManufacturingDelay`, `kWorldRefusalMessageInterval`.
pub const EE_SCREENS_SB_WORLD_JIT_DELAY: i64 = 94;
pub const EE_SCREENS_SB_WORLD_REFUSAL_INTERVAL: i64 = 75;
/// `IDS_JUST_IN_TIME_MANUFACTURING_IS_NOT`, `IDS_INSUFFICIENT_POWER`.
pub const EE_SCREENS_SB_IDS_JIT_NOT_YET: i64 = 31892;
pub const EE_SCREENS_SB_IDS_INSUFFICIENT_POWER: i64 = 10062;

/// The targeting mode's tail: the mode, the cancel button, the group panel refreshed.
fn enter_mode<H: ButtonHost + ?Sized>(h: &mut H, mode: MouseMode, world: &mut World) {
    h.set_ui_state(mode, world);
    h.show_cancel();
    h.refresh_group(world);
}

/// A refusal: the second sound, and the reason in the chat once per refusal interval.
fn refuse<H: ButtonHost + ?Sized>(h: &mut H, world: &mut World) {
    h.play_sound(EE_SCREENS_SB_SOUND_BUTTON2, world);
    let delay = h.world_long(EE_SCREENS_SB_WORLD_REFUSAL_INTERVAL) as u32;
    let now = h.time();
    if now.wrapping_sub(h.last_refusal()) > delay {
        h.chat_reason(world);
        let now = h.time();
        h.set_last_refusal(now);
    }
}

/// Explicit click modifier overrides passed by callers that captured modifier state at click time
/// (for example the iced HUD), falling back to the host's Shift when `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClickModifiers {
    pub shift: Option<bool>,
}

fn shift_pressed<H: ButtonHost + ?Sized>(h: &mut H, modifiers: ClickModifiers) -> bool {
    modifiers.shift.unwrap_or_else(|| h.shift_held())
}

/// A command button pressed.
pub fn command_with_modifiers(h: &mut impl ButtonHost, modifiers: ClickModifiers, world: &mut World) {
    let Some(command) = h.button() else { return };
    match command {
        Command::SecondPage => h.refill_main_group(true),
        Command::FirstPage => h.refill_main_group(false),
        Command::Unload => unload(h, world),
        Command::Stop => send_and_leave_mode(h, ButtonMessage::Stop, world),
        Command::Disband => send_and_leave_mode(h, ButtonMessage::Disband, world),
        Command::SelfDestruct => send_and_leave_mode(h, ButtonMessage::SelfDestruct, world),
        Command::Repair | Command::Heal => {
            h.lock_cursor(world);
            h.start_targeting(MouseMode::Heal, world);
        }
        Command::Convert | Command::Assimilate => {
            h.lock_cursor(world);
            h.start_targeting(MouseMode::Convert, world);
        }
        Command::Patrol => h.send(ButtonMessage::Patrol, world),
        Command::ReplantFarms => h.send(ButtonMessage::ReplantFarms, world),
        Command::ClearAirport => h.send(ButtonMessage::ClearAirport, world),
        Command::Explore => h.send(ButtonMessage::Explore, world),
        Command::Lock => h.send(ButtonMessage::Lock(true), world),
        Command::Unlock => h.send(ButtonMessage::Lock(false), world),
        Command::Behaviors => h.show_menu(UnitMenu::Behaviors, true, world),
        Command::Formations => h.show_menu(UnitMenu::Formations, true, world),
        Command::Pack => h.send(ButtonMessage::Pack(true), world),
        Command::Unpack => h.send(ButtonMessage::Pack(false), world),
        Command::Fanaticism => h.send(ButtonMessage::GoFanatic, world),
        Command::DisableJustInTime | Command::EnableJustInTime => just_in_time(h, world),
        Command::Trade(trade) => {
            if h.can_afford_trade(trade, world) {
                if let Some(trade) = h.trade(trade) {
                    let shift = shift_pressed(h, modifiers);
                    h.send(ButtonMessage::Exchange { trade, shift }, world);
                }
            }
        }
        // the targeting modes
        _ => {
            if let Some(start) = command_mode(command) {
                if let Some(pointer) = start.pointer {
                    h.lock_cursor(world);
                    h.set_pointer(pointer, world);
                }
                enter_mode(h, start.mode, world);
            }
        }
    }
    h.play_sound(EE_SCREENS_SB_SOUND_BUTTON1, world);
}

/// An order at once: a mode that waited for the mouse ends.
fn send_and_leave_mode(h: &mut impl ButtonHost, message: ButtonMessage, world: &mut World) {
    h.send(message, world);
    h.set_ui_state(MouseMode::Normal, world);
}

/// Unload: a selected unit that can (a teleporter needs the unload cost in power).
fn unload(h: &mut impl ButtonHost, world: &mut World) {
    let Some(count) = h.group_count(world) else { return };
    let mut units = 0..count;
    if !units.any(|i| {
        h.has_unit(i, world)
            && !(h.unit_type(i, world) == EE_SCREENS_SB_TYPE_TELEPORTER && h.held_power(i, world) < h.unload_cost())
    }) {
        return;
    }
    if h.find_transport(world)
        && h.transport_category(world) == EE_SCREENS_SB_CATEGORY_FORTRESS
        && h.transport_type(world) != EE_SCREENS_SB_TYPE_TELEPORTER
    {
        h.send(ButtonMessage::Unload, world);
        return;
    }
    h.lock_cursor(world);
    h.set_pointer(PointerShape::LeaveTransport, world);
    enter_mode(h, MouseMode::Unload, world);
}

/// Just-in-time manufacturing: refused early in a deathmatch.
fn just_in_time(h: &mut impl ButtonHost, world: &mut World) {
    if h.game_resources(world) == 4 {
        let clock = h.game_clock(world);
        let delay = h.world_long(EE_SCREENS_SB_WORLD_JIT_DELAY) as i32;
        if clock < delay.wrapping_mul(1000) as f32 {
            h.chat_string(EE_SCREENS_SB_IDS_JIT_NOT_YET);
            return;
        }
    }
    h.send(ButtonMessage::JustInTime, world);
    h.refresh_group(world);
}

/// The queue count, whether the button is available under its test ([`command_panel`]'s), and its icon.
pub fn copy_data(h: &mut impl ButtonHost, world: &mut World) {
    let mut facts = EeScreensButtonFacts::default();
    let mut units = Vec::new();
    h.show_queued_count(false);
    let test = if h.is_command() {
        h.button().map_or(ButtonTest::Always, command_panel::command_test)
    } else {
        if h.queued_count() != 0 {
            h.show_queued_count(true);
        }
        let kind = h.node_kind(world);
        let calamity = h.node_calamity(world);
        let is_calamity = command_panel::tech_is_calamity(kind, calamity);
        if is_calamity {
            facts.calamity_cost = h.calamity_cost(calamity, world);
        }
        command_panel::tech_test(is_calamity, facts.calamity_cost)
    };
    match test {
        ButtonTest::Fanatic | ButtonTest::Unload | ButtonTest::Power => {
            let count = h.group_count(world);
            facts.has_group = count.is_some();
            facts.unload_cost = h.unload_cost() as i32;
            for i in 0..count.unwrap_or(0) {
                let mut unit = EeScreensButtonUnit { present: h.has_unit(i, world), ..Default::default() };
                if unit.present {
                    unit.unit_type = h.unit_type(i, world) as u32;
                    unit.power = h.power(i, world) as i32;
                    if test == ButtonTest::Fanatic {
                        unit.in_set = h.in_fanatic_set(unit.unit_type as i64, world);
                        unit.cloaked = h.is_cloaked(i, world);
                    } else if test == ButtonTest::Power {
                        unit.in_node = h.node_contains(unit.unit_type as i64, world);
                    }
                }
                units.push(unit);
            }
        }
        ButtonTest::Trade => {
            if let Some(Command::Trade(trade)) = h.button() {
                facts.affordable = h.can_afford_trade(trade, world);
            }
        }
        ButtonTest::JustInTime => {
            facts.game_resources = h.game_resources(world);
            facts.clock = h.game_clock(world);
            facts.jit_delay = h.world_long(EE_SCREENS_SB_WORLD_JIT_DELAY) as u32;
        }
        ButtonTest::Produce => facts.can_produce = h.can_produce_quietly(world),
        ButtonTest::Always => {}
    }
    h.set_available(command_panel::available(test, &facts, &units));
    let has_object = h.has_object();
    let command = h.button();
    let ButtonLook { state, normal_is_pressed, focused_is_pressed, no_pressed } = h.look();
    let icon = command_panel::icon(has_object, command, state, normal_is_pressed, focused_is_pressed, no_pressed);
    h.set_icon(icon);
}

/// A left press: a command, or a tech node (build, wall, gate, research with Shift's five, research, or a calamity a
/// selected unit can pay).
pub fn button_up_with_modifiers(h: &mut impl ButtonHost, modifiers: ClickModifiers, world: &mut World) {
    h.show_menu(UnitMenu::Behaviors, false, world);
    h.show_menu(UnitMenu::Formations, false, world);
    if h.is_command() {
        command_with_modifiers(h, modifiers, world);
    } else {
        tech_up(h, modifiers, world);
    }
}

fn tech_up(h: &mut impl ButtonHost, modifiers: ClickModifiers, world: &mut World) {
    let kind = h.node_kind(world);
    if kind == 5 {
        let cost = h.node_calamity_cost(world);
        let count = h.group_count(world).unwrap_or(0);
        let found = (0..count).any(|i| {
            h.has_unit(i, world) && h.power(i, world) >= cost && {
                let unit_type = h.unit_type(i, world);
                h.node_contains(unit_type, world)
            }
        });
        if found {
            h.play_sound(EE_SCREENS_SB_SOUND_BUTTON1, world);
            h.start_calamity(world);
        } else {
            h.set_reason(EE_SCREENS_SB_IDS_INSUFFICIENT_POWER, world);
            refuse(h, world);
        }
        return;
    }
    let class = h.node_class(world);
    if class > 0 {
        if !h.class_present(class, world) {
            return;
        }
        if h.class_is_land_building(class, world) {
            place_building(h, kind, class, world);
            return;
        }
        if shift_pressed(h, modifiers) {
            if h.can_produce(5, world) {
                h.send(ButtonMessage::Research { five: true }, world);
                h.play_sound(EE_SCREENS_SB_SOUND_BUTTON1, world);
            }
            return;
        }
    }
    if h.can_produce(1, world) {
        h.send(ButtonMessage::Research { five: false }, world);
        h.play_sound(EE_SCREENS_SB_SOUND_BUTTON1, world);
    } else {
        refuse(h, world);
    }
}

fn place_building(h: &mut impl ButtonHost, kind: i32, class: i64, world: &mut World) {
    if kind == 6 {
        h.start_wall(world);
        return;
    }
    if !makes_gate(h, class, world) {
        h.build_unit(world);
    } else if makes_gate(h, class, world) {
        h.start_gate(world);
    } else if kind == 10 {
        h.start_targeting(MouseMode::Heal, world);
    }
}

fn makes_gate(h: &mut impl ButtonHost, class: i64, world: &World) -> bool {
    h.node_makes_unit(world) && h.class_is_gate(class, world)
}

/// A right press on a tech node cancels one queued item (Shift: five, for units only).
fn cancel_tech(h: &mut impl ButtonHost, modifiers: ClickModifiers, world: &mut World) {
    let kind = h.node_kind(world);
    if kind != 5 {
        let class = h.node_class(world);
        let unit = class > 0
            && h.class_present(class, world)
            && !h.class_is_land_building(class, world)
            && kind != 6
            && !h.class_is_gate(class, world)
            && kind != 10;
        let five = unit && shift_pressed(h, modifiers);
        h.send(ButtonMessage::CancelResearch { five }, world);
    }
}

/// Iced already hit-tested the slot. A right click executes commands just like a left click,
/// but cancels queued research. Don't re-read the toolkit's pointer or keyboard state.
pub(crate) fn dispatch_hud_click(h: &mut impl ButtonHost, right_button: bool, shift: bool, world: &mut World) {
    let modifiers = ClickModifiers { shift: Some(shift) };
    if right_button && !h.is_command() {
        cancel_tech(h, modifiers, world);
        return;
    }
    button_up_with_modifiers(h, modifiers, world);
}

/// The target bound by the command panel when a slot is shown. Identifiers only, so a click
/// can outlive the copy of the icon and never borrows the button or its tech node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommandTarget {
    Command(Command),
    Research(Research),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Research {
    pub(crate) technology: i32,
    pub(crate) unit_id: u32,
    pub(crate) unit_type: u32,
}

#[cfg(not(test))]
pub(crate) use super::status_button_ffi::{dispatch_live_click, hud_command_help};

/// `IDS_TRADE_BUY`, `IDS_TRADE_SELL`, `IDS_TRADE_FOR`, `IDS_RESOURCE_NAME_BASE`, `IDS_RESOURCE_NAME_GOLD`,
/// `IDS_IMPROVEMENT_POWER`, `IDS_POP_COST`.
pub const EE_SCREENS_SB_IDS_TRADE_BUY: i64 = 5538;
pub const EE_SCREENS_SB_IDS_TRADE_SELL: i64 = 5539;
pub const EE_SCREENS_SB_IDS_TRADE_FOR: i64 = 5540;
pub const EE_SCREENS_SB_IDS_RESOURCE_NAME_BASE: i64 = 30114;
pub const EE_SCREENS_SB_IDS_RESOURCE_NAME_GOLD: i64 = 30119;
pub const EE_SCREENS_SB_IDS_IMPROVEMENT_POWER: i64 = 30024;
pub const EE_SCREENS_SB_IDS_POP_COST: i64 = 30469;

fn string(h: &mut impl ButtonHost, id: i64, world: &World) -> Vec<u8> {
    h.help_text(HelpText::String(id), world).unwrap_or_default()
}

/// `" (" + name + ")"` after `out` when there is a non-empty hot key name.
fn hot_key(out: &mut Vec<u8>, name: Option<Vec<u8>>) {
    if let Some(name) = name.filter(|n| !n.is_empty()) {
        out.extend_from_slice(b" (");
        out.extend_from_slice(&name);
        out.push(b')');
    }
}

/// Compute the complete command or technology tooltip, including any hot key.
pub(super) fn help_bytes(h: &mut impl ButtonHost, world: &World) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    if h.is_command() {
        let command = h.button();
        if let Some(Command::Trade(trade)) = command {
            out = trade_help(h, trade, world);
        } else if let Some(command) = command {
            out.extend(string(h, command_panel::command_help_string(command) as i64, world));
            if command_panel::command_help_priest(command)
                && h.group_count(world).is_some_and(|count| count > 0)
                && h.is_priest(0, world)
            {
                out.extend_from_slice(b": ");
                out.extend(string(h, EE_SCREENS_SB_IDS_IMPROVEMENT_POWER, world));
                out.extend_from_slice(format!(": {}", h.conversion_cost(0, world)).as_bytes());
            }
        }
        let name = h.help_text(HelpText::ObjectHotKey, world);
        hot_key(&mut out, name);
    } else if h.node_present(world) {
        out = tech_help(h, world);
        let name = h.help_text(HelpText::NodeHotKey, world);
        hot_key(&mut out, name);
    }
    out
}

/// "Buy 100 Wood for 90 Gold"
fn trade_help(h: &mut impl ButtonHost, trade: Trade, world: &World) -> Vec<u8> {
    let trade = h.trade(trade).unwrap_or(trade);
    let mut out = string(h, if trade.sell { EE_SCREENS_SB_IDS_TRADE_SELL } else { EE_SCREENS_SB_IDS_TRADE_BUY }, world);
    let price = h.trade_price(trade, world) as i32;
    out.extend_from_slice(b" 100 ");
    out.extend(string(h, trade.resource as i64 + EE_SCREENS_SB_IDS_RESOURCE_NAME_BASE, world));
    out.push(b' ');
    out.extend(string(h, EE_SCREENS_SB_IDS_TRADE_FOR, world));
    out.extend_from_slice(format!(" {price} ").as_bytes());
    out.extend(string(h, EE_SCREENS_SB_IDS_RESOURCE_NAME_GOLD, world));
    out
}

fn tech_help(h: &mut impl ButtonHost, world: &World) -> Vec<u8> {
    let index = h.node_class(world);
    let has_class = index > 0 && h.class_present(index, world);
    let (named, population) =
        if has_class { (h.class_upgrade_named(index, world), h.class_population(index, world)) } else { (false, 0) };
    let kind = h.node_kind(world);
    let calamity_cost = if kind == 5 { h.node_calamity_cost(world) as i32 } else { 0 };
    let makes_unit = h.node_makes_unit(world);
    let name_id = h.node_name_id(world);
    let plan = command_panel::tech_help(has_class, named, population, kind, calamity_cost, makes_unit, name_id);
    let mut out = match plan.name {
        TechName::Upgrade => h.help_text(HelpText::UpgradeName(index), world).unwrap_or_default(),
        TechName::Class => {
            let id = h.class_name_id(index, world);
            string(h, id, world)
        }
        TechName::Node => string(h, name_id as i64, world),
    };
    out.extend_from_slice(b": ");
    if plan.power {
        out.extend(string(h, EE_SCREENS_SB_IDS_IMPROVEMENT_POWER, world));
        out.extend_from_slice(format!(": {calamity_cost}").as_bytes());
    } else {
        out.extend(h.help_text(HelpText::Cost, world).unwrap_or_default());
    }
    if plan.population {
        out.push(b' ');
        out.extend(string(h, EE_SCREENS_SB_IDS_POP_COST, world));
        out.extend_from_slice(format!(": {population}").as_bytes());
    }
    if plan.unit_name {
        out.push(b' ');
        out.extend(string(h, name_id as i64, world));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests;
