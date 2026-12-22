//! In-game chat and log controllers. Numeric events enter at dispatch.

use ee_sim::World;

use crate::iced_ui::{chat_input::Recipient, nav::HotKey};

// ---- the events (EEScreenEvent::mEvent)

/// The chat form's open and close events and its mouse press outside (`EECreateFormEvent`).
pub const EE_SCREENS_CH_OPEN: u32 = 0x1201;
pub const EE_SCREENS_CH_CLOSE: u32 = 0x1202;
pub const EE_SCREENS_CH_CANCEL: u32 = 0x1203;
/// Enter (the hot key and the edit box's Enter): the line sent.
pub const EE_SCREENS_CH_SEND: u32 = 0x1204;
/// The form's keyboard event: the edit box takes the keyboard.
pub const EE_SCREENS_CH_KEYBOARD_FOCUS: u32 = 0x1205;
/// The recipients' radio buttons (`EEUIECEChangeSendMessageType(0..3)`).
pub const EE_SCREENS_CH_SEND_TYPE_ALL: u32 = 0x1206;
pub const EE_SCREENS_CH_SEND_TYPE_ALLIES: u32 = 0x1207;
pub const EE_SCREENS_CH_SEND_TYPE_ENEMIES: u32 = 0x1208;
pub const EE_SCREENS_CH_SEND_TYPE_CUSTOM: u32 = 0x1209;
pub const EE_SCREENS_CH_ESCAPE: u32 = 0x120a;
/// Tab and Shift+Tab (`EEUIECEChangeUserChatType(false / true)`).
pub const EE_SCREENS_CH_NEXT_TYPE: u32 = 0x120b;
pub const EE_SCREENS_CH_PREVIOUS_TYPE: u32 = 0x120c;
/// The chat log form's open event, its posted close and its mouse press outside.
pub const EE_SCREENS_CL_OPEN: u32 = 0x1d01;
pub const EE_SCREENS_CL_CLOSE: u32 = 0x1d02;
pub const EE_SCREENS_CL_MOUSE_PRESSED: u32 = 0x1d03;

pub fn is_chat_event(event: u32) -> bool {
    (EE_SCREENS_CH_OPEN..=EE_SCREENS_CH_PREVIOUS_TYPE).contains(&event)
        || (EE_SCREENS_CL_OPEN..=EE_SCREENS_CL_MOUSE_PRESSED).contains(&event)
}

// ---- the numbers of the screens' shared view and of the replays

pub const EE_SCREENS_GAME_CH_OBSERVER: u32 = 0x243; // -> the current player observes
pub const EE_SCREENS_GAME_CH_PLAYER_TYPE: u32 = 0x244; // -> the current player's chat type
#[cfg(test)]
pub const EE_SCREENS_OP_CH_MOUSE_INSIDE: u32 = 0x24a; // -> the form's rectangle holds its mouse location
pub const EE_SCREENS_GAME_CH_CHEATS: u32 = 0x24b; // -> gWorld's cheats enabled
pub const EE_SCREENS_GAME_CL_COUNT: u32 = 0x24d; // -> the chat log's entries
#[cfg(test)]
pub const EE_SCREENS_GAME_CL_UNPAUSE: u32 = 0x250; // gWorld.UnpauseGame()
/// Texts.
pub const EE_SCREENS_TEXT_CL_NAME: u32 = 0x77; // (i) entry i's sender
pub const EE_SCREENS_TEXT_CL_TEXT: u32 = 0x78; // (i) entry i's text
pub const EE_SCREENS_TEXT_CL_PLAYER: u32 = 0x79; // the current player's name

const IDS_NO_CHAT_MESSAGES: u32 = 31707;

impl Recipient {
    /// The number the player's chat type has in the game and in its message.
    pub(crate) const fn chat_type(self) -> u32 {
        match self {
            Recipient::All => 0,
            Recipient::Allies => 1,
            Recipient::Enemies => 2,
            Recipient::Custom => 3,
        }
    }
}

/// The recipients in the order of their chat types.
const BY_CHAT_TYPE: [Recipient; 4] = [Recipient::All, Recipient::Allies, Recipient::Enemies, Recipient::Custom];

