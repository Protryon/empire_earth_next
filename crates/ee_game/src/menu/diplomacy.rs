//! The diplomacy form (form 27) whole: the original `EEUIEDiplomacyEvents.cpp` (its open event, the tribute buttons'
//! left and right clicks, OK, Clear Tributes, Cancel and the check boxes' empty events; the tribute helpers
//! `GetTributeLimit`, `GetTributeResource`, `RefundTributes` and `AddTribute`) over [`DiplomacyHost`]. The iced model holds the pending
//! tributes as integers. It reads colours, status icons and team locks directly from player records.
//!
//! The form's controls: 11 the current player's status icon, 12 its name, 13 its civilization, 14..18 its food,
//! wood, stone, gold and iron; then 15 rows of 11 from 19 (the other players in slot order, the current one skipped):
//! the icon, the custom chat check box, the name, the civilization, the stance, the allied check box and the five
//! tribute buttons (food, wood, stone, gold, iron); 184 OK, 185 Clear Tributes, 186 Cancel.

use crate::hud::resource::Resource;
use crate::menu::menu_event::screen_events;
use ee_base::string_ids;
use ee_sim::ids::PlayerId;

screen_events! {
    /// The events of the diplomacy form.
    pub enum DiplomacyEvent {
        /// The form's open event (`EECreateFormEvent`'s `kFormEventDSOpen`).
        Open = 0x1b01,
        /// The allied and custom chat check boxes' events (empty: OK reads the boxes).
        Allied = 0x1b02,
        CustomChat = 0x1b03,
        /// A tribute button's left click (raise) and right click (lower).
        TributeRaise = 0x1b04,
        TributeLower = 0x1b05,
        Accept = 0x1b06,
        Clear = 0x1b07,
        Cancel = 0x1b08,
    }
}

// The numbers of the shared view's reads (`ui_host::game_view`).

/// A player as the diplomacy form reads it (`hud_views::diplomacy_player`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeScreensDiplomacyPlayer {
    pub player_id: PlayerId,
    pub game_result: u32,
    pub observer: bool,
    pub human: bool,
    /// It has a lobby slot: a human whose slot is gone has left the game.
    pub has_slot: bool,
    /// `GetResource` of the five in [`ee_sim::game_ids::ResourceType::STOCKED`].
    pub resources: [i32; 5],
    pub enemies: [u32; 17],
    pub send_chat: [bool; 17],
    pub tribute_fee: f32,
    /// port: a computer's AI (its lobby engine choice) and difficulty (its own, else the game's); None for a human
    pub computer: Option<crate::computer_menu::ComputerChoice>,
    /// The game named this computer: the screen shows its AI in place of the name.
    pub default_name: bool,
}

#[cfg(test)]
impl EeScreensDiplomacyPlayer {
    /// A computer player with nothing, at peace with all.
    pub(crate) fn empty(player_id: PlayerId) -> Self {
        Self {
            player_id,
            game_result: 0,
            observer: false,
            human: false,
            has_slot: true,
            resources: [0; 5],
            enemies: [0; 17],
            send_chat: [false; 17],
            tribute_fee: 0.0,
            computer: None,
            default_name: false,
        }
    }
}

/// The players the form has a row for: all of the world's `count` but player 0 and the local one.
pub fn opponents(count: u32, local: PlayerId) -> impl Iterator<Item = PlayerId> {
    (1..count as usize).map_while(PlayerId::from_index).filter(move |&player| player != local)
}

/// A control of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Title,
    /// The heading of a column.
    Heading(Cell),
    /// The local player's icon, name, civilization and amounts.
    Status,
    Name,
    Civilization,
    Amount(Resource),
    /// A cell of the row of another player, counted from 0.
    Row(u32, Cell),
    Ok,
    Clear,
    Cancel,
}

/// A cell of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Status,
    CustomChat,
    Name,
    Civilization,
    Stance,
    Allied,
    Tribute(Resource),
}

impl Cell {
    const ALL: [Self; 11] = [
        Self::Status,
        Self::CustomChat,
        Self::Name,
        Self::Civilization,
        Self::Stance,
        Self::Allied,
        Self::Tribute(Resource::Food),
        Self::Tribute(Resource::Wood),
        Self::Tribute(Resource::Stone),
        Self::Tribute(Resource::Gold),
        Self::Tribute(Resource::Iron),
    ];

