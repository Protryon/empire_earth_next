//! The message boxes (the original's `EEUIFError`): what each kind shows, and which of the request's answers each
//! of its buttons gives. The navigation stack owns a box's [`model::Model`] until the box closes; iced draws it
//! (`iced_ui/modal_dialog.rs`).

pub(crate) mod model;
pub(crate) mod request;

use crate::iced_ui::modal_dialog::DialogMode;
use ee_base::string_ids;

/// The box to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// A message with OK, or with no button at all.
    Message { show_ok: bool },
    /// Yes and No.
    Question,
    /// Yes, No and Cancel.
    YesNoCancel,
    /// A line of text with OK; `masked` hides what is typed (a password).
    Prompt { masked: bool },
    /// A message with Cancel only.
    Cancel,
}

/// What a button gives to whoever asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reply {
    /// Nothing: the box only closes.
    None,
    /// The request's first answer.
    First,
    /// Its second answer.
    Second,
    /// The first answer's handler, with the edit box's line.
    EditText,
}

/// A shown button: its caption's string id and its reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Button {
    pub(crate) caption: u32,
    pub(crate) reply: Reply,
}

impl Display {
    pub(crate) fn mode(self) -> DialogMode {
        match self {
            Display::Message { show_ok } => DialogMode::Message { show_ok },
            Display::Question => DialogMode::Question,
            Display::YesNoCancel => DialogMode::YesNoCancel,
            Display::Prompt { .. } => DialogMode::Password,
            Display::Cancel => DialogMode::Cancel,
        }
    }

    /// The buttons shown, in control order: OK or Yes, No, Cancel.
    pub(crate) fn buttons(self) -> [Option<Button>; 3] {
        let button = |caption, reply| Some(Button { caption, reply });
        match self {
            Display::Message { show_ok: true } => [button(string_ids::IDS_LOBBY_OK, Reply::First), None, None],
            Display::Message { show_ok: false } => [None; 3],
            Display::Question => {
                [button(string_ids::IDS_YES, Reply::First), button(string_ids::IDS_NO, Reply::Second), None]
            }
            Display::YesNoCancel => [
                button(string_ids::IDS_YES, Reply::First),
                button(string_ids::IDS_NO, Reply::Second),
                button(string_ids::IDS_LOBBY_CANCEL, Reply::None),
            ],
            Display::Prompt { .. } => [button(string_ids::IDS_LOBBY_OK, Reply::EditText), None, None],
            Display::Cancel => [None, None, button(string_ids::IDS_LOBBY_CANCEL, Reply::First)],
        }
    }

    /// The button shown as `control` (`CTL_OK`, `CTL_NO` or `CTL_CANCEL`).
    pub(crate) fn button(self, control: u32) -> Option<Button> {
        let index = control.checked_sub(crate::iced_ui::modal_dialog::CTL_OK)?;
        self.buttons().get(index as usize).copied().flatten()
    }

    /// The reply of the `pressed` button; a box closed without one replies nothing.
    pub(crate) fn reply(self, pressed: Option<u32>) -> Reply {
        pressed.and_then(|control| self.button(control)).map_or(Reply::None, |button| button.reply)
    }
}

#[cfg(test)]
mod golden;
