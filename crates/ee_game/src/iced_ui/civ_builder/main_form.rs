//! The main form's controls.

use super::*;

impl CivBuilderScreen {
    /// Renders the main Civilization Builder form (form 7).
    pub(super) fn push_main_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        interactive: bool,
    ) {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let designed_height = self.assets.fonts.designed_height(ScreenId::CivBuilder);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        let main = &self.snap.main;

        // Background (`civbuilder_back`, 4 x 3 tiles)
        layers.push(
            image(self.assets.background.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill)
                .into(),
        );

        // Control 0 (196): Civ Name Title
        let r = control_rect(RECT_TITLE, size);
        let title = placed(tk.label(
            &main.civ_name,
            r,
            self.font(ScreenId::CivBuilder, 0),
            0.0,
            Align::Center,
            false,
            DARK_BLUE_TEXT,
        ));
        layers.push(theme::place(title, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));

        // Control 1 (197): New Civ / Rename Button (when visible)
        if main.show_new_civ {
            let r = control_rect(RECT_NEW_CIV, size);
            let elem: Element<'_, Message, R> = if interactive {
                let flat = theme::flat_button_skin(0.75, 13.0 * sy);
                FlatButton::new(flat, "new_civ", main.new_civ_label.clone())
                    .on_press(Message::Press(CivBuilderEvent::ShowChangeName))
                    .into()
            } else {
                container(placed(tk.label(
                    &main.new_civ_label,
                    r,
                    self.font(ScreenId::CivBuilder, 1),
                    0.0,
                    Align::Center,
                    false,
                    Color::WHITE,
                )))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.75).into()),
                    border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into()
            };
            layers.push(theme::place(elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Control 2 (198): Load Civ Button
        if main.show_load {
            let r = bitmap_rect(RECT_LOAD_BTN, size);
            let elem: Element<'_, Message, R> = if interactive {
                SkinnedButton::new(self.assets.load_skin.clone(), "load_civ", "")
                    .on_press(Message::Press(CivBuilderEvent::ShowLoad))
                    .on_hover(|over| Message::Hover(HelpTarget::Load, over))
                    .into()
            } else {
                image(self.assets.load_skin.normal.middle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill)
                    .into()
            };
            layers.push(theme::place(elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Controls 3..6 (199..202): Column headers
        let r = control_rect(RECT_PURCHASED_LABEL, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.purchased_label,
                r,
                self.font(ScreenId::CivBuilder, 3),
                0.0,
                Align::Left,
                false,
                DARK_BLUE_TEXT,
            )),
            r.x,
            r.y,
            Length::Fixed(r.width),
            Length::Fixed(r.height),
        ));

        let r = control_rect(RECT_PURCHASED_COST, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.cost_label,
                r,
                self.font(ScreenId::CivBuilder, 4),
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

        let r = control_rect(RECT_AVAILABLE_LABEL, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.available_label,
                r,
                self.font(ScreenId::CivBuilder, 5),
                0.0,
                Align::Left,
                false,
                DARK_BLUE_TEXT,
            )),
            r.x,
            r.y,
            Length::Fixed(r.width),
            Length::Fixed(r.height),
        ));

        let r = control_rect(RECT_AVAILABLE_COST, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.cost_label,
                r,
                self.font(ScreenId::CivBuilder, 6),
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

        // Dialogs 15–17 clip the list text underneath them on Form 7.
        // The selection highlights retain their original bounds.
        let covering_rect = self.modal_covering_rect(size);

        // Control 7 (203): Available Bonuses List Box (right column)
        let r = control_rect(RECT_AVAILABLE_LIST, size);
        let avail_list = self.view_upgrade_list::<R>(
            &main.available,
            main.available_show_points,
            true,
            interactive,
            r,
            covering_rect,
            sx,
            sy,
        );
        let avail_elem: Element<'_, Message, R> =
            if interactive { ProbeWrap::new("available_list", "", avail_list).into() } else { avail_list };
        layers.push(theme::place(avail_elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));

        // Control 8 (204): Purchased Bonuses List Box (left column)
        let r = control_rect(RECT_PURCHASED_LIST, size);
        let bought_list = self.view_upgrade_list::<R>(
            &main.purchased,
            main.purchased_show_points,
            false,
            interactive,
            r,
            covering_rect,
            sx,
            sy,
        );
        let bought_elem: Element<'_, Message, R> =
            if interactive { ProbeWrap::new("purchased_list", "", bought_list).into() } else { bought_list };
        layers.push(theme::place(bought_elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));

        // Controls 9..10 (205..206): Total Points Spent
        let r = control_rect(RECT_SPENT_LABEL, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.points_spent_label,
                r,
                self.font(ScreenId::CivBuilder, 9),
                0.0,
                Align::Right,
                false,
                DARK_BLUE_TEXT,
            )),
            r.x,
            r.y,
            Length::Fixed(r.width),
            Length::Fixed(r.height),
        ));
        let r = control_rect(RECT_SPENT_VALUE, size);
        layers.push(theme::place(
            placed(tk.label(
                &main.points_spent,
                r,
                self.font(ScreenId::CivBuilder, 10),
                0.0,
                Align::Center,
                false,
                DARK_BLUE_TEXT,
            )),
            r.x,
            r.y,
            Length::Fixed(r.width),
            Length::Fixed(r.height),
        ));

        // Controls 13..14 (209..210): Points Left (hidden when unlimited creator)
        if main.show_points_left {
            let r = control_rect(RECT_LEFT_LABEL, size);
            layers.push(theme::place(
                placed(tk.label(
                    &main.points_left_label,
                    r,
                    self.font(ScreenId::CivBuilder, 13),
                    0.0,
                    Align::Right,
                    false,
                    DARK_BLUE_TEXT,
                )),
                r.x,
                r.y,
                Length::Fixed(r.width),
                Length::Fixed(r.height),
            ));
            let r = control_rect(RECT_LEFT_VALUE, size);
            layers.push(theme::place(
                placed(tk.label(
                    &main.points_left,
                    r,
                    self.font(ScreenId::CivBuilder, 14),
                    0.0,
                    Align::Center,
                    false,
                    DARK_BLUE_TEXT,
                )),
                r.x,
                r.y,
                Length::Fixed(r.width),
                Length::Fixed(r.height),
            ));
        }

        // Control 15 (211): Save Civ Button
        if main.show_save {
            let r = bitmap_rect(RECT_SAVE_BTN, size);
            let elem: Element<'_, Message, R> = if interactive {
                SkinnedButton::new(self.assets.save_skin.clone(), "save_civ", "")
                    .on_press(Message::Press(CivBuilderEvent::ShowSave))
                    .on_hover(|over| Message::Hover(HelpTarget::Save, over))
                    .into()
            } else {
                image(self.assets.save_skin.normal.middle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill)
                    .into()
            };
            layers.push(theme::place(elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Control 16 (212): Exit / Cancel Button
        if main.show_exit {
            let r = bitmap_rect(RECT_EXIT_BTN, size);
            let elem: Element<'_, Message, R> = if interactive {
                SkinnedButton::new(self.assets.exit_skin.clone(), "exit_civ", "")
                    .on_press(Message::Press(CivBuilderEvent::CancelChanges))
                    .on_hover(|over| Message::Hover(HelpTarget::Exit, over))
                    .into()
            } else {
                image(self.assets.exit_skin.normal.middle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill)
                    .into()
            };
            layers.push(theme::place(elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Control 17 (448): Accept Changes Button
        if main.show_accept {
            let r = bitmap_rect(RECT_ACCEPT_BTN, size);
            let elem: Element<'_, Message, R> = if interactive {
                SkinnedButton::new(self.assets.accept_skin.clone(), "accept_civ", "")
                    .on_press(Message::Press(CivBuilderEvent::AcceptChanges))
                    .on_hover(|over| Message::Hover(HelpTarget::Accept, over))
                    .into()
            } else {
                image(self.assets.accept_skin.normal.middle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill)
                    .into()
            };
            layers.push(theme::place(elem, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // Control 20 (828): the tool tip at the pointer (the form's mUseToolTips)
        if interactive {
            let at = self.help_at.at(self.help_key());
            if let (Some(help), Some(at)) = (HELP_DELAY.shown(self.help_text(), self.pointer_rest), at) {
                layers.push(theme::help_popup(help, sx, sy, at));
            }
        }
    }
}