    /// Its place in [`Self::ALL`].
    fn index(self) -> u32 {
        match self {
            Self::Status => 0,
            Self::CustomChat => 1,
            Self::Name => 2,
            Self::Civilization => 3,
            Self::Stance => 4,
            Self::Allied => 5,
            Self::Tribute(resource) => 6 + resource.index() as u32,
        }
    }
}

/// The rows of the form.
pub const ROWS: u32 = 15;
const CELLS: u32 = Cell::ALL.len() as u32;
const FIRST_ROW: u32 = 19;
const AFTER_ROWS: u32 = FIRST_ROW + ROWS * CELLS;

impl Control {
    /// The number of its `dbuicontrols` row.
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Title => 0,
            Self::Heading(cell) => cell.index(),
            Self::Status => 11,
            Self::Name => 12,
            Self::Civilization => 13,
            Self::Amount(resource) => 14 + resource.index() as u32,
            Self::Row(row, cell) => FIRST_ROW + row * CELLS + cell.index(),
            Self::Ok => AFTER_ROWS,
            Self::Clear => AFTER_ROWS + 1,
            Self::Cancel => AFTER_ROWS + 2,
        }
    }

    /// The control of a row with that number.
    pub(crate) fn in_rows(number: u32) -> Option<Self> {
        let place = number.checked_sub(FIRST_ROW).filter(|_| number < AFTER_ROWS)?;
        Some(Self::Row(place / CELLS, Cell::ALL[(place % CELLS) as usize]))
    }
}

/// What the diplomacy form reads and does.
pub trait DiplomacyHost {
    fn shift_down(&mut self) -> bool;
    fn close_screen(&mut self);

    fn player_count(&mut self, world: &ee_sim::World) -> u32;
    /// The local player.
    fn current_player(&mut self, world: &ee_sim::World) -> Option<PlayerId>;
    fn has_player(&mut self, world: &ee_sim::World) -> bool;
    fn teams_locked(&mut self, world: &ee_sim::World) -> bool;
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool;
    fn is_server(&mut self, world: &ee_sim::World) -> bool;
    /// A player of the world (`gWorld.GetPlayer`); `None` for an empty entry.
    fn player(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer>;
    /// The player's colour when the game has assigned one.
    fn player_color(&mut self, _player: PlayerId, _world: &ee_sim::World) -> Option<[f32; 3]> {
        None
    }
    fn player_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8>;
    fn civilization_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8>;

    /// The control of a row whose event runs.
    fn event_control(&mut self) -> Option<Control>;
    fn hide(&mut self, control: Control);
    fn checked(&mut self, control: Control) -> bool;
    fn set_checked(&mut self, control: Control, checked: bool);
    /// The check box's change, either way, fires `event`.
    fn set_toggle_event(&mut self, control: Control, event: DiplomacyEvent);
    /// The button's left click fires `event`.
    fn set_click_event(&mut self, control: Control, event: DiplomacyEvent);
    fn set_right_click_event(&mut self, control: Control, event: DiplomacyEvent);
    fn set_label(&mut self, control: Control, text: &[u8]);
    fn label_number(&mut self, control: Control) -> i32;
    fn tribute(&mut self, control: Control) -> i32;
    fn set_tribute(&mut self, control: Control, amount: i32);
    // The original draw calls remain observable for the replay. The iced view derives these decorations from the player
    // records each time it draws the dialog.
    fn status_icon(&mut self, _control: Control, _icon: (f32, f32)) {}
    fn background(&mut self, _control: Control, _colour: [f32; 3]) {}
    fn foreground(&mut self, _control: Control, _player: PlayerId, _button: bool) {}
    fn disable(&mut self, _control: Control) {}
    /// A resource string.
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8>;
    /// `amount` of `resource` given to `player` or taken from it, sent.
    fn change_resource(&mut self, player: PlayerId, resource: Resource, amount: u32, add: bool);
    /// The local player's stance towards `player`, sent.
    fn send_stance(&mut self, player: PlayerId, hostile: bool);
    /// Whether `player` gets the custom chat's messages, sent.
    fn send_custom_chat(&mut self, player: PlayerId, selected: bool);
    /// `EEMPayTribute` to player `to`: food, wood, gold, stone, iron (the message's argument order).
    fn pay_tribute(&mut self, to: PlayerId, amounts: [u32; 5]);
    /// port: the AIs a computer's menu offers (crate::computer_menu; none: the dialog offers no change of AI)
    fn computer_ais(&mut self) -> Vec<crate::computer_menu::ComputerAi> {
        Vec::new()
    }
    /// port: the game's Lock Difficulty holds (crate::computer_menu::difficulty_locked): the dialog offers no change
    fn difficulty_locked(&mut self, _sim_world: &ee_sim::World) -> bool {
        false
    }
}

/// A float's truncation as x64's `cvttss2si` (the original's `(long)` casts): out of range or NaN gives `i32::MIN`.
fn truncate(value: f32) -> i32 {
    if value.is_nan() || value >= 2147483648.0 || value < -2147483648.0 {
        i32::MIN
    } else {
        value as i32
    }
}
fn current<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
    let player = h.current_player(sim_world)?;
    h.player(player, sim_world)
}
/// The row of player `player` (the current player `local` has none).
fn row_of(player: PlayerId, local: PlayerId) -> u32 {
    let skipped = if player > local { 2 } else { 1 };
    player.index() as u32 - skipped
}

