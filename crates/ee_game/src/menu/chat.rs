//! In-game chat and log controllers. Numeric events enter at dispatch.
//! Typed host requests carry only the arguments the operation consumes.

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

// ---- the host's ops (ee_screenscpp_call on the event's form)

pub const EE_SCREENS_GAME_CH_CHAT_TYPE: u32 = 0x240; // (type) EEMSelectPlayerChatType to the local input
pub const EE_SCREENS_OP_CH_SEND_KEYS: u32 = 0x241; // (code) Enter: a hot key object and the edit box's Enter trigger
pub const EE_SCREENS_OP_CH_HOT_KEY: u32 = 0x242; // (key, modifier, code) AddHotKey(key, modifier, none, none, ...)
pub const EE_SCREENS_GAME_CH_OBSERVER: u32 = 0x243; // -> the current player observes
pub const EE_SCREENS_GAME_CH_PLAYER_TYPE: u32 = 0x244; // -> the current player's chat type
pub const EE_SCREENS_OP_CH_TABBED_TO: u32 = 0x245; // (control) TabbedTo
pub const EE_SCREENS_OP_CH_KEYBOARD_EVENT: u32 = 0x246; // (code) SetFormKeyboardCapturedEvent
pub const EE_SCREENS_OP_CH_KEYBOARD_CAPTURED: u32 = 0x247; // -> GetIsKeyboardCaptured
pub const EE_SCREENS_OP_CH_TAB_STOP: u32 = 0x248; // (stop) SetTabStop
pub const EE_SCREENS_GAME_CH_CLOSE: u32 = 0x249; // -> CloseForm(the main game form)
#[cfg(test)]
pub const EE_SCREENS_OP_CH_MOUSE_INSIDE: u32 = 0x24a; // -> the form's rectangle holds its mouse location
pub const EE_SCREENS_GAME_CH_CHEATS: u32 = 0x24b; // -> gWorld's cheats enabled
pub const EE_SCREENS_GAME_CL_COUNT: u32 = 0x24d; // -> the chat log's entries
#[cfg(test)]
pub const EE_SCREENS_GAME_CL_UNPAUSE: u32 = 0x250; // gWorld.UnpauseGame()
/// Texts in (ee_screenscpp_text) and out (ee_screenscpp_put_text).
pub const EE_SCREENS_TEXT_CH_CHEAT: u32 = 0x75; // put: the cheat parser; its code (if any) to the local input
pub const EE_SCREENS_TEXT_CH_CHAT: u32 = 0x76; // put: EEMInGameChat to the local input
pub const EE_SCREENS_TEXT_CL_NAME: u32 = 0x77; // (i) entry i's sender
pub const EE_SCREENS_TEXT_CL_TEXT: u32 = 0x78; // (i) entry i's text
pub const EE_SCREENS_TEXT_CL_PLAYER: u32 = 0x79; // the current player's name

