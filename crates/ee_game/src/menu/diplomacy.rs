//! The diplomacy form (form 27) whole: the original `EEUIEDiplomacyEvents.cpp` (its open event, the tribute buttons'
//! left and right clicks, OK, Clear Tributes, Cancel and the check boxes' empty events; the tribute helpers
//! `GetTributeLimit`, `GetTributeResource`, `RefundTributes` and `AddTribute`) over [`DiplomacyHost`]. The iced model holds the pending
//! tributes as integers. It reads colours, status icons and team locks directly from player records.
//!
//! The form's controls: 11 the current player's status icon, 12 its name, 13 its civilization, 14..18 its food,
//! wood, stone, gold and iron; then 15 rows of 11 from 19 (the other players in slot order, the current one skipped):
//! the icon, the custom chat check box, the name, the civilization, the stance, the allied check box and the five
//! tribute buttons (food, wood, stone, gold, iron); 184 OK, 185 Clear Tributes, 186 Cancel.

// ---- the events (EEScreenEvent::mEvent)

/// The form's open event (`EECreateFormEvent`'s `kFormEventDSOpen`).
pub const EE_SCREENS_DS_OPEN: u32 = 0x1b01;
/// The allied and custom chat check boxes' events (empty: OK reads the boxes).
pub const EE_SCREENS_DS_ALLIED: u32 = 0x1b02;
pub const EE_SCREENS_DS_CUSTOM_CHAT: u32 = 0x1b03;
/// A tribute button's left click (raise) and right click (lower).
pub const EE_SCREENS_DS_TRIBUTE_RAISE: u32 = 0x1b04;
pub const EE_SCREENS_DS_TRIBUTE_LOWER: u32 = 0x1b05;
pub const EE_SCREENS_DS_OK: u32 = 0x1b06;
pub const EE_SCREENS_DS_CLEAR: u32 = 0x1b07;
pub const EE_SCREENS_DS_CANCEL: u32 = 0x1b08;

pub fn is_diplomacy_event(event: u32) -> bool {
    (EE_SCREENS_DS_OPEN..=EE_SCREENS_DS_CANCEL).contains(&event)
}

// The numbers of the shared view's reads (`ui_host::game_view`).

pub const EE_SCREENS_GAME_DS_PLAYERS: u32 = 0x270; // -> gWorld.GetNumPlayers()
pub const EE_SCREENS_GAME_DS_CURRENT: u32 = 0x271; // -> gWorld.mCurrentPlayer
pub const EE_SCREENS_GAME_DS_TEAMS_LOCKED: u32 = 0x272; // -> gWorld.GetTeamsLocked()
pub const EE_SCREENS_TEXT_DS_NAME: u32 = 0x7b; // (player) its name
pub const EE_SCREENS_TEXT_DS_CIVILIZATION: u32 = 0x7c; // (player) its civilization's name

/// A player as the diplomacy form reads it (`ee_screenscpp_diplomacy_player`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensDiplomacyPlayer {
    pub player_id: u32,
    pub game_result: u32,
    pub observer: bool,
    pub human: bool,
    pub slot: u8,
    /// `GetResource(kResourceFood..kResourceIron)`.
    pub resources: [i32; 5],
    pub enemies: [u32; 17],
    pub send_chat: [bool; 17],
    pub tribute_fee: f32,
    /// port: a computer's AI (its lobby engine choice) and difficulty (its own, else the game's); None for a human
    pub computer: Option<crate::computer_menu::ComputerChoice>,
}

// the controls (ee/EEUIManager.h) and strings
const DS_STATUS: u32 = 11;
const DS_FIRST_ROW: u32 = 19;
const DS_LAST_ROW_CONTROL: u32 = 183;
const DS_OK: u32 = 184;
const DS_CLEAR: u32 = 185;
const DS_CANCEL: u32 = 186;
const IDS_FRIENDLY: u32 = 29513;
const IDS_HOSTILE: u32 = 29514;
const SLOT_NONE: u8 = 0xff;

/// What the diplomacy form reads and does.
pub trait DiplomacyHost {
    fn shift_down(&mut self) -> bool;
    fn close_screen(&mut self);