/// The status icon's texture columns: defeated, observing, playing (and, for a row's human without a slot, gone).
const ICON_DEFEATED: (f32, f32) = (0.5859375, 0.7734375);
const ICON_GONE: (f32, f32) = (0.1953125, 0.3828125);
const ICON_OBSERVER: (f32, f32) = (0.390625, 0.578125);
const ICON_PLAYING: (f32, f32) = (0.0, 0.1875);
const HUMAN_COLOUR: [f32; 3] = [0.667, 0.616, 0.0];
const COMPUTER_COLOUR: [f32; 3] = [0.85, 0.85, 0.85];

/// `EEUIEDSOpen`: the current player's icon, name, civilization and resources, OK, Clear and Cancel's events, then a
/// row per other player (empty rows past the last; a row hidden for no player, an observer, a human without a slot
/// and a defeated player): icon, custom chat box, name, civilization, stance, allied box (disabled with the teams
/// locked), five tribute buttons at 0.
fn open<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let Some(current) = h.current_player(sim_world) else { return };
    let Some(local) = h.player(current, sim_world) else { return };
    let friend = h.string(string_ids::IDS_FRIENDLY, sim_world);
    let enemy = h.string(string_ids::IDS_HOSTILE, sim_world);
    let icon = if local.game_result == 2 {
        ICON_DEFEATED
    } else if local.observer {
        ICON_OBSERVER
    } else {
        ICON_PLAYING
    };
    h.status_icon(Control::Status, icon);
    h.background(Control::Status, HUMAN_COLOUR);
    let name = h.player_name(current, sim_world);
    h.set_label(Control::Name, &name);
    h.foreground(Control::Name, current, false);
    let civilization = h.civilization_name(current, sim_world);
    h.set_label(Control::Civilization, &civilization);
    h.foreground(Control::Civilization, current, false);
    for (resource, amount) in Resource::ALL.into_iter().zip(local.resources) {
        let control = Control::Amount(resource);
        h.set_label(control, amount.to_string().as_bytes());
        h.foreground(control, current, false);
    }
    h.set_click_event(Control::Ok, DiplomacyEvent::Accept);
    h.set_click_event(Control::Clear, DiplomacyEvent::Clear);
    h.set_click_event(Control::Cancel, DiplomacyEvent::Cancel);
    let mut opponents = opponents(h.player_count(sim_world), local.player_id);
    for row in 0..ROWS {
        let other = opponents.next().and_then(|player| Some((player, h.player(player, sim_world)?)));
        let hide = match &other {
            None => true,
            Some((_, p)) => p.observer || (p.human && !p.has_slot) || p.game_result == 2,
        };
        match &other {
            None => h.hide(Control::Row(row, Cell::Status)),
            Some((_, p)) => {
                let control = Control::Row(row, Cell::Status);
                let icon = if p.game_result == 2 {
                    h.background(control, if p.human { HUMAN_COLOUR } else { COMPUTER_COLOUR });
                    ICON_DEFEATED
                } else if p.human {
                    let icon = if !p.has_slot {
                        ICON_GONE
                    } else if p.observer {
                        ICON_OBSERVER
                    } else {
                        ICON_PLAYING
                    };
                    h.background(control, HUMAN_COLOUR);
                    icon
                } else {
                    h.background(control, COMPUTER_COLOUR);
                    ICON_PLAYING
                };
                h.status_icon(control, icon);
            }
        }
        let hide_or_colour = |h: &mut H, control: Control, button: bool| match other {
            Some((player, _)) if !hide => h.foreground(control, player, button),
            _ => h.hide(control),
        };
        // the custom chat box
        let control = Control::Row(row, Cell::CustomChat);
        let chat = other.is_some_and(|(player, _)| local.send_chat[player.index()]);
        h.set_checked(control, chat);
        if hide {
            h.hide(control);
        }
        h.set_toggle_event(control, DiplomacyEvent::CustomChat);
        // the name, the civilization, the stance
        let control = Control::Row(row, Cell::Name);
        let name = other.map_or_else(Vec::new, |(player, _)| h.player_name(player, sim_world));
        h.set_label(control, &name);
        hide_or_colour(h, control, false);
        let control = Control::Row(row, Cell::Civilization);
        let civilization = other.map_or_else(Vec::new, |(player, _)| h.civilization_name(player, sim_world));
        h.set_label(control, &civilization);
        hide_or_colour(h, control, false);
        let control = Control::Row(row, Cell::Stance);
        let stance: &[u8] = match &other {
            None => b"",
            Some((_, p)) if p.enemies[local.player_id.index()] == 0 => &friend,
            Some(_) => &enemy,
        };
        h.set_label(control, stance);
        hide_or_colour(h, control, false);
        // the allied box
        let control = Control::Row(row, Cell::Allied);
        let allied = other.is_some_and(|(player, _)| local.enemies[player.index()] == 0);
        h.set_checked(control, allied);
        if hide {
            h.hide(control);
        }
        if !h.teams_locked(sim_world) {
            h.set_toggle_event(control, DiplomacyEvent::Allied);
        } else {
            h.disable(control);
        }
        // the five tribute buttons
        for resource in Resource::ALL {
            let control = Control::Row(row, Cell::Tribute(resource));
            h.set_tribute(control, 0);
            hide_or_colour(h, control, true);
            h.set_click_event(control, DiplomacyEvent::TributeRaise);
            h.set_right_click_event(control, DiplomacyEvent::TributeLower);
        }
    }
}

