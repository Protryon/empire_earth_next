//! The dialogs on the way into a game: a new game, a direct connection, the names, ports and passwords.

use super::*;
use iced_widget::column;

impl LobbyDialogsScreen {
    // =================================================================================================================
    // Dialog View Builders
    // =================================================================================================================

    /// CreateGameDialog.cfg uses two columns of exclusive access choices and a skill combo.
    pub(super) fn push_create_game<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        form: &'a CreateGame,
        internet: bool,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        let skin = &self.assets.skin;
        let font = self.assets.fonts.get(LobbyFontId::Default);
        let px = font.px(sy) as f32;
        let crossplay_height = if form.crossplay.is_some() { 32. } else { 0. };
        let extra = crossplay_height + if form.capacity.is_some() { 32. } else { 0. };
        self.push_lobby_frame(
            layers,
            [332., 248., 692., 520. + extra],
            &t.create_title,
            Message::CancelGame,
            size,
            sx,
            sy,
        );
        self.push_lobby_label(layers, &t.game_name, [352., 294., 444., 316.], size, sy);
        Self::push_lobby_input(
            layers,
            "lobby_create_name",
            &form.name,
            Message::GameNameChanged,
            Message::ConfirmGame,
            [448., 294., 672., 316.],
            size,
            sx,
            sy,
        );
        self.push_lobby_label(layers, &t.skill_level, [352., 326., 444., 348.], size, sy);
        let skill = t.skills.get(usize::from(form.skill)).unwrap_or(&t.skills[0]);
        let combo: Element<'_, Message, R> = LobbyCombo::new(skin.combo_button.clone(), skill, px, sx, sy, true)
            .lobby_font(&self.fonts, font, sy)
            .on_press_maybe(Some(Message::ToggleGameSkills))
            .into();
        layers.push(place_design(
            [448., 326., 672., 348.],
            size,
            ProbeWrap::new("lobby_create_skill", skill.clone(), combo),
        ));
        for (key, mode, label, x, y) in [
            ("lobby_create_public", GameAccess::Public, &t.open_to_public, 352., 358.),
            ("lobby_create_password_mode", GameAccess::Password, &t.password_protect, 352., 385.),
            ("lobby_create_invite", GameAccess::InviteOnly, &t.invite_only, 520., 358.),
            ("lobby_create_ask", GameAccess::AskToJoin, &t.ask_to_join, 520., 385.),
        ] {
            if !internet && matches!(mode, GameAccess::InviteOnly | GameAccess::AskToJoin) {
                continue;
            }
            let choice: Element<'_, Message, R> =
                LobbyCheck::new(skin.radio.clone(), form.access == mode, label, px, sx, sy)
                    .lobby_font(&self.fonts, font, sy)
                    .on_press_maybe(Some(Message::GameAccessChanged(mode)))
                    .into();
            layers.push(place_design([x, y, x + 152., y + 22.], size, ProbeWrap::new(key, label.clone(), choice)));
        }
        if form.access == GameAccess::Password {
            self.push_lobby_label(layers, &t.password, [352., 417., 444., 439.], size, sy);
            let rect = [448., 417., 672., 439.];
            layers.push(place_design(rect, size, SunkenFrame3D { thickness: 2., fill: Some(Color::BLACK) }));
            let input = text_input("", &form.password)
                .secure(true)
                .on_input(Message::GamePasswordChanged)
                .on_submit(Message::ConfirmGame)
                .size(px)
                .padding([2. * sy, 5. * sx])
                .style(input_style);
            layers.push(place_design(
                rect,
                size,
                ProbeWrap::new("lobby_create_password", "*".repeat(form.password.chars().count()), input),
            ));
        }
        if let Some(enabled) = form.crossplay {
            let choice: Element<'_, Message, R> =
                LobbyCheck::new(skin.checkbox.clone(), enabled, &t.crossplay, px, sx, sy)
                    .lobby_font(&self.fonts, font, sy)
                    .on_press_maybe(Some(Message::ToggleCrossplay))
                    .into();
            layers.push(place_design(
                [352., 449., 672., 471.],
                size,
                ProbeWrap::new("lobby_create_crossplay", t.crossplay.clone(), choice),
            ));
        }
        if let Some(native) = form.capacity {
            let enabled = form.crossplay != Some(true);
            let selected = if enabled { native } else { PlayerCapacity::Sixteen };
            let y = 449.0 + crossplay_height;
            self.push_lobby_label(layers, &t.players_heading, [352., y, 444., y + 22.], size, sy);
            for (key, capacity, x) in
                [("lobby_create_8", PlayerCapacity::Eight, 448.0), ("lobby_create_16", PlayerCapacity::Sixteen, 560.0)]
            {
                let label = capacity.players().to_string();
                let choice = LobbyCheck::new(skin.radio.clone(), selected == capacity, label.clone(), px, sx, sy)
                    .lobby_font(&self.fonts, font, sy)
                    .on_press_maybe(enabled.then_some(Message::SetCapacity(capacity)));
                layers.push(place_design([x, y, x + 104., y + 22.], size, ProbeWrap::new(key, label, choice)));
            }
        }
        self.push_lobby_button(
            layers,
            "lobby_create_ok",
            &t.create_game,
            form.valid(internet).then_some(Message::ConfirmGame),
            [374., 459. + extra, 506., 493. + extra],
            size,
            sx,
            sy,
        );
        self.push_lobby_button(
            layers,
            "lobby_create_cancel",
            &t.cancel,
            Some(Message::CancelGame),
            [518., 459. + extra, 650., 493. + extra],
            size,
            sx,
            sy,
        );
        if self.skills_open {
            layers.push(place_design(
                [448., 348., 672., 442.],
                size,
                SunkenFrame3D { thickness: 2., fill: Some(Color::BLACK) },
            ));
            let keys = [
                "lobby_skill_open",
                "lobby_skill_novice",
                "lobby_skill_intermediate",
                "lobby_skill_advanced",
                "lobby_skill_expert",
            ];
            for (i, (key, name)) in keys.into_iter().zip(&t.skills).enumerate() {
                let top = 350. + i as f32 * 18.;
                layers.push(lobby_list_row(
                    [450., top, 670., top + 18.],
                    size,
                    sx,
                    i == usize::from(form.skill),
                    Message::SelectGameSkill(i as u8),
                    Some(key),
                    name.clone(),
                    lobby_text(name, px, Color::WHITE),
                ));
            }
        }
    }

    /// The lobby's DirectConnectDialog: the Name and Address labels with their inputs, Add and Cancel centred under
    /// them (DirectConnectDialog.cfg in GenericDialog.cfg), at 1024 x 768.
    pub(super) fn push_direct_connect<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a DirectConnectDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        let lay = &LOBBY_DIRECT_CONNECT;
        self.push_lobby_frame(layers, lay.frame, &t.direct_connect_title, Message::DirectConnectCancel, size, sx, sy);
        self.push_lobby_label(layers, &t.direct_connect_name, lay.name_label, size, sy);
        Self::push_lobby_input(
            layers,
            "lobby_dc_name",
            &d.name_input,
            Message::DirectConnectNameChanged,
            Message::DirectConnectAdd,
            lay.name_input,
            size,
            sx,
            sy,
        );
        self.push_lobby_label(layers, &t.direct_connect_address, lay.address_label, size, sy);
        Self::push_lobby_input(
            layers,
            "lobby_dc_address",
            &d.address_input,
            Message::DirectConnectAddressChanged,
            Message::DirectConnectAdd,
            lay.address_input,
            size,
            sx,
            sy,
        );
        self.push_lobby_button(layers, "lobby_dc_add", &t.add, Some(Message::DirectConnectAdd), lay.add, size, sx, sy);
        self.push_lobby_button(
            layers,
            "lobby_dc_cancel",
            &t.cancel,
            Some(Message::DirectConnectCancel),
            lay.cancel,
            size,
            sx,
            sy,
        );
    }
}