    fn player_count(&mut self, world: &ee_sim::World) -> u32;
    /// The local player's index.
    fn current_player(&mut self, world: &ee_sim::World) -> u32;
    fn has_player(&mut self, world: &ee_sim::World) -> bool;
    fn teams_locked(&mut self, world: &ee_sim::World) -> bool;
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool;
    fn is_server(&mut self, world: &ee_sim::World) -> bool;
    /// Player `index` of the world (`gWorld.GetPlayer`); `None` for an empty entry.
    fn player(&mut self, index: u32, sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer>;
    fn player_name(&mut self, index: u32, world: &mut ee_sim::World) -> Vec<u8>;
    fn civilization_name(&mut self, index: u32, world: &mut ee_sim::World) -> Vec<u8>;

    /// The control whose event runs.
    fn event_control(&mut self) -> u32;
    fn hide(&mut self, control: u32);
    fn checked(&mut self, control: u32) -> bool;
    fn set_checked(&mut self, control: u32, checked: bool);
    /// The check box's change, either way, fires `event`.
    fn set_toggle_event(&mut self, control: u32, event: u32);
    /// The button's left click fires `event`.
    fn set_click_event(&mut self, control: u32, event: u32);
    fn set_right_click_event(&mut self, control: u32, event: u32);
    fn set_label(&mut self, control: u32, text: &[u8]);
    fn label_number(&mut self, control: u32) -> i32;
    fn tribute(&mut self, control: u32) -> i32;
    fn set_tribute(&mut self, control: u32, amount: i32);
    // The original draw calls remain observable for the C++ replay. The iced view derives
    // these decorations from the player records each time it draws the dialog.
    fn status_icon(&mut self, _control: u32, _icon: (f32, f32)) {}
    fn background(&mut self, _control: u32, _colour: [f32; 3]) {}
    fn foreground(&mut self, _control: u32, _player: u32, _button: bool) {}
    fn disable(&mut self, _control: u32) {}
    /// A resource string.
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8>;
    /// `amount` of `resource` (2 food, 3 wood, 4 stone, 5 gold, 6 iron) given to `player` or taken from it, sent.
    fn change_resource(&mut self, player: u32, resource: u32, amount: u32, add: bool);
    /// The local player's stance towards `player`, sent.
    fn send_stance(&mut self, player: u32, hostile: bool);
    /// Whether `player` gets the custom chat's messages, sent.
    fn send_custom_chat(&mut self, player: u32, selected: bool);
    /// `EEMPayTribute` to player `to`: food, wood, gold, stone, iron (the message's argument order).
    fn pay_tribute(&mut self, to: u32, amounts: [u32; 5]);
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
    let index = h.current_player(sim_world);
    h.player(index, sim_world)
}
/// The first control of player `player`'s row (the current player `local` has none).
fn row_of(player: u32, local: u32) -> u32 {
    let base = player.wrapping_mul(11).wrapping_add(DS_FIRST_ROW);
    if player > local {
        base.wrapping_sub(22)
    } else {
        base.wrapping_sub(11)
    }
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
    let current_index = h.current_player(sim_world);
    let Some(local) = h.player(current_index, sim_world) else { return };
    let local_slot = local.player_id;
    let mut opponent: u32 = 1;
    let friend = h.string(IDS_FRIENDLY, sim_world);
    let enemy = h.string(IDS_HOSTILE, sim_world);
    let icon = if local.game_result == 2 {
        ICON_DEFEATED
    } else if local.observer {
        ICON_OBSERVER
    } else {
        ICON_PLAYING
    };
    h.status_icon(DS_STATUS, icon);
    h.background(DS_STATUS, HUMAN_COLOUR);
    let name = h.player_name(current_index, sim_world);
    h.set_label(DS_STATUS + 1, &name);
    h.foreground(DS_STATUS + 1, current_index, false);
    let civilization = h.civilization_name(current_index, sim_world);
    h.set_label(DS_STATUS + 2, &civilization);
    h.foreground(DS_STATUS + 2, current_index, false);
    for (k, amount) in local.resources.iter().enumerate() {
        let control = DS_STATUS + 3 + k as u32;
        h.set_label(control, amount.to_string().as_bytes());
        h.foreground(control, current_index, false);
    }
    h.set_click_event(DS_OK, EE_SCREENS_DS_OK);
    h.set_click_event(DS_CLEAR, EE_SCREENS_DS_CLEAR);
    h.set_click_event(DS_CANCEL, EE_SCREENS_DS_CANCEL);
    let mut index = DS_FIRST_ROW;
    if opponent == local_slot {
        opponent += 1;
    }
    while index <= DS_LAST_ROW_CONTROL {
        let other = if opponent < h.player_count(sim_world) { h.player(opponent, sim_world) } else { None };
        let hide = match &other {
            None => true,
            Some(p) => p.observer || (p.human && p.slot == SLOT_NONE) || p.game_result == 2,
        };
        match &other {
            None => h.hide(index),
            Some(p) => {
                let icon = if p.game_result == 2 {
                    h.background(index, if p.human { HUMAN_COLOUR } else { COMPUTER_COLOUR });
                    ICON_DEFEATED
                } else if p.human {
                    let icon = if p.slot == SLOT_NONE {
                        ICON_GONE
                    } else if p.observer {
                        ICON_OBSERVER
                    } else {
                        ICON_PLAYING
                    };
                    h.background(index, HUMAN_COLOUR);
                    icon
                } else {
                    h.background(index, COMPUTER_COLOUR);
                    ICON_PLAYING
                };
                h.status_icon(index, icon);
            }
        }
        let hide_or_colour = |h: &mut H, control: u32, button: bool| {
            if hide {
                h.hide(control);
            } else {
                h.foreground(control, opponent, button);
            }
        };
        // the custom chat box
        index += 1;
        let chat = other.is_some() && local.send_chat[opponent as usize];
        h.set_checked(index, chat);
        if hide {
            h.hide(index);
        }
        h.set_toggle_event(index, EE_SCREENS_DS_CUSTOM_CHAT);
        // the name, the civilization, the stance
        index += 1;
        let name = if other.is_some() { h.player_name(opponent, sim_world) } else { Vec::new() };
        h.set_label(index, &name);
        hide_or_colour(h, index, false);
        index += 1;
        let civilization = if other.is_some() { h.civilization_name(opponent, sim_world) } else { Vec::new() };
        h.set_label(index, &civilization);
        hide_or_colour(h, index, false);
        index += 1;
        let stance: &[u8] = match &other {
            None => b"",
            Some(p) if p.enemies[local.player_id as usize] == 0 => &friend,
            Some(_) => &enemy,
        };
        h.set_label(index, stance);
        hide_or_colour(h, index, false);
        // the allied box
        index += 1;
        let allied = other.is_some() && local.enemies[opponent as usize] == 0;
        h.set_checked(index, allied);
        if hide {
            h.hide(index);
        }
        if !h.teams_locked(sim_world) {
            h.set_toggle_event(index, EE_SCREENS_DS_ALLIED);
        } else {
            h.disable(index);
        }
        // the five tribute buttons
        for _ in 0..5 {
            index += 1;
            h.set_tribute(index, 0);
            hide_or_colour(h, index, true);
            h.set_click_event(index, EE_SCREENS_DS_TRIBUTE_RAISE);
            h.set_right_click_event(index, EE_SCREENS_DS_TRIBUTE_LOWER);
        }
        index += 1;
        opponent += 1;
        if opponent == local_slot {
            opponent += 1;
        }
    }
}

/// `GetTributeLimit`: how much more of a tribute button's resource the player can give, the fee added.
fn tribute_limit<H: DiplomacyHost + ?Sized>(h: &mut H, control: u32, fee: f32) -> i32 {
    let label = control.wrapping_sub(DS_FIRST_ROW) % 11 + 8;
    let available = h.label_number(label);
    truncate((available as f32 + 0.0001) / (fee + 1.0001))
}

/// `GetTributeResource`: a tribute button's resource (2 food, 3 wood, 4 stone, 5 gold, 6 iron; 0 for no button).
pub fn tribute_resource(control: u32) -> u32 {
    match (control.wrapping_sub(DS_FIRST_ROW) % 11).wrapping_sub(6) {
        k @ 0..=4 => 2 + k,
        _ => 0,
    }
}

/// `AddTribute`: an amount (negative: removed) added to the player's shown resource, and that change posted.
fn add_tribute<H: DiplomacyHost + ?Sized>(h: &mut H, resource: u32, amount: i32, sim_world: &mut ee_sim::World) {
    if !h.has_player(sim_world) {
        return;
    }
    let control = match resource {
        2..=6 => 12 + resource,
        _ => 13,
    };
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
    let mut i = 1;
    while i < h.player_count(sim_world) {
        if i != local {
            let first = row_of(i, local).wrapping_add(6);
            for (k, sum) in sums.iter_mut().enumerate() {
                *sum = sum.wrapping_add(h.tribute(first + k as u32));
            }
        }
        i += 1;
    }
    for (k, sum) in sums.into_iter().enumerate() {
        if sum > 0 {
            let fee = current(h, sim_world).map_or(0.0, |p| p.tribute_fee);
            add_tribute(h, 2 + k as u32, truncate(fee * sum as f32).wrapping_add(sum), sim_world);
        }
    }
}

/// `EEUIEDSTributeLClick` / `RClick`: a tribute raised by 100 (500 with Shift), capped at 99999 and what the player
/// can afford, or lowered as much down to 0; the difference (with the fee) taken from or given back to the player.
fn tribute_click<H: DiplomacyHost + ?Sized>(h: &mut H, raise: bool, sim_world: &mut ee_sim::World) {
    let step: i32 = if h.shift_down() { 500 } else { 100 };
    let control = h.event_control();
    let old = h.tribute(control);
    let amount = if raise {
        let fee = current(h, sim_world).map_or(0.0, |p| p.tribute_fee);
        let limit = tribute_limit(h, control, fee).wrapping_add(old);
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
    add_tribute(h, tribute_resource(control), truncate((change as f32 + 0.0001) * (fee + 1.0001)), sim_world);
}

/// `EEUIEDSOKButton`: per other player its tribute, its stance (unless the teams are locked) and its custom chat
/// choice posted where they changed; the form closed.
fn ok<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let Some(player) = current(h, sim_world) else { return };
    let local = player.player_id;
    let mut i = 1;
    while i < h.player_count(sim_world) {
        if i != local {
            let row = row_of(i, local);
            let custom = h.checked(row.wrapping_add(1));
            let allied = h.checked(row.wrapping_add(5));
            let mut amounts = [0u32; 5];
            for (k, amount) in amounts.iter_mut().enumerate() {
                *amount = h.tribute(row.wrapping_add(6 + k as u32)) as u32;
            }
            let [food, wood, stone, gold, iron] = amounts;
            if amounts.iter().any(|&a| a > 0) {
                h.pay_tribute(i, [food, wood, gold, stone, iron]);
            }
            let player = current(h, sim_world).unwrap_or(player);
            if !h.teams_locked(sim_world) && allied != (player.enemies[i as usize] == 0) {
                h.send_stance(i, !allied);
            }
            if custom != player.send_chat[i as usize] {
                h.send_custom_chat(i, custom);
            }
        }
        i += 1;
    }
    h.close_screen();
}

/// `EEUIEDSClearTribute`: the pending tributes given back, every tribute button at 0.
fn clear<H: DiplomacyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    refund(h, sim_world);
    let mut index = DS_FIRST_ROW;
    while index <= DS_LAST_ROW_CONTROL {
        for k in 6..=10 {
            h.set_tribute(index + k, 0);
        }
        index += 11;
    }
}

