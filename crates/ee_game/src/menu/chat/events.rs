//! Form 18 and form 29 events, independent of the world host.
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
