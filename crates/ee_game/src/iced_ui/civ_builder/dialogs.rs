//! The dialogs that name, save and load a civilization.

use super::*;

impl CivBuilderScreen {
    /// Styled dark edit box matching Forms 15 / 16.
    fn edit_box<'a, R: UiRenderer + 'static>(
        value: &'a str,
        on_input: impl Fn(String) -> Message + 'a,
        on_submit: Message,
        sx: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let input = text_input("", value)
            .on_input(on_input)
            .on_submit(on_submit)
            .font(theme::sans(iced_core::font::Weight::Normal))
            .size(13.0 * sy)
            .padding([2.0 * sy, 5.0 * sx])
            .width(Length::Fill)
            .style(|_theme, _status| text_input::Style {
                background: Color::TRANSPARENT.into(),
                border: Border::default(),
                icon: Color::WHITE,
                placeholder: Color::from_rgb8(160, 160, 160),
                value: Color::WHITE,
                selection: Color::from_rgb8(50, 100, 200),
            });
        let inner = container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).style(|_| {
            container::Style { background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.5).into()), ..Default::default() }
        });
        theme::bevel_frame(inner.into(), 2.0, true)
    }

    /// Focused Form 15 edit box with solid black background and toolkit blue `(0, 0, 255)` all-text selection highlight.
    #[allow(clippy::too_many_arguments)]
    fn focused_selected_edit_box<'a, R: UiRenderer + 'static>(
        &'a self,
        value: &'a str,
        rect: Rectangle,
        tk: &TextLayout<'_>,
        on_input: impl Fn(String) -> Message + 'a,
        on_submit: Message,
        sx: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let mut inner_layers: Vec<Element<'a, Message, R>> = Vec::with_capacity(3);
        let edit_font =
            tk.font(ControlFont::tahoma(14, false, super::super::toolkit_text::FontScale::Control), rect, 2.0);
        if let Some(font) = &edit_font {
            let sel_w = font.measure(value) as f32;
            let sel_h = font.line_height() as f32;
            if sel_w > 0.0 {
                let highlight =
                    container(Space::new()).width(Length::Fixed(sel_w)).height(Length::Fixed(sel_h)).style(|_| {
                        container::Style { background: Some(Color::from_rgb8(0, 0, 255).into()), ..Default::default() }
                    });
                inner_layers.push(highlight.into());
            }
            let mut glyphs = Vec::new();
            font.place(value, 0.0, font.ascent() as f32, &mut glyphs);
            inner_layers.push(font.text(glyphs, Color::WHITE).width(Length::Fill).height(Length::Fill).into());
        }
        // Transparent interactive text_input overlay so keyboard/mouse editing works immediately.
        let input = text_input("", value)
            .on_input(on_input)
            .on_submit(on_submit)
            .font(theme::sans(iced_core::font::Weight::Normal))
            .size(13.0 * sy)
            .padding([2.0 * sy, 5.0 * sx])
            .width(Length::Fill)
            .style(|_theme, _status| text_input::Style {
                background: Color::TRANSPARENT.into(),
                border: Border::default(),
                icon: Color::TRANSPARENT,
                placeholder: Color::TRANSPARENT,
                value: Color::TRANSPARENT,
                selection: Color::TRANSPARENT,
            });
        inner_layers.push(container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).into());
        let inner = container(Stack::with_children(inner_layers).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style { background: Some(Color::BLACK.into()), ..Default::default() });
        theme::bevel_frame(inner.into(), 2.0, true)
    }

    /// Renders an active modal sub-dialog (Form 15, 16, or 17) on top of Form 7.
    pub(super) fn push_dialog_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
    ) {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        // the three dialogs are designed at the same size
        let designed_height = self.assets.fonts.designed_height(ScreenId::CivSave);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        // Forms 15/16/17 are designed at 800x600 (`dbuiforms.csv`); `EEUIBGenericBackground` scales edges to 800x600.
        let (psx, psy) = (size.width / 800.0, size.height / 600.0);
        let flat = theme::flat_button_skin(0.5, 13.5 * sy);

        match &self.snap.dialog {
            DialogSnapshot::None => {}
            DialogSnapshot::Name { title, name, ok_label, cancel_label } => {
                // SkinnedPanel background (`attr=(1,0,0)` -> small corners, opacity 0.7)
                let bg = control_rect(RECT_NAME_BG, size);
                layers.push(theme::place(
                    SkinnedPanel::new(self.assets.panel.clone(), 0.7, false, psx, psy),
                    bg.x,
                    bg.y,
                    Length::Fixed(bg.width),
                    Length::Fixed(bg.height),
                ));
                // Title
                let r = control_rect(RECT_NAME_LABEL, size);
                layers.push(theme::place(
                    placed(tk.label(
                        title,
                        r,
                        self.font(ScreenId::CivName, 0),
                        0.0,
                        Align::Center,
                        false,
                        Color::WHITE,
                    )),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 1 (410): Edit box (opens focused with all text selected in blue on solid black)
                let r = control_rect(RECT_NAME_EDIT, size);
                let edit = if self.name_all_selected {
                    self.focused_selected_edit_box::<R>(
                        name,
                        r,
                        &tk,
                        Message::NameDialogInput,
                        Message::NameDialogSubmit,
                        sx,
                        sy,
                    )
                } else {
                    Self::edit_box::<R>(name, Message::NameDialogInput, Message::NameDialogSubmit, sx, sy)
                };
                layers.push(theme::place(
                    ProbeWrap::new("new_civ_name", name.clone(), edit),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 2 (411): OK
                let btn_font = |control: u32| self.font(ScreenId::CivName, control);
                let r = control_rect(RECT_NAME_OK, size);
                layers.push(theme::place(
                    FlatButton::new(flat.clone(), "new_civ_ok", ok_label.clone())
                        .placed_label(tk.button(ok_label, r, btn_font(2), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::AcceptChangeName)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 3 (412): Cancel
                let r = control_rect(RECT_NAME_CANCEL, size);
                layers.push(theme::place(
                    FlatButton::new(flat, "new_civ_cancel", cancel_label.clone())
                        .placed_label(tk.button(cancel_label, r, btn_font(3), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::CancelName)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
            }
            DialogSnapshot::Save {
                title,
                name_label,
                name,
                files,
                selected,
                delete_label,
                save_label,
                cancel_label,
            } => {
                // `dbuiback.csv` row 42: `EEGenericBack.sst`, `attr=(1,0,0)` (small corners), opacity 0.7,
                // clipped to form 16's `dbuiforms.csv` bounds (`RECT_DIALOG_BG`).
                let bg = control_rect(RECT_SAVE_PANEL_BG, size);
                let clip = control_rect(RECT_DIALOG_BG, size);
                layers.push(theme::place(
                    SkinnedPanel::new(self.assets.panel.clone(), 0.7, false, psx, psy).clip_to(clip),
                    bg.x,
                    bg.y,
                    Length::Fixed(bg.width),
                    Length::Fixed(bg.height),
                ));
                // Control 0 (419): Title (`tahoma_24`, centered)
                let r = control_rect(RECT_SAVE_TITLE, size);
                layers.push(theme::place(
                    placed(tk.label(
                        title,
                        r,
                        self.font(ScreenId::CivSave, 0),
                        0.0,
                        Align::Center,
                        false,
                        Color::WHITE,
                    )),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 6 (3353): Name label (`tahoma_16`, right-aligned)
                let r = control_rect(RECT_SAVE_NAME_LABEL, size);
                layers.push(theme::place(
                    placed(tk.label(
                        name_label,
                        r,
                        self.font(ScreenId::CivSave, 6),
                        0.0,
                        Align::Right,
                        false,
                        Color::WHITE,
                    )),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 1 (420): File list
                let r = control_rect(RECT_SAVE_LIST, size);
                let list = self.view_file_list::<R>(
                    ScreenId::CivSave,
                    ScrollList::SaveFiles,
                    files,
                    *selected,
                    Message::SelectSaveFile,
                    "save_file_scrollbar",
                    r,
                    sx,
                    sy,
                );
                layers.push(theme::place(
                    ProbeWrap::new("save_file_list", "", list),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                let btn_font = |control: u32| self.font(ScreenId::CivSave, control);
                // Control 2 (421): Delete
                let r = control_rect(RECT_SAVE_DELETE, size);
                layers.push(theme::place(
                    FlatButton::new(flat.clone(), "save_delete", delete_label.clone())
                        .placed_label(tk.button(delete_label, r, btn_font(2), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::Delete)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 3 (422): Save
                let r = control_rect(RECT_SAVE_OK, size);
                layers.push(theme::place(
                    FlatButton::new(flat.clone(), "save_ok", save_label.clone())
                        .placed_label(tk.button(save_label, r, btn_font(3), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::AcceptSave)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 4 (423): Cancel
                let r = control_rect(RECT_SAVE_CANCEL, size);
                layers.push(theme::place(
                    FlatButton::new(flat, "save_cancel", cancel_label.clone())
                        .placed_label(tk.button(cancel_label, r, btn_font(4), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::CancelSave)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 5 (562): Save name edit box
                let r = control_rect(RECT_SAVE_NAME_EDIT, size);
                let edit = Self::edit_box::<R>(name, Message::SaveNameInput, Message::SaveNameSubmit, sx, sy);
                layers.push(theme::place(
                    ProbeWrap::new("save_civ_name", name.clone(), edit),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
            }
            DialogSnapshot::Load { title, files, selected, delete_label, load_label, cancel_label } => {
                let bg = control_rect(RECT_DIALOG_BG, size);
                layers.push(theme::place(
                    SkinnedPanel::new(self.assets.panel.clone(), 0.7, false, psx, psy),
                    bg.x,
                    bg.y,
                    Length::Fixed(bg.width),
                    Length::Fixed(bg.height),
                ));
                // Control 0 (424): Title
                let r = control_rect(RECT_LOAD_TITLE, size);
                layers.push(theme::place(
                    placed(tk.label(
                        title,
                        r,
                        self.font(ScreenId::CivLoad, 0),
                        0.0,
                        Align::Center,
                        false,
                        Color::WHITE,
                    )),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 1 (425): File list
                let r = control_rect(RECT_LOAD_LIST, size);
                let list = self.view_file_list::<R>(
                    ScreenId::CivLoad,
                    ScrollList::LoadFiles,
                    files,
                    *selected,
                    Message::SelectLoadFile,
                    "load_file_scrollbar",
                    r,
                    sx,
                    sy,
                );
                layers.push(theme::place(
                    ProbeWrap::new("load_file_list", "", list),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                let btn_font = |control: u32| self.font(ScreenId::CivLoad, control);
                // Control 2 (426): Delete
                let r = control_rect(RECT_LOAD_DELETE, size);
                layers.push(theme::place(
                    FlatButton::new(flat.clone(), "load_delete", delete_label.clone())
                        .placed_label(tk.button(delete_label, r, btn_font(2), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::Delete)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 3 (427): Load
                let r = control_rect(RECT_LOAD_OK, size);
                layers.push(theme::place(
                    FlatButton::new(flat.clone(), "load_ok", load_label.clone())
                        .placed_label(tk.button(load_label, r, btn_font(3), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::AcceptLoad)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
                // Control 4 (428): Cancel
                let r = control_rect(RECT_LOAD_CANCEL, size);
                layers.push(theme::place(
                    FlatButton::new(flat, "load_cancel", cancel_label.clone())
                        .placed_label(tk.button(cancel_label, r, btn_font(3), 2.0, Color::WHITE))
                        .on_press(Message::Press(CivBuilderEvent::CancelLoad)),
                    r.x,
                    r.y,
                    Length::Fixed(r.width),
                    Length::Fixed(r.height),
                ));
            }
        }
    }
}
