//! The page's dialogs: a new game, a password, the help.

use super::*;

impl LanLobbyScreen {
    pub(super) fn push_help_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let page = browser::View {
            labels: &self.snapshot.texts.browser,
            state: &self.snapshot.help,
            fonts: &self.fonts,
            lobby_fonts: &self.assets.fonts,
            skin: &self.assets.skin,
            query: &self.help_find_query,
            case_sensitive: self.help_case_sensitive,
            internet: false,
            selected: None,
            status: &self.snapshot.help.status,
        };
        layers.extend(page.layers(size, sx, sy).into_iter().map(|layer| {
            layer.map(|event| match event {
                browser::Event::Back => Message::HelpBack,
                browser::Event::Forward => Message::HelpForward,
                browser::Event::Stop => Message::HelpStop,
                browser::Event::Refresh => Message::HelpRefresh,
                browser::Event::Home => Message::HelpHome,
                browser::Event::FindChanged(q) => Message::HelpFindChanged(q),
                browser::Event::FindNext => Message::HelpFindNext,
                browser::Event::FindPrev => Message::HelpFindPrev,
                browser::Event::ToggleCaseSensitive => Message::HelpToggleCaseSensitive,
            })
        }));
    }
}

impl LanLobbyScreen {
    pub(super) fn push_create_modal_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let f = &self.create_form;
        let skin = &self.assets.skin;
        let lbl_px = (12.0 * sy).max(9.0);

        // `Dialog2.png` 9-slice modal directly over full-brightness browser (no dark dim backdrop)
        layers.push(place_design(
            skin.layout.lan.create_modal,
            size,
            NineSlicePanel::new(skin.dialog_back.clone(), sx, sy),
        ));