// the controls (ee/EEUIManager.h), triggers (lle/UIControl.h), keys (rust/base/lle_enums.h) and strings
const CH_EDIT: u32 = 1;
const CH_ALLY: u32 = 2;
const CH_ALL: u32 = 3;
const CH_ENEMY: u32 = 4;
const CH_CUSTOM: u32 = 5;
const CH_TRIGGER_CHECKED: u32 = 0x3e9;
const CH_HIDDEN: u32 = 0;
const KEY_ESCAPE: u32 = 0x01;
const KEY_TAB: u32 = 0x0f;
const KEY_NONE: u32 = 0x7fff;
const KEY_SHIFT: u32 = 0xe1;
const IDS_NO_CHAT_MESSAGES: u32 = 31707;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatOp {
    Recipient(u32),
    BindSend(u32),
    Hotkey(u32, u32, u32),
    HasPlayer,
    Observer,
    PlayerType,
    Check(u32),
    Checked(u32),
    Display(u32, u32),
    Focus(u32),
    OnTrigger(u32, u32, u32),
    BindFocus(u32),
    ClearHotkeys,
    MouseInside,
    CloseInput,
    Cheats,
    KeyboardCaptured,
    TabStop(u32),
    Pause,
    StartLog,
    LogCount,
    CenterLog,
    ScrollToEnd,
    Unpause,
    Pop,
    Post(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatText {
    Input,
    Player,
    Sender(u32),
    Message(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatOutput {
    Cheat,
    Chat,
    Log,
}

pub trait ChatHost {
    fn call(&mut self, request: ChatOp, world: &mut ee_sim::World) -> u32;
    fn text(&mut self, source: ChatText, world: &mut ee_sim::World) -> Vec<u8>;
    fn put_text(&mut self, destination: ChatOutput, text: &[u8], world: &mut ee_sim::World);
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8>;
}

fn checked<H: ChatHost + ?Sized>(h: &mut H, radio: u32, sim_world: &mut ee_sim::World) -> bool {
    h.call(ChatOp::Checked(radio), sim_world) != 0
}

/// `EEUIECEOpenChat`: Enter sends, Escape closes, Tab and Shift+Tab cycle the recipients; the player's chat type
/// checked (all, the others hidden, for an observer); the edit box focused; the radios' and the keyboard's events.
fn open<H: ChatHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.call(ChatOp::BindSend(EE_SCREENS_CH_SEND), sim_world);
    h.call(ChatOp::Hotkey(KEY_ESCAPE, KEY_NONE, EE_SCREENS_CH_ESCAPE), sim_world);
    h.call(ChatOp::Hotkey(KEY_TAB, KEY_NONE, EE_SCREENS_CH_NEXT_TYPE), sim_world);
    h.call(ChatOp::Hotkey(KEY_TAB, KEY_SHIFT, EE_SCREENS_CH_PREVIOUS_TYPE), sim_world);
    if h.call(ChatOp::HasPlayer, sim_world) != 0 {
        if h.call(ChatOp::Observer, sim_world) != 0 {
            h.call(ChatOp::Check(CH_ALL), sim_world);
            for radio in [CH_ALL, CH_ALLY, CH_ENEMY, CH_CUSTOM] {
                h.call(ChatOp::Display(radio, CH_HIDDEN), sim_world);
            }
        } else {
            let radio = match h.call(ChatOp::PlayerType, sim_world) {
                0 => Some(CH_ALL),
                1 => Some(CH_ALLY),
                2 => Some(CH_ENEMY),
                3 => Some(CH_CUSTOM),
                _ => None,
            };
            if let Some(radio) = radio {
                h.call(ChatOp::Check(radio), sim_world);
            }
        }
    }
    h.call(ChatOp::Focus(CH_EDIT), sim_world);
    for (radio, event) in [
        (CH_ALL, EE_SCREENS_CH_SEND_TYPE_ALL),
        (CH_ALLY, EE_SCREENS_CH_SEND_TYPE_ALLIES),
        (CH_ENEMY, EE_SCREENS_CH_SEND_TYPE_ENEMIES),
        (CH_CUSTOM, EE_SCREENS_CH_SEND_TYPE_CUSTOM),
    ] {
        h.call(ChatOp::OnTrigger(radio, CH_TRIGGER_CHECKED, event), sim_world);
    }
    h.call(ChatOp::BindFocus(EE_SCREENS_CH_KEYBOARD_FOCUS), sim_world);
}

/// `EEUIECEChangeUserChatType`: the next recipients (all, enemies, custom, allies) or the previous.
fn cycle<H: ChatHost + ?Sized>(h: &mut H, backwards: bool, sim_world: &mut ee_sim::World) {
    // (the original's tests in its order: all, allies, enemies, custom; the first checked one moves)
    let order = [CH_ALL, CH_ALLY, CH_ENEMY, CH_CUSTOM];
    let next = |r: u32| match (r, backwards) {
        (CH_ALL, true) => CH_ALLY,
        (CH_ALLY, true) => CH_CUSTOM,
        (CH_ENEMY, true) => CH_ALL,
        (_, true) => CH_ENEMY,
        (CH_ALL, false) => CH_ENEMY,
        (CH_ALLY, false) => CH_ALL,
        (CH_ENEMY, false) => CH_CUSTOM,
        (_, false) => CH_ALLY,
    };
    for r in order {
        if checked(h, r, sim_world) {
            h.call(ChatOp::Check(next(r)), sim_world);
            return;
        }
    }
}

/// `EEUIECLEOpenChatLog`: the game paused, the log's lines ("<name>" ours, "[name]" others', "-" the game's) or a
/// centred "no chat messages", scrolled to the end.
fn open_log<H: ChatHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.call(ChatOp::Pause, sim_world);
    h.call(ChatOp::StartLog, sim_world);
    let count = h.call(ChatOp::LogCount, sim_world);
    for i in 0..count {
        let name = h.text(ChatText::Sender(i), sim_world);
        let mut line: Vec<u8> = if name.is_empty() {
            b"  - ".to_vec()
        } else if name == h.text(ChatText::Player, sim_world) {
            [b"  <".as_slice(), &name, b"> "].concat()
        } else {
            [b"  [".as_slice(), &name, b"] "].concat()
        };
        line.extend_from_slice(&h.text(ChatText::Message(i), sim_world));
        line.push(b'\n');
        h.put_text(ChatOutput::Log, &line, sim_world);
    }
    if count == 0 {
        h.call(ChatOp::CenterLog, sim_world);
        let mut text = h.string(IDS_NO_CHAT_MESSAGES, sim_world);
        text.push(b'\n');
        h.put_text(ChatOutput::Log, &text, sim_world);
    }
    h.call(ChatOp::ScrollToEnd, sim_world);
}

/// One of the chat forms' events; `None` for another form's, else its `ProcessEvent` result.
pub fn dispatch<H: ChatHost + ?Sized>(h: &mut H, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !is_chat_event(event) {
        return None;
    }
    let mut result: i32 = 0;
    let signed = |v: u32| v as i32;
    match event {
        EE_SCREENS_CH_OPEN => open(h, sim_world),
        EE_SCREENS_CH_CLOSE => {
            h.call(ChatOp::ClearHotkeys, sim_world);
        }
        EE_SCREENS_CH_CANCEL => {
            if h.call(ChatOp::MouseInside, sim_world) == 0 {
                result = signed(h.call(ChatOp::CloseInput, sim_world));
            }
        }
        EE_SCREENS_CH_SEND => {
            let text = h.text(ChatText::Input, sim_world);
            if let Some(note) = text.strip_prefix(b"/note ") {
                crate::game_log::playtest_note(sim_world, note);
            } else if !text.is_empty() {
                if h.call(ChatOp::Cheats, sim_world) != 0 {
                    h.put_text(ChatOutput::Cheat, &text, sim_world);
                }
                h.put_text(ChatOutput::Chat, &text, sim_world);
            }
            result = signed(h.call(ChatOp::CloseInput, sim_world));
        }
        EE_SCREENS_CH_KEYBOARD_FOCUS => {
            if h.call(ChatOp::KeyboardCaptured, sim_world) == 0 {
                h.call(ChatOp::TabStop(1), sim_world);
            }
        }
        EE_SCREENS_CH_SEND_TYPE_ALL..=EE_SCREENS_CH_SEND_TYPE_CUSTOM => {
            h.call(ChatOp::Recipient(event - EE_SCREENS_CH_SEND_TYPE_ALL), sim_world);
        }
        EE_SCREENS_CH_ESCAPE => result = signed(h.call(ChatOp::CloseInput, sim_world)),
        EE_SCREENS_CH_NEXT_TYPE => cycle(h, false, sim_world),
        EE_SCREENS_CH_PREVIOUS_TYPE => cycle(h, true, sim_world),
        EE_SCREENS_CL_OPEN => open_log(h, sim_world),
        EE_SCREENS_CL_CLOSE => {
            h.call(ChatOp::Unpause, sim_world);
            h.call(ChatOp::Pop, sim_world);
        }
        EE_SCREENS_CL_MOUSE_PRESSED => {
            if h.call(ChatOp::MouseInside, sim_world) == 0 {
                h.call(ChatOp::Post(EE_SCREENS_CL_CLOSE), sim_world);
            }
        }
        _ => return None,
    }
    Some(result)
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
