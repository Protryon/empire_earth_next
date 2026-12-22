//! Each navigation entry owns a box's controls and request. The iced view supplies its layout.

use crate::iced_ui::modal_dialog::{Action, DialogMode, Snapshot, TextAlign};
use crate::menu::dialog::{
    request::{Answer, Request},
    Display,
};

pub(crate) struct Model {
    request: Request,
    pub(crate) snapshot: Snapshot,
    display: Display,
    /// The pressed button (`CTL_OK`, `CTL_NO` or `CTL_CANCEL`).
    pressed: Option<u32>,
}

impl Model {
    pub(crate) fn new(request: Request, display: Display, string: impl Fn(u32) -> String) -> Self {
        let [ok_label, no_label, cancel_label] =
            display.buttons().map(|button| button.map_or_else(String::new, |button| string(button.caption)));
        let snapshot = Snapshot {
            mode: display.mode(),
            message: String::from_utf8_lossy(&request.message).into_owned(),
            align: TextAlign::Center,
            ok_label,
            no_label,
            cancel_label,
            edit_text: String::new(),
            is_password: display == Display::Prompt { masked: true },
        };
        Self { request, snapshot, display, pressed: None }
    }

    /// Display wrapped the message before Open resized the initial 280px label. Its
    /// inclusive right edge, insets and 20px scrollbar left a 257px text rectangle.
    #[cfg(not(test))]
    pub(crate) fn wrap_message(&mut self) {
        use crate::iced_ui::toolkit_text::{closest_px, Face, ToolkitFont};
        let height = crate::gamecpp::startup::dialog_font_height()
            * (1.0 / 768.0)
            * crate::ui_host::obj_direct::dlg_window_height();
        if let Some(font) =
            ToolkitFont::new(Face::Sans, closest_px(ee_base::plat_ui::rect::float_to_long(height) as i64), false)
        {
            self.snapshot.message = font.wrap(&self.snapshot.message, 280.0 - 1.0 - 2.0 - 20.0).join("\n");
        }
    }

    /// Only one press can enqueue a close. Ignore input while that close is pending.
    pub(crate) fn apply(&mut self, action: Action) -> bool {
        if self.pressed.is_some() {
            return false;
        }
        match action {
            Action::SetEditText(text) if self.snapshot.mode == DialogMode::Password => {
                self.snapshot.edit_text = text.chars().take_while(|&c| c != '\0').take(0x32).collect();
                false
            }
            Action::TriggerButton(control) if self.display.button(control).is_some() => {
                self.pressed = Some(control);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn finish(self) -> Option<Answer> {
        self.request.finish(self.display.reply(self.pressed), || self.snapshot.edit_text.into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iced_ui::modal_dialog::{CTL_CANCEL, CTL_NO, CTL_OK};

    fn model(display: Display) -> Model {
        Model::new(Request::new(b"one\ntwo".to_vec(), [None, None]), display, |id| id.to_string())
    }

    #[test]
    fn dialog_model_uses_display_captions_and_only_accepts_visible_buttons_once() {
        for (display, mode, visible) in [
            (Display::Message { show_ok: false }, DialogMode::Message { show_ok: false }, [false; 3]),
            (Display::Message { show_ok: true }, DialogMode::Message { show_ok: true }, [true, false, false]),
            (Display::Question, DialogMode::Question, [true, true, false]),
            (Display::YesNoCancel, DialogMode::YesNoCancel, [true; 3]),
            (Display::Prompt { masked: true }, DialogMode::Password, [true, false, false]),
            (Display::Cancel, DialogMode::Cancel, [false, false, true]),
        ] {
            for button in [CTL_OK, CTL_NO, CTL_CANCEL] {
                let mut m = model(display);
                let s = &m.snapshot;
                assert_eq!(s.mode, mode);
                assert_eq!(s.align, TextAlign::Center);
                assert_eq!(s.message, "one\ntwo");
                if visible[0] {
                    assert_eq!(s.ok_label, if visible[1] { "30288" } else { "30228" });
                }
                if visible[1] {
                    assert_eq!(s.no_label, "30289");
                }
                if visible[2] {
                    assert_eq!(s.cancel_label, "30225");
                }
                assert_eq!(m.apply(Action::TriggerButton(button)), visible[button as usize - 1]);
                assert!(!m.apply(Action::TriggerButton(button)));
                assert!(m.finish().is_none());
            }
        }
    }

    #[test]
    fn dialog_model_preserves_text_while_covered_and_freezes_on_submit() {
        let mut prompt = model(Display::Prompt { masked: true });
        assert!(prompt.snapshot.is_password);
        assert!(!prompt.apply(Action::SetEditText("é".repeat(51))));
        let mut top = model(Display::Cancel);
        assert!(top.apply(Action::TriggerButton(CTL_CANCEL)));
        assert!(top.finish().is_none());
        assert!(prompt.apply(Action::TriggerButton(CTL_OK)));
        assert!(!prompt.apply(Action::SetEditText("late".into())));
        assert_eq!(prompt.snapshot.edit_text, "é".repeat(50));
        let mut plain = model(Display::Prompt { masked: false });
        assert!(!plain.snapshot.is_password);
        assert!(!plain.apply(Action::SetEditText("typed\0tail".into())));
        assert_eq!(plain.snapshot.edit_text, "typed");
    }
}
