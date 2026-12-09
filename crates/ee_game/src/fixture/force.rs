//! Forced views (TEST ONLY; the fixture's commands, on only with EE_TEST_UI): states the toolkit-vs-iced comparison
//! (tools/iced_compare.py) needs and the harness cannot reach in a short scripted run, put up through the game's own
//! calls so the toolkit (run A) and iced (run B) are given the same state.
//!
//! - `dialog <form> <kind>`: the game's message box (`EEUIFError`, `gUIManager->Display*`) of kind `kind`
//!   (`EE_SCREENS_DIALOG_*`: 0 message with OK, 1 Yes/No, 2 Yes/No/Cancel, 3 the password prompt, 4 Cancel only)
//!   over the top form, with [`DIALOG_TEXT`] and no callback: each of its buttons only closes it. The game shows each
//!   kind itself (a save over a file, the editor's unsaved changes, a protected saved game's password, a network
//!   wait); the command only opens them without their causes.
//!
//! The verdict is `dialog-shown` (poll.rs).

/// The forced box's message (the same in both runs).
pub const DIALOG_TEXT: &[u8] = b"Fixture dialog: the same message in both runs.";

/// `dialog`: the message box of `kind` (0..=4) over the top form -> false for another kind.
pub fn dialog(kind: u64) -> bool {
    if kind > u64::from(crate::screens::dialog::EE_SCREENS_DIALOG_CANCEL) {
        return false;
    }
    #[cfg(not(test))]
    crate::gamecpp::server_direct::error_display(
        crate::gamecpp::globals::get!(gUIManager).cast(),
        kind as u32,
        DIALOG_TEXT,
        core::ptr::null_mut(),
        None,
        None,
        true,
    );
    true
}

/// The message box's ui-state line, read from the toolkit's box (its controls' visibility, as the iced screen reads
/// it): `modal_dialog mode <message|question|yes_no_cancel|password|cancel>`.
pub fn modal_dialog_line(mode: crate::iced_ui::modal_dialog::DialogMode) -> String {
    use crate::iced_ui::modal_dialog::DialogMode;
    let name = match mode {
        DialogMode::Message { show_ok: true } => "message",
        DialogMode::Message { show_ok: false } => "message_no_ok",
        DialogMode::Question => "question",
        DialogMode::YesNoCancel => "yes_no_cancel",
        DialogMode::Password => "password",
        DialogMode::Cancel => "cancel",
    };
    format!("modal_dialog mode {name}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iced_ui::modal_dialog::DialogMode;

    #[test]
    fn only_the_five_kinds_are_shown() {
        assert!((0..=4).all(dialog));
        assert!(!dialog(5));
    }

    #[test]
    fn each_mode_has_its_line() {
        assert_eq!(modal_dialog_line(DialogMode::YesNoCancel), "modal_dialog mode yes_no_cancel\n");
        assert_eq!(modal_dialog_line(DialogMode::Message { show_ok: true }), "modal_dialog mode message\n");
        assert_eq!(modal_dialog_line(DialogMode::Cancel), "modal_dialog mode cancel\n");
    }
}