/// `GetTributeLimit`: how much more of a resource the player can give, the fee added.
fn tribute_limit<H: DiplomacyHost + ?Sized>(h: &mut H, resource: Resource, fee: f32) -> i32 {
    let available = h.label_number(Control::Amount(resource));
    truncate((available as f32 + 0.0001) / (fee + 1.0001))
}

/// `AddTribute`: an amount (negative: removed) added to the player's shown resource, and that change posted.
fn add_tribute<H: DiplomacyHost + ?Sized>(h: &mut H, resource: Resource, amount: i32, sim_world: &mut ee_sim::World) {
    if !h.has_player(sim_world) {
        return;
    }
    let control = Control::Amount(resource);
    let value = h.label_number(control);
    h.set_label(control, value.wrapping_add(amount).to_string().as_bytes());
    let Some(player) = current(h, sim_world) else { return };
    let magnitude = if amount > 0 { amount } else { amount.wrapping_neg() };
    h.change_resource(player.player_id, resource, magnitude as u32, amount > 0);
}

/// `RefundTributes`: the resources held in every row's tribute buttons, each with its fee, given back.
fn refund<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let Some(player) = current(h, sim_world) else { return };
    let local = player.player_id;
    let mut sums = [0i32; 5];
    for opponent in opponents(h.player_count(sim_world), local) {
        let row = row_of(opponent, local);
        for (resource, sum) in Resource::ALL.into_iter().zip(&mut sums) {
            *sum = sum.wrapping_add(h.tribute(Control::Row(row, Cell::Tribute(resource))));
        }
    }
    for (resource, sum) in Resource::ALL.into_iter().zip(sums) {
        if sum > 0 {
            let fee = current(h, sim_world).map_or(0.0, |p| p.tribute_fee);
            add_tribute(h, resource, truncate(fee * sum as f32).wrapping_add(sum), sim_world);
        }
    }
}

