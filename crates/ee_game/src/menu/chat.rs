//! In-game chat and log controllers.

use ee_sim::World;

use crate::iced_ui::{chat_input::Recipient, nav::HotKey};
use crate::menu::menu_event::screen_events;

screen_events! {
    /// The events of the chat's input.
    pub enum ChatEvent {
        /// The chat form's open and close events and its mouse press outside (`EECreateFormEvent`).
        Open = 0x1201,
        Close = 0x1202,
        Cancel = 0x1203,
        /// Enter (the hot key and the edit box's Enter): the line sent.
        Send = 0x1204,
        /// The form's keyboard event: the edit box takes the keyboard.
        KeyboardFocus = 0x1205,
        /// The recipients' radio buttons (`EEUIECEChangeSendMessageType(0..3)`).
        ToAll = 0x1206,
        ToAllies = 0x1207,
        ToEnemies = 0x1208,
        ToCustom = 0x1209,
        Escape = 0x120a,
        /// Tab and Shift+Tab (`EEUIECEChangeUserChatType(false / true)`).
        NextType = 0x120b,
        PreviousType = 0x120c,
    }
}
screen_events! {
    /// The events of the chat log.
    pub enum ChatLogEvent {
        Open = 0x1d01,
        Close = 0x1d02,
        MousePressed = 0x1d03,
    }
}

// ---- the numbers of the screens' shared view and of the replays

#[cfg(test)]
pub const EE_SCREENS_OP_CH_MOUSE_INSIDE: u32 = 0x24a; // -> the form's rectangle holds its mouse location
#[cfg(test)]
pub const EE_SCREENS_GAME_CL_UNPAUSE: u32 = 0x250; // gWorld.UnpauseGame()

const IDS_NO_CHAT_MESSAGES: u32 = 31707;

/// The longest chat line sent, in bytes: its message has to fit into a tick, and into a client's packet.
const LONGEST_LINE: usize = 400;

/// The start of a line that one message carries, whole characters only.
fn sent_part(line: &[u8]) -> &[u8] {
    let follows = |at: usize| line.get(at).is_some_and(|byte| byte & 0xc0 == 0x80);
    let mut end = line.len().min(LONGEST_LINE);
    while end > 0 && follows(end) {
        end -= 1;
    }
    &line[..end]
}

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
    fn send_on_enter(&mut self, event: ChatEvent);
    fn add_hot_key(&mut self, key: HotKey);
    fn clear_hot_keys(&mut self);
    /// The recipient's radio button checked; its event fires when it was not.
    fn check(&mut self, recipient: Recipient);
    fn on_check(&mut self, recipient: Recipient, event: ChatEvent);
    fn hide(&mut self, recipient: Recipient);
    fn focus_edit_box(&mut self);
    /// The event of the keyboard's capture by the form.
    fn on_keyboard(&mut self, event: ChatEvent);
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
    fn post_event(&mut self, event: ChatLogEvent);
    fn pause(&mut self);
    fn unpause(&mut self);
}

/// `EEUIECEOpenChat`: Enter sends, Escape closes, Tab and Shift+Tab cycle the recipients; the player's chat type
/// checked (all, the others hidden, for an observer); the edit box focused; the radios' and the keyboard's events.
fn open(h: &mut impl ChatInputHost, world: &World) {
    h.send_on_enter(ChatEvent::Send);
    for (key, modifier, event) in [
        (HotKey::KEY_ESCAPE, HotKey::NO_MODIFIER, ChatEvent::Escape),
        (HotKey::KEY_TAB, HotKey::NO_MODIFIER, ChatEvent::NextType),
        (HotKey::KEY_TAB, HotKey::KEY_SHIFT, ChatEvent::PreviousType),
    ] {
        h.add_hot_key(HotKey { key, modifier, event: event.into() });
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
    h.on_keyboard(ChatEvent::KeyboardFocus);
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

/// An event of the chat's input -> its result.
pub(crate) fn input_event(h: &mut impl ChatInputHost, event: ChatEvent, world: &mut World) -> i32 {
    match event {
        ChatEvent::Open => open(h, world),
        ChatEvent::Close => h.clear_hot_keys(),
        ChatEvent::Cancel => {
            if !h.mouse_inside() {
                return h.close();
            }
        }
        ChatEvent::Send => {
            let text = h.typed();
            if let Some(note) = text.strip_prefix(b"/note ") {
                crate::game_log::playtest_note(world, note);
            } else if !text.is_empty() {
                if h.cheats_enabled(world) {
                    h.send_cheat(&text, world);
                }
                h.send_chat(sent_part(&text));
            }
            return h.close();
        }
        ChatEvent::KeyboardFocus => {
            if !h.keyboard_captured() {
                h.set_tab_stop(1);
            }
        }
        ChatEvent::Escape => return h.close(),
        ChatEvent::NextType => cycle(h, false),
        ChatEvent::PreviousType => cycle(h, true),
        ChatEvent::ToAll => h.send_recipient(Recipient::All),
        ChatEvent::ToAllies => h.send_recipient(Recipient::Allies),
        ChatEvent::ToEnemies => h.send_recipient(Recipient::Enemies),
        ChatEvent::ToCustom => h.send_recipient(Recipient::Custom),
    }
    0
}

/// An event of the chat log.
pub(crate) fn log_event(h: &mut impl ChatLogHost, event: ChatLogEvent, world: &mut World) {
    match event {
        ChatLogEvent::Open => open_log(h, world),
        ChatLogEvent::Close => {
            h.unpause();
            h.pop(world);
        }
        ChatLogEvent::MousePressed => {
            if !h.mouse_inside() {
                h.post_event(ChatLogEvent::Close);
            }
        }
    }
}

#[cfg(test)]
mod golden;