impl LobbyDialogsScreen {
    /// The lobby's LANNameDialog (the PasswordDialog's layout: the input the dialog's width, OK / Cancel under it),
    /// measured from the lobby's frame at 1024 x 768.
    pub(super) fn push_lan_name<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a LanNameDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        self.push_lobby_frame(layers, LOBBY_PROMPT_FRAME, &t.lan_name_title, Message::LanNameCancel, size, sx, sy);
        Self::push_lobby_input(
            layers,
            "lobby_lan_name_input",
            &d.name_input,
            Message::LanNameChanged,
            Message::LanNameOk,
            [407.0, 363.0, 617.0, 384.0],
            size,
            sx,
            sy,
        );
        let ok = d.is_valid().then_some(Message::LanNameOk);
        self.push_lobby_button(layers, "lobby_lan_name_ok", &t.ok, ok, [407.0, 394.0, 507.0, 423.0], size, sx, sy);
        self.push_lobby_button(
            layers,
            "lobby_lan_name_cancel",
            &t.cancel,
            Some(Message::LanNameCancel),
            [517.0, 394.0, 617.0, 423.0],
            size,
            sx,
            sy,
        );
    }

    /// The lobby's LANPortDialog, measured from its frame at 1024 x 768: the label beside a 2-pixel sunken input,
    /// the two instruction lines 21 pixels apart, OK and Cancel under them.
    pub(super) fn push_lan_port<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a LanPortDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        let [left, top, _, _] = LOBBY_PORT_FRAME;
        self.push_lobby_frame(layers, LOBBY_PORT_FRAME, &t.lan_port_title, Message::LanPortCancel, size, sx, sy);
        let line = |y: f32| [left + 30.0, top + y, left + 280.0, top + y + 18.0];
        layers.push(place_design(
            [left + 30.0, top + 39.0, left + 131.0, top + 60.0],
            size,
            container(self.lobby_text(&t.broadcast_port, LobbyFontId::Default, sy, Color::WHITE))
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        ));
        Self::push_lobby_input(
            layers,
            "lobby_lan_port_input",
            &d.port_input,
            Message::LanPortChanged,
            Message::LanPortOk,
            [left + 135.0, top + 39.0, left + 267.0, top + 60.0],
            size,
            sx,
            sy,
        );
        layers.push(place_design(
            line(70.0),
            size,
            self.lobby_text(&t.port_instructions1, LobbyFontId::Default, sy, Color::WHITE),
        ));
        let second = format!("{}{}", t.port_instructions2, d.game_port);
        layers.push(place_design(line(91.0), size, self.lobby_text(&second, LobbyFontId::Default, sy, Color::WHITE)));
        let ok = d.is_valid().then_some(Message::LanPortOk);
        self.push_lobby_button(
            layers,
            "lobby_lan_port_ok",
            &t.ok,
            ok,
            [left + 43.0, top + 122.0, left + 143.0, top + 151.0],
            size,
            sx,
            sy,
        );
        self.push_lobby_button(
            layers,
            "lobby_lan_port_cancel",
            &t.cancel,
            Some(Message::LanPortCancel),
            [left + 159.0, top + 122.0, left + 259.0, top + 151.0],
            size,
            sx,
            sy,
        );
    }

    pub(super) fn push_password<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a PasswordDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        let modal_rect = theme::scale_rect(RECT_COMPACT_MODAL, size);
        layers.push(place_rect(NineSlicePanel::new(self.assets.skin.dialog_back.clone(), sx, sy), modal_rect));

        let t = &self.texts;
        let input = ProbeWrap::new(
            "lobby_password_input",
            "*".repeat(d.password_input.chars().count()),
            text_input("", &d.password_input)
                .secure(true)
                .on_input(Message::PasswordChanged)
                .on_submit(Message::PasswordOk)
                .size((14.0 * sy).max(10.0))
                .font(font_norm)
                .padding([6.0 * sy, 8.0 * sx])
                .style(input_style),
        );

        let flat_skin = theme::flat_button_skin(0.70, (14.0 * sy).max(10.0));
        let mut ok_btn = FlatButton::new(flat_skin.clone(), "lobby_password_ok", t.ok.clone());
        if d.is_valid() {
            ok_btn = ok_btn.on_press(Message::PasswordOk);
        }
        let cancel_btn =
            FlatButton::new(flat_skin, "lobby_password_cancel", t.cancel.clone()).on_press(Message::PasswordCancel);

        // the lobby's prompt (the game's name) when it gives one, then the password's label
        let body = column![
            centered_title(&t.password_title, sy, font_bold),
            Space::new().height(18.0 * sy),
            text(d.prompt.clone()).size((13.0 * sy).max(10.0)).font(font_norm).color(SUBHEADER_COLOR),
            Space::new().height(6.0 * sy),
            text(t.password.clone()).size((13.0 * sy).max(10.0)).font(font_bold).color(SUBHEADER_COLOR),
            Space::new().height(12.0 * sy),
            container(input).width(Length::Fill).height(Length::Fixed(34.0 * sy)),
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                container(ok_btn).width(Length::Fixed(132.0 * sx)).height(Length::Fixed(36.0 * sy)),
                Space::new().width(20.0 * sx),
                container(cancel_btn).width(Length::Fixed(132.0 * sx)).height(Length::Fixed(36.0 * sy)),
                Space::new().width(Length::Fill),
            ],
        ]
        .padding([24.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);

        layers.push(place_rect(body, modal_rect));
    }

    /// The lobby's AddFriendDialog (AddFriendDialog.cfg in GenericDialog.cfg), measured from its frame at 1024 x 768:
    /// the prompts' title, close button and rule, the name input (a 2-pixel sunken bevel) and OK / Cancel under it.
    pub(super) fn push_add_friend<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a AddFriendDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        self.push_lobby_frame(
            layers,
            LOBBY_ADD_FRIEND_FRAME,
            &t.add_friend_title,
            Message::AddFriendCancel,
            size,
            sx,
            sy,
        );
        Self::push_lobby_input(
            layers,
            "lobby_add_friend_input",
            &d.username_input,
            Message::AddFriendChanged,
            Message::AddFriendOk,
            [415.0, 363.0, 608.0, 384.0],
            size,
            sx,
            sy,
        );
        let ok = d.is_valid().then_some(Message::AddFriendOk);
        self.push_lobby_button(layers, "lobby_add_friend_ok", &t.ok, ok, [407.0, 394.0, 507.0, 423.0], size, sx, sy);
        self.push_lobby_button(
            layers,
            "lobby_add_friend_cancel",
            &t.cancel,
            Some(Message::AddFriendCancel),
            [517.0, 394.0, 617.0, 423.0],
            size,
            sx,
            sy,
        );
    }
}