/// What the chat's input shows. Texts are the game's UTF-8 bytes.
pub(crate) trait ChatInputView {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    /// The typed line.
    fn typed(&mut self) -> Vec<u8>;
    /// The current player observes.
    fn observer(&mut self, world: &World) -> bool;
    fn checked(&mut self, recipient: Recipient) -> bool;
}

/// What the chat's input asks of its screen and of the game.
pub(crate) trait ChatInputHost: ChatInputView {
    /// Enter, in the edit box or not, fires `event`.
    fn send_on_enter(&mut self, event: u32);
    fn add_hot_key(&mut self, key: HotKey);
    fn clear_hot_keys(&mut self);
    /// The recipient's radio button checked; its event fires when it was not.
    fn check(&mut self, recipient: Recipient);
    fn on_check(&mut self, recipient: Recipient, event: u32);
    fn hide(&mut self, recipient: Recipient);
    fn focus_edit_box(&mut self);
    /// The event of the keyboard's capture by the form.
    fn on_keyboard(&mut self, event: u32);
    fn keyboard_captured(&mut self) -> bool;
    fn set_tab_stop(&mut self, stop: u32);
    fn mouse_inside(&mut self) -> bool;
    /// The main game form closed: the result.
    fn close(&mut self) -> i32;

    fn has_player(&mut self, world: &World) -> bool;
    /// The number of the player's recipients ([`Recipient::chat_type`]).
    fn chat_type(&mut self, world: &World) -> u32;
    fn send_recipient(&mut self, recipient: Recipient);
    fn cheats_enabled(&mut self, world: &World) -> bool;
    /// The cheat of the line, if it is one, sent.
    fn send_cheat(&mut self, line: &[u8], world: &mut World);
    fn send_chat(&mut self, line: &[u8]);
}

/// A chat log entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChatEntry {
    /// Empty: the game's.
    pub(crate) sender: Vec<u8>,
    pub(crate) text: Vec<u8>,
}

/// What the chat log asks of its screen and of the game.
pub(crate) trait ChatLogHost {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    fn entries(&mut self, world: &World) -> Vec<ChatEntry>;
    /// The current player's name.
    fn player_name(&mut self, world: &mut World) -> Vec<u8>;
    /// The lines cleared, the next ones to the left.
    fn start(&mut self);
    fn center(&mut self);
    fn append(&mut self, line: &[u8]);
    fn scroll_to_end(&mut self);
    fn mouse_inside(&mut self) -> bool;
    fn pop(&mut self, world: &mut World);
    fn post_event(&mut self, event: u32);
    fn pause(&mut self);
    fn unpause(&mut self);
}

/// `EEUIECEOpenChat`: Enter sends, Escape closes, Tab and Shift+Tab cycle the recipients; the player's chat type
/// checked (all, the others hidden, for an observer); the edit box focused; the radios' and the keyboard's events.
fn open(h: &mut impl ChatInputHost, world: &World) {
    h.send_on_enter(EE_SCREENS_CH_SEND);
    for (key, modifier, event) in [
        (HotKey::KEY_ESCAPE, HotKey::NO_MODIFIER, EE_SCREENS_CH_ESCAPE),
        (HotKey::KEY_TAB, HotKey::NO_MODIFIER, EE_SCREENS_CH_NEXT_TYPE),
        (HotKey::KEY_TAB, HotKey::KEY_SHIFT, EE_SCREENS_CH_PREVIOUS_TYPE),
    ] {
        h.add_hot_key(HotKey { key, modifier, event });
    }
    if h.has_player(world) {
        if h.observer(world) {
            h.check(Recipient::All);
            for recipient in BY_CHAT_TYPE {
                h.hide(recipient);
            }
        } else {
            let chat_type = h.chat_type(world);
            if let Some(recipient) = BY_CHAT_TYPE.into_iter().find(|r| r.chat_type() == chat_type) {
                h.check(recipient);
            }
        }
    }
    h.focus_edit_box();
    for recipient in BY_CHAT_TYPE {
        h.on_check(recipient, recipient.event());
    }
    h.on_keyboard(EE_SCREENS_CH_KEYBOARD_FOCUS);
}