/// One of the diplomacy form's events; `None` for another form's, else its `ProcessEvent` result (always 0).
pub fn dispatch<H: DiplomacyHost + ?Sized>(h: &mut H, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    match event {
        EE_SCREENS_DS_OPEN => open(h, sim_world),
        EE_SCREENS_DS_ALLIED | EE_SCREENS_DS_CUSTOM_CHAT => {}
        EE_SCREENS_DS_TRIBUTE_RAISE => tribute_click(h, true, sim_world),
        EE_SCREENS_DS_TRIBUTE_LOWER => tribute_click(h, false, sim_world),
        EE_SCREENS_DS_OK => ok(h, sim_world),
        EE_SCREENS_DS_CLEAR => clear(h, sim_world),
        EE_SCREENS_DS_CANCEL => {
            if h.has_player(sim_world) {
                refund(h, sim_world);
                h.close_screen();
            }
        }
        _ => return None,
    }
    Some(0)
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(is_diplomacy_event(EE_SCREENS_DS_OPEN) && is_diplomacy_event(EE_SCREENS_DS_CANCEL));
        assert!(!is_diplomacy_event(0x1b00) && !is_diplomacy_event(0x1b09));
    }

    #[test]
    fn rows_and_resources() {
        // the rows skip the current player's: player 1's is the first when the current one is 3, player 4's the third
        assert_eq!(row_of(1, 3), 19);
        assert_eq!(row_of(4, 3), 41);
        assert_eq!(tribute_resource(19 + 6), 2);
        assert_eq!(tribute_resource(41 + 10), 6);
        assert_eq!(tribute_resource(41 + 5), 0);
        assert_eq!(truncate(3.0e9), i32::MIN);
        assert_eq!(truncate(-7.9), -7);
    }
}