/// `EEUIEDSTributeLClick` / `RClick`: a tribute raised by 100 (500 with Shift), capped at 99999 and what the player
/// can afford, or lowered as much down to 0; the difference (with the fee) taken from or given back to the player.
fn tribute_click<H: DiplomacyHost + ?Sized>(h: &mut H, raise: bool, sim_world: &mut ee_sim::World) {
    let step: i32 = if h.shift_down() { 500 } else { 100 };
    let Some(control @ Control::Row(_, Cell::Tribute(resource))) = h.event_control() else { return };
    let old = h.tribute(control);
    let amount = if raise {
        let fee = current(h, sim_world).map_or(0.0, |p| p.tribute_fee);
        let limit = tribute_limit(h, resource, fee).wrapping_add(old);
        limit.min(99999.min(old.wrapping_add(step)))
    } else {
        let lowered = old.wrapping_sub(step);
        if lowered < 0 {
            0
        } else {
            lowered
        }
    };
    h.set_tribute(control, amount);
    if old == amount {
        return;
    }
    let fee = current(h, sim_world).map_or(0.0, |p| p.tribute_fee);
    let change = old.wrapping_sub(amount);
    add_tribute(h, resource, truncate((change as f32 + 0.0001) * (fee + 1.0001)), sim_world);
}

/// `EEUIEDSOKButton`: per other player its tribute, its stance (unless the teams are locked) and its custom chat
/// choice posted where they changed; the form closed.
fn ok<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let Some(player) = current(h, sim_world) else { return };
    let local = player.player_id;
    for opponent in opponents(h.player_count(sim_world), local) {
        let row = row_of(opponent, local);
        let custom = h.checked(Control::Row(row, Cell::CustomChat));
        let allied = h.checked(Control::Row(row, Cell::Allied));
        let mut amounts = [0u32; 5];
        for (resource, amount) in Resource::ALL.into_iter().zip(&mut amounts) {
            *amount = h.tribute(Control::Row(row, Cell::Tribute(resource))) as u32;
        }
        let [food, wood, stone, gold, iron] = amounts;
        if amounts.iter().any(|&a| a > 0) {
            h.pay_tribute(opponent, [food, wood, gold, stone, iron]);
        }
        let player = current(h, sim_world).unwrap_or(player);
        if !h.teams_locked(sim_world) && allied != (player.enemies[opponent.index()] == 0) {
            h.send_stance(opponent, !allied);
        }
        if custom != player.send_chat[opponent.index()] {
            h.send_custom_chat(opponent, custom);
        }
    }
    h.close_screen();
}

/// `EEUIEDSClearTribute`: the pending tributes given back, every tribute button at 0.
fn clear<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    refund(h, sim_world);
    for row in 0..ROWS {
        for resource in Resource::ALL {
            h.set_tribute(Control::Row(row, Cell::Tribute(resource)), 0);
        }
    }
}

/// One of the diplomacy form's events.
pub fn dispatch<H: DiplomacyHost + ?Sized>(h: &mut H, event: DiplomacyEvent, sim_world: &mut ee_sim::World) {
    match event {
        DiplomacyEvent::Open => open(h, sim_world),
        DiplomacyEvent::Allied | DiplomacyEvent::CustomChat => {}
        DiplomacyEvent::TributeRaise => tribute_click(h, true, sim_world),
        DiplomacyEvent::TributeLower => tribute_click(h, false, sim_world),
        DiplomacyEvent::Accept => ok(h, sim_world),
        DiplomacyEvent::Clear => clear(h, sim_world),
        DiplomacyEvent::Cancel => {
            if h.has_player(sim_world) {
                refund(h, sim_world);
                h.close_screen();
            }
        }
    }
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tribute_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_resources() {
        // the rows skip the current player's: player 1's is the first when the current one is 3, player 4's the third
        let player = |slot| PlayerId::new(slot).unwrap();
        assert_eq!(row_of(player(1), player(3)), 0);
        assert_eq!(row_of(player(4), player(3)), 2);
        assert_eq!(opponents(5, player(3)).collect::<Vec<_>>(), [1, 2, 4].map(player));
        assert_eq!(opponents(0, player(3)).count(), 0);
        assert_eq!(Control::in_rows(19 + 6), Some(Control::Row(0, Cell::Tribute(Resource::Food))));
        assert_eq!(Control::in_rows(41 + 10), Some(Control::Row(2, Cell::Tribute(Resource::Iron))));
        assert_eq!(Control::in_rows(41 + 5), Some(Control::Row(2, Cell::Allied)));
        assert_eq!([18, 184].map(Control::in_rows), [None, None]);
        assert!((19..184).all(|number| Control::in_rows(number).unwrap().number() == number));
        assert_eq!([Control::Ok, Control::Clear, Control::Cancel].map(Control::number), [184, 185, 186]);
        assert_eq!(Resource::ALL.map(|r| Control::Amount(r).number()), [14, 15, 16, 17, 18]);
        assert_eq!(truncate(3.0e9), i32::MIN);
        assert_eq!(truncate(-7.9), -7);
    }
}