/// `EEUIECEChangeUserChatType`: the next recipients (all, enemies, custom, allies) or the previous.
fn cycle(h: &mut impl ChatInputHost, backwards: bool) {
    let next = |r: Recipient| match (r, backwards) {
        (Recipient::All, true) => Recipient::Allies,
        (Recipient::Allies, true) => Recipient::Custom,
        (Recipient::Enemies, true) => Recipient::All,
        (Recipient::Custom, true) => Recipient::Enemies,
        (Recipient::All, false) => Recipient::Enemies,
        (Recipient::Allies, false) => Recipient::All,
        (Recipient::Enemies, false) => Recipient::Custom,
        (Recipient::Custom, false) => Recipient::Allies,
    };
    // (the first checked one moves)
    if let Some(checked) = BY_CHAT_TYPE.into_iter().find(|&recipient| h.checked(recipient)) {
        h.check(next(checked));
    }
}

/// `EEUIECLEOpenChatLog`: the game paused, the log's lines ("<name>" ours, "[name]" others', "-" the game's) or a
/// centred "no chat messages", scrolled to the end.
fn open_log(h: &mut impl ChatLogHost, world: &mut World) {
    h.pause();
    h.start();
    let entries = h.entries(world);
    for ChatEntry { sender, text } in &entries {
        let mut line: Vec<u8> = if sender.is_empty() {
            b"  - ".to_vec()
        } else if *sender == h.player_name(world) {
            [b"  <".as_slice(), sender, b"> "].concat()
        } else {
            [b"  [".as_slice(), sender, b"] "].concat()
        };
        line.extend_from_slice(text);
        line.push(b'\n');
        h.append(&line);
    }
    if entries.is_empty() {
        h.center();
        let mut text = h.string(IDS_NO_CHAT_MESSAGES, world);
        text.push(b'\n');
        h.append(&text);
    }
    h.scroll_to_end();
}

/// One of the chat forms' events; `None` for another form's, else its `ProcessEvent` result.
pub(crate) fn dispatch<H: ChatInputHost + ChatLogHost>(h: &mut H, event: u32, world: &mut World) -> Option<i32> {
    if !is_chat_event(event) {
        return None;
    }
    input_event(h, event, world).or_else(|| log_event(h, event, world))
}

/// An event of the chat's input and its result; `None` for another form's.
pub(crate) fn input_event(h: &mut impl ChatInputHost, event: u32, world: &mut World) -> Option<i32> {
    let recipient = BY_CHAT_TYPE.into_iter().find(|recipient| recipient.event() == event);
    match event {
        EE_SCREENS_CH_OPEN => open(h, world),
        EE_SCREENS_CH_CLOSE => h.clear_hot_keys(),
        EE_SCREENS_CH_CANCEL => {
            if !h.mouse_inside() {
                return Some(h.close());
            }
        }
        EE_SCREENS_CH_SEND => {
            let text = h.typed();
            if let Some(note) = text.strip_prefix(b"/note ") {
                crate::game_log::playtest_note(world, note);
            } else if !text.is_empty() {
                if h.cheats_enabled(world) {
                    h.send_cheat(&text, world);
                }
                h.send_chat(&text);
            }
            return Some(h.close());
        }
        EE_SCREENS_CH_KEYBOARD_FOCUS => {
            if !h.keyboard_captured() {
                h.set_tab_stop(1);
            }
        }
        EE_SCREENS_CH_ESCAPE => return Some(h.close()),
        EE_SCREENS_CH_NEXT_TYPE => cycle(h, false),
        EE_SCREENS_CH_PREVIOUS_TYPE => cycle(h, true),
        _ => h.send_recipient(recipient?),
    }
    Some(0)
}

/// An event of the chat log and its result; `None` for another form's.
pub(crate) fn log_event(h: &mut impl ChatLogHost, event: u32, world: &mut World) -> Option<i32> {
    match event {
        EE_SCREENS_CL_OPEN => open_log(h, world),
        EE_SCREENS_CL_CLOSE => {
            h.unpause();
            h.pop(world);
        }
        EE_SCREENS_CL_MOUSE_PRESSED => {
            if !h.mouse_inside() {
                h.post_event(EE_SCREENS_CL_CLOSE);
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
        assert!(is_chat_event(EE_SCREENS_CH_OPEN) && is_chat_event(EE_SCREENS_CH_PREVIOUS_TYPE));
        assert!(is_chat_event(EE_SCREENS_CL_OPEN) && is_chat_event(EE_SCREENS_CL_MOUSE_PRESSED));
        assert!(!is_chat_event(0x1200) && !is_chat_event(0x120d) && !is_chat_event(0x1d04));
    }
}