        // Header: title + close button + separator
        layers.push(place_design(
            [378.0, 265.0, 616.0, 283.0],
            size,
            text(t.create_title.clone()).size((14.0 * sy).max(10.0)).font(bold()).color(Color::WHITE),
        ));
        layers.push(place_design(
            [620.0, 267.0, 640.0, 287.0],
            size,
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::CancelCreateGame)),
        ));
        layers.push(place_design([378.0, 284.0, 615.0, 286.0], size, EtchedSeparator));

        // Game Name row
        layers.push(place_design(
            [383.0, 297.0, 466.0, 317.0],
            size,
            container(text(t.create_game_name.clone()).size(lbl_px).font(normal()).color(Color::WHITE))
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        ));
        layers.push(place_design(
            [470.0, 297.0, 640.0, 317.0],
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
        ));
        let name_field = text_input("", &f.game_name)
            .on_input(Message::CreateGameNameChanged)
            .on_submit(Message::ConfirmCreateGame)
            .size((12.0 * sy).max(9.0))
            .font(normal())
            .padding([2.0 * sy, 4.0 * sx])
            .style(name_input_style);
        layers.push(place_design(
            [472.0, 299.0, 638.0, 315.0],
            size,
            ProbeWrap::new("lan_create_name", f.game_name.clone(), name_field),
        ));

        // Skill Level row (display combo matching `CreateGameDialog.cfg`)
        layers.push(place_design(
            [383.0, 328.0, 466.0, 350.0],
            size,
            container(text(t.skill_level.clone()).size(lbl_px).font(normal()).color(Color::WHITE))
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        ));
        layers.push(place_design(
            [470.0, 328.0, 640.0, 350.0],
            size,
            LobbyCombo::<Message>::new(skin.combo_button.clone(), t.status_open.clone(), lbl_px, sx, sy, true),
        ));

        // Radio buttons: Open to Public / Password Protect
        let has_pw = !f.password.is_empty();
        layers.push(place_design(
            [383.0, 363.0, 560.0, 383.0],
            size,
            LobbyCheck::<Message>::new(skin.radio.clone(), !has_pw, t.open_to_public.clone(), lbl_px, sx, sy),
        ));
        layers.push(place_design(
            [383.0, 396.0, 560.0, 416.0],
            size,
            LobbyCheck::<Message>::new(skin.radio.clone(), has_pw, t.password_protect.clone(), lbl_px, sx, sy),
        ));

        // Password input (subtle/transparent when empty, always probed for tests & password entry)
        let pw_field = text_input("", &f.password)
            .secure(true)
            .on_input(Message::CreatePasswordChanged)
            .on_submit(Message::ConfirmCreateGame)
            .size(lbl_px)
            .font(normal())
            .padding([2.0 * sy, 6.0 * sx])
            .style(if has_pw { input_style } else { subtle_input_style });
        layers.push(place_design(
            [470.0, 416.0, 639.0, 434.0],
            size,
            ProbeWrap::new("lan_create_password", String::new(), pw_field),
        ));

        layers.push(place_design(
            [383.0, 437.0, 466.0, 459.0],
            size,
            container(text(t.players.clone()).size(lbl_px).font(normal()).color(Color::WHITE))
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        ));
        for (key, capacity, x) in
            [("lan_create_8", PlayerCapacity::Eight, 470.0), ("lan_create_16", PlayerCapacity::Sixteen, 554.0)]
        {
            let label = capacity.players().to_string();
            let choice = LobbyCheck::new(skin.radio.clone(), f.capacity == capacity, label.clone(), lbl_px, sx, sy)
                .on_press_maybe(Some(Message::SetCapacity(capacity)));
            layers.push(place_design([x, 437.0, x + 79.0, 459.0], size, ProbeWrap::new(key, label, choice)));
        }

        // Bottom centered buttons (`OptionButtons.png`): Create Game / Cancel
        let can_create = !f.game_name.trim().is_empty();
        let create_btn: Element<'_, Message, R> = self
            .option_button(t.create_game.clone(), sx, sy)
            .translucent(true)
            .disabled(!can_create)
            .on_press_maybe(can_create.then_some(Message::ConfirmCreateGame))
            .into();
        layers.push(place_design(
            [394.0, 462.0, 509.0, 491.0],
            size,
            ProbeWrap::new("lan_create_confirm", t.create_game.clone(), create_btn),
        ));

        let cancel_btn: Element<'_, Message, R> =
            self.option_button(t.cancel.clone(), sx, sy).translucent(true).on_press(Message::CancelCreateGame).into();
        layers.push(place_design(
            [514.0, 462.0, 629.0, 491.0],
            size,
            ProbeWrap::new("lan_create_cancel", t.cancel.clone(), cancel_btn),
        ));
    }

    pub(super) fn push_password_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;

        layers.push(place_design(
            skin.layout.lan.password_modal,
            size,
            NineSlicePanel::new(skin.dialog_back.clone(), sx, sy),
        ));
        // the lobby's PasswordDialog at 1024 x 768 (measured from its frame: GenericDialog.cfg's title, close button
        // and rule as every lobby prompt draws them): the title (TitleFont) 30 in and 8 down, the close button 30 in
        // from the right and 10 down, the etched rule 27 down from 25 in to 55 from the right, the password input
        // (no label, a 2-pixel sunken bevel) the dialog's width, OK and Cancel (100 x 29) below it 10 apart
        let [left, top, right, _] = skin.layout.lan.password_modal;
        layers.push(place_design(
            [left + 30.0, top + 8.0, right - 57.0, top + 28.0],
            size,
            self.lobby_cell(&t.password_title, LobbyFontId::Title, Color::WHITE, 0.0, sy),
        ));
        layers.push(place_design(
            [right - 50.0, top + 10.0, right - 30.0, top + 30.0],
            size,
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::CancelJoin)),
        ));
        layers.push(place_design([left + 25.0, top + 27.0, right - 55.0, top + 30.0], size, EtchedSeparator));
        let input_rect = [407.0, 363.0, 617.0, 384.0];
        layers.push(place_design(input_rect, size, SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }));
        let field = text_input("", &self.join_password)
            .on_input(Message::JoinPasswordChanged)
            .on_submit(Message::ConfirmJoin)
            .secure(true)
            .size(self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32)
            .font(normal())
            .padding([2.0 * sy, 4.0 * sx])
            .style(browser::black_input_style);
        layers.push(place_design(input_rect, size, ProbeWrap::new("lan_join_password", String::new(), field)));

        let ok_btn: Element<'_, Message, R> =
            self.option_button(t.ok.clone(), sx, sy).on_press(Message::ConfirmJoin).into();
        layers.push(place_design(
            [407.0, 394.0, 507.0, 423.0],
            size,
            ProbeWrap::new("lan_join_confirm", t.ok.clone(), ok_btn),
        ));

        let cancel_btn: Element<'_, Message, R> =
            self.option_button(t.cancel.clone(), sx, sy).on_press(Message::CancelJoin).into();
        layers.push(place_design(
            [517.0, 394.0, 617.0, 423.0],
            size,
            ProbeWrap::new("lan_join_cancel", t.cancel.clone(), cancel_btn),
        ));
    }
}
